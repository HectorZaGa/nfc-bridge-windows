//! Pestaña `Escribir` para Windows NFC Bridge Tools:
//! dos columnas paralelas al diseño de Sync con animaciones de desplazamiento horizontal:
//! - Columna izquierda: menú (`Añadir un registro`, `Más opciones`) -> catálogo buscable (26 tipos en 4 grupos) o acciones/perfiles/CSV/HCE.
//! - Panel derecho: cola `Registros a escribir` + barra de capacidad + toggle verificación + botón `Escribir`,
//!   formulario de edición del registro activo (con botón búsqueda en esquina superior derecha),
//!   selector searchable (redes, buscadores, pagos, vídeo, Play Store AAR, Wi-Fi Windows, BT Windows, archivo),
//!   gestor de perfiles guardados y guardado de perfil.

use super::super::brand_catalog_icons::lookup_brand_path;
use super::super::brand_svg::{paint_brand_path_icon, paint_currency_flag};
use super::super::icons::{cap_center_offset_y, glyph, paint_glyph, semibold};
use super::super::options::color_picker::{build_hue_bar_image, build_sv_panel_image};
use super::super::state::SharedUiCore;
use super::super::theme::{hsv_to_rgb, parse_hex_rgb, rgb_to_hsv, ThemePalette};
use super::super::widgets::toggle_switch;
use crate::ipc::{IpcCommand, RemoteAppEntry, RemoteContactEntry, RemoteFileEntry};
use crate::tools::{
    apps_cache::{decode_app_icon_rgba_for_size, load_cached_apps, save_cached_apps},
    catalog::{
        enumerate_windows_bluetooth_devices, enumerate_windows_wifi_profiles, meta_for_type,
        picker_symbol_for_type, pick_open_file, pick_save_file, preset_fallback_glyph,
        BluetoothDeviceInfo, CatalogPreset, WifiProfileInfo, CURRENCY_META,
        EDITABLE_RECORD_CATALOG, OPEN_PRINT_TAG_CATEGORIES, OPEN_PRINT_TAG_CERTS, PAYMENT_PRESETS,
        SEARCH_PRESETS, SOCIAL_PRESETS, VIDEO_PRESETS,
    },
    google_contacts::{
        connect_and_fetch_google_contacts, load_google_client_config, save_google_client_config,
        GoogleOAuthClientConfig,
    },
    ndef_encoder::{
        calculate_message_byte_size, encode_message_bytes, next_unique_id, parse_csv_to_batches,
        parsed_record_to_spec, resolve_play_store_package_id, spec_to_raw_record, summarize_spec,
        NdefRecordCategory, NdefRecordSpec, NdefRecordType, TagProfile,
    },
    ndef_parser::encode_hex_upper,
    profiles::{
        delete_profile, export_profiles_json, import_profiles_json, load_write_profiles,
        save_or_update_profile,
    },
};
use egui::{
    Align, Color32, ColorImage, CornerRadius, FontId, Id, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteLeftView {
    Root,
    AddRecord,
    MoreOptions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteRightView {
    Queue,
    RecordForm,
    Picker,
    CurrencyPicker,
    ColorPicker,
    FilamentTagsPicker,
    FilamentCertsPicker,
    WriteProgress,
    Profiles,
    SaveProfile,
}

pub enum AsyncWriteUpdate {
    PlayResolved(Option<String>),
    WifiLoaded(Vec<WifiProfileInfo>),
    BtLoaded(Vec<BluetoothDeviceInfo>),
    GoogleContactsLoaded(Result<Vec<RemoteContactEntry>, String>),
    PcscWriteDone(Result<(usize, bool, String), String>),
}

pub(crate) struct ToolsWriteState {
    pub records: Vec<NdefRecordSpec>,
    pub verify_after_write: bool,
    pub profiles: Vec<TagProfile>,

    pub left_view: WriteLeftView,
    pub left_prev: Option<WriteLeftView>,
    pub left_anim_t: f32,
    pub left_anim_dir: f32,
    pub left_anim_last_at: Option<Instant>,

    pub right_view: WriteRightView,
    pub right_prev: Option<WriteRightView>,
    pub right_anim_t: f32,
    pub right_anim_dir: f32,
    pub right_anim_last_at: Option<Instant>,

    pub add_search: String,

    pub form_editing_id: Option<String>,
    pub form_type: NdefRecordType,
    pub form_fields: BTreeMap<String, String>,
    pub form_raw_hex: String,

    pub picker_search: String,
    pub play_input: String,
    pub play_busy: bool,
    pub play_status: Option<String>,

    pub wifi_profiles: Vec<WifiProfileInfo>,
    pub wifi_loaded_once: bool,
    pub wifi_loading: bool,

    pub bt_devices: Vec<BluetoothDeviceInfo>,
    pub bt_loaded_once: bool,
    pub bt_loading: bool,

    pub phone_apps: Vec<RemoteAppEntry>,
    pub phone_apps_loading: bool,
    pub phone_apps_loaded: bool,
    pub phone_apps_req_at: Option<Instant>,
    pub app_link_mode: bool,
    pub app_icon_textures: HashMap<String, TextureHandle>,

    pub phone_files: Vec<RemoteFileEntry>,
    pub phone_files_scope: String,
    pub phone_files_loading: bool,
    pub phone_files_loaded: bool,
    pub phone_files_req_at: Option<Instant>,
    pub file_picker_show_phone: bool,

    // Contactos recuperados desde Android / Google Contacts: SOLO EN MEMORIA (nunca se guardan en disco).
    pub phone_contacts: Vec<RemoteContactEntry>,
    pub phone_contacts_loading: bool,
    pub phone_contacts_req_at: Option<Instant>,
    pub phone_contacts_perm_missing: bool,
    pub phone_sync_error: Option<String>,
    pub google_contacts: Vec<RemoteContactEntry>,
    pub google_contacts_loading: bool,
    pub google_contacts_error: Option<String>,
    pub google_setup_open: bool,
    pub google_client_id_input: String,
    pub google_client_secret_input: String,

    pub show_3d_advanced: bool,
    pub active_combo_key: Option<String>,
    pub filament_selected_items: BTreeSet<String>,
    pub filament_collapsed_cats: BTreeSet<String>,
    pub filament_tags_search: String,

    pub currency_search: String,

    pub color_picker_key: String,
    pub color_hsv_h: f32,
    pub color_hsv_s: f32,
    pub color_hsv_v: f32,
    pub color_hex_input: String,
    pub color_sv_tex: Option<(i32, TextureHandle)>,
    pub color_hue_tex: Option<TextureHandle>,

    pub profile_search: String,
    pub save_prof_name: String,
    pub save_prof_notes: String,

    pub csv_queue: Vec<Vec<NdefRecordSpec>>,
    pub csv_cursor: usize,

    pub hce_active: bool,
    pub hce_summary: String,

    pub waiting_for_tag: bool,
    pub write_busy: bool,
    pub last_sync_auto_uid: Option<String>,
    pub last_pcsc_probe_at: Option<Instant>,
    pub last_result: Option<(bool, String)>,

    pub async_updates: Arc<Mutex<Vec<AsyncWriteUpdate>>>,
}

impl Default for ToolsWriteState {
    fn default() -> Self {
        Self::new(false)
    }
}

impl ToolsWriteState {
    pub fn new(load_disk: bool) -> Self {
        let profiles = if load_disk {
            load_write_profiles()
        } else {
            Vec::new()
        };
        let cached_apps = if load_disk {
            load_cached_apps()
        } else {
            Vec::new()
        };
        let g_cfg = if load_disk {
            load_google_client_config()
        } else {
            GoogleOAuthClientConfig::default()
        };
        Self {
            records: Vec::new(),
            verify_after_write: true,
            profiles,
            left_view: WriteLeftView::Root,
            left_prev: None,
            left_anim_t: 1.0,
            left_anim_dir: 1.0,
            left_anim_last_at: None,
            right_view: WriteRightView::Queue,
            right_prev: None,
            right_anim_t: 1.0,
            right_anim_dir: 1.0,
            right_anim_last_at: None,
            add_search: String::new(),
            form_editing_id: None,
            form_type: NdefRecordType::Text,
            form_fields: BTreeMap::new(),
            form_raw_hex: String::new(),
            picker_search: String::new(),
            play_input: String::new(),
            play_busy: false,
            play_status: None,
            wifi_profiles: Vec::new(),
            wifi_loaded_once: false,
            wifi_loading: false,
            bt_devices: Vec::new(),
            bt_loaded_once: false,
            bt_loading: false,
            phone_apps_loaded: !cached_apps.is_empty(),
            phone_apps: cached_apps,
            phone_apps_loading: false,
            phone_apps_req_at: None,
            app_link_mode: false,
            app_icon_textures: HashMap::new(),
            phone_files: Vec::new(),
            phone_files_scope: "downloads".to_string(),
            phone_files_loading: false,
            phone_files_loaded: false,
            phone_files_req_at: None,
            file_picker_show_phone: false,
            phone_contacts: Vec::new(),
            phone_contacts_loading: false,
            phone_contacts_req_at: None,
            phone_contacts_perm_missing: false,
            phone_sync_error: None,
            google_contacts: Vec::new(),
            google_contacts_loading: false,
            google_contacts_error: None,
            google_setup_open: false,
            google_client_id_input: g_cfg.client_id,
            google_client_secret_input: g_cfg.client_secret,
            show_3d_advanced: false,
            active_combo_key: None,
            filament_selected_items: BTreeSet::new(),
            filament_collapsed_cats: BTreeSet::new(),
            filament_tags_search: String::new(),
            currency_search: String::new(),
            color_picker_key: String::new(),
            color_hsv_h: 24.0,
            color_hsv_s: 1.0,
            color_hsv_v: 1.0,
            color_hex_input: "FF8800".to_string(),
            color_sv_tex: None,
            color_hue_tex: None,
            profile_search: String::new(),
            save_prof_name: String::new(),
            save_prof_notes: String::new(),
            csv_queue: Vec::new(),
            csv_cursor: 0,
            hce_active: false,
            hce_summary: String::new(),
            waiting_for_tag: false,
            write_busy: false,
            last_sync_auto_uid: None,
            last_pcsc_probe_at: None,
            last_result: None,
            async_updates: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn nav_left(&mut self, next: WriteLeftView, dir: f32) {
        if self.left_view == next {
            return;
        }
        self.left_prev = Some(self.left_view);
        self.left_view = next;
        self.left_anim_dir = dir;
        self.left_anim_t = 0.0;
        self.left_anim_last_at = Some(Instant::now());
    }

    pub fn nav_right(&mut self, next: WriteRightView, dir: f32) {
        self.active_combo_key = None;
        if self.right_view == next {
            return;
        }
        self.right_prev = Some(self.right_view);
        self.right_view = next;
        self.right_anim_dir = dir;
        self.right_anim_t = 0.0;
        self.right_anim_last_at = Some(Instant::now());
    }

    pub fn open_new_record_form(&mut self, rtype: NdefRecordType) {
        let meta = meta_for_type(rtype);
        let mut fields = BTreeMap::new();
        for fd in meta.fields {
            if !fd.default_value.is_empty() {
                fields.insert(fd.key.to_string(), fd.default_value.to_string());
            }
        }
        self.form_editing_id = None;
        self.form_type = rtype;
        self.form_fields = fields;
        self.form_raw_hex.clear();
        self.picker_search.clear();
        self.play_input.clear();
        self.play_status = None;
        self.app_link_mode = false;
        self.show_3d_advanced = false;
        self.nav_right(WriteRightView::RecordForm, 1.0);
    }

    pub fn open_existing_record_form(&mut self, spec: &NdefRecordSpec) {
        self.form_editing_id = Some(spec.id.clone());
        self.form_type = spec.record_type;
        self.form_fields = spec.fields.clone();
        self.form_raw_hex = spec.raw_payload_hex.clone();
        self.picker_search.clear();
        self.play_input.clear();
        self.play_status = None;
        self.app_link_mode = false;
        self.show_3d_advanced = spec.record_type == NdefRecordType::Print3dFilament
            && PRINT3D_ADVANCED_KEYS
                .iter()
                .any(|k| self.form_fields.get(*k).is_some_and(|v| !v.trim().is_empty()));
        self.nav_right(WriteRightView::RecordForm, 1.0);
    }

    pub fn take_async_updates(&self) -> Vec<AsyncWriteUpdate> {
        let mut g = self
            .async_updates
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *g)
    }
}

fn step_anim(t: &mut f32, last_at: &mut Option<Instant>, ctx: &egui::Context) -> f32 {
    if *t < 1.0 {
        let now = Instant::now();
        let dt = last_at
            .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
            .unwrap_or(0.016)
            .clamp(0.001, 0.05);
        *last_at = Some(now);
        *t = (*t + dt / 0.21).min(1.0);
        if *t < 1.0 {
            ctx.request_repaint();
        } else {
            *last_at = None;
        }
    } else {
        *last_at = None;
    }
    let inv = 1.0 - *t;
    1.0 - inv * inv * inv
}

#[derive(Clone)]
struct WriteSnapshot {
    lang_is_es: bool,
    tools_sync_enabled: bool,
    driver_online: bool,
    connected: bool,
    paused: bool,
    read_only_mode: bool,
    device_name: Option<String>,
    live_tag_present: bool,
    live_tag_uid: Option<String>,
    pcsc_readers: Vec<String>,
    last_scan_capacity: Option<usize>,
    last_scan_has_records: bool,
}

#[derive(Clone)]
enum WriteAction {
    OpenAddRecord,
    OpenMoreOptions,
    BackLeftToRoot,
    StartNewRecord(NdefRecordType),
    EditRecord(usize),
    MoveRecord { idx: usize, delta: isize },
    DeleteRecord(usize),
    ClearRecords,
    SaveRecordForm,
    CancelRecordForm,
    OpenPicker,
    OpenCurrencyPicker,
    OpenColorPicker(&'static str),
    ApplyColorPicker,
    OpenFilamentTagsPicker,
    ApplyFilamentTags,
    OpenFilamentCertsPicker,
    ApplyFilamentCerts,
    ClearFilamentSelection,
    BackToRecordForm,
    ApplyPreset { field: &'static str, value: String, extra: Option<(&'static str, String)> },
    ApplyWifi(WifiProfileInfo),
    ApplyBt(BluetoothDeviceInfo),
    ApplyContact(RemoteContactEntry),
    RefreshWifi,
    RefreshBt,
    LookupPlayStore(String),
    SetAppLinkMode(bool),
    FetchPhoneApps,
    FetchPhoneContacts,
    ConnectGoogleContacts,
    ToggleGoogleSetup,
    PickFileForRecord,
    ToggleFilePhoneList(bool),
    SetFileScope(&'static str),
    FetchPhoneFiles,
    ApplyRemoteFile(String),
    ToggleVerify,
    TriggerWriteNow,
    CancelWait,
    DismissResult,
    EnableSync,
    ImportFromLastTag,
    OpenSaveProfile,
    CommitSaveProfile,
    OpenProfilesList,
    LoadProfile(usize),
    DeleteProfile(String),
    BackRightToQueue,
    ExportProfilesJson,
    ImportProfilesJson,
    ImportCsvBatches,
    CsvPrev,
    CsvNext,
    CsvLoadCurrent,
    CsvClear,
    ToggleHce,
    ClearFormFields,
}

const PRINT3D_ADVANCED_KEYS: &[&str] = &[
    "color2Hex",
    "color3Hex",
    "color4Hex",
    "ral",
    "preheatTemp",
    "chamberTemp",
    "dryingTemp",
    "dryingTime",
    "minNozzleDiameter",
    "tdHueForge",
    "shoreA",
    "shoreD",
    "measuredWeight",
    "emptySpoolWeight",
    "nominalLength",
    "measuredLength",
    "coreDiameter",
    "spoolWidth",
    "outerDiameter",
    "hubDiameter",
    "tags",
    "certifications",
    "abbreviation",
    "country",
    "gtin",
    "unitId",
    "productId",
    "materialId",
    "manufactureDate",
    "expirationDate",
];

pub(crate) fn render_tools_write_tab(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
) {
    let avail = ui.available_rect_before_wrap();
    if ui.ctx().input(|i| i.viewport().minimized == Some(true))
        || avail.width() < 200.0
        || avail.height() < 120.0
    {
        return;
    }
    let snap = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let lang = g.current_lang().to_string();
        let lang_is_es = g.i18n.resolve_lang_code(&lang) == "es";
        let last_scan_capacity = if g.live.tag_present {
            g.tools_read_history
                .first()
                .map(|s| s.max_ndef_bytes)
                .filter(|&m| m > 0)
        } else {
            None
        };
        let last_scan_has_records = g
            .tools_read_history
            .first()
            .is_some_and(|s| !s.ndef_records.is_empty());

        WriteSnapshot {
            lang_is_es,
            tools_sync_enabled: g.live.ui_settings.tools_sync_enabled,
            driver_online: g.live.driver_online,
            connected: g.live.connected,
            paused: g.live.paused,
            read_only_mode: g.live.snapshot.read_only_mode,
            device_name: g.live.device_name.clone(),
            live_tag_present: g.live.tag_present,
            live_tag_uid: g.live.tag_uid.clone(),
            pcsc_readers: g.pcsc.readers(),
            last_scan_capacity,
            last_scan_has_records,
        }
    };

    let ctx = ui.ctx().clone();
    let (left_ease, left_dir, left_cur, left_prev, right_ease, right_dir, right_cur, right_prev) = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &mut g.tools_write;
        let le = step_anim(&mut w.left_anim_t, &mut w.left_anim_last_at, &ctx);
        if w.left_anim_t >= 1.0 {
            w.left_prev = None;
        }
        let re = step_anim(&mut w.right_anim_t, &mut w.right_anim_last_at, &ctx);
        if w.right_anim_t >= 1.0 {
            w.right_prev = None;
        }
        (
            le,
            w.left_anim_dir,
            w.left_view,
            w.left_prev,
            re,
            w.right_anim_dir,
            w.right_view,
            w.right_prev,
        )
    };

    let avail = ui.available_rect_before_wrap();
    let col_gap = 12.0;
    let avail_w = avail.width().max(600.0);
    let left_w = ((avail_w - col_gap) * (1.16 / 2.20)).floor().clamp(310.0, 480.0);
    let right_w = (avail_w - left_w - col_gap).max(240.0);

    let left_rect = Rect::from_min_size(avail.min, Vec2::new(left_w, avail.height()));
    let right_rect = Rect::from_min_size(
        Pos2::new(avail.min.x + left_w + col_gap, avail.min.y),
        Vec2::new(right_w, avail.height()),
    );
    ui.allocate_rect(avail, Sense::hover());

    let mut action: Option<WriteAction> = None;

    // ── Columna Izquierda (slide horizontal) ───────────────────────────────
    if let Some(prev_v) = left_prev.filter(|_| left_ease < 0.999) {
        let exit_dx = -left_dir * left_w * left_ease;
        let exit_rect = left_rect.translate(Vec2::new(exit_dx, 0.0));
        let mut ignored = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(exit_rect), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(left_rect));
            ui.disable();
            render_left_view(core, ui, pal, &snap, prev_v, "prev", &mut ignored);
        });
    }
    let enter_l_dx = if left_prev.is_some() && left_ease < 0.999 {
        left_dir * left_w * (1.0 - left_ease)
    } else {
        0.0
    };
    let enter_l_rect = left_rect.translate(Vec2::new(enter_l_dx, 0.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(enter_l_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(left_rect));
        render_left_view(core, ui, pal, &snap, left_cur, "cur", &mut action);
    });

    // ── Panel Derecho (`surface_card` + slide horizontal interno) ─────────
    ui.painter().rect(
        right_rect,
        CornerRadius::same(12),
        pal.surface_card,
        Stroke::new(1.0, pal.outline),
        StrokeKind::Inside,
    );
    let right_inner = right_rect.shrink(14.0);

    if let Some(prev_r) = right_prev.filter(|_| right_ease < 0.999) {
        let exit_dx = -right_dir * right_inner.width() * right_ease;
        let exit_r = right_inner.translate(Vec2::new(exit_dx, 0.0));
        let mut ignored = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(exit_r), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(right_inner));
            ui.disable();
            render_right_view(core, ui, pal, &snap, prev_r, "prev", &mut ignored);
        });
    }
    let enter_r_dx = if right_prev.is_some() && right_ease < 0.999 {
        right_dir * right_inner.width() * (1.0 - right_ease)
    } else {
        0.0
    };
    let enter_r_rect = right_inner.translate(Vec2::new(enter_r_dx, 0.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(enter_r_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(right_inner));
        render_right_view(core, ui, pal, &snap, right_cur, "cur", &mut action);
    });

    if let Some(act) = action {
        handle_write_action(core, &snap, act, &ctx);
    }
}

fn render_left_view(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    view: WriteLeftView,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    match view {
        WriteLeftView::Root => render_left_root(core, ui, pal, snap, pass_tag, action),
        WriteLeftView::AddRecord => render_left_add_record(core, ui, pal, snap, pass_tag, action),
        WriteLeftView::MoreOptions => {
            render_left_more_options(core, ui, pal, snap, pass_tag, action)
        }
    }
}

