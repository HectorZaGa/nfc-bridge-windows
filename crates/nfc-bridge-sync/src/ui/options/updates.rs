use super::super::icons::{paint_refresh_spin, paint_refresh_symbol, semibold};
use super::super::state::SharedUiCore;
use super::super::theme::ThemePalette;
use super::super::widgets::{
    paint_divider, paint_inline_capsule, small_accent_btn, toggle_switch,
};
use crate::updater::UpdatesOverviewState;
use egui::{Align, CornerRadius, FontId, Layout, Margin, Pos2, RichText, Sense, Stroke, Vec2};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) fn render_opt_updates(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
) {
    let (
        hdr,
        check_lbl,
        spin_active,
        upd,
        sync_ver,
        auto_app,
        auto_drv,
        auto_upd_lbl,
        auto_upd_hint,
        portable_lbl,
        dl_lbl,
        inst_drv_lbl,
        dl_ing_lbl,
        restart_lbl,
        app_msg,
        drv_msg,
        driver_installed,
        driver_online,
        missing_badge,
        stopped_badge,
        start_drv_lbl,
        default_app_name,
    ) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let u = g.updates.clone();
        let is_chk = u.app_status == "checking" || u.driver_status == "checking";
        let spin_on = is_chk || g.upd_spin_until.is_some_and(|t| Instant::now() < t);
        let app_m = translate_upd_msg(&g, true, &u);
        let drv_m = translate_upd_msg(&g, false, &u);
        (
            g.t("settings_updates_header").to_uppercase(),
            g.t(if spin_on {
                "settings_checking_updates"
            } else {
                "settings_check_updates"
            })
            .to_string(),
            spin_on,
            u,
            g.live.sync_version.clone(),
            g.live.ui_settings.auto_update_app,
            g.live.ui_settings.auto_update_driver,
            g.t("settings_auto_update_short").to_string(),
            g.t("settings_auto_update_hint").to_string(),
            g.t("settings_mode_portable").to_string(),
            g.t("settings_btn_download_install").to_string(),
            g.t("settings_btn_install_driver").to_string(),
            g.t("settings_btn_downloading").to_string(),
            g.t("settings_btn_restart_now").to_string(),
            app_m,
            drv_m,
            g.live.driver_installed,
            g.live.driver_online,
            g.t("driver_badge_missing").to_string(),
            g.t("driver_badge_stopped").to_string(),
            g.t("settings_btn_start_driver").to_string(),
            g.app_display_name(),
        )
    };

    super::options_section_header(ui, pal, &hdr, |ui| {
        let gal = ui.painter().layout_no_wrap(
            check_lbl.clone(),
            FontId::proportional(11.0),
            pal.accent,
        );
        let w = gal.size().x + 17.0;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
        if spin_active {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
            let ang = (ui.input(|i| i.time) * 6.5) as f32;
            paint_refresh_spin(
                ui.painter(),
                Pos2::new(r.left() + 6.0, r.center().y),
                4.5,
                ang,
                pal.accent,
            );
        } else {
            paint_refresh_symbol(
                ui.painter(),
                Pos2::new(r.left() + 6.0, r.center().y),
                12.5,
                pal.accent,
            );
        }
        ui.painter().galley(
            Pos2::new(r.left() + 15.0, r.center().y - gal.size().y * 0.5),
            gal,
            pal.accent,
        );
        if resp.hovered() {
            ui.painter().line_segment(
                [
                    Pos2::new(r.left() + 15.0, r.center().y + 7.0),
                    Pos2::new(r.right() - 2.0, r.center().y + 7.0),
                ],
                Stroke::new(1.0, pal.accent),
            );
        }
        if resp.clicked() && !spin_active {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.upd_spin_until = Some(Instant::now() + Duration::from_millis(650));
            if g.updates.app_status != "downloading" && g.updates.app_status != "installed_restart" {
                g.updates.app_status = "checking".to_string();
            }
            if g.updates.driver_status != "downloading" && g.updates.driver_status != "installed" {
                g.updates.driver_status = "checking".to_string();
            }
            let u_bg = g.updater.clone();
            let dv = if g.live.driver_installed {
                g.live.snapshot.driver_version.clone()
            } else {
                None
            };
            let aa = g.live.ui_settings.auto_update_app;
            let ad = g.live.ui_settings.auto_update_driver;
            let core_c = core.clone();
            let ctx_c = ui.ctx().clone();
            g.rt.spawn(async move {
                u_bg.check_all(dv, aa, ad).await;
                let snap = u_bg.snapshot().await;
                if let Ok(mut guard) = core_c.lock() {
                    guard.updates = snap;
                    super::super::repaint_active_from_guard(&ctx_c, &guard);
                }
            });
        }
    });
    egui::Frame::new()
        .fill(pal.surface_elevated)
        .stroke(Stroke::new(1.0, pal.outline))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            ui.horizontal(|ui| {
                let app_name = if upd.app_display_name.is_empty() {
                    &default_app_name
                } else {
                    &upd.app_display_name
                };
                ui.label(
                    RichText::new(app_name)
                        .font(semibold(14.0))
                        .color(pal.on_surface),
                );
                ui.add_space(6.0);
                let v_str = format!(
                    "v{}",
                    if upd.app_version.is_empty() {
                        &sync_ver
                    } else {
                        &upd.app_version
                    }
                );
                paint_inline_capsule(ui, &v_str, true, pal);
                if upd.is_portable {
                    ui.add_space(4.0);
                    paint_inline_capsule(ui, &portable_lbl, true, pal);
                }
                if render_auto_update_switch(
                    ui,
                    pal,
                    auto_app,
                    &auto_upd_lbl,
                    &auto_upd_hint,
                ) {
                    let next = !auto_app;
                    let trigger = {
                        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                        g.live.ui_settings.auto_update_app = next;
                        g.persist_ui_settings();
                        if next && upd.app_status == "available" {
                            Some((g.updater.clone(), g.rt.clone()))
                        } else {
                            None
                        }
                    };
                    if let Some((u_bg, rt)) = trigger {
                        rt.spawn(async move {
                            let _ = u_bg.install_app_update().await;
                        });
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(app_msg)
                    .size(11.0)
                    .color(if upd.app_status == "available" {
                        pal.accent
                    } else {
                        pal.on_surface_muted
                    }),
            );

            let show_app_btn = upd.app_status == "downloading"
                || upd.app_status == "installed_restart"
                || upd.pending_restart
                || (upd.app_status == "available" && !auto_app);
            if show_app_btn {
                ui.add_space(6.0);
                let lbl = if upd.app_status == "installed_restart" || upd.pending_restart {
                    &restart_lbl
                } else if upd.app_status == "downloading" {
                    &dl_ing_lbl
                } else {
                    &dl_lbl
                };
                if small_accent_btn(ui, pal, lbl, 136.0, 28.0) && upd.app_status != "downloading" {
                    let g = core.lock().unwrap_or_else(|e| e.into_inner());
                    let u_bg = g.updater.clone();
                    let is_res = upd.app_status == "installed_restart" || upd.pending_restart;
                    g.rt.spawn(async move {
                        if is_res {
                            let _ = u_bg.restart_running_app().await;
                        } else {
                            let _ = u_bg.install_app_update().await;
                        }
                    });
                }
            }

            ui.add_space(10.0);
            paint_divider(ui, pal);
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("NFC Bridge Driver")
                        .font(semibold(14.0))
                        .color(pal.on_surface),
                );
                ui.add_space(6.0);
                let dv_str = if !driver_installed {
                    missing_badge.clone()
                } else if !driver_online {
                    stopped_badge.clone()
                } else {
                    upd.driver_version
                        .as_deref()
                        .map(|v| format!("v{}", v))
                        .unwrap_or_else(|| "--".to_string())
                };
                paint_inline_capsule(ui, &dv_str, true, pal);
                if render_auto_update_switch(
                    ui,
                    pal,
                    auto_drv,
                    &auto_upd_lbl,
                    &auto_upd_hint,
                ) {
                    let next = !auto_drv;
                    let trigger = {
                        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                        g.live.ui_settings.auto_update_driver = next;
                        g.persist_ui_settings();
                        if next && driver_installed && upd.driver_status == "available" {
                            Some((g.updater.clone(), g.rt.clone()))
                        } else {
                            None
                        }
                    };
                    if let Some((u_bg, rt)) = trigger {
                        let core_c = core.clone();
                        let ctx_c = ui.ctx().clone();
                        rt.spawn(async move {
                            let _ = u_bg.install_or_update_driver(true).await;
                            let snap = u_bg.snapshot().await;
                            if let Ok(mut guard) = core_c.lock() {
                                guard.updates = snap;
                                super::super::repaint_active_from_guard(&ctx_c, &guard);
                            }
                        });
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(drv_msg)
                    .size(11.0)
                    .color(if !driver_installed {
                        pal.red_disconnect
                    } else if upd.driver_status == "available" || !driver_online {
                        pal.accent
                    } else {
                        pal.on_surface_muted
                    }),
            );

            let start_driver_action = driver_installed && !driver_online;
            let install_or_upd_action =
                !driver_installed || (upd.driver_status == "available" && !auto_drv);
            if upd.driver_status == "downloading"
                || start_driver_action
                || install_or_upd_action
            {
                ui.add_space(6.0);
                let core_c = core.clone();
                let ctx_c = ui.ctx().clone();
                if upd.driver_status == "downloading" {
                    let _ = small_accent_btn(ui, pal, &dl_ing_lbl, 136.0, 28.0);
                } else {
                    ui.horizontal(|ui| {
                        if start_driver_action && small_accent_btn(ui, pal, &start_drv_lbl, 148.0, 28.0)
                        {
                            let ctx_s = ctx_c.clone();
                            std::thread::spawn(move || {
                                let _ = crate::driver_manager::DriverManager::new()
                                    .try_start_driver_service();
                                ctx_s.request_repaint();
                            });
                        }
                        if install_or_upd_action {
                            let lbl = if !driver_installed {
                                &inst_drv_lbl
                            } else {
                                &dl_lbl
                            };
                            if small_accent_btn(ui, pal, lbl, 136.0, 28.0) {
                                let g = core.lock().unwrap_or_else(|e| e.into_inner());
                                let u_bg = g.updater.clone();
                                g.rt.spawn(async move {
                                    let _ = u_bg.install_or_update_driver(true).await;
                                    let snap = u_bg.snapshot().await;
                                    if let Ok(mut guard) = core_c.lock() {
                                        guard.updates = snap;
                                        super::super::repaint_active_from_guard(&ctx_c, &guard);
                                    }
                                });
                            }
                        }
                    });
                }
            }
        });
}

