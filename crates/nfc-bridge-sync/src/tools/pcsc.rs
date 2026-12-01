use super::model::TagRawDump;
use super::ndef_parser::{encode_hex_upper, extract_type2_ndef_from_pages};
use std::collections::HashMap;
use std::ffi::{c_void, CStr};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SCARD_S_SUCCESS: i32 = 0;
const SCARD_SCOPE_USER: u32 = 0;
const SCARD_SHARE_SHARED: u32 = 2;
const SCARD_PROTOCOL_T0: u32 = 1;
const SCARD_PROTOCOL_T1: u32 = 2;
const SCARD_LEAVE_CARD: u32 = 0;
const SCARD_PRESENT: u32 = 2; // >= SCARD_PRESENT en SCardStatusW (Present/Swallowed/Powered/Negotiable/Specific)

#[repr(C)]
#[derive(Clone, Copy)]
struct SCardIoRequest {
    dw_protocol: u32,
    cb_pci_length: u32,
}

type FnSCardEstablishContext =
    unsafe extern "system" fn(u32, *const c_void, *const c_void, *mut usize) -> i32;
type FnSCardReleaseContext = unsafe extern "system" fn(usize) -> i32;
type FnSCardListReadersW =
    unsafe extern "system" fn(usize, *const u16, *mut u16, *mut u32) -> i32;
type FnSCardConnectW =
    unsafe extern "system" fn(usize, *const u16, u32, u32, *mut usize, *mut u32) -> i32;
type FnSCardDisconnect = unsafe extern "system" fn(usize, u32) -> i32;
type FnSCardStatusW = unsafe extern "system" fn(
    usize,
    *mut u16,
    *mut u32,
    *mut u32,
    *mut u32,
    *mut u8,
    *mut u32,
) -> i32;
type FnSCardTransmit = unsafe extern "system" fn(
    usize,
    *const SCardIoRequest,
    *const u8,
    u32,
    *mut SCardIoRequest,
    *mut u8,
    *mut u32,
) -> i32;

extern "system" {
    fn LoadLibraryW(lp_lib_file_name: *const u16) -> isize;
    fn GetProcAddress(h_module: isize, lp_proc_name: *const u8) -> *const c_void;
}

struct WinSCardApi {
    establish_context: FnSCardEstablishContext,
    release_context: FnSCardReleaseContext,
    list_readers_w: FnSCardListReadersW,
    connect_w: FnSCardConnectW,
    disconnect: FnSCardDisconnect,
    status_w: FnSCardStatusW,
    transmit: FnSCardTransmit,
    pci_t0: SCardIoRequest,
    pci_t1: SCardIoRequest,
}

impl WinSCardApi {
    unsafe fn load() -> Option<Self> {
        let mut dll_w: Vec<u16> = "winscard.dll".encode_utf16().collect();
        dll_w.push(0);
        let h = LoadLibraryW(dll_w.as_ptr());
        if h == 0 {
            return None;
        }
        macro_rules! sym {
            ($name:expr, $ty:ty) => {{
                let ptr = GetProcAddress(h, concat!($name, "\0").as_ptr());
                if ptr.is_null() {
                    return None;
                }
                std::mem::transmute::<*const c_void, $ty>(ptr)
            }};
        }
        let pci_t0 = {
            let p = GetProcAddress(h, c"g_rgSCardT0Pci".as_ptr().cast::<u8>()) as *const SCardIoRequest;
            if p.is_null() {
                SCardIoRequest {
                    dw_protocol: SCARD_PROTOCOL_T0,
                    cb_pci_length: std::mem::size_of::<SCardIoRequest>() as u32,
                }
            } else {
                *p
            }
        };
        let pci_t1 = {
            let p = GetProcAddress(h, c"g_rgSCardT1Pci".as_ptr().cast::<u8>()) as *const SCardIoRequest;
            if p.is_null() {
                SCardIoRequest {
                    dw_protocol: SCARD_PROTOCOL_T1,
                    cb_pci_length: std::mem::size_of::<SCardIoRequest>() as u32,
                }
            } else {
                *p
            }
        };

        Some(Self {
            establish_context: sym!("SCardEstablishContext", FnSCardEstablishContext),
            release_context: sym!("SCardReleaseContext", FnSCardReleaseContext),
            list_readers_w: sym!("SCardListReadersW", FnSCardListReadersW),
            connect_w: sym!("SCardConnectW", FnSCardConnectW),
            disconnect: sym!("SCardDisconnect", FnSCardDisconnect),
            status_w: sym!("SCardStatusW", FnSCardStatusW),
            transmit: sym!("SCardTransmit", FnSCardTransmit),
            pci_t0,
            pci_t1,
        })
    }
}

