use std::path::{Path, PathBuf};

use crate::traits::ExportError;

/// For formats that cannot cycle round-robin takes: the instrument with only
/// the first take (lowest position) of each round-robin set, so the takes
/// don't all sound at once. Zones that are not round-robin are kept. Borrows
/// the instrument when there is nothing to drop.
pub(crate) fn first_takes_only(
    instrument: &crate::model::Instrument,
) -> std::borrow::Cow<'_, crate::model::Instrument> {
    let set_key = |z: &crate::model::Zone| (z.key_low, z.key_high, z.velocity_low, z.velocity_high);
    let mut first_position = std::collections::HashMap::new();
    for zone in instrument.groups.iter().flat_map(|g| &g.zones) {
        if zone.round_robin > 0 {
            let first = first_position
                .entry(set_key(zone))
                .or_insert(zone.round_robin);
            *first = (*first).min(zone.round_robin);
        }
    }
    let keep =
        |z: &crate::model::Zone| z.round_robin == 0 || first_position[&set_key(z)] == z.round_robin;
    if instrument.groups.iter().flat_map(|g| &g.zones).all(keep) {
        return std::borrow::Cow::Borrowed(instrument);
    }
    let mut first = instrument.clone();
    for group in &mut first.groups {
        group.zones.retain(keep);
    }
    std::borrow::Cow::Owned(first)
}

/// `tune_cents` rounded to whole cents, the finest unit most formats take.
pub(crate) fn whole_cents(tune_cents: f64) -> i32 {
    tune_cents.round() as i32
}

/// `tune_cents` split into semitones and the remaining cents, after rounding to
/// whole cents, so 150.6 becomes (1, 51) and -150 becomes (-1, -50).
pub(crate) fn semitones_and_cents(tune_cents: f64) -> (i32, i32) {
    let cents = whole_cents(tune_cents);
    (cents / 100, cents % 100)
}

/// Length of `zone`'s round-robin set: the highest round-robin position among
/// all of the instrument's zones (in any group) with the same key and velocity
/// ranges. Positions are 1-based; a gap (1 and 3) still yields 3.
pub(crate) fn round_robin_length(
    instrument: &crate::model::Instrument,
    zone: &crate::model::Zone,
) -> u8 {
    let range = |z: &crate::model::Zone| (z.key_low, z.key_high, z.velocity_low, z.velocity_high);
    instrument
        .groups
        .iter()
        .flat_map(|group| &group.zones)
        .filter(|other| range(other) == range(zone))
        .map(|other| other.round_robin)
        .max()
        .unwrap_or(zone.round_robin)
        .max(zone.round_robin)
}

/// Escape text for XML element content or a double-quoted attribute value.
pub(crate) fn xml_escape(value: impl std::fmt::Display) -> String {
    let text = value.to_string();
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            // Literal tab and line breaks would become spaces in attribute
            // values, so keep them as character references.
            '\t' => escaped.push_str("&#9;"),
            '\n' => escaped.push_str("&#10;"),
            '\r' => escaped.push_str("&#13;"),
            // XML 1.0 has no way to write the other C0 controls, U+FFFE or
            // U+FFFF, even as references; replace them with a space.
            c if c.is_ascii_control() && c != '\u{7f}' => escaped.push(' '),
            '\u{fffe}' | '\u{ffff}' => escaped.push(' '),
            c => escaped.push(c),
        }
    }
    escaped
}

/// Sanitize a string for use in filenames.
/// Replaces problematic characters with underscores.
pub fn sanitize_filename(name: &str) -> String {
    let result: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect::<String>()
        .trim()
        .trim_start_matches('.')
        .to_string();

    // Prefix Windows reserved names to avoid filesystem errors on Windows.
    if is_windows_reserved(&result) {
        format!("_{result}")
    } else {
        result
    }
}

/// Check if a name matches a Windows reserved device name (case-insensitive).
fn is_windows_reserved(name: &str) -> bool {
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let upper = name.trim().to_uppercase();
    RESERVED.contains(&upper.as_str())
}

/// Build a sample filename from components.
pub fn sample_filename(
    preset_name: &str,
    note_name: &str,
    velocity: u8,
    round_robin: u8,
) -> String {
    let mut name = format!(
        "{}_{}_v{}",
        sanitize_filename(preset_name),
        note_name,
        velocity
    );
    if round_robin > 0 {
        name.push_str(&format!("_rr{}", round_robin));
    }
    name.push_str(".wav");
    name
}

