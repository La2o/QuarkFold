//! Names in old ZIP, TAR and RAR 4 files do not say which alphabet they are in.
//! One reading is chosen for all of them together, because a single name is
//! often too short to tell. Every job has to use the same one, so the reading
//! that was found is given to the next jobs instead of guessing again.
use super::*;
use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::Encoding;
use std::{
    borrow::Cow,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Mutex,
};
use unicode_normalization::char::is_combining_mark;

/// How to read names that are stored without their alphabet. Names that are
/// marked as Unicode do not depend on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NameEncoding {
    /// Decide from all names of the archive.
    #[default]
    Auto,
    /// One alphabet for all of them, such as `Shift_JIS` or `IBM437`.
    Fixed(&'static str),
}

/// How the names of the last archive that has old names were read.
#[derive(Clone, Debug)]
pub struct NamesRead {
    /// Never `Auto`, so that later jobs cannot guess differently.
    pub encoding: NameEncoding,
    /// The names do not prove this reading.
    pub guessed: bool,
    /// The most plausible one first. For a chosen reading that fits there are
    /// none, or only itself with its problem.
    pub choices: Vec<NameChoice>,
}

#[derive(Clone, Debug)]
pub struct NameChoice {
    pub encoding: NameEncoding,
    /// A name of this archive in this reading.
    pub example: String,
    /// Why this reading cannot be used, for example equal names.
    pub problem: Option<String>,
}

const UTF8: &str = "UTF-8";
/// Archives from several programs: UTF-8 where it fits, or else the alphabet of
/// DOS. This decides for each name, unlike all others.
pub const EACH: &str = "UTF-8 or IBM437";

/// The upper half of the DOS alphabets that encoding_rs does not have. Zero
/// stands for a byte without a letter.
const DOS: [(&str, &str); 7] = [
    (
        "IBM437",
        "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}",
    ),
    (
        "IBM850",
        "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}",
    ),
    (
        "IBM852",
        "ÇüéâäůćçłëŐőîŹÄĆÉĹĺôöĽľŚśÖÜŤťŁ×čáíóúĄąŽžĘę¬źČş«»░▒▓│┤ÁÂĚŞ╣║╗╝Żż┐└┴┬├─┼Ăă╚╔╩╦╠═╬¤đĐĎËďŇÍÎě┘┌█▄ŢŮ▀ÓßÔŃńňŠšŔÚŕŰýÝţ´\u{ad}˝˛ˇ˘§÷¸°¨˙űŘř■\u{a0}",
    ),
    (
        "IBM857",
        "ÇüéâäàåçêëèïîıÄÅÉæÆôöòûùİÖÜø£ØŞşáíóúñÑĞğ¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ºªÊËÈ\0ÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµ\0×ÚÛÙìÿ¯´\u{ad}±\0¾¶§÷¸°¨·¹³²■\u{a0}",
    ),
    (
        "IBM737",
        "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩαβγδεζηθικλμνξοπρσςτυφχψ░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀ωάέήϊίόύϋώΆΈΉΊΌΎΏ±≥≤ΪΫ÷≈°∙·√ⁿ²■\u{a0}",
    ),
    (
        "IBM862",
        "אבגדהוזחטיךכלםמןנסעףפץצקרשת¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}",
    ),
    (
        "IBM720",
        "\0\0éâ\0à\0çêëèïî\0\0\0\0\u{651}\u{652}ô¤ـûùءآأؤ£إئابةتثجحخدذرزسشص«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀ضطظعغفµقكلمنهوىي≡\u{64b}\u{64c}\u{64d}\u{64e}\u{64f}\u{650}≈°∙·√ⁿ²■\u{a0}",
    ),
];

/// All readings to choose from.
pub const READINGS: [&str; 24] = [
    "IBM437",
    "IBM850",
    "IBM852",
    "IBM857",
    "IBM866",
    "IBM737",
    "IBM862",
    "IBM720",
    "windows-1252",
    "windows-1250",
    "ISO-8859-2",
    "windows-1251",
    "KOI8-U",
    "windows-1253",
    "windows-1254",
    "windows-1255",
    "windows-1256",
    "windows-1257",
    "windows-874",
    "Shift_JIS",
    "EUC-JP",
    "GBK",
    "Big5",
    "EUC-KR",
];

