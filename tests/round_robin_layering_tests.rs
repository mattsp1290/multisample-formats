//! Formats that cannot cycle round-robin takes keep only the first take of
//! each set, so the takes don't all sound at once; SFZ keeps every take.

use multisample_formats::{
    AbletonExporter, BitwigExporter, FormatExporter, Group, Instrument, KorgExporter,
    MpcKeygroupExporter, NnxtExporter, OpXyExporter, Sf2Exporter, SfzExporter, TalExporter,
    Ten10MusicExporter, TonverkExporter, Zone,
};
use std::io::Read;
use std::path::Path;

fn take(position: u8) -> Zone {
    Zone {
        sample_path: format!("take{position}.wav").into(),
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
        round_robin: position,
    }
}

fn instrument_with(zones: Vec<Zone>) -> Instrument {
    Instrument::builder("Takes")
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

fn instrument() -> Instrument {
    instrument_with(vec![take(1), take(2), take(3)])
}

/// Text of every file the exporter wrote (gzip files decompressed), joined.
fn written_text(dir: &Path) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            text += &written_text(&path);
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        if path.extension().is_some_and(|e| e == "adg") {
            flate2::read::GzDecoder::new(bytes.as_slice())
                .read_to_string(&mut text)
                .unwrap();
        } else {
            text += &String::from_utf8_lossy(&bytes);
        }
    }
    text
}

fn takes_referenced(export: impl FnOnce(&Instrument, &Path)) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    export(&instrument(), dir.path());
    let text = written_text(dir.path());
    (1..=3)
        .filter(|n| text.contains(&format!("take{n}")))
        .collect()
}

type Export = Box<dyn Fn(&Instrument, &Path)>;

fn via_trait(exporter: impl FormatExporter) -> impl FnOnce(&Instrument, &Path) {
    move |instrument, dir| exporter.export(instrument, dir).unwrap()
}

#[test]
fn sfz_keeps_every_take() {
    assert_eq!(takes_referenced(via_trait(SfzExporter)), [1, 2, 3]);
}

/// The exporter's output for three takes equals its output for the first
/// take alone.
fn writes_only_first_take(export: &dyn Fn(&Instrument, &Path)) -> bool {
    let all = tempfile::tempdir().unwrap();
    export(&instrument(), all.path());
    let first = tempfile::tempdir().unwrap();
    export(&instrument_with(vec![take(1)]), first.path());
    written_text(all.path()) == written_text(first.path())
}

#[test]
fn formats_without_round_robin_keep_the_first_take() {
    let cases: Vec<(&str, Export)> = vec![
        (
            "Ableton",
            Box::new(|i, d| AbletonExporter.export(i, d).unwrap()),
        ),
        (
            "Bitwig",
            Box::new(|i, d| BitwigExporter.export(i, d).unwrap()),
        ),
        ("Korg", Box::new(|i, d| KorgExporter.export(i, d).unwrap())),
        (
            "MPC",
            Box::new(|i, d| MpcKeygroupExporter.export(i, d).unwrap()),
        ),
        ("OP-XY", Box::new(|i, d| OpXyExporter.export(i, d).unwrap())),
        ("SF2", Box::new(|i, d| Sf2Exporter.export(i, d).unwrap())),
        (
            "Tonverk",
            Box::new(|i, d| TonverkExporter.export(i, d).unwrap()),
        ),
        (
            "NN-XT",
            Box::new(|i, d| NnxtExporter.export_nnxt(i, d).unwrap()),
        ),
        (
            "TAL",
            Box::new(|i, d| TalExporter.export_tal(i, d).unwrap()),
        ),
        (
            "1010music",
            Box::new(|i, d| Ten10MusicExporter.export_1010(i, d).unwrap()),
        ),
    ];
    for (name, export) in cases {
        assert!(writes_only_first_take(&*export), "{name}");
    }
    // And the text check agrees for a text format.
    assert_eq!(
        takes_referenced(|i, d| BitwigExporter.export(i, d).unwrap()),
        [1]
    );
}
