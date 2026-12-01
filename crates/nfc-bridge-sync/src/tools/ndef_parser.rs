use super::model::{NdefRecordKind, ParsedNdefRecord};

pub const URI_PREFIXES: &[&str] = &[
    "",
    "http://www.",
    "https://www.",
    "http://",
    "https://",
    "tel:",
    "mailto:",
    "ftp://anonymous:anonymous@",
    "ftp://ftp.",
    "ftps://",
    "sftp://",
    "smb://",
    "nfs://",
    "ftp://",
    "dav://",
    "news:",
    "telnet://",
    "imap:",
    "rtsp://",
    "urn:",
    "pop:",
    "sip:",
    "sips:",
    "tftp:",
    "btspp://",
    "btl2cap://",
    "btgoep://",
    "tcpobex://",
    "irdaobex://",
    "file://",
    "urn:epc:id:",
    "urn:epc:tag:",
    "urn:epc:pat:",
    "urn:epc:raw:",
    "urn:epc:",
    "urn:nfc:",
];

pub fn encode_hex_upper(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02X}", b)).collect()
}

pub fn format_uid_colon(uid_hex: &str) -> String {
    let clean: String = uid_hex
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if clean.len() < 2 {
        return clean;
    }
    clean
        .as_bytes()
        .chunks(2)
        .filter_map(|c| std::str::from_utf8(c).ok())
        .collect::<Vec<_>>()
        .join(":")
}

pub fn decode_hex(input: &str) -> Vec<u8> {
    let clean: String = input.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    clean
        .as_bytes()
        .chunks(2)
        .filter_map(|pair| {
            if pair.len() == 2 {
                std::str::from_utf8(pair)
                    .ok()
                    .and_then(|s| u8::from_str_radix(s, 16).ok())
            } else {
                None
            }
        })
        .collect()
}

/// Extrae el Capability Container y el primer mensaje NDEF TLV (0x03) de páginas Type 2 (NTAG/Ultralight).
pub fn extract_type2_ndef_from_pages(pages: &[u8]) -> (bool, usize, bool, Vec<u8>) {
    if pages.len() < 16 {
        return (false, 0, false, Vec::new());
    }
    let cc = &pages[12..16];
    let has_cc = cc[0] == 0xE1;
    let max_ndef_bytes = if has_cc { usize::from(cc[2]) * 8 } else { 0 };
    let cc_ro = has_cc && (cc[3] & 0x0F) == 0x0F;

    let user = &pages[16..];
    let mut i = 0usize;
    while i < user.len() {
        let t = user[i];
        i += 1;
        match t {
            0x00 => continue,
            0xFE => break,
            _ => {
                if i >= user.len() {
                    break;
                }
                let len = if user[i] == 0xFF {
                    if i + 2 >= user.len() {
                        break;
                    }
                    let l = u16::from_be_bytes([user[i + 1], user[i + 2]]) as usize;
                    i += 3;
                    l
                } else {
                    let l = user[i] as usize;
                    i += 1;
                    l
                };
                if i + len > user.len() {
                    // Incluso si el volcado se cortó justo antes de llenar el resto, devolver lo disponible si es 0x03
                    if t == 0x03 {
                        return (true, max_ndef_bytes, cc_ro, user[i..].to_vec());
                    }
                    break;
                }
                if t == 0x03 {
                    return (true, max_ndef_bytes, cc_ro, user[i..i + len].to_vec());
                }
                i += len;
            }
        }
    }

    (has_cc, max_ndef_bytes, cc_ro, Vec::new())
}