/// The alphabet that a PC uses for old names, its Windows alphabet and a country
/// that chardetng knows for it. One for Western Europe would not help.
const PLACES: [(&str, &str, &str); 11] = [
    ("IBM852", "windows-1250", "cz"),
    ("IBM857", "windows-1254", "tr"),
    ("IBM737", "windows-1253", "gr"),
    ("IBM862", "windows-1255", "il"),
    ("IBM720", "windows-1256", "ae"),
    ("IBM866", "windows-1251", "ru"),
    ("windows-874", "windows-874", "th"),
    ("Shift_JIS", "Shift_JIS", "jp"),
    ("GBK", "GBK", "cn"),
    ("Big5", "Big5", "tw"),
    ("EUC-KR", "EUC-KR", "kr"),
];

/// So many names are enough for a guess. All others only have to fit.
const SAMPLE: usize = 4096;
/// Bytes of a path, as in Index::register.
pub(crate) const LONGEST: usize = 4096;

static HINT: Mutex<NameEncoding> = Mutex::new(NameEncoding::Auto);

/// Tell all later jobs of this program which alphabet the PC uses for old names.
/// It only decides between readings that are equally plausible.
pub fn set_hint(encoding: NameEncoding) {
    *HINT.lock().unwrap() = encoding;
}

impl Job {
    /// Also after an error, if names were the reason. Nothing if no name of the
    /// archive depends on the reading.
    pub fn names_read(&self) -> Option<NamesRead> {
        self.names.lock().unwrap().clone()
    }

    /// The archive cannot be read with the names as they are.
    pub(crate) fn names_problem(&self, error: &anyhow::Error) {
        if let Some(read) = &mut *self.names.lock().unwrap() {
            let mut choices = read.choices.iter_mut();
            if let Some(choice) = choices.find(|choice| choice.encoding == read.encoding) {
                choice.problem.get_or_insert_with(|| error.to_string());
            } else {
                read.choices.push(NameChoice {
                    encoding: read.encoding,
                    example: String::new(),
                    problem: Some(error.to_string()),
                });
            }
        }
    }
}

/// Reads names in one alphabet.
pub(crate) struct Reader {
    label: &'static str,
    kind: Kind,
    /// RAR 4 separates folders with a backslash. In some alphabets letters
    /// contain that byte, so it counts only after decoding.
    backslash: bool,
}

enum Kind {
    Utf8,
    Each(Vec<char>),
    Dos(Vec<char>),
    Web(&'static Encoding),
}

impl Default for Reader {
    fn default() -> Self {
        Self {
            label: UTF8,
            kind: Kind::Utf8,
            backslash: false,
        }
    }
}

impl Reader {
    pub(crate) fn new(encoding: NameEncoding, backslash: bool) -> Result<Self> {
        let NameEncoding::Fixed(label) = encoding else {
            return Ok(Self {
                backslash,
                ..Self::default()
            });
        };
        let dos = |label| {
            let table = DOS.iter().find(|(name, _)| *name == label);
            table.map(|(_, letters)| letters.chars().collect())
        };
        let kind = if label == UTF8 {
            Kind::Utf8
        } else if label == EACH {
            Kind::Each(dos("IBM437").unwrap())
        } else if let Some(table) = dos(label) {
            Kind::Dos(table)
        } else {
            let web = Encoding::for_label_no_replacement(label.as_bytes());
            // UTF-16 has zero bytes, which no name can contain.
            let web = web.filter(|web| web.is_ascii_compatible());
            Kind::Web(web.with_context(|| format!("Unknown alphabet {label}"))?)
        };
        Ok(Self {
            label,
            kind,
            backslash,
        })
    }

    pub(crate) fn encoding(&self) -> NameEncoding {
        NameEncoding::Fixed(self.label)
    }

