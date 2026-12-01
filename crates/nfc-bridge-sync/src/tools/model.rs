use crate::ipc::TagInspectedPayload;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChipFamily {
    Ntag210,
    Ntag210u,
    Ntag212,
    Ntag213,
    Ntag213Tt,
    Ntag215,
    Ntag216,
    Ntag223Dna,
    Ntag224Dna,
    NtagI2c1k,
    NtagI2cPlus2k,
    Ntag424Dna,
    Ntag21xUnknown,
    MifareUltralight,
    MifareUltralightC,
    MifareClassic1k,
    MifareClassic4k,
    MifareDesfire,
    MifareDesfireEv2,
    MifareDesfireEv3,
    St25Ta,
    St25Tv,
    IsoDep,
    Felica,
    Iso15693,
    Unknown,
}

impl ChipFamily {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Ntag210 => "NTAG210",
            Self::Ntag210u => "NTAG210u",
            Self::Ntag212 => "NTAG212",
            Self::Ntag213 => "NTAG213",
            Self::Ntag213Tt => "NTAG213 TagTamper",
            Self::Ntag215 => "NTAG215",
            Self::Ntag216 => "NTAG216",
            Self::Ntag223Dna => "NTAG 223 DNA",
            Self::Ntag224Dna => "NTAG 224 DNA",
            Self::NtagI2c1k => "NTAG I2C 1K",
            Self::NtagI2cPlus2k => "NTAG I2C plus 2K",
            Self::Ntag424Dna => "NTAG 424 DNA",
            Self::Ntag21xUnknown => "NTAG 21x",
            Self::MifareUltralight => "MIFARE Ultralight",
            Self::MifareUltralightC => "MIFARE Ultralight C",
            Self::MifareClassic1k => "MIFARE Classic 1K",
            Self::MifareClassic4k => "MIFARE Classic 4K",
            Self::MifareDesfire => "MIFARE DESFire",
            Self::MifareDesfireEv2 => "MIFARE DESFire EV2",
            Self::MifareDesfireEv3 => "MIFARE DESFire EV3",
            Self::St25Ta => "ST25TA (Type 4)",
            Self::St25Tv => "ST25TV (Type 5)",
            Self::IsoDep => "ISO-DEP (ISO 14443-4)",
            Self::Felica => "FeliCa (NFC-F)",
            Self::Iso15693 => "ISO 15693 (NFC-V)",
            Self::Unknown => "NFC Tag",
        }
    }

    pub fn defaults(self) -> (usize, usize) {
        match self {
            Self::Ntag210 | Self::Ntag210u => (48, 20),
            Self::Ntag212 => (128, 41),
            Self::Ntag213 | Self::Ntag213Tt | Self::Ntag223Dna | Self::Ntag224Dna => (144, 45),
            Self::Ntag215 => (504, 135),
            Self::Ntag216 => (888, 231),
            Self::NtagI2c1k => (888, 232),
            Self::NtagI2cPlus2k => (1904, 232),
            Self::Ntag424Dna => (256, 0),
            Self::Ntag21xUnknown => (144, 45),
            Self::MifareUltralight => (48, 16),
            Self::MifareUltralightC => (144, 48),
            Self::MifareClassic1k => (752, 64),
            Self::MifareClassic4k => (3440, 256),
            Self::St25Tv | Self::Iso15693 => (256, 64),
            Self::Felica => (2048, 0),
            Self::MifareDesfire
            | Self::MifareDesfireEv2
            | Self::MifareDesfireEv3
            | Self::St25Ta
            | Self::IsoDep
            | Self::Unknown => (0, 0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TagMemoryProtection {
    None,
    PasswordProtected,
    ReadOnlyLocked,
    PartialLocked,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NdefRecordKind {
    Text,
    Uri,
    Phone,
    Email,
    Location,
    Wifi,
    Bluetooth,
    VCard,
    Application,
    SmartPoster,
    Mime,
    External,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedNdefRecord {
    pub index: usize,
    pub tnf: u8,
    pub kind: NdefRecordKind,
    pub type_label: String,
    pub summary: String,
    #[serde(default)]
    pub detail_lines: Vec<String>,
    #[serde(default)]
    pub raw_payload_hex: String,
    #[serde(default)]
    pub total_byte_size: usize,
    #[serde(default)]
    pub copy_value: String,
    #[serde(default)]
    pub open_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagScanResult {
    pub id: String,
    pub timestamp_unix_ms: u64,
    pub uid_hex: String,
    pub uid_colon_hex: String,
    #[serde(default)]
    pub technologies: Vec<String>,
    pub chip_family: ChipFamily,
    pub chip_display_name: String,
    #[serde(default)]
    pub tag_standard_label: String,
    #[serde(default)]
    pub memory_summary: String,
    #[serde(default)]
    pub atqa_hex: String,
    #[serde(default)]
    pub sak_hex: String,
    #[serde(default)]
    pub historical_hex: String,
    #[serde(default)]
    pub total_user_bytes: usize,
    #[serde(default)]
    pub max_ndef_bytes: usize,
    #[serde(default)]
    pub used_ndef_bytes: usize,
    #[serde(default)]
    pub is_ndef_formatted: bool,
    #[serde(default)]
    pub is_writable: bool,
    pub protection: TagMemoryProtection,
    #[serde(default)]
    pub ndef_records: Vec<ParsedNdefRecord>,
    #[serde(default)]
    pub raw_ndef_hex: String,
    #[serde(default)]
    pub pages_hex: String,
    #[serde(default)]
    pub total_pages: usize,
    #[serde(default = "default_page_size")]
    pub page_size_bytes: usize,
    #[serde(default)]
    pub source_label: String,
    #[serde(default)]
    pub read_error: Option<String>,
}

fn default_page_size() -> usize {
    4
}

#[derive(Debug, Clone, Default)]
pub struct TagRawDump {
    pub source_label: String,
    pub uid_hex: String,
    pub technologies: Vec<String>,
    pub atqa_hex: String,
    pub sak_hex: String,
    pub historical_hex: String,
    pub get_version: Option<Vec<u8>>,
    pub pages: Vec<u8>,
    pub page_size: usize,
    pub cfg_pages: Option<Vec<u8>>,
    pub cfg_start_page: Option<u16>,
    pub type4_cc: Option<Vec<u8>>,
    pub type4_ndef: Vec<u8>,
    pub read_error: Option<String>,
}

impl TagRawDump {
    pub fn from_ipc(source_label: String, evt: TagInspectedPayload) -> Self {
        use super::ndef_parser::decode_hex;
        Self {
            source_label,
            uid_hex: evt.uid.trim().to_ascii_uppercase(),
            technologies: evt.technologies,
            atqa_hex: evt.atqa_hex,
            sak_hex: evt.sak_hex,
            historical_hex: evt.historical_hex,
            get_version: evt.get_version_hex.as_deref().map(decode_hex),
            pages: decode_hex(&evt.pages_hex),
            page_size: usize::from(evt.page_size.max(4)),
            cfg_pages: evt.cfg_pages_hex.as_deref().map(decode_hex),
            cfg_start_page: evt.cfg_start_page,
            type4_cc: evt.type4_cc_hex.as_deref().map(decode_hex),
            type4_ndef: decode_hex(&evt.type4_ndef_hex),
            read_error: evt.read_error,
        }
    }
}