/// Decodifica una secuencia binaria NDEF estándar (NFC Forum TS) en registros legibles.
pub fn parse_ndef_message(bytes: &[u8], lang_is_es: bool) -> Vec<ParsedNdefRecord> {
    if bytes.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut offset = 0usize;
    let mut idx = 0usize;

    while offset < bytes.len() {
        let flags = bytes[offset];
        offset += 1;
        let tnf = flags & 0x07;
        let sr = (flags & 0x10) != 0;
        let il = (flags & 0x08) != 0;
        let me = (flags & 0x40) != 0;

        if offset >= bytes.len() {
            break;
        }
        let type_len = bytes[offset] as usize;
        offset += 1;

        let payload_len = if sr {
            if offset >= bytes.len() {
                break;
            }
            let l = bytes[offset] as usize;
            offset += 1;
            l
        } else {
            if offset + 4 > bytes.len() {
                break;
            }
            let l = u32::from_be_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ]) as usize;
            offset += 4;
            l
        };

        let id_len = if il {
            if offset >= bytes.len() {
                break;
            }
            let l = bytes[offset] as usize;
            offset += 1;
            l
        } else {
            0
        };

        if offset + type_len + id_len + payload_len > bytes.len() {
            break;
        }

        let rec_type = &bytes[offset..offset + type_len];
        offset += type_len;
        let _rec_id = &bytes[offset..offset + id_len];
        offset += id_len;
        let payload = &bytes[offset..offset + payload_len];
        offset += payload_len;

        let header_size = 2 + if sr { 1 } else { 4 } + usize::from(il);
        let total_byte_size = header_size + type_len + id_len + payload_len;

        if tnf != 0x00 || type_len > 0 || payload_len > 0 {
            out.push(decode_single_record(
                idx,
                tnf,
                rec_type,
                payload,
                total_byte_size,
                lang_is_es,
            ));
            idx += 1;
        }

        if me {
            break;
        }
    }

    out
}

fn decode_single_record(
    index: usize,
    tnf: u8,
    rec_type: &[u8],
    payload: &[u8],
    total_byte_size: usize,
    lang_is_es: bool,
) -> ParsedNdefRecord {
    let raw_payload_hex = encode_hex_upper(payload);
    match tnf {
        0x01 => decode_well_known(index, rec_type, payload, total_byte_size, raw_payload_hex, lang_is_es),
        0x02 => decode_mime(index, rec_type, payload, total_byte_size, raw_payload_hex, lang_is_es),
        0x03 => {
            let uri = String::from_utf8_lossy(payload).trim().to_string();
            classify_uri_record(index, tnf, uri, total_byte_size, raw_payload_hex, lang_is_es)
        }
        0x04 => decode_external(index, rec_type, payload, total_byte_size, raw_payload_hex, lang_is_es),
        _ => {
            let type_str = String::from_utf8_lossy(rec_type).trim().to_string();
            let printable = ascii_or_utf8_preview(payload);
            ParsedNdefRecord {
                index,
                tnf,
                kind: NdefRecordKind::Unknown,
                type_label: if type_str.is_empty() {
                    format!("TNF {tnf}")
                } else {
                    type_str
                },
                summary: printable.unwrap_or_else(|| {
                    if lang_is_es {
                        format!("{} bytes sin formato", payload.len())
                    } else {
                        format!("{} raw bytes", payload.len())
                    }
                }),
                detail_lines: Vec::new(),
                copy_value: raw_payload_hex.clone(),
                raw_payload_hex,
                total_byte_size,
                open_url: None,
            }
        }
    }
}