    /// Nothing if the name does not fit. There are no replacement characters.
    fn read<'a>(&self, name: &'a [u8]) -> Option<Cow<'a, str>> {
        let single = |table: &[char]| {
            let letter = |&b: &u8| match b {
                0..128 => Some(char::from(b)),
                _ => Some(table[usize::from(b) - 128]).filter(|&c| c != '\0'),
            };
            name.iter()
                .map(letter)
                .collect::<Option<_>>()
                .map(Cow::Owned)
        };
        let unicode = || std::str::from_utf8(name).ok().map(Cow::Borrowed);
        let text = match &self.kind {
            Kind::Utf8 => unicode(),
            Kind::Each(table) => unicode().or_else(|| single(table)),
            Kind::Dos(table) => single(table),
            Kind::Web(web) => web.decode_without_bom_handling_and_without_replacement(name),
        }?;
        Some(if self.backslash && text.contains('\\') {
            text.replace('\\', "/").into()
        } else {
            text
        })
    }

    pub(crate) fn fits(&self, name: &[u8]) -> bool {
        self.read(name).is_some()
    }

    /// `marked` names are Unicode, unless that is wrong.
    pub(crate) fn name<'a>(&self, name: &'a [u8], marked: bool) -> Result<Cow<'a, str>> {
        if !is_old(name, marked)
            && let Ok(text) = std::str::from_utf8(name)
        {
            return Ok(text.into());
        }
        self.read(name).with_context(|| self.misfit(name))
    }

    fn misfit(&self, name: &[u8]) -> String {
        let name = name.escape_ascii();
        format!("Name {name} cannot be read as {}", self.label)
    }
}

/// Whether the meaning of a stored name depends on the reading.
pub(crate) fn is_old(name: &[u8], marked: bool) -> bool {
    !name.is_ascii() && !(marked && std::str::from_utf8(name).is_ok())
}

/// The name without what does not count for its length. Refuses a long one
/// before all readings are tried. Hardly any letter is shorter in UTF-8 than in
/// an old alphabet, so such a name would be refused in the end.
pub(crate) fn path(mut name: &[u8]) -> Result<&[u8]> {
    while let Some(rest) = name.strip_prefix(b"./") {
        name = rest;
    }
    while let Some(rest) = name.strip_suffix(b"/") {
        name = rest;
    }
    ensure!(name.len() <= LONGEST, "Invalid path length or depth");
    Ok(name)
}

/// Choose one reading for all names. `hint` is the old alphabet of this PC.
/// If no reading is safe, the most plausible one is returned with its problem.
pub fn decide(names: &[&[u8]], hint: NameEncoding) -> Result<NamesRead> {
    choose(names, hint, false, &Job::default())
}

/// Never uses replacement characters. A name that does not fit is an error.
pub fn decode(name: &[u8], encoding: NameEncoding) -> Result<String> {
    let encoding = match encoding {
        NameEncoding::Auto => decide(&[name], encoding)?.encoding,
        fixed => fixed,
    };
    let reader = Reader::new(encoding, false)?;
    let text = reader.read(name).with_context(|| reader.misfit(name))?;
    Ok(text.into_owned())
}

/// The reader for the old names of an archive, as the job wants it. Tells the
/// job what it found. Folders have to end with a slash here, even if the
/// archive marks them in another way.
pub(crate) fn settle(names: &[&[u8]], backslash: bool, job: &Job) -> Result<Reader> {
    let wanted = job.options.names;
    let reader = Reader::new(wanted, backslash)?;
    if names.is_empty() {
        return Ok(reader);
    }
    for name in names {
        path(name)?;
    }
    if wanted == NameEncoding::Auto {
        let hint = *HINT.lock().unwrap();
        let read = choose(names, hint, backslash, job)?;
        let encoding = read.encoding;
        *job.names.lock().unwrap() = Some(read);
        return Reader::new(encoding, backslash);
    }
    let misfit = names.iter().find(|name| misfits(&reader, name, job));
    job.check()?;
    if let Some(name) = misfit {
        // The archive has changed since the reading was chosen. Offer others.
        let mut read = choose(names, wanted, backslash, job)?;
        let problem = reader.misfit(name);
        read.encoding = wanted;
        read.choices.retain(|choice| choice.encoding != wanted);
        read.choices.push(NameChoice {
            encoding: wanted,
            example: name.escape_ascii().to_string(),
            problem: Some(problem.clone()),
        });
        *job.names.lock().unwrap() = Some(read);
        anyhow::bail!(problem);
    }
    found(&reader, job);
    Ok(reader)
}

