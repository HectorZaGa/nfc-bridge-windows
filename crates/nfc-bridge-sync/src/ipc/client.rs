use super::models::{
    load_ui_settings_for, save_ui_settings_for, DesktopLiveState, HceEmulationResultPayload,
    InvalidPairingNoticeState, IpcCommand, IpcEvent, IssuedQrData, PendingMobileSwitchState,
    RemoteAppEntry, RemoteAppIconEntry, RemoteContactEntry, RemoteFileEntry, SyncUiSettings,
    TagInspectedPayload, TagWriteResultPayload, TransportSnapshotData,
};
use super::uri::{build_wifi_direct_qr_uri, normalize_hex_color};
use crate::driver_manager::{DriverManager, DriverStatus, DRIVER_NAMED_PIPE};
use crate::platform::read_windows_accent_hex;
use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot, Mutex, Notify, RwLock};
use tracing::{info, warn};

type PendingRemoteFilesQueue = Arc<StdMutex<Vec<(String, Vec<RemoteFileEntry>)>>>;
type PendingRemoteContactsQueue = Arc<StdMutex<Vec<(String, Vec<RemoteContactEntry>)>>>;

#[derive(Clone)]
pub struct DriverIpcClient {
    product_slug: String,
    state: Arc<RwLock<DesktopLiveState>>,
    cmd_tx: Arc<Mutex<Option<mpsc::Sender<IpcCommand>>>>,
    pending_qr_waiter: Arc<Mutex<Option<oneshot::Sender<IssuedQrData>>>>,
    qr_request_lock: Arc<Mutex<()>>,
    state_notify: Arc<Notify>,
    auto_inspect_tags: Arc<AtomicBool>,
    pending_inspected: Arc<StdMutex<Vec<TagInspectedPayload>>>,
    pending_write_results: Arc<StdMutex<Vec<TagWriteResultPayload>>>,
    pending_hce_results: Arc<StdMutex<Vec<HceEmulationResultPayload>>>,
    pending_remote_apps: Arc<StdMutex<Vec<Vec<RemoteAppEntry>>>>,
    pending_remote_app_icons: Arc<StdMutex<Vec<Vec<RemoteAppIconEntry>>>>,
    pending_remote_files: PendingRemoteFilesQueue,
    pending_remote_contacts: PendingRemoteContactsQueue,
    last_auto_inspect_uid: Arc<StdMutex<Option<(String, Instant)>>>,
}

impl Default for DriverIpcClient {
    fn default() -> Self {
        Self::new()
    }
}

impl DriverIpcClient {
    pub fn new() -> Self {
        Self::new_for_product("sync")
    }

    pub fn new_for_product(product_slug: &str) -> Self {
        let init_state = DesktopLiveState {
            driver_installed: DriverManager::new().check_driver_status()
                != DriverStatus::NotInstalled,
            ui_settings: load_ui_settings_for(product_slug),
            ..Default::default()
        };
        Self {
            product_slug: product_slug.to_string(),
            state: Arc::new(RwLock::new(init_state)),
            cmd_tx: Arc::new(Mutex::new(None)),
            pending_qr_waiter: Arc::new(Mutex::new(None)),
            qr_request_lock: Arc::new(Mutex::new(())),
            state_notify: Arc::new(Notify::new()),
            auto_inspect_tags: Arc::new(AtomicBool::new(false)),
            pending_inspected: Arc::new(StdMutex::new(Vec::new())),
            pending_write_results: Arc::new(StdMutex::new(Vec::new())),
            pending_hce_results: Arc::new(StdMutex::new(Vec::new())),
            pending_remote_apps: Arc::new(StdMutex::new(Vec::new())),
            pending_remote_app_icons: Arc::new(StdMutex::new(Vec::new())),
            pending_remote_files: Arc::new(StdMutex::new(Vec::new())),
            pending_remote_contacts: Arc::new(StdMutex::new(Vec::new())),
            last_auto_inspect_uid: Arc::new(StdMutex::new(None)),
        }
    }