fn decode_well_known(
    index: usize,
    rec_type: &[u8],
    payload: &[u8],
    total_byte_size: usize,
    raw_payload_hex: String,
    lang_is_es: bool,
) -> ParsedNdefRecord {
    if rec_type == b"T" && !payload.is_empty() {
        let status = payload[0];
        let is_utf16 = (status & 0x80) != 0;
        let lang_len = usize::from(status & 0x3F).min(payload.len().saturating_sub(1));
        let lang = String::from_utf8_lossy(&payload[1..1 + lang_len]).to_string();
        let text_bytes = &payload[1 + lang_len..];
        let text = if is_utf16 {
            decode_utf16_bytes(text_bytes)
        } else {
            String::from_utf8_lossy(text_bytes).to_string()
        };
        let mut details = Vec::new();
        if !lang.is_empty() {
            details.push(if lang_is_es {
                format!("Idioma: {lang}")
            } else {
                format!("Language: {lang}")
            });
        }
        return ParsedNdefRecord {
            index,
            tnf: 0x01,
            kind: NdefRecordKind::Text,
            type_label: if lang_is_es { "Texto" } else { "Text" }.to_string(),
            summary: text.clone(),
            detail_lines: details,
            raw_payload_hex,
            total_byte_size,
            copy_value: text,
            open_url: None,
        };
    }

    if rec_type == b"U" && !payload.is_empty() {
        let code = usize::from(payload[0]);
        let prefix = URI_PREFIXES.get(code).copied().unwrap_or("");
        let rest = String::from_utf8_lossy(&payload[1..]).to_string();
        let full_uri = format!("{prefix}{rest}");
        return classify_uri_record(index, 0x01, full_uri, total_byte_size, raw_payload_hex, lang_is_es);
    }

    if rec_type == b"Sp" {
        let inner = parse_ndef_message(payload, lang_is_es);
        let uri_rec = inner.iter().find(|r| {
            matches!(
                r.kind,
                NdefRecordKind::Uri | NdefRecordKind::Phone | NdefRecordKind::Email | NdefRecordKind::Location
            )
        });
        let title_rec = inner.iter().find(|r| r.kind == NdefRecordKind::Text);
        let summary = uri_rec
            .map(|r| r.summary.clone())
            .or_else(|| title_rec.map(|r| r.summary.clone()))
            .unwrap_or_else(|| "Smart Poster".to_string());
        let mut detail_lines = Vec::new();
        if let Some(t) = title_rec {
            if t.summary != summary {
                detail_lines.push(t.summary.clone());
            }
        }
        return ParsedNdefRecord {
            index,
            tnf: 0x01,
            kind: NdefRecordKind::SmartPoster,
            type_label: "Smart Poster".to_string(),
            copy_value: uri_rec.map(|r| r.copy_value.clone()).unwrap_or_else(|| summary.clone()),
            open_url: uri_rec.and_then(|r| r.open_url.clone()),
            summary,
            detail_lines,
            raw_payload_hex,
            total_byte_size,
        };
    }

    let type_str = String::from_utf8_lossy(rec_type).trim().to_string();
    let preview = ascii_or_utf8_preview(payload).unwrap_or_else(|| raw_payload_hex.clone());
    ParsedNdefRecord {
        index,
        tnf: 0x01,
        kind: NdefRecordKind::Unknown,
        type_label: format!("RTD ({type_str})"),
        copy_value: preview.clone(),
        summary: preview,
        detail_lines: Vec::new(),
        raw_payload_hex,
        total_byte_size,
        open_url: None,
    }
}

fn classify_uri_record(
    index: usize,
    tnf: u8,
    uri: String,
    total_byte_size: usize,
    raw_payload_hex: String,
    lang_is_es: bool,
) -> ParsedNdefRecord {
    let lower = uri.to_ascii_lowercase();
    let (kind, type_label, open_url) = if lower.starts_with("tel:") {
        (
            NdefRecordKind::Phone,
            if lang_is_es { "Teléfono" } else { "Phone" }.to_string(),
            Some(uri.clone()),
        )
    } else if lower.starts_with("mailto:") {
        (
            NdefRecordKind::Email,
            if lang_is_es { "Correo" } else { "Email" }.to_string(),
            Some(uri.clone()),
        )
    } else if lower.starts_with("geo:") {
        (
            NdefRecordKind::Location,
            if lang_is_es { "Ubicación" } else { "Location" }.to_string(),
            Some(uri.clone()),
        )
    } else if lower.starts_with("http://") || lower.starts_with("https://") {
        (NdefRecordKind::Uri, "URL / Enlace".to_string(), Some(uri.clone()))
    } else {
        (NdefRecordKind::Uri, "URI".to_string(), None)
    };

    ParsedNdefRecord {
        index,
        tnf,
        kind,
        type_label,
        copy_value: uri.clone(),
        summary: uri,
        detail_lines: Vec::new(),
        raw_payload_hex,
        total_byte_size,
        open_url,
    }
}

