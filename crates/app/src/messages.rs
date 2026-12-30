//! Translate finished messages at display time. The engine and the job history
//! keep English, so a language change applies to text that is already on screen.
//! Anything unrecognized stays exactly as written.
use super::*;

mod tables;
use tables::*;

const DAMAGE: &str = "The archive data is damaged or invalid.";
const UNREADABLE: &str = "This file is not a readable archive. It may be damaged or incomplete.";
const CUT_OFF: &str = "The archive is incomplete or damaged. Copy or download it again.";
const METHOD: &str = "The archive uses a compression method that QuarkFold cannot read.";
const MEMORY: &str = "This archive needs more memory than QuarkFold allows, or it is damaged.";
const RAR_PASSWORD: &str =
    "QuarkFold opens password-protected RAR archives only in the newer RAR 5 format.";
const RAR_FEATURE: &str = "This RAR archive uses a feature that QuarkFold cannot read.";
const SPLIT: &str =
    "This is one part of a split archive. Open the first part and keep all parts in one folder.";
const RECOVERY: &str = "The recovery file is incomplete or damaged.";
const IN_USE: &str = "The file is in use by another program.";
const NO_SPACE: &str = "There is not enough free space.";
const DENIED: &str = "Access was denied.";
const SKIPPED: &str = "Skipped {0} links · {1}";
const SKIPPED_MORE: &str = "Showing the first 20 skipped links.";
// Its last field is a duration, so the last " in " ends the file name.
const RECOVERY_SAVED: &str = "Saved recovery records to {0} in {1}";

pub fn translate(ctx: &Context, message: &str) -> String {
    if locale::english(ctx) {
        return match summary(message) {
            Some(plain) => format!("{plain}\n{message}"),
            None => message.to_owned(),
        };
    }
    // Below the first line of this report are paths, then at most one note.
    if let Some((head, paths)) = message.split_once('\n')
        && !splits(SKIPPED, head).is_empty()
    {
        let mut lines = vec![chain(ctx, head)];
        lines.extend(paths.split('\n').enumerate().map(|(n, line)| {
            if n == 20 && line == SKIPPED_MORE {
                tr(ctx, line).to_owned()
            } else {
                line.to_owned()
            }
        }));
        return lines.join("\n");
    }
    let text = message
        .split('\n')
        .map(|line| chain(ctx, line))
        .collect::<Vec<_>>()
        .join("\n");
    match summary(message) {
        Some(key) => format!("{}\n{text}", tr(ctx, key)),
        None => text,
    }
}

/// The status line also holds plain catalog labels.
pub fn status(ctx: &Context, message: &str) -> String {
    let label = tr(ctx, message);
    if label == message {
        translate(ctx, message)
    } else {
        label.to_owned()
    }
}

// Messages of the system and of the format libraries are never rewritten.
// Name the common causes above them, as for internal structure checks.
fn summary(message: &str) -> Option<&'static str> {
    // Paths follow the first line of this report.
    if let Some((head, _)) = message.split_once('\n')
        && !splits(SKIPPED, head).is_empty()
    {
        return None;
    }
    if let Some(&(_, plain)) = WITHIN.iter().find(|(known, _)| message.contains(known)) {
        return Some(plain);
    }
    // 7Z prints a cause as data: Io(Custom { kind: Other, error: "Reading a: ..." }, "").
    let cause = message
        .split_once(", error: \"")
        .and_then(|(_, rest)| rest.split_once("\" }"))
        .map_or(message, |(cause, _)| cause);
    // The last cause of a chain, and not a name that reads like one.
    let last = |known: &str| {
        cause.strip_suffix(known).is_some_and(|head| {
            head.is_empty()
                || head.strip_suffix(": ").is_some_and(|head| {
                    let before = head.rsplit(": ").next().unwrap_or(head);
                    !ENGINE.contains(&format!("{before}: {{0}}").as_str())
                })
        })
    };
    if let Some(&(_, plain)) = LAST.iter().find(|(known, _)| last(known)) {
        return Some(plain);
    }
    if DAMAGED.iter().any(|known| last(known)) {
        return Some(DAMAGE);
    }
    // Some libraries print the system error as data instead of as text.
    let code = match message.split_once("Os { code: ") {
        Some((_, rest)) => rest.split_once(',')?.0,
        None => message.strip_suffix(')')?.rsplit_once("(os error ")?.1,
    };
    let code: i32 = code.parse().ok()?;
    #[cfg(windows)]
    let key = match code {
        5 => DENIED,
        32 | 33 => IN_USE,
        39 | 112 => NO_SPACE,
        // The end of a QFold archive names a place before its start.
        131 => CUT_OFF,
        _ => return None,
    };
    #[cfg(not(windows))]
    let key = match code {
        13 => DENIED,
        16 | 26 => IN_USE,
        28 => NO_SPACE,
        _ => return None,
    };
    Some(key)
}

