use super::model::TagScanResult;
use crate::config::app_data_file_path;
use std::path::PathBuf;

pub const MAX_READ_HISTORY: usize = 50;

pub fn history_file_path() -> PathBuf {
    app_data_file_path("tools_read_history.json")
}

pub fn load_read_history() -> Vec<TagScanResult> {
    let path = history_file_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<TagScanResult>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_read_history(items: &[TagScanResult]) {
    let path = history_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(items) {
        let _ = std::fs::write(path, json);
    }
}

pub fn push_scan_to_history(
    history: &mut Vec<TagScanResult>,
    scan: TagScanResult,
    max_entries: usize,
) -> String {
    let id = scan.id.clone();
    history.insert(0, scan);
    if history.len() > max_entries {
        history.truncate(max_entries);
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::model::{ChipFamily, TagMemoryProtection};

    fn dummy_scan(id: &str) -> TagScanResult {
        TagScanResult {
            id: id.to_string(),
            timestamp_unix_ms: 1,
            uid_hex: "04112233".to_string(),
            uid_colon_hex: "04:11:22:33".to_string(),
            technologies: vec!["NfcA".to_string()],
            chip_family: ChipFamily::Ntag213,
            chip_display_name: "NTAG213".to_string(),
            tag_standard_label: "ISO 14443-3A".to_string(),
            memory_summary: String::new(),
            atqa_hex: "0x0044".to_string(),
            sak_hex: "0x00".to_string(),
            historical_hex: String::new(),
            total_user_bytes: 144,
            max_ndef_bytes: 144,
            used_ndef_bytes: 0,
            is_ndef_formatted: false,
            is_writable: true,
            protection: TagMemoryProtection::None,
            ndef_records: Vec::new(),
            raw_ndef_hex: String::new(),
            pages_hex: String::new(),
            total_pages: 45,
            page_size_bytes: 4,
            source_label: "Test".to_string(),
            read_error: None,
        }
    }

    #[test]
    fn test_push_scan_caps_history() {
        let mut hist = Vec::new();
        for i in 0..5 {
            push_scan_to_history(&mut hist, dummy_scan(&format!("s{i}")), 3);
        }
        assert_eq!(hist.len(), 3);
        assert_eq!(hist[0].id, "s4");
        assert_eq!(hist[2].id, "s2");
    }
}
