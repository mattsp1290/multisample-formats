//! Parse the SFZ and Decent Sampler text the exporters write and check that
//! every zone's mapping survives: sample path, root and key range, velocity
//! range (including group-level ranges), gain, tuning, offsets, forward loops
//! and round-robin position.

use multisample_formats::{
    DecentSamplerExporter, FormatExporter, Group, Instrument, LoopInfo, LoopMode, SfzExporter, Zone,
};
use std::collections::BTreeMap;

/// What a player needs from one zone, as text the formats can carry exactly.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Mapping {
    sample: String,
    root: u8,
    keys: (u8, u8),
    velocities: (u8, u8),
    gain_tenths_db: i64,
    tune_cents: i64,
    start: u64,
    end: Option<u64>,
    forward_loop: Option<(u64, u64, u64)>,
    /// 0 means the round-robin attribute is absent.
    round_robin: u8,
}

fn zone(sample: &str, root: u8, keys: (u8, u8), velocities: (u8, u8)) -> Zone {
    Zone {
        sample_path: sample.into(),
        root_note: root,
        key_low: keys.0,
        key_high: keys.1,
        velocity_low: velocities.0,
        velocity_high: velocities.1,
        gain_db: 0.0,
        tune_cents: 0.0,
        loop_info: None,
        sample_start: 0,
        sample_end: None,
        round_robin: 0,
    }
}

/// Two velocity layers, a round-robin pair, a looped zone, gain, tuning,
/// offsets and a sample name with spaces.
fn instrument() -> Instrument {
    let mut looped = zone("Pad C4 soft.wav", 60, (55, 66), (1, 63));
    looped.loop_info = Some(LoopInfo {
        mode: LoopMode::Forward,
        start: 1_000,
        end: 40_000,
        crossfade: 256,
        keep_looping_on_release: true,
    });
    looped.gain_db = -3.5;
    looped.tune_cents = -12.4;
    looped.sample_start = 64;
    looped.sample_end = Some(48_000);

    let mut rr1 = zone("C4_v127_rr1.wav", 60, (55, 66), (64, 127));
    rr1.round_robin = 1;
    let mut rr2 = zone("C4_v127_rr2.wav", 60, (55, 66), (64, 127));
    rr2.round_robin = 2;
    rr2.gain_db = 1.2;

    Instrument::builder("Round Trip")
        .group(Group {
            name: "Soft".into(),
            key_low: 0,
            key_high: 127,
            velocity_low: 1,
            velocity_high: 63,
            zones: vec![zone("C2_v63.wav", 36, (0, 54), (1, 63)), looped],
        })
        .group(Group {
            name: "Loud".into(),
            key_low: 0,
            key_high: 127,
            velocity_low: 64,
            velocity_high: 127,
            zones: vec![zone("C2_v127.wav", 36, (0, 54), (64, 127)), rr1, rr2],
        })
        .build()
}

fn expected(instrument: &Instrument) -> Vec<Mapping> {
    let mut mappings: Vec<_> = instrument
        .groups
        .iter()
        .flat_map(|group| &group.zones)
        .map(|zone| Mapping {
            sample: zone.sample_path.display().to_string(),
            root: zone.root_note,
            keys: (zone.key_low, zone.key_high),
            velocities: (zone.velocity_low, zone.velocity_high),
            gain_tenths_db: (zone.gain_db * 10.0).round() as i64,
            // The exporters round tuning to whole cents.
            tune_cents: zone.tune_cents.round() as i64,
            start: zone.sample_start,
            end: zone.sample_end,
            forward_loop: zone
                .loop_info
                .as_ref()
                .filter(|l| l.mode == LoopMode::Forward)
                .map(|l| (l.start, l.end, l.crossfade)),
            round_robin: zone.round_robin,
        })
        .collect();
    mappings.sort();
    mappings
}

fn export(exporter: &dyn FormatExporter, instrument: &Instrument, file: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    exporter.validate(instrument).unwrap();
    exporter.export(instrument, dir.path()).unwrap();
    std::fs::read_to_string(dir.path().join(&instrument.name).join(file)).unwrap()
}

fn number<T: std::str::FromStr>(value: &str, what: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    value
        .parse()
        .unwrap_or_else(|e| panic!("{what}={value:?}: {e:?}"))
}

/// A minimal SFZ reader for what the exporter writes (one opcode per line):
/// `<region>` inherits the enclosing `<group>` opcodes, `default_path` is read
/// from `<control>`, and `<global>` opcodes are ignored.
fn parse_sfz(text: &str) -> (String, Vec<Mapping>) {
    let mut default_path = String::new();
    let mut group: BTreeMap<String, String> = BTreeMap::new();
    let mut regions: Vec<BTreeMap<String, String>> = Vec::new();
    let mut header = String::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if let Some(name) = line.strip_prefix('<').and_then(|l| l.strip_suffix('>')) {
            header = name.to_string();
            match name {
                "group" => group.clear(),
                "region" => regions.push(group.clone()),
                _ => {}
            }
            continue;
        }
        let (key, value) = line.split_once('=').expect("opcode line");
        match header.as_str() {
            "control" if key == "default_path" => default_path = value.to_string(),
            "group" => {
                group.insert(key.into(), value.into());
            }
            "region" => {
                regions.last_mut().unwrap().insert(key.into(), value.into());
            }
            _ => {}
        }
    }
    let mut mappings: Vec<_> = regions
        .iter()
        .map(|r| {
            let get = |k: &str| r.get(k).map(String::as_str);
            let n = |k: &str, default: &str| -> u64 { number(get(k).unwrap_or(default), k) };
            let forward_loop = match get("loop_mode") {
                Some("loop_continuous") => Some((
                    n("loop_start", "0"),
                    n("loop_end", "0"),
                    n("loop_crossfade", "0"),
                )),
                None | Some("no_loop") => None,
                Some(other) => panic!("unexpected loop_mode {other}"),
            };
            let volume: f64 = number(get("volume").unwrap_or("0"), "volume");
            Mapping {
                sample: get("sample").expect("sample").to_string(),
                root: n("pitch_keycenter", "60") as u8,
                keys: (n("lokey", "0") as u8, n("hikey", "127") as u8),
                velocities: (n("lovel", "0") as u8, n("hivel", "127") as u8),
                gain_tenths_db: (volume * 10.0).round() as i64,
                tune_cents: number(get("tune").unwrap_or("0"), "tune"),
                start: n("offset", "0"),
                end: get("end").map(|v| number(v, "end")),
                forward_loop,
                round_robin: n("seq_position", "0") as u8,
            }
        })
        .collect();
    mappings.sort();
    (default_path, mappings)
}