/// All old names of the archive fit. Keeps the choices of an earlier guess.
pub(crate) fn found(reader: &Reader, job: &Job) {
    let mut names = job.names.lock().unwrap();
    if names
        .as_ref()
        .is_none_or(|read| read.encoding != reader.encoding())
    {
        *names = Some(NamesRead {
            encoding: reader.encoding(),
            guessed: reader.label != UTF8,
            choices: Vec::new(),
        });
    }
}

/// Also ends a search when the job is cancelled. Check the job after it.
fn misfits(reader: &Reader, name: &[u8], job: &Job) -> bool {
    job.check().is_err() || !reader.fits(name)
}

fn choose(names: &[&[u8]], hint: NameEncoding, backslash: bool, job: &Job) -> Result<NamesRead> {
    let unicode = |name: &&[u8]| std::str::from_utf8(name).is_ok();
    let valid = names.iter().filter(|name| unicode(name)).count();
    if valid == names.len() {
        return Ok(NamesRead {
            encoding: NameEncoding::Fixed(UTF8),
            guessed: false,
            choices: Vec::new(),
        });
    }
    let step = names.len().div_ceil(SAMPLE);
    let mut seen = HashSet::new();
    // The same bytes are the same name in every reading.
    let mut sample: Vec<&[u8]> = names.iter().step_by(step).copied().collect();
    sample.retain(|name| seen.insert(*name));

    let place = match hint {
        NameEncoding::Fixed(label) => PLACES.iter().find(|place| place.0 == label),
        NameEncoding::Auto => None,
    };
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    for name in &sample {
        job.check()?;
        detector.feed(name, false);
        detector.feed(b"\n", false);
    }
    detector.feed(b"", true);
    let guess = |country| detector.guess(country, Utf8Detection::Deny).name();
    // If several readings are equally plausible, the first one counts.
    let mut order = Vec::new();
    let mut guesses = Vec::new();
    if let Some(&(old, windows, country)) = place {
        order.push(old);
        guesses.extend([guess(Some(country.as_bytes())), windows]);
    }
    // How QuarkFold read all old names before.
    order.extend([EACH, "IBM437"]);
    guesses.extend([guess(None), "windows-1252"]);
    // Often right for web pages, but hardly ever for archives.
    guesses.retain(|&label| label != "ISO-8859-2");
    order.extend(&guesses);
    order.extend(READINGS);
    let mut known = HashSet::new();
    order.retain(|&label| {
        let offered = if label == EACH {
            valid > 0
        } else {
            READINGS.contains(&label)
        };
        offered && known.insert(label)
    });

    struct Candidate {
        choice: NameChoice,
        reader: Reader,
        score: i64,
        automatic: bool,
    }
    let example = sample
        .iter()
        .max_by_key(|name| {
            let old = name.iter().filter(|b| !b.is_ascii()).count();
            (name.len() <= 80, old, std::cmp::Reverse(name.len()))
        })
        .unwrap();
    let mut candidates = Vec::new();
    for label in order {
        let encoding = NameEncoding::Fixed(label);
        let reader = Reader::new(encoding, backslash)?;
        let texts = sample.iter().map_while(|name| {
            let going = job.check().is_ok();
            reader.read(name).filter(|_| going)
        });
        let texts: Vec<_> = texts.collect();
        job.check()?;
        if texts.len() < sample.len() {
            continue;
        }
        let mut hash = DefaultHasher::new();
        texts.hash(&mut hash);
        let mut score = 0;
        for (name, text) in sample.iter().zip(&texts) {
            job.check()?;
            score += plausibility(name, text, label);
        }
        candidates.push((
            hash.finish(),
            Candidate {
                score,
                choice: NameChoice {
                    encoding,
                    example: reader.read(example).unwrap().into_owned(),
                    problem: problem(&texts, job)?,
                },
                // chardetng knows how often letters follow each other, but not
                // the alphabets of DOS.
                automatic: label.starts_with("IBM") || label == EACH || guesses.contains(&label),
                reader,
            },
        ));
    }
    // A stable order, so that the first of equal ones stays first. A reading is
    // not right because it is safe, so this counts last.
    candidates.sort_by_key(|(_, c)| {
        std::cmp::Reverse((c.automatic, c.score, c.choice.problem.is_none()))
    });
    // Alphabets that differ only in letters which no name contains.
    let mut texts = HashSet::new();
    candidates.retain(|(text, _)| texts.insert(*text));
    let fits = |c: &Candidate| step == 1 || !names.iter().any(|name| misfits(&c.reader, name, job));
    let best = candidates.iter().position(|(_, c)| fits(c));
    job.check()?;
    // IBM437 has a letter for every byte.
    let best = best.unwrap();
    let best = candidates.remove(best).1.choice;
    let encoding = best.encoding;
    candidates.sort_by_key(|(_, c)| std::cmp::Reverse((c.choice.problem.is_none(), c.score)));
    let others = candidates.into_iter().map(|(_, c)| c.choice);
    Ok(NamesRead {
        encoding,
        guessed: true,
        choices: std::iter::once(best).chain(others).collect(),
    })
}