#[derive(Clone, Default)]
pub struct PcscSharedState {
    pub readers: Vec<String>,
    pub pending_scans: Vec<TagRawDump>,
}

#[derive(Clone)]
pub struct PcscMonitor {
    active: Arc<AtomicBool>,
    rescan_requested: Arc<AtomicBool>,
    sync_uid_suppress: Arc<Mutex<Option<String>>>,
    shared: Arc<Mutex<PcscSharedState>>,
}

impl Default for PcscMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl PcscMonitor {
    pub fn new() -> Self {
        Self {
            active: Arc::new(AtomicBool::new(false)),
            rescan_requested: Arc::new(AtomicBool::new(false)),
            sync_uid_suppress: Arc::new(Mutex::new(None)),
            shared: Arc::new(Mutex::new(PcscSharedState::default())),
        }
    }

    pub fn set_active(&self, active: bool) {
        self.active.store(active, Ordering::Relaxed);
    }

    pub fn request_rescan(&self) {
        self.rescan_requested.store(true, Ordering::Relaxed);
    }

    pub fn set_sync_tag_uid(&self, uid: Option<String>) {
        let mut g = self
            .sync_uid_suppress
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *g = uid.map(|s| s.trim().to_ascii_uppercase());
    }

    pub fn trigger_write_pcsc(&self, ndef_bytes: Vec<u8>, verify: bool) -> Result<(usize, bool, String), String> {
        let sup = self
            .sync_uid_suppress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        write_pcsc_any(&ndef_bytes, verify, sup.as_deref())
    }

    pub fn readers(&self) -> Vec<String> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .readers
            .clone()
    }

    pub fn take_scans(&self) -> Vec<TagRawDump> {
        let mut g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut g.pending_scans)
    }

    pub fn spawn(&self, ctx: egui::Context) {
        let active = self.active.clone();
        let rescan = self.rescan_requested.clone();
        let sync_uid = self.sync_uid_suppress.clone();
        let shared = self.shared.clone();

        std::thread::Builder::new()
            .name("nb-pcsc-monitor".to_string())
            .spawn(move || {
                let api = unsafe { WinSCardApi::load() };
                let Some(api) = api else {
                    return;
                };
                let mut h_ctx: usize = 0;
                let rc = unsafe { (api.establish_context)(SCARD_SCOPE_USER, null(), null(), &mut h_ctx) };
                if rc != SCARD_S_SUCCESS {
                    return;
                }

                // reader_name -> última clave (ATR + UID) leída mientras permanece presente
                let mut present_cards: HashMap<String, String> = HashMap::new();

                loop {
                    if !active.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(450));
                        continue;
                    }
                    let force = rescan.swap(false, Ordering::Relaxed);
                    if force {
                        present_cards.clear();
                    }

                    let readers = list_readers(&api, h_ctx);
                    {
                        let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
                        if g.readers != readers {
                            g.readers = readers.clone();
                            ctx.request_repaint();
                        }
                    }

                    present_cards.retain(|name, _| readers.iter().any(|r| r == name));

                    let sup_uid = sync_uid
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();

                    for reader in &readers {
                        match probe_reader(&api, h_ctx, reader) {
                            ReaderProbe::Present(atr) => {
                                let card_key = encode_hex_upper(&atr);
                                if present_cards.get(reader).is_some_and(|k| k == &card_key) {
                                    continue;
                                }
                                if let Some(dump) = read_card(&api, h_ctx, reader, &atr) {
                                    present_cards.insert(reader.clone(), card_key);
                                    if sup_uid
                                        .as_deref()
                                        .is_some_and(|su| !su.is_empty() && su == dump.uid_hex && reader.contains("ACR122"))
                                    {
                                        continue;
                                    }
                                    let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
                                    g.pending_scans.push(dump);
                                    ctx.request_repaint();
                                } else {
                                    present_cards.insert(reader.clone(), card_key);
                                }
                            }
                            ReaderProbe::Absent => {
                                present_cards.remove(reader);
                            }
                        }
                    }

                    std::thread::sleep(Duration::from_millis(320));
                }

                #[allow(unreachable_code)]
                unsafe {
                    let _ = (api.release_context)(h_ctx);
                }
            })
            .ok();
    }
}