fn render_left_root(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (
        add_title,
        add_sub,
        more_title,
        more_sub,
        wait_msg,
        cancel_lbl,
        no_reader_lbl,
        ro_warn_lbl,
        enable_sync_lbl,
        hce_stop_lbl,
        csv_info,
        hce_info,
        waiting,
        write_busy,
        last_res,
    ) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &g.tools_write;
        let csv = if !w.csv_queue.is_empty() {
            let cur = (w.csv_cursor + 1).min(w.csv_queue.len()).to_string();
            let tot = w.csv_queue.len().to_string();
            Some((
                g.t_vars("tools_write_csv_banner", &[("current", &cur), ("total", &tot)]),
                g.t("tools_write_csv_load").to_string(),
                w.csv_cursor,
                w.csv_queue.len(),
            ))
        } else {
            None
        };
        let hce = if w.hce_active {
            Some(g.t_vars("tools_write_hce_active", &[("summary", &w.hce_summary)]))
        } else {
            None
        };
        (
            g.t("tools_write_add_title").to_string(),
            g.t("tools_write_add_sub").to_string(),
            g.t("tools_write_more_title").to_string(),
            g.t("tools_write_more_sub").to_string(),
            g.t("tools_write_wait_banner").to_string(),
            g.t("tools_write_cancel").to_string(),
            g.t("tools_write_no_reader").to_string(),
            g.t("tools_write_readonly_warn").to_string(),
            g.t("tools_sync_enable_cta").to_string(),
            g.t("tools_write_hce_stop").to_string(),
            csv,
            hce,
            w.waiting_for_tag && w.right_view != WriteRightView::WriteProgress,
            w.write_busy && w.right_view != WriteRightView::WriteProgress,
            if w.right_view == WriteRightView::WriteProgress {
                None
            } else {
                w.last_result.clone()
            },
        )
    };

    if render_menu_hero_card(
        ui,
        pal,
        &add_title,
        &add_sub,
        glyph::ADD,
        true,
    ) {
        *action = Some(WriteAction::OpenAddRecord);
    }

    ui.add_space(10.0);

    if render_menu_hero_card(
        ui,
        pal,
        &more_title,
        &more_sub,
        glyph::BUILD,
        false,
    ) {
        *action = Some(WriteAction::OpenMoreOptions);
    }

    ui.add_space(12.0);

    // Barra compacta del lector destino activo (Sync / PC/SC / sin lector)
    let sync_ready = snap.tools_sync_enabled && snap.driver_online && snap.connected && !snap.paused;
    let (status_txt, status_col) = if sync_ready && snap.live_tag_present {
        let dev = snap.device_name.as_deref().unwrap_or("Android");
        let uid = snap.live_tag_uid.as_deref().unwrap_or("-");
        (format!("Sync: {dev} • {uid}"), pal.led_green)
    } else if sync_ready {
        let dev = snap.device_name.as_deref().unwrap_or("Android");
        (format!("Sync: {dev}"), pal.accent)
    } else if let Some(first_reader) = snap.pcsc_readers.first() {
        (format!("PC/SC: {first_reader}"), pal.accent)
    } else {
        (no_reader_lbl, pal.on_surface_muted)
    };

    let bar_w = ui.available_width();
    let (bar_r, _) = ui.allocate_exact_size(Vec2::new(bar_w, 34.0), Sense::hover());
    ui.painter().rect(
        bar_r,
        CornerRadius::same(8),
        pal.surface_card,
        Stroke::new(1.0, pal.outline),
        StrokeKind::Inside,
    );
    ui.painter()
        .circle_filled(Pos2::new(bar_r.min.x + 14.0, bar_r.center().y), 4.0, status_col);

    let show_enable_sync = !snap.tools_sync_enabled && snap.pcsc_readers.is_empty();
    let right_reserve = if show_enable_sync { 114.0 } else { 12.0 };
    let max_text_w = (bar_r.width() - 28.0 - right_reserve).max(60.0);
    let mut text_gal = ui.painter().layout_no_wrap(
        status_txt.clone(),
        FontId::proportional(11.8),
        pal.on_surface_muted,
    );
    if text_gal.size().x > max_text_w {
        let approx = ((max_text_w / text_gal.size().x) * status_txt.chars().count() as f32)
            .floor()
            .max(8.0) as usize;
        let clipped: String = status_txt
            .chars()
            .take(approx.saturating_sub(1))
            .chain(std::iter::once('…'))
            .collect();
        text_gal = ui.painter().layout_no_wrap(
            clipped,
            FontId::proportional(11.8),
            pal.on_surface_muted,
        );
    }
    let dy = cap_center_offset_y(ui.painter(), &FontId::proportional(11.8));
    ui.painter().galley(
        Pos2::new(bar_r.min.x + 25.0, bar_r.center().y - dy),
        text_gal,
        pal.on_surface_muted,
    );

    if show_enable_sync {
        let b_font = semibold(11.0);
        let b_gal = ui
            .painter()
            .layout_no_wrap(enable_sync_lbl.clone(), b_font.clone(), pal.accent_on_soft);
        let bw = b_gal.size().x + 16.0;
        let br = Rect::from_min_size(
            Pos2::new(bar_r.max.x - bw - 6.0, bar_r.center().y - 11.0),
            Vec2::new(bw, 22.0),
        );
        let bresp = ui.interact(
            br,
            ui.make_persistent_id(("nb_write_sync_pill", pass_tag)),
            Sense::click(),
        );
        ui.painter().rect(
            br,
            CornerRadius::same(6),
            pal.accent_soft,
            Stroke::new(1.0, pal.accent_border),
            StrokeKind::Inside,
        );
        let bdy = cap_center_offset_y(ui.painter(), &b_font);
        ui.painter().galley(
            Pos2::new(br.center().x - b_gal.size().x * 0.5, br.center().y - bdy),
            b_gal,
            pal.accent_on_soft,
        );
        if bresp.clicked() {
            *action = Some(WriteAction::EnableSync);
        }
    }

    if snap.read_only_mode && sync_ready {
        ui.add_space(8.0);
        paint_notice_card(
            ui,
            pal.amber_soft,
            pal.amber_pause,
            pal.on_amber_soft,
            glyph::WARNING,
            &ro_warn_lbl,
            None,
        );
    }

    if let Some((title, load_lbl, cursor, total)) = csv_info {
        ui.add_space(8.0);
        let r_w = ui.available_width();
        let (cr, _) = ui.allocate_exact_size(Vec2::new(r_w, 56.0), Sense::hover());
        ui.painter().rect(
            cr,
            CornerRadius::same(9),
            pal.surface_card,
            Stroke::new(1.0, pal.accent_border),
            StrokeKind::Inside,
        );
        ui.painter().text(
            Pos2::new(cr.min.x + 12.0, cr.min.y + 10.0),
            egui::Align2::LEFT_TOP,
            title,
            semibold(12.0),
            pal.on_surface,
        );
        let mut bx = cr.min.x + 12.0;
        let by = cr.max.y - 28.0;
        if paint_small_btn(
            ui,
            pal,
            Pos2::new(bx, by),
            ui.make_persistent_id(("nb_csv_load", pass_tag)),
            &load_lbl,
            true,
        )
        .is_some()
        {
            *action = Some(WriteAction::CsvLoadCurrent);
        }
        bx += 92.0;
        if cursor > 0 {
            let r_prev = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(24.0, 22.0));
            let resp = ui.interact(
                r_prev,
                ui.make_persistent_id(("nb_csv_prev", pass_tag)),
                Sense::click(),
            );
            ui.painter().rect(
                r_prev,
                CornerRadius::same(6),
                if resp.hovered() { pal.surface_elevated } else { pal.surface },
                Stroke::new(1.0, pal.outline),
                StrokeKind::Inside,
            );
            paint_glyph(ui.painter(), r_prev.center(), glyph::ARROW_BACK, 13.0, pal.on_surface);
            if resp.clicked() {
                *action = Some(WriteAction::CsvPrev);
            }
            bx += 28.0;
        }
        if cursor + 1 < total {
            let r_next = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(24.0, 22.0));
            let resp = ui.interact(
                r_next,
                ui.make_persistent_id(("nb_csv_next", pass_tag)),
                Sense::click(),
            );
            ui.painter().rect(
                r_next,
                CornerRadius::same(6),
                if resp.hovered() { pal.surface_elevated } else { pal.surface },
                Stroke::new(1.0, pal.outline),
                StrokeKind::Inside,
            );
            paint_glyph(ui.painter(), r_next.center(), glyph::CHEVRON_RIGHT, 14.0, pal.on_surface);
            if resp.clicked() {
                *action = Some(WriteAction::CsvNext);
            }
        }
        let close_r = Rect::from_min_size(Pos2::new(cr.max.x - 28.0, by), Vec2::new(22.0, 22.0));
        let c_resp = ui.interact(close_r, ui.make_persistent_id(("nb_csv_close", pass_tag)), Sense::click());
        paint_glyph(
            ui.painter(),
            close_r.center(),
            glyph::CLOSE,
            13.0,
            if c_resp.hovered() { pal.red_disconnect } else { pal.on_surface_muted },
        );
        if c_resp.clicked() {
            *action = Some(WriteAction::CsvClear);
        }
    }

    if let Some(hce_txt) = hce_info {
        ui.add_space(8.0);
        let hce_btn_id = ui.make_persistent_id(("nb_hce_stop_btn", pass_tag));
        if paint_notice_card(
            ui,
            pal.accent_soft,
            pal.accent_border,
            pal.accent_on_soft,
            glyph::CONTACTLESS,
            &hce_txt,
            Some((&hce_stop_lbl, hce_btn_id)),
        ) {
            *action = Some(WriteAction::ToggleHce);
        }
    }

    if waiting || write_busy {
        ui.add_space(8.0);
        let msg = if write_busy {
            if snap.lang_is_es {
                "Escribiendo etiqueta NFC..."
            } else {
                "Writing NFC tag..."
            }
        } else {
            wait_msg.as_str()
        };
        let cancel_id = ui.make_persistent_id(("nb_wait_cancel_btn", pass_tag));
        if paint_notice_card(
            ui,
            pal.accent_card_bg,
            pal.accent_border,
            pal.accent_on_soft,
            glyph::NFC,
            msg,
            if waiting && !write_busy {
                Some((&cancel_lbl, cancel_id))
            } else {
                None
            },
        ) {
            *action = Some(WriteAction::CancelWait);
        }
    } else if let Some((ok, ref msg)) = last_res {
        ui.add_space(8.0);
        let (bg, brd, fg, ic) = if ok {
            (
                Color32::from_rgba_unmultiplied(pal.led_green.r(), pal.led_green.g(), pal.led_green.b(), 26),
                Color32::from_rgba_unmultiplied(pal.led_green.r(), pal.led_green.g(), pal.led_green.b(), 110),
                pal.led_green,
                glyph::TASK_ALT,
            )
        } else {
            (pal.red_soft, pal.red_border, pal.red_disconnect, glyph::ERROR)
        };
        let ok_id = ui.make_persistent_id(("nb_res_dismiss", pass_tag));
        if paint_notice_card(
            ui,
            bg,
            brd,
            fg,
            ic,
            msg,
            Some(("OK", ok_id)),
        ) {
            *action = Some(WriteAction::DismissResult);
        }
    }
}

fn render_menu_hero_card(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    title: &str,
    subtitle: &str,
    icon_ch: char,
    primary_tint: bool,
) -> bool {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 66.0), Sense::click());
    let bg = if resp.hovered() {
        pal.surface_elevated
    } else {
        pal.surface_card
    };
    let border = if resp.hovered() {
        pal.accent_border
    } else {
        pal.outline
    };
    ui.painter().rect(
        r,
        CornerRadius::same(12),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    let c = Pos2::new(r.min.x + 32.0, r.center().y);
    let badge_bg = if primary_tint {
        pal.accent
    } else {
        pal.surface_elevated
    };
    let badge_fg = if primary_tint {
        pal.on_accent
    } else {
        pal.on_surface_elevated
    };
    ui.painter().circle_filled(c, 19.0, badge_bg);
    if !primary_tint {
        ui.painter()
            .circle_stroke(c, 19.0, Stroke::new(1.0, pal.outline));
    }
    paint_glyph(ui.painter(), c, icon_ch, 18.0, badge_fg);

    let tx = r.min.x + 62.0;
    let t_font = semibold(14.0);
    let s_font = FontId::proportional(11.8);
    let t_gal = ui.painter().layout_no_wrap(title.to_string(), t_font, pal.on_surface);
    let s_gal = ui.painter().layout_no_wrap(subtitle.to_string(), s_font, pal.on_surface_muted);
    let total_h = t_gal.size().y + 2.0 + s_gal.size().y;
    let top_y = r.center().y - total_h * 0.5;
    ui.painter().galley(Pos2::new(tx, top_y), t_gal, pal.on_surface);
    ui.painter()
        .galley(Pos2::new(tx, top_y + 20.0), s_gal, pal.on_surface_muted);

    paint_glyph(
        ui.painter(),
        Pos2::new(r.max.x - 18.0, r.center().y),
        glyph::CHEVRON_RIGHT,
        18.0,
        if resp.hovered() { pal.on_surface } else { pal.on_surface_muted },
    );

    resp.clicked()
}

fn render_left_add_record(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (title, search_ph, cat_labels) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        (
            g.t("tools_write_add_title").to_string(),
            g.t("tools_write_search_records").to_string(),
            [
                g.t("tools_write_cat_basics").to_string(),
                g.t("tools_write_cat_comm").to_string(),
                g.t("tools_write_cat_geo").to_string(),
                g.t("tools_write_cat_tech").to_string(),
            ],
        )
    };

    let add_back_id = ui.make_persistent_id(("nb_w_add_back", pass_tag));
    if render_nav_header(ui, pal, &title, add_back_id, None) {
        *action = Some(WriteAction::BackLeftToRoot);
    }

    ui.add_space(8.0);
    let add_search_id = ui.make_persistent_id(("nb_w_add_search", pass_tag));
    let mut query = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let q = &mut g.tools_write.add_search;
        render_search_box(ui, pal, q, &search_ph, add_search_id);
        q.clone()
    };
    query = query.trim().to_ascii_lowercase();

    ui.add_space(8.0);
    let cats = [
        (NdefRecordCategory::BasicsWeb, &cat_labels[0]),
        (NdefRecordCategory::Communication, &cat_labels[1]),
        (NdefRecordCategory::Geolocation, &cat_labels[2]),
        (NdefRecordCategory::ConnectivityTech, &cat_labels[3]),
    ];

    ScrollArea::vertical()
        .id_salt(("nb_w_add_scroll", pass_tag))
        .max_height(ui.available_height().max(80.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut any_match = false;
            for (cat, label) in cats {
                let items: Vec<_> = EDITABLE_RECORD_CATALOG
                    .iter()
                    .filter(|m| m.category == cat)
                    .filter(|m| {
                        query.is_empty()
                            || m.title(snap.lang_is_es).to_ascii_lowercase().contains(&query)
                            || m.desc(snap.lang_is_es).to_ascii_lowercase().contains(&query)
                    })
                    .collect();
                if items.is_empty() {
                    continue;
                }
                any_match = true;
                ui.add_space(4.0);
                ui.label(
                    RichText::new(label)
                        .font(semibold(11.5))
                        .color(pal.accent_on_soft),
                );
                ui.add_space(4.0);
                for meta in items {
                    let row_w = ui.available_width();
                    let (r, resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, 48.0), Sense::click());
                    ui.painter().rect(
                        r,
                        CornerRadius::same(9),
                        if resp.hovered() {
                            pal.surface_elevated
                        } else {
                            pal.surface_card
                        },
                        Stroke::new(
                            1.0,
                            if resp.hovered() {
                                pal.accent_border
                            } else {
                                pal.outline
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    let ic_center = Pos2::new(r.min.x + 22.0, r.center().y);
                    ui.painter().circle_filled(ic_center, 14.0, pal.accent_soft);
                    paint_glyph(
                        ui.painter(),
                        ic_center,
                        meta.symbol,
                        15.0,
                        pal.accent_on_soft,
                    );
                    let max_tw = (r.width() - 78.0).max(60.0);
                    ui.painter().text(
                        Pos2::new(r.min.x + 44.0, r.min.y + 8.0),
                        egui::Align2::LEFT_TOP,
                        meta.title(snap.lang_is_es),
                        semibold(12.5),
                        pal.on_surface,
                    );
                    let desc_s = ellipsize(meta.desc(snap.lang_is_es), max_tw, 10.8);
                    ui.painter().text(
                        Pos2::new(r.min.x + 44.0, r.min.y + 25.0),
                        egui::Align2::LEFT_TOP,
                        desc_s,
                        FontId::proportional(10.8),
                        pal.on_surface_muted,
                    );
                    paint_glyph(
                        ui.painter(),
                        Pos2::new(r.max.x - 16.0, r.center().y),
                        glyph::CHEVRON_RIGHT,
                        15.0,
                        if resp.hovered() {
                            pal.on_surface
                        } else {
                            pal.on_surface_muted
                        },
                    );
                    if resp.clicked() {
                        *action = Some(WriteAction::StartNewRecord(meta.record_type));
                    }
                    ui.add_space(5.0);
                }
            }
            if !any_match {
                let no_res = {
                    let g = core.lock().unwrap_or_else(|e| e.into_inner());
                    g.t("tools_write_no_results").to_string()
                };
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(no_res).size(12.0).color(pal.on_surface_muted));
                });
            }
        });
}

fn render_left_more_options(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (
        title,
        sec_quick,
        sec_prof,
        sec_batch,
        lbl_clear,
        lbl_import_last,
        lbl_save_prof,
        lbl_saved_prof,
        lbl_export_json,
        lbl_import_json,
        lbl_import_csv,
        lbl_hce,
        has_records,
        hce_active,
    ) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &g.tools_write;
        let cnt = w.profiles.len().to_string();
        (
            g.t("tools_write_more_title").to_string(),
            g.t("tools_write_opt_quick").to_string(),
            g.t("tools_write_opt_profiles").to_string(),
            g.t("tools_write_opt_batch_hce").to_string(),
            g.t("tools_write_clear_list").to_string(),
            g.t("tools_write_import_last").to_string(),
            g.t("tools_write_save_profile").to_string(),
            g.t_vars("tools_write_saved_profiles", &[("count", &cnt)]),
            g.t("tools_write_export_json").to_string(),
            g.t("tools_write_import_json").to_string(),
            g.t("tools_write_import_csv").to_string(),
            if w.hce_active {
                g.t("tools_write_hce_stop").to_string()
            } else {
                g.t("tools_write_hce_emulate").to_string()
            },
            !w.records.is_empty(),
            w.hce_active,
        )
    };

    let more_back_id = ui.make_persistent_id(("nb_w_more_back", pass_tag));
    if render_nav_header(ui, pal, &title, more_back_id, None) {
        *action = Some(WriteAction::BackLeftToRoot);
    }

    ui.add_space(8.0);
    let sync_connected = snap.tools_sync_enabled && snap.driver_online && snap.connected;

    ScrollArea::vertical()
        .id_salt(("nb_w_more_scroll", pass_tag))
        .max_height(ui.available_height().max(80.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(
                RichText::new(sec_quick)
                    .font(semibold(11.5))
                    .color(pal.accent_on_soft),
            );
            ui.add_space(4.0);
            if render_option_row(ui, pal, glyph::INK_ERASER, &lbl_clear, has_records, false) {
                *action = Some(WriteAction::ClearRecords);
            }
            ui.add_space(5.0);
            if render_option_row(
                ui,
                pal,
                glyph::NFC,
                &lbl_import_last,
                snap.last_scan_has_records,
                false,
            ) {
                *action = Some(WriteAction::ImportFromLastTag);
            }

            ui.add_space(10.0);
            ui.label(
                RichText::new(sec_prof)
                    .font(semibold(11.5))
                    .color(pal.accent_on_soft),
            );
            ui.add_space(4.0);
            if render_option_row(ui, pal, glyph::BOOKMARK_ADD, &lbl_save_prof, has_records, false) {
                *action = Some(WriteAction::OpenSaveProfile);
            }
            ui.add_space(5.0);
            if render_option_row(ui, pal, glyph::BOOKMARKS, &lbl_saved_prof, true, false) {
                *action = Some(WriteAction::OpenProfilesList);
            }
            ui.add_space(5.0);
            if render_option_row(ui, pal, glyph::FILE_EXPORT, &lbl_export_json, true, false) {
                *action = Some(WriteAction::ExportProfilesJson);
            }
            ui.add_space(5.0);
            if render_option_row(ui, pal, glyph::DOWNLOAD, &lbl_import_json, true, false) {
                *action = Some(WriteAction::ImportProfilesJson);
            }

            ui.add_space(10.0);
            ui.label(
                RichText::new(sec_batch)
                    .font(semibold(11.5))
                    .color(pal.accent_on_soft),
            );
            ui.add_space(4.0);
            if render_option_row(ui, pal, glyph::TABLE_CHART, &lbl_import_csv, true, false) {
                *action = Some(WriteAction::ImportCsvBatches);
            }
            ui.add_space(5.0);
            if render_option_row(
                ui,
                pal,
                glyph::CONTACTLESS,
                &lbl_hce,
                sync_connected && (has_records || hce_active),
                hce_active,
            ) {
                *action = Some(WriteAction::ToggleHce);
            }
        });
}

fn render_option_row(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    icon_ch: char,
    label: &str,
    enabled: bool,
    active_tint: bool,
) -> bool {
    let w = ui.available_width();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 40.0), sense);
    let bg = if active_tint {
        pal.accent_soft
    } else if enabled && resp.hovered() {
        pal.surface_elevated
    } else {
        pal.surface_card
    };
    let border = if active_tint || (enabled && resp.hovered()) {
        pal.accent_border
    } else {
        pal.outline
    };
    ui.painter().rect(
        r,
        CornerRadius::same(8),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let fg = if !enabled {
        pal.on_surface_muted.linear_multiply(0.55)
    } else if active_tint {
        pal.accent_on_soft
    } else {
        pal.on_surface
    };
    paint_glyph(
        ui.painter(),
        Pos2::new(r.min.x + 18.0, r.center().y),
        icon_ch,
        16.0,
        if active_tint || enabled {
            pal.accent_on_soft
        } else {
            fg
        },
    );
    let font = semibold(12.2);
    let gal = ui.painter().layout_no_wrap(label.to_string(), font.clone(), fg);
    let dy = cap_center_offset_y(ui.painter(), &font);
    ui.painter()
        .galley(Pos2::new(r.min.x + 38.0, r.center().y - dy), gal, fg);
    paint_glyph(
        ui.painter(),
        Pos2::new(r.max.x - 16.0, r.center().y),
        glyph::CHEVRON_RIGHT,
        15.0,
        if enabled { pal.on_surface_muted } else { fg },
    );
    enabled && resp.clicked()
}

fn render_right_view(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    view: WriteRightView,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    match view {
        WriteRightView::Queue => render_right_queue(core, ui, pal, snap, pass_tag, action),
        WriteRightView::RecordForm => render_right_form(core, ui, pal, snap, pass_tag, action),
        WriteRightView::Picker => render_right_picker(core, ui, pal, snap, pass_tag, action),
        WriteRightView::CurrencyPicker => {
            render_right_currency_picker(core, ui, pal, snap, pass_tag, action)
        }
        WriteRightView::ColorPicker => {
            render_right_color_picker(core, ui, pal, snap, pass_tag, action)
        }
        WriteRightView::FilamentTagsPicker => {
            render_right_filament_tags_picker(core, ui, pal, snap, pass_tag, action)
        }
        WriteRightView::FilamentCertsPicker => {
            render_right_filament_certs_picker(core, ui, pal, snap, pass_tag, action)
        }
        WriteRightView::WriteProgress => {
            render_right_write_progress(core, ui, pal, snap, pass_tag, action)
        }
        WriteRightView::Profiles => render_right_profiles(core, ui, pal, snap, pass_tag, action),
        WriteRightView::SaveProfile => {
            render_right_save_profile(core, ui, pal, snap, pass_tag, action)
        }
    }
}

fn render_right_queue(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (
        title,
        empty_msg,
        cap_lbl,
        verify_lbl,
        records,
        verify,
        used_bytes,
        write_lbl,
        write_busy,
        waiting,
    ) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &g.tools_write;
        let cnt = w.records.len().to_string();
        let bytes = calculate_message_byte_size(&w.records);
        let b_str = bytes.to_string();
        (
            g.t_vars("tools_write_queue_title", &[("count", &cnt)]),
            g.t("tools_write_queue_empty").to_string(),
            g.t("tools_write_capacity_label").to_string(),
            g.t("tools_write_verify_label").to_string(),
            w.records.clone(),
            w.verify_after_write,
            bytes,
            g.t_vars("tools_write_btn", &[("bytes", &b_str)]),
            w.write_busy,
            w.waiting_for_tag,
        )
    };

    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(semibold(15.5)).color(pal.on_surface));
        if !records.is_empty() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (dr, dresp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                if dresp.hovered() {
                    ui.painter().rect_filled(dr, CornerRadius::same(6), pal.red_soft);
                }
                paint_glyph(
                    ui.painter(),
                    dr.center(),
                    glyph::DELETE_SWEEP,
                    15.0,
                    if dresp.hovered() {
                        pal.red_disconnect
                    } else {
                        pal.on_surface_muted
                    },
                );
                if dresp.clicked() {
                    *action = Some(WriteAction::ClearRecords);
                }
            });
        }
    });

    ui.add_space(10.0);
    let avail_rect = ui.available_rect_before_wrap();
    let footer_h = 114.0;
    let footer_min_y = (avail_rect.max.y - footer_h).max(avail_rect.min.y + 72.0);
    let body_rect = Rect::from_min_max(
        avail_rect.min,
        Pos2::new(avail_rect.max.x, (footer_min_y - 6.0).max(avail_rect.min.y + 40.0)),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new(avail_rect.min.x, footer_min_y),
        avail_rect.max,
    );
    ui.allocate_rect(avail_rect, Sense::hover());

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        let scroll_h = body_rect.height().max(40.0);
        ScrollArea::vertical()
            .id_salt(("nb_w_queue_scroll", pass_tag))
            .max_height(scroll_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if records.is_empty() {
                    let ew = ui.available_width();
                    let (er, _) = ui.allocate_exact_size(Vec2::new(ew, scroll_h.min(180.0)), Sense::hover());
                    ui.painter().rect(
                        er,
                        CornerRadius::same(10),
                        pal.surface_elevated,
                        Stroke::new(1.0, pal.outline),
                        StrokeKind::Inside,
                    );
                    paint_glyph(
                        ui.painter(),
                        Pos2::new(er.center().x, er.center().y - 16.0),
                        glyph::EDIT,
                        24.0,
                        pal.on_surface_muted,
                    );
                    let gal = ui.painter().layout(
                        empty_msg,
                        FontId::proportional(11.8),
                        pal.on_surface_muted,
                        (ew - 36.0).max(120.0),
                    );
                    ui.painter().galley(
                        Pos2::new(er.center().x - gal.size().x * 0.5, er.center().y + 6.0),
                        gal,
                        pal.on_surface_muted,
                    );
                } else {
                    let len = records.len();
                    for (idx, spec) in records.iter().enumerate() {
                        let meta = meta_for_type(spec.record_type);
                        let raw_len = spec_to_raw_record(spec).serialized_length();
                        let summary = summarize_spec(spec);
                        let rw = ui.available_width();
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(rw, 52.0), Sense::click());
                        let body_hovered = resp.hovered();
                        ui.painter().rect(
                            r,
                            CornerRadius::same(9),
                            if body_hovered {
                                pal.surface_elevated
                            } else {
                                pal.surface
                            },
                            Stroke::new(
                                1.0,
                                if body_hovered { pal.accent_border } else { pal.outline },
                            ),
                            StrokeKind::Inside,
                        );

                        let ic_pos = Pos2::new(r.min.x + 20.0, r.center().y);
                        ui.painter().circle_filled(ic_pos, 13.0, pal.accent_soft);
                        paint_glyph(ui.painter(), ic_pos, meta.symbol, 14.0, pal.accent_on_soft);

                        let actions_w = 68.0;
                        let text_max_w = (r.width() - 44.0 - actions_w).max(60.0);
                        let title_txt = meta.title(snap.lang_is_es);
                        let sz_txt = format!(" \u{2022} {raw_len} B");
                        let sz_font = FontId::proportional(11.0);
                        let sz_gal = ui.painter().layout_no_wrap(sz_txt, sz_font.clone(), pal.on_surface_muted);
                        let title_font = semibold(12.2);
                        let title_max_w = (text_max_w - sz_gal.size().x - 2.0).max(40.0);
                        let title_gal = ui.painter().layout_no_wrap(
                            ellipsize(title_txt, title_max_w, 12.2),
                            title_font.clone(),
                            pal.on_surface,
                        );
                        let sz_x = r.min.x + 40.0 + title_gal.size().x;
                        let title_dy = cap_center_offset_y(ui.painter(), &title_font);
                        let sz_dy = cap_center_offset_y(ui.painter(), &sz_font);
                        let row1_y = r.min.y + 15.0;
                        ui.painter().galley(
                            Pos2::new(r.min.x + 40.0, row1_y - title_dy),
                            title_gal,
                            pal.on_surface,
                        );
                        ui.painter().galley(
                            Pos2::new(sz_x, row1_y - sz_dy),
                            sz_gal,
                            pal.on_surface_muted,
                        );
                        ui.painter().text(
                            Pos2::new(r.min.x + 40.0, r.min.y + 28.0),
                            egui::Align2::LEFT_TOP,
                            ellipsize(&summary, text_max_w, 11.2),
                            FontId::proportional(11.2),
                            pal.on_surface_muted,
                        );

                        let mut x = r.max.x - 8.0;
                        let del_r = Rect::from_min_size(Pos2::new(x - 22.0, r.center().y - 11.0), Vec2::splat(22.0));
                        let del_resp = ui.interact(del_r, ui.make_persistent_id(("nb_wq_del", idx, pass_tag)), Sense::click());
                        paint_glyph(
                            ui.painter(),
                            del_r.center(),
                            glyph::DELETE,
                            14.0,
                            if del_resp.hovered() { pal.red_disconnect } else { pal.on_surface_muted },
                        );
                        if del_resp.clicked() {
                            *action = Some(WriteAction::DeleteRecord(idx));
                        }
                        x -= 24.0;

                        if idx + 1 < len {
                            let dn_r = Rect::from_min_size(Pos2::new(x - 20.0, r.center().y - 10.0), Vec2::splat(20.0));
                            let dn_resp = ui.interact(dn_r, ui.make_persistent_id(("nb_wq_dn", idx, pass_tag)), Sense::click());
                            paint_glyph(
                                ui.painter(),
                                dn_r.center(),
                                glyph::KEYBOARD_ARROW_DOWN,
                                15.0,
                                if dn_resp.hovered() { pal.on_surface } else { pal.on_surface_muted },
                            );
                            if dn_resp.clicked() {
                                *action = Some(WriteAction::MoveRecord { idx, delta: 1 });
                            }
                        }
                        x -= 20.0;

                        if idx > 0 {
                            let up_r = Rect::from_min_size(Pos2::new(x - 20.0, r.center().y - 10.0), Vec2::splat(20.0));
                            let up_resp = ui.interact(up_r, ui.make_persistent_id(("nb_wq_up", idx, pass_tag)), Sense::click());
                            paint_glyph(
                                ui.painter(),
                                up_r.center(),
                                glyph::KEYBOARD_ARROW_UP,
                                15.0,
                                if up_resp.hovered() { pal.on_surface } else { pal.on_surface_muted },
                            );
                            if up_resp.clicked() {
                                *action = Some(WriteAction::MoveRecord { idx, delta: -1 });
                            }
                        }

                        if resp.clicked() && !del_resp.clicked() {
                            *action = Some(WriteAction::EditRecord(idx));
                        }
                        ui.add_space(6.0);
                    }
                }
            });
    });

    // ── Footer fijo anclado al fondo exacto (cero recorte inferior) ───────
    ui.scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(footer_rect));
        ui.spacing_mut().item_spacing.y = 0.0;

        let sep_w = ui.available_width();
        let (sep_r, _) = ui.allocate_exact_size(Vec2::new(sep_w, 1.0), Sense::hover());
        ui.painter().line_segment(
            [sep_r.left_center(), sep_r.right_center()],
            Stroke::new(1.0, pal.outline),
        );
        ui.add_space(7.0);

        let cap_max = snap.last_scan_capacity.unwrap_or(504);
        let ratio = (used_bytes as f32 / cap_max.max(1) as f32).clamp(0.0, 1.0);
        let bar_col = if used_bytes > cap_max {
            pal.red_disconnect
        } else if ratio >= 0.8 {
            pal.amber_pause
        } else {
            pal.accent
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(cap_lbl).size(11.5).color(pal.on_surface_muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{used_bytes} / {cap_max} bytes"))
                        .font(semibold(11.5))
                        .color(if used_bytes > cap_max {
                            pal.red_disconnect
                        } else {
                            pal.on_surface
                        }),
                );
            });
        });
        ui.add_space(5.0);
        let prog_w = ui.available_width();
        let (prog_r, _) = ui.allocate_exact_size(Vec2::new(prog_w, 5.0), Sense::hover());
        ui.painter().rect_filled(prog_r, CornerRadius::same(3), pal.surface_elevated);
        if used_bytes > 0 {
            let fill_w = (prog_w * ratio).max(6.0);
            ui.painter().rect_filled(
                Rect::from_min_size(prog_r.min, Vec2::new(fill_w, 5.0)),
                CornerRadius::same(3),
                bar_col,
            );
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(verify_lbl.clone())
                    .size(11.8)
                    .color(pal.on_surface_muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle_switch(ui, pal, verify, &verify_lbl) {
                    *action = Some(WriteAction::ToggleVerify);
                }
            });
        });

        ui.add_space(8.0);
        let can_write = !records.is_empty() && !snap.read_only_mode && !write_busy;
        let btn_w = ui.available_width();
        let sense = if can_write { Sense::click() } else { Sense::hover() };
        let (br, bresp) = ui.allocate_exact_size(Vec2::new(btn_w, 34.0), sense);
        let btn_bg = if !can_write {
            pal.surface_elevated
        } else if bresp.hovered() {
            Color32::from_rgb(
                pal.accent.r().saturating_add(14),
                pal.accent.g().saturating_add(14),
                pal.accent.b().saturating_add(14),
            )
        } else {
            pal.accent
        };
        let btn_fg = if can_write {
            pal.on_accent
        } else {
            pal.on_surface_muted
        };
        ui.painter().rect(
            br,
            CornerRadius::same(9),
            btn_bg,
            Stroke::new(1.0, if can_write { pal.accent } else { pal.outline }),
            StrokeKind::Inside,
        );
        let b_font = semibold(12.6);
        let b_text = if waiting {
            if snap.lang_is_es { "Esperando etiqueta...".to_string() } else { "Waiting for tag...".to_string() }
        } else {
            write_lbl
        };
        let b_gal = ui.painter().layout_no_wrap(b_text, b_font.clone(), btn_fg);
        let ic_w = 15.0;
        let gap = 7.0;
        let tot = ic_w + gap + b_gal.size().x;
        let sx = br.center().x - tot * 0.5;
        paint_glyph(ui.painter(), Pos2::new(sx + ic_w * 0.5, br.center().y), glyph::NFC, ic_w, btn_fg);
        let bdy = cap_center_offset_y(ui.painter(), &b_font);
        ui.painter().galley(
            Pos2::new(sx + ic_w + gap, br.center().y - bdy),
            b_gal,
            btn_fg,
        );
        if can_write && bresp.clicked() {
            *action = Some(WriteAction::TriggerWriteNow);
        }
    });
}