// Errors are printed as "context: cause". Translate the parts that are known.
fn chain(ctx: &Context, message: &str) -> String {
    for (at, separator) in message.match_indices(": ") {
        // What follows such a head is a name, even if it reads like a message. The
        // head can itself be the cause in a message that is recognized as a whole.
        let head = message[..at].rsplit(": ").next().unwrap_or_default();
        if ENGINE.contains(&format!("{head}: {{0}}").as_str()) {
            break;
        }
        // The cause in such a head goes on behind it and is translated as a whole.
        let goes_on = |key: &&str| !splits(key, &message[..at]).is_empty();
        if APP_WITH_CAUSE.iter().any(goes_on) {
            continue;
        }
        if let Some(head) = known(ctx, &message[..at], true) {
            let tail = chain(ctx, &message[at + separator.len()..]);
            // Prepared Arabic is in display order: the first part goes on the right.
            return if locale::rtl(ctx) {
                format!("{tail} :{head}")
            } else {
                format!("{head}{separator}{tail}")
            };
        }
    }
    known(ctx, message, false).unwrap_or_else(|| message.to_owned())
}

fn known(ctx: &Context, message: &str, before_cause: bool) -> Option<String> {
    let context: &[&str] = if before_cause { ENGINE_CONTEXT } else { &[] };
    let (key, mut fields) = [ENGINE, context, APP, APP_WITH_CAUSE, locale::OPEN_ERRORS]
        .into_iter()
        .flatten()
        .filter_map(|&key| Some((key, fields(ctx, key, message)?)))
        // A prefix that wraps another message comes first, else the most fixed text.
        .max_by_key(|(key, fields)| {
            let values: usize = fields.iter().map(|s| s.len()).sum();
            (
                APP_WITH_CAUSE.contains(key),
                message.len() - values,
                *key == message,
            )
        })?;
    let cause;
    if APP_WITH_CAUSE.contains(&key)
        && let Some(last) = fields.last_mut()
    {
        cause = chain(ctx, last);
        *last = &cause;
    }
    Some(locale::render(ctx, key, &fields))
}

/// The values of the numbered fields, if the message fits the template in one
/// way only. A file name can contain the words between two fields.
fn fields<'a>(ctx: &Context, key: &str, message: &'a str) -> Option<Vec<&'a str>> {
    let mut found = splits(key, message);
    if found.len() > 1 {
        if key == RECOVERY_SAVED {
            found.drain(..found.len() - 1);
        } else if APP_WITH_CAUSE.contains(&key) {
            found.retain(|values| values.last().is_some_and(|&last| chain(ctx, last) != last));
        }
    }
    found.pop().filter(|_| found.is_empty())
}

/// Every way to read the message as this template.
fn splits<'a>(template: &str, message: &'a str) -> Vec<Vec<&'a str>> {
    let mut parts = template.split('{');
    let Some(rest) = parts.next().and_then(|head| message.strip_prefix(head)) else {
        return Vec::new();
    };
    let Some(parts) = parts
        .map(|part| {
            let (index, literal) = part.split_once('}')?;
            Some((index.parse::<usize>().ok()?, literal))
        })
        .collect::<Option<Vec<_>>>()
    else {
        return Vec::new();
    };
    let mut found = Vec::new();
    if !parts.is_empty() {
        split(&parts, rest, &mut Vec::new(), &mut found);
    } else if rest.is_empty() {
        found.push(Vec::new());
    }
    found
}

