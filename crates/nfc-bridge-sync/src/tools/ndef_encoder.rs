//! Codificador binario NDEF completo (RTD, URI, MIME, AAR, Wi-Fi WSC TLV, Bluetooth OOB,
//! Filament 3D JSON, CSV por lotes y resolución Play Store), con paridad 1:1 respecto a
//! `NdefCodec.kt` de Android para interoperabilidad directa de etiquetas y perfiles `.json`.

use super::model::{NdefRecordKind, ParsedNdefRecord};
use super::ndef_parser::{decode_hex, encode_hex_upper, URI_PREFIXES};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const TNF_EMPTY: u8 = 0x00;
pub const TNF_WELL_KNOWN: u8 = 0x01;
pub const TNF_MIME_MEDIA: u8 = 0x02;
pub const TNF_ABSOLUTE_URI: u8 = 0x03;
pub const TNF_EXTERNAL_TYPE: u8 = 0x04;
pub const TNF_UNKNOWN: u8 = 0x05;

static SPEC_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn next_unique_id(prefix: &str) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let seq = SPEC_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{ts:x}-{seq:x}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NdefRecordCategory {
    BasicsWeb,
    Communication,
    Geolocation,
    ConnectivityTech,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NdefRecordType {
    Text,
    Uri,
    CustomUri,
    MultiLink,
    Search,
    PaymentLink,
    Social,
    Video,
    FileLink,
    Application,
    Email,
    Vcard,
    Phone,
    Sms,
    Emergency,
    Location,
    CustomLocation,
    Address,
    DestinationAddress,
    ProximitySearch,
    StreetView,
    BluetoothOob,
    WifiWsc,
    #[serde(rename = "PRINT_3D_FILAMENT")]
    Print3dFilament,
    MimeCustom,
    ExternalType,
    SmartPoster,
    UnknownRaw,
}

impl NdefRecordType {
    pub fn category(self) -> NdefRecordCategory {
        match self {
            Self::Text
            | Self::Uri
            | Self::CustomUri
            | Self::MultiLink
            | Self::Search
            | Self::PaymentLink
            | Self::Social
            | Self::Video
            | Self::FileLink
            | Self::Application
            | Self::SmartPoster => NdefRecordCategory::BasicsWeb,
            Self::Email | Self::Vcard | Self::Phone | Self::Sms | Self::Emergency => {
                NdefRecordCategory::Communication
            }
            Self::Location
            | Self::CustomLocation
            | Self::Address
            | Self::DestinationAddress
            | Self::ProximitySearch
            | Self::StreetView => NdefRecordCategory::Geolocation,
            Self::BluetoothOob
            | Self::WifiWsc
            | Self::Print3dFilament
            | Self::MimeCustom
            | Self::ExternalType
            | Self::UnknownRaw => NdefRecordCategory::ConnectivityTech,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NdefRecordSpec {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type")]
    pub record_type: NdefRecordType,
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
    #[serde(rename = "rawPayloadHex", default)]
    pub raw_payload_hex: String,
}

impl NdefRecordSpec {
    pub fn new(record_type: NdefRecordType, fields: BTreeMap<String, String>) -> Self {
        Self {
            id: next_unique_id("rec"),
            record_type,
            fields,
            raw_payload_hex: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub notes: String,
    #[serde(rename = "createdAtMs", default)]
    pub created_at_ms: u64,
    #[serde(rename = "updatedAtMs", default)]
    pub updated_at_ms: u64,
    #[serde(default)]
    pub records: Vec<NdefRecordSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawRecord {
    pub tnf: u8,
    pub rtype: Vec<u8>,
    pub id: Vec<u8>,
    pub payload: Vec<u8>,
}

impl RawRecord {
    pub fn serialized_length(&self) -> usize {
        let short_rec = self.payload.len() <= 255;
        let has_id = !self.id.is_empty();
        1 + 1 + (if short_rec { 1 } else { 4 })
            + (if has_id { 1 } else { 0 })
            + self.rtype.len()
            + self.id.len()
            + self.payload.len()
    }
}

pub fn calculate_message_byte_size(specs: &[NdefRecordSpec]) -> usize {
    specs
        .iter()
        .map(|s| spec_to_raw_record(s).serialized_length())
        .sum()
}

pub fn encode_message_bytes(specs: &[NdefRecordSpec]) -> Vec<u8> {
    if specs.is_empty() {
        return Vec::new();
    }
    let raw: Vec<RawRecord> = specs.iter().map(spec_to_raw_record).collect();
    encode_raw_records(&raw)
}

pub fn encode_raw_records(records: &[RawRecord]) -> Vec<u8> {
    if records.is_empty() {
        return Vec::new();
    }
    let total: usize = records.iter().map(RawRecord::serialized_length).sum();
    let mut out = Vec::with_capacity(total);
    let last_idx = records.len().saturating_sub(1);
    for (idx, rec) in records.iter().enumerate() {
        let mb = if idx == 0 { 0x80 } else { 0x00 };
        let me = if idx == last_idx { 0x40 } else { 0x00 };
        let sr = if rec.payload.len() <= 255 { 0x10 } else { 0x00 };
        let il = if !rec.id.is_empty() { 0x08 } else { 0x00 };
        let flags = mb | me | sr | il | (rec.tnf & 0x07);
        out.push(flags);
        out.push((rec.rtype.len() & 0xFF) as u8);
        if sr != 0 {
            out.push((rec.payload.len() & 0xFF) as u8);
        } else {
            out.extend_from_slice(&(rec.payload.len() as u32).to_be_bytes());
        }
        if il != 0 {
            out.push((rec.id.len() & 0xFF) as u8);
        }
        out.extend_from_slice(&rec.rtype);
        if il != 0 {
            out.extend_from_slice(&rec.id);
        }
        out.extend_from_slice(&rec.payload);
    }
    out
}

pub const FILAMENT_FIELD_TO_JSON: &[(&str, &str)] = &[
    ("standard", "standard"),
    ("materialType", "type"),
    ("material", "material"),
    ("brand", "brand"),
    ("colorHex", "color"),
    ("nozzleTemp", "nozzle"),
    ("nozzleTempMax", "nozzleMax"),
    ("bedTemp", "bed"),
    ("bedTempMax", "bedMax"),
    ("diameter", "diameter"),
    ("density", "density"),
    ("weight", "weight"),
    ("color2Hex", "color2"),
    ("color3Hex", "color3"),
    ("color4Hex", "color4"),
    ("ral", "ral"),
    ("preheatTemp", "preheat"),
    ("chamberTemp", "chamber"),
    ("chamberTempMin", "chamberMin"),
    ("chamberTempMax", "chamberMax"),
    ("dryingTemp", "dryingTemp"),
    ("dryingTime", "dryingTime"),
    ("minNozzleDiameter", "minNozzle"),
    ("tdHueForge", "td"),
    ("shoreA", "shoreA"),
    ("shoreD", "shoreD"),
    ("measuredWeight", "measuredWeight"),
    ("emptySpoolWeight", "emptySpool"),
    ("nominalLength", "nominalLength"),
    ("measuredLength", "measuredLength"),
    ("coreDiameter", "coreDiam"),
    ("spoolWidth", "spoolWidth"),
    ("outerDiameter", "outerDiam"),
    ("hubDiameter", "hubDiam"),
    ("tags", "tags"),
    ("certifications", "certs"),
    ("abbreviation", "abbr"),
    ("country", "country"),
    ("gtin", "gtin"),
    ("unitId", "unitId"),
    ("productId", "productId"),
    ("materialId", "materialId"),
    ("manufactureDate", "mfgDate"),
    ("expirationDate", "expDate"),
];

pub fn spec_to_raw_record(spec: &NdefRecordSpec) -> RawRecord {
    let f = &spec.fields;
    let get = |k: &str| -> &str { f.get(k).map(|s| s.as_str()).unwrap_or("") };

    match spec.record_type {
        NdefRecordType::Text => {
            let lang_raw = get("lang").trim();
            let lang = if lang_raw.is_empty() {
                "es"
            } else {
                &lang_raw[..lang_raw.len().min(31)]
            };
            build_text_raw_record(get("text"), lang)
        }
        NdefRecordType::Video => {
            let raw_url = get("url").trim();
            let norm = if raw_url.is_empty() || raw_url.contains("://") {
                raw_url.to_string()
            } else {
                format!("https://{raw_url}")
            };
            build_uri_raw_record(&norm)
        }
        NdefRecordType::Uri
        | NdefRecordType::CustomUri
        | NdefRecordType::MultiLink
        | NdefRecordType::FileLink => build_uri_raw_record(get("url").trim()),
        NdefRecordType::PaymentLink => {
            let legacy_url = get("url").trim();
            let provider = get("provider").trim();
            let recipient = get("recipient").trim();
            let amount = get("amount").trim();
            let currency = get("currency").trim();
            let target = if !recipient.is_empty() {
                recipient
            } else {
                legacy_url
            };
            let p_low = provider.to_ascii_lowercase();
            let t_low = target.to_ascii_lowercase();
            let url = if target.is_empty() {
                String::new()
            } else if target.contains("://")
                || t_low.starts_with("bitcoin:")
                || t_low.starts_with("ethereum:")
                || t_low.starts_with("lightning:")
            {
                target.to_string()
            } else {
                let handle = target.trim_start_matches(['@', '/']);
                match p_low.as_str() {
                    "paypal" => {
                        let base = format!("https://www.paypal.com/paypalme/{handle}");
                        if !amount.is_empty() {
                            format!("{base}/{amount}{}", currency.to_ascii_uppercase())
                        } else {
                            base
                        }
                    }
                    "cash app" => {
                        let ch = target.trim_start_matches(['$', '@', '/']);
                        if !amount.is_empty() {
                            format!("https://cash.app/${ch}/{amount}")
                        } else {
                            format!("https://cash.app/${ch}")
                        }
                    }
                    "venmo" => {
                        if !amount.is_empty() {
                            format!(
                                "https://venmo.com/{handle}?txn=pay&amount={}",
                                url_encode_space_safe(amount)
                            )
                        } else {
                            format!("https://venmo.com/{handle}")
                        }
                    }
                    "revolut" => format!("https://revolut.me/{handle}"),
                    "wise" => format!("https://wise.com/pay/me/{handle}"),
                    "monzo" => format!("https://monzo.me/{handle}"),
                    "lydia" => format!("https://lydia-app.com/collect/{handle}"),
                    "ko-fi" => format!("https://ko-fi.com/{handle}"),
                    "buy me a coffee" => format!("https://www.buymeacoffee.com/{handle}"),
                    "liberapay" => format!("https://liberapay.com/{handle}"),
                    "patreon" => format!("https://www.patreon.com/{handle}"),
                    "tipeee" => format!("https://en.tipeee.com/{handle}"),
                    "github sponsors" => format!("https://github.com/sponsors/{handle}"),
                    "bitcoin" => {
                        if !amount.is_empty() {
                            format!("bitcoin:{target}?amount={}", url_encode_space_safe(amount))
                        } else {
                            format!("bitcoin:{target}")
                        }
                    }
                    "ethereum" => {
                        if !amount.is_empty() {
                            format!("ethereum:{target}?value={}", url_encode_space_safe(amount))
                        } else {
                            format!("ethereum:{target}")
                        }
                    }
                    "lightning" => format!("lightning:{target}"),
                    _ => format!("https://{target}"),
                }
            };
            build_uri_raw_record(&url)
        }
        NdefRecordType::Search => {
            let query = get("query").trim();
            let raw_engine = get("engine").trim();
            let engine_src = if raw_engine.is_empty() {
                "google"
            } else {
                raw_engine
            };
            let engine = engine_src.to_ascii_lowercase();
            let q_low = query.to_ascii_lowercase();
            let url = if q_low.starts_with("http://") || q_low.starts_with("https://") {
                query.to_string()
            } else {
                let encoded = url_encode_form(query);
                let path_encoded = url_encode_space_safe(query);
                if engine_src.contains("://") {
                    if engine_src.contains("{q}") {
                        engine_src.replace("{q}", &encoded)
                    } else if engine_src.ends_with('=')
                        || engine_src.ends_with('/')
                        || engine_src.ends_with('?')
                    {
                        format!("{engine_src}{encoded}")
                    } else if engine_src.contains('?') {
                        format!("{engine_src}&q={encoded}")
                    } else {
                        format!("{engine_src}?q={encoded}")
                    }
                } else {
                    match engine.as_str() {
                        "amazon" | "amazon.com" => format!("https://www.amazon.com/s?k={encoded}"),
                        "aol" | "search.aol.com" => {
                            format!("https://search.aol.com/aol/search?q={encoded}")
                        }
                        "archive" | "archive.org" => {
                            format!("https://archive.org/search?query={encoded}")
                        }
                        "ask" | "ask.com" => format!("https://www.ask.com/web?q={encoded}"),
                        "baidu" | "baidu.com" => format!("https://www.baidu.com/s?wd={encoded}"),
                        "bing" | "bing.com" => format!("https://www.bing.com/search?q={encoded}"),
                        "boardreader" | "boardreader.com" => {
                            format!("https://boardreader.com/s/{path_encoded}.html")
                        }
                        "dogpile" | "dogpile.com" => {
                            format!("https://www.dogpile.com/serp?q={encoded}")
                        }
                        "duckduckgo" | "duckduckgo.com" => {
                            format!("https://duckduckgo.com/?q={encoded}")
                        }
                        "ebay" | "ebay.com" => {
                            format!("https://www.ebay.com/sch/i.html?_nkw={encoded}")
                        }
                        "ecosia" | "ecosia.org" => {
                            format!("https://www.ecosia.org/search?q={encoded}")
                        }
                        "ekoru" | "ekoru.org" => format!("https://ekoru.org/?q={encoded}"),
                        "excite" | "excite.com" => {
                            format!("https://results.excite.com/serp?q={encoded}")
                        }
                        "github" | "github.com" => format!("https://github.com/search?q={encoded}"),
                        "gmx" | "suche.gmx.net" => {
                            format!("https://suche.gmx.net/web?q={encoded}")
                        }
                        "google_images" | "google images" | "images.google.com" => {
                            format!("https://www.google.com/search?tbm=isch&q={encoded}")
                        }
                        "google_news" | "google news" | "news.google.com" => {
                            format!("https://news.google.com/search?q={encoded}")
                        }
                        "google_videos" | "google videos" | "video.google.com" => {
                            format!("https://www.google.com/search?tbm=vid&q={encoded}")
                        }
                        "imdb" | "imdb.com" => format!("https://www.imdb.com/find/?q={encoded}"),
                        "lycos" | "search.lycos.com" => {
                            format!("https://search.lycos.com/web/?q={encoded}")
                        }
                        "naver" | "search.naver.com" => {
                            format!("https://search.naver.com/search.naver?query={encoded}")
                        }
                        "qwant" | "qwant.com" => format!("https://www.qwant.com/?q={encoded}"),
                        "reddit" | "reddit.com" => {
                            format!("https://www.reddit.com/search/?q={encoded}")
                        }
                        "seznam" | "search.seznam.cz" => {
                            format!("https://search.seznam.cz/?q={encoded}")
                        }
                        "slideshare" | "slideshare.net" => {
                            format!("https://www.slideshare.net/search/slideshow?q={encoded}")
                        }
                        "so" | "so.com" => format!("https://www.so.com/s?q={encoded}"),
                        "sogou" | "sogou.com" => format!("https://www.sogou.com/web?query={encoded}"),
                        "steam" | "store.steampowered.com" => {
                            format!("https://store.steampowered.com/search/?term={encoded}")
                        }
                        "swisscows" | "swisscows.com" => {
                            format!("https://swisscows.com/en/web?query={encoded}")
                        }
                        "wikipedia" | "wikipedia.org" => {
                            format!("https://es.wikipedia.org/wiki/Special:Search?search={encoded}")
                        }
                        "wolframalpha" | "wolframalpha.com" => {
                            format!("https://www.wolframalpha.com/input?i={encoded}")
                        }
                        "x" | "x.com" => format!("https://x.com/search?q={encoded}"),
                        "yahoo" | "search.yahoo.com" => {
                            format!("https://search.yahoo.com/search?p={encoded}")
                        }
                        "yandex" | "yandex.com" => {
                            format!("https://yandex.com/search/?text={encoded}")
                        }
                        "youtube" | "youtube.com" => {
                            format!("https://www.youtube.com/results?search_query={encoded}")
                        }
                        _ if engine.contains("brave") => {
                            format!("https://search.brave.com/search?q={encoded}")
                        }
                        _ if engine.contains("startpage") => {
                            format!("https://www.startpage.com/sp/search?query={encoded}")
                        }
                        _ if engine.contains('.') && !engine.contains("google.com") => {
                            format!("https://{}/?q={encoded}", engine_src.trim_end_matches('/'))
                        }
                        _ => format!("https://www.google.com/search?q={encoded}"),
                    }
                }
            };
            build_uri_raw_record(&url)
        }
        NdefRecordType::Social => {
            let network = get("network").trim();
            let raw_handle = get("handle").trim();
            let clean = raw_handle.strip_prefix('@').unwrap_or(raw_handle);
            let h_low = raw_handle.to_ascii_lowercase();
            let url = if h_low.starts_with("http://") || h_low.starts_with("https://") {
                raw_handle.to_string()
            } else if network.contains("://") {
                if network.ends_with('@') || network.ends_with('/') || network.ends_with('?') {
                    format!("{network}{clean}")
                } else {
                    format!("{network}/{clean}")
                }
            } else if network.contains('.') {
                format!("https://{}/{clean}", network.trim_end_matches('/'))
            } else {
                match network.to_ascii_lowercase().as_str() {
                    "x" | "twitter" => format!("https://x.com/{clean}"),
                    "youtube" => format!("https://www.youtube.com/@{clean}"),
                    "tiktok" => format!("https://www.tiktok.com/@{clean}"),
                    "github" => format!("https://github.com/{clean}"),
                    "linkedin" => format!("https://www.linkedin.com/in/{clean}"),
                    "facebook" => format!("https://www.facebook.com/{clean}"),
                    "steam" => format!("https://steamcommunity.com/id/{clean}"),
                    "telegram" => format!("https://t.me/{clean}"),
                    "twitch" => format!("https://www.twitch.tv/{clean}"),
                    "reddit" => format!("https://www.reddit.com/user/{clean}"),
                    "discord" => format!("https://discord.com/users/{clean}"),
                    _ => format!("https://www.instagram.com/{clean}"),
                }
            };
            build_uri_raw_record(&url)
        }
        NdefRecordType::Application => RawRecord {
            tnf: TNF_EXTERNAL_TYPE,
            rtype: b"android.com:pkg".to_vec(),
            id: Vec::new(),
            payload: get("package").trim().as_bytes().to_vec(),
        },
        NdefRecordType::Email => {
            let to = get("to").trim();
            let subject = get("subject").trim();
            let body = get("body").trim();
            let mut params = Vec::new();
            if !subject.is_empty() {
                params.push(format!("subject={}", url_encode_space_safe(subject)));
            }
            if !body.is_empty() {
                params.push(format!("body={}", url_encode_space_safe(body)));
            }
            let uri = if params.is_empty() {
                format!("mailto:{to}")
            } else {
                format!("mailto:{to}?{}", params.join("&"))
            };
            build_uri_raw_record(&uri)
        }
        NdefRecordType::Vcard => {
            let mut lines = vec!["BEGIN:VCARD".to_string(), "VERSION:3.0".to_string()];
            let push_if = |v: &str, prefix: &str, lines: &mut Vec<String>| {
                let t = v.trim();
                if !t.is_empty() {
                    lines.push(format!("{prefix}{t}"));
                }
            };
            push_if(get("name"), "FN:", &mut lines);
            push_if(get("org"), "ORG:", &mut lines);
            push_if(get("phone"), "TEL;TYPE=CELL:", &mut lines);
            push_if(get("email"), "EMAIL:", &mut lines);
            push_if(get("address"), "ADR:;;", &mut lines);
            push_if(get("website"), "URL:", &mut lines);
            lines.push("END:VCARD".to_string());
            RawRecord {
                tnf: TNF_MIME_MEDIA,
                rtype: b"text/vcard".to_vec(),
                id: Vec::new(),
                payload: lines.join("\n").into_bytes(),
            }
        }
        NdefRecordType::Phone => build_uri_raw_record(&format!("tel:{}", get("phone").trim())),
        NdefRecordType::Sms => {
            let phone = get("phone").trim();
            let msg = get("message").trim();
            let uri = if msg.is_empty() {
                format!("sms:{phone}")
            } else {
                format!("sms:{phone}?body={}", url_encode_space_safe(msg))
            };
            build_uri_raw_record(&uri)
        }
        NdefRecordType::Emergency => {
            let lang_sel = get("lang").trim();
            let ls_low = lang_sel.to_ascii_lowercase();
            let iso_lang = if ls_low.starts_with("esp") || ls_low == "es" {
                "es"
            } else if ls_low.starts_with("fra") || ls_low == "fr" {
                "fr"
            } else if ls_low.starts_with("ale") || ls_low == "de" {
                "de"
            } else {
                "en"
            };
            let labels = match iso_lang {
                "es" => [
                    "Nombre",
                    "Nacimiento",
                    "Dirección",
                    "Alergias/Condiciones",
                    "Grupo sanguíneo",
                    "Donante de órganos",
                    "Notas",
                    "Contacto ICE",
                ],
                "fr" => [
                    "Nom",
                    "Naissance",
                    "Adresse",
                    "Allergies",
                    "Groupe sanguin",
                    "Donneur d'organes",
                    "Infos",
                    "Contact d'urgence",
                ],
                "de" => [
                    "Name",
                    "Geburtsdatum",
                    "Adresse",
                    "Allergien",
                    "Blutgruppe",
                    "Organspender",
                    "Hinweise",
                    "Notfallkontakt",
                ],
                _ => [
                    "Name",
                    "Birth date",
                    "Address",
                    "Allergies/Conditions",
                    "Blood type",
                    "Organ donor",
                    "Notes",
                    "Emergency contact",
                ],
            };
            let mut out = vec!["ICE".to_string()];
            let add_f = |k: &str, lbl: &str, out: &mut Vec<String>| {
                let v = get(k).trim();
                if !v.is_empty() {
                    out.push(format!("{lbl}: {v}"));
                }
            };
            add_f("name", labels[0], &mut out);
            add_f("birthDate", labels[1], &mut out);
            add_f("address", labels[2], &mut out);
            add_f("allergies", labels[3], &mut out);
            let blood = get("bloodType").trim();
            if !blood.is_empty()
                && !blood.eq_ignore_ascii_case("unknown")
                && !blood.eq_ignore_ascii_case("desconocido")
            {
                out.push(format!("{}: {blood}", labels[4]));
            }
            let donor_raw = get("organDonor").trim();
            let donor = match donor_raw.to_ascii_lowercase().as_str() {
                "yes" | "sí" | "si" => match iso_lang {
                    "es" => "Sí",
                    "fr" => "Oui",
                    "de" => "Ja",
                    _ => "Yes",
                },
                "no" => match iso_lang {
                    "fr" => "Non",
                    "de" => "Nein",
                    _ => "No",
                },
                _ => donor_raw,
            };
            if !donor.is_empty()
                && !donor_raw.eq_ignore_ascii_case("unspecified")
                && !donor_raw.eq_ignore_ascii_case("no especificado")
            {
                out.push(format!("{}: {donor}", labels[5]));
            }
            add_f("notes", labels[6], &mut out);
            let cname = get("contactName").trim();
            let cphone = if !get("contactPhone").trim().is_empty() {
                get("contactPhone").trim()
            } else {
                get("contact").trim()
            };
            let ice_parts: Vec<&str> = [cname, cphone]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
            if !ice_parts.is_empty() {
                out.push(format!("{}: {}", labels[7], ice_parts.join(" - ")));
            }
            build_text_raw_record(&out.join("\n"), iso_lang)
        }
        NdefRecordType::Location | NdefRecordType::CustomLocation => {
            let lat_s = get("lat").trim();
            let lon_s = get("lon").trim();
            let lat = if lat_s.is_empty() { "0.0" } else { lat_s };
            let lon = if lon_s.is_empty() { "0.0" } else { lon_s };
            let label = get("label").trim();
            let uri = if label.is_empty() {
                format!("geo:{lat},{lon}")
            } else {
                format!("geo:{lat},{lon}?q={lat},{lon}({})", url_encode_space_safe(label))
            };
            build_uri_raw_record(&uri)
        }
        NdefRecordType::Address => {
            build_uri_raw_record(&format!("geo:0,0?q={}", url_encode_space_safe(get("address").trim())))
        }
        NdefRecordType::DestinationAddress => build_uri_raw_record(&format!(
            "https://www.google.com/maps/dir/?api=1&destination={}",
            url_encode_space_safe(get("address").trim())
        )),
        NdefRecordType::ProximitySearch => {
            let query = url_encode_space_safe(get("query").trim());
            let lat = get("lat").trim();
            let lon = get("lon").trim();
            let uri = if !lat.is_empty() && !lon.is_empty() {
                format!("geo:{lat},{lon}?q={query}")
            } else {
                format!("geo:0,0?q={query}")
            };
            build_uri_raw_record(&uri)
        }
        NdefRecordType::StreetView => {
            let lat_s = get("lat").trim();
            let lon_s = get("lon").trim();
            let lat = if lat_s.is_empty() { "0.0" } else { lat_s };
            let lon = if lon_s.is_empty() { "0.0" } else { lon_s };
            build_uri_raw_record(&format!(
                "https://www.google.com/maps/@?api=1&map_action=pano&viewpoint={lat},{lon}"
            ))
        }
        NdefRecordType::BluetoothOob => build_bluetooth_oob_raw_record(get("mac").trim(), get("name").trim()),
        NdefRecordType::WifiWsc => {
            let auth = if get("auth").trim().is_empty() {
                "WPA/WPA2-Personal"
            } else {
                get("auth").trim()
            };
            build_wifi_wsc_raw_record(
                get("ssid"),
                get("password"),
                auth,
                get("enc"),
                get("hidden").eq_ignore_ascii_case("true"),
            )
        }
        NdefRecordType::Print3dFilament => {
            let mut entries = vec!["\"nfc_filament\":1".to_string()];
            for (field_key, json_key) in FILAMENT_FIELD_TO_JSON {
                let raw_val = get(field_key).trim();
                let skip_def = *field_key == "materialType"
                    && (raw_val.eq_ignore_ascii_case("none") || raw_val.eq_ignore_ascii_case("ninguno"));
                if !raw_val.is_empty() && !skip_def {
                    entries.push(format!("\"{json_key}\":\"{}\"", escape_json_str(raw_val)));
                }
            }
            let json = format!("{{{}}}", entries.join(","));
            RawRecord {
                tnf: TNF_MIME_MEDIA,
                rtype: b"application/vnd.nfcbridge.filament+json".to_vec(),
                id: Vec::new(),
                payload: json.into_bytes(),
            }
        }
        NdefRecordType::MimeCustom => {
            let mime = if get("mime").trim().is_empty() {
                "text/plain"
            } else {
                get("mime").trim()
            };
            let payload = if !spec.raw_payload_hex.trim().is_empty() {
                decode_hex(&spec.raw_payload_hex)
            } else {
                get("data").as_bytes().to_vec()
            };
            RawRecord {
                tnf: TNF_MIME_MEDIA,
                rtype: mime.as_bytes().to_vec(),
                id: Vec::new(),
                payload,
            }
        }
        NdefRecordType::ExternalType => {
            let domain = if get("domainType").trim().is_empty() {
                "nfcbridge.com:custom"
            } else {
                get("domainType").trim()
            };
            let payload = if !spec.raw_payload_hex.trim().is_empty() {
                decode_hex(&spec.raw_payload_hex)
            } else {
                get("data").as_bytes().to_vec()
            };
            RawRecord {
                tnf: TNF_EXTERNAL_TYPE,
                rtype: domain.as_bytes().to_vec(),
                id: Vec::new(),
                payload,
            }
        }
        NdefRecordType::SmartPoster | NdefRecordType::UnknownRaw => RawRecord {
            tnf: TNF_UNKNOWN,
            rtype: Vec::new(),
            id: Vec::new(),
            payload: decode_hex(&spec.raw_payload_hex),
        },
    }
}

pub fn build_text_raw_record(text: &str, lang: &str) -> RawRecord {
    let lb = lang.as_bytes();
    let lang_len = lb.len().min(63);
    let tb = text.as_bytes();
    let mut payload = Vec::with_capacity(1 + lang_len + tb.len());
    payload.push((lang_len & 0x3F) as u8);
    payload.extend_from_slice(&lb[..lang_len]);
    payload.extend_from_slice(tb);
    RawRecord {
        tnf: TNF_WELL_KNOWN,
        rtype: vec![b'T'],
        id: Vec::new(),
        payload,
    }
}

pub fn build_uri_raw_record(uri: &str) -> RawRecord {
    let mut prefix_code: u8 = 0;
    let mut stripped = uri;
    for (idx, p) in URI_PREFIXES.iter().enumerate().skip(1) {
        if let Some(rest) = uri.strip_prefix(p) {
            prefix_code = idx as u8;
            stripped = rest;
            break;
        }
    }
    let ub = stripped.as_bytes();
    let mut payload = Vec::with_capacity(1 + ub.len());
    payload.push(prefix_code);
    payload.extend_from_slice(ub);
    RawRecord {
        tnf: TNF_WELL_KNOWN,
        rtype: vec![b'U'],
        id: Vec::new(),
        payload,
    }
}

pub fn build_bluetooth_oob_raw_record(mac: &str, name: &str) -> RawRecord {
    let clean: String = mac
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect();
    let mut mac_bytes = [0u8; 6];
    if clean.len() == 12 {
        let mut raw = decode_hex(&clean);
        raw.reverse();
        if raw.len() == 6 {
            mac_bytes.copy_from_slice(&raw);
        }
    }
    let name_bytes = name.as_bytes();
    let name_trunc = &name_bytes[..name_bytes.len().min(250)];
    let eir_len = if !name_trunc.is_empty() { 2 + name_trunc.len() } else { 0 };
    let total_len = (2 + 6 + eir_len) as u16;
    let mut payload = Vec::with_capacity(total_len as usize);
    payload.extend_from_slice(&total_len.to_le_bytes());
    payload.extend_from_slice(&mac_bytes);
    if !name_trunc.is_empty() {
        payload.push((name_trunc.len() + 1) as u8);
        payload.push(0x09);
        payload.extend_from_slice(name_trunc);
    }
    RawRecord {
        tnf: TNF_MIME_MEDIA,
        rtype: b"application/vnd.bluetooth.ep.oob".to_vec(),
        id: Vec::new(),
        payload,
    }
}

pub fn build_wifi_wsc_raw_record(
    ssid: &str,
    password: &str,
    auth_mode: &str,
    enc_mode: &str,
    hidden: bool,
) -> RawRecord {
    let auth_code: u16 = match auth_mode.trim().to_ascii_uppercase().as_str() {
        "OPEN" | "NONE" => 0x0001,
        "WPA" | "WPA_PSK" | "WPA-PERSONAL" => 0x0002,
        "SHARED" => 0x0004,
        "WPA-ENTERPRISE" | "WPA_ENTERPRISE" => 0x0008,
        "WPA2-ENTERPRISE" | "WPA2_ENTERPRISE" => 0x0010,
        "WPA2" | "WPA2_PSK" | "WPA2-PERSONAL" | "WPA3" => 0x0020,
        "WPA/WPA2-PERSONAL" | "WPA_WPA2_PERSONAL" | "WPA/WPA2" => 0x0022,
        _ => 0x0022,
    };
    let enc_code: u16 = match enc_mode.trim().to_ascii_uppercase().as_str() {
        "NONE" => 0x0001,
        "WEP" => 0x0002,
        "TKIP" => 0x0004,
        "AES" => 0x0008,
        "AES/TKIP" | "TKIP/AES" => 0x000C,
        _ => {
            if auth_code == 0x0001 || password.is_empty() {
                0x0001
            } else {
                0x000C
            }
        }
    };
    let push_tlv = |buf: &mut Vec<u8>, id: u16, val: &[u8]| {
        buf.extend_from_slice(&id.to_be_bytes());
        buf.extend_from_slice(&(val.len() as u16).to_be_bytes());
        buf.extend_from_slice(val);
    };
    let mut cred = Vec::with_capacity(64);
    push_tlv(&mut cred, 0x1026, &[0x01]);
    push_tlv(&mut cred, 0x1045, ssid.as_bytes());
    push_tlv(&mut cred, 0x1003, &auth_code.to_be_bytes());
    push_tlv(&mut cred, 0x100F, &enc_code.to_be_bytes());
    push_tlv(&mut cred, 0x1027, password.as_bytes());
    if hidden {
        push_tlv(&mut cred, 0x1020, &[0xFF; 6]);
    }
    let mut wrapped = Vec::with_capacity(cred.len() + 4);
    push_tlv(&mut wrapped, 0x100E, &cred);
    RawRecord {
        tnf: TNF_MIME_MEDIA,
        rtype: b"application/vnd.wfa.wsc".to_vec(),
        id: Vec::new(),
        payload: wrapped,
    }
}

fn url_encode_space_safe(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                out.push(*b as char);
            }
            b' ' => out.push_str("%20"),
            other => {
                out.push('%');
                out.push_str(&format!("{other:02X}"));
            }
        }
    }
    out
}

fn url_encode_form(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                out.push(*b as char);
            }
            b' ' => out.push('+'),
            other => {
                out.push('%');
                out.push_str(&format!("{other:02X}"));
            }
        }
    }
    out
}

fn escape_json_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn summarize_spec(spec: &NdefRecordSpec) -> String {
    let get = |k: &str| spec.fields.get(k).map(|s| s.as_str()).unwrap_or("").trim();
    let res = match spec.record_type {
        NdefRecordType::Text => get("text").to_string(),
        NdefRecordType::Uri
        | NdefRecordType::CustomUri
        | NdefRecordType::MultiLink
        | NdefRecordType::Video
        | NdefRecordType::FileLink => get("url").to_string(),
        NdefRecordType::PaymentLink => {
            let rec = if !get("recipient").is_empty() {
                get("recipient")
            } else {
                get("url")
            };
            let prov = get("provider");
            let amt = get("amount");
            let cur = get("currency");
            let mut s = String::new();
            if !prov.is_empty() {
                s.push_str(prov);
                s.push_str(": ");
            }
            s.push_str(rec);
            if !amt.is_empty() {
                s.push_str(format!(" ({} {})", amt, cur).trim_end());
            }
            s
        }
        NdefRecordType::Search => {
            let eng = if get("engine").is_empty() { "google" } else { get("engine") };
            format!("{eng}: {}", get("query"))
        }
        NdefRecordType::Social => {
            let net = if get("network").is_empty() { "social" } else { get("network") };
            format!("{net}: {}", get("handle"))
        }
        NdefRecordType::Application => get("package").to_string(),
        NdefRecordType::Email => get("to").to_string(),
        NdefRecordType::Vcard => {
            if !get("name").is_empty() {
                get("name").to_string()
            } else {
                get("phone").to_string()
            }
        }
        NdefRecordType::Phone | NdefRecordType::Sms => get("phone").to_string(),
        NdefRecordType::Emergency => {
            let mut parts = Vec::new();
            if !get("name").is_empty() {
                parts.push(get("name").to_string());
            }
            let b = get("bloodType");
            if !b.is_empty() && !b.eq_ignore_ascii_case("unknown") && !b.eq_ignore_ascii_case("desconocido") {
                parts.push(b.to_string());
            }
            let cp = if !get("contactPhone").is_empty() {
                get("contactPhone")
            } else {
                get("contact")
            };
            if !cp.is_empty() {
                parts.push(cp.to_string());
            }
            parts.join(" • ")
        }
        NdefRecordType::Location | NdefRecordType::CustomLocation | NdefRecordType::StreetView => {
            format!("{}, {}", get("lat"), get("lon"))
        }
        NdefRecordType::Address | NdefRecordType::DestinationAddress => get("address").to_string(),
        NdefRecordType::ProximitySearch => get("query").to_string(),
        NdefRecordType::BluetoothOob => format!("{} ({})", get("name"), get("mac")),
        NdefRecordType::WifiWsc => {
            let auth = if get("auth").is_empty() { "WPA/WPA2-Personal" } else { get("auth") };
            format!("SSID: {} ({})", get("ssid"), auth)
        }
        NdefRecordType::Print3dFilament => {
            let mat = if !get("material").is_empty() {
                get("material")
            } else {
                let mt = get("materialType");
                if mt.eq_ignore_ascii_case("none") || mt.eq_ignore_ascii_case("ninguno") {
                    ""
                } else {
                    mt
                }
            };
            let brand = get("brand");
            [mat, brand]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" • ")
        }
        NdefRecordType::MimeCustom => {
            let d: String = get("data").chars().take(40).collect();
            format!("{}: {d}", get("mime"))
        }
        NdefRecordType::ExternalType => {
            let d: String = get("data").chars().take(40).collect();
            format!("{}: {d}", get("domainType"))
        }
        NdefRecordType::SmartPoster | NdefRecordType::UnknownRaw => {
            spec.raw_payload_hex.chars().take(32).collect()
        }
    };
    if res.trim().is_empty() {
        format!("{:?}", spec.record_type)
    } else {
        res
    }
}