fn render_right_form(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (rtype, is_editing, cancel_lbl, save_lbl, add_lbl) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &g.tools_write;
        (
            w.form_type,
            w.form_editing_id.is_some(),
            g.t("tools_write_cancel").to_string(),
            g.t("tools_write_save").to_string(),
            g.t("tools_write_add").to_string(),
        )
    };
    let meta = meta_for_type(rtype);
    let top_picker_sym = picker_symbol_for_type(rtype);

    let wf_back_id = ui.make_persistent_id(("nb_wf_back2", pass_tag));
    let wf_search_id = ui.make_persistent_id(("nb_wf_search_top", pass_tag));
    let (back_clk, extra_clk) = render_nav_header_pair(
        ui,
        pal,
        meta.title(snap.lang_is_es),
        wf_back_id,
        top_picker_sym.map(|sym| (sym, wf_search_id)),
    );
    if back_clk {
        *action = Some(WriteAction::CancelRecordForm);
    } else if extra_clk {
        *action = Some(WriteAction::OpenPicker);
    }

    ui.add_space(4.0);
    ui.label(
        RichText::new(meta.desc(snap.lang_is_es))
            .size(11.5)
            .color(pal.on_surface_muted),
    );
    ui.add_space(10.0);
    let avail_rect = ui.available_rect_before_wrap();
    let footer_h = 58.0;
    let footer_min_y = (avail_rect.max.y - footer_h).max(avail_rect.min.y + 60.0);
    let body_rect = Rect::from_min_max(
        avail_rect.min,
        Pos2::new(avail_rect.max.x, (footer_min_y - 6.0).max(avail_rect.min.y + 40.0)),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new(avail_rect.min.x, footer_min_y),
        avail_rect.max,
    );
    ui.allocate_rect(avail_rect, Sense::hover());

    let (adv_show_lbl, adv_hide_lbl, none_lbl) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        (
            g.t("tools_write_adv_show").to_string(),
            g.t("tools_write_adv_hide").to_string(),
            g.t("tools_write_none_sel").to_string(),
        )
    };
    let mut preview_bytes = 0usize;
    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        let scroll_h = body_rect.height().max(40.0);
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &mut g.tools_write;
        let cur_combo_open = w.active_combo_key.clone();
        let mut next_combo_open = cur_combo_open.clone();
        ScrollArea::vertical()
            .id_salt(("nb_wf_scroll", rtype, pass_tag))
            .max_height(scroll_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for fd in meta.fields {
                    if rtype == NdefRecordType::Print3dFilament {
                        if fd.key == "color2Hex" {
                            let tw = (ui.available_width() - 4.0).max(120.0);
                            let (tr, tresp) = ui.allocate_exact_size(Vec2::new(tw, 30.0), Sense::click());
                            ui.painter().rect(
                                tr,
                                CornerRadius::same(8),
                                if tresp.hovered() { pal.surface_elevated } else { pal.surface },
                                Stroke::new(1.0, if tresp.hovered() { pal.accent_border } else { pal.outline }),
                                StrokeKind::Inside,
                            );
                            let lbl = if w.show_3d_advanced { &adv_hide_lbl } else { &adv_show_lbl };
                            let fnt = semibold(11.6);
                            let gal = ui.painter().layout_no_wrap(lbl.clone(), fnt.clone(), pal.on_surface);
                            let ic_w = 16.0;
                            let gap = 6.0;
                            let sx = tr.center().x - (gal.size().x + gap + ic_w) * 0.5;
                            let dy = cap_center_offset_y(ui.painter(), &fnt);
                            ui.painter().galley(Pos2::new(sx, tr.center().y - dy), gal, pal.on_surface);
                            paint_glyph(
                                ui.painter(),
                                Pos2::new(sx + (tr.center().x - sx) * 2.0 - ic_w * 0.5, tr.center().y),
                                if w.show_3d_advanced { glyph::KEYBOARD_ARROW_UP } else { glyph::KEYBOARD_ARROW_DOWN },
                                16.0,
                                pal.on_surface_muted,
                            );
                            if tresp.clicked() {
                                w.show_3d_advanced = !w.show_3d_advanced;
                            }
                            ui.add_space(9.0);
                        }
                        if PRINT3D_ADVANCED_KEYS.contains(&fd.key) && !w.show_3d_advanced {
                            continue;
                        }
                    }

                    if rtype == NdefRecordType::Print3dFilament && (fd.key == "tags" || fd.key == "certifications") {
                        let summary_raw = w.form_fields.get(fd.key).cloned().unwrap_or_default();
                        let summary = if summary_raw.trim().is_empty() {
                            none_lbl.clone()
                        } else {
                            summary_raw
                        };
                        let rw = (ui.available_width() - 4.0).max(120.0);
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(rw, 44.0), Sense::click());
                        ui.painter().rect(
                            r,
                            CornerRadius::same(8),
                            if resp.hovered() { pal.surface_elevated } else { pal.surface },
                            Stroke::new(1.0, if resp.hovered() { pal.accent_border } else { pal.outline }),
                            StrokeKind::Inside,
                        );
                        ui.painter().text(
                            Pos2::new(r.min.x + 12.0, r.min.y + 7.0),
                            egui::Align2::LEFT_TOP,
                            fd.label(snap.lang_is_es),
                            semibold(11.0),
                            pal.on_surface_muted,
                        );
                        ui.painter().text(
                            Pos2::new(r.min.x + 12.0, r.min.y + 23.0),
                            egui::Align2::LEFT_TOP,
                            ellipsize(&summary, (rw - 48.0).max(60.0), 12.0),
                            FontId::proportional(12.0),
                            pal.on_surface,
                        );
                        let sym = if fd.key == "tags" { glyph::SELL } else { glyph::VERIFIED };
                        paint_glyph(
                            ui.painter(),
                            Pos2::new(r.max.x - 18.0, r.center().y),
                            sym,
                            18.0,
                            pal.accent_on_soft,
                        );
                        if resp.clicked() {
                            *action = Some(if fd.key == "tags" {
                                WriteAction::OpenFilamentTagsPicker
                            } else {
                                WriteAction::OpenFilamentCertsPicker
                            });
                        }
                        ui.add_space(9.0);
                        continue;
                    }

                    ui.label(
                        RichText::new(fd.label(snap.lang_is_es))
                            .font(semibold(11.5))
                            .color(pal.on_surface_muted),
                    );
                    ui.add_space(5.0);
                    let val = w.form_fields.entry(fd.key.to_string()).or_default();
                    if !fd.options.is_empty() {
                        let combo_w = (ui.available_width() - 4.0).max(100.0);
                        let is_open = cur_combo_open.as_deref() == Some(fd.key);
                        let (btn_r, btn_resp) =
                            ui.allocate_exact_size(Vec2::new(combo_w, 30.0), Sense::click());
                        ui.painter().rect(
                            btn_r,
                            CornerRadius::same(8),
                            if is_open || btn_resp.hovered() {
                                pal.surface_elevated
                            } else {
                                pal.surface
                            },
                            Stroke::new(
                                1.0,
                                if is_open && pass_tag == "main" {
                                    pal.accent
                                } else if btn_resp.hovered() {
                                    pal.accent_border
                                } else {
                                    pal.outline
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        let lbl_font = FontId::proportional(12.5);
                        let lbl_gal = ui.painter().layout_no_wrap(
                            ellipsize(val.as_str(), (combo_w - 34.0).max(40.0), 12.5),
                            lbl_font.clone(),
                            pal.on_surface,
                        );
                        let ldy = cap_center_offset_y(ui.painter(), &lbl_font);
                        ui.painter().galley(
                            Pos2::new(btn_r.min.x + 10.0, btn_r.center().y - ldy),
                            lbl_gal,
                            pal.on_surface,
                        );
                        paint_glyph(
                            ui.painter(),
                            Pos2::new(btn_r.max.x - 14.0, btn_r.center().y),
                            if is_open && pass_tag == "main" {
                                glyph::KEYBOARD_ARROW_UP
                            } else {
                                glyph::KEYBOARD_ARROW_DOWN
                            },
                            16.0,
                            if is_open && pass_tag == "main" { pal.accent } else { pal.on_surface_muted },
                        );
                        if btn_resp.clicked() {
                            next_combo_open = if is_open {
                                None
                            } else {
                                Some(fd.key.to_string())
                            };
                        }
                        if is_open && pass_tag == "main" {
                            let popup_pos = Pos2::new(btn_r.left(), btn_r.bottom() + 5.0);
                            let inner_w = (combo_w - 12.0).max(88.0);
                            let mut picked: Option<String> = None;
                            let mut area_r = Rect::NOTHING;
                            egui::Area::new(Id::unique(("nb_wf_combo_popup", fd.key, pass_tag)))
                                .order(egui::Order::Foreground)
                                .fixed_pos(popup_pos)
                                .show(ui.ctx(), |ui| {
                                    let frame_resp = egui::Frame::new()
                                        .fill(pal.surface_card)
                                        .stroke(Stroke::new(1.0, pal.outline))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(Margin::same(5))
                                        .shadow(egui::Shadow {
                                            offset: [0, 6],
                                            blur: 14,
                                            spread: 0,
                                            color: Color32::from_black_alpha(if pal.is_dark { 130 } else { 42 }),
                                        })
                                        .show(ui, |ui| {
                                            ui.set_min_width(inner_w);
                                            ui.set_max_width(inner_w);
                                            let max_pop_h = (fd.options.len() as f32 * 30.0).min(210.0);
                                            ScrollArea::vertical()
                                                .id_salt(("nb_wf_combo_scroll", fd.key, pass_tag))
                                                .max_height(max_pop_h)
                                                .auto_shrink([false, true])
                                                .show(ui, |ui| {
                                                    ui.spacing_mut().item_spacing.y = 2.0;
                                                    for opt in fd.options {
                                                        let selected = val.as_str() == *opt;
                                                        let row_w = ui.available_width();
                                                        let (or, oresp) = ui.allocate_exact_size(
                                                            Vec2::new(row_w, 28.0),
                                                            Sense::click(),
                                                        );
                                                        if selected || oresp.hovered() {
                                                            ui.painter().rect(
                                                                or,
                                                                CornerRadius::same(6),
                                                                if selected { pal.accent_soft } else { pal.surface_elevated },
                                                                Stroke::new(
                                                                    1.0,
                                                                    if selected { pal.accent_border } else { Color32::TRANSPARENT },
                                                                ),
                                                                StrokeKind::Inside,
                                                            );
                                                        }
                                                        let ofont = if selected { semibold(12.2) } else { FontId::proportional(12.2) };
                                                        let ofg = if selected { pal.accent_on_soft } else { pal.on_surface };
                                                        let ogal = ui.painter().layout_no_wrap(
                                                            ellipsize(opt, (row_w - 16.0).max(40.0), 12.2),
                                                            ofont.clone(),
                                                            ofg,
                                                        );
                                                        let ody = cap_center_offset_y(ui.painter(), &ofont);
                                                        ui.painter().galley(
                                                            Pos2::new(or.min.x + 8.0, or.center().y - ody),
                                                            ogal,
                                                            ofg,
                                                        );
                                                        if oresp.clicked() {
                                                            picked = Some((*opt).to_string());
                                                        }
                                                    }
                                                });
                                        });
                                    area_r = frame_resp.response.rect;
                                });
                            if let Some(sel) = picked {
                                *val = sel;
                                next_combo_open = None;
                            } else if !btn_resp.clicked()
                                && ui.ctx().input(|i| i.pointer.any_pressed())
                                && !ui.ctx().input(|i| {
                                    i.pointer.interact_pos().is_some_and(|p| {
                                        area_r.contains(p) || btn_r.contains(p)
                                    })
                                })
                            {
                                next_combo_open = None;
                            }
                        }
                    } else if fd.multiline {
                        let ed_id = ui.make_persistent_id(("nb_wf_edit", fd.key, pass_tag));
                        render_styled_multiline(
                            ui,
                            pal,
                            val,
                            (ui.available_width() - 4.0).max(100.0),
                            62.0,
                            fd.placeholder(snap.lang_is_es),
                            ed_id,
                        );
                    } else if rtype == NdefRecordType::PaymentLink && fd.key == "currency" {
                        let row_w = (ui.available_width() - 4.0).max(120.0);
                        let cur_upper = val.trim().to_ascii_uppercase();
                        let (row_r, _) = ui.allocate_exact_size(Vec2::new(row_w, 30.0), Sense::hover());
                        let input_r = Rect::from_min_size(row_r.min, Vec2::new((row_w - 40.0).max(60.0), 30.0));
                        let btn_r = Rect::from_min_size(Pos2::new(input_r.max.x + 8.0, row_r.min.y), Vec2::new(32.0, 30.0));
                        ui.scope_builder(egui::UiBuilder::new().max_rect(input_r), |ui| {
                            let ed_id = ui.make_persistent_id(("nb_wf_edit", fd.key, pass_tag));
                            render_centered_singleline(
                                ui,
                                pal,
                                val,
                                input_r.size(),
                                fd.placeholder(snap.lang_is_es),
                                ed_id,
                                None,
                            );
                        });
                        let btn_resp = ui.interact(btn_r, ui.make_persistent_id(("nb_wf_cur_btn", pass_tag)), Sense::click());
                        ui.painter().rect(
                            btn_r,
                            CornerRadius::same(8),
                            if btn_resp.hovered() { pal.surface_elevated } else { pal.surface_card },
                            Stroke::new(1.0, if btn_resp.hovered() { pal.accent_border } else { pal.outline }),
                            StrokeKind::Inside,
                        );
                        let flag_r = Rect::from_center_size(btn_r.center(), Vec2::splat(20.0));
                        if !paint_currency_flag(ui.painter(), flag_r, &cur_upper) {
                            paint_glyph(ui.painter(), btn_r.center(), glyph::MONEY, 16.0, pal.accent_on_soft);
                        }
                        if btn_resp.clicked() {
                            *action = Some(WriteAction::OpenCurrencyPicker);
                        }
                    } else if rtype == NdefRecordType::Print3dFilament && is_color_hex_key(fd.key) {
                        let row_w = (ui.available_width() - 4.0).max(120.0);
                        let parsed_col = parse_optional_hex_rgb(val);
                        let (row_r, _) = ui.allocate_exact_size(Vec2::new(row_w, 30.0), Sense::hover());
                        let input_r = Rect::from_min_size(row_r.min, Vec2::new((row_w - 40.0).max(60.0), 30.0));
                        let sw_r = Rect::from_min_size(Pos2::new(input_r.max.x + 8.0, row_r.min.y), Vec2::new(32.0, 30.0));
                        ui.scope_builder(egui::UiBuilder::new().max_rect(input_r), |ui| {
                            let ed_id = ui.make_persistent_id(("nb_wf_edit", fd.key, pass_tag));
                            render_centered_singleline(
                                ui,
                                pal,
                                val,
                                input_r.size(),
                                fd.placeholder(snap.lang_is_es),
                                ed_id,
                                Some("#"),
                            );
                        });
                        let sw_resp = ui.interact(sw_r, ui.make_persistent_id(("nb_wf_col_btn", fd.key, pass_tag)), Sense::click());
                        let (fill_c, icon_c, border_c) = if let Some((r, g_c, b)) = parsed_col {
                            let fill = Color32::from_rgb(r, g_c, b);
                            (
                                fill,
                                contrast_icon_color(r, g_c, b),
                                if sw_resp.hovered() { pal.accent } else { pal.outline },
                            )
                        } else {
                            (
                                if sw_resp.hovered() { pal.surface_elevated } else { pal.surface_card },
                                pal.accent_on_soft,
                                if sw_resp.hovered() { pal.accent_border } else { pal.outline },
                            )
                        };
                        ui.painter().rect(
                            sw_r,
                            CornerRadius::same(8),
                            fill_c,
                            Stroke::new(1.0, border_c),
                            StrokeKind::Inside,
                        );
                        paint_glyph(ui.painter(), sw_r.center(), glyph::COLORIZE, 15.0, icon_c);
                        if sw_resp.clicked() {
                            *action = Some(WriteAction::OpenColorPicker(fd.key));
                        }
                    } else {
                        let ed_id = ui.make_persistent_id(("nb_wf_edit", fd.key, pass_tag));
                        render_centered_singleline(
                            ui,
                            pal,
                            val,
                            Vec2::new((ui.available_width() - 4.0).max(100.0), 30.0),
                            fd.placeholder(snap.lang_is_es),
                            ed_id,
                            None,
                        );
                    }
                    ui.add_space(9.0);
                }

                if rtype == NdefRecordType::Print3dFilament {
                    let clr_lbl = if snap.lang_is_es { "Limpiar campos" } else { "Clear fields" };
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::new(124.0, 26.0), Sense::click());
                    paint_compact_btn(ui.painter(), cr, pal, false, cresp.hovered(), clr_lbl);
                    if cresp.clicked() {
                        *action = Some(WriteAction::ClearFormFields);
                    }
                }
            });
        w.active_combo_key = next_combo_open;

        let temp_spec = NdefRecordSpec {
            id: String::new(),
            record_type: w.form_type,
            fields: w.form_fields.clone(),
            raw_payload_hex: w.form_raw_hex.clone(),
        };
        preview_bytes = spec_to_raw_record(&temp_spec).serialized_length();
    });

    ui.scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(footer_rect));
        ui.spacing_mut().item_spacing.y = 0.0;

        let sep_w = ui.available_width();
        let (sep_r, _) = ui.allocate_exact_size(Vec2::new(sep_w, 1.0), Sense::hover());
        ui.painter().line_segment(
            [sep_r.left_center(), sep_r.right_center()],
            Stroke::new(1.0, pal.outline),
        );
        ui.add_space(5.0);
        ui.label(
            RichText::new(format!("~{preview_bytes} bytes"))
                .size(11.0)
                .color(pal.on_surface_muted),
        );
        ui.add_space(5.0);

        let full_w = ui.available_width();
        let gap = 8.0;
        let half_w = ((full_w - gap) * 0.5).max(80.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (cr, cresp) = ui.allocate_exact_size(Vec2::new(half_w, 32.0), Sense::click());
            paint_centered_btn(
                ui.painter(),
                cr,
                pal,
                false,
                cresp.hovered(),
                None,
                &cancel_lbl,
            );
            if cresp.clicked() {
                *action = Some(WriteAction::CancelRecordForm);
            }

            ui.add_space(gap);

            let primary_lbl = if is_editing { &save_lbl } else { &add_lbl };
            let (sr, sresp) = ui.allocate_exact_size(Vec2::new(half_w, 32.0), Sense::click());
            paint_centered_btn(
                ui.painter(),
                sr,
                pal,
                true,
                sresp.hovered(),
                Some(glyph::CHECK),
                primary_lbl,
            );
            if sresp.clicked() {
                *action = Some(WriteAction::SaveRecordForm);
            }
        });
    });
}