fn split<'a>(
    parts: &[(usize, &str)],
    rest: &'a str,
    values: &mut Vec<(usize, &'a str)>,
    found: &mut Vec<Vec<&'a str>>,
) {
    let (index, literal) = parts[0];
    if parts.len() == 1 {
        if let Some(value) = rest.strip_suffix(literal).filter(|value| !value.is_empty()) {
            let mut all = values.clone();
            all.push((index, value));
            all.sort_unstable_by_key(|(index, _)| *index);
            found.push(all.into_iter().map(|(_, value)| value).collect());
        }
        return;
    }
    for (end, _) in rest.char_indices().skip(1) {
        if rest[end..].starts_with(literal) {
            values.push((index, &rest[..end]));
            split(&parts[1..], &rest[end + literal.len()..], values, found);
            values.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANGUAGES: [&str; 4] = ["ar", "es", "fr", "de"];

    /// All Rust sources below a folder, with every format field written as {}.
    fn source(folder: &str) -> String {
        fn read(path: &Path, text: &mut String) {
            for entry in fs::read_dir(path).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if !path.ends_with("messages") {
                        read(&path, text);
                    }
                } else if path.extension().is_some_and(|e| e == "rs")
                    && !path.ends_with("messages.rs")
                {
                    text.push_str(&fs::read_to_string(path).unwrap());
                }
            }
        }
        let mut text = String::new();
        read(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join(folder),
            &mut text,
        );
        let mut joined = String::new();
        for (i, part) in text.replace("\r\n", "\n").split("\\\n").enumerate() {
            joined.push_str(if i == 0 { part } else { part.trim_start() });
        }
        blank_fields(&joined)
    }

    fn blank_fields(text: &str) -> String {
        let mut parts = text.split('{');
        let mut out = parts.next().unwrap().to_owned();
        for part in parts {
            out.push('{');
            match part.split_once('}') {
                Some((field, tail)) if !field.contains(['"', '\n', ' ']) => {
                    out.push('}');
                    out.push_str(tail);
                }
                _ => out.push_str(part),
            }
        }
        out
    }

    #[test]
    fn every_recognized_message_still_exists_in_the_source() {
        let engine = source("../engine/src");
        let app = source("src");
        for (text, keys) in [
            (&engine, ENGINE),
            (&engine, ENGINE_CONTEXT),
            (&engine, DAMAGED),
            (&engine, PHASES),
            (&app, APP),
            (&app, APP_WITH_CAUSE),
        ] {
            for key in keys {
                let literal = format!("\"{}\"", blank_fields(key));
                assert!(text.contains(&literal), "reworded or removed: {key}");
            }
        }
    }

    #[test]
    fn every_message_is_translated_and_keeps_its_values() {
        let ctx = Context::default();
        for code in LANGUAGES {
            locale::set_language(&ctx, code);
            for key in PHASES {
                assert_ne!(tr(&ctx, key), *key, "{code}");
            }
            for &key in [ENGINE, APP, APP_WITH_CAUSE].into_iter().flatten() {
                let mut message = key.to_owned();
                let mut values = Vec::new();
                for n in 0..5 {
                    let field = format!("{{{n}}}");
                    if message.contains(&field) {
                        let value = format!("«{n} ملف.zip»");
                        message = message.replace(&field, &value);
                        values.push(value);
                    }
                }
                let shown = translate(&ctx, &message);
                assert_ne!(shown, message, "{code} / {key}");
                for value in values {
                    assert_eq!(shown.matches(&value).count(), 1, "{code} / {key}: {shown}");
                }
            }
        }
    }

    /// Without its own line in the table, only the start of such a note is translated.
    #[test]
    fn every_reason_to_keep_an_archive_is_translated_behind_the_result() {
        let app = source("src");
        let notes: BTreeSet<_> = app
            .split('"')
            .filter(|text| text.starts_with("The archive stays. ") && !text.contains('{'))
            .filter(|&text| text != "The archive stays. No reason.")
            .collect();
        assert!(notes.len() >= 9, "{notes:?}");
        let ctx = Context::default();
        for code in LANGUAGES {
            locale::set_language(&ctx, code);
            for note in &notes {
                assert_ne!(tr(&ctx, note), *note, "{code}");
                let shown = translate(&ctx, &format!("Extracted 5 items in 1 s   ·   {note}"));
                assert!(shown.contains(tr(&ctx, note)), "{code}: {shown}");
            }
        }
    }

    #[test]
    fn entries_that_no_format_can_restore_are_named_in_every_language() {
        let ctx = Context::default();
        for code in LANGUAGES {
            locale::set_language(&ctx, code);
            for message in [
                "Unsupported ZIP special entry \"pipe\"",
                "Unsupported 7Z special entry \"pipe\"",
                "Unsupported RAR special entry \"pipe\"",
                "Unsupported sparse TAR file \"disk.img\"",
                "Unsupported global TAR value \"path\"",
                "Unsupported global TAR header between a record and its file",
                "Contradictory PAX values for \"a.txt\"",
                "TAR name or metadata record is larger than 1 MiB",
            ] {
                let shown = translate(&ctx, message);
                assert!(!shown.contains(&message[..12]), "{code}: {shown}");
            }
        }
    }

    #[test]
    fn unknown_messages_and_english_stay_exactly_as_written() {
        let ctx = Context::default();
        let samples = [
            "Duplicate path: a.txt",
            "Destination already exists: C:\\x: y",
            "Duplicate path: Invalid Data",
            "Incorrect password or damaged encrypted archive",
        ];
        for message in samples {
            assert_eq!(translate(&ctx, message), message);
        }
        for code in LANGUAGES {
            locale::set_language(&ctx, code);
            for message in [
                "",
                "Cancelled by the server",
                "Destination already exists",
                "Open folder",
                "C:\\Reading lists: The system cannot find the file specified. (os error 2)",
                "Source changed during compressio: a.txt",
            ] {
                assert_eq!(translate(&ctx, message), message, "{code}");
            }
        }
    }

    #[test]
    fn causes_and_system_messages_keep_their_full_detail() {
        let ctx = Context::default();
        locale::set_language(&ctx, "fr");
        assert_eq!(
            translate(&ctx, "Reading a: b.txt: unexpected end of file"),
            format!(
                "{}\nLecture de a: b.txt: unexpected end of file",
                tr(&ctx, CUT_OFF)
            )
        );
        assert_eq!(
            translate(&ctx, "Reading docs/a.txt: Invalid QFold record"),
            format!(
                "{}\nLecture de docs/a.txt: Invalid QFold record",
                tr(&ctx, DAMAGE)
            )
        );
        assert_eq!(
            translate(&ctx, "Reading link C:\\a: Cancelled"),
            "Lecture du lien C:\\a: Annulé"
        );
        #[cfg(windows)]
        for (code, key) in [(5, DENIED), (32, IN_USE), (112, NO_SPACE)] {
            let raw = format!("Message système. (os error {code})");
            assert_eq!(translate(&ctx, &raw), format!("{}\n{raw}", tr(&ctx, key)));
        }
        assert_eq!(
            translate(
                &ctx,
                "The archive was saved, but without its repair file: Destination already exists: D:\\a.qfr"
            ),
            "L’archive a été enregistrée, mais sans son fichier de réparation : La destination existe déjà : D:\\a.qfr"
        );
        assert_eq!(
            translate(
                &ctx,
                "The archive was saved, but without its repair file: Cannot save D:\\a.qfr: Message système. (os error 1224)"
            ),
            "L’archive a été enregistrée, mais sans son fichier de réparation : Impossible d’enregistrer D:\\a.qfr: Message système. (os error 1224)"
        );
        assert_eq!(
            translate(
                &ctx,
                "The archive is damaged in 2 places. All can be repaired."
            ),
            tr(
                &ctx,
                "The archive is damaged in {0} places. All can be repaired."
            )
            .replace("{0}", "2")
        );
        assert_eq!(
            translate(&ctx, "Cannot use checkpoint folder D:\\c. Cancelled"),
            "Impossible d’utiliser le dossier de points de reprise D:\\c. Annulé"
        );
        assert_eq!(
            translate(
                &ctx,
                "Skipped 2 links · 1 B to 2 B   ·   Ratio 3%   ·   4 s\nC:\\Cancelled"
            ),
            "Liens ignorés : 2 · 1 B à 2 B   ·   Ratio 3%   ·   4 s\nC:\\Cancelled"
        );
    }

    /// Texts that damaged, locked and unusual files really produce.
    #[test]
    fn common_failures_get_a_plain_sentence_in_every_language() {
        let ctx = Context::default();
        let samples = [
            ("invalid Zip archive: Could not find EOCD", UNREADABLE),
            (
                "invalid Zip archive: Could not find EOCD: Invalid checksum",
                UNREADABLE,
            ),
            ("BadSignature([88, 88, 88, 88, 88, 88])", UNREADABLE),
            ("invalid gzip header", UNREADABLE),
            ("not a RAR archive", UNREADABLE),
            ("invalid CAB signature", UNREADABLE),
            ("Reading a/b.bin: incomplete deflate stream", CUT_OFF),
            (r#"Other("next header offset out of range")"#, CUT_OFF),
            (
                r#"Io(Error { kind: UnexpectedEof, message: "failed to fill whole buffer" }, "")"#,
                CUT_OFF,
            ),
            ("Invalid indexed QFold trailer", CUT_OFF),
            ("Incomplete entry: photos/copy.txt", CUT_OFF),
            ("the RAR archive ends early", CUT_OFF),
            (
                "corrupt gzip stream does not have a matching checksum",
                DAMAGE,
            ),
            (
                r#"Io(Custom { kind: Other, error: "Reading a: ChecksumVerificationFailed" }, "")"#,
                DAMAGE,
            ),
            ("Reading a: Invalid checksum", DAMAGE),
            (
                "Reading a.txt: compression method not supported: 97",
                METHOD,
            ),
            ("needed memory too big for mem_limit_kb", MEMORY),
            ("unsupported RAR feature: encrypted headers", RAR_PASSWORD),
            (
                "Reading a.txt: unsupported RAR feature: encrypted data",
                RAR_PASSWORD,
            ),
            (
                "unsupported RAR feature: dictionary larger than 4 GiB",
                RAR_FEATURE,
            ),
            ("volume 2 of the set is missing", SPLIT),
            ("this is not the first volume of the set", SPLIT),
            (
                "Reading a.qfr: Truncated recovery header: failed to fill whole buffer",
                RECOVERY,
            ),
            (r#"Other("Cannot handle next_header_size")"#, CUT_OFF),
            ("truncated LZIP member header", CUT_OFF),
            ("Incomplete LZ4 frame", CUT_OFF),
            (
                r#"Io(Custom { kind: Other, error: "Reading a: dist overflow" }, "")"#,
                DAMAGE,
            ),
            (
                r#"Io(Custom { kind: Other, error: "dist overflow" }, "")"#,
                DAMAGE,
            ),
            ("Reading a: corrupt deflate stream", DAMAGE),
            (
                "Reading a: File is larger than its declared uncompressed size",
                DAMAGE,
            ),
            ("Reading a: Data corruption detected", DAMAGE),
            ("bzip2: invalid data", DAMAGE),
            ("DecompressionError(OffsetOutOfBounds)", DAMAGE),
            ("XZ block header CRC32 mismatch", DAMAGE),
            ("index CRC32 mismatch", DAMAGE),
            ("corrupted input data (LZMA2:0)", DAMAGE),
            ("LZIP data size mismatch", DAMAGE),
            ("Unexpected data after TAR marker", DAMAGE),
        ];
        for code in ["en", "ar", "es", "fr", "de"] {
            locale::set_language(&ctx, code);
            for (message, plain) in samples {
                let shown = translate(&ctx, message);
                let (first, detail) = shown.split_once('\n').expect(message);
                assert_eq!(first, tr(&ctx, plain), "{code} / {message}");
                assert_eq!(first == plain, code == "en", "{code} / {plain}");
                // The technical text stays, apart from the parts that are translated.
                if code == "en" {
                    assert_eq!(detail, message);
                }
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn system_failures_get_a_plain_sentence_in_english() {
        let ctx = Context::default();
        for (message, plain) in [
            ("a.zip: Access is denied. (os error 5)", DENIED),
            (
                r#"Io(Os { code: 32, kind: Uncategorized, message: "in use" }, "Encode entries")"#,
                IN_USE,
            ),
            ("Disk full. (os error 112)", NO_SPACE),
            ("Negative seek. (os error 131)", CUT_OFF),
        ] {
            assert_eq!(translate(&ctx, message), format!("{plain}\n{message}"));
        }
    }

    #[test]
    fn names_containing_template_words_are_not_split() {
        let ctx = Context::default();
        for code in LANGUAGES {
            locale::set_language(&ctx, code);
            for message in [
                "Unsafe symbolic link docs/how to do.txt to ../x",
                "Unsafe symbolic link a to b to in in c",
            ] {
                assert_eq!(translate(&ctx, message), message, "{code}");
            }
        }
        locale::set_language(&ctx, "de");
        assert_eq!(
            translate(&ctx, "Unsafe symbolic link docs/a.txt to ../x"),
            "Unsichere symbolische Verknüpfung docs/a.txt auf ../x"
        );
        assert_eq!(
            translate(
                &ctx,
                "Saved recovery records to backup in 2024.qfr in 1.23 s"
            ),
            locale::render(&ctx, RECOVERY_SAVED, &["backup in 2024.qfr", "1.23 s"])
        );
        assert_eq!(
            translate(
                &ctx,
                r"Cannot use checkpoint folder D:\Dr. Smith\cp. Expected a checkpoint directory"
            ),
            r"Prüfpunktordner D:\Dr. Smith\cp kann nicht verwendet werden. Ein Prüfpunktordner wurde erwartet"
        );
        // Without a known cause there is no telling where the path ends.
        let raw = r"Cannot use checkpoint folder D:\Dr. Smith\cp. Something else";
        assert_eq!(translate(&ctx, raw), raw);
    }

    #[test]
    fn names_that_read_like_messages_stay_untouched() {
        let ctx = Context::default();
        locale::set_language(&ctx, "fr");
        for (message, shown) in [
            (
                "Source changed during compression: Cancelled",
                "La source a changé pendant la compression : Cancelled",
            ),
            (
                "Source length changed: Cancelled",
                "La longueur de la source a changé : Cancelled",
            ),
            (
                "Reading a: Source changed during compression: Reading b",
                "Lecture de a: La source a changé pendant la compression : Reading b",
            ),
        ] {
            assert_eq!(translate(&ctx, message), shown);
        }
        let mut report = "Skipped 21 links · 1 B to 2 B   ·   Ratio 3%   ·   4 s".to_owned();
        let paths = "\nCancelled\nReading a: Cancelled".to_owned() + &"\nCancelled".repeat(18);
        report += &paths;
        report += "\nShowing the first 20 skipped links.";
        assert_eq!(
            translate(&ctx, &report),
            format!(
                "Liens ignorés : 21 · 1 B à 2 B   ·   Ratio 3%   ·   4 s{paths}\n{}",
                tr(&ctx, SKIPPED_MORE)
            )
        );
        let short = "Skipped 1 links · 1 B to 2 B   ·   Ratio 3%   ·   4 s\nTruncated chunk";
        assert!(translate(&ctx, short).ends_with("\nTruncated chunk"));
        assert!(!translate(&ctx, short).contains(tr(&ctx, DAMAGE)));
    }

    #[test]
    fn arabic_puts_the_context_on_the_right() {
        let ctx = Context::default();
        locale::set_language(&ctx, "ar");
        assert_eq!(
            translate(&ctx, "Reading a.txt: Cancelled"),
            format!(
                "{} :{}",
                tr(&ctx, "Cancelled"),
                locale::render(&ctx, "Reading {0}", &["a.txt"])
            )
        );
        assert_eq!(
            translate(&ctx, "Reading a.txt: Cancelled"),
            "ﻰﻐﻠﻣ :a.txt ﺓﺀﺍﺮﻗ"
        );
    }
}
