# Changelog

## 0.2.1 (2026-12-31)

Released as commit `51b6dad` on `implement/multisample-formats-plan-72yq`. There is no Git tag or crates.io
release; pin the commit with `rev` (see the README).

### Fixed

- Exporting again under the same instrument name replaces the copied samples.
  `util::copy_samples`, and with it `ExporterRegistry::export_single` and
  `export_multi`, used to skip any file that already existed, so re-recorded
  instruments kept their old audio.

### Changed

- A sample missing from the source directory is an error instead of a logged
  warning: `ExportError::MissingSample` from the registry, `NotFound` from
  `copy_samples`. The registry checks every sample before it writes anything,
  so a failed check leaves an earlier export as it was. SoundFont 2, which
  copies no samples, doesn't check.

## 0.2.0 (2026-12-20)

Released as commit `92dc4e2` on `implement/multisample-formats-plan-72yq`. There is no Git tag or crates.io
release; pin the commit with `rev` (see the README).

### Breaking

- `ExportFormat`, `LoopMode` and `ExportError` are `#[non_exhaustive]` (#13).
- `ExportFormat::extension()` returns the extension of the file the exporter
  actually writes (`xml`, `nicnt`, `adg`, `elmulti`, `json` where those
  differ from the product's usual extension) (#14).
- `build_instrument_from_dir` reads round-robin takes (`C4_v127_rr1.wav`)
  instead of skipping them, so their notes now appear (#15).
- Exported files differ from `v0.1.0`: Decent Sampler tuning is in semitones,
  SFZ loops use `loop_type` names, formats without round robin keep one take
  per set, and SFZ `validate` and `export` reject sample paths containing `=`,
  `<`, `//` or control characters. See Fixed below (#5, #10, #11, #15).

### Added

- `ExportFormat::is_experimental()`; SoundFont 2, Ableton Sampler, MPC keygroup,
  Bitwig, Kontakt, Korg and OP-XY are experimental (#14).
- `naming::parse_rendered_filename`, which reads round-robin names (#15).
- `examples/dir_to_sfz.rs` (#9).

### Fixed

- XML exporters escape markup characters and control characters, so names
  such as "Keys & Pads" no longer produce files that won't open (#4, #12).
- Round-robin zones cycle in SFZ (`seq_length`) and Decent Sampler
  (`seqMode`, `seqLength`); before, only the first take played or all played
  at once (#5).
- Decent Sampler `tuning` is written in semitones; 25 cents used to play 25
  semitones sharp. Tuning rounds to whole cents instead of truncating in six
  exporters (#10).
- SFZ backward and ping-pong loops use `loop_type`; names can no longer add
  SFZ opcodes, and unsafe sample paths are rejected (#11).
- Tonverk TOML escapes every control character (#12).
- Exporters without round robin write one take per set instead of layering
  all takes (#15).

### Changed

- Dependencies use caret version requirements; `flate2` is no longer pinned
  exactly (#16).

### Documentation

- crates.io metadata and docs.rs settings (#6).

## 0.1.0

Git tag `v0.1.0` only; not published to crates.io.