fn render_right_picker(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (
        rtype,
        app_link_mode,
        search_ph,
        play_lbl,
        play_ph,
        file_win_lbl,
        file_phone_fmt,
        file_offline_lbl,
        scope_dl_lbl,
        scope_all_lbl,
        apps_phone_fmt,
        apps_offline_lbl,
        app_by_link_lbl,
        app_by_link_sub,
        app_cached_lbl,
        contacts_title,
        contacts_search_ph,
        contacts_phone_fmt,
        contacts_phone_off,
        contacts_google_lbl,
        contacts_perm_lbl,
        contacts_gid_lbl,
        contacts_gsec_lbl,
        contacts_gbtn_lbl,
        contacts_mem_note,
        offline_hint_lbl,
        no_res,
        scanning_lbl,
    ) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        (
            g.tools_write.form_type,
            g.tools_write.app_link_mode,
            g.t("tools_write_search_presets").to_string(),
            g.t("tools_write_play_lookup").to_string(),
            g.t("tools_write_play_ph").to_string(),
            g.t("tools_write_file_win").to_string(),
            g.t("tools_write_file_phone").to_string(),
            g.t("tools_write_file_phone_offline").to_string(),
            g.t("tools_write_file_scope_downloads").to_string(),
            g.t("tools_write_file_scope_all").to_string(),
            g.t("tools_write_apps_phone").to_string(),
            g.t("tools_write_apps_phone_offline").to_string(),
            g.t("tools_write_app_by_link").to_string(),
            g.t("tools_write_app_by_link_sub").to_string(),
            g.t("tools_write_app_cached_tag").to_string(),
            g.t("tools_write_contacts_title").to_string(),
            g.t("tools_write_contacts_search").to_string(),
            g.t("tools_write_contacts_phone").to_string(),
            g.t("tools_write_contacts_phone_off").to_string(),
            g.t("tools_write_contacts_google").to_string(),
            g.t("tools_write_contacts_perm_missing").to_string(),
            g.t("tools_write_contacts_google_id").to_string(),
            g.t("tools_write_contacts_google_secret").to_string(),
            g.t("tools_write_contacts_google_btn").to_string(),
            g.t("tools_write_contacts_session_note").to_string(),
            g.t("tools_write_sync_offline_hint").to_string(),
            g.t("tools_write_no_results").to_string(),
            g.t("tools_write_scanning").to_string(),
        )
    };
    let sync_ready = snap.tools_sync_enabled && snap.driver_online && snap.connected && !snap.paused;
    let dev_name = snap.device_name.as_deref().unwrap_or("Android");
    let apps_phone_lbl = apps_phone_fmt.replace("{device}", dev_name);
    let file_phone_lbl = file_phone_fmt.replace("{device}", dev_name);
    let contacts_phone_lbl = contacts_phone_fmt.replace("{device}", dev_name);

    let title = match (rtype, snap.lang_is_es) {
        (NdefRecordType::Social, true) => "Elegir red social",
        (NdefRecordType::Social, false) => "Choose social network",
        (NdefRecordType::Search, true) => "Elegir buscador",
        (NdefRecordType::Search, false) => "Choose search engine",
        (NdefRecordType::PaymentLink, true) => "Elegir proveedor de pago",
        (NdefRecordType::PaymentLink, false) => "Choose payment provider",
        (NdefRecordType::Video, true) => "Elegir plataforma de vídeo",
        (NdefRecordType::Video, false) => "Choose video platform",
        (NdefRecordType::Application, true) => {
            if app_link_mode { "Mediante enlace (Play Store)" } else { "Elegir aplicación" }
        }
        (NdefRecordType::Application, false) => {
            if app_link_mode { "By link (Play Store)" } else { "Choose application" }
        }
        (NdefRecordType::WifiWsc, true) => "Redes Wi-Fi de Windows",
        (NdefRecordType::WifiWsc, false) => "Windows Wi-Fi profiles",
        (NdefRecordType::BluetoothOob, true) => "Dispositivos Bluetooth",
        (NdefRecordType::BluetoothOob, false) => "Bluetooth devices",
        (NdefRecordType::FileLink, true) => "Seleccionar archivo",
        (NdefRecordType::FileLink, false) => "Select file",
        (
            NdefRecordType::Phone
            | NdefRecordType::Sms
            | NdefRecordType::Vcard
            | NdefRecordType::Emergency
            | NdefRecordType::Email,
            _,
        ) => contacts_title.as_str(),
        _ => "Selector",
    };

    let needs_refresh = matches!(rtype, NdefRecordType::WifiWsc | NdefRecordType::BluetoothOob)
        || (rtype == NdefRecordType::Application && !app_link_mode && sync_ready)
        || (matches!(
            rtype,
            NdefRecordType::Phone
                | NdefRecordType::Sms
                | NdefRecordType::Vcard
                | NdefRecordType::Emergency
                | NdefRecordType::Email
        ) && sync_ready);
    let wp_back_id = ui.make_persistent_id(("nb_wp_back", pass_tag));
    let wp_ref_id = ui.make_persistent_id(("nb_wp_refresh", pass_tag));
    let (back_clk, extra_clk) = render_nav_header_pair(
        ui,
        pal,
        title,
        wp_back_id,
        if needs_refresh {
            Some((glyph::REFRESH, wp_ref_id))
        } else {
            None
        },
    );
    if back_clk {
        if rtype == NdefRecordType::Application && app_link_mode {
            *action = Some(WriteAction::SetAppLinkMode(false));
        } else {
            *action = Some(WriteAction::BackToRecordForm);
        }
    } else if extra_clk {
        match rtype {
            NdefRecordType::WifiWsc => *action = Some(WriteAction::RefreshWifi),
            NdefRecordType::BluetoothOob => *action = Some(WriteAction::RefreshBt),
            NdefRecordType::Application => *action = Some(WriteAction::FetchPhoneApps),
            NdefRecordType::Phone
            | NdefRecordType::Sms
            | NdefRecordType::Vcard
            | NdefRecordType::Emergency
            | NdefRecordType::Email => *action = Some(WriteAction::FetchPhoneContacts),
            _ => {}
        }
    }

    ui.add_space(8.0);

    match rtype {
        NdefRecordType::Social
        | NdefRecordType::Search
        | NdefRecordType::PaymentLink
        | NdefRecordType::Video => {
            let wp_search_id = ui.make_persistent_id(("nb_wp_search", pass_tag));
            let query = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                let q = &mut g.tools_write.picker_search;
                render_search_box(ui, pal, q, &search_ph, wp_search_id);
                q.trim().to_ascii_lowercase()
            };
            ui.add_space(8.0);

            let (presets, kind_key, target_field): (&[CatalogPreset], &'static str, &'static str) =
                match rtype {
                    NdefRecordType::Social => (SOCIAL_PRESETS, "social", "network"),
                    NdefRecordType::Search => (SEARCH_PRESETS, "search", "engine"),
                    NdefRecordType::PaymentLink => (PAYMENT_PRESETS, "payment", "provider"),
                    _ => (VIDEO_PRESETS, "video", "url"),
                };

            ScrollArea::vertical()
                .id_salt(("nb_wp_preset_scroll", rtype, pass_tag))
                .max_height(ui.available_height().max(80.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut count = 0;
                    for p in presets {
                        if !query.is_empty()
                            && !p.name.to_ascii_lowercase().contains(&query)
                            && !p.subtitle.to_ascii_lowercase().contains(&query)
                        {
                            continue;
                        }
                        count += 1;
                        let row_w = ui.available_width();
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 42.0), Sense::click());
                        ui.painter().rect(
                            r,
                            CornerRadius::same(8),
                            if resp.hovered() { pal.surface_elevated } else { pal.surface },
                            Stroke::new(1.0, if resp.hovered() { pal.accent_border } else { pal.outline }),
                            StrokeKind::Inside,
                        );
                        let ic_c = Pos2::new(r.min.x + 20.0, r.center().y);
                        ui.painter().circle_filled(ic_c, 12.5, pal.accent_soft);
                        if let Some(path_d) = lookup_brand_path(kind_key, p.id) {
                            let icon_r = Rect::from_center_size(ic_c, Vec2::splat(14.5));
                            let cache_key = format!("brand_{kind_key}_{}", p.id);
                            paint_brand_path_icon(
                                ui.painter(),
                                icon_r,
                                &cache_key,
                                path_d,
                                pal.accent_on_soft,
                            );
                        } else {
                            let ch = preset_fallback_glyph(p.id);
                            paint_glyph(ui.painter(), ic_c, ch, 13.5, pal.accent_on_soft);
                        }
                        ui.painter().text(
                            Pos2::new(r.min.x + 40.0, r.min.y + 6.0),
                            egui::Align2::LEFT_TOP,
                            p.name,
                            semibold(12.2),
                            pal.on_surface,
                        );
                        ui.painter().text(
                            Pos2::new(r.min.x + 40.0, r.min.y + 22.0),
                            egui::Align2::LEFT_TOP,
                            p.subtitle,
                            FontId::proportional(10.5),
                            pal.on_surface_muted,
                        );
                        if resp.clicked() {
                            *action = Some(WriteAction::ApplyPreset {
                                field: target_field,
                                value: p.prefix_or_value.to_string(),
                                extra: None,
                            });
                        }
                        ui.add_space(4.0);
                    }
                    if count == 0 {
                        ui.label(RichText::new(&no_res).size(12.0).color(pal.on_surface_muted));
                    }
                });
        }
        NdefRecordType::Application => {
            if app_link_mode {
                let play_in_id = ui.make_persistent_id(("nb_wp_play_in", pass_tag));
                let (play_val, busy, status_msg) = {
                    let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                    let w = &mut g.tools_write;
                    let row_w = ui.available_width();
                    let (row_r, _) = ui.allocate_exact_size(Vec2::new(row_w, 30.0), Sense::hover());
                    let input_r = Rect::from_min_size(row_r.min, Vec2::new((row_w - 40.0).max(80.0), 30.0));
                    let btn_r = Rect::from_min_size(Pos2::new(input_r.max.x + 8.0, row_r.min.y), Vec2::new(32.0, 30.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(input_r), |ui| {
                        render_centered_singleline(
                            ui,
                            pal,
                            &mut w.play_input,
                            input_r.size(),
                            &play_ph,
                            play_in_id,
                            None,
                        );
                    });
                    let bresp = ui.interact(
                        btn_r,
                        ui.make_persistent_id(("nb_wp_play_go", pass_tag)),
                        if !w.play_busy { Sense::click() } else { Sense::hover() },
                    );
                    ui.painter().rect(
                        btn_r,
                        CornerRadius::same(8),
                        if w.play_busy {
                            pal.surface_elevated
                        } else if bresp.hovered() {
                            Color32::from_rgb(
                                pal.accent.r().saturating_add(16),
                                pal.accent.g().saturating_add(16),
                                pal.accent.b().saturating_add(16),
                            )
                        } else {
                            pal.accent
                        },
                        Stroke::new(1.0, if w.play_busy { pal.outline } else { pal.accent }),
                        StrokeKind::Inside,
                    );
                    paint_glyph(
                        ui.painter(),
                        btn_r.center(),
                        if w.play_busy { glyph::REFRESH } else { glyph::SEARCH },
                        16.0,
                        if w.play_busy { pal.on_surface_muted } else { pal.on_accent },
                    );
                    let pv = w.play_input.clone();
                    let clicked = !w.play_busy && bresp.clicked();
                    let st = w.play_status.clone();
                    let busy = w.play_busy;
                    if clicked {
                        *action = Some(WriteAction::LookupPlayStore(pv.clone()));
                    }
                    (pv, busy, st)
                };
                let _ = (play_val, &play_lbl);
                if busy {
                    ui.add_space(6.0);
                    ui.label(RichText::new(&scanning_lbl).size(11.5).color(pal.on_surface_muted));
                }
                if let Some(st) = status_msg {
                    ui.add_space(6.0);
                    ui.label(RichText::new(st).size(11.5).color(pal.red_disconnect));
                }
            } else {
                let app_s_id = ui.make_persistent_id(("nb_wp_app_s", pass_tag));
                let (query, cached_apps, apps_loading, sync_err) = {
                    let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                    let q = &mut g.tools_write.picker_search;
                    render_search_box(ui, pal, q, &search_ph, app_s_id);
                    let w = &g.tools_write;
                    (
                        w.picker_search.trim().to_ascii_lowercase(),
                        w.phone_apps.clone(),
                        w.phone_apps_loading,
                        w.phone_sync_error.clone(),
                    )
                };
                ui.add_space(6.0);
                let bw = ui.available_width();
                let (pbr, pbresp) = ui.allocate_exact_size(
                    Vec2::new(bw, 30.0),
                    if sync_ready { Sense::click() } else { Sense::hover() },
                );
                paint_sync_feature_btn(
                    ui.painter(),
                    pbr,
                    pal,
                    SyncFeatureBtnState {
                        enabled: sync_ready,
                        active: apps_loading,
                        hovered: pbresp.hovered(),
                    },
                    if sync_ready { glyph::SMARTPHONE } else { glyph::PHONELINK_OFF },
                    if apps_loading {
                        &scanning_lbl
                    } else if sync_ready {
                        &apps_phone_lbl
                    } else {
                        &apps_offline_lbl
                    },
                );
                if sync_ready && !apps_loading && pbresp.clicked() {
                    *action = Some(WriteAction::FetchPhoneApps);
                }
                if let Some(err) = sync_err {
                    ui.add_space(4.0);
                    ui.label(RichText::new(err).size(11.0).color(pal.amber_pause));
                }
                if !sync_ready && !cached_apps.is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} ({})", app_cached_lbl, cached_apps.len()))
                                .font(semibold(11.0))
                                .color(pal.accent_on_soft),
                        );
                    });
                }
                ui.add_space(6.0);

                let ctx = ui.ctx().clone();
                let show_by_link = query.is_empty()
                    || app_by_link_lbl.to_ascii_lowercase().contains(&query)
                    || app_by_link_sub.to_ascii_lowercase().contains(&query)
                    || "play".contains(&query)
                    || "link".contains(&query);

                ScrollArea::vertical()
                    .id_salt(("nb_wp_apps_scroll", pass_tag))
                    .max_height(ui.available_height().max(80.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut count = 0;
                        if show_by_link {
                            count += 1;
                            let rw = ui.available_width();
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(rw, 44.0), Sense::click());
                            ui.painter().rect(
                                r,
                                CornerRadius::same(8),
                                if resp.hovered() { pal.surface_elevated } else { pal.surface },
                                Stroke::new(1.0, if resp.hovered() { pal.accent_border } else { pal.outline }),
                                StrokeKind::Inside,
                            );
                            let ic_box = Rect::from_center_size(Pos2::new(r.min.x + 22.0, r.center().y), Vec2::splat(28.0));
                            ui.painter().rect_filled(ic_box, CornerRadius::same(7), pal.accent_soft);
                            paint_glyph(ui.painter(), ic_box.center(), glyph::LINK, 16.0, pal.accent_on_soft);
                            ui.painter().text(
                                Pos2::new(r.min.x + 44.0, r.min.y + 7.0),
                                egui::Align2::LEFT_TOP,
                                &app_by_link_lbl,
                                semibold(12.2),
                                pal.on_surface,
                            );
                            ui.painter().text(
                                Pos2::new(r.min.x + 44.0, r.min.y + 23.0),
                                egui::Align2::LEFT_TOP,
                                ellipsize(&app_by_link_sub, (rw - 72.0).max(60.0), 10.5),
                                FontId::proportional(10.5),
                                pal.on_surface_muted,
                            );
                            paint_glyph(
                                ui.painter(),
                                Pos2::new(r.max.x - 16.0, r.center().y),
                                glyph::CHEVRON_RIGHT,
                                15.0,
                                pal.on_surface_muted,
                            );
                            if resp.clicked() {
                                *action = Some(WriteAction::SetAppLinkMode(true));
                            }
                            ui.add_space(6.0);
                        }

                        let fallback_apps = [
                            ("NFC Bridge", "com.nfcbridge.lite"),
                            ("NFC Bridge Tools", "com.nfcbridge.tools"),
                            ("WhatsApp", "com.whatsapp"),
                            ("Spotify", "com.spotify.music"),
                            ("YouTube", "com.google.android.youtube"),
                            ("Google Maps", "com.google.android.apps.maps"),
                        ];
                        let items: Vec<RemoteAppEntry> = if !cached_apps.is_empty() {
                            cached_apps
                        } else {
                            fallback_apps
                                .iter()
                                .map(|(n, p)| RemoteAppEntry {
                                    name: (*n).to_string(),
                                    pkg: (*p).to_string(),
                                    icon_rgba_b64: String::new(),
                                })
                                .collect()
                        };

                        for app in &items {
                            if !query.is_empty()
                                && !app.name.to_ascii_lowercase().contains(&query)
                                && !app.pkg.to_ascii_lowercase().contains(&query)
                            {
                                continue;
                            }
                            count += 1;
                            let rw = ui.available_width();
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(rw, 44.0), Sense::click());
                            ui.painter().rect(
                                r,
                                CornerRadius::same(8),
                                if resp.hovered() { pal.surface_elevated } else { pal.surface },
                                Stroke::new(1.0, if resp.hovered() { pal.accent_border } else { pal.outline }),
                                StrokeKind::Inside,
                            );
                            let ic_box = Rect::from_center_size(Pos2::new(r.min.x + 22.0, r.center().y), Vec2::splat(28.0));
                            let mut painted_icon = false;
                            if !app.icon_rgba_b64.is_empty() {
                                let ppp = ctx.pixels_per_point().max(1.0);
                                let target_px = (28.0 * ppp).round().clamp(24.0, 96.0) as usize;
                                let cache_key = format!("{}@{}", app.pkg, target_px);
                                let tex_opt = {
                                    let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                                    let w = &mut g.tools_write;
                                    if let Some(t) = w.app_icon_textures.get(&cache_key) {
                                        Some(t.clone())
                                    } else if let Some((iw, ih, rgba)) =
                                        decode_app_icon_rgba_for_size(&app.icon_rgba_b64, target_px)
                                    {
                                        let img = ColorImage::from_rgba_unmultiplied([iw, ih], &rgba);
                                        let tex = ctx.load_texture(
                                            format!("nb_app_ico_{}_{}", app.pkg, target_px),
                                            img,
                                            TextureOptions::LINEAR,
                                        );
                                        w.app_icon_textures.insert(cache_key, tex.clone());
                                        Some(tex)
                                    } else {
                                        None
                                    }
                                };
                                if let Some(tex) = tex_opt {
                                    let draw_size = (target_px as f32) / ppp;
                                    let half = draw_size * 0.5;
                                    let px_left = ((ic_box.center().x - half) * ppp).round() / ppp;
                                    let px_top = ((ic_box.center().y - half) * ppp).round() / ppp;
                                    let img_rect = Rect::from_min_size(
                                        Pos2::new(px_left, px_top),
                                        Vec2::splat(draw_size),
                                    );
                                    ui.painter().image(
                                        tex.id(),
                                        img_rect,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                    painted_icon = true;
                                }
                            }
                            if !painted_icon {
                                ui.painter().rect_filled(ic_box, CornerRadius::same(7), pal.accent_soft);
                                paint_glyph(ui.painter(), ic_box.center(), glyph::APPS, 16.0, pal.accent_on_soft);
                            }
                            ui.painter().text(
                                Pos2::new(r.min.x + 44.0, r.min.y + 7.0),
                                egui::Align2::LEFT_TOP,
                                ellipsize(&app.name, (rw - 56.0).max(60.0), 12.0),
                                semibold(12.0),
                                pal.on_surface,
                            );
                            ui.painter().text(
                                Pos2::new(r.min.x + 44.0, r.min.y + 23.0),
                                egui::Align2::LEFT_TOP,
                                ellipsize(&app.pkg, (rw - 56.0).max(60.0), 10.3),
                                FontId::monospace(10.3),
                                pal.on_surface_muted,
                            );
                            if resp.clicked() {
                                *action = Some(WriteAction::ApplyPreset {
                                    field: "package",
                                    value: app.pkg.clone(),
                                    extra: None,
                                });
                            }
                            ui.add_space(4.0);
                        }
                        if count == 0 {
                            ui.label(RichText::new(&no_res).size(12.0).color(pal.on_surface_muted));
                        }
                    });
            }
        }
        NdefRecordType::Phone
        | NdefRecordType::Sms
        | NdefRecordType::Vcard
        | NdefRecordType::Emergency
        | NdefRecordType::Email => {
            let ct_s_id = ui.make_persistent_id(("nb_wp_ct_s", pass_tag));
            let bw = ui.available_width();
            let (
                phone_contacts,
                phone_loading,
                perm_missing,
                sync_err,
                google_contacts,
                google_loading,
                google_err,
                google_setup_open,
                query,
            ) = {
                let g = core.lock().unwrap_or_else(|e| e.into_inner());
                let w = &g.tools_write;
                (
                    w.phone_contacts.clone(),
                    w.phone_contacts_loading,
                    w.phone_contacts_perm_missing,
                    w.phone_sync_error.clone(),
                    w.google_contacts.clone(),
                    w.google_contacts_loading,
                    w.google_contacts_error.clone(),
                    w.google_setup_open,
                    w.picker_search.trim().to_ascii_lowercase(),
                )
            };

            let (pbr, pbresp) = ui.allocate_exact_size(
                Vec2::new(bw, 30.0),
                if sync_ready { Sense::click() } else { Sense::hover() },
            );
            paint_sync_feature_btn(
                ui.painter(),
                pbr,
                pal,
                SyncFeatureBtnState {
                    enabled: sync_ready,
                    active: phone_loading,
                    hovered: pbresp.hovered(),
                },
                if sync_ready { glyph::SMARTPHONE } else { glyph::PHONELINK_OFF },
                if phone_loading {
                    &scanning_lbl
                } else if sync_ready {
                    &contacts_phone_lbl
                } else {
                    &contacts_phone_off
                },
            );
            if sync_ready && !phone_loading && pbresp.clicked() {
                *action = Some(WriteAction::FetchPhoneContacts);
            }

            ui.add_space(6.0);
            let setup_btn_w = 30.0;
            let setup_gap = 6.0;
            let main_gw = (bw - setup_btn_w - setup_gap).max(120.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (gbr, gbresp) = ui.allocate_exact_size(
                    Vec2::new(main_gw, 30.0),
                    if !google_loading { Sense::click() } else { Sense::hover() },
                );
                paint_sync_feature_btn(
                    ui.painter(),
                    gbr,
                    pal,
                    SyncFeatureBtnState {
                        enabled: !google_loading,
                        active: !google_contacts.is_empty(),
                        hovered: gbresp.hovered(),
                    },
                    glyph::CONTACTS,
                    if google_loading { &scanning_lbl } else { &contacts_google_lbl },
                );
                if !google_loading && gbresp.clicked() {
                    *action = Some(WriteAction::ConnectGoogleContacts);
                }
                ui.add_space(setup_gap);
                let (sr, sresp) = ui.allocate_exact_size(Vec2::new(setup_btn_w, 30.0), Sense::click());
                ui.painter().rect(
                    sr,
                    CornerRadius::same(8),
                    if google_setup_open {
                        pal.accent_soft
                    } else if sresp.hovered() {
                        pal.surface_elevated
                    } else {
                        pal.surface
                    },
                    Stroke::new(
                        1.0,
                        if google_setup_open || sresp.hovered() {
                            pal.accent_border
                        } else {
                            pal.outline
                        },
                    ),
                    StrokeKind::Inside,
                );
                paint_glyph(
                    ui.painter(),
                    sr.center(),
                    glyph::SETTINGS,
                    15.0,
                    if google_setup_open {
                        pal.accent_on_soft
                    } else {
                        pal.on_surface_muted
                    },
                );
                if sresp.clicked() {
                    *action = Some(WriteAction::ToggleGoogleSetup);
                }
            });

            if google_setup_open {
                ui.add_space(6.0);
                let gid_id = ui.make_persistent_id(("nb_wp_gid", pass_tag));
                let gsec_id = ui.make_persistent_id(("nb_wp_gsec", pass_tag));
                let cw = ui.available_width();
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                let w = &mut g.tools_write;
                egui::Frame::new()
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0, pal.outline))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        let iw = (cw - 22.0).max(120.0);
                        ui.label(RichText::new(&contacts_gid_lbl).font(semibold(11.0)).color(pal.on_surface_muted));
                        ui.add_space(3.0);
                        render_centered_singleline(ui, pal, &mut w.google_client_id_input, Vec2::new(iw, 28.0), "123456-xxx.apps.googleusercontent.com", gid_id, None);
                        ui.add_space(6.0);
                        ui.label(RichText::new(&contacts_gsec_lbl).font(semibold(11.0)).color(pal.on_surface_muted));
                        ui.add_space(3.0);
                        render_centered_singleline(ui, pal, &mut w.google_client_secret_input, Vec2::new(iw, 28.0), "GOCSPX-...", gsec_id, None);
                        ui.add_space(8.0);
                        let (ab_r, ab_resp) = ui.allocate_exact_size(Vec2::new(iw, 28.0), Sense::click());
                        paint_centered_btn(ui.painter(), ab_r, pal, true, ab_resp.hovered(), Some(glyph::OPEN_IN_NEW), &contacts_gbtn_lbl);
                        if ab_resp.clicked() {
                            *action = Some(WriteAction::ConnectGoogleContacts);
                        }
                    });
            }

            if perm_missing {
                ui.add_space(5.0);
                ui.label(RichText::new(&contacts_perm_lbl).size(11.2).color(pal.amber_pause));
            }
            if let Some(err) = sync_err {
                ui.add_space(5.0);
                ui.label(RichText::new(err).size(11.0).color(pal.amber_pause));
            }
            if let Some(err) = google_err {
                ui.add_space(5.0);
                ui.label(RichText::new(err).size(11.0).color(pal.amber_pause));
            }

            ui.add_space(5.0);
            ui.label(RichText::new(&contacts_mem_note).size(10.5).color(pal.on_surface_muted));
            ui.add_space(5.0);
            {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                render_search_box(ui, pal, &mut g.tools_write.picker_search, &contacts_search_ph, ct_s_id);
            }
            ui.add_space(6.0);

            let mut merged: Vec<(&'static str, RemoteContactEntry)> = Vec::new();
            for c in phone_contacts {
                merged.push(("Sync", c));
            }
            for c in google_contacts {
                merged.push(("Google", c));
            }
            ScrollArea::vertical()
                .id_salt(("nb_wp_contacts_scroll", rtype, pass_tag))
                .max_height(ui.available_height().max(60.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut any = false;
                    for (src, c) in merged {
                        let keep_for_type = match rtype {
                            NdefRecordType::Email => !c.email.trim().is_empty(),
                            NdefRecordType::Phone | NdefRecordType::Sms | NdefRecordType::Emergency => {
                                !c.phone.trim().is_empty()
                            }
                            _ => !c.name.trim().is_empty() || !c.phone.trim().is_empty() || !c.email.trim().is_empty(),
                        };
                        if !keep_for_type {
                            continue;
                        }
                        if !query.is_empty()
                            && !c.name.to_ascii_lowercase().contains(&query)
                            && !c.phone.to_ascii_lowercase().contains(&query)
                            && !c.email.to_ascii_lowercase().contains(&query)
                            && !c.org.to_ascii_lowercase().contains(&query)
                        {
                            continue;
                        }
                        any = true;
                        let rw = ui.available_width();
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(rw, 42.0), Sense::click());
                        ui.painter().rect(
                            r,
                            CornerRadius::same(8),
                            if resp.hovered() { pal.surface_elevated } else { pal.surface },
                            Stroke::new(1.0, if resp.hovered() { pal.accent_border } else { pal.outline }),
                            StrokeKind::Inside,
                        );
                        let ic_c = Pos2::new(r.min.x + 20.0, r.center().y);
                        ui.painter().circle_filled(ic_c, 12.0, pal.accent_soft);
                        let sym = match rtype {
                            NdefRecordType::Email => glyph::ALTERNATE_EMAIL,
                            NdefRecordType::Phone | NdefRecordType::Sms | NdefRecordType::Emergency => glyph::PHONE,
                            _ => glyph::PERSON,
                        };
                        paint_glyph(ui.painter(), ic_c, sym, 13.5, pal.accent_on_soft);
                        let primary = if !c.name.trim().is_empty() {
                            c.name.clone()
                        } else if !c.phone.trim().is_empty() {
                            c.phone.clone()
                        } else {
                            c.email.clone()
                        };
                        let sub = match rtype {
                            NdefRecordType::Email => format!("{} · {}", c.email, src),
                            NdefRecordType::Phone | NdefRecordType::Sms | NdefRecordType::Emergency => {
                                format!("{} · {}", c.phone, src)
                            }
                            _ => {
                                let detail = if !c.phone.is_empty() {
                                    c.phone.as_str()
                                } else if !c.email.is_empty() {
                                    c.email.as_str()
                                } else {
                                    c.org.as_str()
                                };
                                if detail.is_empty() { src.to_string() } else { format!("{detail} · {src}") }
                            }
                        };
                        ui.painter().text(
                            Pos2::new(r.min.x + 38.0, r.min.y + 6.0),
                            egui::Align2::LEFT_TOP,
                            ellipsize(&primary, (rw - 48.0).max(60.0), 12.0),
                            semibold(12.0),
                            pal.on_surface,
                        );
                        ui.painter().text(
                            Pos2::new(r.min.x + 38.0, r.min.y + 22.0),
                            egui::Align2::LEFT_TOP,
                            ellipsize(&sub, (rw - 48.0).max(60.0), 10.4),
                            FontId::proportional(10.4),
                            pal.on_surface_muted,
                        );
                        if resp.clicked() {
                            *action = Some(WriteAction::ApplyContact(c));
                        }
                        ui.add_space(4.0);
                    }
                    if !any && !phone_loading && !google_loading {
                        ui.label(RichText::new(&no_res).size(12.0).color(pal.on_surface_muted));
                    }
                });
        }
        NdefRecordType::WifiWsc => {
            let wifi_s_id = ui.make_persistent_id(("nb_wp_wifi_s", pass_tag));
            let (profiles, loading, query) = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                let q = &mut g.tools_write.picker_search;
                render_search_box(ui, pal, q, &search_ph, wifi_s_id);
                let w = &g.tools_write;
                (
                    w.wifi_profiles.clone(),
                    w.wifi_loading,
                    w.picker_search.trim().to_ascii_lowercase(),
                )
            };
            ui.add_space(8.0);
            if loading {
                ui.label(RichText::new(&scanning_lbl).size(12.0).color(pal.on_surface_muted));
            } else {
                ScrollArea::vertical()
                    .id_salt(("nb_wp_wifi_scroll", pass_tag))
                    .max_height(ui.available_height().max(60.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut any = false;
                        for wp in profiles {
                            if !query.is_empty() && !wp.ssid.to_ascii_lowercase().contains(&query) {
                                continue;
                            }
                            any = true;
                            let rw = ui.available_width();
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(rw, 40.0), Sense::click());
                            ui.painter().rect(
                                r,
                                CornerRadius::same(8),
                                if resp.hovered() { pal.surface_elevated } else { pal.surface },
                                Stroke::new(1.0, pal.outline),
                                StrokeKind::Inside,
                            );
                            paint_glyph(
                                ui.painter(),
                                Pos2::new(r.min.x + 18.0, r.center().y),
                                glyph::WIFI,
                                15.0,
                                pal.accent_on_soft,
                            );
                            ui.painter().text(
                                Pos2::new(r.min.x + 36.0, r.min.y + 6.0),
                                egui::Align2::LEFT_TOP,
                                &wp.ssid,
                                semibold(12.0),
                                pal.on_surface,
                            );
                            ui.painter().text(
                                Pos2::new(r.min.x + 36.0, r.min.y + 22.0),
                                egui::Align2::LEFT_TOP,
                                format!("{} • {}", wp.auth, wp.enc),
                                FontId::proportional(10.5),
                                pal.on_surface_muted,
                            );
                            if resp.clicked() {
                                *action = Some(WriteAction::ApplyWifi(wp));
                            }
                            ui.add_space(4.0);
                        }
                        if !any {
                            ui.label(RichText::new(&no_res).size(12.0).color(pal.on_surface_muted));
                        }
                    });
            }
        }
        NdefRecordType::BluetoothOob => {
            let bt_s_id = ui.make_persistent_id(("nb_wp_bt_s", pass_tag));
            let (devices, loading, query) = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                let q = &mut g.tools_write.picker_search;
                render_search_box(ui, pal, q, &search_ph, bt_s_id);
                let w = &g.tools_write;
                (
                    w.bt_devices.clone(),
                    w.bt_loading,
                    w.picker_search.trim().to_ascii_lowercase(),
                )
            };
            ui.add_space(8.0);
            if loading {
                ui.label(RichText::new(&scanning_lbl).size(12.0).color(pal.on_surface_muted));
            } else {
                ScrollArea::vertical()
                    .id_salt(("nb_wp_bt_scroll", pass_tag))
                    .max_height(ui.available_height().max(60.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut any = false;
                        for bt in devices {
                            if !query.is_empty()
                                && !bt.name.to_ascii_lowercase().contains(&query)
                                && !bt.mac.to_ascii_lowercase().contains(&query)
                            {
                                continue;
                            }
                            any = true;
                            let rw = ui.available_width();
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(rw, 40.0), Sense::click());
                            ui.painter().rect(
                                r,
                                CornerRadius::same(8),
                                if resp.hovered() { pal.surface_elevated } else { pal.surface },
                                Stroke::new(1.0, pal.outline),
                                StrokeKind::Inside,
                            );
                            paint_glyph(
                                ui.painter(),
                                Pos2::new(r.min.x + 18.0, r.center().y),
                                glyph::BLUETOOTH,
                                15.0,
                                pal.accent_on_soft,
                            );
                            ui.painter().text(
                                Pos2::new(r.min.x + 36.0, r.min.y + 6.0),
                                egui::Align2::LEFT_TOP,
                                &bt.name,
                                semibold(12.0),
                                pal.on_surface,
                            );
                            ui.painter().text(
                                Pos2::new(r.min.x + 36.0, r.min.y + 22.0),
                                egui::Align2::LEFT_TOP,
                                &bt.mac,
                                FontId::monospace(10.5),
                                pal.on_surface_muted,
                            );
                            if resp.clicked() {
                                *action = Some(WriteAction::ApplyBt(bt));
                            }
                            ui.add_space(4.0);
                        }
                        if !any {
                            ui.label(RichText::new(&no_res).size(12.0).color(pal.on_surface_muted));
                        }
                    });
            }
        }
        NdefRecordType::FileLink => {
            let bw = ui.available_width();
            let (win_r, win_resp) = ui.allocate_exact_size(Vec2::new(bw, 34.0), Sense::click());
            paint_centered_btn(
                ui.painter(),
                win_r,
                pal,
                true,
                win_resp.hovered(),
                Some(glyph::FOLDER_OPEN),
                &file_win_lbl,
            );
            if win_resp.clicked() {
                *action = Some(WriteAction::PickFileForRecord);
            }

            ui.add_space(8.0);
            let show_phone_files = {
                let g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.file_picker_show_phone
            };
            let (ph_r, ph_resp) = ui.allocate_exact_size(
                Vec2::new(bw, 34.0),
                if sync_ready { Sense::click() } else { Sense::hover() },
            );
            paint_sync_feature_btn(
                ui.painter(),
                ph_r,
                pal,
                SyncFeatureBtnState {
                    enabled: sync_ready,
                    active: show_phone_files,
                    hovered: ph_resp.hovered(),
                },
                if sync_ready { glyph::SMARTPHONE } else { glyph::PHONELINK_OFF },
                if sync_ready { &file_phone_lbl } else { &file_offline_lbl },
            );
            if sync_ready && ph_resp.clicked() {
                if show_phone_files {
                    *action = Some(WriteAction::ToggleFilePhoneList(false));
                } else {
                    *action = Some(WriteAction::FetchPhoneFiles);
                }
            }
            if !sync_ready {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(&offline_hint_lbl)
                        .size(11.0)
                        .color(pal.on_surface_muted),
                );
            } else if show_phone_files {
                ui.add_space(8.0);
                let pf_s_id = ui.make_persistent_id(("nb_wp_pf_s", pass_tag));
                let (scope, files, loading, query) = {
                    let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                    let scope = g.tools_write.phone_files_scope.clone();
                    let w = &mut g.tools_write;
                    ui.horizontal(|ui| {
                        let c1_w = 88.0;
                        let c2_w = 116.0;
                        let (r1, resp1) = ui.allocate_exact_size(Vec2::new(c1_w, 24.0), Sense::click());
                        paint_compact_btn(ui.painter(), r1, pal, scope == "downloads", resp1.hovered(), &scope_dl_lbl);
                        if resp1.clicked() && scope != "downloads" {
                            *action = Some(WriteAction::SetFileScope("downloads"));
                        }
                        let (r2, resp2) = ui.allocate_exact_size(Vec2::new(c2_w, 24.0), Sense::click());
                        paint_compact_btn(ui.painter(), r2, pal, scope == "all", resp2.hovered(), &scope_all_lbl);
                        if resp2.clicked() && scope != "all" {
                            *action = Some(WriteAction::SetFileScope("all"));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (rr, rresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            paint_glyph(
                                ui.painter(),
                                rr.center(),
                                glyph::REFRESH,
                                14.0,
                                if rresp.hovered() { pal.accent } else { pal.on_surface_muted },
                            );
                            if rresp.clicked() {
                                *action = Some(WriteAction::FetchPhoneFiles);
                            }
                        });
                    });
                    ui.add_space(6.0);
                    render_search_box(ui, pal, &mut w.picker_search, &search_ph, pf_s_id);
                    (
                        w.phone_files_scope.clone(),
                        w.phone_files.clone(),
                        w.phone_files_loading,
                        w.picker_search.trim().to_ascii_lowercase(),
                    )
                };
                let _ = scope;
                ui.add_space(6.0);
                if loading {
                    ui.label(RichText::new(&scanning_lbl).size(12.0).color(pal.on_surface_muted));
                } else {
                    ScrollArea::vertical()
                        .id_salt(("nb_wp_pfiles_scroll", pass_tag))
                        .max_height(ui.available_height().max(60.0))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let mut any = false;
                            for f in &files {
                                if !query.is_empty()
                                    && !f.name.to_ascii_lowercase().contains(&query)
                                    && !f.detail.to_ascii_lowercase().contains(&query)
                                    && !f.uri.to_ascii_lowercase().contains(&query)
                                {
                                    continue;
                                }
                                any = true;
                                let rw = ui.available_width();
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(rw, 40.0), Sense::click());
                                ui.painter().rect(
                                    r,
                                    CornerRadius::same(8),
                                    if resp.hovered() { pal.surface_elevated } else { pal.surface },
                                    Stroke::new(1.0, if resp.hovered() { pal.accent_border } else { pal.outline }),
                                    StrokeKind::Inside,
                                );
                                paint_glyph(
                                    ui.painter(),
                                    Pos2::new(r.min.x + 17.0, r.center().y),
                                    glyph::DESCRIPTION,
                                    15.0,
                                    pal.accent_on_soft,
                                );
                                ui.painter().text(
                                    Pos2::new(r.min.x + 34.0, r.min.y + 6.0),
                                    egui::Align2::LEFT_TOP,
                                    ellipsize(&f.name, (rw - 46.0).max(60.0), 12.0),
                                    semibold(12.0),
                                    pal.on_surface,
                                );
                                let sub = if f.detail.is_empty() { &f.uri } else { &f.detail };
                                ui.painter().text(
                                    Pos2::new(r.min.x + 34.0, r.min.y + 22.0),
                                    egui::Align2::LEFT_TOP,
                                    ellipsize(sub, (rw - 46.0).max(60.0), 10.3),
                                    FontId::proportional(10.3),
                                    pal.on_surface_muted,
                                );
                                if resp.clicked() {
                                    *action = Some(WriteAction::ApplyRemoteFile(f.uri.clone()));
                                }
                                ui.add_space(4.0);
                            }
                            if !any {
                                ui.label(RichText::new(&no_res).size(12.0).color(pal.on_surface_muted));
                            }
                        });
                }
            }
        }
        _ => {}
    }
}

