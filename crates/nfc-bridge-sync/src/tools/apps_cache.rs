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

/// Decodifica el icono de una app desde PNG (preferido, alta resolución) o RGBA crudo (`24x24`/`48x48`/`64x64`),
/// devolviendo `(ancho, alto, rgba8)`. Si las esquinas exteriores son totalmente opacas (icono cuadrado),
/// suaviza los bordes con un recorte redondeado anti-aliased para evitar dientes de sierra.
pub fn decode_app_icon_rgba(b64: &str) -> Option<(usize, usize, Vec<u8>)> {
    let raw = decode_base64(b64)?;
    if raw.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(&raw));
        decoder.set_transformations(
            png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA,
        );
        let mut reader = decoder.read_info().ok()?;
        let buf_len = reader.output_buffer_size()?;
        let mut buf = vec![0u8; buf_len];
        let info = reader.next_frame(&mut buf).ok()?;
        buf.truncate(info.buffer_size());
        let w = info.width as usize;
        let h = info.height as usize;
        let mut rgba = match info.color_type {
            png::ColorType::Rgba => buf,
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity(w * h * 4);
                for px in buf.as_chunks::<3>().0 {
                    out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = Vec::with_capacity(w * h * 4);
                for px in buf.as_chunks::<2>().0 {
                    out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
                }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = Vec::with_capacity(w * h * 4);
                for &g in &buf {
                    out.extend_from_slice(&[g, g, g, 255]);
                }
                out
            }
            png::ColorType::Indexed => return None,
        };
        if w > 0 && h > 0 && rgba.len() == w * h * 4 {
            apply_smooth_corner_aa_if_opaque(w, h, &mut rgba);
            return Some((w, h, rgba));
        }
        return None;
    }

    for dim in [64usize, 48usize, 24usize] {
        if raw.len() == dim * dim * 4 {
            let mut rgba = raw;
            apply_smooth_corner_aa_if_opaque(dim, dim, &mut rgba);
            return Some((dim, dim, rgba));
        }
    }
    None
}

fn apply_smooth_corner_aa_if_opaque(w: usize, h: usize, rgba: &mut [u8]) {
    if w < 16 || h < 16 || rgba.len() != w * h * 4 {
        return;
    }
    let tl_a = rgba[3];
    let tr_a = rgba[(w - 1) * 4 + 3];
    let bl_a = rgba[(h - 1) * w * 4 + 3];
    let br_a = rgba[(h * w - 1) * 4 + 3];
    if tl_a < 230 || tr_a < 230 || bl_a < 230 || br_a < 230 {
        return;
    }
    let wf = w as f32;
    let hf = h as f32;
    let r = (wf.min(hf) * 0.22).max(3.0);
    let inner_x = (wf * 0.5) - r;
    let inner_y = (hf * 0.5) - r;
    let cx0 = wf * 0.5;
    let cy0 = hf * 0.5;
    for y in 0..h {
        let dy = ((y as f32 + 0.5) - cy0).abs() - inner_y;
        for x in 0..w {
            let dx = ((x as f32 + 0.5) - cx0).abs() - inner_x;
            if dx > 0.0 || dy > 0.0 {
                let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
                if dist > -0.75 {
                    let cov = (0.5 - dist / 1.5).clamp(0.0, 1.0);
                    let idx = (y * w + x) * 4 + 3;
                    rgba[idx] = ((rgba[idx] as f32) * cov).round() as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_app_icon_rgba, decode_base64};

    #[test]
    fn test_decode_base64_standard_vectors() {
        assert_eq!(decode_base64("SGVsbG8=").as_deref(), Some(b"Hello".as_slice()));
        assert_eq!(decode_base64("Zm9vYmFy").as_deref(), Some(b"foobar".as_slice()));
        assert_eq!(decode_base64("").as_deref(), Some(b"".as_slice()));
    }

    #[test]
    fn test_decode_legacy_24x24_rgba() {
        // 24*24*4 = 2304 bytes -> 3072 chars base64 ('A' repeated)
        let b64 = "A".repeat(3072);
        let decoded = decode_app_icon_rgba(&b64);
        assert!(matches!(decoded, Some((24, 24, ref v)) if v.len() == 2304));
    }
}
