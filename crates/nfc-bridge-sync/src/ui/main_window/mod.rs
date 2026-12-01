mod device_dropdown;
pub(crate) mod left_column;
mod modals;
pub(crate) mod panels;
mod tools_read;
mod tools_shell;
pub(crate) mod tools_write;

use super::icons::{glyph, paint_glyph, paint_sync_icon, paint_update_down_badge, semibold};
use super::state::{SharedUiCore, ToolsTab};
use super::widgets::{paint_chrome_btn, paint_pill};
use device_dropdown::render_device_dropdown_overlay;
use egui::{
    Align, Color32, CornerRadius, Id, Layout, Margin, Pos2, Rect, Sense, Stroke, Vec2,
    ViewportCommand,
};
use tools_shell::{
    render_tools_placeholder_panel, render_tools_sidebar_overlay,
    render_tools_sync_disabled_panel,
};
use left_column::render_left_column;
use modals::render_body_modals;
use panels::{
    render_qr_panel, render_transport_panel, trigger_qr_only, trigger_relay_link_refresh,
};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub(crate) fn render_main_viewport(
    core: &Arc<Mutex<SharedUiCore>>,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
) {
    let pal = { core.lock().unwrap_or_else(|e| e.into_inner()).palette() };

    // Auto-renovar QR consumido tras vinculación exitosa y sincronizar enlace live de Relay (90 s)
    let (consumed_qr_method, need_relay_refresh) = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let mut refresh_qr_method: Option<String> = None;
        if let Some((seq, ref tok)) = g.live.last_consumed_pairing.clone() {
            if seq > g.last_handled_consumed_seq {
                g.last_handled_consumed_seq = seq;
                if let Some(ref m) = g.qr_method {
                    if !g.qr_loading
                        && g.qr_data.as_ref().is_some_and(|q| q.pair_token == *tok)
                    {
                        refresh_qr_method = Some(m.clone());
                    }
                }
                if g.live_relay_pair_token.as_deref() == Some(tok.as_str()) {
                    g.live_relay_expires_at = None;
                }
            }
        }
        let need_relay = g.live.driver_online
            && !g.live_relay_loading
            && g.live
                .snapshot
                .relay_url
                .as_deref()
                .is_some_and(|u| !u.is_empty())
            && g.live_relay_expires_at
                .is_none_or(|exp| Instant::now() >= exp);
        (refresh_qr_method, need_relay)
    };
    if let Some(method) = consumed_qr_method {
        trigger_qr_only(core, ctx, &method);
    }
    if need_relay_refresh {
        trigger_relay_link_refresh(core, ctx, false);
    }

    egui::Frame::new()
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.outline))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing = Vec2::ZERO;

            // 1) Custom Frameless Titlebar (48 px)
            let (titlebar_rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::hover());
            ui.painter()
                .rect_filled(titlebar_rect, CornerRadius::ZERO, pal.surface_card);
            // Borde inferior dentro del último píxel del titlebar para que el sidebar nunca lo cubra
            ui.painter().line_segment(
                [
                    Pos2::new(titlebar_rect.left(), titlebar_rect.bottom() - 0.5),
                    Pos2::new(titlebar_rect.right(), titlebar_rect.bottom() - 0.5),
                ],
                Stroke::new(1.0, pal.outline),
            );

            let (
                app_title_text,
                pc_name,
                ver_text,
                has_update,
                active_panel,
                qr_method,
                is_tools,
                tools_tab,
                tools_sync_enabled,
                is_paused,
                sync_tip,
            ) = {
                let g = core.lock().unwrap_or_else(|e| e.into_inner());
                let title = g.app_display_name();
                let pc = if g.live.snapshot.pc_name.is_empty() {
                    g.t("pc_windows_default").to_string()
                } else {
                    g.live.snapshot.pc_name.clone()
                };
                let ver = format!("v{} · {}", g.live.sync_version, g.live.sync_build_id);
                let sync_on = g.live.ui_settings.tools_sync_enabled;
                let tip = if sync_on {
                    g.t("tools_sync_toggle_tip_on").to_string()
                } else {
                    g.t("tools_sync_toggle_tip_off").to_string()
                };
                (
                    title,
                    pc,
                    ver,
                    g.has_pending_update(),
                    g.active_panel.clone(),
                    g.qr_method.clone(),
                    g.product_slug == "tools",
                    g.tools_tab,
                    sync_on,
                    g.live.paused,
                    tip,
                )
            };

            let logo_center = Pos2::new(titlebar_rect.left() + 26.0, titlebar_rect.center().y);
            paint_glyph(
                ui.painter(),
                logo_center,
                glyph::NFC,
                22.0,
                pal.accent,
            );

            let mut x_cur = titlebar_rect.left() + 44.0;
            let title_galley =
                ui.painter()
                    .layout_no_wrap(app_title_text, semibold(16.0), pal.on_surface);
            let title_w = title_galley.size().x;
            ui.painter().galley(
                Pos2::new(x_cur, titlebar_rect.center().y - title_galley.size().y * 0.5),
                title_galley,
                pal.on_surface,
            );
            x_cur += title_w + 8.0;

            x_cur = paint_pill(
                ui,
                Pos2::new(x_cur, titlebar_rect.center().y),
                &pc_name,
                12.0,
                false,
                false,
                &pal,
            );
            x_cur += 8.0;
            let _ = paint_pill(
                ui,
                Pos2::new(x_cur, titlebar_rect.center().y),
                &ver_text,
                10.0,
                true,
                true,
                &pal,
            );

            let right = titlebar_rect.right() - 16.0;
            let cy = titlebar_rect.center().y;
            let close_rect =
                Rect::from_center_size(Pos2::new(right - 16.0, cy), Vec2::splat(32.0));
            let min_rect = Rect::from_center_size(
                Pos2::new(close_rect.left() - 20.0, cy),
                Vec2::splat(32.0),
            );
            let opt_rect =
                Rect::from_center_size(Pos2::new(min_rect.left() - 20.0, cy), Vec2::splat(32.0));
            let sync_tb_rect = Rect::from_center_size(
                Pos2::new(opt_rect.left() - 20.0, cy),
                Vec2::splat(32.0),
            );

            let drag_right = if is_tools {
                sync_tb_rect.left() - 6.0
            } else {
                opt_rect.left() - 6.0
            };
            let drag_rect = Rect::from_min_max(
                titlebar_rect.min,
                Pos2::new(drag_right, titlebar_rect.bottom()),
            );
            let titlebar_resp = ui.interact(drag_rect, Id::unique("tb_drag"), Sense::drag());

            let sync_tb_resp = if is_tools {
                Some(ui.interact(sync_tb_rect, Id::unique("tb_tools_sync"), Sense::click()))
            } else {
                None
            };
            let opt_resp = ui.interact(opt_rect, Id::unique("tb_opt"), Sense::click());
            let min_resp = ui.interact(min_rect, Id::unique("tb_min"), Sense::click());
            let close_resp = ui.interact(close_rect, Id::unique("tb_close"), Sense::click());

            if titlebar_resp.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }

            if let Some(ref sresp) = sync_tb_resp {
                if sresp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let s_bg = if sresp.is_pointer_button_down_on() {
                    pal.surface_elevated
                } else if sresp.hovered() {
                    pal.surface
                } else {
                    Color32::TRANSPARENT
                };
                if s_bg != Color32::TRANSPARENT {
                    ui.painter()
                        .rect_filled(sync_tb_rect, CornerRadius::same(6), s_bg);
                }
                let icon_col = if tools_sync_enabled {
                    if is_paused {
                        pal.amber_pause
                    } else {
                        pal.led_green
                    }
                } else if sresp.hovered() {
                    pal.on_surface
                } else {
                    pal.on_surface_muted
                };
                let cutout_bg = if s_bg == Color32::TRANSPARENT {
                    pal.surface_card
                } else {
                    s_bg
                };
                paint_sync_icon(
                    ui.painter(),
                    sync_tb_rect.center(),
                    16.0,
                    icon_col,
                    !tools_sync_enabled,
                    cutout_bg,
                );
                if sresp.clicked() {
                    let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                    g.set_tools_sync_enabled(!tools_sync_enabled);
                }
                sresp.clone().on_hover_text(&sync_tip);
            }

            paint_chrome_btn(ui.painter(), opt_rect, &opt_resp, glyph::SETTINGS, false, &pal);
            if has_update {
                paint_update_down_badge(ui.painter(), opt_rect, pal.surface_card, pal.accent);
            }
            paint_chrome_btn(ui.painter(), min_rect, &min_resp, glyph::REMOVE, false, &pal);
            paint_chrome_btn(ui.painter(), close_rect, &close_resp, glyph::CLOSE, true, &pal);

            if opt_resp.clicked() {
                core.lock().unwrap_or_else(|e| e.into_inner()).open_options(None);
            }
            if min_resp.clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            if close_resp.clicked() {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.main_visible = false;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }

            // 2) Body Area (modales oscurecen solo esta área, sin tapar el titlebar)
            let body_rect = ui.available_rect_before_wrap();
            let content_rect = if is_tools {
                Rect::from_min_max(
                    Pos2::new((body_rect.left() + 52.0).min(body_rect.right()), body_rect.top()),
                    body_rect.max,
                )
            } else {
                body_rect
            };
            let mut card_anchor_rect = Rect::NOTHING;
            let mut sel_btn_rect = Rect::NOTHING;
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    if is_tools && tools_tab == ToolsTab::Read {
                        egui::Frame::new().inner_margin(Margin::same(12)).show(ui, |ui| {
                            tools_read::render_tools_read_tab(core, ui, &pal);
                        });
                    } else if is_tools && tools_tab == ToolsTab::Write {
                        egui::Frame::new().inner_margin(Margin::same(12)).show(ui, |ui| {
                            tools_write::render_tools_write_tab(core, ui, &pal);
                        });
                    } else if is_tools && tools_tab != ToolsTab::Sync {
                        egui::Frame::new().inner_margin(Margin::same(12)).show(ui, |ui| {
                            render_tools_placeholder_panel(core, ui, &pal, tools_tab);
                        });
                    } else {
                        let outer_margin = if is_tools { 12 } else { 14 };
                        egui::Frame::new()
                            .inner_margin(Margin::same(outer_margin))
                            .show(ui, |ui| {
                                let avail_w = ui.available_width();
                                let col_gap = 12.0;
                                let left_w = ((avail_w - col_gap) * (1.27 / 2.20)).floor();
                                let right_w = avail_w - col_gap - left_w;
                                let col_h = ui.available_height();

                                ui.horizontal_top(|ui| {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(left_w, col_h),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            (card_anchor_rect, sel_btn_rect) =
                                                render_left_column(core, ui, &pal, &active_panel);
                                        },
                                    );
                                    ui.add_space(col_gap);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(right_w, col_h),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            egui::Frame::new()
                                                .fill(pal.surface_card)
                                                .stroke(Stroke::new(1.0, pal.outline))
                                                .corner_radius(CornerRadius::same(8))
                                                .inner_margin(Margin::same(14))
                                                .show(ui, |ui| {
                                                    ui.set_min_size(Vec2::new(
                                                        right_w - 30.0,
                                                        (col_h - 30.0).max(200.0),
                                                    ));
                                                    if is_tools && !tools_sync_enabled {
                                                        render_tools_sync_disabled_panel(
                                                            core, ui, &pal,
                                                        );
                                                    } else if let Some(ref m) = qr_method {
                                                        render_qr_panel(core, ui, &pal, m);
                                                    } else {
                                                        render_transport_panel(
                                                            core,
                                                            ui,
                                                            &pal,
                                                            &active_panel,
                                                        );
                                                    }
                                                });
                                        },
                                    );
                                });
                            });
                    }

                    if is_tools {
                        render_tools_sidebar_overlay(core, ui, &pal, body_rect);
                    }
                    if card_anchor_rect != Rect::NOTHING {
                        render_device_dropdown_overlay(
                            core,
                            ui,
                            &pal,
                            card_anchor_rect,
                            sel_btn_rect,
                            body_rect,
                        );
                    }
                    render_body_modals(core, ui, &pal, body_rect);
                },
            );
        });
}
