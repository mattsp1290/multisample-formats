//! Every XML-based exporter must produce well-formed XML, and text values must
//! survive, when names and sample paths contain XML markup characters. The
//! group name also carries a line break, which must survive, and a bell
//! character, which XML 1.0 cannot represent and so becomes a space.

use multisample_formats::{
    AbletonExporter, BitwigExporter, DecentSamplerExporter, FormatExporter, Group, Instrument,
    MpcKeygroupExporter, NnxtExporter, TalExporter, Ten10MusicExporter, Tx16wxExporter, Zone,
};
use std::io::Read;
use std::path::{Path, PathBuf};

const NAME: &str = r#"Keys & Pads <"live"> 'B'"#;
const GROUP: &str = "Soft & Low\nlayer\u{7}";
/// `GROUP` as it reads back: the bell character is replaced with a space.
const GROUP_READ: &str = "Soft & Low\nlayer ";
const SAMPLE: &str = r#"C4 & "B" <1>.wav"#;

fn instrument() -> Instrument {
    Instrument::builder(NAME)
        .vendor("Me & You")
        .category("Keys <EP>")
        .description(r#"A "test" & more"#)
        .group(Group {
            name: GROUP.into(),
            key_low: 0,
            key_high: 127,
            velocity_low: 1,
            velocity_high: 127,
            zones: vec![Zone {
                sample_path: SAMPLE.into(),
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
            }],
        })
        .build()
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(files(&path));
        } else {
            out.push(path);
        }
    }
    out
}

/// Parse the single metadata file an exporter wrote and return all text and
/// attribute values in it.
fn exported_xml_values(dir: &Path) -> Vec<String> {
    let mut written = files(dir);
    assert_eq!(written.len(), 1, "expected one metadata file: {written:?}");
    let path = written.remove(0);
    let mut text = String::new();
    if path.extension().is_some_and(|e| e == "adg") {
        flate2::read::GzDecoder::new(std::fs::File::open(&path).unwrap())
            .read_to_string(&mut text)
            .unwrap();
    } else {
        text = std::fs::read_to_string(&path).unwrap();
    }
    let doc = roxmltree::Document::parse(&text)
        .unwrap_or_else(|e| panic!("{} is not well-formed XML: {e}\n{text}", path.display()));
    doc.descendants()
        .flat_map(|node| {
            node.text()
                .map(str::to_string)
                .into_iter()
                .chain(node.attributes().map(|a| a.value().to_string()))
        })
        .collect()
}

fn check(exporter: &str, export: impl FnOnce(&Instrument, &Path), expect: &[&str]) {
    let dir = tempfile::tempdir().unwrap();
    let instrument = instrument();
    export(&instrument, dir.path());
    let values = exported_xml_values(dir.path());
    for wanted in expect {
        assert!(
            values.iter().any(|v| v.contains(wanted)),
            "{exporter}: {wanted:?} not found in {values:?}"
        );
    }
}

fn via_trait(exporter: impl FormatExporter) -> impl FnOnce(&Instrument, &Path) {
    move |instrument, dir| exporter.export(instrument, dir).unwrap()
}

#[test]
fn ableton() {
    check("Ableton", via_trait(AbletonExporter), &[SAMPLE]);
}

#[test]
fn bitwig() {
    check(
        "Bitwig",
        via_trait(BitwigExporter),
        &[NAME, SAMPLE, "Me & You", "Keys <EP>", r#"A "test" & more"#],
    );
}

#[test]
fn decent_sampler() {
    check(
        "DecentSampler",
        via_trait(DecentSamplerExporter),
        &[GROUP_READ, SAMPLE],
    );
}

#[test]
fn mpc_keygroup() {
    check("MPC", via_trait(MpcKeygroupExporter), &[NAME, SAMPLE]);
}

#[test]
fn nnxt() {
    check(
        "NN-XT",
        |i, d| NnxtExporter.export_nnxt(i, d).unwrap(),
        &[NAME, GROUP_READ, SAMPLE],
    );
}

#[test]
fn tal() {
    check(
        "TAL",
        |i, d| TalExporter.export_tal(i, d).unwrap(),
        &[NAME, SAMPLE],
    );
}

#[test]
fn ten10music() {
    check(
        "1010music",
        |i, d| Ten10MusicExporter.export_1010(i, d).unwrap(),
        &[NAME, SAMPLE],
    );
}

#[test]
fn tx16wx() {
    check(
        "TX16Wx",
        |i, d| Tx16wxExporter.export_tx16wx(i, d).unwrap(),
        &[NAME, GROUP_READ, SAMPLE, "Me & You", "Keys <EP>"],
    );
}