enum ReaderProbe {
    Present(Vec<u8>),
    Absent,
}

fn to_wide_z(s: &str) -> Vec<u16> {
    let mut w: Vec<u16> = s.encode_utf16().collect();
    w.push(0);
    w
}

fn list_readers(api: &WinSCardApi, h_ctx: usize) -> Vec<String> {
    let mut chars: u32 = 0;
    let rc = unsafe { (api.list_readers_w)(h_ctx, null(), null_mut(), &mut chars) };
    if rc != SCARD_S_SUCCESS || chars <= 1 {
        return Vec::new();
    }
    let mut buf = vec![0u16; chars as usize];
    let rc2 = unsafe { (api.list_readers_w)(h_ctx, null(), buf.as_mut_ptr(), &mut chars) };
    if rc2 != SCARD_S_SUCCESS {
        return Vec::new();
    }
    let mut readers = Vec::new();
    for slice in buf.split(|&c| c == 0) {
        if slice.is_empty() {
            break;
        }
        if let Ok(s) = String::from_utf16(slice) {
            if !s.trim().is_empty() {
                readers.push(s);
            }
        }
    }
    readers
}

fn probe_reader(api: &WinSCardApi, h_ctx: usize, reader: &str) -> ReaderProbe {
    let r_w = to_wide_z(reader);
    let mut h_card: usize = 0;
    let mut proto: u32 = 0;
    let rc = unsafe {
        (api.connect_w)(
            h_ctx,
            r_w.as_ptr(),
            SCARD_SHARE_SHARED,
            SCARD_PROTOCOL_T0 | SCARD_PROTOCOL_T1,
            &mut h_card,
            &mut proto,
        )
    };
    if rc != SCARD_S_SUCCESS || h_card == 0 {
        return ReaderProbe::Absent;
    }

    let mut name_buf = [0u16; 256];
    let mut name_len: u32 = name_buf.len() as u32;
    let mut state: u32 = 0;
    let mut cur_proto: u32 = 0;
    let mut atr = [0u8; 64];
    let mut atr_len: u32 = atr.len() as u32;
    let st_rc = unsafe {
        (api.status_w)(
            h_card,
            name_buf.as_mut_ptr(),
            &mut name_len,
            &mut state,
            &mut cur_proto,
            atr.as_mut_ptr(),
            &mut atr_len,
        )
    };
    unsafe {
        let _ = (api.disconnect)(h_card, SCARD_LEAVE_CARD);
    }

    if st_rc != SCARD_S_SUCCESS || state < SCARD_PRESENT {
        return ReaderProbe::Absent;
    }
    let atr_vec = atr[..atr_len as usize].to_vec();
    ReaderProbe::Present(atr_vec)
}

fn transmit(
    api: &WinSCardApi,
    h_card: usize,
    proto: u32,
    apdu: &[u8],
) -> Option<Vec<u8>> {
    let pci = if proto == SCARD_PROTOCOL_T0 {
        &api.pci_t0
    } else {
        &api.pci_t1
    };
    let mut resp = vec![0u8; 512];
    let mut resp_len: u32 = resp.len() as u32;
    let rc = unsafe {
        (api.transmit)(
            h_card,
            pci,
            apdu.as_ptr(),
            apdu.len() as u32,
            null_mut(),
            resp.as_mut_ptr(),
            &mut resp_len,
        )
    };
    if rc != SCARD_S_SUCCESS {
        return None;
    }
    resp.truncate(resp_len as usize);
    Some(resp)
}

fn strip_sw_ok(resp: Option<Vec<u8>>) -> Option<Vec<u8>> {
    let mut v = resp?;
    if v.len() >= 2 && v[v.len() - 2] == 0x90 && v[v.len() - 1] == 0x00 {
        v.truncate(v.len() - 2);
        Some(v)
    } else {
        None
    }
}