    pub fn set_auto_inspect_tags(&self, enabled: bool) {
        self.auto_inspect_tags.store(enabled, Ordering::Relaxed);
    }

    pub fn request_auto_inspect(&self, uid: &str) {
        let uid_upper = uid.trim().to_ascii_uppercase();
        if uid_upper.is_empty() {
            return;
        }
        {
            let mut guard = self
                .last_auto_inspect_uid
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some((ref prev_uid, prev_at)) = *guard {
                if prev_uid == &uid_upper && prev_at.elapsed() < Duration::from_secs(6) {
                    return;
                }
            }
            *guard = Some((uid_upper, Instant::now()));
        }
        if let Ok(guard) = self.cmd_tx.try_lock() {
            if let Some(ref tx) = *guard {
                let _ = tx.try_send(IpcCommand::InspectAttachedTag);
            }
        }
    }

    pub fn take_inspected_tags(&self) -> Vec<TagInspectedPayload> {
        let mut guard = self
            .pending_inspected
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    pub fn has_pending_inspected(&self) -> bool {
        !self
            .pending_inspected
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty()
    }

    pub fn take_write_results(&self) -> Vec<TagWriteResultPayload> {
        let mut guard = self
            .pending_write_results
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    pub fn has_pending_write_results(&self) -> bool {
        !self
            .pending_write_results
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty()
    }

    pub fn take_hce_results(&self) -> Vec<HceEmulationResultPayload> {
        let mut guard = self
            .pending_hce_results
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    pub fn has_pending_hce_results(&self) -> bool {
        !self
            .pending_hce_results
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty()
    }

    pub fn take_remote_apps(&self) -> Vec<Vec<RemoteAppEntry>> {
        let mut guard = self
            .pending_remote_apps
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    pub fn take_remote_app_icons(&self) -> Vec<Vec<RemoteAppIconEntry>> {
        let mut guard = self
            .pending_remote_app_icons
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    pub fn take_remote_files(&self) -> Vec<(String, Vec<RemoteFileEntry>)> {
        let mut guard = self
            .pending_remote_files
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    pub fn take_remote_contacts(&self) -> Vec<(String, Vec<RemoteContactEntry>)> {
        let mut guard = self
            .pending_remote_contacts
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    pub fn has_pending_remote_queries(&self) -> bool {
        let has_apps = !self
            .pending_remote_apps
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty();
        let has_icons = !self
            .pending_remote_app_icons
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty();
        let has_files = !self
            .pending_remote_files
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty();
        let has_contacts = !self
            .pending_remote_contacts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty();
        has_apps || has_icons || has_files || has_contacts
    }

    pub fn request_remote_apps(&self) -> bool {
        if let Ok(guard) = self.cmd_tx.try_lock() {
            if let Some(ref tx) = *guard {
                return tx.try_send(IpcCommand::RequestRemoteApps).is_ok();
            }
        }
        false
    }

    pub fn request_remote_files(&self, scope: String) -> bool {
        if let Ok(guard) = self.cmd_tx.try_lock() {
            if let Some(ref tx) = *guard {
                return tx
                    .try_send(IpcCommand::RequestRemoteFiles { scope })
                    .is_ok();
            }
        }
        false
    }

    pub fn request_remote_contacts(&self) -> bool {
        if let Ok(guard) = self.cmd_tx.try_lock() {
            if let Some(ref tx) = *guard {
                return tx.try_send(IpcCommand::RequestRemoteContacts).is_ok();
            }
        }
        false
    }

    pub fn request_write_tag(&self, ndef_hex: String, verify: bool) -> bool {
        if let Ok(guard) = self.cmd_tx.try_lock() {
            if let Some(ref tx) = *guard {
                return tx
                    .try_send(IpcCommand::WriteAttachedTag { ndef_hex, verify })
                    .is_ok();
            }
        }
        false
    }

    pub fn request_hce_command(&self, enable: bool, ndef_hex: String, summary: String) -> bool {
        if let Ok(guard) = self.cmd_tx.try_lock() {
            if let Some(ref tx) = *guard {
                return tx
                    .try_send(IpcCommand::SendHceCommand {
                        enable,
                        ndef_hex,
                        summary,
                    })
                    .is_ok();
            }
        }
        false
    }

    pub fn notifier(&self) -> Arc<Notify> {
        self.state_notify.clone()
    }

    pub async fn get_live_state(&self) -> DesktopLiveState {
        let accent = tokio::task::spawn_blocking(read_windows_accent_hex)
            .await
            .unwrap_or_else(|_| read_windows_accent_hex());
        let mut st = self.state.write().await;
        st.windows_accent_hex = accent;
        st.clone()
    }

    pub async fn update_ui_settings(&self, settings: SyncUiSettings) {
        let clean = SyncUiSettings {
            theme_mode: match settings.theme_mode.as_str() {
                "light" | "system" | "dark" => settings.theme_mode,
                _ => "dark".to_string(),
            },
            use_windows_accent: settings.use_windows_accent,
            custom_accent_hex: normalize_hex_color(&settings.custom_accent_hex),
            auto_update_app: settings.auto_update_app,
            auto_update_driver: settings.auto_update_driver,
            language: match settings.language.as_str() {
                "en" | "es" | "system" => settings.language,
                _ => "system".to_string(),
            },
            settings_sidebar_compact: settings.settings_sidebar_compact,
            tools_sync_enabled: settings.tools_sync_enabled,
        };
        save_ui_settings_for(&self.product_slug, &clean);
        let mut st = self.state.write().await;
        st.ui_settings = clean;
    }

    pub async fn set_product_meta(&self, version: &str, build_id: &str) {
        let mut st = self.state.write().await;
        st.sync_version = version.to_string();
        st.sync_build_id = build_id.to_string();
    }

    pub async fn clear_pending_mobile_switch(&self, request_id: Option<&str>) {
        let mut st = self.state.write().await;
        if request_id.is_none()
            || st
                .pending_mobile_switch
                .as_ref()
                .is_some_and(|p| Some(p.request_id.as_str()) == request_id)
        {
            st.pending_mobile_switch = None;
        }
    }

    pub async fn clear_invalid_pairing_notice(&self) {
        let mut st = self.state.write().await;
        st.pending_invalid_pairing = if st.invalid_pairing_queue.is_empty() {
            None
        } else {
            Some(st.invalid_pairing_queue.remove(0))
        };
    }

    pub async fn select_saved_profile(&self, device_id: &str) {
        if device_id == crate::ipc::models::USB_EPHEMERAL_DEVICE_ID {
            return;
        }
        let mut st = self.state.write().await;
        let target_dev = st
            .snapshot
            .trusted_devices
            .iter()
            .find(|d| d.device_id == device_id)
            .cloned();
        let same_connected_phone = st.connected
            && target_dev
                .as_ref()
                .is_some_and(|dev| match (&st.mobile_id, &dev.mobile_id) {
                    (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                    _ => st.device_name.as_deref() == Some(dev.device_name.as_str()),
                });
        if same_connected_phone {
            return;
        }
        st.selected_device_id = Some(device_id.to_string());
        if let Some(dev) = target_dev {
            st.last_device_name = Some(dev.device_name);
            st.last_transport = dev.transport;
            st.last_mobile_id = dev.mobile_id;
            st.last_device_os = dev.device_os;
            st.last_endpoint = dev.endpoint;
        }
    }

    pub async fn remove_saved_profile(&self, device_id: &str) {
        let mut st = self.state.write().await;
        st.snapshot
            .trusted_devices
            .retain(|d| d.device_id != device_id);
        if st.active_device_id.as_deref() == Some(device_id) {
            st.connected = false;
            st.device_name = None;
            st.endpoint = None;
            st.device_os = None;
            st.active_device_id = None;
            st.paused = false;
            st.pause_reason = None;
            st.tag_present = false;
            st.tag_uid = None;
            st.tag_technologies.clear();
        }
        Self::reconcile_saved_selection(&mut st, Some(device_id));
    }

    pub async fn rename_saved_profile(&self, device_id: &str, new_name: &str) {
        let mut st = self.state.write().await;
        if let Some(dev) = st
            .snapshot
            .trusted_devices
            .iter_mut()
            .find(|d| d.device_id == device_id)
        {
            dev.device_name = new_name.to_string();
        }
        if st.connected && st.active_device_id.as_deref() == Some(device_id) {
            st.device_name = Some(new_name.to_string());
        }
        if st.selected_device_id.as_deref() == Some(device_id)
            || st.active_device_id.as_deref() == Some(device_id)
        {
            st.last_device_name = Some(new_name.to_string());
        }
    }

    fn reconcile_saved_selection(st: &mut DesktopLiveState, removed_id: Option<&str>) {
        let still_exists = st
            .selected_device_id
            .as_deref()
            .map(|sid| st.snapshot.trusted_devices.iter().any(|d| d.device_id == sid))
            .unwrap_or(false);
        if !still_exists
            || removed_id.is_some_and(|rid| st.selected_device_id.as_deref() == Some(rid))
        {
            st.selected_device_id = st
                .snapshot
                .trusted_devices
                .first()
                .map(|d| d.device_id.clone());
        }
        if !st.connected {
            if let Some(first_or_sel) = st
                .selected_device_id
                .as_deref()
                .and_then(|sid| st.snapshot.trusted_devices.iter().find(|d| d.device_id == sid))
                .or_else(|| st.snapshot.trusted_devices.first())
                .cloned()
            {
                st.last_device_name = Some(first_or_sel.device_name);
                st.last_transport = first_or_sel.transport;
                st.last_mobile_id = first_or_sel.mobile_id;
                st.last_device_os = first_or_sel.device_os;
                st.last_endpoint = first_or_sel.endpoint;
            } else {
                st.selected_device_id = None;
                st.last_device_name = None;
                st.last_transport = None;
                st.last_mobile_id = None;
                st.last_device_os = None;
                st.last_endpoint = None;
            }
        }
    }

    pub async fn send_command(&self, cmd: IpcCommand) -> Result<()> {
        let tx = {
            let guard = self.cmd_tx.lock().await;
            guard.clone()
        };
        let Some(sender) = tx else {
            anyhow::bail!("Driver desconectado del canal IPC");
        };
        sender
            .send(cmd)
            .await
            .map_err(|_| anyhow::anyhow!("No se pudo enviar comando al driver"))
    }

    pub async fn request_pairing_qr(&self, method: &str) -> Result<IssuedQrData> {
        let _qr_guard = self.qr_request_lock.lock().await;
        let (tx, rx) = oneshot::channel();
        {
            let mut waiter = self.pending_qr_waiter.lock().await;
            *waiter = Some(tx);
        }

        if let Err(e) = self
            .send_command(IpcCommand::IssuePairingToken {
                method: method.to_string(),
            })
            .await
        {
            let mut waiter = self.pending_qr_waiter.lock().await;
            *waiter = None;
            return Err(e);
        }

        tokio::time::timeout(Duration::from_secs(3), rx)
            .await
            .map_err(|_| anyhow::anyhow!("Timeout esperando QR del driver"))?
            .map_err(|_| anyhow::anyhow!("Canal QR cerrado"))
    }

    /// Mantiene conexión IPC persistente con `nfc-bridge-driver`.
    pub async fn run_forever(&self) -> Result<()> {
        let mut logged_waiting = false;
        let mut last_auto_start: Option<Instant> = None;

        loop {
            match self.connect_and_stream().await {
                Ok(()) => {
                    logged_waiting = false;
                    last_auto_start = None;
                    warn!("Conexión IPC con el driver cerrada. Reintentando enlace...");
                }
                Err(_) => {
                    if !logged_waiting {
                        logged_waiting = true;
                        warn!(
                            "Esperando a NFC Bridge Driver ({})... Sin el driver activo no es posible conectar por TCP, USB AOA, Bluetooth, Wi-Fi Direct ni Relay.",
                            DRIVER_NAMED_PIPE
                        );
                    }
                }
            }
            {
                let mut guard = self.cmd_tx.lock().await;
                *guard = None;
            }
            let (drv_status, started_ok) = tokio::task::spawn_blocking(move || {
                let drv_mgr = DriverManager::new();
                let status = drv_mgr.check_driver_status();
                (status, false)
            })
            .await
            .unwrap_or((DriverStatus::NotInstalled, false));
            let _ = started_ok;
            let is_installed = drv_status != DriverStatus::NotInstalled;
            {
                let mut st = self.state.write().await;
                st.driver_online = false;
                st.driver_installed = is_installed;
                st.connected = false;
            }
            self.state_notify.notify_one();

            if drv_status == DriverStatus::InstalledStopped
                && last_auto_start.is_none_or(|t| t.elapsed() >= Duration::from_secs(8))
            {
                last_auto_start = Some(Instant::now());
                info!("Servicio NfcBridgeDriver detenido; iniciándolo automáticamente...");
                let started = tokio::task::spawn_blocking(|| DriverManager::new().try_start_driver_service())
                    .await
                    .unwrap_or(false);
                if started {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    continue;
                }
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    }

    async fn connect_and_stream(&self) -> Result<()> {
        #[cfg(target_os = "windows")]
        {
            use tokio::net::windows::named_pipe::ClientOptions;

            let client = ClientOptions::new().open(DRIVER_NAMED_PIPE)?;
            info!("Enlazado con NFC Bridge Driver vía IPC ({})", DRIVER_NAMED_PIPE);

            {
                let mut st = self.state.write().await;
                st.driver_online = true;
                st.driver_installed = true;
            }

            let (tx, mut rx) = mpsc::channel::<IpcCommand>(32);
            {
                let mut guard = self.cmd_tx.lock().await;
                *guard = Some(tx.clone());
            }

            let (reader, mut writer) = tokio::io::split(client);
            let mut lines = BufReader::new(reader).lines();

            let _ = tx.send(IpcCommand::GetTransportSnapshot).await;

            loop {
                tokio::select! {
                    Some(cmd) = rx.recv() => {
                        if let Ok(json) = serde_json::to_string(&cmd) {
                            if writer.write_all(format!("{}\n", json).as_bytes()).await.is_err() {
                                break;
                            }
                            let _ = writer.flush().await;
                        }
                    }
                    line_res = lines.next_line() => {
                        match line_res {
                            Ok(Some(line)) => {
                                if let Ok(event) = serde_json::from_str::<IpcEvent>(&line) {
                                    self.handle_driver_event(event).await;
                                    self.state_notify.notify_one();
                                }
                            }
                            _ => break,
                        }
                    }
                }
            }

            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            anyhow::bail!("Named Pipe IPC solo soportado en Windows");
        }
    }

    async fn handle_driver_event(&self, event: IpcEvent) {
        match event {
            IpcEvent::Status {
                connected,
                device_name,
                latency_ms,
                paused,
                pause_reason,
                tag_present,
                tag_uid,
                tag_technologies,
                read_only_mode,
                transport,
                mobile_id,
                device_os,
                active_device_id,
            } => {
                {
                    let mut st = self.state.write().await;
                    st.connected = connected;
                    st.device_name = device_name.clone();
                    st.transport = transport.clone();
                    st.mobile_id = mobile_id.clone();
                    st.device_os = device_os.clone();
                    st.active_device_id = active_device_id.clone();
                    if connected {
                        if let Some(ref aid) = active_device_id {
                            st.selected_device_id = Some(aid.clone());
                        }
                    }
                    if let Some(ref name) = device_name {
                        st.last_device_name = Some(name.clone());
                    }
                    if let Some(ref tr) = transport {
                        st.last_transport = Some(tr.clone());
                    }
                    if let Some(ref mid) = mobile_id {
                        st.last_mobile_id = Some(mid.clone());
                    }
                    if let Some(ref os) = device_os {
                        st.last_device_os = Some(os.clone());
                    }
                    st.latency_ms = latency_ms;
                    st.paused = paused;
                    st.pause_reason = pause_reason;
                    st.tag_present = tag_present;
                    st.tag_uid = tag_uid.clone();
                    st.tag_technologies = tag_technologies;
                    st.snapshot.read_only_mode = read_only_mode;
                }
                if connected {
                    info!(
                        "[Driver] Estado: Conectado a '{}' ({} ms) | Pausado={} | Tag={:?}",
                        device_name.unwrap_or_else(|| "Android".to_string()),
                        latency_ms,
                        paused,
                        if tag_present { tag_uid } else { None }
                    );
                } else {
                    info!("[Driver] Listo y en escucha (sin teléfono conectado aún).");
                }
            }
            IpcEvent::WifiDirectStatus {
                available,
                active,
                pc_name,
                ssid,
                passphrase,
                ip,
                port,
                reason,
            } => {
                {
                    let mut st = self.state.write().await;
                    st.snapshot.pc_name = pc_name.clone();
                    st.snapshot.wfd_available = available && active;
                    st.snapshot.wfd_ssid = ssid.clone();
                    st.snapshot.wfd_passphrase = passphrase.clone();
                    st.snapshot.wfd_ip = ip.clone();
                }
                if available && active {
                    if let (Some(ssid), Some(pass)) = (ssid.as_deref(), passphrase.as_deref()) {
                        let target_ip = ip.as_deref().unwrap_or("192.168.137.1");
                        let qr_uri =
                            build_wifi_direct_qr_uri(target_ip, port, &pc_name, ssid, pass);
                        info!(
                            "[Driver] Wi-Fi Direct activo | SSID='{}' | Clave='{}' | Enlace QR: {}",
                            ssid, pass, qr_uri
                        );
                    }
                } else if let Some(msg) = reason {
                    info!("[Driver] Wi-Fi Direct no disponible: {}", msg);
                }
            }
            IpcEvent::TransportSnapshot {
                pc_name,
                tcp_ip,
                tcp_port,
                bt_available,
                bt_mac,
                bt_name,
                relay_url,
                relay_channel,
                relay_connected,
                wfd_available,
                wfd_ssid,
                wfd_passphrase,
                wfd_ip,
                tcp_enabled,
                wfd_enabled,
                bt_enabled,
                usb_enabled,
                usb_auto_connect,
                usb_connected,
                usb_cable_present,
                usb_peer_name,
                usb_peer_mobile_id,
                usb_peer_os,
                driver_version,
                driver_build_id,
                tcp_ip_override,
                auto_accept_mobile_switch,
                read_only_mode,
                trusted_devices,
                network_online,
            } => {
                let mut st = self.state.write().await;
                st.snapshot = TransportSnapshotData {
                    pc_name,
                    tcp_ip,
                    tcp_port,
                    bt_available,
                    bt_mac,
                    bt_name,
                    relay_url,
                    relay_channel,
                    relay_connected,
                    wfd_available,
                    wfd_ssid,
                    wfd_passphrase,
                    wfd_ip,
                    tcp_enabled,
                    wfd_enabled,
                    bt_enabled,
                    usb_enabled,
                    usb_auto_connect,
                    usb_connected,
                    usb_cable_present,
                    usb_peer_name,
                    usb_peer_mobile_id,
                    usb_peer_os,
                    driver_version,
                    driver_build_id,
                    tcp_ip_override,
                    auto_accept_mobile_switch,
                    read_only_mode,
                    trusted_devices,
                    network_online,
                };
                Self::reconcile_saved_selection(&mut st, None);
            }
            IpcEvent::PendingMobileSwitch {
                request_id,
                device_id,
                device_name,
                mobile_id,
                device_os,
                transport,
            } => {
                let mut st = self.state.write().await;
                st.pending_mobile_switch = Some(PendingMobileSwitchState {
                    request_id,
                    device_id,
                    device_name,
                    mobile_id,
                    device_os,
                    transport,
                });
            }
            IpcEvent::PendingMobileSwitchCleared { request_id } => {
                let mut st = self.state.write().await;
                if st
                    .pending_mobile_switch
                    .as_ref()
                    .is_some_and(|p| p.request_id == request_id)
                {
                    st.pending_mobile_switch = None;
                }
            }
            IpcEvent::PairingInvalidNotice {
                device_id,
                device_name,
                mobile_id,
                transport,
                reason,
            } => {
                let notice = InvalidPairingNoticeState {
                    device_id,
                    device_name,
                    mobile_id,
                    transport,
                    reason,
                };
                let same_notice = |a: &InvalidPairingNoticeState, b: &InvalidPairingNoticeState| {
                    if a.device_id.is_some() && a.device_id == b.device_id {
                        return true;
                    }
                    a.device_id.is_none()
                        && b.device_id.is_none()
                        && a.device_name == b.device_name
                        && a.transport == b.transport
                        && a.reason == b.reason
                };
                let mut st = self.state.write().await;
                if let Some(ref current) = st.pending_invalid_pairing {
                    if !same_notice(current, &notice)
                        && !st.invalid_pairing_queue.iter().any(|q| same_notice(q, &notice))
                    {
                        st.invalid_pairing_queue.push(notice);
                    }
                } else {
                    st.pending_invalid_pairing = Some(notice);
                }
            }
            IpcEvent::PairingTokenIssued {
                method,
                pair_token,
                expires_in_secs,
                uri,
                share_link,
            } => {
                let data = IssuedQrData {
                    method,
                    pair_token,
                    expires_in_secs,
                    uri,
                    share_link,
                };
                if let Some(waiter) = self.pending_qr_waiter.lock().await.take() {
                    let _ = waiter.send(data);
                }
            }
            IpcEvent::PairingTokenConsumed { pair_token } => {
                {
                    let mut st = self.state.write().await;
                    let next_seq = st
                        .last_consumed_pairing
                        .as_ref()
                        .map(|(s, _)| *s + 1)
                        .unwrap_or(1);
                    st.last_consumed_pairing = Some((next_seq, pair_token));
                }
                if let Ok(guard) = self.cmd_tx.try_lock() {
                    if let Some(ref tx) = *guard {
                        let _ = tx.try_send(IpcCommand::GetTransportSnapshot);
                    }
                }
            }
            IpcEvent::DeviceConnected {
                device_name,
                endpoint,
            } => {
                {
                    let mut st = self.state.write().await;
                    st.connected = true;
                    st.device_name = Some(device_name.clone());
                    st.endpoint = Some(endpoint.clone());
                    st.last_device_name = Some(device_name.clone());
                    st.last_endpoint = Some(endpoint.clone());
                }
                if let Ok(guard) = self.cmd_tx.try_lock() {
                    if let Some(ref tx) = *guard {
                        let _ = tx.try_send(IpcCommand::GetTransportSnapshot);
                    }
                }
                info!(
                    "[Driver] Dispositivo Android conectado: '{}' vía {}",
                    device_name, endpoint
                );
            }
            IpcEvent::DeviceDisconnected => {
                {
                    let mut st = self.state.write().await;
                    st.connected = false;
                    st.device_name = None;
                    st.endpoint = None;
                    st.device_os = None;
                    st.paused = false;
                    st.pause_reason = None;
                    st.tag_present = false;
                    st.tag_uid = None;
                    st.tag_technologies.clear();
                }
                {
                    let mut guard = self
                        .last_auto_inspect_uid
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    *guard = None;
                }
                info!("[Driver] Dispositivo móvil desconectado.");
            }
            IpcEvent::LatencyUpdated { latency_ms } => {
                let mut st = self.state.write().await;
                st.latency_ms = latency_ms;
            }
            IpcEvent::TagAttached {
                uid,
                technologies,
                is_ntag215,
            } => {
                {
                    let mut st = self.state.write().await;
                    st.tag_present = true;
                    st.tag_uid = Some(uid.clone());
                    st.tag_technologies = technologies.clone();
                }
                let tag_type = if is_ntag215 || technologies.iter().any(|t| t == "MifareUltralight")
                {
                    "NTAG / Ultralight (ISO 14443-3A)".to_string()
                } else if technologies.iter().any(|t| t == "IsoDep") {
                    "ISO-DEP / Tarjeta inteligente (ISO 14443-4)".to_string()
                } else if technologies.iter().any(|t| t == "NfcA") {
                    "ISO 14443-3A (NfcA)".to_string()
                } else if technologies.is_empty() {
                    "Etiqueta NFC".to_string()
                } else {
                    technologies.join(", ")
                };
                info!("[Driver] Etiqueta NFC detectada: {}", tag_type);
                if self.auto_inspect_tags.load(Ordering::Relaxed) {
                    self.request_auto_inspect(&uid);
                }
            }
            IpcEvent::TagInspected {
                uid,
                technologies,
                atqa_hex,
                sak_hex,
                historical_hex,
                get_version_hex,
                pages_hex,
                page_size,
                cfg_pages_hex,
                cfg_start_page,
                type4_cc_hex,
                type4_ndef_hex,
                read_error,
            } => {
                let mut guard = self
                    .pending_inspected
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                guard.push(TagInspectedPayload {
                    uid,
                    technologies,
                    atqa_hex,
                    sak_hex,
                    historical_hex,
                    get_version_hex,
                    pages_hex,
                    page_size,
                    cfg_pages_hex,
                    cfg_start_page,
                    type4_cc_hex,
                    type4_ndef_hex,
                    read_error,
                });
            }
            IpcEvent::TagDetached => {
                {
                    let mut st = self.state.write().await;
                    st.tag_present = false;
                    st.tag_uid = None;
                    st.tag_technologies.clear();
                }
                {
                    let mut guard = self
                        .last_auto_inspect_uid
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    *guard = None;
                }
                info!("[Driver] Etiqueta NFC retirada del campo.");
            }
            IpcEvent::TagWriteResult {
                success,
                bytes_written,
                verified,
                message,
            } => {
                let mut guard = self
                    .pending_write_results
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                guard.push(TagWriteResultPayload {
                    success,
                    bytes_written,
                    verified,
                    message,
                });
                self.state_notify.notify_waiters();
            }
            IpcEvent::HceEmulationResult {
                success,
                active,
                message,
            } => {
                let mut guard = self
                    .pending_hce_results
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                guard.push(HceEmulationResultPayload {
                    success,
                    active,
                    message,
                });
                self.state_notify.notify_waiters();
            }
            IpcEvent::RemoteAppsResult { apps_json } => {
                let list: Vec<RemoteAppEntry> =
                    serde_json::from_str(&apps_json).unwrap_or_default();
                let mut guard = self
                    .pending_remote_apps
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                guard.push(list);
                self.state_notify.notify_waiters();
            }
            IpcEvent::RemoteAppIconsChunk { icons_json } => {
                let list: Vec<RemoteAppIconEntry> =
                    serde_json::from_str(&icons_json).unwrap_or_default();
                let mut guard = self
                    .pending_remote_app_icons
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                guard.push(list);
                self.state_notify.notify_waiters();
            }
            IpcEvent::RemoteFilesResult { scope, files_json } => {
                let list: Vec<RemoteFileEntry> =
                    serde_json::from_str(&files_json).unwrap_or_default();
                let mut guard = self
                    .pending_remote_files
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                guard.push((scope, list));
                self.state_notify.notify_waiters();
            }
            IpcEvent::RemoteContactsResult {
                status,
                contacts_json,
            } => {
                let list: Vec<RemoteContactEntry> =
                    serde_json::from_str(&contacts_json).unwrap_or_default();
                let mut guard = self
                    .pending_remote_contacts
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                guard.push((status, list));
                self.state_notify.notify_waiters();
            }
            IpcEvent::Error { message } => {
                warn!("[Driver Error] {}", message);
            }
        }
    }
}