fn render_right_currency_picker(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (title, search_ph, custom_lbl, custom_sub, no_res, current_cur) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let cur = g
            .tools_write
            .form_fields
            .get("currency")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        (
            g.t("tools_write_currency_title").to_string(),
            g.t("tools_write_currency_search").to_string(),
            g.t("tools_write_currency_custom").to_string(),
            g.t("tools_write_currency_custom_sub").to_string(),
            g.t("tools_write_no_results").to_string(),
            cur,
        )
    };
    let back_id = ui.make_persistent_id(("nb_wcur_back", pass_tag));
    if render_nav_header(ui, pal, &title, back_id, None) {
        *action = Some(WriteAction::BackToRecordForm);
    }
    ui.add_space(8.0);
    let s_id = ui.make_persistent_id(("nb_wcur_s", pass_tag));
    let query = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let q = &mut g.tools_write.currency_search;
        render_search_box(ui, pal, q, &search_ph, s_id);
        q.trim().to_ascii_lowercase()
    };
    ui.add_space(8.0);

    ScrollArea::vertical()
        .id_salt(("nb_wcur_scroll", pass_tag))
        .max_height(ui.available_height().max(80.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut count = 0;
            let show_custom = query.is_empty()
                || custom_lbl.to_ascii_lowercase().contains(&query)
                || custom_sub.to_ascii_lowercase().contains(&query)
                || "custom".contains(&query)
                || "manual".contains(&query);
            if show_custom {
                count += 1;
                let rw = ui.available_width();
                let (r, resp) = ui.allocate_exact_size(Vec2::new(rw, 42.0), Sense::click());
                ui.painter().rect(
                    r,
                    CornerRadius::same(8),
                    if resp.hovered() { pal.surface_elevated } else { pal.surface },
                    Stroke::new(1.0, if resp.hovered() { pal.accent_border } else { pal.outline }),
                    StrokeKind::Inside,
                );
                let ic_c = Pos2::new(r.min.x + 20.0, r.center().y);
                ui.painter().circle_filled(ic_c, 12.5, pal.accent_soft);
                paint_glyph(ui.painter(), ic_c, glyph::TUNE, 13.5, pal.accent_on_soft);
                ui.painter().text(
                    Pos2::new(r.min.x + 40.0, r.min.y + 6.0),
                    egui::Align2::LEFT_TOP,
                    &custom_lbl,
                    semibold(12.2),
                    pal.on_surface,
                );
                ui.painter().text(
                    Pos2::new(r.min.x + 40.0, r.min.y + 22.0),
                    egui::Align2::LEFT_TOP,
                    &custom_sub,
                    FontId::proportional(10.5),
                    pal.on_surface_muted,
                );
                if resp.clicked() {
                    *action = Some(WriteAction::BackToRecordForm);
                }
                ui.add_space(4.0);
            }

            for c in CURRENCY_META {
                let cname = c.name(snap.lang_is_es);
                let ccountry = c.country(snap.lang_is_es);
                if !query.is_empty()
                    && !c.code.to_ascii_lowercase().contains(&query)
                    && !cname.to_ascii_lowercase().contains(&query)
                    && !ccountry.to_ascii_lowercase().contains(&query)
                {
                    continue;
                }
                count += 1;
                let selected = current_cur == c.code;
                let rw = ui.available_width();
                let (r, resp) = ui.allocate_exact_size(Vec2::new(rw, 42.0), Sense::click());
                ui.painter().rect(
                    r,
                    CornerRadius::same(8),
                    if selected {
                        pal.accent_card_bg
                    } else if resp.hovered() {
                        pal.surface_elevated
                    } else {
                        pal.surface
                    },
                    Stroke::new(
                        1.0,
                        if selected || resp.hovered() { pal.accent_border } else { pal.outline },
                    ),
                    StrokeKind::Inside,
                );
                let flag_r = Rect::from_center_size(Pos2::new(r.min.x + 20.0, r.center().y), Vec2::splat(24.0));
                if !paint_currency_flag(ui.painter(), flag_r, c.code) {
                    ui.painter().circle_filled(flag_r.center(), 12.0, pal.accent_soft);
                    paint_glyph(ui.painter(), flag_r.center(), glyph::MONEY, 13.5, pal.accent_on_soft);
                }
                let title_line = format!("{} · {}", c.code, cname);
                ui.painter().text(
                    Pos2::new(r.min.x + 40.0, r.min.y + 6.0),
                    egui::Align2::LEFT_TOP,
                    ellipsize(&title_line, (rw - 68.0).max(80.0), 12.0),
                    semibold(12.0),
                    pal.on_surface,
                );
                ui.painter().text(
                    Pos2::new(r.min.x + 40.0, r.min.y + 22.0),
                    egui::Align2::LEFT_TOP,
                    ccountry,
                    FontId::proportional(10.5),
                    pal.on_surface_muted,
                );
                if selected {
                    paint_glyph(
                        ui.painter(),
                        Pos2::new(r.max.x - 16.0, r.center().y),
                        glyph::CHECK,
                        15.0,
                        pal.accent,
                    );
                }
                if resp.clicked() {
                    *action = Some(WriteAction::ApplyPreset {
                        field: "currency",
                        value: c.code.to_string(),
                        extra: None,
                    });
                }
                ui.add_space(4.0);
            }
            if count == 0 {
                ui.label(RichText::new(&no_res).size(12.0).color(pal.on_surface_muted));
            }
        });
}

fn render_right_color_picker(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    _snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (title, presets_lbl, cancel_lbl, apply_lbl) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        (
            g.t("tools_write_color_title").to_string(),
            g.t("tools_write_color_presets").to_string(),
            g.t("tools_write_cancel").to_string(),
            g.t("tools_write_color_apply").to_string(),
        )
    };
    let back_id = ui.make_persistent_id(("nb_wcol_back", pass_tag));
    if render_nav_header(ui, pal, &title, back_id, None) {
        *action = Some(WriteAction::BackToRecordForm);
    }
    ui.add_space(8.0);

    let avail_rect = ui.available_rect_before_wrap();
    let footer_h = 42.0;
    let footer_min_y = (avail_rect.max.y - footer_h).max(avail_rect.min.y + 60.0);
    let body_rect = Rect::from_min_max(
        avail_rect.min,
        Pos2::new(avail_rect.max.x, (footer_min_y - 6.0).max(avail_rect.min.y + 40.0)),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new(avail_rect.min.x, footer_min_y),
        avail_rect.max,
    );
    ui.allocate_rect(avail_rect, Sense::hover());

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        let ctx = ui.ctx().clone();
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &mut g.tools_write;

        ScrollArea::vertical()
            .id_salt(("nb_wcol_scroll", pass_tag))
            .max_height(body_rect.height().max(60.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let sv_w = (ui.available_width() - 2.0).max(160.0);
                let sv_h = 138.0;
                let (sv_r, sv_resp) =
                    ui.allocate_exact_size(Vec2::new(sv_w, sv_h), Sense::click_and_drag());
                let hue_bucket = (w.color_hsv_h * 2.0).round() as i32;
                let need_sv = w
                    .color_sv_tex
                    .as_ref()
                    .map(|(b, _)| *b != hue_bucket)
                    .unwrap_or(true);
                if need_sv {
                    let img = build_sv_panel_image(w.color_hsv_h, 192, 138, 10.0);
                    let tex = ctx.load_texture("nb_write_cp_sv", img, TextureOptions::LINEAR);
                    w.color_sv_tex = Some((hue_bucket, tex));
                }
                if let Some((_, ref tex)) = w.color_sv_tex {
                    ui.painter().image(
                        tex.id(),
                        sv_r,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                ui.painter()
                    .rect_stroke(sv_r, CornerRadius::same(10), Stroke::new(1.0, pal.outline), StrokeKind::Inside);

                if sv_resp.dragged() || sv_resp.clicked() {
                    if let Some(p) = sv_resp.interact_pointer_pos() {
                        w.color_hsv_s = ((p.x - sv_r.min.x) / sv_r.width()).clamp(0.0, 1.0);
                        w.color_hsv_v = (1.0 - (p.y - sv_r.min.y) / sv_r.height()).clamp(0.0, 1.0);
                        let (r, gg, b) = hsv_to_rgb(w.color_hsv_h, w.color_hsv_s, w.color_hsv_v);
                        w.color_hex_input = format!("{r:02X}{gg:02X}{b:02X}");
                    }
                }
                let knob = Pos2::new(
                    sv_r.min.x + w.color_hsv_s * sv_r.width(),
                    sv_r.min.y + (1.0 - w.color_hsv_v) * sv_r.height(),
                );
                ui.painter().circle_stroke(knob, 6.5, Stroke::new(2.0, Color32::WHITE));
                ui.painter().circle_stroke(knob, 7.5, Stroke::new(1.0, Color32::BLACK));

                ui.add_space(8.0);
                let (hue_r, hue_resp) =
                    ui.allocate_exact_size(Vec2::new(sv_w, 16.0), Sense::click_and_drag());
                if w.color_hue_tex.is_none() {
                    let img = build_hue_bar_image(256, 16, 8.0);
                    let tex = ctx.load_texture("nb_write_cp_hue", img, TextureOptions::LINEAR);
                    w.color_hue_tex = Some(tex);
                }
                if let Some(ref tex) = w.color_hue_tex {
                    ui.painter().image(
                        tex.id(),
                        hue_r,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                ui.painter()
                    .rect_stroke(hue_r, CornerRadius::same(8), Stroke::new(1.0, pal.outline), StrokeKind::Inside);
                if hue_resp.dragged() || hue_resp.clicked() {
                    if let Some(p) = hue_resp.interact_pointer_pos() {
                        w.color_hsv_h = (((p.x - hue_r.min.x) / hue_r.width()).clamp(0.0, 1.0)) * 360.0;
                        let (r, gg, b) = hsv_to_rgb(w.color_hsv_h, w.color_hsv_s, w.color_hsv_v);
                        w.color_hex_input = format!("{r:02X}{gg:02X}{b:02X}");
                    }
                }
                let hx = hue_r.min.x + (w.color_hsv_h / 360.0).clamp(0.0, 1.0) * hue_r.width();
                ui.painter().circle_stroke(Pos2::new(hx, hue_r.center().y), 7.5, Stroke::new(2.0, Color32::WHITE));

                ui.add_space(10.0);
                let (cr, cgg, cb) = hsv_to_rgb(w.color_hsv_h, w.color_hsv_s, w.color_hsv_v);
                let preview_col = Color32::from_rgb(cr, cgg, cb);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (sw, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                    ui.painter().rect(
                        sw,
                        CornerRadius::same(8),
                        preview_col,
                        Stroke::new(1.0, pal.outline),
                        StrokeKind::Inside,
                    );
                    let hex_id = ui.make_persistent_id(("nb_wcol_hex", pass_tag));
                    let hex_resp = render_centered_singleline(
                        ui,
                        pal,
                        &mut w.color_hex_input,
                        Vec2::new((sv_w - 38.0).max(80.0), 30.0),
                        "FF8800",
                        hex_id,
                        Some("#"),
                    );
                    if hex_resp.changed() {
                        if let Some((pr, pg, pb)) = parse_optional_hex_rgb(&w.color_hex_input) {
                            let (h, s, v) = rgb_to_hsv(pr, pg, pb);
                            w.color_hsv_h = h;
                            w.color_hsv_s = s;
                            w.color_hsv_v = v;
                        }
                    }
                });

                ui.add_space(10.0);
                ui.label(RichText::new(&presets_lbl).font(semibold(11.5)).color(pal.on_surface_muted));
                ui.add_space(6.0);
                let filament_swatches = [
                    ("Negro", "1E1E1E"),
                    ("Blanco", "FFFFFF"),
                    ("Gris", "6B7280"),
                    ("Rojo", "EF4444"),
                    ("Naranja", "FF8800"),
                    ("Amarillo", "FACC15"),
                    ("Verde", "16A34A"),
                    ("Azul", "2563EB"),
                    ("Morado", "9333EA"),
                ];
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for (idx, (_, hex)) in filament_swatches.iter().enumerate() {
                        let (sr, sgg, sb) = parse_hex_rgb(hex);
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        let sel = w.color_hex_input.trim().trim_start_matches('#').eq_ignore_ascii_case(hex);
                        ui.painter().circle_filled(r.center(), 11.5, Color32::from_rgb(sr, sgg, sb));
                        ui.painter().circle_stroke(
                            r.center(),
                            12.0,
                            Stroke::new(if sel || resp.hovered() { 2.0 } else { 1.0 }, if sel { pal.accent } else { pal.outline }),
                        );
                        if sel {
                            paint_glyph(ui.painter(), r.center(), glyph::CHECK, 12.0, contrast_icon_color(sr, sgg, sb));
                        }
                        if resp.clicked() {
                            w.color_hex_input = (*hex).to_string();
                            let (h, s, v) = rgb_to_hsv(sr, sgg, sb);
                            w.color_hsv_h = h;
                            w.color_hsv_s = s;
                            w.color_hsv_v = v;
                        }
                        let _ = idx;
                    }
                });
            });
    });

    ui.scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(footer_rect));
        ui.spacing_mut().item_spacing.y = 0.0;
        let full_w = ui.available_width();
        let gap = 8.0;
        let half_w = ((full_w - gap) * 0.5).max(80.0);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (cr, cresp) = ui.allocate_exact_size(Vec2::new(half_w, 32.0), Sense::click());
            paint_centered_btn(ui.painter(), cr, pal, false, cresp.hovered(), None, &cancel_lbl);
            if cresp.clicked() {
                *action = Some(WriteAction::BackToRecordForm);
            }
            ui.add_space(gap);
            let (sr, sresp) = ui.allocate_exact_size(Vec2::new(half_w, 32.0), Sense::click());
            paint_centered_btn(ui.painter(), sr, pal, true, sresp.hovered(), Some(glyph::CHECK), &apply_lbl);
            if sresp.clicked() {
                *action = Some(WriteAction::ApplyColorPicker);
            }
        });
    });
}

