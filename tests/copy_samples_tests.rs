//! Exports must carry the current audio: re-exporting under the same name
//! replaces the copied samples, and a missing sample is an error.

use multisample_formats::traits::ExportError;
use multisample_formats::util::copy_samples;
use multisample_formats::{
    ExportFormat, ExporterRegistry, Group, Instrument, Sf2Exporter, SfzExporter, WavBundleExporter,
    Zone,
};
use std::path::{Path, PathBuf};

fn instrument(samples: &[&str]) -> Instrument {
    let zones = samples
        .iter()
        .map(|sample| Zone {
            sample_path: sample.into(),
            root_note: 60,
            key_low: 0,
            key_high: 127,
            velocity_low: 1,
            velocity_high: 127,
            gain_db: 0.0,
            tune_cents: 0.0,
            loop_info: None,
            sample_start: 0,
            sample_end: None,
            round_robin: 0,
        })
        .collect();
    Instrument::builder("Synth")
        .group(Group {
            name: "Main".into(),
            key_low: 0,
            key_high: 127,
            velocity_low: 1,
            velocity_high: 127,
            zones,
        })
        .build()
}

fn registry() -> ExporterRegistry {
    let mut registry = ExporterRegistry::new();
    registry.register(Box::new(SfzExporter));
    registry.register(Box::new(WavBundleExporter));
    registry.register(Box::new(Sf2Exporter));
    registry
}

/// `<tmp>/source` with one take of `Init/C4_v127.wav`, and `<tmp>/exports`.
fn recorded(tmp: &Path, audio: &[u8]) -> (PathBuf, PathBuf) {
    let source = tmp.join("source");
    std::fs::create_dir_all(source.join("Init")).unwrap();
    std::fs::write(source.join("Init/C4_v127.wav"), audio).unwrap();
    (source, tmp.join("exports"))
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn exporting_again_replaces_the_audio() {
    let tmp = tempfile::tempdir().unwrap();
    let instrument = instrument(&["Init/C4_v127.wav"]);
    for format in [ExportFormat::Sfz, ExportFormat::WavBundle] {
        // Same length, so nothing but the content tells the takes apart.
        for audio in [b"first take ", b"second take"] {
            let (source, exports) = recorded(tmp.path(), audio);
            let dir = registry()
                .export_single(&instrument, format, &source, &exports)
                .unwrap();
            let copied = std::fs::read(dir.join("samples/Init/C4_v127.wav")).unwrap();
            assert_eq!(copied, audio, "{format:?}");
            assert_eq!(files_in(&dir.join("samples/Init")), ["C4_v127.wav"]);
        }
    }
}

#[test]
fn missing_sample_fails_the_export_and_keeps_the_previous_one() {
    let tmp = tempfile::tempdir().unwrap();
    let (source, exports) = recorded(tmp.path(), b"first take");
    let dir = registry()
        .export_single(
            &instrument(&["Init/C4_v127.wav"]),
            ExportFormat::Sfz,
            &source,
            &exports,
        )
        .unwrap();
    let sfz = std::fs::read(dir.join("Synth.sfz")).unwrap();

    std::fs::write(source.join("Init/C4_v127.wav"), b"second take").unwrap();
    let incomplete = instrument(&["Init/C4_v127.wav", "Init/D4_v127.wav"]);
    let error = registry()
        .export_single(&incomplete, ExportFormat::Sfz, &source, &exports)
        .unwrap_err();
    assert!(
        matches!(&error, ExportError::MissingSample(path) if path.contains("D4_v127.wav")),
        "{error:?}"
    );
    assert_eq!(std::fs::read(dir.join("Synth.sfz")).unwrap(), sfz);
    assert_eq!(
        std::fs::read(dir.join("samples/Init/C4_v127.wav")).unwrap(),
        b"first take"
    );
}

/// SoundFont 2 copies no WAVs, so it doesn't need the source files.
#[test]
fn formats_without_a_samples_folder_ignore_missing_samples() {
    let tmp = tempfile::tempdir().unwrap();
    let (source, exports) = recorded(tmp.path(), b"take");
    registry()
        .export_single(
            &instrument(&["Init/D4_v127.wav"]),
            ExportFormat::SoundFont2,
            &source,
            &exports,
        )
        .unwrap();
}

#[test]
fn copy_samples_reports_a_missing_sample() {
    let tmp = tempfile::tempdir().unwrap();
    let (source, exports) = recorded(tmp.path(), b"take");
    let error = copy_samples(
        &instrument(&["Init/D4_v127.wav"]),
        &source,
        &exports,
        "samples",
    )
    .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(error.to_string().contains("D4_v127.wav"), "{error}");
}

/// Copying a folder onto itself must not empty the recordings.
#[test]
fn copying_samples_onto_themselves_keeps_them() {
    let tmp = tempfile::tempdir().unwrap();
    let (source, _) = recorded(tmp.path(), b"take");
    copy_samples(&instrument(&["Init/C4_v127.wav"]), &source, &source, "").unwrap();
    assert_eq!(
        std::fs::read(source.join("Init/C4_v127.wav")).unwrap(),
        b"take"
    );
}

/// An export folder can hold links back to the recordings, or read-only copies
/// (copying keeps the source's permissions). Neither may break a re-export or
/// change the recording a link points to.
#[cfg(unix)]
#[test]
fn links_and_read_only_copies_are_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let (source, exports) = recorded(tmp.path(), b"new take");
    let old = tmp.path().join("old.wav");
    std::fs::write(&old, b"old take").unwrap();
    let samples = exports.join("samples/Init");
    let copy = samples.join("C4_v127.wav");
    let instrument = instrument(&["Init/C4_v127.wav"]);
    std::fs::create_dir_all(&samples).unwrap();

    std::os::unix::fs::symlink(&old, &copy).unwrap();
    copy_samples(&instrument, &source, &exports, "samples").unwrap();
    assert_eq!(std::fs::read(&copy).unwrap(), b"new take");
    assert_eq!(std::fs::read(&old).unwrap(), b"old take");

    std::fs::remove_file(&copy).unwrap();
    std::fs::hard_link(source.join("Init/C4_v127.wav"), &copy).unwrap();
    copy_samples(&instrument, &source, &exports, "samples").unwrap();
    assert_eq!(std::fs::read(&copy).unwrap(), b"new take");

    let mut permissions = std::fs::metadata(&copy).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&copy, permissions).unwrap();
    std::fs::write(source.join("Init/C4_v127.wav"), b"newer take").unwrap();
    copy_samples(&instrument, &source, &exports, "samples").unwrap();
    assert_eq!(std::fs::read(&copy).unwrap(), b"newer take");
}
