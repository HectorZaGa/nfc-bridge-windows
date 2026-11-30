use super::super::super::brand_svg::SymbolIcon;
use super::super::super::icons::glyph;
use super::super::super::qr::paint_qr_box;
use super::super::super::state::{IssuedQrView, SharedUiCore};
use super::super::super::theme::ThemePalette;
use super::super::super::widgets::{
    paint_status_badge, secondary_btn, secondary_btn_symbol, small_ghost_btn,
};
use egui::{Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Sense, Stroke, Vec2};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) fn render_qr_panel(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    method: &str,
) {
    let (
        back_lbl,
        method_lbl,
        loading,
        err,
        qr_opt,
        live_link_opt,
        copy_temp_lbl,
        link_copied_lbl,
        copied_temp,
        refresh_lbl,
        generating_lbl,
    ) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let m_lbl = match method {
            "tcp" => g.t("qr_method_tcp"),
            "bluetooth" => g.t("qr_method_bluetooth"),
            "wifi_direct" => g.t("qr_method_wifi_direct"),
            _ => g.t("qr_method_relay"),
        };
        let now = Instant::now();
        (
            g.t("qr_back").to_string(),
            m_lbl.to_string(),
            g.qr_loading,
            g.qr_error.clone(),
            g.qr_data.clone(),
            g.live_relay_link.clone(),
            g.t("qr_copy_temp_link").to_string(),
            g.t("qr_link_copied").to_string(),
            g.copied_key
                .as_ref()
                .is_some_and(|(k, exp)| k == "qr_share" && now < *exp),
            g.t("qr_refresh").to_string(),
            g.t("qr_generating").to_string(),
        )
    };

    ui.horizontal(|ui| {
        if small_ghost_btn(ui, pal, glyph::ARROW_BACK, &back_lbl) {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.qr_method = None;
            g.qr_error = None;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            paint_status_badge(ui, &method_lbl, true, pal);
        });
    });

    let effective_share = if method == "relay" {
        live_link_opt.or_else(|| qr_opt.as_ref().and_then(|q| q.share_link.clone()))
    } else {
        qr_opt.as_ref().and_then(|q| q.share_link.clone())
    };
    let has_share = effective_share.is_some();
    let bottom_block_h = if qr_opt.is_some() {
        if has_share { 112.0 } else { 76.0 }
    } else {
        36.0
    };
    let mid_space = (ui.available_height() - bottom_block_h - 180.0).max(12.0);
    ui.add_space((mid_space * 0.5).clamp(6.0, 20.0));

    ui.vertical_centered(|ui| {
        let (qr_rect, _) = ui.allocate_exact_size(Vec2::splat(180.0), Sense::hover());
        if loading {
            ui.painter()
                .rect_filled(qr_rect, CornerRadius::same(8), Color32::WHITE);
            ui.painter().text(
                qr_rect.center(),
                egui::Align2::CENTER_CENTER,
                generating_lbl,
                FontId::proportional(12.0),
                Color32::from_rgb(18, 18, 18),
            );
        } else if let Some(ref e) = err {
            ui.painter()
                .rect_filled(qr_rect, CornerRadius::same(8), Color32::WHITE);
            ui.painter().text(
                qr_rect.center(),
                egui::Align2::CENTER_CENTER,
                e,
                FontId::proportional(11.0),
                Color32::from_rgb(127, 41, 41),
            );
        } else if let Some(ref qr) = qr_opt {
            if let Err(e) = paint_qr_box(ui.painter(), qr_rect, &qr.uri, &qr.method, pal.accent) {
                ui.painter().text(
                    qr_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    e,
                    FontId::proportional(11.0),
                    pal.red_disconnect,
                );
            }
        }
    });

    let rem_below_qr = ui.available_height();
    if rem_below_qr > bottom_block_h + 6.0 {
        ui.add_space(((rem_below_qr - bottom_block_h) * 0.5).clamp(6.0, 18.0));
    } else {
        ui.add_space(6.0);
    }

    if let Some(ref qr) = qr_opt {
        let now = Instant::now();
        if now >= qr.expires_at && !loading {
            trigger_qr_only(core, ui.ctx(), method);
        } else {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        let secs_left = qr
            .expires_at
            .saturating_duration_since(now)
            .as_secs();
        let countdown = format!("{}:{:02}", secs_left / 60, secs_left % 60);

        egui::Frame::new()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0, pal.outline))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&qr.pair_token)
                            .monospace()
                            .size(12.0)
                            .color(pal.on_surface),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(countdown)
                                .monospace()
                                .size(11.0)
                                .color(pal.accent),
                        );
                    });
                });
            });

        if let Some(ref share) = effective_share {
            ui.add_space(4.0);
            let btn_lbl = if copied_temp {
                &link_copied_lbl
            } else {
                &copy_temp_lbl
            };
            if secondary_btn(ui, pal, glyph::CONTENT_COPY, btn_lbl) {
                ui.ctx().copy_text(share.clone());
                core.lock().unwrap_or_else(|e| e.into_inner()).copied_key = Some((
                    "qr_share".to_string(),
                    Instant::now() + Duration::from_secs(2),
                ));
            }
        }
    }

    let avail_h = ui.available_height();
    if avail_h > 36.0 {
        ui.add_space(avail_h - 36.0);
    }
    if secondary_btn_symbol(ui, pal, SymbolIcon::Refresh, &refresh_lbl) {
        trigger_qr_request(core, ui.ctx(), method);
    }
}

