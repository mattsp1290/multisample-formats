# multisample-formats

MIT-licensed Rust instrument model and 16 exporters, extracted without history from `multisamples` revision `a2207788282cf943d9d12cfeab63b4897af808b2`. Rust 1.93 or later; edition 2024. The API is unstable before 1.0. Pure Rust with no platform-specific code; CI tests macOS and Linux.

```toml
[dependencies]
multisample-formats = { git = "https://github.com/mattsp1290/multisample-formats", rev = "92dc4e2bf1111c78f923562f34b91461277e32de" }
```

0.2.0 is commit `92dc4e2` on `implement/multisample-formats-plan-72yq`; releases are pinned commits, with no
Git tag or crates.io release. The `v0.1.0` tag is the extracted original. Changes since then are listed in [CHANGELOG.md](CHANGELOG.md).

## API

Construct an `Instrument` with `Instrument::builder`, `Group`, and `Zone`, or read rendered sample directories with `builder::build_instrument_from_dir`. Register exporters explicitly: `ExporterRegistry::new()` starts empty. `export_single` validates the instrument, writes metadata under `<exports>/<format.dir_name()>/<instrument>`, and copies referenced samples using `samples_subdir`, replacing copies from an earlier export of the same name. A missing sample is `ExportError::MissingSample`, reported before anything is written. `FormatExporter` retains its five methods: `format`, `name`, `export`, `samples_subdir`, `validate`. Calling an exporter directly writes metadata only; call `util::copy_samples` yourself when external WAVs are needed.

```rust
use multisample_formats::{ExportFormat, ExporterRegistry, SfzExporter};
let mut registry = ExporterRegistry::new();
registry.register(Box::new(SfzExporter));
assert!(registry.get(ExportFormat::Sfz).is_some());
```

`examples/dir_to_sfz.rs` builds an instrument from a folder of rendered WAVs and exports it to SFZ and Decent Sampler. Run `cargo run --example dir_to_sfz` for a demo with generated sine samples, or pass `<rendered_dir> <exports_dir> [name]` for your own.

The `serde` feature enables serialization of `ExportFormat` using the original 11 variant names. Serde remains an unconditional dependency for the instrument model and JSON exporters. The five inherent-method exporters have no `ExportFormat` variant and cannot be registered.

## Exporters and current output

This extraction preserves existing output, including incomplete native-format implementations, except that XML exporters now escape markup characters in names and paths, and round-robin zones now declare how they cycle (SFZ `seq_length`, Decent Sampler `seqMode="round_robin"` and `seqLength`; a set is every zone with the same key and velocity ranges, across groups), without which a player never cycled through them. Tuning is now rounded to whole cents instead of truncated in every exporter that writes whole cents (SFZ, Decent Sampler, Ableton, EXS24, MPC keygroup, TX16Wx), and Decent Sampler's `tuning` is written in semitones as that format expects; the source wrote cents there, so 25 cents played 25 semitones sharp. SFZ now writes backward and ping-pong loops as `loop_mode=loop_continuous` with `loop_type=backward` or `alternate` (the source wrote `loop_reverse`, which is not an SFZ value, and `loop_sustain` for ping-pong, which plays forward and stops at release). SFZ has no escaping and lets opcodes share a line, so the exporter now keeps names from adding opcodes, headers or comments: control characters become spaces in the instrument and vendor comment lines, `group_label` also turns `=` and `<` into spaces and `//` into `/ /`, and a sample path containing a control character, `=`, `<` or `//` is rejected by `validate` and `export`, since rewriting it would no longer match the file on disk. Output equivalence does not establish acceptance by target products.

