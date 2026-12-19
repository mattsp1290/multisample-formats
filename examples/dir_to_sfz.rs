//! Turn a folder of rendered samples into an SFZ and a Decent Sampler instrument.
//!
//! ```sh
//! # Demo: writes a few short sine samples to a temp folder and exports them.
//! cargo run --example dir_to_sfz
//!
//! # Your own samples: <rendered_dir>/<preset>/<Note>_v<velocity>.wav,
//! # for example Rendered/Init/C4_v127.wav and Rendered/Init/C4_v64.wav.
//! cargo run --example dir_to_sfz -- Rendered Exports "My Instrument"
//! ```
//!
//! Each `<preset>` folder becomes one group per velocity layer. Each sample
//! covers the keys around its note, split halfway to the neighbouring sampled
//! notes. Round-robin takes (`C4_v127_rr1.wav`, ...) of a note become a
//! round-robin set.

use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

use multisample_formats::builder::build_instrument_from_dir;
use multisample_formats::{DecentSamplerExporter, ExportFormat, ExporterRegistry, SfzExporter};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // With no arguments, build a throwaway demo; the TempDir is removed on exit.
    let demo;
    let (rendered, exports, name): (PathBuf, PathBuf, String) = match args.as_slice() {
        [] => {
            demo = tempfile::tempdir()?;
            let rendered = demo.path().join("Rendered");
            write_demo_samples(&rendered.join("Sine"))?;
            (rendered, demo.path().join("Exports"), "Demo Sine".into())
        }
        [rendered, exports] => (rendered.into(), exports.into(), "Instrument".into()),
        [rendered, exports, name] => (rendered.into(), exports.into(), name.clone()),
        _ => return Err("usage: dir_to_sfz [<rendered_dir> <exports_dir> [name]]".into()),
    };

    let instrument = build_instrument_from_dir(&rendered, &name)?;
    println!(
        "{}: {} groups, {} zones",
        instrument.name,
        instrument.groups.len(),
        instrument.total_zones()
    );

    // The registry starts empty: register only the formats you want.
    let mut registry = ExporterRegistry::new();
    registry.register(Box::new(SfzExporter));
    registry.register(Box::new(DecentSamplerExporter));

    // `export_single` validates, writes the instrument file, and copies the WAVs
    // into the instrument's samples folder.
    let mut sfz_dir = None;
    for format in [ExportFormat::Sfz, ExportFormat::DecentSampler] {
        let dir = registry.export_single(&instrument, format, &rendered, &exports)?;
        println!("{} -> {}", format.display_name(), dir.display());
        if format == ExportFormat::Sfz {
            sfz_dir = Some(dir);
        }
    }

    let sfz = std::fs::read_dir(sfz_dir.ok_or("SFZ export missing")?)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "sfz"))
        .ok_or("no .sfz written")?;
    println!("\n{}", std::fs::read_to_string(sfz)?);
    Ok(())
}

/// Write short sine tones at C3, C4 and C5, in two velocity layers.
fn write_demo_samples(preset_dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(preset_dir)?;
    for (name, note) in [("C3", 48), ("C4", 60), ("C5", 72)] {
        for (velocity, amplitude) in [(127, 0.5), (64, 0.25)] {
            let path = preset_dir.join(format!("{name}_v{velocity}.wav"));
            write_sine_wav(&path, note, amplitude)?;
        }
    }
    Ok(())
}

/// A quarter-second, 16-bit mono, 44.1 kHz sine at the MIDI note's pitch.
fn write_sine_wav(path: &Path, note: u8, amplitude: f32) -> std::io::Result<()> {
    const RATE: u32 = 44_100;
    let freq = 440.0 * 2f32.powf((f32::from(note) - 69.0) / 12.0);
    let samples: Vec<i16> = (0..RATE / 4)
        .map(|i| {
            let s = (TAU * freq * i as f32 / RATE as f32).sin() * amplitude;
            (s * f32::from(i16::MAX)) as i16
        })
        .collect();
    let data_len = (samples.len() * 2) as u32;

    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 2).to_le_bytes()); // byte rate
    bytes.extend_from_slice(&2u16.to_le_bytes()); // block align
    bytes.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, bytes)
}