fn read_card(api: &WinSCardApi, h_ctx: usize, reader: &str, atr: &[u8]) -> Option<TagRawDump> {
    let _ = CStr::from_bytes_with_nul;
    let r_w = to_wide_z(reader);
    let mut h_card: usize = 0;
    let mut proto: u32 = 0;
    let rc = unsafe {
        (api.connect_w)(
            h_ctx,
            r_w.as_ptr(),
            SCARD_SHARE_SHARED,
            SCARD_PROTOCOL_T0 | SCARD_PROTOCOL_T1,
            &mut h_card,
            &mut proto,
        )
    };
    if rc != SCARD_S_SUCCESS || h_card == 0 {
        return None;
    }

    let uid_bytes = strip_sw_ok(transmit(api, h_card, proto, &[0xFF, 0xCA, 0x00, 0x00, 0x00]))
        .unwrap_or_default();
    let uid_hex = encode_hex_upper(&uid_bytes);

    let ats_bytes = strip_sw_ok(transmit(api, h_card, proto, &[0xFF, 0xCA, 0x01, 0x00, 0x00]))
        .unwrap_or_default();

    let (technologies, atqa_hex, sak_hex) = infer_techs_from_atr(atr);
    let historical_hex = if ats_bytes.is_empty() {
        encode_hex_upper(atr)
    } else {
        encode_hex_upper(&ats_bytes)
    };

    let mut pages = Vec::new();
    let mut type4_cc = None;
    let mut type4_ndef = Vec::new();

    if technologies.iter().any(|t| t == "MifareUltralight") {
        let mut page = 0u8;
        while pages.len() < 540 && page <= 128 {
            let Some(chunk) = strip_sw_ok(transmit(api, h_card, proto, &[0xFF, 0xB0, 0x00, page, 0x10]))
            else {
                break;
            };
            if chunk.is_empty() {
                break;
            }
            pages.extend_from_slice(&chunk);
            if pages.len() >= 16 {
                let (_, max_sz, _, ndef) = extract_type2_ndef_from_pages(&pages);
                if (!ndef.is_empty() && pages.len() >= 16 + ndef.len() + 3)
                    || (max_sz > 0 && pages.len() >= 16 + max_sz)
                    || pages[16..].contains(&0xFE)
                {
                    break;
                }
            }
            page = page.saturating_add(4);
        }
    } else if strip_sw_ok(transmit(
        api,
        h_card,
        proto,
        &[0x00, 0xA4, 0x04, 0x00, 0x07, 0xD2, 0x76, 0x00, 0x00, 0x85, 0x01, 0x01, 0x00],
    ))
    .is_some()
        && strip_sw_ok(transmit(
            api,
            h_card,
            proto,
            &[0x00, 0xA4, 0x00, 0x0C, 0x02, 0xE1, 0x03],
        ))
        .is_some()
    {
        if let Some(cc) = strip_sw_ok(transmit(api, h_card, proto, &[0x00, 0xB0, 0x00, 0x00, 0x0F]))
        {
            let (f0, f1) = if cc.len() >= 11 {
                (cc[9], cc[10])
            } else {
                (0xE1, 0x04)
            };
            type4_cc = Some(cc);
            if strip_sw_ok(transmit(
                api,
                h_card,
                proto,
                &[0x00, 0xA4, 0x00, 0x0C, 0x02, f0, f1],
            ))
            .is_some()
            {
                if let Some(len_b) =
                    strip_sw_ok(transmit(api, h_card, proto, &[0x00, 0xB0, 0x00, 0x00, 0x02]))
                {
                    if len_b.len() >= 2 {
                        let ndef_len = usize::from(u16::from_be_bytes([len_b[0], len_b[1]])).min(8192);
                        let mut off = 0usize;
                        while off < ndef_len {
                            let chunk = (ndef_len - off).min(128) as u8;
                            let foff = (2 + off) as u16;
                            let Some(part) = strip_sw_ok(transmit(
                                api,
                                h_card,
                                proto,
                                &[0x00, 0xB0, (foff >> 8) as u8, (foff & 0xFF) as u8, chunk],
                            )) else {
                                break;
                            };
                            if part.is_empty() {
                                break;
                            }
                            type4_ndef.extend_from_slice(&part);
                            off += part.len();
                        }
                    }
                }
            }
        }
    }

    unsafe {
        let _ = (api.disconnect)(h_card, SCARD_LEAVE_CARD);
    }

    Some(TagRawDump {
        source_label: reader.to_string(),
        uid_hex: if uid_hex.is_empty() {
            encode_hex_upper(atr)
        } else {
            uid_hex
        },
        technologies,
        atqa_hex,
        sak_hex,
        historical_hex,
        get_version: None,
        pages,
        page_size: 4,
        cfg_pages: None,
        cfg_start_page: None,
        type4_cc,
        type4_ndef,
        read_error: None,
    })
}