fn render_right_write_progress(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    _pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (
        rec_count,
        total_bytes,
        waiting,
        write_busy,
        last_result,
        tap_title,
        tap_sub_sync,
        tap_sub_pcsc,
        done_title,
        fail_title,
        cancel_lbl,
        close_lbl,
        retry_lbl,
    ) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &g.tools_write;
        let dev = snap.device_name.as_deref().unwrap_or("Android");
        (
            w.records.len(),
            calculate_message_byte_size(&w.records),
            w.waiting_for_tag,
            w.write_busy,
            w.last_result.clone(),
            g.t("tools_write_tap_title").to_string(),
            g.t_vars("tools_write_tap_sub_sync", &[("device", dev)]),
            g.t("tools_write_tap_sub_pcsc").to_string(),
            g.t("tools_write_done_title").to_string(),
            g.t("tools_write_fail_title").to_string(),
            g.t("tools_write_cancel").to_string(),
            g.t("tools_write_close").to_string(),
            g.t("tools_write_retry").to_string(),
        )
    };

    let sync_ready = snap.tools_sync_enabled && snap.driver_online && snap.connected && !snap.paused;
    let subtitle = if sync_ready { &tap_sub_sync } else { &tap_sub_pcsc };
    let emerald = Color32::from_rgb(16, 185, 129);

    let avail_rect = ui.available_rect_before_wrap();
    let footer_h = 42.0;
    let footer_min_y = (avail_rect.max.y - footer_h).max(avail_rect.min.y + 80.0);
    let body_rect = Rect::from_min_max(
        avail_rect.min,
        Pos2::new(avail_rect.max.x, (footer_min_y - 6.0).max(avail_rect.min.y + 60.0)),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new(avail_rect.min.x, footer_min_y),
        avail_rect.max,
    );
    ui.allocate_rect(avail_rect, Sense::hover());

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        let pill_txt = format!("{rec_count} NDEF · {total_bytes} bytes");
        let pill_gal = ui.painter().layout_no_wrap(pill_txt, semibold(11.2), pal.on_surface_muted);
        let pill_w = pill_gal.size().x + 20.0;
        let pill_r = Rect::from_center_size(
            Pos2::new(body_rect.center().x, body_rect.min.y + 18.0),
            Vec2::new(pill_w, 24.0),
        );
        ui.painter().rect(
            pill_r,
            CornerRadius::same(12),
            pal.surface_elevated,
            Stroke::new(1.0, pal.outline),
            StrokeKind::Inside,
        );
        let pdy = cap_center_offset_y(ui.painter(), &semibold(11.2));
        ui.painter().galley(
            Pos2::new(pill_r.center().x - pill_gal.size().x * 0.5, pill_r.center().y - pdy),
            pill_gal,
            pal.on_surface_muted,
        );

        let center_y = (body_rect.min.y + 38.0 + body_rect.max.y) * 0.5 - 26.0;
        let radar_c = Pos2::new(body_rect.center().x, center_y);

        match &last_result {
            None => {
                let is_detected = write_busy || (sync_ready && snap.live_tag_present);
                let active_col = if is_detected { emerald } else { pal.accent };
                let soft_fill = Color32::from_rgba_unmultiplied(active_col.r(), active_col.g(), active_col.b(), 36);

                // NfcRadarSignal: 2200ms ciclo continuo + dos anillos desfasados 400ms
                let t_sec = ui.input(|i| i.time) as f32;
                let phase1 = (t_sec / 2.2).fract();
                let phase2 = ((t_sec - 0.40) / 2.2).rem_euclid(1.0);
                for ph in [phase1, phase2] {
                    let r = 42.0 + ph * 34.0;
                    let alpha = ((1.0 - ph) * 110.0).round().clamp(0.0, 255.0) as u8;
                    ui.painter().circle_stroke(
                        radar_c,
                        r,
                        Stroke::new(
                            2.2,
                            Color32::from_rgba_unmultiplied(active_col.r(), active_col.g(), active_col.b(), alpha),
                        ),
                    );
                }
                ui.ctx().request_repaint();

                ui.painter().circle_filled(radar_c, 42.0, soft_fill);
                ui.painter().circle_stroke(
                    radar_c,
                    42.0,
                    Stroke::new(1.5, Color32::from_rgba_unmultiplied(active_col.r(), active_col.g(), active_col.b(), 160)),
                );
                paint_glyph(ui.painter(), radar_c, glyph::NFC, 34.0, active_col);

                let heading = if write_busy {
                    if snap.lang_is_es { "Escribiendo etiqueta NFC..." } else { "Writing NFC tag..." }
                } else {
                    tap_title.as_str()
                };
                let hgal = ui.painter().layout_no_wrap(heading.to_string(), semibold(15.5), pal.on_surface);
                ui.painter().galley(
                    Pos2::new(body_rect.center().x - hgal.size().x * 0.5, radar_c.y + 62.0),
                    hgal,
                    pal.on_surface,
                );
                let sgal = ui.painter().layout(
                    subtitle.clone(),
                    FontId::proportional(11.8),
                    pal.on_surface_muted,
                    (body_rect.width() - 28.0).max(160.0),
                );
                ui.painter().galley(
                    Pos2::new(body_rect.center().x - sgal.size().x * 0.5, radar_c.y + 88.0),
                    sgal,
                    pal.on_surface_muted,
                );
                let _ = waiting;
            }
            Some((ok, msg)) => {
                let (bg, brd, fg, ic, heading) = if *ok {
                    (
                        Color32::from_rgba_unmultiplied(emerald.r(), emerald.g(), emerald.b(), 36),
                        Color32::from_rgba_unmultiplied(emerald.r(), emerald.g(), emerald.b(), 150),
                        emerald,
                        glyph::CHECK_CIRCLE,
                        done_title.as_str(),
                    )
                } else {
                    (
                        pal.red_soft,
                        pal.red_border,
                        pal.red_disconnect,
                        glyph::ERROR,
                        fail_title.as_str(),
                    )
                };
                ui.painter().circle_filled(radar_c, 42.0, bg);
                ui.painter().circle_stroke(radar_c, 42.0, Stroke::new(1.5, brd));
                paint_glyph(ui.painter(), radar_c, ic, 36.0, fg);

                let hgal = ui.painter().layout_no_wrap(heading.to_string(), semibold(15.5), pal.on_surface);
                ui.painter().galley(
                    Pos2::new(body_rect.center().x - hgal.size().x * 0.5, radar_c.y + 62.0),
                    hgal,
                    pal.on_surface,
                );
                let mgal = ui.painter().layout(
                    msg.clone(),
                    FontId::proportional(12.0),
                    pal.on_surface_muted,
                    (body_rect.width() - 28.0).max(160.0),
                );
                ui.painter().galley(
                    Pos2::new(body_rect.center().x - mgal.size().x * 0.5, radar_c.y + 88.0),
                    mgal,
                    pal.on_surface_muted,
                );
            }
        }
    });

    ui.scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(footer_rect));
        ui.spacing_mut().item_spacing.y = 0.0;
        let full_w = ui.available_width();
        ui.add_space(6.0);
        match &last_result {
            None => {
                let (cr, cresp) = ui.allocate_exact_size(Vec2::new(full_w, 34.0), Sense::click());
                paint_centered_btn(ui.painter(), cr, pal, false, cresp.hovered(), None, &cancel_lbl);
                if cresp.clicked() {
                    *action = Some(WriteAction::CancelWait);
                }
            }
            Some((true, _)) => {
                let (cr, cresp) = ui.allocate_exact_size(Vec2::new(full_w, 34.0), Sense::click());
                paint_centered_btn(ui.painter(), cr, pal, true, cresp.hovered(), Some(glyph::CHECK), &close_lbl);
                if cresp.clicked() {
                    *action = Some(WriteAction::DismissResult);
                }
            }
            Some((false, _)) => {
                let gap = 8.0;
                let half_w = ((full_w - gap) * 0.5).max(80.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::new(half_w, 34.0), Sense::click());
                    paint_centered_btn(ui.painter(), cr, pal, false, cresp.hovered(), None, &close_lbl);
                    if cresp.clicked() {
                        *action = Some(WriteAction::DismissResult);
                    }
                    ui.add_space(gap);
                    let (rr, rresp) = ui.allocate_exact_size(Vec2::new(half_w, 34.0), Sense::click());
                    paint_centered_btn(ui.painter(), rr, pal, true, rresp.hovered(), Some(glyph::REFRESH), &retry_lbl);
                    if rresp.clicked() {
                        *action = Some(WriteAction::TriggerWriteNow);
                    }
                });
            }
        }
    });
}

#[derive(Clone, Copy)]
struct SyncFeatureBtnState {
    enabled: bool,
    active: bool,
    hovered: bool,
}

fn paint_sync_feature_btn(
    painter: &egui::Painter,
    rect: Rect,
    pal: &ThemePalette,
    state: SyncFeatureBtnState,
    icon_ch: char,
    label: &str,
) {
    let (bg, border, fg) = if !state.enabled {
        (
            Color32::from_rgba_unmultiplied(pal.surface_elevated.r(), pal.surface_elevated.g(), pal.surface_elevated.b(), 130),
            Color32::from_rgba_unmultiplied(pal.outline.r(), pal.outline.g(), pal.outline.b(), 120),
            Color32::from_rgba_unmultiplied(pal.on_surface_muted.r(), pal.on_surface_muted.g(), pal.on_surface_muted.b(), 150),
        )
    } else if state.active {
        (pal.accent_soft, pal.accent_border, pal.accent_on_soft)
    } else if state.hovered {
        (pal.surface_elevated, pal.accent_border, pal.on_surface)
    } else {
        (pal.surface, pal.outline, pal.on_surface)
    };
    painter.rect(rect, CornerRadius::same(8), bg, Stroke::new(1.0, border), StrokeKind::Inside);
    let font = semibold(12.0);
    let max_lbl_w = (rect.width() - 36.0).max(60.0);
    let gal = painter.layout_no_wrap(ellipsize(label, max_lbl_w, 12.0), font.clone(), fg);
    let ic_w = 15.0;
    let gap = 7.0;
    let total = ic_w + gap + gal.size().x;
    let sx = rect.center().x - total * 0.5;
    paint_glyph(painter, Pos2::new(sx + ic_w * 0.5, rect.center().y), icon_ch, ic_w, fg);
    let dy = cap_center_offset_y(painter, &font);
    painter.galley(Pos2::new(sx + ic_w + gap, rect.center().y - dy), gal, fg);
}

fn render_right_filament_tags_picker(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (title, search_ph, clear_lbl, apply_base, empty_lbl, sel_count) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        (
            g.t("tools_write_tags_title").to_string(),
            g.t("tools_write_search_presets").to_string(),
            g.t("tools_write_clear_sel").to_string(),
            g.t("tools_write_color_apply").to_string(),
            g.t("tools_write_no_results").to_string(),
            g.tools_write.filament_selected_items.len(),
        )
    };
    let back_id = ui.make_persistent_id(("nb_wtags_back", pass_tag));
    if render_nav_header(ui, pal, &title, back_id, None) {
        *action = Some(WriteAction::BackToRecordForm);
    }
    ui.add_space(8.0);
    let search_id = ui.make_persistent_id(("nb_wtags_s", pass_tag));
    {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let q = &mut g.tools_write.filament_tags_search;
        render_search_box(ui, pal, q, &search_ph, search_id);
    }
    ui.add_space(8.0);

    let avail_rect = ui.available_rect_before_wrap();
    let footer_h = 42.0;
    let footer_min_y = (avail_rect.max.y - footer_h).max(avail_rect.min.y + 60.0);
    let body_rect = Rect::from_min_max(
        avail_rect.min,
        Pos2::new(avail_rect.max.x, (footer_min_y - 6.0).max(avail_rect.min.y + 40.0)),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new(avail_rect.min.x, footer_min_y),
        avail_rect.max,
    );
    ui.allocate_rect(avail_rect, Sense::hover());

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &mut g.tools_write;
        let query = w.filament_tags_search.trim().to_ascii_lowercase();

        ScrollArea::vertical()
            .id_salt(("nb_wtags_scroll", pass_tag))
            .max_height(body_rect.height().max(60.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut any = false;
                let row_w = (ui.available_width() - 2.0).max(160.0);
                for cat in OPEN_PRINT_TAG_CATEGORIES {
                    let cat_title = cat.title(snap.lang_is_es);
                    let title_match = !query.is_empty() && cat_title.to_ascii_lowercase().contains(&query);
                    let matching: Vec<&'static str> = cat
                        .tags
                        .iter()
                        .copied()
                        .filter(|t| query.is_empty() || title_match || t.to_ascii_lowercase().contains(&query))
                        .collect();
                    if matching.is_empty() {
                        continue;
                    }
                    any = true;
                    let collapsed = query.is_empty() && w.filament_collapsed_cats.contains(cat.id);
                    let sel_in_cat = cat
                        .tags
                        .iter()
                        .filter(|t| w.filament_selected_items.contains(**t))
                        .count();

                    egui::Frame::NONE
                        .fill(pal.surface)
                        .stroke(Stroke::new(1.0, pal.outline))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width((row_w - 22.0).max(120.0));
                            let (hr, hresp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 26.0),
                                Sense::click(),
                            );
                            let chev = if collapsed {
                                glyph::KEYBOARD_ARROW_DOWN
                            } else {
                                glyph::KEYBOARD_ARROW_UP
                            };
                            let chev_col = if hresp.hovered() { pal.on_surface } else { pal.on_surface_muted };
                            paint_glyph(ui.painter(), Pos2::new(hr.max.x - 10.0, hr.center().y), chev, 18.0, chev_col);

                            let mut badge_w = 0.0;
                            if sel_in_cat > 0 {
                                let cnt_str = sel_in_cat.to_string();
                                let bfont = semibold(10.5);
                                let bgal = ui.painter().layout_no_wrap(cnt_str.clone(), bfont.clone(), pal.accent_on_soft);
                                let bw = (bgal.size().x + 12.0).max(20.0);
                                let br = Rect::from_center_size(
                                    Pos2::new(hr.max.x - 26.0 - bw * 0.5, hr.center().y),
                                    Vec2::new(bw, 18.0),
                                );
                                ui.painter().rect_filled(br, CornerRadius::same(9), pal.accent_soft);
                                let bdy = cap_center_offset_y(ui.painter(), &bfont);
                                ui.painter().galley(
                                    Pos2::new(br.center().x - bgal.size().x * 0.5, br.center().y - bdy),
                                    bgal,
                                    pal.accent_on_soft,
                                );
                                badge_w = bw + 8.0;
                            }

                            let tfont = semibold(12.2);
                            let tmax_w = (hr.width() - 30.0 - badge_w).max(60.0);
                            let tgal = ui.painter().layout_no_wrap(
                                ellipsize(cat_title, tmax_w, 12.2),
                                tfont.clone(),
                                pal.on_surface,
                            );
                            let tdy = cap_center_offset_y(ui.painter(), &tfont);
                            ui.painter().galley(
                                Pos2::new(hr.min.x + 2.0, hr.center().y - tdy),
                                tgal,
                                pal.on_surface,
                            );

                            if hresp.clicked() && query.is_empty() {
                                if collapsed {
                                    w.filament_collapsed_cats.remove(cat.id);
                                } else {
                                    w.filament_collapsed_cats.insert(cat.id.to_string());
                                }
                            }

                            if !collapsed {
                                ui.add_space(4.0);
                                ui.painter().line_segment(
                                    [Pos2::new(hr.min.x, ui.cursor().min.y), Pos2::new(hr.max.x, ui.cursor().min.y)],
                                    Stroke::new(1.0, pal.outline),
                                );
                                ui.add_space(4.0);
                                for tag in matching {
                                    let is_sel = w.filament_selected_items.contains(tag);
                                    let mut toggled = false;
                                    ui.horizontal(|ui| {
                                        let lw = (ui.available_width() - 48.0).max(80.0);
                                        let (lr, lresp) = ui.allocate_exact_size(Vec2::new(lw, 28.0), Sense::click());
                                        let lfont = FontId::proportional(12.0);
                                        let lcol = if is_sel { pal.on_surface } else { pal.on_surface_muted };
                                        let lgal = ui.painter().layout_no_wrap(
                                            ellipsize(tag, lw - 6.0, 12.0),
                                            lfont.clone(),
                                            lcol,
                                        );
                                        let ldy = cap_center_offset_y(ui.painter(), &lfont);
                                        ui.painter().galley(
                                            Pos2::new(lr.min.x + 2.0, lr.center().y - ldy),
                                            lgal,
                                            lcol,
                                        );
                                        if lresp.clicked() {
                                            toggled = true;
                                        }
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if toggle_switch(ui, pal, is_sel, tag) {
                                                toggled = true;
                                            }
                                        });
                                    });
                                    if toggled {
                                        if is_sel {
                                            w.filament_selected_items.remove(tag);
                                        } else {
                                            w.filament_selected_items.insert(tag.to_string());
                                        }
                                    }
                                }
                            }
                        });
                    ui.add_space(8.0);
                }

                if !any {
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(empty_lbl)
                                .size(12.0)
                                .color(pal.on_surface_muted),
                        );
                    });
                }
            });
    });

    ui.scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(footer_rect));
        ui.spacing_mut().item_spacing.y = 0.0;
        let full_w = ui.available_width();
        let gap = 8.0;
        let half_w = ((full_w - gap) * 0.5).max(80.0);
        ui.add_space(6.0);
        let apply_lbl = if sel_count > 0 {
            format!("{apply_base} ({sel_count})")
        } else {
            apply_base
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (cr, cresp) = ui.allocate_exact_size(Vec2::new(half_w, 32.0), Sense::click());
            paint_centered_btn(ui.painter(), cr, pal, false, cresp.hovered(), Some(glyph::DELETE_SWEEP), &clear_lbl);
            if cresp.clicked() {
                *action = Some(WriteAction::ClearFilamentSelection);
            }
            ui.add_space(gap);
            let (sr, sresp) = ui.allocate_exact_size(Vec2::new(half_w, 32.0), Sense::click());
            paint_centered_btn(ui.painter(), sr, pal, true, sresp.hovered(), Some(glyph::CHECK), &apply_lbl);
            if sresp.clicked() {
                *action = Some(WriteAction::ApplyFilamentTags);
            }
        });
    });
}

fn render_right_filament_certs_picker(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    _snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (title, clear_lbl, apply_base, sel_count) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        (
            g.t("tools_write_certs_title").to_string(),
            g.t("tools_write_clear_sel").to_string(),
            g.t("tools_write_color_apply").to_string(),
            g.tools_write.filament_selected_items.len(),
        )
    };
    let back_id = ui.make_persistent_id(("nb_wcerts_back", pass_tag));
    if render_nav_header(ui, pal, &title, back_id, None) {
        *action = Some(WriteAction::BackToRecordForm);
    }
    ui.add_space(8.0);

    let avail_rect = ui.available_rect_before_wrap();
    let footer_h = 42.0;
    let footer_min_y = (avail_rect.max.y - footer_h).max(avail_rect.min.y + 60.0);
    let body_rect = Rect::from_min_max(
        avail_rect.min,
        Pos2::new(avail_rect.max.x, (footer_min_y - 6.0).max(avail_rect.min.y + 40.0)),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new(avail_rect.min.x, footer_min_y),
        avail_rect.max,
    );
    ui.allocate_rect(avail_rect, Sense::hover());

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &mut g.tools_write;

        ScrollArea::vertical()
            .id_salt(("nb_wcerts_scroll", pass_tag))
            .max_height(body_rect.height().max(60.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let row_w = (ui.available_width() - 2.0).max(160.0);
                egui::Frame::NONE
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0, pal.outline))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width((row_w - 22.0).max(120.0));
                        for (idx, cert) in OPEN_PRINT_TAG_CERTS.iter().enumerate() {
                            if idx > 0 {
                                ui.add_space(4.0);
                                let y = ui.cursor().min.y;
                                let x0 = ui.cursor().min.x;
                                ui.painter().line_segment(
                                    [Pos2::new(x0, y), Pos2::new(x0 + ui.available_width(), y)],
                                    Stroke::new(1.0, pal.outline),
                                );
                                ui.add_space(4.0);
                            }
                            let is_sel = w.filament_selected_items.contains(*cert);
                            let mut toggled = false;
                            ui.horizontal(|ui| {
                                let lw = (ui.available_width() - 48.0).max(80.0);
                                let (lr, lresp) = ui.allocate_exact_size(Vec2::new(lw, 32.0), Sense::click());
                                paint_glyph(
                                    ui.painter(),
                                    Pos2::new(lr.min.x + 10.0, lr.center().y),
                                    glyph::VERIFIED,
                                    16.0,
                                    if is_sel { pal.accent_on_soft } else { pal.on_surface_muted },
                                );
                                let lfont = semibold(12.4);
                                let lgal = ui.painter().layout_no_wrap(
                                    (*cert).to_string(),
                                    lfont.clone(),
                                    pal.on_surface,
                                );
                                let ldy = cap_center_offset_y(ui.painter(), &lfont);
                                ui.painter().galley(
                                    Pos2::new(lr.min.x + 26.0, lr.center().y - ldy),
                                    lgal,
                                    pal.on_surface,
                                );
                                if lresp.clicked() {
                                    toggled = true;
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if toggle_switch(ui, pal, is_sel, cert) {
                                        toggled = true;
                                    }
                                });
                            });
                            if toggled {
                                if is_sel {
                                    w.filament_selected_items.remove(*cert);
                                } else {
                                    w.filament_selected_items.insert((*cert).to_string());
                                }
                            }
                        }
                    });
            });
    });

    ui.scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(footer_rect));
        ui.spacing_mut().item_spacing.y = 0.0;
        let full_w = ui.available_width();
        let gap = 8.0;
        let half_w = ((full_w - gap) * 0.5).max(80.0);
        ui.add_space(6.0);
        let apply_lbl = if sel_count > 0 {
            format!("{apply_base} ({sel_count})")
        } else {
            apply_base
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (cr, cresp) = ui.allocate_exact_size(Vec2::new(half_w, 32.0), Sense::click());
            paint_centered_btn(ui.painter(), cr, pal, false, cresp.hovered(), Some(glyph::DELETE_SWEEP), &clear_lbl);
            if cresp.clicked() {
                *action = Some(WriteAction::ClearFilamentSelection);
            }
            ui.add_space(gap);
            let (sr, sresp) = ui.allocate_exact_size(Vec2::new(half_w, 32.0), Sense::click());
            paint_centered_btn(ui.painter(), sr, pal, true, sresp.hovered(), Some(glyph::CHECK), &apply_lbl);
            if sresp.clicked() {
                *action = Some(WriteAction::ApplyFilamentCerts);
            }
        });
    });
}

fn render_right_profiles(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    _snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (title, search_ph, empty_lbl, load_lbl) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        (
            g.t("tools_write_profiles_title").to_string(),
            g.t("tools_write_search_presets").to_string(),
            g.t("tools_write_profiles_empty").to_string(),
            g.t("tools_write_profile_load").to_string(),
        )
    };
    let prof_back_id = ui.make_persistent_id(("nb_wprof_back", pass_tag));
    if render_nav_header(ui, pal, &title, prof_back_id, None) {
        *action = Some(WriteAction::BackRightToQueue);
    }
    ui.add_space(8.0);
    let prof_s_id = ui.make_persistent_id(("nb_wprof_s", pass_tag));
    let (profiles, query) = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let q = &mut g.tools_write.profile_search;
        render_search_box(ui, pal, q, &search_ph, prof_s_id);
        (
            g.tools_write.profiles.clone(),
            g.tools_write.profile_search.trim().to_ascii_lowercase(),
        )
    };
    ui.add_space(8.0);

    ScrollArea::vertical()
        .id_salt(("nb_wprof_scroll", pass_tag))
        .max_height(ui.available_height().max(80.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut any = false;
            for (idx, p) in profiles.iter().enumerate() {
                if !query.is_empty()
                    && !p.name.to_ascii_lowercase().contains(&query)
                    && !p.notes.to_ascii_lowercase().contains(&query)
                {
                    continue;
                }
                any = true;
                let rw = ui.available_width();
                let bytes = calculate_message_byte_size(&p.records);
                let (r, resp) = ui.allocate_exact_size(Vec2::new(rw, 52.0), Sense::click());
                ui.painter().rect(
                    r,
                    CornerRadius::same(9),
                    if resp.hovered() { pal.surface_elevated } else { pal.surface },
                    Stroke::new(1.0, pal.outline),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    Pos2::new(r.min.x + 12.0, r.min.y + 8.0),
                    egui::Align2::LEFT_TOP,
                    &p.name,
                    semibold(12.2),
                    pal.on_surface,
                );
                ui.painter().text(
                    Pos2::new(r.min.x + 12.0, r.min.y + 27.0),
                    egui::Align2::LEFT_TOP,
                    format!("{} regs • {} B", p.records.len(), bytes),
                    FontId::proportional(10.8),
                    pal.on_surface_muted,
                );
                let del_r = Rect::from_min_size(Pos2::new(r.max.x - 28.0, r.center().y - 11.0), Vec2::splat(22.0));
                let dresp = ui.interact(del_r, ui.make_persistent_id(("nb_wprof_del", idx, pass_tag)), Sense::click());
                paint_glyph(
                    ui.painter(),
                    del_r.center(),
                    glyph::DELETE,
                    14.0,
                    if dresp.hovered() { pal.red_disconnect } else { pal.on_surface_muted },
                );
                if dresp.clicked() {
                    *action = Some(WriteAction::DeleteProfile(p.id.clone()));
                }
                let lr = Rect::from_min_size(Pos2::new(r.max.x - 92.0, r.center().y - 11.0), Vec2::new(58.0, 22.0));
                let lresp = ui.interact(lr, ui.make_persistent_id(("nb_wprof_load", idx, pass_tag)), Sense::click());
                paint_centered_btn(ui.painter(), lr, pal, true, lresp.hovered(), None, &load_lbl);
                if lresp.clicked() || (resp.clicked() && !dresp.clicked()) {
                    *action = Some(WriteAction::LoadProfile(idx));
                }
                ui.add_space(5.0);
            }
            if !any {
                ui.label(RichText::new(&empty_lbl).size(12.0).color(pal.on_surface_muted));
            }
        });
}

fn render_right_save_profile(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    _snap: &WriteSnapshot,
    pass_tag: &str,
    action: &mut Option<WriteAction>,
) {
    let (title, name_lbl, notes_lbl, save_lbl, cancel_lbl, rec_cnt, total_b) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &g.tools_write;
        (
            g.t("tools_write_save_profile").to_string(),
            g.t("tools_write_profile_name").to_string(),
            g.t("tools_write_profile_notes").to_string(),
            g.t("tools_write_save").to_string(),
            g.t("tools_write_cancel").to_string(),
            w.records.len(),
            calculate_message_byte_size(&w.records),
        )
    };
    let sp_back_id = ui.make_persistent_id(("nb_wsp_back", pass_tag));
    if render_nav_header(ui, pal, &title, sp_back_id, None) {
        *action = Some(WriteAction::BackRightToQueue);
    }
    ui.add_space(10.0);
    let avail_rect = ui.available_rect_before_wrap();
    let footer_h = 42.0;
    let footer_min_y = (avail_rect.max.y - footer_h).max(avail_rect.min.y + 80.0);
    let body_rect = Rect::from_min_max(
        avail_rect.min,
        Pos2::new(avail_rect.max.x, (footer_min_y - 6.0).max(avail_rect.min.y + 60.0)),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new(avail_rect.min.x, footer_min_y),
        avail_rect.max,
    );
    ui.allocate_rect(avail_rect, Sense::hover());

    let sp_name_id = ui.make_persistent_id(("nb_wsp_name", pass_tag));
    let sp_notes_id = ui.make_persistent_id(("nb_wsp_notes", pass_tag));
    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let w = &mut g.tools_write;
        let fw = (ui.available_width() - 4.0).max(100.0);
        ui.label(RichText::new(&name_lbl).font(semibold(11.5)).color(pal.on_surface_muted));
        ui.add_space(4.0);
        render_centered_singleline(ui, pal, &mut w.save_prof_name, Vec2::new(fw, 30.0), &name_lbl, sp_name_id, None);
        ui.add_space(10.0);
        ui.label(RichText::new(&notes_lbl).font(semibold(11.5)).color(pal.on_surface_muted));
        ui.add_space(4.0);
        render_styled_multiline(ui, pal, &mut w.save_prof_notes, fw, 62.0, &notes_lbl, sp_notes_id);
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!("{rec_cnt} NDEF • {total_b} bytes"))
                .size(11.5)
                .color(pal.on_surface_muted),
        );
    });

    ui.scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(footer_rect));
        ui.spacing_mut().item_spacing.y = 0.0;
        let w = ui.available_width();
        let half = ((w - 8.0) * 0.5).max(80.0);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (cr, cresp) = ui.allocate_exact_size(Vec2::new(half, 32.0), Sense::click());
            paint_centered_btn(ui.painter(), cr, pal, false, cresp.hovered(), None, &cancel_lbl);
            if cresp.clicked() {
                *action = Some(WriteAction::BackRightToQueue);
            }
            ui.add_space(8.0);
            let (sr, sresp) = ui.allocate_exact_size(Vec2::new(half, 32.0), Sense::click());
            paint_centered_btn(
                ui.painter(),
                sr,
                pal,
                true,
                sresp.hovered(),
                Some(glyph::CHECK),
                &save_lbl,
            );
            if sresp.clicked() {
                *action = Some(WriteAction::CommitSaveProfile);
            }
        });
    });
}

