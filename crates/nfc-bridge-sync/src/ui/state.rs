use super::theme::ThemePalette;
use crate::i18n::I18nCatalog;
use crate::ipc::{DesktopLiveState, DriverIpcClient, IpcCommand};
use crate::updater::{DesktopUpdater, UpdatesOverviewState};
use egui::{Color32, Pos2};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub(crate) struct IssuedQrView {
    pub(crate) method: String,
    pub(crate) pair_token: String,
    pub(crate) expires_at: Instant,
    pub(crate) uri: String,
    pub(crate) share_link: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OptionsTab {
    Appearance,
    Network,
    Updates,
    About,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToolsTab {
    Read,
    Write,
    Other,
    Tasks,
    Sync,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TraySubmenu {
    Devices,
    Qr,
}

pub(crate) struct SharedUiCore {
    pub(crate) ipc: DriverIpcClient,
    pub(crate) updater: DesktopUpdater,
    pub(crate) rt: tokio::runtime::Handle,
    pub(crate) i18n: I18nCatalog,
    pub(crate) product_slug: String,
    pub(crate) app_title: String,
    pub(crate) app_config: crate::AppConfig,
    pub(crate) autostart_enabled: bool,

    pub(crate) live: DesktopLiveState,
    pub(crate) updates: UpdatesOverviewState,

    // Control de ventanas
    pub(crate) main_visible: bool,
    pub(crate) main_want_focus: bool,
    pub(crate) options_open: bool,
    pub(crate) options_just_opened: bool,
    pub(crate) options_want_focus: bool,
    pub(crate) options_paint_stage: u8,
    pub(crate) options_target_pos: Option<Pos2>,
    pub(crate) tray_open: bool,
    pub(crate) tray_paint_stage: u8,
    pub(crate) tray_input_mask: u8,
    pub(crate) tray_opened_at: Option<Instant>,
    pub(crate) tray_closed_at: Option<Instant>,
    pub(crate) tray_pos: Option<Pos2>,
    pub(crate) tray_anchor_px: Option<(i32, i32)>,
    pub(crate) tray_submenu: Option<TraySubmenu>,
    pub(crate) tray_sub_paint_stage: u8,
    pub(crate) tray_sub_pos: Option<Pos2>,
    pub(crate) tray_sub_row_y: f32,
    pub(crate) tray_sub_hover_miss_since: Option<Instant>,
    pub(crate) tray_sub_switch_pending: Option<(TraySubmenu, Instant)>,
    pub(crate) tray_measured_height: Option<(bool, f32)>,
    pub(crate) should_quit: bool,

    // Estado visual de la ventana principal
    pub(crate) active_panel: String,
    pub(crate) qr_method: Option<String>,
    pub(crate) qr_data: Option<IssuedQrView>,
    pub(crate) qr_error: Option<String>,
    pub(crate) qr_loading: bool,
    pub(crate) live_relay_link: Option<String>,
    pub(crate) live_relay_pair_token: Option<String>,
    pub(crate) live_relay_expires_at: Option<Instant>,
    pub(crate) live_relay_loading: bool,
    pub(crate) last_handled_consumed_seq: u64,

    // Perfil / dropdown / renombrado inline
    pub(crate) device_dropdown_open: bool,
    pub(crate) editing_device_id: Option<String>,
    pub(crate) editing_device_name: String,

    // Inputs y feedback con protección anti-sobrescritura mientras se editan/guardan
    pub(crate) relay_url_buf: String,
    pub(crate) relay_url_inited: bool,

    pub(crate) options_tab: OptionsTab,
    pub(crate) sidebar_compact: bool,
    pub(crate) tools_tab: ToolsTab,
    pub(crate) tools_sidebar_expanded: bool,
    pub(crate) language_dropdown_open: bool,

    pub(crate) net_ip_buf: String,
    pub(crate) net_port_buf: String,
    pub(crate) net_dirty_until: Option<Instant>,
    pub(crate) net_feedback: Option<(String, bool, Instant)>,

    pub(crate) ui_settings_dirty_until: Option<Instant>,
    pub(crate) snapshot_dirty_until: Option<Instant>,
    pub(crate) auto_mobile_dirty_until: Option<Instant>,
    pub(crate) auto_mobile_optimistic: bool,

    // Selector HSV flotante
    pub(crate) color_picker_open: bool,
    pub(crate) color_picker_anchor: Pos2,
    pub(crate) hsv_h: f32,
    pub(crate) hsv_s: f32,
    pub(crate) hsv_v: f32,
    pub(crate) hsv_hex_buf: String,
    pub(crate) recent_accents: Vec<String>,

    // Misc y caché DWM/Visuals
    pub(crate) copied_key: Option<(String, Instant)>,
    pub(crate) upd_spin_until: Option<Instant>,
    pub(crate) restart_dismissed: bool,
    pub(crate) last_dwm_main_key: Option<(bool, Color32)>,
    pub(crate) last_dwm_opts_key: Option<(bool, Color32)>,
    pub(crate) last_dwm_tray_key: Option<(bool, Color32)>,
    pub(crate) last_dwm_tray_sub_key: Option<(bool, Color32)>,
    pub(crate) last_visuals_pal: Option<ThemePalette>,

    // Estado Tools -> Leer
    pub(crate) pcsc: crate::tools::pcsc::PcscMonitor,
    pub(crate) pcsc_spawned: bool,
    pub(crate) tools_read_history: Vec<crate::tools::TagScanResult>,
    pub(crate) tools_selected_scan_id: Option<String>,
    pub(crate) tools_read_raw_expanded: bool,
    pub(crate) tools_read_anim_t: f32,
    pub(crate) tools_read_anim_last_at: Option<Instant>,
    pub(crate) tools_read_last_split: bool,

    // Estado Tools -> Escribir
    pub(crate) tools_write: super::main_window::tools_write::ToolsWriteState,

    // Diagnóstico y Logs en Opciones -> Acerca de
    pub(crate) logs_errors_only: bool,
    pub(crate) logs_export_msg: Option<(String, Instant)>,
}

impl SharedUiCore {
    pub(crate) fn current_lang(&self) -> &str {
        &self.live.ui_settings.language
    }

    pub(crate) fn paused_reason_key(reason: Option<&str>) -> &'static str {
        match reason.map(|r| r.trim().to_ascii_lowercase()).as_deref() {
            Some("minimized") => "device_reader_paused_minimized",
            Some("screen_locked") => "device_reader_paused_locked",
            Some("nfc_disabled") => "device_reader_paused_nfc",
            _ => "device_reader_paused",
        }
    }

    pub(crate) fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.i18n.t(self.current_lang(), key)
    }

    pub(crate) fn t_vars(&self, key: &str, vars: &[(&str, &str)]) -> String {
        self.i18n.t_vars(self.current_lang(), key, vars)
    }

    pub(crate) fn palette(&self) -> ThemePalette {
        ThemePalette::from_settings(&self.live.ui_settings, &self.live.windows_accent_hex)
    }

    pub(crate) fn app_display_name(&self) -> String {
        if !self.updates.app_display_name.is_empty() {
            self.updates.app_display_name.clone()
        } else {
            let key = if self.updates.app_product == "tools" {
                "app_tools_name"
            } else {
                "app_sync_name"
            };
            self.t(key).to_string()
        }
    }

    pub(crate) fn open_options(&mut self, tab: Option<OptionsTab>) {
        if let Some(t) = tab {
            self.options_tab = t;
        }
        let was_open = self.options_open;
        self.options_open = true;
        if !was_open {
            self.options_just_opened = true;
            self.options_paint_stage = 1;
            self.options_target_pos = None;
        }
        self.options_want_focus = true;
    }

    pub(crate) fn close_options(&mut self) {
        self.options_open = false;
        self.options_paint_stage = 0;
        self.options_target_pos = None;
    }

    pub(crate) fn has_pending_update(&self) -> bool {
        self.updates.app_status == "available"
            || self.updates.app_status == "installed_restart"
            || self.updates.driver_status == "available"
    }

    pub(crate) fn persist_ui_settings(&mut self) {
        self.ui_settings_dirty_until = Some(Instant::now() + Duration::from_millis(1800));
        let settings = self.live.ui_settings.clone();
        let ipc = self.ipc.clone();
        self.rt.spawn(async move {
            ipc.update_ui_settings(settings).await;
        });
    }

    pub(crate) fn set_tools_sync_enabled(&mut self, enabled: bool) {
        self.live.ui_settings.tools_sync_enabled = enabled;
        if !enabled {
            self.qr_method = None;
            self.qr_error = None;
        }
        self.persist_ui_settings();
    }

    pub(crate) fn send_ipc(&mut self, cmd: IpcCommand) {
        let mut applied_optimistic = true;
        match &cmd {
            IpcCommand::SetUsbEnabled { enabled } => self.live.snapshot.usb_enabled = *enabled,
            IpcCommand::SetUsbPriority { enabled } => self.live.snapshot.usb_auto_connect = *enabled,
            IpcCommand::SetTcpEnabled { enabled } => self.live.snapshot.tcp_enabled = *enabled,
            IpcCommand::SetBluetoothEnabled { enabled } => self.live.snapshot.bt_enabled = *enabled,
            IpcCommand::SetWifiDirectEnabled { enabled } => self.live.snapshot.wfd_enabled = *enabled,
            IpcCommand::SetPaused { paused } => {
                self.live.paused = *paused;
                self.live.pause_reason = if *paused {
                    Some("manual".to_string())
                } else {
                    None
                };
            }
            IpcCommand::SetReadOnly { enabled } => self.live.snapshot.read_only_mode = *enabled,
            IpcCommand::SetAutoAcceptMobileSwitch { enabled } => {
                self.live.snapshot.auto_accept_mobile_switch = *enabled;
            }
            _ => applied_optimistic = false,
        }
        if applied_optimistic {
            self.snapshot_dirty_until = Some(Instant::now() + Duration::from_millis(900));
        }

        let ipc = self.ipc.clone();
        self.rt.spawn(async move {
            let _ = ipc.send_command(cmd).await;
            let _ = ipc.send_command(IpcCommand::GetTransportSnapshot).await;
        });
    }

    /// Lista consolidada de dispositivos visibles en selector principal y menú de bandeja,
    /// anteponiendo el dispositivo USB-AOA efímero si hay enlace o cable presente.
    pub(crate) fn visible_device_list(&self) -> Vec<crate::ipc::TrustedDeviceInfo> {
        let st = &self.live;
        let snap = &st.snapshot;
        let saved_non_usb: Vec<crate::ipc::TrustedDeviceInfo> = snap
            .trusted_devices
            .iter()
            .filter(|d| !d.transport.as_deref().is_some_and(|t| t.eq_ignore_ascii_case("usb")))
            .cloned()
            .collect();
        let show_usb = snap.usb_connected
            || snap.usb_cable_present
            || (st.connected
                && (st.active_device_id.as_deref()
                    == Some(crate::ipc::USB_EPHEMERAL_DEVICE_ID)
                    || st.transport.as_deref().is_some_and(|t| t.eq_ignore_ascii_case("usb"))));
        let mut out = Vec::with_capacity(saved_non_usb.len() + 1);
        if show_usb {
            let usb_name = if st.connected && st.transport.as_deref() == Some("usb") {
                st.device_name.clone()
            } else {
                None
            }
            .or_else(|| snap.usb_peer_name.clone())
            .or_else(|| if st.connected { st.device_name.clone() } else { None })
            .or_else(|| saved_non_usb.first().map(|d| d.device_name.clone()))
            .unwrap_or_else(|| self.t("device_android_fallback").to_string());
            let usb_mid = snap
                .usb_peer_mobile_id
                .clone()
                .or_else(|| if st.connected { st.mobile_id.clone() } else { None })
                .or_else(|| saved_non_usb.first().and_then(|d| d.mobile_id.clone()));
            let usb_os = snap
                .usb_peer_os
                .clone()
                .or_else(|| if st.connected { st.device_os.clone() } else { None })
                .or_else(|| Some("android".to_string()));
            out.push(crate::ipc::TrustedDeviceInfo {
                device_id: crate::ipc::USB_EPHEMERAL_DEVICE_ID.to_string(),
                device_name: usb_name,
                created_unix: 0,
                mobile_id: usb_mid,
                device_os: usb_os,
                transport: Some("usb".to_string()),
                endpoint: Some("USB-AOA".to_string()),
            });
        }
        out.extend(saved_non_usb);
        out
    }
}
