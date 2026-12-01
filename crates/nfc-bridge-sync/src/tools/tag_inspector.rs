use super::model::{ChipFamily, TagMemoryProtection, TagRawDump, TagScanResult};
use super::ndef_parser::{
    encode_hex_upper, extract_type2_ndef_from_pages, format_uid_colon, parse_ndef_message,
};

pub fn parse_ntag_get_version(ver: &[u8]) -> Option<ChipFamily> {
    let off = if ver.len() >= 8 && ver[1] == 0x04 {
        1
    } else if ver.len() >= 7 && ver[0] == 0x04 {
        0
    } else {
        return None;
    };
    let prod_type = ver[off + 1];
    let sub_type = ver[off + 2];
    let storage = ver[off + 5];
    if prod_type != 0x04 {
        return None;
    }
    Some(match (sub_type, storage) {
        (0x05, 0x15) => ChipFamily::NtagI2cPlus2k,
        (0x05, 0x13) => ChipFamily::NtagI2c1k,
        (0x06, 0x0F) => ChipFamily::Ntag213Tt,
        (0x08, _) => ChipFamily::Ntag223Dna,
        (0x09, _) => ChipFamily::Ntag224Dna,
        (0x02, 0x0B) => ChipFamily::Ntag210u,
        (_, 0x0B) => ChipFamily::Ntag210,
        (_, 0x0E) => ChipFamily::Ntag212,
        (_, 0x0F) => ChipFamily::Ntag213,
        (_, 0x11) => ChipFamily::Ntag215,
        (_, 0x13) => ChipFamily::Ntag216,
        _ => ChipFamily::Ntag21xUnknown,
    })
}

pub fn parse_isodep_get_version(ver: &[u8]) -> Option<(ChipFamily, usize)> {
    if ver.len() < 7 {
        return None;
    }
    let off = if ver[0] == 0x04 {
        0
    } else if ver.len() >= 8 && ver[1] == 0x04 {
        1
    } else {
        return None;
    };
    let prod_type = ver[off + 1];
    let major = ver[off + 3];
    let storage = ver[off + 5];
    let approx = if (0x0E..=0x24).contains(&storage) {
        1usize << (storage >> 1)
    } else {
        0
    };
    let family = match prod_type {
        0x04 => {
            if storage == 0x11 {
                ChipFamily::Ntag424Dna
            } else {
                ChipFamily::IsoDep
            }
        }
        0x01 => match major {
            0x12 => ChipFamily::MifareDesfireEv2,
            0x33 => ChipFamily::MifareDesfireEv3,
            _ => ChipFamily::MifareDesfire,
        },
        _ => return None,
    };
    let bytes = if family == ChipFamily::Ntag424Dna {
        256
    } else {
        approx
    };
    Some((family, bytes))
}