fn decode_mime(
    index: usize,
    rec_type: &[u8],
    payload: &[u8],
    total_byte_size: usize,
    raw_payload_hex: String,
    lang_is_es: bool,
) -> ParsedNdefRecord {
    let mime = String::from_utf8_lossy(rec_type).trim().to_ascii_lowercase();
    if mime == "application/vnd.wfa.wsc" {
        return decode_wifi_wsc(index, payload, total_byte_size, raw_payload_hex, lang_is_es);
    }
    if mime == "application/vnd.bluetooth.ep.oob" {
        return decode_bt_oob(index, payload, total_byte_size, raw_payload_hex, lang_is_es);
    }
    if mime == "text/vcard" || mime == "text/x-vcard" {
        let text = String::from_utf8_lossy(payload).to_string();
        let mut fn_name = None;
        let mut details = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(v) = trimmed.strip_prefix("FN:") {
                fn_name = Some(v.trim().to_string());
            } else if let Some((_, v)) = trimmed.split_once(':') {
                let k = trimmed.split(':').next().unwrap_or("");
                if (k.starts_with("TEL") || k.starts_with("EMAIL") || k.starts_with("ORG"))
                    && !v.trim().is_empty()
                {
                    details.push(format!("{}: {}", k.split(';').next().unwrap_or(k), v.trim()));
                }
            }
        }
        let summary = fn_name.unwrap_or_else(|| "vCard".to_string());
        return ParsedNdefRecord {
            index,
            tnf: 0x02,
            kind: NdefRecordKind::VCard,
            type_label: "vCard".to_string(),
            copy_value: text,
            summary,
            detail_lines: details,
            raw_payload_hex,
            total_byte_size,
            open_url: None,
        };
    }

    let summary = ascii_or_utf8_preview(payload).unwrap_or_else(|| {
        if lang_is_es {
            format!("Datos MIME ({} B)", payload.len())
        } else {
            format!("MIME payload ({} B)", payload.len())
        }
    });
    ParsedNdefRecord {
        index,
        tnf: 0x02,
        kind: NdefRecordKind::Mime,
        type_label: format!("MIME • {mime}"),
        copy_value: summary.clone(),
        summary,
        detail_lines: Vec::new(),
        raw_payload_hex,
        total_byte_size,
        open_url: None,
    }
}

fn decode_wifi_wsc(
    index: usize,
    payload: &[u8],
    total_byte_size: usize,
    raw_payload_hex: String,
    lang_is_es: bool,
) -> ParsedNdefRecord {
    let mut ssid = None;
    let mut key = None;
    let mut auth = None;
    parse_wsc_tlv(payload, &mut ssid, &mut key, &mut auth);

    let mut details = Vec::new();
    if let Some(a) = auth {
        details.push(if lang_is_es {
            format!("Seguridad: {a}")
        } else {
            format!("Security: {a}")
        });
    }
    if let Some(ref k) = key {
        if !k.is_empty() {
            details.push(if lang_is_es {
                format!("Clave: {k}")
            } else {
                format!("Key: {k}")
            });
        }
    }
    let ssid_str = ssid.unwrap_or_else(|| "Wi-Fi".to_string());
    ParsedNdefRecord {
        index,
        tnf: 0x02,
        kind: NdefRecordKind::Wifi,
        type_label: "Wi-Fi (WSC)".to_string(),
        copy_value: ssid_str.clone(),
        summary: ssid_str,
        detail_lines: details,
        raw_payload_hex,
        total_byte_size,
        open_url: None,
    }
}

