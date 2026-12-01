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
/// Decodes an Android app icon PNG or raw RGBA square and returns `(width, height, unmultiplied_rgba)`.
pub fn decode_app_icon_rgba(b64: &str) -> Option<(usize, usize, Vec<u8>)> {
    let (w, h, mut rgba) = decode_app_icon_raw(b64)?;
    apply_smooth_corner_aa_if_opaque(w, h, &mut rgba);
    Some((w, h, rgba))
}

/// Decodes an Android app icon and resamples it to `target_px × target_px` in premultiplied-alpha
/// space before applying smooth corner antialiasing at native target pixels.
pub fn decode_app_icon_rgba_for_size(
    b64: &str,
    target_px: usize,
) -> Option<(usize, usize, Vec<u8>)> {
    let (w, h, rgba) = decode_app_icon_raw(b64)?;
    let dst = target_px.max(1);
    let mut out = if w == dst && h == dst {
        rgba
    } else {
        resample_rgba_area(w, h, &rgba, dst, dst)
    };
    apply_smooth_corner_aa_if_opaque(dst, dst, &mut out);
    Some((dst, dst, out))
}

fn decode_app_icon_raw(b64: &str) -> Option<(usize, usize, Vec<u8>)> {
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
        let rgba = match info.color_type {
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
            return Some((w, h, rgba));
        }
        return None;
    }

    for dim in [96usize, 64usize, 48usize, 24usize] {
        if raw.len() == dim * dim * 4 {
            return Some((dim, dim, raw));
        }
    }
    None
}