fn handle_write_action(
    core: &Arc<Mutex<SharedUiCore>>,
    snap: &WriteSnapshot,
    act: WriteAction,
    ctx: &egui::Context,
) {
    match act {
        WriteAction::OpenAddRecord => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.add_search.clear();
            g.tools_write.nav_left(WriteLeftView::AddRecord, 1.0);
        }
        WriteAction::OpenMoreOptions => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.nav_left(WriteLeftView::MoreOptions, 1.0);
        }
        WriteAction::BackLeftToRoot => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.nav_left(WriteLeftView::Root, -1.0);
        }
        WriteAction::StartNewRecord(rtype) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.open_new_record_form(rtype);
        }
        WriteAction::EditRecord(idx) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(spec) = g.tools_write.records.get(idx).cloned() {
                g.tools_write.open_existing_record_form(&spec);
            }
        }
        WriteAction::MoveRecord { idx, delta } => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let new_idx = idx as isize + delta;
            if new_idx >= 0 && (new_idx as usize) < g.tools_write.records.len() {
                g.tools_write.records.swap(idx, new_idx as usize);
            }
        }
        WriteAction::DeleteRecord(idx) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            if idx < g.tools_write.records.len() {
                g.tools_write.records.remove(idx);
            }
        }
        WriteAction::ClearRecords => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.records.clear();
        }
        WriteAction::ClearFormFields => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.form_fields.clear();
        }
        WriteAction::SaveRecordForm => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            if let Some(edit_id) = w.form_editing_id.clone() {
                if let Some(rec) = w.records.iter_mut().find(|r| r.id == edit_id) {
                    rec.fields = w.form_fields.clone();
                    rec.raw_payload_hex = w.form_raw_hex.clone();
                }
            } else {
                w.records.push(NdefRecordSpec {
                    id: next_unique_id("rec"),
                    record_type: w.form_type,
                    fields: w.form_fields.clone(),
                    raw_payload_hex: w.form_raw_hex.clone(),
                });
            }
            w.nav_right(WriteRightView::Queue, -1.0);
        }
        WriteAction::CancelRecordForm | WriteAction::BackRightToQueue => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.nav_right(WriteRightView::Queue, -1.0);
        }
        WriteAction::OpenPicker => {
            let sync_ready = snap.connected && snap.tools_sync_enabled && !snap.paused;
            let (rtype, need_wifi, need_bt, need_apps, need_contacts, ipc, sink, c) = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                let w = &mut g.tools_write;
                w.picker_search.clear();
                w.app_link_mode = false;
                w.play_status = None;
                w.file_picker_show_phone = false;
                w.phone_contacts_perm_missing = false;
                w.phone_sync_error = None;
                w.google_contacts_error = None;
                w.google_setup_open = false;
                let rtype = w.form_type;
                let need_wifi = rtype == NdefRecordType::WifiWsc && !w.wifi_loaded_once && !w.wifi_loading;
                let need_bt = rtype == NdefRecordType::BluetoothOob && !w.bt_loaded_once && !w.bt_loading;
                let need_apps = rtype == NdefRecordType::Application
                    && sync_ready
                    && w.phone_apps.is_empty()
                    && !w.phone_apps_loading;
                let need_contacts = matches!(
                    rtype,
                    NdefRecordType::Phone
                        | NdefRecordType::Sms
                        | NdefRecordType::Vcard
                        | NdefRecordType::Emergency
                        | NdefRecordType::Email
                ) && sync_ready
                    && w.phone_contacts.is_empty()
                    && !w.phone_contacts_loading;
                if need_wifi {
                    w.wifi_loading = true;
                }
                if need_bt {
                    w.bt_loading = true;
                }
                if need_apps {
                    w.phone_apps_loading = true;
                    w.phone_apps_req_at = Some(Instant::now());
                }
                if need_contacts {
                    w.phone_contacts_loading = true;
                    w.phone_contacts_req_at = Some(Instant::now());
                }
                w.nav_right(WriteRightView::Picker, 1.0);
                let updates = w.async_updates.clone();
                (
                    rtype,
                    need_wifi,
                    need_bt,
                    need_apps,
                    need_contacts,
                    g.ipc.clone(),
                    updates,
                    ctx.clone(),
                )
            };
            if need_wifi {
                spawn_wifi_scan(sink.clone(), c.clone());
            } else if need_bt {
                spawn_bt_scan(sink, c);
            }
            if need_apps && !ipc.request_remote_apps() {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.phone_apps_loading = false;
                g.tools_write.phone_apps_req_at = None;
                g.tools_write.phone_sync_error = Some(g.t("tools_write_sync_timeout").to_string());
            }
            if need_contacts && !ipc.request_remote_contacts() {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.phone_contacts_loading = false;
                g.tools_write.phone_contacts_req_at = None;
                g.tools_write.phone_sync_error = Some(g.t("tools_write_sync_timeout").to_string());
            }
            let _ = rtype;
        }
        WriteAction::OpenCurrencyPicker => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.currency_search.clear();
            g.tools_write.nav_right(WriteRightView::CurrencyPicker, 1.0);
        }
        WriteAction::OpenColorPicker(key) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            let raw = w.form_fields.get(key).cloned().unwrap_or_default();
            let clean = raw.trim().trim_start_matches('#').to_ascii_uppercase();
            let (r, gg, b) = parse_optional_hex_rgb(&clean).unwrap_or((255, 136, 0));
            let (h, s, v) = rgb_to_hsv(r, gg, b);
            w.color_picker_key = key.to_string();
            w.color_hsv_h = h;
            w.color_hsv_s = s;
            w.color_hsv_v = v;
            w.color_hex_input = if clean.len() == 6 { clean } else { format!("{r:02X}{gg:02X}{b:02X}") };
            w.nav_right(WriteRightView::ColorPicker, 1.0);
        }
        WriteAction::ApplyColorPicker => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            let key = w.color_picker_key.clone();
            let clean = w.color_hex_input.trim().trim_start_matches('#').to_ascii_uppercase();
            let final_hex = if parse_optional_hex_rgb(&clean).is_some() {
                clean
            } else {
                let (r, gg, b) = hsv_to_rgb(w.color_hsv_h, w.color_hsv_s, w.color_hsv_v);
                format!("{r:02X}{gg:02X}{b:02X}")
            };
            if !key.is_empty() {
                w.form_fields.insert(key, final_hex);
            }
            w.nav_right(WriteRightView::RecordForm, -1.0);
        }
        WriteAction::OpenFilamentTagsPicker => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            let raw = w.form_fields.get("tags").cloned().unwrap_or_default();
            w.filament_selected_items = raw
                .split(',')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect();
            w.filament_tags_search.clear();
            w.nav_right(WriteRightView::FilamentTagsPicker, 1.0);
        }
        WriteAction::ApplyFilamentTags => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            let ordered: Vec<&'static str> = OPEN_PRINT_TAG_CATEGORIES
                .iter()
                .flat_map(|c| c.tags.iter().copied())
                .filter(|t| w.filament_selected_items.contains(*t))
                .collect();
            w.form_fields.insert("tags".to_string(), ordered.join(", "));
            w.nav_right(WriteRightView::RecordForm, -1.0);
        }
        WriteAction::OpenFilamentCertsPicker => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            let raw = w.form_fields.get("certifications").cloned().unwrap_or_default();
            w.filament_selected_items = raw
                .split(',')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect();
            w.nav_right(WriteRightView::FilamentCertsPicker, 1.0);
        }
        WriteAction::ApplyFilamentCerts => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            let ordered: Vec<&'static str> = OPEN_PRINT_TAG_CERTS
                .iter()
                .copied()
                .filter(|c| w.filament_selected_items.contains(*c))
                .collect();
            w.form_fields
                .insert("certifications".to_string(), ordered.join(", "));
            w.nav_right(WriteRightView::RecordForm, -1.0);
        }
        WriteAction::ClearFilamentSelection => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.filament_selected_items.clear();
        }
        WriteAction::BackToRecordForm => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.nav_right(WriteRightView::RecordForm, -1.0);
        }
        WriteAction::ApplyPreset { field, value, extra } => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            w.form_fields.insert(field.to_string(), value);
            if let Some((ek, ev)) = extra {
                w.form_fields.insert(ek.to_string(), ev);
            }
            w.nav_right(WriteRightView::RecordForm, -1.0);
        }
        WriteAction::ApplyWifi(wp) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            w.form_fields.insert("ssid".to_string(), wp.ssid);
            w.form_fields.insert("password".to_string(), wp.password);
            w.form_fields.insert("auth".to_string(), wp.auth);
            w.form_fields.insert("enc".to_string(), wp.enc);
            w.nav_right(WriteRightView::RecordForm, -1.0);
        }
        WriteAction::ApplyBt(bt) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            w.form_fields.insert("mac".to_string(), bt.mac);
            w.form_fields.insert("name".to_string(), bt.name);
            w.nav_right(WriteRightView::RecordForm, -1.0);
        }
        WriteAction::ApplyContact(contact) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let w = &mut g.tools_write;
            match w.form_type {
                NdefRecordType::Phone | NdefRecordType::Sms => {
                    if !contact.phone.trim().is_empty() {
                        w.form_fields.insert("phone".to_string(), contact.phone);
                    }
                }
                NdefRecordType::Email => {
                    if !contact.email.trim().is_empty() {
                        w.form_fields.insert("to".to_string(), contact.email);
                    }
                }
                NdefRecordType::Emergency => {
                    if !contact.name.trim().is_empty() {
                        w.form_fields.insert("contactName".to_string(), contact.name);
                    }
                    if !contact.phone.trim().is_empty() {
                        w.form_fields.insert("contactPhone".to_string(), contact.phone);
                    }
                }
                NdefRecordType::Vcard => {
                    w.form_fields.insert("name".to_string(), contact.name);
                    w.form_fields.insert("org".to_string(), contact.org);
                    w.form_fields.insert("phone".to_string(), contact.phone);
                    w.form_fields.insert("email".to_string(), contact.email);
                    w.form_fields.insert("address".to_string(), contact.address);
                    w.form_fields.insert("website".to_string(), contact.website);
                }
                _ => {}
            }
            w.nav_right(WriteRightView::RecordForm, -1.0);
        }
        WriteAction::RefreshWifi => {
            let (sink, c) = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.wifi_loading = true;
                (g.tools_write.async_updates.clone(), ctx.clone())
            };
            spawn_wifi_scan(sink, c);
        }
        WriteAction::RefreshBt => {
            let (sink, c) = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.bt_loading = true;
                (g.tools_write.async_updates.clone(), ctx.clone())
            };
            spawn_bt_scan(sink, c);
        }
        WriteAction::LookupPlayStore(input) => {
            let (rt, sink, c) = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.play_busy = true;
                g.tools_write.play_status = None;
                (g.rt.clone(), g.tools_write.async_updates.clone(), ctx.clone())
            };
            rt.spawn(async move {
                let found = resolve_play_store_package_id(&input).await;
                sink.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(AsyncWriteUpdate::PlayResolved(found));
                c.request_repaint();
            });
        }
        WriteAction::SetAppLinkMode(mode) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.app_link_mode = mode;
            if !mode {
                g.tools_write.play_status = None;
            }
        }
        WriteAction::FetchPhoneApps => {
            let g_ipc = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.app_link_mode = false;
                g.tools_write.picker_search.clear();
                g.tools_write.phone_sync_error = None;
                g.tools_write.phone_apps_loading = true;
                g.tools_write.phone_apps_req_at = Some(Instant::now());
                g.ipc.clone()
            };
            if !g_ipc.request_remote_apps() {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.phone_apps_loading = false;
                g.tools_write.phone_apps_req_at = None;
                g.tools_write.phone_sync_error = Some(g.t("tools_write_sync_timeout").to_string());
            }
        }
        WriteAction::FetchPhoneContacts => {
            let g_ipc = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.phone_contacts_loading = true;
                g.tools_write.phone_contacts_req_at = Some(Instant::now());
                g.tools_write.phone_contacts_perm_missing = false;
                g.tools_write.phone_sync_error = None;
                g.tools_write.phone_contacts.clear();
                g.ipc.clone()
            };
            if !g_ipc.request_remote_contacts() {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.phone_contacts_loading = false;
                g.tools_write.phone_contacts_req_at = None;
                g.tools_write.phone_sync_error = Some(g.t("tools_write_sync_timeout").to_string());
            }
        }
        WriteAction::ToggleGoogleSetup => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.google_setup_open = !g.tools_write.google_setup_open;
        }
        WriteAction::ConnectGoogleContacts => {
            let spawn_args = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                let w = &mut g.tools_write;
                let id_trim = w.google_client_id_input.trim().to_string();
                let sec_trim = w.google_client_secret_input.trim().to_string();
                let cfg = if !id_trim.is_empty() {
                    let c = GoogleOAuthClientConfig {
                        client_id: id_trim,
                        client_secret: sec_trim,
                    };
                    save_google_client_config(&c);
                    c
                } else {
                    let disk_cfg = load_google_client_config();
                    if !disk_cfg.client_id.trim().is_empty() {
                        w.google_client_id_input = disk_cfg.client_id.clone();
                        w.google_client_secret_input = disk_cfg.client_secret.clone();
                    }
                    disk_cfg
                };
                if cfg.client_id.trim().is_empty() {
                    w.google_setup_open = !w.google_setup_open;
                    None
                } else {
                    w.google_contacts_loading = true;
                    w.google_contacts_error = None;
                    w.google_setup_open = false;
                    let updates = w.async_updates.clone();
                    Some((
                        cfg,
                        snap.lang_is_es,
                        g.rt.clone(),
                        updates,
                        ctx.clone(),
                    ))
                }
            };
            if let Some((cfg, is_es, rt, sink, c)) = spawn_args {
                rt.spawn(async move {
                    let res = connect_and_fetch_google_contacts(cfg, is_es).await;
                    sink.lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(AsyncWriteUpdate::GoogleContactsLoaded(res));
                    c.request_repaint();
                });
            }
        }
        WriteAction::PickFileForRecord => {
            let path = pick_open_file(
                if snap.lang_is_es { "Seleccionar archivo" } else { "Select file" },
                &[("All files", "*.*")],
            );
            if let Some(p) = path {
                let uri = format!("file:///{}", p.to_string_lossy().replace('\\', "/"));
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.form_fields.insert("url".to_string(), uri);
                g.tools_write.nav_right(WriteRightView::RecordForm, -1.0);
            }
        }
        WriteAction::ToggleFilePhoneList(show) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.file_picker_show_phone = show;
            g.tools_write.picker_search.clear();
        }
        WriteAction::SetFileScope(scope) => {
            let (ipc, sc) = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.phone_files_scope = scope.to_string();
                g.tools_write.phone_files_loading = true;
                g.tools_write.phone_files_req_at = Some(Instant::now());
                g.tools_write.phone_sync_error = None;
                g.tools_write.file_picker_show_phone = true;
                (g.ipc.clone(), scope.to_string())
            };
            if !ipc.request_remote_files(sc) {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.phone_files_loading = false;
                g.tools_write.phone_files_req_at = None;
                g.tools_write.phone_sync_error = Some(g.t("tools_write_sync_timeout").to_string());
            }
        }
        WriteAction::FetchPhoneFiles => {
            let (ipc, sc) = {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.file_picker_show_phone = true;
                g.tools_write.phone_files_loading = true;
                g.tools_write.phone_files_req_at = Some(Instant::now());
                g.tools_write.phone_sync_error = None;
                (g.ipc.clone(), g.tools_write.phone_files_scope.clone())
            };
            if !ipc.request_remote_files(sc) {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.tools_write.phone_files_loading = false;
                g.tools_write.phone_files_req_at = None;
                g.tools_write.phone_sync_error = Some(g.t("tools_write_sync_timeout").to_string());
            }
        }
        WriteAction::ApplyRemoteFile(uri) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.form_fields.insert("url".to_string(), uri);
            g.tools_write.nav_right(WriteRightView::RecordForm, -1.0);
        }
        WriteAction::ToggleVerify => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.verify_after_write = !g.tools_write.verify_after_write;
        }
        WriteAction::TriggerWriteNow => {
            trigger_physical_write(core, snap, ctx);
        }
        WriteAction::CancelWait => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.waiting_for_tag = false;
            g.tools_write.write_busy = false;
            g.tools_write.last_sync_auto_uid = None;
            g.tools_write.last_result = None;
            g.tools_write.nav_right(WriteRightView::Queue, -1.0);
        }
        WriteAction::DismissResult => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.last_result = None;
            g.tools_write.nav_right(WriteRightView::Queue, -1.0);
        }
        WriteAction::EnableSync => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let mut s = g.live.ui_settings.clone();
            s.tools_sync_enabled = true;
            g.live.ui_settings.tools_sync_enabled = true;
            g.ui_settings_dirty_until = Some(Instant::now() + Duration::from_millis(900));
            let ipc = g.ipc.clone();
            g.rt.spawn(async move {
                ipc.update_ui_settings(s).await;
                let _ = ipc.send_command(IpcCommand::SetPaused { paused: false }).await;
            });
        }
        WriteAction::ImportFromLastTag => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(last_scan) = g.tools_read_history.first().cloned() {
                let imported: Vec<NdefRecordSpec> = last_scan
                    .ndef_records
                    .iter()
                    .filter_map(parsed_record_to_spec)
                    .collect();
                let count = imported.len();
                if count > 0 {
                    g.tools_write.records = imported;
                    g.tools_write.nav_right(WriteRightView::Queue, -1.0);
                    g.tools_write.nav_left(WriteLeftView::Root, -1.0);
                    g.tools_write.last_result = Some((
                        true,
                        if snap.lang_is_es {
                            format!("{count} registros importados de {}", last_scan.uid_colon_hex)
                        } else {
                            format!("Imported {count} records from {}", last_scan.uid_colon_hex)
                        },
                    ));
                }
            }
        }
        WriteAction::OpenSaveProfile => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.save_prof_name.clear();
            g.tools_write.save_prof_notes.clear();
            g.tools_write.nav_right(WriteRightView::SaveProfile, 1.0);
        }
        WriteAction::CommitSaveProfile => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let recs = g.tools_write.records.clone();
            let name = g.tools_write.save_prof_name.clone();
            let notes = g.tools_write.save_prof_notes.clone();
            if !recs.is_empty() {
                let saved = save_or_update_profile(&mut g.tools_write.profiles, &name, &notes, recs, None);
                g.tools_write.nav_right(WriteRightView::Queue, -1.0);
                g.tools_write.nav_left(WriteLeftView::Root, -1.0);
                g.tools_write.last_result = Some((
                    true,
                    if snap.lang_is_es {
                        format!("Perfil guardado: {}", saved.name)
                    } else {
                        format!("Profile saved: {}", saved.name)
                    },
                ));
            }
        }
        WriteAction::OpenProfilesList => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.profile_search.clear();
            g.tools_write.nav_right(WriteRightView::Profiles, 1.0);
        }
        WriteAction::LoadProfile(idx) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(p) = g.tools_write.profiles.get(idx).cloned() {
                g.tools_write.records = p.records;
                g.tools_write.nav_right(WriteRightView::Queue, -1.0);
                g.tools_write.nav_left(WriteLeftView::Root, -1.0);
                g.tools_write.last_result = Some((
                    true,
                    if snap.lang_is_es {
                        format!("Perfil cargado: {}", p.name)
                    } else {
                        format!("Loaded profile: {}", p.name)
                    },
                ));
            }
        }
        WriteAction::DeleteProfile(id) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            delete_profile(&mut g.tools_write.profiles, &id);
        }
        WriteAction::ExportProfilesJson => {
            if let Some(path) = pick_save_file(
                if snap.lang_is_es { "Exportar perfiles JSON" } else { "Export profiles JSON" },
                &[("JSON files", "*.json")],
                "nfc_bridge_profiles.json",
            ) {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                let target = if path.extension().is_none() {
                    path.with_extension("json")
                } else {
                    path
                };
                match export_profiles_json(&g.tools_write.profiles)
                    .and_then(|json| std::fs::write(&target, json).map_err(|e| e.to_string()))
                {
                    Ok(()) => {
                        g.tools_write.nav_left(WriteLeftView::Root, -1.0);
                        g.tools_write.last_result = Some((
                            true,
                            if snap.lang_is_es {
                                format!("Exportado a {}", target.display())
                            } else {
                                format!("Exported to {}", target.display())
                            },
                        ));
                    }
                    Err(e) => g.tools_write.last_result = Some((false, e)),
                }
            }
        }
        WriteAction::ImportProfilesJson => {
            if let Some(path) = pick_open_file(
                if snap.lang_is_es { "Importar perfiles JSON" } else { "Import profiles JSON" },
                &[("JSON files", "*.json")],
            ) {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                match std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|raw| import_profiles_json(&mut g.tools_write.profiles, &raw))
                {
                    Ok(cnt) => {
                        g.tools_write.nav_left(WriteLeftView::Root, -1.0);
                        g.tools_write.last_result = Some((
                            true,
                            if snap.lang_is_es {
                                format!("{cnt} perfiles importados")
                            } else {
                                format!("Imported {cnt} profiles")
                            },
                        ));
                    }
                    Err(e) => g.tools_write.last_result = Some((false, e)),
                }
            }
        }
        WriteAction::ImportCsvBatches => {
            if let Some(path) = pick_open_file(
                if snap.lang_is_es { "Importar CSV por lotes" } else { "Import CSV batches" },
                &[("CSV files", "*.csv"), ("All files", "*.*")],
            ) {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                if let Ok(raw) = std::fs::read_to_string(&path) {
                    let batches = parse_csv_to_batches(&raw);
                    if !batches.is_empty() {
                        let cnt = batches.len();
                        g.tools_write.records = batches[0].clone();
                        g.tools_write.csv_queue = batches;
                        g.tools_write.csv_cursor = 0;
                        g.tools_write.nav_right(WriteRightView::Queue, -1.0);
                        g.tools_write.nav_left(WriteLeftView::Root, -1.0);
                        g.tools_write.last_result = Some((
                            true,
                            if snap.lang_is_es {
                                format!("Lote CSV cargado ({cnt} etiquetas)")
                            } else {
                                format!("CSV batch loaded ({cnt} tags)")
                            },
                        ));
                    } else {
                        g.tools_write.last_result = Some((
                            false,
                            if snap.lang_is_es {
                                "El CSV no contiene filas NDEF válidas".to_string()
                            } else {
                                "CSV contains no valid NDEF rows".to_string()
                            },
                        ));
                    }
                }
            }
        }
        WriteAction::CsvPrev => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            if g.tools_write.csv_cursor > 0 {
                g.tools_write.csv_cursor -= 1;
                let idx = g.tools_write.csv_cursor;
                if let Some(row) = g.tools_write.csv_queue.get(idx).cloned() {
                    g.tools_write.records = row;
                }
            }
        }
        WriteAction::CsvNext => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            if g.tools_write.csv_cursor + 1 < g.tools_write.csv_queue.len() {
                g.tools_write.csv_cursor += 1;
                let idx = g.tools_write.csv_cursor;
                if let Some(row) = g.tools_write.csv_queue.get(idx).cloned() {
                    g.tools_write.records = row;
                }
            }
        }
        WriteAction::CsvLoadCurrent => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            let idx = g.tools_write.csv_cursor;
            if let Some(row) = g.tools_write.csv_queue.get(idx).cloned() {
                g.tools_write.records = row;
                g.tools_write.nav_right(WriteRightView::Queue, -1.0);
            }
        }
        WriteAction::CsvClear => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_write.csv_queue.clear();
            g.tools_write.csv_cursor = 0;
        }
        WriteAction::ToggleHce => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            if g.tools_write.hce_active {
                if g.ipc.request_hce_command(false, String::new(), String::new()) {
                    g.tools_write.hce_active = false;
                    g.tools_write.hce_summary.clear();
                }
            } else {
                let bytes = encode_message_bytes(&g.tools_write.records);
                if bytes.is_empty() {
                    return;
                }
                let summary = g
                    .tools_write
                    .records
                    .first()
                    .map(summarize_spec)
                    .unwrap_or_else(|| format!("{} bytes", bytes.len()));
                let hex = encode_hex_upper(&bytes);
                if g.ipc.request_hce_command(true, hex, summary.clone()) {
                    g.tools_write.hce_active = true;
                    g.tools_write.hce_summary = summary;
                    g.tools_write.nav_left(WriteLeftView::Root, -1.0);
                } else {
                    g.tools_write.last_result = Some((
                        false,
                        if snap.lang_is_es {
                            "Conecta un teléfono Android por Sync para emular HCE".to_string()
                        } else {
                            "Connect an Android phone via Sync to emulate HCE".to_string()
                        },
                    ));
                }
            }
        }
    }
}

fn trigger_physical_write(
    core: &Arc<Mutex<SharedUiCore>>,
    snap: &WriteSnapshot,
    ctx: &egui::Context,
) {
    let (ndef_bytes, verify, pcsc_mon, ipc, sink) = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let bytes = encode_message_bytes(&g.tools_write.records);
        if bytes.is_empty() {
            return;
        }
        let verify = g.tools_write.verify_after_write;
        let sync_ready = snap.tools_sync_enabled && snap.driver_online && snap.connected && !snap.paused;
        let has_pcsc = !snap.pcsc_readers.is_empty();

        if !sync_ready && !has_pcsc {
            g.tools_write.waiting_for_tag = false;
            g.tools_write.write_busy = false;
            g.tools_write.last_result = Some((
                false,
                if snap.lang_is_es {
                    "Activa Sync o conecta un lector NFC PC/SC por USB para escribir".to_string()
                } else {
                    "Enable Sync or attach a USB PC/SC reader to write".to_string()
                },
            ));
            g.tools_write.nav_right(WriteRightView::WriteProgress, 1.0);
            return;
        }

        if sync_ready && snap.live_tag_present {
            g.tools_write.write_busy = true;
            g.tools_write.waiting_for_tag = false;
            g.tools_write.last_result = None;
            g.tools_write.nav_right(WriteRightView::WriteProgress, 1.0);
            let hex = encode_hex_upper(&bytes);
            if !g.ipc.request_write_tag(hex, verify) {
                g.tools_write.write_busy = false;
                g.tools_write.last_result = Some((false, "IPC Write dispatch failed".to_string()));
            }
            return;
        }

        if has_pcsc {
            // Intenta escritura directa si ya hay tarjeta en el lector PC/SC; si responde "Acerca una etiqueta...", pasa a modo espera.
            g.tools_write.write_busy = true;
            g.tools_write.waiting_for_tag = true;
            g.tools_write.last_result = None;
            g.tools_write.nav_right(WriteRightView::WriteProgress, 1.0);
        } else {
            // Sync listo sin etiqueta presente -> esperar etiqueta con radar animado
            g.tools_write.waiting_for_tag = true;
            g.tools_write.last_sync_auto_uid = None;
            g.tools_write.last_result = None;
            g.tools_write.nav_right(WriteRightView::WriteProgress, 1.0);
            return;
        }

        (
            bytes,
            verify,
            g.pcsc.clone(),
            g.ipc.clone(),
            g.tools_write.async_updates.clone(),
        )
    };
    let _ = ipc;
    let c = ctx.clone();
    std::thread::Builder::new()
        .name("nb-pcsc-write".to_string())
        .spawn(move || {
            let res = pcsc_mon.trigger_write_pcsc(ndef_bytes, verify);
            sink.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(AsyncWriteUpdate::PcscWriteDone(res));
            c.request_repaint();
        })
        .ok();
}