fn parse_wsc_tlv(
    data: &[u8],
    ssid: &mut Option<String>,
    key: &mut Option<String>,
    auth: &mut Option<&'static str>,
) {
    let mut i = 0usize;
    while i + 4 <= data.len() {
        let tag = u16::from_be_bytes([data[i], data[i + 1]]);
        let len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        i += 4;
        if i + len > data.len() {
            break;
        }
        let val = &data[i..i + len];
        i += len;
        match tag {
            0x100E => parse_wsc_tlv(val, ssid, key, auth),
            0x1045 => *ssid = Some(String::from_utf8_lossy(val).to_string()),
            0x1027 => *key = Some(String::from_utf8_lossy(val).to_string()),
            0x1003 if val.len() >= 2 => {
                let code = u16::from_be_bytes([val[0], val[1]]);
                *auth = Some(match code {
                    0x0001 => "Open",
                    0x0002 => "WPA-Personal",
                    0x0004 => "Shared",
                    0x0020 => "WPA2-Personal",
                    0x0022 => "WPA/WPA2-Personal",
                    _ => "WPA/WPA2",
                });
            }
            _ => {}
        }
    }
}

fn decode_bt_oob(
    index: usize,
    payload: &[u8],
    total_byte_size: usize,
    raw_payload_hex: String,
    lang_is_es: bool,
) -> ParsedNdefRecord {
    let mac = if payload.len() >= 8 {
        payload[2..8]
            .iter()
            .rev()
            .map(|b| format!("{:02X}", b))
            .collect::<Vec<_>>()
            .join(":")
    } else {
        String::new()
    };
    let mut local_name = None;
    let mut i = 8usize;
    while i < payload.len() {
        let len = payload[i] as usize;
        if len == 0 || i + 1 + len > payload.len() {
            break;
        }
        let ad_type = payload[i + 1];
        if (ad_type == 0x08 || ad_type == 0x09) && len > 1 {
            local_name = Some(String::from_utf8_lossy(&payload[i + 2..i + 1 + len]).to_string());
        }
        i += 1 + len;
    }
    let summary = local_name.unwrap_or_else(|| {
        if mac.is_empty() {
            "Bluetooth OOB".to_string()
        } else {
            mac.clone()
        }
    });
    let mut detail_lines = Vec::new();
    if !mac.is_empty() && mac != summary {
        detail_lines.push(if lang_is_es {
            format!("Dirección MAC: {mac}")
        } else {
            format!("MAC Address: {mac}")
        });
    }
    ParsedNdefRecord {
        index,
        tnf: 0x02,
        kind: NdefRecordKind::Bluetooth,
        type_label: "Bluetooth OOB".to_string(),
        copy_value: if mac.is_empty() { summary.clone() } else { mac },
        summary,
        detail_lines,
        raw_payload_hex,
        total_byte_size,
        open_url: None,
    }
}

fn decode_external(
    index: usize,
    rec_type: &[u8],
    payload: &[u8],
    total_byte_size: usize,
    raw_payload_hex: String,
    lang_is_es: bool,
) -> ParsedNdefRecord {
    let type_str = String::from_utf8_lossy(rec_type).trim().to_string();
    if type_str.eq_ignore_ascii_case("android.com:pkg") {
        let pkg = String::from_utf8_lossy(payload).trim().to_string();
        return ParsedNdefRecord {
            index,
            tnf: 0x04,
            kind: NdefRecordKind::Application,
            type_label: if lang_is_es {
                "Aplicación Android"
            } else {
                "Android App"
            }
            .to_string(),
            copy_value: pkg.clone(),
            summary: pkg,
            detail_lines: vec!["android.com:pkg".to_string()],
            raw_payload_hex,
            total_byte_size,
            open_url: None,
        };
    }

    let summary = ascii_or_utf8_preview(payload).unwrap_or_else(|| raw_payload_hex.clone());
    ParsedNdefRecord {
        index,
        tnf: 0x04,
        kind: NdefRecordKind::External,
        type_label: format!("Ext • {type_str}"),
        copy_value: summary.clone(),
        summary,
        detail_lines: Vec::new(),
        raw_payload_hex,
        total_byte_size,
        open_url: None,
    }
}