/// Why these names cannot be used together.
fn problem(names: &[Cow<'_, str>], job: &Job) -> Result<Option<String>> {
    let mut index = Index::checked();
    let limits = Job::default();
    for name in names {
        job.check()?;
        let clean = name.trim_start_matches("./").trim_end_matches('/');
        if clean.is_empty() || clean == "." {
            continue;
        }
        let entry = Entry {
            name: clean.to_owned(),
            size: 0,
            dir: name.ends_with('/'),
        };
        if let Err(error) = index.register(&entry, &limits) {
            return Ok(Some(error.to_string()));
        }
    }
    let folders = index.check_folders(&limits);
    Ok(folders.err().map(|error| error.to_string()))
}

#[derive(Clone, Copy, PartialEq)]
enum Script {
    Latin,
    Greek,
    Cyrillic,
    Hebrew,
    Arabic,
    Thai,
    /// Chinese and Japanese signs, which appear together.
    Han,
    Hangul,
    Other,
}

fn script(c: char) -> Script {
    use Script::*;
    match u32::from(c) {
        // The micro sign and the ordinal signs stand beside digits.
        0xaa | 0xb5 | 0xba => Other,
        ..0x250 | 0x1e00..0x1f00 => Latin,
        0x370..0x400 | 0x1f00..0x2000 => Greek,
        0x400..0x530 => Cyrillic,
        0x590..0x600 => Hebrew,
        0x600..0x780 | 0xfb50..0xfe00 | 0xfe70..0xff00 => Arabic,
        0xe00..0xe80 => Thai,
        0x3005..0x3100 | 0x3400..0xa000 | 0xf900..0xfb00 | 0x20000..0x30000 => Han,
        0x1100..0x1200 | 0xac00..0xd7b0 => Hangul,
        _ => Other,
    }
}

/// Letters that names seldom contain, while the same byte is a common letter in
/// another alphabet.
const RARE: &str = "õÕþÞðÐýÝÿŸËÏÒÌÃŕŔĺĹļĻĘ";
/// Signs that people do write in names.
const SIGNS: &str = "°ºª¿¡«»§–—’‘“”…·€©®";

/// Signs that count like a letter where people write them, as in "n° 3", "2ª",
/// "½ l", "£5" or "80 m²". In another alphabet the same byte is a letter.
/// `left` and `right` are the letters beside it, `short` a word before it that
/// has only one.
fn in_place(c: char, left: char, right: Option<char>, short: bool) -> bool {
    let number = left.is_ascii_digit() || short && "nNMD".contains(left);
    let apart = |c: char| c.is_ascii() && !c.is_ascii_alphabetic();
    match c {
        '°' => number || right.is_some_and(|c| c.is_ascii_digit() || "CF".contains(c)),
        'ª' | 'º' => number,
        '²' => left == 'm',
        '½' | '¼' | '£' => apart(left) && right.is_none_or(apart),
        _ => false,
    }
}

/// How much a decoded name looks like one. Letters count for it. Signs, frames
/// and words with mixed alphabets or letter cases count against it.
fn plausibility(name: &[u8], text: &str, label: &str) -> i64 {
    let unicode = label == EACH && std::str::from_utf8(name).is_ok();
    // Elsewhere these are signs for formulas.
    let greek = unicode || matches!(label, "IBM737" | "windows-1253");
    let ascii = |c: &char| c.is_ascii();
    // Letters of two bytes can take an ordinary letter with them.
    let taken = name.iter().filter(|b| b.is_ascii()).count() - text.chars().filter(ascii).count();
    let mut score = -2 * taken as i64;
    let mut scripts: Vec<Script> = Vec::new();
    // The last two letters of the present word.
    let (mut last, mut before) = (' ', ' ');
    let mut previous = ' ';
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let left = std::mem::replace(&mut previous, c);
        let script = script(c);
        let letter = is_combining_mark(c)
            || c.is_alphabetic()
                && !matches!(c, 'ª' | 'º' | 'µ' | 'ⁿ' | '\u{2b0}'..='\u{2ff}')
                && (greek || script != Script::Greek);
        if !letter {
            let right = chars.peek().copied();
            let inside = last != ' ' && right.is_some_and(char::is_alphabetic);
            score -= match c {
                // Refused in names. In RAR 4 it is a slash by now.
                '\\' => 4,
                '\0'..='\x7f' | '’' => 0,
                _ if in_place(c, left, right, last != ' ' && before == ' ') => -2,
                _ if SIGNS.contains(c) && !inside => 0,
                _ if c.is_control() => 20,
                // Letters that each user defines.
                '\u{e000}'..='\u{f8ff}' => 20,
                '\u{2500}'..='\u{259f}' => 6,
                // Full stops and brackets of East Asia, wide digits and letters.
                '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ffef}' => 0,
                _ => 4,
            };
            scripts.clear();
            (last, before) = (' ', ' ');
            continue;
        }
        if !c.is_ascii() {
            // A letter counts for each of its bytes, or else two wrong ones
            // would beat a single right one.
            score += match script {
                _ if unicode => 2 * c.len_utf8() as i64,
                // Narrow Japanese letters are single bytes, and rare.
                _ if matches!(c, '\u{ff61}'..='\u{ff9f}') => 0,
                Script::Han | Script::Hangul => 4,
                _ if RARE.contains(c) => 1,
                _ => 2,
            };
        }
        let foreign = !(c.is_ascii() && last.is_ascii() && before.is_ascii());
        let mixed = last.is_lowercase() && c.is_uppercase()
            || before.is_uppercase() && last.is_uppercase() && c.is_lowercase()
            // This one follows a vowel.
            || c == 'ß' && !"aeiouäöüAEIOUÄÖÜ".contains(last);
        if foreign && mixed {
            score -= 4;
        }
        (before, last) = (last, c);
        if script != Script::Other && !scripts.contains(&script) {
            if !scripts.is_empty() {
                score -= 8;
            }
            scripts.push(script);
        }
    }
    score
}