pub(crate) fn trigger_qr_request(
    core: &Arc<Mutex<SharedUiCore>>,
    ctx: &egui::Context,
    method: &str,
) {
    if method == "relay" {
        trigger_relay_link_refresh(core, ctx, true);
    } else {
        trigger_qr_only(core, ctx, method);
    }
}

pub(crate) fn trigger_qr_only(
    core: &Arc<Mutex<SharedUiCore>>,
    ctx: &egui::Context,
    method: &str,
) {
    let m = method.to_string();
    let (ipc, rt) = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        g.qr_method = Some(m.clone());
        g.qr_loading = true;
        g.qr_error = None;
        (g.ipc.clone(), g.rt.clone())
    };
    let core_c = core.clone();
    let ctx_c = ctx.clone();
    rt.spawn(async move {
        match ipc.request_pairing_qr(&m).await {
            Ok(data) => {
                let mut g = core_c.lock().unwrap_or_else(|e| e.into_inner());
                g.qr_loading = false;
                g.qr_data = Some(IssuedQrView {
                    method: data.method,
                    pair_token: data.pair_token,
                    expires_at: Instant::now() + Duration::from_secs(data.expires_in_secs.max(10)),
                    uri: data.uri,
                    share_link: data.share_link,
                });
            }
            Err(e) => {
                let mut g = core_c.lock().unwrap_or_else(|e| e.into_inner());
                g.qr_loading = false;
                g.qr_error = Some(e.to_string());
            }
        }
        ctx_c.request_repaint();
    });
}

pub(crate) fn trigger_relay_link_refresh(
    core: &Arc<Mutex<SharedUiCore>>,
    ctx: &egui::Context,
    force_sync_qr: bool,
) {
    let (ipc, rt, should_sync_qr) = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        if g.live_relay_loading && !force_sync_qr {
            return;
        }
        g.live_relay_loading = true;
        let sync_qr = force_sync_qr || g.qr_method.as_deref() == Some("relay");
        if sync_qr {
            g.qr_method = Some("relay".to_string());
            g.qr_loading = true;
            g.qr_error = None;
        }
        (g.ipc.clone(), g.rt.clone(), sync_qr)
    };
    let core_c = core.clone();
    let ctx_c = ctx.clone();
    rt.spawn(async move {
        match ipc.request_pairing_qr("relay_link").await {
            Ok(link_data) => {
                let sync_qr_now = {
                    let mut g = core_c.lock().unwrap_or_else(|e| e.into_inner());
                    g.live_relay_loading = false;
                    g.live_relay_link = link_data.share_link;
                    g.live_relay_pair_token = Some(link_data.pair_token);
                    g.live_relay_expires_at = Some(
                        Instant::now() + Duration::from_secs(link_data.expires_in_secs.max(10)),
                    );
                    should_sync_qr || g.qr_method.as_deref() == Some("relay")
                };
                if sync_qr_now {
                    match ipc.request_pairing_qr("relay").await {
                        Ok(qr_data) => {
                            let mut g = core_c.lock().unwrap_or_else(|e| e.into_inner());
                            g.qr_loading = false;
                            g.qr_data = Some(IssuedQrView {
                                method: qr_data.method,
                                pair_token: qr_data.pair_token,
                                expires_at: Instant::now()
                                    + Duration::from_secs(qr_data.expires_in_secs.max(10)),
                                uri: qr_data.uri,
                                share_link: qr_data.share_link,
                            });
                        }
                        Err(e) => {
                            let mut g = core_c.lock().unwrap_or_else(|e| e.into_inner());
                            g.qr_loading = false;
                            g.qr_error = Some(e.to_string());
                        }
                    }
                }
            }
            Err(e) => {
                let mut g = core_c.lock().unwrap_or_else(|e| e.into_inner());
                g.live_relay_loading = false;
                g.live_relay_expires_at = Some(Instant::now() + Duration::from_secs(5));
                if should_sync_qr {
                    g.qr_loading = false;
                    g.qr_error = Some(e.to_string());
                }
            }
        }
        ctx_c.request_repaint();
    });
}
