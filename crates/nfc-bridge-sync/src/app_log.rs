//! Registro circular persistente en disco + captura automática de panics/crashes
//! para diagnóstico en `NFC Bridge Sync` y `NFC Bridge Tools` Desktop.

use crate::config::app_data_file_path;
use crate::ipc::DesktopLiveState;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MAX_LINES: usize = 1200;
const MAX_FILE_BYTES: u64 = 256 * 1024;

struct AppLogState {
    log_path: Option<PathBuf>,
    entries: VecDeque<String>,
    product_slug: String,
    version: String,
    build_id: String,
    line_buf: String,
}

impl AppLogState {
    fn new() -> Self {
        Self {
            log_path: None,
            entries: VecDeque::with_capacity(MAX_LINES),
            product_slug: "sync".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            build_id: env!("NFC_BRIDGE_BUILD_ID").to_string(),
            line_buf: String::new(),
        }
    }
}

static APP_LOG: OnceLock<Mutex<AppLogState>> = OnceLock::new();
static PANIC_HOOK_INSTALLED: OnceLock<()> = OnceLock::new();

fn lock_state() -> std::sync::MutexGuard<'static, AppLogState> {
    APP_LOG
        .get_or_init(|| Mutex::new(AppLogState::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub fn log_file_name_for(product_slug: &str) -> &'static str {
    if product_slug == "tools" {
        "tools_logs.txt"
    } else {
        "sync_logs.txt"
    }
}

pub fn init(product_slug: &str, version: &str, build_id: &str, is_portable: bool) {
    let path = app_data_file_path(log_file_name_for(product_slug));
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let persisted_tail: Vec<String> = std::fs::read_to_string(&path)
        .ok()
        .map(|txt| {
            let lines: Vec<String> = txt
                .lines()
                .map(|l| l.trim_end_matches('\r').to_string())
                .filter(|l| !l.is_empty())
                .collect();
            let skip = lines.len().saturating_sub(MAX_LINES);
            lines.into_iter().skip(skip).collect()
        })
        .unwrap_or_default();

    {
        let mut st = lock_state();
        st.product_slug = product_slug.to_string();
        st.version = version.to_string();
        st.build_id = build_id.to_string();
        st.log_path = Some(path);
        st.entries.clear();
        for l in persisted_tail {
            st.entries.push_back(l);
        }
    }

    install_panic_hook();

    let startup = format!(
        "{} [App] Session started product={} ver={} ({}) portable={}",
        utc_timestamp_now(),
        product_slug,
        version,
        build_id,
        is_portable
    );
    append_formatted_line(&startup);
}

fn install_panic_hook() {
    PANIC_HOOK_INSTALLED.get_or_init(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let thread = std::thread::current()
                .name()
                .unwrap_or("unnamed")
                .to_string();
            let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = info.payload().downcast_ref::<String>() {
                s.clone()
            } else {
                "panic payload".to_string()
            };
            let loc = info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                .unwrap_or_else(|| "unknown location".to_string());
            let ts = utc_timestamp_now();
            append_formatted_line(&format!(
                "{ts} [CRASH] thread={thread} | {payload} @ {loc}"
            ));
            let bt = std::backtrace::Backtrace::force_capture().to_string();
            for line in bt.lines().take(24) {
                let clean = line.trim_end();
                if !clean.is_empty() {
                    append_formatted_line(&format!("    {clean}"));
                }
            }
            prev(info);
        }));
    });
}

fn append_formatted_line(line: &str) {
    let clean = strip_ansi_codes(line);
    if clean.trim().is_empty() {
        return;
    }
    let mut st = lock_state();
    if st.entries.len() >= MAX_LINES {
        st.entries.pop_front();
    }
    st.entries.push_back(clean.clone());
    if let Some(ref path) = st.log_path {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{clean}");
            let _ = f.flush();
        }
        if let Ok(meta) = std::fs::metadata(path) {
            if meta.len() > MAX_FILE_BYTES {
                if let Ok(mut f) = File::create(path) {
                    for e in &st.entries {
                        let _ = writeln!(f, "{e}");
                    }
                }
            }
        }
    }
}

pub struct AppLogWriter;

impl Write for AppLogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stderr().write_all(buf);
        let text = String::from_utf8_lossy(buf);
        let mut completed = Vec::new();
        {
            let mut st = lock_state();
            st.line_buf.push_str(&text);
            while let Some(pos) = st.line_buf.find('\n') {
                let line = st.line_buf[..pos].trim_end_matches('\r').to_string();
                st.line_buf.drain(..=pos);
                if !line.trim().is_empty() {
                    completed.push(line);
                }
            }
        }
        for line in completed {
            append_formatted_line(&line);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stderr().flush();
        Ok(())
    }
}

pub struct AppLogMakeWriter;

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for AppLogMakeWriter {
    type Writer = AppLogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        AppLogWriter
    }
}

pub fn get_entries(errors_only: bool) -> Vec<String> {
    let st = lock_state();
    if !errors_only {
        return st.entries.iter().cloned().collect();
    }
    filter_error_lines(st.entries.iter().map(String::as_str))
}

