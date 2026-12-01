//! Persistencia de perfiles de escritura NDEF (`tools_write_profiles.json`) compatible
//! en formato JSON con `WriteProfilesRepository` de Android (`TagProfile`).

use super::ndef_encoder::{next_unique_id, NdefRecordSpec, TagProfile};
use crate::config::app_data_file_path;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn write_profiles_file_path() -> PathBuf {
    app_data_file_path("tools_write_profiles.json")
}

pub fn load_write_profiles() -> Vec<TagProfile> {
    let path = write_profiles_file_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<TagProfile>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_write_profiles(items: &[TagProfile]) {
    let path = write_profiles_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(items) {
        let _ = std::fs::write(path, json);
    }
}

pub fn save_or_update_profile(
    profiles: &mut Vec<TagProfile>,
    name: &str,
    notes: &str,
    records: Vec<NdefRecordSpec>,
    existing_id: Option<&str>,
) -> TagProfile {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let prev = existing_id.and_then(|id| profiles.iter().find(|p| p.id == id).cloned());
    let clean_name = name.trim();
    let final_name = if clean_name.is_empty() {
        "NFC Profile".to_string()
    } else {
        clean_name.to_string()
    };
    let saved = TagProfile {
        id: prev
            .as_ref()
            .map(|p| p.id.clone())
            .unwrap_or_else(|| next_unique_id("prof")),
        name: final_name,
        notes: notes.trim().to_string(),
        created_at_ms: prev.as_ref().map(|p| p.created_at_ms).unwrap_or(now_ms),
        updated_at_ms: now_ms,
        records,
    };
    profiles.retain(|p| p.id != saved.id);
    profiles.insert(0, saved.clone());
    save_write_profiles(profiles);
    saved
}

pub fn delete_profile(profiles: &mut Vec<TagProfile>, id: &str) {
    profiles.retain(|p| p.id != id);
    save_write_profiles(profiles);
}

pub fn export_profiles_json(profiles: &[TagProfile]) -> Result<String, String> {
    serde_json::to_string_pretty(profiles).map_err(|e| e.to_string())
}

pub fn import_profiles_json(profiles: &mut Vec<TagProfile>, raw_json: &str) -> Result<usize, String> {
    let incoming: Vec<TagProfile> = serde_json::from_str(raw_json).map_err(|e| e.to_string())?;
    let mut by_id: HashMap<String, TagProfile> = profiles
        .drain(..)
        .map(|p| (p.id.clone(), p))
        .collect();
    let mut count = 0usize;
    for mut prof in incoming {
        if prof.id.trim().is_empty() {
            prof.id = next_unique_id("prof");
        }
        by_id.insert(prof.id.clone(), prof);
        count += 1;
    }
    let mut merged: Vec<TagProfile> = by_id.into_values().collect();
    merged.sort_by_key(|a| std::cmp::Reverse(a.updated_at_ms));
    *profiles = merged;
    save_write_profiles(profiles);
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ndef_encoder::NdefRecordType;
    use std::collections::BTreeMap;

    #[test]
    fn test_profile_android_json_compat() {
        let android_json = r#"[
          {
            "id": "p-1",
            "name": "Tarjeta Visita",
            "notes": "Oficina",
            "createdAtMs": 1700000000000,
            "updatedAtMs": 1700000001000,
            "records": [
              {
                "id": "r-1",
                "type": "TEXT",
                "fields": {"lang": "es", "text": "Hola"},
                "rawPayloadHex": ""
              }
            ]
          }
        ]"#;
        let parsed: Vec<TagProfile> = serde_json::from_str(android_json).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].records[0].record_type, NdefRecordType::Text);
        assert_eq!(
            parsed[0].records[0].fields.get("text").map(String::as_str),
            Some("Hola")
        );

        let mut fields = BTreeMap::new();
        fields.insert("url".to_string(), "https://nfcbridge.app".to_string());
        let p = TagProfile {
            id: "p-2".to_string(),
            name: "Web".to_string(),
            notes: String::new(),
            created_at_ms: 10,
            updated_at_ms: 20,
            records: vec![NdefRecordSpec::new(NdefRecordType::Uri, fields)],
        };
        let encoded = export_profiles_json(&[p]).unwrap();
        assert!(encoded.contains("\"createdAtMs\""));
        assert!(encoded.contains("\"URI\""));
        assert!(encoded.contains("\"rawPayloadHex\""));
    }
}