/// Create output directory structure for an export.
pub fn prepare_output_dir(base: &Path, instrument_name: &str) -> std::io::Result<PathBuf> {
    let dir = base.join(sanitize_filename(instrument_name));
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Copy all WAV samples referenced by `instrument` from `source_root`
/// into `export_dir/<samples_subdir>/<zone.sample_path>`.
///
/// Creates intermediate directories as needed. A file already at the
/// destination is replaced, so exporting again picks up re-recorded audio.
/// Files in the export directory that `instrument` doesn't reference are left
/// alone.
///
/// Every sample is checked before the first one is copied: a missing sample is
/// a [`NotFound`](std::io::ErrorKind::NotFound) error, and an absolute path, a
/// `..` component or a link out of `source_root` is a
/// [`PermissionDenied`](std::io::ErrorKind::PermissionDenied) error.
pub fn copy_samples(
    instrument: &crate::model::Instrument,
    source_root: &Path,
    export_dir: &Path,
    samples_subdir: &str,
) -> std::io::Result<()> {
    let samples_dir = export_dir.join(samples_subdir);
    let samples = find_samples(instrument, source_root).map_err(|e| match e {
        ExportError::Io(e) => e,
        e @ ExportError::MissingSample(_) => {
            std::io::Error::new(std::io::ErrorKind::NotFound, e.to_string())
        }
        e => std::io::Error::other(e),
    })?;
    for sample in samples {
        let dst = samples_dir.join(sample.relative);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        replace_with_copy(&sample.source, &dst)?;
    }
    Ok(())
}

/// A sample file that exists inside the source directory.
pub(crate) struct FoundSample<'a> {
    /// The zone's `sample_path`.
    relative: &'a Path,
    /// Canonical path of the file.
    source: PathBuf,
}

/// Locate each unique sample of `instrument` in `source_root`, without writing
/// anything. A sample that isn't there is [`ExportError::MissingSample`]; see
/// [`copy_samples`] for the paths that are refused.
pub(crate) fn find_samples<'a>(
    instrument: &'a crate::model::Instrument,
    source_root: &Path,
) -> Result<Vec<FoundSample<'a>>, ExportError> {
    use std::io::ErrorKind;
    let refused = |message: String| -> Result<Vec<FoundSample<'a>>, ExportError> {
        Err(std::io::Error::new(ErrorKind::PermissionDenied, message).into())
    };

    let canonical_source_root = source_root.canonicalize()?;
    let mut seen = std::collections::HashSet::new();
    let mut samples = Vec::new();

    for zone in instrument.groups.iter().flat_map(|group| &group.zones) {
        let relative = zone.sample_path.as_path();
        if !seen.insert(relative) {
            continue;
        }

        // Reject absolute paths and any path containing `..` components
        // before joining onto export_dir, preventing writes outside it.
        if relative.is_absolute() {
            return refused(format!(
                "sample_path must be relative, got: {}",
                relative.display()
            ));
        }
        if relative
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        {
            return refused(format!(
                "sample_path must not contain `..` components, got: {}",
                relative.display()
            ));
        }

        // Canonicalize to resolve symlinks and verify the file stays within
        // source_root.
        let source = match source_root.join(relative).canonicalize() {
            Ok(source) => source,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Err(ExportError::MissingSample(relative.display().to_string()));
            }
            Err(e) => return Err(e.into()),
        };
        if !source.starts_with(&canonical_source_root) {
            return refused(format!(
                "sample path escapes source root: {} -> {}",
                relative.display(),
                source.display()
            ));
        }
        samples.push(FoundSample { relative, source });
    }
    Ok(samples)
}

