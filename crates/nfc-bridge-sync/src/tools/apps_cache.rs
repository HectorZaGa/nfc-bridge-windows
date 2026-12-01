//! Caché persistente en disco de aplicaciones Android instaladas y sus iconos (`tools_apps_cache.json`).

use crate::config::app_data_file_path;
use crate::ipc::RemoteAppEntry;
use std::path::PathBuf;

pub fn apps_cache_file_path() -> PathBuf {
    app_data_file_path("tools_apps_cache.json")
}

pub fn load_cached_apps() -> Vec<RemoteAppEntry> {
    let path = apps_cache_file_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<RemoteAppEntry>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_cached_apps(items: &[RemoteAppEntry]) {
    let path = apps_cache_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(items) {
        let _ = std::fs::write(path, json);
    }
}

/// Decodifica una cadena Base64 estándar (RFC 4648) sin dependencias externas.
pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input
        .bytes()
        .filter(|&b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::with_capacity((clean.len() * 3) / 4);
    let mut i = 0;
    while i < clean.len() {
        let a = val(clean[i])?;
        let b = *clean.get(i + 1).and_then(|&x| if x == b'=' { None } else { val(x) }).as_ref()?;
        let c_opt = clean.get(i + 2).copied().filter(|&x| x != b'=');
        let d_opt = clean.get(i + 3).copied().filter(|&x| x != b'=');
        let c = match c_opt {
            Some(ch) => val(ch)?,
            None => 0,
        };
        let d = match d_opt {
            Some(ch) => val(ch)?,
            None => 0,
        };
        let triple = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((triple >> 16) & 0xFF) as u8);
        if c_opt.is_some() {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if d_opt.is_some() {
            out.push((triple & 0xFF) as u8);
        }
        i += 4;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::decode_base64;

    #[test]
    fn test_decode_base64_standard_vectors() {
        assert_eq!(decode_base64("SGVsbG8=").as_deref(), Some(b"Hello".as_slice()));
        assert_eq!(decode_base64("Zm9vYmFy").as_deref(), Some(b"foobar".as_slice()));
        assert_eq!(decode_base64("").as_deref(), Some(b"".as_slice()));
    }
}