fn infer_techs_from_atr(atr: &[u8]) -> (Vec<String>, String, String) {
    // PC/SC 2.0 Part 3 RID A0 00 00 03 06 <SS> <C1> <C0>
    if let Some(pos) = atr.windows(5).position(|w| w == [0xA0, 0x00, 0x00, 0x03, 0x06]) {
        let ss = atr.get(pos + 5).copied().unwrap_or(0);
        let c0 = atr.get(pos + 7).copied().unwrap_or(0);
        match (ss, c0) {
            (0x03, 0x01) => (
                vec!["NfcA".to_string(), "MifareUltralight".to_string()],
                "0x0044".to_string(),
                "0x00".to_string(),
            ),
            (0x03, 0x02) => (
                vec!["NfcA".to_string(), "MifareClassic".to_string()],
                "0x0002".to_string(),
                "0x18".to_string(),
            ),
            (0x11, 0x3B) => (vec!["NfcF".to_string()], String::new(), String::new()),
            (0x0B, 0x07) => (vec!["NfcV".to_string()], String::new(), String::new()),
            (0x07, 0x0B) => (vec!["NfcB".to_string()], String::new(), String::new()),
            _ => (vec!["NfcA".to_string()], String::new(), String::new()),
        }
    } else if !atr.is_empty() {
        (vec!["NfcA".to_string(), "IsoDep".to_string()], String::new(), "0x20".to_string())
    } else {
        (Vec::new(), String::new(), String::new())
    }
}

fn build_type2_tlv(ndef_bytes: &[u8]) -> Vec<u8> {
    let mut tlv = Vec::with_capacity(ndef_bytes.len() + 8);
    tlv.push(0x03);
    if ndef_bytes.len() < 0xFF {
        tlv.push(ndef_bytes.len() as u8);
    } else {
        tlv.push(0xFF);
        tlv.extend_from_slice(&(ndef_bytes.len() as u16).to_be_bytes());
    }
    tlv.extend_from_slice(ndef_bytes);
    tlv.push(0xFE);
    while !tlv.len().is_multiple_of(4) {
        tlv.push(0x00);
    }
    tlv
}

/// Escribe un mensaje NDEF sobre la primera etiqueta física presente en lectores PC/SC de Windows.
pub fn write_pcsc_any(
    ndef_bytes: &[u8],
    verify: bool,
    suppress_uid: Option<&str>,
) -> Result<(usize, bool, String), String> {
    let api = unsafe { WinSCardApi::load() }
        .ok_or_else(|| "Subsistema WinSCard (PC/SC) no disponible en Windows".to_string())?;
    let mut h_ctx: usize = 0;
    let rc = unsafe { (api.establish_context)(SCARD_SCOPE_USER, null(), null(), &mut h_ctx) };
    if rc != SCARD_S_SUCCESS {
        return Err("No se pudo iniciar contexto WinSCard".to_string());
    }
    let readers = list_readers(&api, h_ctx);
    let mut result: Result<(usize, bool, String), String> = Err(if readers.is_empty() {
        "No hay lectores NFC PC/SC conectados por USB".to_string()
    } else {
        "Acerca una etiqueta NFC al lector PC/SC de Windows".to_string()
    });

    for reader in &readers {
        let ReaderProbe::Present(atr) = probe_reader(&api, h_ctx, reader) else {
            continue;
        };
        let r_w = to_wide_z(reader);
        let mut h_card: usize = 0;
        let mut proto: u32 = 0;
        let crc = unsafe {
            (api.connect_w)(
                h_ctx,
                r_w.as_ptr(),
                SCARD_SHARE_SHARED,
                SCARD_PROTOCOL_T0 | SCARD_PROTOCOL_T1,
                &mut h_card,
                &mut proto,
            )
        };
        if crc != SCARD_S_SUCCESS || h_card == 0 {
            continue;
        }
        let uid_bytes = strip_sw_ok(transmit(&api, h_card, proto, &[0xFF, 0xCA, 0x00, 0x00, 0x00]))
            .unwrap_or_default();
        let uid_hex = encode_hex_upper(&uid_bytes);
        if suppress_uid.is_some_and(|su| !su.is_empty() && su == uid_hex && reader.contains("ACR122")) {
            unsafe {
                let _ = (api.disconnect)(h_card, SCARD_LEAVE_CARD);
            }
            continue;
        }

        let (techs, _, _) = infer_techs_from_atr(&atr);
        let write_res = if techs.iter().any(|t| t == "MifareUltralight") {
            write_pcsc_type2(&api, h_card, proto, ndef_bytes, verify)
        } else {
            write_pcsc_type4(&api, h_card, proto, ndef_bytes, verify)
        };
        unsafe {
            let _ = (api.disconnect)(h_card, SCARD_LEAVE_CARD);
        }
        result = write_res;
        break;
    }

    unsafe {
        let _ = (api.release_context)(h_ctx);
    }
    result
}