pub fn parsed_record_to_spec(rec: &ParsedNdefRecord) -> Option<NdefRecordSpec> {
    let raw = decode_hex(&rec.raw_payload_hex);
    let mut f = BTreeMap::new();
    match rec.kind {
        NdefRecordKind::Text => {
            let text = if let Some(first) = raw.first().copied() {
                let is_utf16 = (first & 0x80) != 0;
                let lang_len = usize::from(first & 0x3F).min(raw.len().saturating_sub(1));
                let lang = String::from_utf8_lossy(&raw[1..1 + lang_len]).to_string();
                let body = if is_utf16 {
                    rec.copy_value.clone()
                } else {
                    String::from_utf8_lossy(&raw[1 + lang_len..]).to_string()
                };
                f.insert("lang".to_string(), if lang.is_empty() { "es".to_string() } else { lang });
                body
            } else {
                f.insert("lang".to_string(), "es".to_string());
                rec.copy_value.clone()
            };
            f.insert("text".to_string(), text);
            Some(NdefRecordSpec::new(NdefRecordType::Text, f))
        }
        NdefRecordKind::Uri => {
            let url = rec
                .open_url
                .as_deref()
                .unwrap_or(&rec.copy_value)
                .trim()
                .to_string();
            f.insert("url".to_string(), url);
            Some(NdefRecordSpec::new(NdefRecordType::Uri, f))
        }
        NdefRecordKind::Phone => {
            let phone = rec
                .copy_value
                .strip_prefix("tel:")
                .unwrap_or(&rec.copy_value)
                .trim()
                .to_string();
            f.insert("phone".to_string(), phone);
            Some(NdefRecordSpec::new(NdefRecordType::Phone, f))
        }
        NdefRecordKind::Email => {
            let val = rec.copy_value.strip_prefix("mailto:").unwrap_or(&rec.copy_value);
            let (to, query) = val.split_once('?').unwrap_or((val, ""));
            f.insert("to".to_string(), to.trim().to_string());
            for kv in query.split('&') {
                if let Some((k, v)) = kv.split_once('=') {
                    if k.eq_ignore_ascii_case("subject") {
                        f.insert("subject".to_string(), v.replace("%20", " "));
                    } else if k.eq_ignore_ascii_case("body") {
                        f.insert("body".to_string(), v.replace("%20", " "));
                    }
                }
            }
            Some(NdefRecordSpec::new(NdefRecordType::Email, f))
        }
        NdefRecordKind::Location => {
            let raw_geo = rec.copy_value.strip_prefix("geo:").unwrap_or(&rec.copy_value);
            let coords = raw_geo.split('?').next().unwrap_or(raw_geo);
            if let Some((lat, lon)) = coords.split_once(',') {
                f.insert("lat".to_string(), lat.trim().to_string());
                f.insert("lon".to_string(), lon.trim().to_string());
            }
            Some(NdefRecordSpec::new(NdefRecordType::Location, f))
        }
        NdefRecordKind::Wifi => {
            let mut ssid = String::new();
            let mut pwd = String::new();
            let mut auth = "WPA/WPA2-Personal".to_string();
            let mut enc = "AES/TKIP".to_string();
            parse_wsc_bytes_into(&raw, &mut ssid, &mut pwd, &mut auth, &mut enc);
            f.insert("ssid".to_string(), ssid);
            f.insert("password".to_string(), pwd);
            f.insert("auth".to_string(), auth);
            f.insert("enc".to_string(), enc);
            Some(NdefRecordSpec::new(NdefRecordType::WifiWsc, f))
        }
        NdefRecordKind::Bluetooth => {
            if raw.len() >= 8 {
                let mac = raw[2..8]
                    .iter()
                    .rev()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(":");
                f.insert("mac".to_string(), mac);
                let mut pos = 8usize;
                while pos + 2 <= raw.len() {
                    let eir_len = usize::from(raw[pos]);
                    if eir_len <= 1 || pos + 1 + eir_len > raw.len() {
                        break;
                    }
                    if raw[pos + 1] == 0x09 || raw[pos + 1] == 0x08 {
                        let nm = String::from_utf8_lossy(&raw[pos + 2..pos + 1 + eir_len]).to_string();
                        f.insert("name".to_string(), nm);
                        break;
                    }
                    pos += 1 + eir_len;
                }
            }
            Some(NdefRecordSpec::new(NdefRecordType::BluetoothOob, f))
        }
        NdefRecordKind::VCard => {
            let body = if !raw.is_empty() {
                String::from_utf8_lossy(&raw).to_string()
            } else {
                rec.detail_lines.join("\n")
            };
            for line in body.lines() {
                let t = line.trim();
                if let Some(v) = t.strip_prefix("FN:") {
                    f.insert("name".to_string(), v.trim().to_string());
                } else if let Some(v) = t.strip_prefix("ORG:") {
                    f.insert("org".to_string(), v.trim().to_string());
                } else if t.starts_with("TEL") {
                    if let Some((_, v)) = t.split_once(':') {
                        f.insert("phone".to_string(), v.trim().to_string());
                    }
                } else if t.starts_with("EMAIL") {
                    if let Some((_, v)) = t.split_once(':') {
                        f.insert("email".to_string(), v.trim().to_string());
                    }
                } else if t.starts_with("ADR") {
                    if let Some((_, v)) = t.split_once(':') {
                        f.insert("address".to_string(), v.trim_start_matches(';').trim().to_string());
                    }
                } else if t.starts_with("URL") {
                    if let Some((_, v)) = t.split_once(':') {
                        f.insert("website".to_string(), v.trim().to_string());
                    }
                }
            }
            Some(NdefRecordSpec::new(NdefRecordType::Vcard, f))
        }
        NdefRecordKind::Application => {
            let pkg = if !raw.is_empty() {
                String::from_utf8_lossy(&raw).trim().to_string()
            } else {
                rec.copy_value.trim().to_string()
            };
            f.insert("package".to_string(), pkg);
            Some(NdefRecordSpec::new(NdefRecordType::Application, f))
        }
        NdefRecordKind::Mime => {
            let mime = rec.type_label.trim();
            if mime.eq_ignore_ascii_case("application/vnd.nfcbridge.filament+json") {
                if let Ok(map) = serde_json::from_slice::<HashMap<String, serde_json::Value>>(&raw) {
                    for (f_key, j_key) in FILAMENT_FIELD_TO_JSON {
                        if let Some(v) = map.get(*j_key).and_then(|val| val.as_str()) {
                            if !v.is_empty() {
                                f.insert((*f_key).to_string(), v.to_string());
                            }
                        }
                    }
                }
                Some(NdefRecordSpec::new(NdefRecordType::Print3dFilament, f))
            } else {
                f.insert(
                    "mime".to_string(),
                    if mime.is_empty() { "application/octet-stream".to_string() } else { mime.to_string() },
                );
                let data_text = String::from_utf8(raw.clone()).unwrap_or_default();
                let is_printable = !data_text.is_empty()
                    && !data_text.chars().any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t');
                let mut spec = NdefRecordSpec::new(NdefRecordType::MimeCustom, f);
                if is_printable {
                    spec.fields.insert("data".to_string(), data_text);
                } else if !raw.is_empty() {
                    spec.raw_payload_hex = encode_hex_upper(&raw);
                }
                Some(spec)
            }
        }
        NdefRecordKind::External => {
            let domain = rec.type_label.trim();
            f.insert(
                "domainType".to_string(),
                if domain.is_empty() { "nfcbridge.com:tag".to_string() } else { domain.to_string() },
            );
            let data_text = String::from_utf8(raw.clone()).unwrap_or_default();
            let is_printable = !data_text.is_empty()
                && !data_text.chars().any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t');
            let mut spec = NdefRecordSpec::new(NdefRecordType::ExternalType, f);
            if is_printable {
                spec.fields.insert("data".to_string(), data_text);
            } else if !raw.is_empty() {
                spec.raw_payload_hex = encode_hex_upper(&raw);
            }
            Some(spec)
        }
        NdefRecordKind::SmartPoster | NdefRecordKind::Unknown => {
            if raw.is_empty() {
                return None;
            }
            let mut spec = NdefRecordSpec::new(NdefRecordType::UnknownRaw, f);
            spec.raw_payload_hex = encode_hex_upper(&raw);
            Some(spec)
        }
    }
}

