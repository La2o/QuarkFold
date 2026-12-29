//! What an archive holds besides the contents of its files. A repack takes
//! over what the new format has a place for and reports the rest.
use super::*;
use std::collections::BTreeSet;
use zip::extra_fields::{ExtendedTimestamp, ExtraField};

/// What a new archive does not keep, in the order of the report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Lost {
    Links,
    Dates,
    LinkDates,
    ExactDates,
    OtherDates,
    Permissions,
    SpecialBits,
    Attributes,
    Owners,
    Extended,
    Comments,
    HiddenNames,
}

impl Lost {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Links => "Links",
            Self::Dates => "File dates. The new archive has the time of repacking.",
            Self::LinkDates => "Dates of links",
            Self::ExactDates => "Exact dates. The new format rounds them.",
            Self::OtherDates => "Creation and access dates",
            Self::Permissions => "Unix permissions",
            Self::SpecialBits => "Set-user-ID, set-group-ID and sticky bits",
            Self::Attributes => "Read-only, hidden and system attributes",
            Self::Owners => "Owners and groups",
            Self::Extended => "Extended attributes and other extra records",
            Self::Comments => "Comments",
            Self::HiddenNames => "Hidden file names. A ZIP shows them without the password.",
        }
    }
}

/// An entry as its archive has it. The extracted file can differ, because
/// drives can change the case, the encoding or the date.
pub(crate) struct Stored {
    pub name: String,
    dir: bool,
    time: Option<FileTime>,
}

#[derive(Default)]
pub(crate) struct Kept {
    /// By folded name, as the permissions.
    pub entries: HashMap<String, Stored>,
    pub modes: HashMap<String, u32>,
    pub lost: BTreeSet<Lost>,
    pub mark: Mark,
}

impl Kept {
    pub(super) fn lose(&mut self, what: Lost) {
        self.lost.insert(what);
    }

    pub(super) fn add(&mut self, name: &str, dir: bool, time: Option<FileTime>) {
        if time.is_none() {
            self.lose(Lost::Dates);
        }
        self.insert(name, dir, time);
    }

    // The extraction does not set the date of a link.
    pub(super) fn add_link(&mut self, name: &str) {
        self.lose(Lost::LinkDates);
        self.insert(name, false, None);
    }

    fn insert(&mut self, name: &str, dir: bool, time: Option<FileTime>) {
        let name = name.to_owned();
        self.entries.insert(fold(&name), Stored { name, dir, time });
    }

    /// Returns the exact date from the extra fields, if there is one. The date
    /// of the entry itself is often in local time and has steps of two seconds.
    pub(super) fn zip_entry<R: Read>(
        &mut self,
        item: &zip::read::ZipFile<'_, R>,
    ) -> Option<FileTime> {
        let attributes = item.external_attributes();
        let mode = attributes >> 16;
        if item.system() == zip::System::Unix && mode != 0 {
            if mode & 0o7000 != 0 {
                self.lose(Lost::SpecialBits);
            }
        } else if attributes & 7 != 0 {
            self.lose(Lost::Attributes);
        }
        if !item.comment_raw().is_empty() {
            self.lose(Lost::Comments);
        }
        let (mut windows, mut unix) = (None, None);
        for field in item.extra_data_fields() {
            match field {
                ExtraField::Ntfs(t) => {
                    windows = (t.mtime() != 0).then(|| windows_date(t.mtime()));
                    self.lose(Lost::OtherDates);
                }
                ExtraField::ExtendedTimestamp(t) => {
                    // The seconds have a sign, but some writers use it for
                    // dates after 2038.
                    let late = item.last_modified().is_some_and(|dos| dos.year() >= 2038);
                    unix = t
                        .mod_time()
                        .map(|s| date(if late { s.into() } else { (s as i32).into() }, 0));
                    // Other dates are only in the local header. The flags,
                    // which the comparison includes, say so.
                    if *t != ExtendedTimestamp::new(t.mod_time(), None, None) {
                        self.lose(Lost::OtherDates);
                    }
                }
                // The three Info-ZIP fields for user and group.
                ExtraField::Custom(c) if matches!(c.header_id, 0x5855 | 0x7855 | 0x7875) => {
                    self.lose(Lost::Owners);
                }
                // Marks of JAR files and padding of Office files.
                ExtraField::Custom(c) if matches!(c.header_id, 0xcafe | 0xa220) => {}
                ExtraField::Custom(_) => self.lose(Lost::Extended),
                _ => {}
            }
        }
        windows.or(unix)
    }

    pub(super) fn tar_entry(&mut self, header: &tar::Header, pax: &[u8]) {
        let owned = |id: io::Result<u64>| id.is_ok_and(|id| id != 0);
        let named = |name: Option<&[u8]>| name.is_some_and(|name| !name.is_empty());
        if owned(header.uid())
            || owned(header.gid())
            || named(header.username_bytes())
            || named(header.groupname_bytes())
        {
            self.lose(Lost::Owners);
        }
        self.pax(pax);
    }

    pub(super) fn pax(&mut self, record: &[u8]) {
        for (key, _) in tar_records::values(record) {
            match key {
                b"path" | b"linkpath" | b"size" | b"mtime" | b"charset" | b"hdrcharset" => {}
                b"uid" | b"gid" | b"uname" | b"gname" => self.lose(Lost::Owners),
                b"atime" | b"ctime" | b"LIBARCHIVE.creationtime" => self.lose(Lost::OtherDates),
                b"comment" => self.lose(Lost::Comments),
                _ => self.lose(Lost::Extended),
            }
        }
    }

    /// Add what this format has no place for.
    pub(crate) fn convert(&mut self, format: Format) {
        // Extraction gives files without permissions these ones as well.
        let usual = |entry: &Stored| if entry.dir { 0o755 } else { 0o644 };
        if format == Qf
            && self.entries.iter().any(|(key, entry)| {
                let mode = self.modes.get(key);
                mode.is_some_and(|&mode| mode != usual(entry))
            })
        {
            self.lose(Lost::Permissions);
        }
        let mut times = self.entries.values().filter_map(|entry| entry.time);
        if times.any(|time| !holds(format, time)) {
            self.lose(Lost::ExactDates);
        }
    }
}

/// Whether the writer of this format can store the date as it is.
fn holds(format: Format, time: FileTime) -> bool {
    let (seconds, nanos) = (time.unix_seconds(), time.nanoseconds());
    match format {
        // Steps of two seconds from 1980 to 2107.
        Zip => nanos == 0 && seconds % 2 == 0 && (315_532_800..=4_354_819_199).contains(&seconds),
        Seven => nanos % 100 == 0,
        _ => nanos == 0,
    }
}

/// The Windows download mark of an archive, for a file made from it.
#[derive(Default)]
pub(crate) struct Mark(#[cfg(windows)] Option<zone::Origin>);

impl Mark {
    #[cfg(windows)]
    pub(super) fn new(origin: zone::Origin) -> Self {
        Self(Some(origin))
    }

    /// Mark a new file before anything is written to it.
    pub(crate) fn attach(&self, _path: &Path) -> Result<()> {
        #[cfg(windows)]
        if let Some(origin) = self.0 {
            return origin.attach(_path);
        }
        Ok(())
    }
}