#[test]
fn cancel_does_not_wait_for_a_whole_reading() -> Result<()> {
    let names: Vec<_> = (0..500).map(|n| format!("{n}")).collect();
    let names: Vec<_> = names
        .iter()
        .map(|n| [b"\x81", n.as_bytes()].concat())
        .collect();
    let names: Vec<_> = names.iter().map(Vec::as_slice).collect();
    const MANY: usize = 1 << 30;
    let job = Job {
        checks: MANY.into(),
        ..Job::default()
    };
    choose(&names, NameEncoding::Auto, false, &job)?;
    let checks = MANY - job.checks.load(Relaxed);
    let readers = READINGS.map(|label| Reader::new(NameEncoding::Fixed(label), false));
    let readers = readers.into_iter().collect::<Result<Vec<_>>>()?;
    let fitting = readers
        .iter()
        .filter(|reader| reader.fits(names[0]))
        .count();
    // For each name when it is decoded and again when it is scored.
    assert!(checks >= 2 * fitting * names.len(), "{checks}");
    for stop in [1, 700, checks / 2, checks] {
        let job = Job {
            checks: stop.into(),
            ..Job::default()
        };
        let error = choose(&names, NameEncoding::Auto, false, &job).unwrap_err();
        assert_eq!(error.to_string(), "Cancelled", "{stop}");
    }
    Ok(())
}