fn parse_wsc_bytes_into(
    bytes: &[u8],
    ssid: &mut String,
    pwd: &mut String,
    auth: &mut String,
    enc: &mut String,
) {
    let mut i = 0usize;
    while i + 4 <= bytes.len() {
        let tag = u16::from_be_bytes([bytes[i], bytes[i + 1]]);
        let len = usize::from(u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]));
        i += 4;
        if i + len > bytes.len() {
            break;
        }
        let val = &bytes[i..i + len];
        i += len;
        match tag {
            0x100E => parse_wsc_bytes_into(val, ssid, pwd, auth, enc),
            0x1045 => *ssid = String::from_utf8_lossy(val).to_string(),
            0x1027 => *pwd = String::from_utf8_lossy(val).to_string(),
            0x1003 if val.len() >= 2 => {
                *auth = match u16::from_be_bytes([val[0], val[1]]) {
                    0x0001 => "Open",
                    0x0002 => "WPA-Personal",
                    0x0004 => "Shared",
                    0x0008 => "WPA-Enterprise",
                    0x0010 => "WPA2-Enterprise",
                    0x0020 => "WPA2-Personal",
                    _ => "WPA/WPA2-Personal",
                }
                .to_string();
            }
            0x100F if val.len() >= 2 => {
                *enc = match u16::from_be_bytes([val[0], val[1]]) {
                    0x0001 => "None",
                    0x0002 => "WEP",
                    0x0004 => "TKIP",
                    0x0008 => "AES",
                    _ => "AES/TKIP",
                }
                .to_string();
            }
            _ => {}
        }
    }
}

