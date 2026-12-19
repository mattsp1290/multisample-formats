//! Export formats: SFZ, DecentSampler, Bitwig, Kontakt, SF2, MPC, Korg, Elektron Tonverk, and more.
//!
//! # Features
//!
//! - `serde`: `Serialize` and `Deserialize` for [`ExportFormat`]. The
//!   instrument model ([`Instrument`], [`Group`], [`Zone`], [`LoopInfo`]) and
//!   the JSON exporters always use serde, so serde is a dependency either way.

pub mod builder;
pub mod formats;
pub mod model;
pub mod registry;
pub mod traits;
pub mod util;

pub use formats::{
    AbletonExporter, BitwigExporter, DecentSamplerExporter, Exs24Exporter, KorgExporter,
    MpcKeygroupExporter, NkiExporter, NnxtExporter, OpXyExporter, Sf2Exporter, SfzExporter,
    TalExporter, Ten10MusicExporter, TonverkExporter, Tx16wxExporter, WavBundleExporter,
};
pub use model::{Group, Instrument, InstrumentBuilder, LoopInfo, LoopMode, Zone};
pub use registry::ExporterRegistry;
pub use traits::FormatExporter;

pub mod format;
pub mod naming;
pub use format::ExportFormat;
