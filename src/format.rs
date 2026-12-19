/// All supported export formats.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ExportFormat {
    Sfz,
    DecentSampler,
    BitwigMultisample,
    Kontakt,
    SoundFont2,
    MpcKeygroup,
    KorgMultisample,
    AbletonSampler,
    ElektronTonverk,
    OpXy,
    WavBundle,
}

impl ExportFormat {
    /// Extension of the main file this crate's exporter writes, as
    /// [`Path::extension`](std::path::Path::extension) reports it.
    ///
    /// Some exporters write a stand-in for the product's own format, so this
    /// can differ from the product's usual extension: Bitwig gets a loose
    /// `multisample.xml` rather than a zipped `.multisample`, Kontakt a JSON
    /// `.nicnt` descriptor rather than `.nki`, and Korg and OP-XY JSON
    /// descriptors (`.korgmultisample.json`, `.opxy.json`). See
    /// [`is_experimental`](Self::is_experimental).
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Sfz => "sfz",
            Self::DecentSampler => "dspreset",
            Self::BitwigMultisample => "xml",
            Self::Kontakt => "nicnt",
            Self::SoundFont2 => "sf2",
            Self::MpcKeygroup => "xpm",
            Self::KorgMultisample => "json",
            Self::AbletonSampler => "adg",
            Self::ElektronTonverk => "elmulti",
            Self::OpXy => "json",
            Self::WavBundle => "json",
        }
    }

    /// Whether the output is not yet known to load in the target product.
    /// Experimental formats may change or be removed in any release. `false`
    /// means the format is written in the product's own layout, not that this
    /// crate's output was tested in the product.
    ///
    /// - SoundFont 2 writes the zone layout but no audio, so it plays silence.
    /// - Bitwig writes `multisample.xml` and its samples unzipped; Bitwig loads
    ///   a `.multisample` zip of them.
    /// - Kontakt, Korg and OP-XY write JSON descriptors for conversion tools,
    ///   not the products' native files.
    /// - Ableton Sampler (`.adg`) and MPC keygroup (`.xpm`) write XML whose
    ///   layout has not been checked against files the products write.
    pub fn is_experimental(&self) -> bool {
        matches!(
            self,
            Self::SoundFont2
                | Self::AbletonSampler
                | Self::MpcKeygroup
                | Self::BitwigMultisample
                | Self::Kontakt
                | Self::KorgMultisample
                | Self::OpXy
        )
    }

    /// Human-readable name.
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Sfz => "SFZ",
            Self::DecentSampler => "DecentSampler",
            Self::BitwigMultisample => "Bitwig Multisample",
            Self::Kontakt => "NKI (Kontakt)",
            Self::SoundFont2 => "SoundFont 2",
            Self::MpcKeygroup => "MPC Keygroup",
            Self::KorgMultisample => "Korg Multisample",
            Self::AbletonSampler => "Ableton Sampler",
            Self::ElektronTonverk => "Elektron Tonverk",
            Self::OpXy => "Teenage Engineering OP-XY",
            Self::WavBundle => "WAV Bundle",
        }
    }

    /// Filesystem-friendly directory name for this format.
    pub fn dir_name(&self) -> &'static str {
        match self {
            Self::Sfz => "SFZ",
            Self::DecentSampler => "DecentSampler",
            Self::BitwigMultisample => "Bitwig",
            Self::Kontakt => "Kontakt",
            Self::SoundFont2 => "SF2",
            Self::MpcKeygroup => "MPC Keygroup",
            Self::KorgMultisample => "Korg",
            Self::AbletonSampler => "Ableton",
            Self::ElektronTonverk => "Tonverk",
            Self::OpXy => "OP-XY",
            Self::WavBundle => "WAV Bundle",
        }
    }

    /// All available formats.
    pub fn all() -> &'static [ExportFormat] {
        &[
            Self::Sfz,
            Self::DecentSampler,
            Self::BitwigMultisample,
            Self::Kontakt,
            Self::SoundFont2,
            Self::MpcKeygroup,
            Self::KorgMultisample,
            Self::AbletonSampler,
            Self::ElektronTonverk,
            Self::OpXy,
            Self::WavBundle,
        ]
    }
}