/// Resamples an unmultiplied RGBA image using premultiplied-alpha area averaging when
/// downscaling (avoiding non-mipmapped GPU minification aliasing) and bilinear filtering when upscaling.
pub fn resample_rgba_area(
    src_w: usize,
    src_h: usize,
    rgba: &[u8],
    dst_w: usize,
    dst_h: usize,
) -> Vec<u8> {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 || rgba.len() != src_w * src_h * 4 {
        return Vec::new();
    }
    if src_w == dst_w && src_h == dst_h {
        return rgba.to_vec();
    }

    let mut out = vec![0u8; dst_w * dst_h * 4];
    let scale_x = src_w as f64 / dst_w as f64;
    let scale_y = src_h as f64 / dst_h as f64;

    if dst_w <= src_w && dst_h <= src_h {
        for dy in 0..dst_h {
            let sy0 = dy as f64 * scale_y;
            let sy1 = (dy + 1) as f64 * scale_y;
            let iy0 = (sy0.floor() as usize).min(src_h - 1);
            let iy1 = ((sy1.ceil() as usize).saturating_sub(1)).min(src_h - 1);

            for dx in 0..dst_w {
                let sx0 = dx as f64 * scale_x;
                let sx1 = (dx + 1) as f64 * scale_x;
                let ix0 = (sx0.floor() as usize).min(src_w - 1);
                let ix1 = ((sx1.ceil() as usize).saturating_sub(1)).min(src_w - 1);

                let mut acc_r = 0.0f64;
                let mut acc_g = 0.0f64;
                let mut acc_b = 0.0f64;
                let mut acc_a = 0.0f64;
                let mut total_w = 0.0f64;

                for sy in iy0..=iy1 {
                    let wy = (sy1.min((sy + 1) as f64) - sy0.max(sy as f64)).max(0.0);
                    if wy <= 0.0 {
                        continue;
                    }
                    let row = sy * src_w;
                    for sx in ix0..=ix1 {
                        let wx = (sx1.min((sx + 1) as f64) - sx0.max(sx as f64)).max(0.0);
                        let w = wx * wy;
                        if w <= 0.0 {
                            continue;
                        }
                        let off = (row + sx) * 4;
                        let a = rgba[off + 3] as f64 / 255.0;
                        acc_r += rgba[off] as f64 * a * w;
                        acc_g += rgba[off + 1] as f64 * a * w;
                        acc_b += rgba[off + 2] as f64 * a * w;
                        acc_a += a * w;
                        total_w += w;
                    }
                }

                let dst_off = (dy * dst_w + dx) * 4;
                if total_w > 0.0 {
                    let mean_a = acc_a / total_w;
                    if mean_a > 1e-6 {
                        let inv_a = 1.0 / (mean_a * total_w);
                        out[dst_off] = (acc_r * inv_a).round().clamp(0.0, 255.0) as u8;
                        out[dst_off + 1] = (acc_g * inv_a).round().clamp(0.0, 255.0) as u8;
                        out[dst_off + 2] = (acc_b * inv_a).round().clamp(0.0, 255.0) as u8;
                        out[dst_off + 3] = (mean_a * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
        return out;
    }

    // Bilinear premultiplied-alpha fallback when upscaling legacy cached icons.
    for dy in 0..dst_h {
        let fy = ((dy as f64 + 0.5) * scale_y - 0.5).clamp(0.0, (src_h - 1) as f64);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(src_h - 1);
        let ty = fy - y0 as f64;
        for dx in 0..dst_w {
            let fx = ((dx as f64 + 0.5) * scale_x - 0.5).clamp(0.0, (src_w - 1) as f64);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(src_w - 1);
            let tx = fx - x0 as f64;

            let weights = [
                (y0, x0, (1.0 - tx) * (1.0 - ty)),
                (y0, x1, tx * (1.0 - ty)),
                (y1, x0, (1.0 - tx) * ty),
                (y1, x1, tx * ty),
            ];
            let mut acc_r = 0.0f64;
            let mut acc_g = 0.0f64;
            let mut acc_b = 0.0f64;
            let mut acc_a = 0.0f64;
            for (sy, sx, w) in weights {
                let off = (sy * src_w + sx) * 4;
                let a = rgba[off + 3] as f64 / 255.0;
                acc_r += rgba[off] as f64 * a * w;
                acc_g += rgba[off + 1] as f64 * a * w;
                acc_b += rgba[off + 2] as f64 * a * w;
                acc_a += a * w;
            }
            let dst_off = (dy * dst_w + dx) * 4;
            if acc_a > 1e-6 {
                out[dst_off] = (acc_r / acc_a).round().clamp(0.0, 255.0) as u8;
                out[dst_off + 1] = (acc_g / acc_a).round().clamp(0.0, 255.0) as u8;
                out[dst_off + 2] = (acc_b / acc_a).round().clamp(0.0, 255.0) as u8;
                out[dst_off + 3] = (acc_a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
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
    use super::{
        decode_app_icon_rgba, decode_app_icon_rgba_for_size, decode_base64, resample_rgba_area,
    };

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

    #[test]
    fn test_resample_rgba_area_downscale_preserves_alpha_and_color() {
        let mut src = vec![0u8; 64 * 64 * 4];
        for y in 0..64 {
            for x in 0..64 {
                let off = (y * 64 + x) * 4;
                if (16..48).contains(&x) && (16..48).contains(&y) {
                    src[off] = 240;
                    src[off + 1] = 100;
                    src[off + 2] = 20;
                    src[off + 3] = 255;
                }
            }
        }
        let dst = resample_rgba_area(64, 64, &src, 28, 28);
        assert_eq!(dst.len(), 28 * 28 * 4);
        // Center pixel must stay pure opaque orange without dark border fringing.
        let center = (14 * 28 + 14) * 4;
        assert_eq!(&dst[center..center + 4], &[240, 100, 20, 255]);
        // Outer corner must stay transparent.
        assert_eq!(dst[3], 0);
    }

    #[test]
    fn test_decode_app_icon_rgba_for_size_resamples_opaque_square() {
        // 48x48*4 = 9216 bytes -> 12288 chars base64 of all 0xFF (//8/...)
        let raw = vec![255u8; 48 * 48 * 4];
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut b64 = String::with_capacity(12288);
        for chunk in raw.as_chunks::<3>().0 {
            let n = ((chunk[0] as usize) << 16) | ((chunk[1] as usize) << 8) | (chunk[2] as usize);
            b64.push(TABLE[(n >> 18) & 63] as char);
            b64.push(TABLE[(n >> 12) & 63] as char);
            b64.push(TABLE[(n >> 6) & 63] as char);
            b64.push(TABLE[n & 63] as char);
        }
        let res = decode_app_icon_rgba_for_size(&b64, 28);
        assert!(matches!(res, Some((28, 28, ref v)) if v.len() == 28 * 28 * 4));
        let (_, _, rgba) = res.unwrap();
        // Smooth corner antialiasing rounds off (0,0) while center remains opaque white.
        assert_eq!(rgba[3], 0);
        let center = (14 * 28 + 14) * 4;
        assert_eq!(rgba[center + 3], 255);
    }
}
