#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use anyhow::Result;
use nfc_bridge_sync::bootstrap::{run_desktop_app, DesktopLaunchSpec};
use nfc_bridge_sync::AppConfig;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

fn main() -> Result<()> {
    let config = AppConfig::load_or_default();
    let is_smoke = std::env::args().any(|a| a == "--smoke");
    if !is_smoke {
        nfc_bridge_sync::app_log::init(
            "tools",
            env!("CARGO_PKG_VERSION"),
            env!("NFC_BRIDGE_BUILD_ID"),
            config.is_portable,
        );
    }
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::DEBUG)
        .with_ansi(false)
        .with_writer(nfc_bridge_sync::app_log::AppLogMakeWriter)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    if is_smoke {
        info!(
            "NFC Bridge Tools v{} ({}) | Portable={}",
            env!("CARGO_PKG_VERSION"),
            env!("NFC_BRIDGE_BUILD_ID"),
            config.is_portable
        );
        return Ok(());
    }

    run_desktop_app(
        DesktopLaunchSpec {
            product_slug: "tools",
            display_name: "NFC Bridge Tools",
            version: env!("CARGO_PKG_VERSION"),
            build_id: env!("NFC_BRIDGE_BUILD_ID"),
            single_instance_sync: false,
            sync_product_meta_to_ipc: true,
            #[cfg(target_os = "windows")]
            app_ico_bytes: include_bytes!(concat!(env!("OUT_DIR"), "/app.ico")),
            #[cfg(not(target_os = "windows"))]
            app_ico_bytes: &[],
        },
        config,
    )
}