pub fn counts() -> (usize, usize, bool) {
    let st = lock_state();
    let total = st.entries.len();
    let mut errors = 0usize;
    let mut has_crash = false;
    for line in &st.entries {
        if line.contains("[CRASH]") {
            has_crash = true;
            errors += 1;
        } else if !is_trace_continuation(line) && is_error_line(line) {
            errors += 1;
            has_crash = true;
        }
    }
    (total, errors, has_crash)
}

pub fn clear() {
    {
        let mut st = lock_state();
        st.entries.clear();
        if let Some(ref path) = st.log_path {
            let _ = File::create(path);
        }
    }
    append_formatted_line(&format!("{} [App] Activity logs cleared by user", utc_timestamp_now()));
}

pub fn log_file_path() -> Option<PathBuf> {
    lock_state().log_path.clone()
}

pub fn build_diagnostic_report(
    live: &DesktopLiveState,
    product_name: &str,
    version: &str,
    build_id: &str,
    is_portable: bool,
    errors_only: bool,
) -> String {
    let entries = get_entries(errors_only);
    let (total, _, _) = counts();
    let mut out = String::new();
    out.push_str("=== NFC Bridge Desktop Debug Snapshot ===\n");
    out.push_str(&format!("App: {} v{} ({})\n", product_name, version, build_id));
    out.push_str(&format!(
        "OS: {} {} | Mode: {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        if is_portable { "Portable" } else { "Installed" }
    ));
    out.push_str(&format!(
        "Driver: installed={} online={} ver={:?} ({:?})\n",
        live.driver_installed,
        live.driver_online,
        live.snapshot.driver_version,
        live.snapshot.driver_build_id
    ));
    out.push_str(&format!(
        "Bridge: connected={} device={:?} transport={:?} latency={}ms paused={}\n",
        live.connected, live.device_name, live.transport, live.latency_ms, live.paused
    ));
    out.push_str(&format!(
        "Tag: present={} uid={:?} techs={:?}\n",
        live.tag_present, live.tag_uid, live.tag_technologies
    ));
    out.push_str(&format!(
        "UI: theme={} lang={} accent={} tools_sync={}\n",
        live.ui_settings.theme_mode,
        live.ui_settings.language,
        live.ui_settings.custom_accent_hex,
        live.ui_settings.tools_sync_enabled
    ));
    out.push_str(&format!(
        "--- {} ({}/{}) ---\n",
        if errors_only { "Errors & Crashes" } else { "Recent Events" },
        entries.len(),
        total
    ));
    if entries.is_empty() {
        out.push_str("(none)\n");
    } else {
        for e in entries {
            out.push_str(&e);
            out.push('\n');
        }
    }
    out
}

pub fn export_report_to_file(report: &str, product_slug: &str) -> io::Result<PathBuf> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let file_name = format!("{product_slug}_diagnostic_report_{ts}.txt");
    let path = app_data_file_path(&file_name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, report)?;
    Ok(path)
}

pub fn is_error_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    line.contains("[CRASH]")
        || line.contains("[ERROR")
        || line.contains(" ERROR ")
        || line.contains(" WARN ")
        || lower.contains("panic")
        || lower.contains("failed")
        || lower.contains("error:")
}

fn is_trace_continuation(line: &str) -> bool {
    line.starts_with("    ") || line.contains("[TRACE/")
}

fn filter_error_lines<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_crash_block = false;
    for line in lines {
        if line.contains("[CRASH]") {
            in_crash_block = true;
            out.push(line.to_string());
        } else if in_crash_block && is_trace_continuation(line) {
            out.push(line.to_string());
        } else {
            in_crash_block = false;
            if is_error_line(line) {
                out.push(line.to_string());
            }
        }
    }
    out
}

fn strip_ansi_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for n in chars.by_ref() {
                if ('@'..='~').contains(&n) {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

fn utc_timestamp_now() -> String {
    let dur = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs();
    let ms = dur.subsec_millis();
    let days = (secs / 86400) as i64;
    let sod = secs % 86400;
    let h = sod / 3600;
    let m = (sod % 3600) / 60;
    let s = sod % 60;
    let (y, mo, d) = civil_from_days(days);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}.{ms:03}Z")
}

// Howard Hinnant civil-from-days algorithm (UTC calendar date)
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_error_lines_preserves_crash_backtrace() {
        let sample = [
            "2026-12-01T00:00:00Z INFO driver ready",
            "2026-12-01T00:00:01Z [CRASH] thread=main | index out of bounds @ main.rs:42:5",
            "    0: nfc_bridge_tools::panic_fn",
            "    1: eframe::run_native",
            "2026-12-01T00:00:02Z INFO normal resume",
            "2026-12-01T00:00:03Z ERROR pipe failed",
        ];
        let filtered = filter_error_lines(sample.into_iter());
        assert_eq!(filtered.len(), 4);
        assert!(filtered[0].contains("[CRASH]"));
        assert!(filtered[1].contains("panic_fn"));
        assert!(filtered[3].contains("ERROR"));
    }

    #[test]
    fn test_strip_ansi_codes() {
        assert_eq!(strip_ansi_codes("\x1b[32mINFO\x1b[0m ok"), "INFO ok");
    }
}