#[test]
fn sfz_round_trips_every_zone() {
    let instrument = instrument();
    let text = export(&SfzExporter, &instrument, "Round Trip.sfz");
    let (default_path, mappings) = parse_sfz(&text);
    assert_eq!(
        default_path,
        SfzExporter.samples_subdir().unwrap().to_string() + "/"
    );
    assert_eq!(mappings, expected(&instrument), "\n{text}");
}

#[test]
fn decent_sampler_round_trips_every_zone() {
    let instrument = instrument();
    let text = export(&DecentSamplerExporter, &instrument, "Round Trip.dspreset");
    let doc = roxmltree::Document::parse(&text).expect("well-formed dspreset XML");
    let root = doc.root_element();
    assert_eq!(root.tag_name().name(), "DecentSampler");

    let groups: Vec<_> = root
        .descendants()
        .filter(|n| n.has_tag_name("group"))
        .map(|g| g.attribute("name").unwrap_or_default().to_string())
        .collect();
    assert_eq!(groups, ["Soft", "Loud"]);

    let prefix = format!("{}/", DecentSamplerExporter.samples_subdir().unwrap());
    let mut mappings: Vec<_> = root
        .descendants()
        .filter(|n| n.has_tag_name("sample"))
        .map(|s| {
            let get = |k: &str| s.attribute(k);
            let n = |k: &str, default: &str| -> u64 { number(get(k).unwrap_or(default), k) };
            let forward_loop = match get("loopEnabled") {
                Some("true") => Some((
                    n("loopStart", "0"),
                    n("loopEnd", "0"),
                    n("loopCrossfade", "0"),
                )),
                None | Some("false") => None,
                Some(other) => panic!("unexpected loopEnabled {other}"),
            };
            let volume = get("volume").unwrap_or("0dB");
            let volume: f64 = number(volume.strip_suffix("dB").expect("volume in dB"), "volume");
            let path = get("path").expect("path");
            Mapping {
                sample: path
                    .strip_prefix(&prefix)
                    .unwrap_or_else(|| panic!("{path} outside {prefix}"))
                    .to_string(),
                root: n("rootNote", "60") as u8,
                keys: (n("loNote", "0") as u8, n("hiNote", "127") as u8),
                velocities: (n("loVel", "0") as u8, n("hiVel", "127") as u8),
                gain_tenths_db: (volume * 10.0).round() as i64,
                // `tuning` is in semitones.
                tune_cents: (number::<f64>(get("tuning").unwrap_or("0"), "tuning") * 100.0).round()
                    as i64,
                start: n("start", "0"),
                end: get("end").map(|v| number(v, "end")),
                forward_loop,
                round_robin: n("seqPosition", "0") as u8,
            }
        })
        .collect();
    mappings.sort();
    assert_eq!(mappings, expected(&instrument), "\n{text}");
}

#[test]
fn sfz_reader_applies_group_velocity_to_regions() {
    // Guards the test's own reader: a region without lovel/hivel inherits them.
    let (_, mappings) = parse_sfz("<group>\nlovel=10\nhivel=20\n<region>\nsample=a.wav\n");
    assert_eq!(mappings[0].velocities, (10, 20));
}

/// The fixture's loud layer has a round-robin pair (positions 1 and 2) for one
/// key range, alongside a zone that is not round-robin.
#[test]
fn sfz_round_robin_regions_declare_their_sequence_length() {
    let text = export(&SfzExporter, &instrument(), "Round Trip.sfz");
    let regions: Vec<&str> = text.split("<region>").skip(1).collect();
    for region in regions {
        let has = |opcode: &str| region.lines().any(|l| l.trim() == opcode);
        if region.contains("seq_position=") {
            // Without seq_length (default 1) position 2 would never play.
            assert!(
                has("seq_length=2"),
                "round-robin region lacks seq_length=2:\n{region}"
            );
        } else {
            assert!(!region.contains("seq_length="), "{region}");
        }
    }
}

#[test]
fn decent_sampler_round_robin_samples_use_round_robin_mode() {
    let text = export(&DecentSamplerExporter, &instrument(), "Round Trip.dspreset");
    let doc = roxmltree::Document::parse(&text).unwrap();
    for sample in doc.descendants().filter(|n| n.has_tag_name("sample")) {
        // seqMode defaults to "always", which would play both positions at once.
        let mode = sample.attribute("seqMode");
        if sample.attribute("seqPosition").is_some() {
            assert_eq!(mode, Some("round_robin"), "{text}");
            assert_eq!(sample.attribute("seqLength"), Some("2"), "{text}");
        } else {
            assert_eq!(mode, None, "{text}");
            assert_eq!(sample.attribute("seqLength"), None, "{text}");
        }
    }
}