fn write_pcsc_type2(
    api: &WinSCardApi,
    h_card: usize,
    proto: u32,
    ndef_bytes: &[u8],
    verify: bool,
) -> Result<(usize, bool, String), String> {
    let p0 = strip_sw_ok(transmit(api, h_card, proto, &[0xFF, 0xB0, 0x00, 0x00, 0x10]))
        .ok_or_else(|| "No se pudieron leer las páginas iniciales PC/SC".to_string())?;
    if p0.len() < 16 || p0[12] != 0xE1 {
        return Err("Etiqueta PC/SC sin formato NDEF Type 2".to_string());
    }
    if p0[15] != 0x00 {
        return Err("Etiqueta protegida contra escritura".to_string());
    }
    let cc_capacity = (p0[14] as usize) * 8;
    let tlv = build_type2_tlv(ndef_bytes);
    if tlv.len() > cc_capacity {
        return Err(format!(
            "TLV NDEF ({} B) supera capacidad ({} B)",
            tlv.len(),
            cc_capacity
        ));
    }
    for (idx, chunk) in tlv.chunks(4).enumerate() {
        let page = (4 + idx) as u8;
        let apdu = [0xFF, 0xD6, 0x00, page, 0x04, chunk[0], chunk[1], chunk[2], chunk[3]];
        if strip_sw_ok(transmit(api, h_card, proto, &apdu)).is_none() {
            let pn532 = [
                0xFF, 0x00, 0x00, 0x00, 0x07, 0xD4, 0x40, 0x01, 0xA2, page, chunk[0], chunk[1],
                chunk[2], chunk[3],
            ];
            if strip_sw_ok(transmit(api, h_card, proto, &pn532)).is_none() {
                return Err(format!("Fallo escribiendo página Type 2 #{} vía PC/SC", page));
            }
        }
    }
    if verify {
        let mut buf = Vec::with_capacity(tlv.len() + 16);
        let mut page = 4u8;
        while buf.len() < tlv.len() {
            let Some(part) = strip_sw_ok(transmit(api, h_card, proto, &[0xFF, 0xB0, 0x00, page, 0x10]))
            else {
                return Err(format!("Fallo leyendo página #{} para verificar PC/SC", page));
            };
            if part.is_empty() {
                break;
            }
            buf.extend_from_slice(&part);
            page = page.saturating_add(4);
        }
        if buf.get(..tlv.len()) != Some(tlv.as_slice()) {
            return Err("La verificación PC/SC byte a byte no coincide".to_string());
        }
    }
    Ok((
        ndef_bytes.len(),
        verify,
        if verify {
            format!("Escrito y verificado vía PC/SC ({} B NDEF)", ndef_bytes.len())
        } else {
            format!("Escrito correctamente vía PC/SC ({} B NDEF)", ndef_bytes.len())
        },
    ))
}