fn render_auto_update_switch(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    on: bool,
    label: &str,
    hint: &str,
) -> bool {
    let mut clicked = false;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        clicked = toggle_switch(ui, pal, on, label);
        ui.add_space(6.0);
        let lbl_col = if on { pal.on_surface } else { pal.on_surface_muted };
        ui.label(RichText::new(label).size(11.5).color(lbl_col))
            .on_hover_text(hint);
    });
    clicked
}

fn translate_upd_msg(g: &SharedUiCore, is_app: bool, u: &UpdatesOverviewState) -> String {
    let status = if is_app {
        &u.app_status
    } else {
        &u.driver_status
    };
    let avail = if is_app {
        &u.app_available
    } else {
        &u.driver_available
    };
    let cur = if is_app {
        Some(if u.app_version.is_empty() {
            g.live.sync_version.clone()
        } else {
            u.app_version.clone()
        })
    } else {
        u.driver_version.clone()
    };
    let raw_msg = if is_app {
        u.app_message.as_str()
    } else {
        u.driver_message.as_str()
    };
    match status.as_str() {
        "checking" => g.t("upd_checking").to_string(),
        "not_installed" => g.t("upd_driver_not_installed").to_string(),
        "installed_external" => avail
            .as_ref()
            .map(|a| g.t_vars("upd_installer_started", &[("ver", &a.version)]))
            .unwrap_or_else(|| g.t_vars("upd_installer_started", &[("ver", "")])),
        "installed" => avail
            .as_ref()
            .map(|a| g.t_vars("upd_driver_installed", &[("ver", &a.version)]))
            .unwrap_or_else(|| g.t_vars("upd_driver_installed", &[("ver", "")])),
        "error" => {
            let err_part = raw_msg
                .strip_prefix("No se pudo verificar: ")
                .unwrap_or(raw_msg);
            g.t_vars("upd_error", &[("err", err_part)])
        }
        "up_to_date" => {
            if !is_app && !g.live.driver_installed {
                g.t("upd_driver_not_installed").to_string()
            } else if !is_app && !g.live.driver_online {
                g.t("device_driver_start_hint").to_string()
            } else {
                cur.map(|v| g.t_vars("upd_uptodate", &[("ver", &v)]))
                    .unwrap_or_else(|| g.t("upd_idle").to_string())
            }
        }
        "available" => {
            if let Some(a) = avail {
                g.t_vars(
                    if is_app {
                        "upd_available_short"
                    } else {
                        "upd_driver_available"
                    },
                    &[("ver", &a.version), ("asset", &a.asset_name)],
                )
            } else {
                g.t("upd_idle").to_string()
            }
        }
        "downloading" => {
            let asset = avail.as_ref().map(|a| a.asset_name.as_str()).unwrap_or("");
            g.t_vars("upd_downloading", &[("asset", asset)])
        }
        "installed_restart" => avail
            .as_ref()
            .map(|a| g.t_vars("upd_restart_ready", &[("ver", &a.version)]))
            .unwrap_or_else(|| g.t("upd_idle").to_string()),
        "no_releases" => {
            if is_app {
                let fallback_name = g.app_display_name();
                let n = if u.app_display_name.is_empty() {
                    &fallback_name
                } else {
                    &u.app_display_name
                };
                g.t_vars("upd_no_releases", &[("name", n)])
            } else {
                g.t("upd_no_releases_driver").to_string()
            }
        }
        _ => {
            if !is_app && !g.live.driver_installed {
                g.t("upd_driver_not_installed").to_string()
            } else if !is_app && !g.live.driver_online {
                g.t("device_driver_start_hint").to_string()
            } else {
                g.t("upd_idle").to_string()
            }
        }
    }
}