fn decode_utf16_bytes(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[hi, lo]| u16::from_be_bytes([hi, lo]))
        .collect();
    String::from_utf16_lossy(&units)
}

fn ascii_or_utf8_preview(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    let s = std::str::from_utf8(bytes).ok()?;
    if s.chars().all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t')) {
        Some(s.trim().to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_type2_tlv_and_parse_uri_and_text() {
        // NDEF msg: Text ("es", "Hola") + URI ("https://", "nfcbridge.app")
        // Record 1: MB=1, ME=0, SR=1, TNF=1 -> 0x91, type_len=1, pay_len=7, 'T', 0x02, 'e','s', "Hola"
        // Record 2: MB=0, ME=1, SR=1, TNF=1 -> 0x51, type_len=1, pay_len=14, 'U', 0x04, "nfcbridge.app"
        let msg = vec![
            0x91, 0x01, 0x07, b'T', 0x02, b'e', b's', b'H', b'o', b'l', b'a',
            0x51, 0x01, 0x0E, b'U', 0x04, b'n', b'f', b'c', b'b', b'r', b'i', b'd', b'g', b'e', b'.', b'a', b'p', b'p',
        ];
        let mut pages = vec![0u8; 16];
        pages[12] = 0xE1;
        pages[13] = 0x10;
        pages[14] = 0x3F; // 504 bytes (NTAG215)
        pages[15] = 0x00;
        pages.push(0x03);
        pages.push(msg.len() as u8);
        pages.extend_from_slice(&msg);
        pages.push(0xFE);

        let (has_cc, max_bytes, cc_ro, extracted) = extract_type2_ndef_from_pages(&pages);
        assert!(has_cc);
        assert_eq!(max_bytes, 504);
        assert!(!cc_ro);
        assert_eq!(extracted, msg);

        let recs = parse_ndef_message(&extracted, true);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].kind, NdefRecordKind::Text);
        assert_eq!(recs[0].summary, "Hola");
        assert_eq!(recs[1].kind, NdefRecordKind::Uri);
        assert_eq!(recs[1].summary, "https://nfcbridge.app");
        assert_eq!(recs[1].open_url.as_deref(), Some("https://nfcbridge.app"));
    }

    #[test]
    fn test_parse_wifi_wsc_record() {
        let mut cred = Vec::new();
        // SSID: TestNet
        cred.extend_from_slice(&[0x10, 0x45, 0x00, 0x07]);
        cred.extend_from_slice(b"TestNet");
        // Auth: WPA2-Personal (0x0020)
        cred.extend_from_slice(&[0x10, 0x03, 0x00, 0x02, 0x00, 0x20]);
        // Key: secret12
        cred.extend_from_slice(&[0x10, 0x27, 0x00, 0x08]);
        cred.extend_from_slice(b"secret12");

        let mut payload = vec![0x10, 0x0E, 0x00, cred.len() as u8];
        payload.extend_from_slice(&cred);

        let mime = b"application/vnd.wfa.wsc";
        let mut ndef = vec![0xD2, mime.len() as u8, payload.len() as u8];
        ndef.extend_from_slice(mime);
        ndef.extend_from_slice(&payload);

        let recs = parse_ndef_message(&ndef, false);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].kind, NdefRecordKind::Wifi);
        assert_eq!(recs[0].summary, "TestNet");
        assert!(recs[0].detail_lines.iter().any(|l| l.contains("WPA2-Personal")));
        assert!(recs[0].detail_lines.iter().any(|l| l.contains("secret12")));
    }
}