/// Copy `src` over `dst` through a temporary file next to `dst`, so that `dst`
/// is never half written, a link at `dst` is replaced instead of followed, and
/// `dst` may even be `src` itself.
fn replace_with_copy(src: &Path, dst: &Path) -> std::io::Result<()> {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let temp = dst.with_file_name(format!(
        ".multisample-copy-{}-{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let result = std::fs::copy(src, &temp).and_then(|_| std::fs::rename(&temp, dst));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rr_zone(keys: (u8, u8), round_robin: u8) -> crate::model::Zone {
        crate::model::Zone {
            sample_path: PathBuf::from("x.wav"),
            root_note: keys.0,
            key_low: keys.0,
            key_high: keys.1,
            velocity_low: 1,
            velocity_high: 127,
            gain_db: 0.0,
            tune_cents: 0.0,
            loop_info: None,
            sample_start: 0,
            sample_end: None,
            round_robin,
        }
    }

    fn rr_group(zones: Vec<crate::model::Zone>) -> crate::model::Group {
        crate::model::Group {
            name: String::new(),
            key_low: 0,
            key_high: 127,
            velocity_low: 1,
            velocity_high: 127,
            zones,
        }
    }

    fn rr_lengths(instrument: &crate::model::Instrument) -> Vec<u8> {
        instrument
            .groups
            .iter()
            .flat_map(|g| &g.zones)
            .map(|z| round_robin_length(instrument, z))
            .collect()
    }

    #[test]
    fn round_robin_sets_are_per_key_and_velocity_range() {
        let instrument = crate::model::Instrument::builder("RR")
            .group(rr_group(vec![
                rr_zone((0, 59), 1),
                rr_zone((0, 59), 2),
                rr_zone((0, 59), 3),
                rr_zone((60, 127), 1),
                rr_zone((60, 127), 2),
            ]))
            .build();
        assert_eq!(rr_lengths(&instrument), [3, 3, 3, 2, 2]);
    }

    #[test]
    fn round_robin_set_can_span_groups() {
        // The common "one group per round-robin take" layout.
        let instrument = crate::model::Instrument::builder("RR")
            .group(rr_group(vec![rr_zone((0, 127), 1)]))
            .group(rr_group(vec![rr_zone((0, 127), 2)]))
            .build();
        assert_eq!(rr_lengths(&instrument), [2, 2]);
    }

    #[test]
    fn first_takes_only_keeps_one_take_per_set() {
        // Set A on keys 0-59 at positions 1-3, split across two groups; set B on
        // keys 60-127 with a gap (2 and 3, no 1); a plain zone with position 0.
        let instrument = crate::model::Instrument::builder("RR")
            .group(rr_group(vec![
                rr_zone((0, 59), 1),
                rr_zone((0, 59), 3),
                rr_zone((60, 127), 3),
            ]))
            .group(rr_group(vec![
                rr_zone((0, 59), 2),
                rr_zone((60, 127), 2),
                rr_zone((0, 127), 0),
            ]))
            .build();
        let kept: Vec<Vec<(u8, u8)>> = first_takes_only(&instrument)
            .groups
            .iter()
            .map(|g| g.zones.iter().map(|z| (z.key_low, z.round_robin)).collect())
            .collect();
        assert_eq!(kept, [vec![(0, 1)], vec![(60, 2), (0, 0)]]);

        let plain = crate::model::Instrument::builder("Plain")
            .group(rr_group(vec![rr_zone((0, 127), 0)]))
            .build();
        assert!(matches!(
            first_takes_only(&plain),
            std::borrow::Cow::Borrowed(_)
        ));
    }

    #[test]
    fn tuning_rounds_to_whole_cents_before_splitting() {
        assert_eq!(whole_cents(2.0), 2);
        assert_eq!(whole_cents(12.7), 13);
        assert_eq!(whole_cents(-12.7), -13);
        assert_eq!(semitones_and_cents(150.6), (1, 51));
        assert_eq!(semitones_and_cents(-150.0), (-1, -50));
        // Rounding first keeps the cents part inside -99..=99.
        assert_eq!(semitones_and_cents(99.6), (1, 0));
        assert_eq!(semitones_and_cents(-99.6), (-1, 0));
    }

    #[test]
    fn round_robin_length_uses_highest_position() {
        let gap = crate::model::Instrument::builder("RR")
            .group(rr_group(vec![rr_zone((0, 127), 1), rr_zone((0, 127), 3)]))
            .build();
        assert_eq!(rr_lengths(&gap), [3, 3]);
        let lone = crate::model::Instrument::builder("RR")
            .group(rr_group(vec![rr_zone((0, 127), 1)]))
            .build();
        assert_eq!(rr_lengths(&lone), [1]);
    }

    #[test]
    fn xml_escape_covers_markup_characters() {
        assert_eq!(
            xml_escape(r#"Keys & Pads <"live"> 'x'"#),
            "Keys &amp; Pads &lt;&quot;live&quot;&gt; &apos;x&apos;"
        );
        assert_eq!(xml_escape("C4_v127.wav"), "C4_v127.wav");
    }

    #[test]
    fn xml_escape_handles_control_characters() {
        assert_eq!(xml_escape("a\tb\nc\rd"), "a&#9;b&#10;c&#13;d");
        assert_eq!(xml_escape("a\u{0}b\u{1b}c\u{ffff}d"), "a b c d");
        // DEL and C1 controls are legal XML 1.0 characters.
        assert_eq!(xml_escape("a\u{7f}\u{85}b"), "a\u{7f}\u{85}b");
    }

    #[test]
    fn sanitize_basic() {
        assert_eq!(sanitize_filename("Hello World"), "Hello World");
        assert_eq!(sanitize_filename("foo/bar:baz"), "foo_bar_baz");
        assert_eq!(sanitize_filename("a*b?c"), "a_b_c");
    }

    #[test]
    fn sanitize_strips_leading_dots() {
        assert_eq!(sanitize_filename(".."), "");
        assert_eq!(sanitize_filename("."), "");
        assert_eq!(sanitize_filename(".hidden"), "hidden");
        assert_eq!(sanitize_filename("my.instrument"), "my.instrument");
    }

    #[test]
    fn sanitize_strips_traversal_with_slashes() {
        // Slashes become underscores, then leading dots are stripped
        assert_eq!(sanitize_filename("../../etc"), "_.._etc");
        assert_eq!(sanitize_filename("foo/../bar"), "foo_.._bar");
    }

    #[test]
    fn sanitize_windows_reserved_names() {
        assert_eq!(sanitize_filename("CON"), "_CON");
        assert_eq!(sanitize_filename("con"), "_con");
        assert_eq!(sanitize_filename("AUX"), "_AUX");
        assert_eq!(sanitize_filename("NUL"), "_NUL");
        assert_eq!(sanitize_filename("COM1"), "_COM1");
        assert_eq!(sanitize_filename("LPT9"), "_LPT9");
        // Not reserved
        assert_eq!(sanitize_filename("CONSOLE"), "CONSOLE");
        assert_eq!(sanitize_filename("auxiliary"), "auxiliary");
    }

    #[test]
    fn sample_filename_format() {
        assert_eq!(
            sample_filename("Init Patch", "C4", 127, 0),
            "Init Patch_C4_v127.wav"
        );
        assert_eq!(sample_filename("Bass", "A2", 64, 1), "Bass_A2_v64_rr1.wav");
    }

    #[test]
    fn copy_samples_basic() {
        use crate::model::{Group, Instrument, Zone};

        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        let export = tmp.path().join("export");
        std::fs::create_dir_all(source.join("Init")).unwrap();
        std::fs::write(source.join("Init/C4_v127.wav"), b"RIFF fake wav").unwrap();

        let inst = Instrument::builder("Test")
            .group(Group {
                name: "Init v127".into(),
                key_low: 0,
                key_high: 127,
                velocity_low: 0,
                velocity_high: 127,
                zones: vec![Zone {
                    sample_path: PathBuf::from("Init/C4_v127.wav"),
                    root_note: 60,
                    key_low: 54,
                    key_high: 66,
                    velocity_low: 0,
                    velocity_high: 127,
                    gain_db: 0.0,
                    tune_cents: 0.0,
                    loop_info: None,
                    sample_start: 0,
                    sample_end: None,
                    round_robin: 0,
                }],
            })
            .build();

        copy_samples(&inst, &source, &export, "samples").unwrap();

        let dst = export.join("samples/Init/C4_v127.wav");
        assert!(dst.exists());
        assert_eq!(std::fs::read(&dst).unwrap(), b"RIFF fake wav");

        // Calling again should not error
        copy_samples(&inst, &source, &export, "samples").unwrap();
    }

    /// Helper that builds a single-zone `Instrument` with the given sample path.
    fn inst_with_path(sample_path: PathBuf) -> crate::model::Instrument {
        use crate::model::{Group, Instrument, Zone};
        Instrument::builder("Test")
            .group(Group {
                name: "g".into(),
                key_low: 0,
                key_high: 127,
                velocity_low: 0,
                velocity_high: 127,
                zones: vec![Zone {
                    sample_path,
                    root_note: 60,
                    key_low: 0,
                    key_high: 127,
                    velocity_low: 0,
                    velocity_high: 127,
                    gain_db: 0.0,
                    tune_cents: 0.0,
                    loop_info: None,
                    sample_start: 0,
                    sample_end: None,
                    round_robin: 0,
                }],
            })
            .build()
    }

    #[test]
    fn copy_samples_rejects_dotdot_component() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        let export = tmp.path().join("export");
        std::fs::create_dir_all(&source).unwrap();

        let inst = inst_with_path(PathBuf::from("../escape.wav"));
        let err = copy_samples(&inst, &source, &export, "samples").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn copy_samples_rejects_absolute_sample_path() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        let export = tmp.path().join("export");
        std::fs::create_dir_all(&source).unwrap();

        let inst = inst_with_path(PathBuf::from("/etc/passwd"));
        let err = copy_samples(&inst, &source, &export, "samples").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn copy_samples_rejects_symlink_escape() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        let export = tmp.path().join("export");
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.wav"), b"secret").unwrap();

        // Create a symlink inside source that points outside source_root.
        std::os::unix::fs::symlink(&outside, source.join("link")).unwrap();

        let inst = inst_with_path(PathBuf::from("link/secret.wav"));
        let err = copy_samples(&inst, &source, &export, "samples").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
    }
}
