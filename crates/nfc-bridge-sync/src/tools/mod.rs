//! Subsistema de utilidades NFC para Windows (`NFC Bridge Tools`):
//! modelo técnico de etiquetas, parser NDEF/TLV, inspector de chips,
//! historial persistente y lector PC/SC (`winscard.dll`).

pub mod apps_cache;
pub mod catalog;
pub mod flags_data;
pub mod google_contacts;
pub mod history;
pub mod model;
pub mod ndef_encoder;
pub mod ndef_parser;
#[cfg(target_os = "windows")]
pub mod pcsc;
pub mod profiles;
pub mod tag_inspector;

pub use history::{load_read_history, push_scan_to_history, save_read_history};
pub use model::{
    ChipFamily, NdefRecordKind, ParsedNdefRecord, TagMemoryProtection, TagRawDump, TagScanResult,
};
pub use ndef_encoder::{
    calculate_message_byte_size, encode_message_bytes, parse_csv_to_batches,
    parsed_record_to_spec, summarize_spec, NdefRecordCategory, NdefRecordSpec, NdefRecordType,
    TagProfile,
};
pub use profiles::{
    delete_profile, export_profiles_json, import_profiles_json, load_write_profiles,
    save_or_update_profile, save_write_profiles,
};
pub use tag_inspector::build_scan_result;