pub fn classify_chip(
    techs: &[String],
    sak: u8,
    atqa: u16,
    get_version: Option<&[u8]>,
    max_ndef_bytes: usize,
    uid_bytes: &[u8],
) -> ChipFamily {
    let has_ul = techs
        .iter()
        .any(|t| t.eq_ignore_ascii_case("MifareUltralight") || t.eq_ignore_ascii_case("Ultralight"));
    let has_classic = techs.iter().any(|t| t.eq_ignore_ascii_case("MifareClassic"));
    let has_isodep = techs.iter().any(|t| t.eq_ignore_ascii_case("IsoDep"));
    let has_nfca = techs.iter().any(|t| t.eq_ignore_ascii_case("NfcA"));
    let has_nfcf = techs.iter().any(|t| t.eq_ignore_ascii_case("NfcF"));
    let has_nfcv = techs.iter().any(|t| t.eq_ignore_ascii_case("NfcV"));

    if let Some(ver) = get_version {
        if has_isodep {
            if let Some((fam, _)) = parse_isodep_get_version(ver) {
                return fam;
            }
        }
        if let Some(fam) = parse_ntag_get_version(ver) {
            return fam;
        }
    }

    if has_classic || sak == 0x08 || sak == 0x18 {
        return if sak == 0x18 {
            ChipFamily::MifareClassic4k
        } else {
            ChipFamily::MifareClassic1k
        };
    }

    if has_ul || (has_nfca && sak == 0x00 && !has_isodep) {
        return match max_ndef_bytes {
            46..=64 => ChipFamily::MifareUltralight,
            112..=129 => ChipFamily::Ntag212,
            130..=160 => ChipFamily::Ntag213,
            480..=520 => ChipFamily::Ntag215,
            860..=920 => ChipFamily::Ntag216,
            1800..=2048 => ChipFamily::NtagI2cPlus2k,
            _ => ChipFamily::Ntag21xUnknown,
        };
    }

    if has_isodep {
        if uid_bytes.first().copied() == Some(0x02) {
            return ChipFamily::St25Ta;
        }
        if sak == 0x20 && atqa == 0x0344 {
            return ChipFamily::MifareDesfire;
        }
        return ChipFamily::IsoDep;
    }

    if has_nfcf {
        return ChipFamily::Felica;
    }
    if has_nfcv {
        if uid_bytes.get(6).copied() == Some(0x02) {
            return ChipFamily::St25Tv;
        }
        return ChipFamily::Iso15693;
    }

    ChipFamily::Unknown
}

fn resolve_tag_standard(techs: &[String]) -> &'static str {
    let has = |name: &str| techs.iter().any(|t| t.eq_ignore_ascii_case(name));
    if has("IsoDep") {
        "ISO 14443-4"
    } else if has("NfcA") {
        "ISO 14443-3A"
    } else if has("NfcB") {
        "ISO 14443-3B"
    } else if has("NfcF") {
        "JIS X 6319-4 (FeliCa)"
    } else if has("NfcV") {
        "ISO 15693"
    } else {
        ""
    }
}

fn format_memory_summary(
    family: ChipFamily,
    total_pages: usize,
    page_size: usize,
    user_bytes: usize,
    lang_is_es: bool,
) -> String {
    match family {
        ChipFamily::MifareClassic1k => {
            if lang_is_es {
                "1 kB : 16 sectores × 4 bloques (16 B/bloque)".to_string()
            } else {
                "1 kB : 16 sectors × 4 blocks (16 B/block)".to_string()
            }
        }
        ChipFamily::MifareClassic4k => {
            if lang_is_es {
                "4 kB : 40 sectores (16 B/bloque)".to_string()
            } else {
                "4 kB : 40 sectors (16 B/block)".to_string()
            }
        }
        ChipFamily::Ntag210
        | ChipFamily::Ntag210u
        | ChipFamily::Ntag212
        | ChipFamily::Ntag213
        | ChipFamily::Ntag213Tt
        | ChipFamily::Ntag215
        | ChipFamily::Ntag216
        | ChipFamily::Ntag223Dna
        | ChipFamily::Ntag224Dna
        | ChipFamily::NtagI2c1k
        | ChipFamily::NtagI2cPlus2k
        | ChipFamily::Ntag21xUnknown
        | ChipFamily::MifareUltralight
        | ChipFamily::MifareUltralightC => {
            if total_pages > 0 {
                if lang_is_es {
                    format!("{user_bytes} B útiles : {total_pages} páginas ({page_size} B/pág)")
                } else {
                    format!("{user_bytes} B usable : {total_pages} pages ({page_size} B/page)")
                }
            } else {
                String::new()
            }
        }
        ChipFamily::St25Tv | ChipFamily::Iso15693 => {
            if total_pages > 0 {
                if lang_is_es {
                    format!("{user_bytes} B útiles : {total_pages} bloques ({page_size} B/bloque)")
                } else {
                    format!("{user_bytes} B usable : {total_pages} blocks ({page_size} B/block)")
                }
            } else if user_bytes > 0 {
                format!("{user_bytes} B")
            } else {
                String::new()
            }
        }
        ChipFamily::MifareDesfire
        | ChipFamily::MifareDesfireEv2
        | ChipFamily::MifareDesfireEv3
        | ChipFamily::Ntag424Dna
        | ChipFamily::St25Ta
        | ChipFamily::IsoDep
        | ChipFamily::Felica => {
            if user_bytes > 0 {
                format!("{user_bytes} B NDEF")
            } else {
                String::new()
            }
        }
        ChipFamily::Unknown => {
            if user_bytes > 0 {
                format!("{user_bytes} B")
            } else {
                String::new()
            }
        }
    }
}