fn write_pcsc_type4(
    api: &WinSCardApi,
    h_card: usize,
    proto: u32,
    ndef_bytes: &[u8],
    verify: bool,
) -> Result<(usize, bool, String), String> {
    if strip_sw_ok(transmit(
        api,
        h_card,
        proto,
        &[0x00, 0xA4, 0x04, 0x00, 0x07, 0xD2, 0x76, 0x00, 0x00, 0x85, 0x01, 0x01, 0x00],
    ))
    .is_none()
        || strip_sw_ok(transmit(
            api,
            h_card,
            proto,
            &[0x00, 0xA4, 0x00, 0x0C, 0x02, 0xE1, 0x03],
        ))
        .is_none()
    {
        return Err("Etiqueta PC/SC incompatible con Type 4 NDEF".to_string());
    }
    let cc = strip_sw_ok(transmit(api, h_card, proto, &[0x00, 0xB0, 0x00, 0x00, 0x0F]))
        .ok_or_else(|| "No se pudo leer Capability Container Type 4".to_string())?;
    if cc.len() >= 15 && cc[14] != 0x00 {
        return Err("Etiqueta Type 4 protegida contra escritura".to_string());
    }
    let (f0, f1) = if cc.len() >= 11 { (cc[9], cc[10]) } else { (0xE1, 0x04) };
    let max_size = usize::from(u16::from_be_bytes([
        cc.get(11).copied().unwrap_or(0x04),
        cc.get(12).copied().unwrap_or(0x00),
    ]));
    if max_size > 0 && ndef_bytes.len() + 2 > max_size {
        return Err("Payload NDEF excede la capacidad Type 4".to_string());
    }
    if strip_sw_ok(transmit(api, h_card, proto, &[0x00, 0xA4, 0x00, 0x0C, 0x02, f0, f1])).is_none() {
        return Err("No se pudo seleccionar archivo NDEF Type 4".to_string());
    }
    if strip_sw_ok(transmit(api, h_card, proto, &[0x00, 0xD6, 0x00, 0x00, 0x02, 0x00, 0x00])).is_none()
    {
        return Err("Fallo reiniciando NLEN Type 4".to_string());
    }
    let mut off = 0usize;
    while off < ndef_bytes.len() {
        let chunk = (ndef_bytes.len() - off).min(52);
        let foff = (2 + off) as u16;
        let mut apdu = Vec::with_capacity(5 + chunk);
        apdu.extend_from_slice(&[0x00, 0xD6, (foff >> 8) as u8, (foff & 0xFF) as u8, chunk as u8]);
        apdu.extend_from_slice(&ndef_bytes[off..off + chunk]);
        if strip_sw_ok(transmit(api, h_card, proto, &apdu)).is_none() {
            return Err("Error escribiendo bloque Type 4 vía PC/SC".to_string());
        }
        off += chunk;
    }
    let nlen = ndef_bytes.len() as u16;
    if strip_sw_ok(transmit(
        api,
        h_card,
        proto,
        &[0x00, 0xD6, 0x00, 0x00, 0x02, (nlen >> 8) as u8, (nlen & 0xFF) as u8],
    ))
    .is_none()
    {
        return Err("Error sellando longitud NDEF Type 4".to_string());
    }
    if verify {
        let mut rb = Vec::with_capacity(ndef_bytes.len());
        let mut roff = 0usize;
        while roff < ndef_bytes.len() {
            let chunk = (ndef_bytes.len() - roff).min(120) as u8;
            let foff = (2 + roff) as u16;
            let Some(part) = strip_sw_ok(transmit(
                api,
                h_card,
                proto,
                &[0x00, 0xB0, (foff >> 8) as u8, (foff & 0xFF) as u8, chunk],
            )) else {
                return Err("Fallo en verificación Type 4 PC/SC".to_string());
            };
            if part.is_empty() {
                break;
            }
            rb.extend_from_slice(&part);
            roff += part.len();
        }
        if rb.get(..ndef_bytes.len()) != Some(ndef_bytes) {
            return Err("La verificación Type 4 PC/SC no coincide".to_string());
        }
    }
    Ok((
        ndef_bytes.len(),
        verify,
        if verify {
            format!("Escrito y verificado vía PC/SC ({} B Type 4)", ndef_bytes.len())
        } else {
            format!("Escrito vía PC/SC ({} B Type 4)", ndef_bytes.len())
        },
    ))
}
