//! Subsistema de utilidades NFC para Windows (`NFC Bridge Tools`):
//! modelo técnico de etiquetas, parser NDEF/TLV, inspector de chips,
//! historial persistente y lector PC/SC (`winscard.dll`).

pub mod history;
pub mod model;
pub mod ndef_parser;
#[cfg(target_os = "windows")]
pub mod pcsc;
pub mod tag_inspector;

pub use history::{load_read_history, push_scan_to_history, save_read_history};
pub use model::{
    ChipFamily, NdefRecordKind, ParsedNdefRecord, TagMemoryProtection, TagRawDump, TagScanResult,
};
pub use tag_inspector::build_scan_result;