pub(crate) fn poll_tools_write(core: &Arc<Mutex<SharedUiCore>>, ctx: &egui::Context) {
    let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
    if g.product_slug != "tools" {
        return;
    }

    let async_updates = g.tools_write.take_async_updates();
    for upd in async_updates {
        match upd {
            AsyncWriteUpdate::PlayResolved(pkg_opt) => {
                g.tools_write.play_busy = false;
                if let Some(pkg) = pkg_opt {
                    g.tools_write
                        .form_fields
                        .insert("package".to_string(), pkg);
                    g.tools_write.play_status = None;
                    g.tools_write.nav_right(WriteRightView::RecordForm, -1.0);
                } else {
                    let msg = if g.i18n.resolve_lang_code(g.current_lang()) == "es" {
                        "No se encontró un package ID válido en ese enlace".to_string()
                    } else {
                        "Could not resolve a valid Android package ID".to_string()
                    };
                    g.tools_write.play_status = Some(msg);
                }
            }
            AsyncWriteUpdate::WifiLoaded(list) => {
                g.tools_write.wifi_profiles = list;
                g.tools_write.wifi_loading = false;
                g.tools_write.wifi_loaded_once = true;
            }
            AsyncWriteUpdate::BtLoaded(list) => {
                g.tools_write.bt_devices = list;
                g.tools_write.bt_loading = false;
                g.tools_write.bt_loaded_once = true;
            }
            AsyncWriteUpdate::GoogleContactsLoaded(res) => {
                g.tools_write.google_contacts_loading = false;
                match res {
                    Ok(list) => {
                        g.tools_write.google_contacts = list;
                        g.tools_write.google_contacts_error = None;
                    }
                    Err(e) => {
                        g.tools_write.google_contacts_error = Some(e);
                    }
                }
            }
            AsyncWriteUpdate::PcscWriteDone(res) => {
                g.tools_write.write_busy = false;
                match res {
                    Ok((_, _, msg)) => {
                        g.tools_write.waiting_for_tag = false;
                        g.tools_write.last_result = Some((true, msg));
                        advance_csv_if_active(&mut g.tools_write);
                    }
                    Err(e) => {
                        if g.tools_write.waiting_for_tag
                            && (e.contains("Acerca una etiqueta") || e.contains("Hold"))
                        {
                            // Sigue esperando tarjeta PC/SC o Sync
                        } else {
                            g.tools_write.waiting_for_tag = false;
                            g.tools_write.last_result = Some((false, e));
                        }
                    }
                }
            }
        }
    }

    for res in g.ipc.take_write_results() {
        g.tools_write.write_busy = false;
        g.tools_write.waiting_for_tag = false;
        g.tools_write.last_result = Some((res.success, res.message));
        if res.success {
            advance_csv_if_active(&mut g.tools_write);
        }
    }

    for hce in g.ipc.take_hce_results() {
        g.tools_write.hce_active = hce.active;
        if !hce.success {
            g.tools_write.last_result = Some((false, hce.message));
        }
    }

    for apps in g.ipc.take_remote_apps() {
        let prev_icons: HashMap<String, String> = g
            .tools_write
            .phone_apps
            .iter()
            .filter(|a| !a.icon_rgba_b64.is_empty())
            .map(|a| (a.pkg.clone(), a.icon_rgba_b64.clone()))
            .collect();
        let mut merged = apps;
        for app in &mut merged {
            if app.icon_rgba_b64.is_empty() {
                if let Some(prev) = prev_icons.get(&app.pkg) {
                    app.icon_rgba_b64 = prev.clone();
                }
            }
        }
        g.tools_write.phone_apps = merged;
        g.tools_write.phone_apps_loading = false;
        g.tools_write.phone_apps_req_at = None;
        g.tools_write.phone_apps_loaded = true;
        g.tools_write.phone_sync_error = None;
        save_cached_apps(&g.tools_write.phone_apps);
        ctx.request_repaint();
    }

    let icon_batches = g.ipc.take_remote_app_icons();
    if !icon_batches.is_empty() {
        let mut by_pkg: HashMap<String, String> = HashMap::new();
        for batch in icon_batches {
            for ico in batch {
                if !ico.pkg.is_empty() && !ico.rgba_b64.is_empty() {
                    by_pkg.insert(ico.pkg, ico.rgba_b64);
                }
            }
        }
        if !by_pkg.is_empty() {
            let mut updated_pkgs = Vec::new();
            for app in &mut g.tools_write.phone_apps {
                if let Some(b64) = by_pkg.get(&app.pkg) {
                    app.icon_rgba_b64 = b64.clone();
                    updated_pkgs.push(app.pkg.clone());
                }
            }
            let updated_set: std::collections::HashSet<String> = updated_pkgs.into_iter().collect();
            g.tools_write.app_icon_textures.retain(|k, _| {
                let base = k.split('@').next().unwrap_or(k.as_str());
                !updated_set.contains(base)
            });
            save_cached_apps(&g.tools_write.phone_apps);
            ctx.request_repaint();
        }
    }

    for (scope, files) in g.ipc.take_remote_files() {
        g.tools_write.phone_files_scope = scope;
        g.tools_write.phone_files = files;
        g.tools_write.phone_files_loading = false;
        g.tools_write.phone_files_req_at = None;
        g.tools_write.phone_files_loaded = true;
        g.tools_write.phone_sync_error = None;
        ctx.request_repaint();
    }

    for (status, chunk) in g.ipc.take_remote_contacts() {
        g.tools_write.phone_sync_error = None;
        match status.as_str() {
            "contacts_denied" => {
                g.tools_write.phone_contacts_loading = false;
                g.tools_write.phone_contacts_req_at = None;
                g.tools_write.phone_contacts_perm_missing = true;
            }
            "disconnected" => {
                g.tools_write.phone_contacts_loading = false;
                g.tools_write.phone_contacts_req_at = None;
            }
            "contacts_chunk" => {
                g.tools_write.phone_contacts.extend(chunk);
                g.tools_write.phone_contacts_req_at = Some(Instant::now());
            }
            "contacts_done" => {
                g.tools_write.phone_contacts.extend(chunk);
                g.tools_write.phone_contacts_loading = false;
                g.tools_write.phone_contacts_req_at = None;
            }
            _ => {
                g.tools_write.phone_contacts.extend(chunk);
                g.tools_write.phone_contacts_loading = false;
                g.tools_write.phone_contacts_req_at = None;
            }
        }
        ctx.request_repaint();
    }

    let sync_timeout = Duration::from_secs(8);
    let now = Instant::now();
    if g.tools_write.phone_apps_loading
        && g.tools_write.phone_apps_req_at.is_some_and(|t| now.saturating_duration_since(t) >= sync_timeout)
    {
        g.tools_write.phone_apps_loading = false;
        g.tools_write.phone_apps_req_at = None;
        g.tools_write.phone_sync_error = Some(g.t("tools_write_sync_timeout").to_string());
        ctx.request_repaint();
    }
    if g.tools_write.phone_contacts_loading
        && g.tools_write.phone_contacts_req_at.is_some_and(|t| now.saturating_duration_since(t) >= sync_timeout)
    {
        g.tools_write.phone_contacts_loading = false;
        g.tools_write.phone_contacts_req_at = None;
        g.tools_write.phone_sync_error = Some(g.t("tools_write_sync_timeout").to_string());
        ctx.request_repaint();
    }
    if g.tools_write.phone_files_loading
        && g.tools_write.phone_files_req_at.is_some_and(|t| now.saturating_duration_since(t) >= sync_timeout)
    {
        g.tools_write.phone_files_loading = false;
        g.tools_write.phone_files_req_at = None;
        g.tools_write.phone_sync_error = Some(g.t("tools_write_sync_timeout").to_string());
        ctx.request_repaint();
    }

    // Si estamos esperando etiqueta para escribir en modo Escribir:
    if g.tools_tab == crate::ui::state::ToolsTab::Write
        && g.tools_write.waiting_for_tag
        && !g.tools_write.write_busy
    {
        let sync_ready = g.live.ui_settings.tools_sync_enabled
            && g.live.driver_online
            && g.live.connected
            && !g.live.paused;
        if sync_ready && g.live.tag_present {
            if let Some(ref uid) = g.live.tag_uid {
                if g.tools_write.last_sync_auto_uid.as_deref() != Some(uid.as_str()) {
                    g.tools_write.last_sync_auto_uid = Some(uid.clone());
                    let bytes = encode_message_bytes(&g.tools_write.records);
                    if !bytes.is_empty() {
                        g.tools_write.write_busy = true;
                        let hex = encode_hex_upper(&bytes);
                        let verify = g.tools_write.verify_after_write;
                        if !g.ipc.request_write_tag(hex, verify) {
                            g.tools_write.write_busy = false;
                        }
                    }
                }
            }
        } else if !g.pcsc.readers().is_empty() {
            let should_probe = g
                .tools_write
                .last_pcsc_probe_at
                .map(|t| t.elapsed() >= Duration::from_millis(650))
                .unwrap_or(true);
            if should_probe {
                g.tools_write.last_pcsc_probe_at = Some(Instant::now());
                let bytes = encode_message_bytes(&g.tools_write.records);
                if !bytes.is_empty() {
                    g.tools_write.write_busy = true;
                    let verify = g.tools_write.verify_after_write;
                    let pcsc_mon = g.pcsc.clone();
                    let sink = g.tools_write.async_updates.clone();
                    let c = ctx.clone();
                    std::thread::Builder::new()
                        .name("nb-pcsc-wait-write".to_string())
                        .spawn(move || {
                            let res = pcsc_mon.trigger_write_pcsc(bytes, verify);
                            sink.lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .push(AsyncWriteUpdate::PcscWriteDone(res));
                            c.request_repaint();
                        })
                        .ok();
                }
            }
        }
    }
}

fn advance_csv_if_active(w: &mut ToolsWriteState) {
    if !w.csv_queue.is_empty() && w.csv_cursor + 1 < w.csv_queue.len() {
        w.csv_cursor += 1;
        if let Some(next_recs) = w.csv_queue.get(w.csv_cursor).cloned() {
            w.records = next_recs;
        }
    }
}

fn spawn_wifi_scan(sink: Arc<Mutex<Vec<AsyncWriteUpdate>>>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("nb-wifi-scan".to_string())
        .spawn(move || {
            let list = enumerate_windows_wifi_profiles();
            sink.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(AsyncWriteUpdate::WifiLoaded(list));
            ctx.request_repaint();
        })
        .ok();
}

fn spawn_bt_scan(sink: Arc<Mutex<Vec<AsyncWriteUpdate>>>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("nb-bt-scan".to_string())
        .spawn(move || {
            let list = enumerate_windows_bluetooth_devices();
            sink.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(AsyncWriteUpdate::BtLoaded(list));
            ctx.request_repaint();
        })
        .ok();
}

// ── Primitivas compartidas de layout/pintado para `Escribir` ───────────────

fn render_nav_header(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    title: &str,
    back_id: Id,
    _extra: Option<(char, Id)>,
) -> bool {
    render_nav_header_pair(ui, pal, title, back_id, None).0
}

fn render_nav_header_pair(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    title: &str,
    back_id: Id,
    extra: Option<(char, Id)>,
) -> (bool, bool) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::hover());

    let back_r = Rect::from_min_size(Pos2::new(r.min.x, r.center().y - 13.0), Vec2::splat(26.0));
    let back_resp = ui.interact(back_r, back_id, Sense::click());
    if back_resp.hovered() {
        ui.painter()
            .rect_filled(back_r, CornerRadius::same(7), pal.surface_elevated);
    }
    paint_glyph(
        ui.painter(),
        back_r.center(),
        glyph::ARROW_BACK,
        16.0,
        if back_resp.hovered() {
            pal.on_surface
        } else {
            pal.on_surface_muted
        },
    );

    let title_font = semibold(14.5);
    let dy = cap_center_offset_y(ui.painter(), &title_font);
    let max_tw = (r.width() - if extra.is_some() { 68.0 } else { 36.0 }).max(60.0);
    let gal = ui.painter().layout_no_wrap(
        ellipsize(title, max_tw, 14.5),
        title_font,
        pal.on_surface,
    );
    ui.painter().galley(
        Pos2::new(r.min.x + 32.0, r.center().y - dy),
        gal,
        pal.on_surface,
    );

    let mut extra_clicked = false;
    if let Some((ic, eid)) = extra {
        let er = Rect::from_min_size(
            Pos2::new(r.max.x - 28.0, r.center().y - 14.0),
            Vec2::splat(28.0),
        );
        let eresp = ui.interact(er, eid, Sense::click());
        ui.painter().rect(
            er,
            CornerRadius::same(8),
            if eresp.hovered() {
                pal.accent_soft
            } else {
                pal.surface_elevated
            },
            Stroke::new(
                1.0,
                if eresp.hovered() {
                    pal.accent_border
                } else {
                    pal.outline
                },
            ),
            StrokeKind::Inside,
        );
        paint_glyph(
            ui.painter(),
            er.center(),
            ic,
            15.0,
            if eresp.hovered() {
                pal.accent_on_soft
            } else {
                pal.on_surface
            },
        );
        extra_clicked = eresp.clicked();
    }

    (back_resp.clicked(), extra_clicked)
}

fn render_search_box(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    buf: &mut String,
    hint: &str,
    id: Id,
) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
    ui.painter().rect(
        r,
        CornerRadius::same(8),
        pal.surface_card,
        Stroke::new(1.0, pal.outline),
        StrokeKind::Inside,
    );
    paint_glyph(
        ui.painter(),
        Pos2::new(r.min.x + 15.0, r.center().y),
        glyph::SEARCH,
        14.0,
        pal.on_surface_muted,
    );
    let has_clear = !buf.is_empty();
    let left_x = r.min.x + 28.0;
    let right_x = r.max.x - if has_clear { 26.0 } else { 8.0 };
    let font = FontId::proportional(12.5);
    let text_h = ui
        .painter()
        .layout_no_wrap("Xg".to_string(), font.clone(), pal.on_surface)
        .size()
        .y
        .ceil()
        .clamp(14.0, 24.0);
    let text_rect = Rect::from_center_size(
        Pos2::new((left_x + right_x) * 0.5, r.center().y),
        Vec2::new((right_x - left_x).max(20.0), text_h),
    );
    let hint_col = if pal.is_dark {
        Color32::from_rgb(156, 163, 175)
    } else {
        pal.on_surface_muted
    };
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(Rect::from_min_max(
                Pos2::new(left_x, r.min.y + 2.0),
                Pos2::new(right_x, r.max.y - 2.0),
            )));
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let te = ui.add_sized(
                Vec2::new(text_rect.width(), text_h),
                egui::TextEdit::singleline(buf)
                    .id(id)
                    .frame(egui::Frame::NONE)
                    .margin(Margin::ZERO)
                    .font(font.clone())
                    .text_color(pal.on_surface)
                    .hint_text(RichText::new(hint).font(font).color(hint_col))
                    .clip_text(true),
            );
            if te.has_focus() {
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::same(8),
                    Stroke::new(1.0, pal.accent),
                    StrokeKind::Inside,
                );
            }
        },
    );
    if has_clear {
        let cr = Rect::from_min_size(Pos2::new(r.max.x - 24.0, r.center().y - 10.0), Vec2::splat(20.0));
        let cresp = ui.interact(cr, id.with("clr"), Sense::click());
        paint_glyph(
            ui.painter(),
            cr.center(),
            glyph::CLOSE,
            13.0,
            if cresp.hovered() { pal.on_surface } else { pal.on_surface_muted },
        );
        if cresp.clicked() {
            buf.clear();
        }
    }
}

fn render_centered_singleline(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    buf: &mut String,
    size: Vec2,
    hint: &str,
    id: Id,
    prefix: Option<&str>,
) -> egui::Response {
    let (box_r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        box_r,
        CornerRadius::same(8),
        pal.surface,
        Stroke::new(1.0, pal.outline),
        StrokeKind::Inside,
    );
    let font = FontId::proportional(12.5);
    let text_h = ui
        .painter()
        .layout_no_wrap("Xg".to_string(), font.clone(), pal.on_surface)
        .size()
        .y
        .ceil()
        .clamp(14.0, (size.y - 4.0).max(14.0));

    let mut left_pad = 10.0;
    if let Some(pfx) = prefix {
        let pgal = ui
            .painter()
            .layout_no_wrap(pfx.to_string(), semibold(12.2), pal.on_surface_muted);
        let pdy = cap_center_offset_y(ui.painter(), &semibold(12.2));
        let pw = pgal.size().x;
        ui.painter().galley(
            Pos2::new(box_r.min.x + 10.0, box_r.center().y - pdy),
            pgal,
            pal.on_surface_muted,
        );
        left_pad = 10.0 + pw + 4.0;
    }

    let left_x = box_r.min.x + left_pad;
    let right_x = box_r.max.x - 10.0;
    let text_rect = Rect::from_center_size(
        Pos2::new((left_x + right_x) * 0.5, box_r.center().y),
        Vec2::new((right_x - left_x).max(20.0), text_h),
    );
    let hint_col = if pal.is_dark {
        Color32::from_rgb(156, 163, 175)
    } else {
        pal.on_surface_muted
    };
    let mut inner_resp: Option<egui::Response> = None;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(Rect::from_min_max(
                Pos2::new(left_x - 2.0, box_r.min.y + 2.0),
                Pos2::new(right_x + 2.0, box_r.max.y - 2.0),
            )));
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let te = ui.add_sized(
                Vec2::new(text_rect.width(), text_h),
                egui::TextEdit::singleline(buf)
                    .id(id)
                    .frame(egui::Frame::NONE)
                    .margin(Margin::ZERO)
                    .font(font.clone())
                    .text_color(pal.on_surface)
                    .hint_text(RichText::new(hint).font(font).color(hint_col))
                    .clip_text(true),
            );
            if te.has_focus() {
                ui.painter().rect_stroke(
                    box_r,
                    CornerRadius::same(8),
                    Stroke::new(1.0, pal.accent),
                    StrokeKind::Inside,
                );
            }
            inner_resp = Some(te);
        },
    );
    inner_resp.unwrap()
}

fn render_styled_multiline(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    buf: &mut String,
    w: f32,
    h: f32,
    hint: &str,
    id: Id,
) {
    let (box_r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    ui.painter().rect(
        box_r,
        CornerRadius::same(8),
        pal.surface,
        Stroke::new(1.0, pal.outline),
        StrokeKind::Inside,
    );
    let font = FontId::proportional(12.5);
    let hint_col = if pal.is_dark {
        Color32::from_rgb(156, 163, 175)
    } else {
        pal.on_surface_muted
    };
    let inner_r = box_r.shrink2(Vec2::new(10.0, 8.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner_r), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(inner_r));
        let te = ui.add_sized(
            inner_r.size(),
            egui::TextEdit::multiline(buf)
                .id(id)
                .frame(egui::Frame::NONE)
                .margin(Margin::ZERO)
                .font(font.clone())
                .text_color(pal.on_surface)
                .hint_text(RichText::new(hint).font(font).color(hint_col)),
        );
        if te.has_focus() {
            ui.painter().rect_stroke(
                box_r,
                CornerRadius::same(8),
                Stroke::new(1.0, pal.accent),
                StrokeKind::Inside,
            );
        }
    });
}

fn is_color_hex_key(key: &str) -> bool {
    matches!(key, "colorHex" | "color2Hex" | "color3Hex" | "color4Hex")
}

fn parse_optional_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
        let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
        let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
        Some((r, g, b))
    } else {
        None
    }
}

fn contrast_icon_color(r: u8, g: u8, b: u8) -> Color32 {
    let lum = 0.2126 * (r as f32 / 255.0) + 0.7152 * (g as f32 / 255.0) + 0.0722 * (b as f32 / 255.0);
    if lum > 0.55 {
        Color32::from_rgb(20, 20, 24)
    } else {
        Color32::WHITE
    }
}

fn paint_compact_btn(
    painter: &egui::Painter,
    rect: Rect,
    pal: &ThemePalette,
    primary: bool,
    hovered: bool,
    label: &str,
) {
    painter.rect(
        rect,
        CornerRadius::same(7),
        if primary {
            pal.accent
        } else if hovered {
            pal.surface_elevated
        } else {
            pal.surface
        },
        Stroke::new(1.0, if primary { pal.accent } else { pal.outline }),
        StrokeKind::Inside,
    );
    let fg = if primary { pal.on_accent } else { pal.on_surface };
    let font = semibold(11.2);
    let gal = painter.layout_no_wrap(label.to_string(), font.clone(), fg);
    let dy = cap_center_offset_y(painter, &font);
    painter.galley(Pos2::new(rect.center().x - gal.size().x * 0.5, rect.center().y - dy), gal, fg);
}

fn paint_centered_btn(
    painter: &egui::Painter,
    rect: Rect,
    pal: &ThemePalette,
    primary: bool,
    hovered: bool,
    icon_ch: Option<char>,
    label: &str,
) {
    let bg = if primary {
        if hovered {
            Color32::from_rgb(
                pal.accent.r().saturating_add(14),
                pal.accent.g().saturating_add(14),
                pal.accent.b().saturating_add(14),
            )
        } else {
            pal.accent
        }
    } else if hovered {
        pal.surface_elevated
    } else {
        pal.surface
    };
    let border = if primary { pal.accent } else { pal.outline };
    let fg = if primary { pal.on_accent } else { pal.on_surface };
    painter.rect(
        rect,
        CornerRadius::same(8),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let font = semibold(12.2);
    let gal = painter.layout_no_wrap(label.to_string(), font.clone(), fg);
    let dy = cap_center_offset_y(painter, &font);
    if let Some(ic) = icon_ch {
        let ic_w = 14.0;
        let gap = 6.0;
        let total = ic_w + gap + gal.size().x;
        let sx = rect.center().x - total * 0.5;
        paint_glyph(painter, Pos2::new(sx + ic_w * 0.5, rect.center().y), ic, ic_w, fg);
        painter.galley(Pos2::new(sx + ic_w + gap, rect.center().y - dy), gal, fg);
    } else {
        painter.galley(
            Pos2::new(rect.center().x - gal.size().x * 0.5, rect.center().y - dy),
            gal,
            fg,
        );
    }
}

fn paint_small_btn(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    pos: Pos2,
    id: Id,
    label: &str,
    accent: bool,
) -> Option<()> {
    let font = semibold(11.0);
    let gal = ui.painter().layout_no_wrap(
        label.to_string(),
        font.clone(),
        if accent { pal.accent_on_soft } else { pal.on_surface },
    );
    let w = (gal.size().x + 14.0).min(86.0);
    let r = Rect::from_min_size(pos, Vec2::new(w, 22.0));
    let resp = ui.interact(r, id, Sense::click());
    ui.painter().rect(
        r,
        CornerRadius::same(6),
        if accent { pal.accent_soft } else if resp.hovered() { pal.surface_elevated } else { pal.surface },
        Stroke::new(1.0, if accent { pal.accent_border } else { pal.outline }),
        StrokeKind::Inside,
    );
    let dy = cap_center_offset_y(ui.painter(), &font);
    let fg = if accent { pal.accent_on_soft } else { pal.on_surface };
    ui.painter()
        .galley(Pos2::new(r.center().x - gal.size().x * 0.5, r.center().y - dy), gal, fg);
    if resp.clicked() { Some(()) } else { None }
}

fn paint_notice_card(
    ui: &mut egui::Ui,
    bg: Color32,
    border: Color32,
    fg: Color32,
    icon_ch: char,
    msg: &str,
    btn: Option<(&str, Id)>,
) -> bool {
    let w = ui.available_width();
    let reserve_btn = btn.map(|_| 78.0).unwrap_or(10.0);
    let text_gal = ui.painter().layout(
        msg.to_string(),
        FontId::proportional(11.5),
        fg,
        (w - 38.0 - reserve_btn).max(80.0),
    );
    let h = (text_gal.size().y + 16.0).max(36.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    ui.painter().rect(
        r,
        CornerRadius::same(9),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    paint_glyph(
        ui.painter(),
        Pos2::new(r.min.x + 16.0, r.center().y),
        icon_ch,
        15.0,
        fg,
    );
    ui.painter().galley(
        Pos2::new(r.min.x + 30.0, r.center().y - text_gal.size().y * 0.5),
        text_gal,
        fg,
    );
    if let Some((lbl, id)) = btn {
        let bfont = semibold(11.0);
        let bgal = ui.painter().layout_no_wrap(lbl.to_string(), bfont.clone(), fg);
        let bw = bgal.size().x + 14.0;
        let br = Rect::from_min_size(
            Pos2::new(r.max.x - bw - 8.0, r.center().y - 11.0),
            Vec2::new(bw, 22.0),
        );
        let resp = ui.interact(br, id, Sense::click());
        ui.painter().rect(
            br,
            CornerRadius::same(6),
            if resp.hovered() {
                Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 28)
            } else {
                Color32::TRANSPARENT
            },
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let dy = cap_center_offset_y(ui.painter(), &bfont);
        ui.painter()
            .galley(Pos2::new(br.center().x - bgal.size().x * 0.5, br.center().y - dy), bgal, fg);
        return resp.clicked();
    }
    false
}

fn ellipsize(s: &str, max_w: f32, font_size: f32) -> String {
    let approx_chars = (max_w / (font_size * 0.53)).floor().max(6.0) as usize;
    let total = s.chars().count();
    if total <= approx_chars {
        s.to_string()
    } else {
        s.chars()
            .take(approx_chars.saturating_sub(1))
            .chain(std::iter::once('…'))
            .collect()
    }
}