pub fn build_scan_result(dump: TagRawDump, lang_is_es: bool, timestamp_unix_ms: u64) -> TagScanResult {
    let uid_hex = dump.uid_hex.to_ascii_uppercase();
    let uid_colon_hex = format_uid_colon(&uid_hex);
    let uid_bytes = super::ndef_parser::decode_hex(&uid_hex);
    let sak = parse_hex_u8(&dump.sak_hex).unwrap_or(0);
    let atqa = parse_hex_u16(&dump.atqa_hex).unwrap_or(0);

    let mut is_ndef_formatted = false;
    let mut max_ndef_bytes = 0usize;
    let mut cc_ro = false;
    let mut raw_ndef_bytes = Vec::new();

    if !dump.type4_ndef.is_empty() || dump.type4_cc.is_some() {
        is_ndef_formatted = true;
        if let Some(ref cc) = dump.type4_cc {
            if cc.len() >= 15 {
                max_ndef_bytes = usize::from(u16::from_be_bytes([cc[11], cc[12]]));
                cc_ro = cc[14] == 0xFF;
            } else if cc.len() >= 5 {
                max_ndef_bytes = usize::from(u16::from_be_bytes([cc[3], cc[4]]));
            }
        }
        raw_ndef_bytes = dump.type4_ndef.clone();
    } else if !dump.pages.is_empty() {
        let (has_cc, max_sz, ro, ndef) = extract_type2_ndef_from_pages(&dump.pages);
        is_ndef_formatted = has_cc || !ndef.is_empty();
        max_ndef_bytes = max_sz;
        cc_ro = ro;
        raw_ndef_bytes = ndef;
    }

    let chip_family = classify_chip(
        &dump.technologies,
        sak,
        atqa,
        dump.get_version.as_deref(),
        max_ndef_bytes,
        &uid_bytes,
    );
    let (default_user, default_pages) = chip_family.defaults();
    let effective_max_ndef = if max_ndef_bytes > 0 {
        max_ndef_bytes
    } else {
        default_user
    };
    let page_size_bytes = match chip_family {
        ChipFamily::MifareClassic1k | ChipFamily::MifareClassic4k => 16,
        _ => dump.page_size.max(4),
    };
    let total_pages = if default_pages > 0 {
        default_pages
    } else {
        dump.pages.len() / page_size_bytes
    };
    let effective_user = if default_user > 0 {
        default_user
    } else {
        effective_max_ndef
    };

    let protection = detect_protection(&dump, cc_ro);
    let is_writable = !cc_ro && protection != TagMemoryProtection::ReadOnlyLocked;

    let used_ndef_bytes = raw_ndef_bytes.len();
    let ndef_records = parse_ndef_message(&raw_ndef_bytes, lang_is_es);
    let pages_hex = encode_hex_upper(&dump.pages);
    let raw_ndef_hex = encode_hex_upper(&raw_ndef_bytes);

    let id = format!("{timestamp_unix_ms}_{uid_hex}");

    TagScanResult {
        id,
        timestamp_unix_ms,
        uid_hex,
        uid_colon_hex,
        tag_standard_label: resolve_tag_standard(&dump.technologies).to_string(),
        memory_summary: format_memory_summary(
            chip_family,
            total_pages,
            page_size_bytes,
            effective_user,
            lang_is_es,
        ),
        chip_display_name: chip_family.display_name().to_string(),
        chip_family,
        technologies: dump.technologies,
        atqa_hex: dump.atqa_hex,
        sak_hex: dump.sak_hex,
        historical_hex: dump.historical_hex,
        total_user_bytes: effective_user,
        max_ndef_bytes: effective_max_ndef,
        used_ndef_bytes,
        is_ndef_formatted,
        is_writable,
        protection,
        ndef_records,
        raw_ndef_hex,
        pages_hex,
        total_pages,
        page_size_bytes,
        source_label: dump.source_label,
        read_error: dump.read_error,
    }
}