/// Parsea CSV por lotes (`type,text,url,lang,ssid,password,auth,mac,name,phone,email,package,lat,lon`).
pub fn parse_csv_to_batches(csv_content: &str) -> Vec<Vec<NdefRecordSpec>> {
    let lines: Vec<&str> = csv_content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if lines.is_empty() {
        return Vec::new();
    }

    let first_cols: Vec<String> = split_csv_line(lines[0])
        .into_iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .collect();
    let has_header = first_cols.iter().any(|c| {
        matches!(
            c.as_str(),
            "type" | "tipo" | "text" | "url" | "uri" | "ssid" | "phone" | "email" | "package"
        )
    });
    let headers: Vec<String> = if has_header {
        first_cols
    } else {
        vec!["type".to_string(), "text".to_string(), "url".to_string()]
    };
    let data_lines = if has_header { &lines[1..] } else { &lines[..] };

    data_lines
        .iter()
        .filter_map(|line| {
            let vals = split_csv_line(line);
            if vals.iter().all(|v| v.trim().is_empty()) {
                return None;
            }
            let mut row: HashMap<String, String> = HashMap::new();
            for (idx, key) in headers.iter().enumerate() {
                let val = vals.get(idx).map(|s| s.trim()).unwrap_or("");
                row.insert(key.clone(), val.to_string());
            }
            let raw_type = row
                .get("type")
                .or_else(|| row.get("tipo"))
                .map(|s| s.to_ascii_uppercase())
                .unwrap_or_default();
            let rec_type = match raw_type.as_str() {
                "URL" | "URI" | "LINK" => NdefRecordType::Uri,
                "TEXT" | "TEXTO" => NdefRecordType::Text,
                "WIFI" | "WIFI_WSC" => NdefRecordType::WifiWsc,
                "BT" | "BLUETOOTH" => NdefRecordType::BluetoothOob,
                "TEL" | "PHONE" => NdefRecordType::Phone,
                "EMAIL" | "MAIL" => NdefRecordType::Email,
                "APP" | "AAR" => NdefRecordType::Application,
                "GEO" | "LOCATION" => NdefRecordType::Location,
                _ => {
                    if row.get("url").is_some_and(|s| !s.is_empty())
                        || row.get("uri").is_some_and(|s| !s.is_empty())
                    {
                        NdefRecordType::Uri
                    } else if row.get("ssid").is_some_and(|s| !s.is_empty()) {
                        NdefRecordType::WifiWsc
                    } else {
                        NdefRecordType::Text
                    }
                }
            };
            let mut fields = BTreeMap::new();
            let copy_col = |col: &str, dest: &str, fields: &mut BTreeMap<String, String>| {
                if let Some(v) = row.get(col) {
                    if !v.is_empty() {
                        fields.insert(dest.to_string(), v.clone());
                    }
                }
            };
            copy_col("text", "text", &mut fields);
            copy_col("url", "url", &mut fields);
            if !fields.contains_key("url") {
                copy_col("uri", "url", &mut fields);
            }
            copy_col("lang", "lang", &mut fields);
            copy_col("ssid", "ssid", &mut fields);
            copy_col("password", "password", &mut fields);
            copy_col("auth", "auth", &mut fields);
            copy_col("mac", "mac", &mut fields);
            copy_col("name", "name", &mut fields);
            copy_col("phone", "phone", &mut fields);
            copy_col("email", "to", &mut fields);
            copy_col("package", "package", &mut fields);
            copy_col("lat", "lat", &mut fields);
            copy_col("lon", "lon", &mut fields);
            Some(vec![NdefRecordSpec::new(rec_type, fields)])
        })
        .collect()
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut res = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            if in_quotes && i + 1 < chars.len() && chars[i + 1] == '"' {
                cur.push('"');
                i += 1;
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == ',' && !in_quotes {
            res.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
        i += 1;
    }
    res.push(cur);
    res
}

pub fn is_valid_android_package_id(pkg: &str) -> bool {
    let p = pkg.trim();
    if p.len() < 3 || !p.contains('.') {
        return false;
    }
    p.split('.').all(|seg| {
        let mut chars = seg.chars();
        match chars.next() {
            Some(c) if c.is_ascii_alphabetic() => {
                chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            }
            _ => false,
        }
    })
}

pub fn extract_play_store_package_from_url(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    if is_valid_android_package_id(trimmed)
        && !trimmed.contains('/')
        && !trimmed.contains('?')
        && !trimmed.contains(':')
    {
        return Some(trimmed.to_string());
    }
    if let Some(rest) = trimmed.strip_prefix("market://details") {
        if let Some(id) = query_param_value(rest, "id") {
            if is_valid_android_package_id(&id) {
                return Some(id);
            }
        }
    }
    if let Some((_, q)) = trimmed.split_once('?') {
        for key in ["id", "link", "url"] {
            if let Some(val) = query_param_value(q, key) {
                let decoded = url_decode_simple(&val);
                if key == "id" && is_valid_android_package_id(&decoded) {
                    return Some(decoded);
                }
                if let Some(inner) = extract_play_store_package_from_url(&decoded) {
                    return Some(inner);
                }
            }
        }
    }
    // Fallback `id=com.foo.bar` en HTML / URL
    if let Some(pos) = trimmed.find("id=") {
        let rest = &trimmed[pos + 3..];
        let cand: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
            .collect();
        if is_valid_android_package_id(&cand) {
            return Some(cand);
        }
    }
    None
}

fn query_param_value(q: &str, key: &str) -> Option<String> {
    let q_clean = q.trim_start_matches('?');
    for part in q_clean.split('&') {
        if let Some((k, v)) = part.split_once('=') {
            if k == key {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn url_decode_simple(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(b) = u8::from_str_radix(hex_str, 16) {
                    out.push(b);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub async fn resolve_play_store_package_id(raw_input: &str) -> Option<String> {
    if let Some(direct) = extract_play_store_package_from_url(raw_input) {
        return Some(direct);
    }
    let trimmed = raw_input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let start_url = if trimmed.to_ascii_lowercase().starts_with("http://")
        || trimmed.to_ascii_lowercase().starts_with("https://")
    {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(7))
        .redirect(reqwest::redirect::Policy::limited(6))
        .build()
        .ok()?;

    let resp = client
        .get(&start_url)
        .header(
            reqwest::header::USER_AGENT,
            "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Mobile Safari/537.36",
        )
        .send()
        .await
        .ok()?;
    let final_url = resp.url().to_string();
    if let Some(found) = extract_play_store_package_from_url(&final_url) {
        return Some(found);
    }
    let body = resp.text().await.unwrap_or_default();
    let snippet = &body[..body.len().min(65_536)];
    extract_play_store_package_from_url(snippet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ndef_parser::parse_ndef_message;

    fn map_of(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    #[test]
    fn test_encode_text_and_uri_roundtrip() {
        let specs = vec![
            NdefRecordSpec::new(
                NdefRecordType::Text,
                map_of(&[("lang", "es"), ("text", "Hola NFC")]),
            ),
            NdefRecordSpec::new(
                NdefRecordType::Uri,
                map_of(&[("url", "https://www.nfcbridge.app/test")]),
            ),
        ];
        let encoded = encode_message_bytes(&specs);
        assert_eq!(calculate_message_byte_size(&specs), encoded.len());
        let decoded = parse_ndef_message(&encoded, false);
        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[0].kind, NdefRecordKind::Text);
        assert_eq!(decoded[0].copy_value, "Hola NFC");
        assert_eq!(decoded[1].kind, NdefRecordKind::Uri);
        assert_eq!(
            decoded[1].open_url.as_deref(),
            Some("https://www.nfcbridge.app/test")
        );
    }

    #[test]
    fn test_social_search_payment_urls() {
        let social = NdefRecordSpec::new(
            NdefRecordType::Social,
            map_of(&[("network", "github"), ("handle", "@hector")]),
        );
        let raw_s = spec_to_raw_record(&social);
        assert_eq!(raw_s.payload[0], 0x04); // https://
        assert_eq!(std::str::from_utf8(&raw_s.payload[1..]).unwrap(), "github.com/hector");

        let search = NdefRecordSpec::new(
            NdefRecordType::Search,
            map_of(&[("engine", "duckduckgo"), ("query", "nfc bridge")]),
        );
        let raw_q = spec_to_raw_record(&search);
        assert_eq!(
            std::str::from_utf8(&raw_q.payload[1..]).unwrap(),
            "duckduckgo.com/?q=nfc+bridge"
        );

        let pay = NdefRecordSpec::new(
            NdefRecordType::PaymentLink,
            map_of(&[
                ("provider", "PayPal"),
                ("recipient", "@demo"),
                ("amount", "12.50"),
                ("currency", "usd"),
            ]),
        );
        let raw_p = spec_to_raw_record(&pay);
        assert_eq!(raw_p.payload[0], 0x02); // https://www.
        assert_eq!(
            std::str::from_utf8(&raw_p.payload[1..]).unwrap(),
            "paypal.com/paypalme/demo/12.50USD"
        );
    }

    #[test]
    fn test_wifi_wsc_and_bt_oob_and_vcard_and_filament() {
        let specs = vec![
            NdefRecordSpec::new(
                NdefRecordType::WifiWsc,
                map_of(&[
                    ("ssid", "Casa5G"),
                    ("password", "secret123"),
                    ("auth", "WPA2-Personal"),
                    ("enc", "AES"),
                ]),
            ),
            NdefRecordSpec::new(
                NdefRecordType::BluetoothOob,
                map_of(&[("mac", "AA:BB:CC:DD:EE:FF"), ("name", "Speaker")]),
            ),
            NdefRecordSpec::new(
                NdefRecordType::Vcard,
                map_of(&[("name", "Ana Perez"), ("phone", "+51999888777")]),
            ),
            NdefRecordSpec::new(
                NdefRecordType::Print3dFilament,
                map_of(&[("material", "PLA+"), ("brand", "Prusament")]),
            ),
        ];
        let encoded = encode_message_bytes(&specs);
        let decoded = parse_ndef_message(&encoded, false);
        assert_eq!(decoded.len(), 4);
        assert_eq!(decoded[0].kind, NdefRecordKind::Wifi);
        assert!(decoded[0].summary.contains("Casa5G"));
        assert_eq!(decoded[1].kind, NdefRecordKind::Bluetooth);
        assert_eq!(decoded[1].summary, "Speaker");
        assert_eq!(decoded[1].copy_value, "AA:BB:CC:DD:EE:FF");
        assert_eq!(decoded[2].kind, NdefRecordKind::VCard);
        assert!(decoded[2].summary.contains("Ana Perez"));
        assert_eq!(decoded[3].kind, NdefRecordKind::Mime);
        let back = parsed_record_to_spec(&decoded[0]).unwrap();
        assert_eq!(back.record_type, NdefRecordType::WifiWsc);
        assert_eq!(back.fields.get("ssid").map(String::as_str), Some("Casa5G"));
    }

    #[test]
    fn test_csv_batches_and_play_store_extraction() {
        let csv = "type,text,url,ssid,password\nTEXT,Hola,\nURL,,https://example.org\nWIFI,,,RedLab,pass\n";
        let batches = parse_csv_to_batches(csv);
        assert_eq!(batches.len(), 3);
        assert_eq!(batches[0][0].record_type, NdefRecordType::Text);
        assert_eq!(batches[1][0].record_type, NdefRecordType::Uri);
        assert_eq!(batches[2][0].record_type, NdefRecordType::WifiWsc);

        assert_eq!(
            extract_play_store_package_from_url(
                "https://play.google.com/store/apps/details?id=com.nfcbridge.lite&hl=es"
            )
            .as_deref(),
            Some("com.nfcbridge.lite")
        );
        assert_eq!(
            extract_play_store_package_from_url("market://details?id=org.example.app").as_deref(),
            Some("org.example.app")
        );
    }
}