`ExportFormat::extension()` is the extension of the file the exporter actually writes (it used to name the target product's usual extension, such as `nki` or `adv`). `ExportFormat::is_experimental()` is true for SoundFont 2, Bitwig, Kontakt, Korg and OP-XY, whose output a product does not load directly yet, and for Ableton Sampler and MPC keygroup, whose XML layout has not been checked against the products' own files; the five unregistered exporters below are experimental too. Experimental exporters may change or be removed in any release.

| Exporter | Target product / format | Actual output | `samples_subdir()` / inherent sample directory |
| --- | --- | --- | --- |
| `SfzExporter` | SFZ samplers | `.sfz` | `samples` |
| `DecentSamplerExporter` | Decent Sampler | `.dspreset` | `samples` |
| `BitwigExporter` | Bitwig Studio | `multisample.xml` (not a ZIP `.multisample`) | `samples` |
| `NkiExporter` | Native Instruments Kontakt | `.nicnt` JSON descriptor (not native `.nki`) | `Samples` |
| `Sf2Exporter` | SoundFont 2 | `.sf2`, minimal structure with empty audio data | `None` |
| `MpcKeygroupExporter` | Akai MPC | `.xpm` | `Samples` |
| `KorgExporter` | Korg multisample | `.korgmultisample.json` descriptor | `samples` |
| `AbletonExporter` | Ableton Live Sampler | `.adg` gzip XML | `Samples` |
| `TonverkExporter` | Elektron Tonverk | `.elmulti` TOML | `samples` |
| `OpXyExporter` | Teenage Engineering OP-XY | `.opxy.json` descriptor | `samples` |
| `WavBundleExporter` | Generic WAV bundle | `manifest.json` plus copied WAVs | `samples` |
| `Exs24Exporter` | Apple Logic EXS24 / Sampler | `.exs24.json` descriptor (not native `.exs`) | inherent method `export_exs24`; `Samples` |
| `NnxtExporter` | Reason NN-XT | `.sxt` XML | inherent method `export_nnxt`; `Samples` |
| `TalExporter` | TAL-Sampler | `.talsmpl` XML | inherent method `export_tal`; `samples` |
| `Tx16wxExporter` | TX16Wx | `.txprog` XML | inherent method `export_tx16wx`; `Samples` |
| `Ten10MusicExporter` | 1010music blackbox / bitbox | `preset.xml` | inherent method `export_1010`; `samples` |

Inherent methods create sample directories but do not copy WAVs. `Sf2Exporter` currently embeds no input audio and therefore produces no playable sample content. Native product interoperability has not been validated as part of this extraction.

Format and product names are trademarks of their respective owners. This crate is not affiliated with or endorsed by those owners.

## Sample filenames

`naming::render_sample_filename(note, velocity, round_robin)` writes rendered input names such as `C4_v127.wav` or `C4_v127_rr1.wav`. MIDI notes 0–127 map to `C-1` through `G9`. `naming::parse_rendered_filename` reads all of these back as `(note, velocity, round_robin)`: `(60, 127, 0)` for `C4_v127.wav` and `(60, 127, 1)` for `C4_v127_rr1.wav`. `naming::parse_sample_filename` keeps the extracted behavior and accepts only names without a round-robin suffix, returning `None` for `C4_v127_rr1.wav`.

`builder::build_instrument_from_dir` reads round-robin takes too. Takes of the same note and velocity get the same key and velocity range and round-robin positions 1, 2, 3... in suffix order, with an unsuffixed file counted as the first take when the note also has suffixed ones. So both a 0-based set (`C4_v127.wav`, `_rr1`, `_rr2`) and a 1-based set (`_rr1`, `_rr2`) come out the same way. A note with one take is not round-robin. Before this change the builder skipped suffixed files.

Only SFZ and Decent Sampler cycle through round-robin takes. EXS24, Kontakt, TX16Wx and the WAV bundle record each zone's position. The other exporters (Ableton, Bitwig, Korg, MPC, OP-XY, SoundFont 2, Tonverk, NN-XT, TAL and 1010music) have no round robin here and write only the first take of each set, so the takes don't all sound at once.

`util::sample_filename(preset_name, note_name, velocity, round_robin)` writes export-side names with a sanitized preset prefix, such as `Init Patch_C4_v127.wav` or `Bass_A2_v64_rr1.wav`. These are not input names for the rendered-sample parser. Both writers include `_rrN` only for nonzero round-robin values.

## Testing

```sh
cargo build --all-targets --locked
cargo test --locked
cargo test --all-features --locked
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo fmt --check
RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --all-features --locked
```

The source library had 48 unit tests; this crate preserves them and adds four naming tests, an XML-escaping test, three round-robin tests, a tuning test and three SFZ tests for loop direction, names and sample paths, control-character tests for XML and Tonverk TOML, three round-robin naming and builder tests, and a test that keeps one take per set for formats without round robin (66 total). The source's 20 format-validation tests are retained. A feature-specific test checks serialized enum variant names. `tests/golden_tests.rs` checks the complete set of 46 files generated by a fixed three-zone instrument through all 16 exporters, using SHA-256 values recorded at the source revision in `docs/golden-baseline.json`. Deliberate output fixes are listed in the test as text replacements; undoing them must reproduce the recorded bytes, so the baseline itself is never regenerated. Fixtures are sine WAVs synthesized by test code, with no commercial plugin audio or resources. `Cargo.lock` keeps flate2 at the source lockfile version 1.1.9 (`Cargo.toml` asks for 1.1.9 or a later 1.x); Ableton gzip content is decompressed before comparison, so the hashes do not depend on the flate2 version. No exporter is excluded as not byte-comparable; the complete ledger matched a second source export run.

`tests/xml_escape_tests.rs` exports names, group names and sample paths containing `&`, `<`, `>` and quotes through all eight XML-based exporters and checks that the output is well-formed and the values survive; these characters are now escaped (one of the output changes since extraction listed above). The group name also carries a line break, written as `&#10;` so it survives in attributes, and a bell character, which XML 1.0 cannot represent at all and is written as a space; the same applies to the other C0 control characters. Tonverk's TOML strings now escape every control character (`\t`, `\n` and `\r`, and `\uXXXX` for the rest).

`tests/roundtrip_tests.rs` parses the SFZ and Decent Sampler text back (the latter with `roxmltree`, a dev-dependency) and checks each zone's sample, key and velocity ranges (including group-level velocity), gain, tuning, offsets, forward loop and round-robin position.

`tests/round_robin_layering_tests.rs` exports three takes of one key range and checks that SFZ keeps all three while every exporter without round robin writes exactly what it writes for the first take alone.

Imported exporter modules retain narrowly specified Clippy allowances for existing style patterns, preserving their implementations during extraction. See [publication audit](docs/publication-audit.md) for import and dependency evidence.