fn detect_protection(dump: &TagRawDump, cc_ro: bool) -> TagMemoryProtection {
    if cc_ro {
        return TagMemoryProtection::ReadOnlyLocked;
    }
    if let (Some(cfg), Some(cfg_start)) = (dump.cfg_pages.as_deref(), dump.cfg_start_page) {
        if cfg.len() >= 4 {
            let auth0 = cfg[3];
            let dyn_lock_locked = dump.pages.len() >= 12 && (dump.pages[10] != 0 || dump.pages[11] != 0);
            if auth0 < 0xFF && u16::from(auth0) <= cfg_start {
                return TagMemoryProtection::PasswordProtected;
            }
            if dyn_lock_locked {
                return TagMemoryProtection::PartialLocked;
            }
            return TagMemoryProtection::None;
        }
    }
    if dump.pages.len() >= 16 {
        let static_locked = dump.pages[10] != 0 || dump.pages[11] != 0;
        if static_locked {
            return TagMemoryProtection::PartialLocked;
        }
        if dump.pages[12] == 0xE1 && (dump.pages[15] & 0x0F) == 0x00 {
            return TagMemoryProtection::None;
        }
    }
    if dump.type4_cc.as_ref().is_some_and(|c| c.len() >= 15 && c[14] == 0x00) {
        return TagMemoryProtection::None;
    }
    TagMemoryProtection::Unknown
}

fn parse_hex_u8(s: &str) -> Option<u8> {
    let clean = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    if clean.is_empty() {
        return None;
    }
    u8::from_str_radix(clean, 16).ok()
}

fn parse_hex_u16(s: &str) -> Option<u16> {
    let clean = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    if clean.is_empty() {
        return None;
    }
    u16::from_str_radix(clean, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_ntag215_from_get_version() {
        let ver = [0x00, 0x04, 0x04, 0x02, 0x01, 0x00, 0x11, 0x03];
        assert_eq!(parse_ntag_get_version(&ver), Some(ChipFamily::Ntag215));
    }

    #[test]
    fn test_build_scan_result_nt215() {
        let mut pages = vec![0u8; 24];
        pages[12] = 0xE1;
        pages[13] = 0x10;
        pages[14] = 0x3F;
        pages[15] = 0x00;
        pages[16] = 0x03;
        pages[17] = 0x05;
        pages[18..24].copy_from_slice(&[0xD1, 0x01, 0x01, b'U', 0x00, 0xFE]);
        let dump = TagRawDump {
            source_label: "Pixel 8".to_string(),
            uid_hex: "04A1B2C3D4E580".to_string(),
            technologies: vec!["NfcA".to_string(), "MifareUltralight".to_string()],
            atqa_hex: "0x0044".to_string(),
            sak_hex: "0x00".to_string(),
            historical_hex: String::new(),
            get_version: Some(vec![0x00, 0x04, 0x04, 0x02, 0x01, 0x00, 0x11, 0x03]),
            pages,
            page_size: 4,
            cfg_pages: Some(vec![0x04, 0x00, 0x00, 0xFF]),
            cfg_start_page: Some(131),
            type4_cc: None,
            type4_ndef: Vec::new(),
            read_error: None,
        };
        let scan = build_scan_result(dump, true, 1700000000000);
        assert_eq!(scan.chip_family, ChipFamily::Ntag215);
        assert_eq!(scan.uid_colon_hex, "04:A1:B2:C3:D4:E5:80");
        assert_eq!(scan.protection, TagMemoryProtection::None);
        assert_eq!(scan.max_ndef_bytes, 504);
        assert!(scan.is_writable);
    }
}
