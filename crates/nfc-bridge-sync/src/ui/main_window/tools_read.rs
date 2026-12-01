use super::super::icons::{cap_center_offset_y, glyph, paint_glyph, paint_sync_icon, semibold};
use super::super::state::SharedUiCore;
use super::super::theme::ThemePalette;
use super::super::widgets::{paint_inline_capsule, paint_status_badge};
use crate::ipc::IpcCommand;
use crate::tools::{
    history::{save_read_history, MAX_READ_HISTORY},
    model::{ParsedNdefRecord, TagMemoryProtection, TagScanResult},
    ndef_parser::decode_hex,
};
use egui::{
    Align, Color32, CornerRadius, FontId, Id, Layout, Margin, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Vec2,
};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct SnapshotRead {
    lang_is_es: bool,
    tools_sync_enabled: bool,
    driver_online: bool,
    connected: bool,
    paused: bool,
    device_name: Option<String>,
    live_tag_present: bool,
    live_tag_uid: Option<String>,
    pcsc_readers: Vec<String>,
    history: Vec<TagScanResult>,
    selected_id: Option<String>,
    raw_expanded: bool,
    copied_key: Option<String>,
    ui_settings: crate::ipc::SyncUiSettings,
}

#[derive(Clone)]
enum Action {
    SelectScan(usize),
    DeleteScan(usize),
    ClearHistory,
    RereadSyncTag,
    ScanPcsc,
    EnableSync,
    CopyText { key: &'static str, value: String },
    OpenUrl,
    ToggleRawDump,
}

pub(crate) fn render_tools_read_tab(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
) {
    let snap = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if let Some((_, exp)) = g.copied_key {
            if now >= exp {
                g.copied_key = None;
            }
        }
        let copied_key = g.copied_key.as_ref().map(|(k, _)| k.clone());
        let lang = g.current_lang().to_string();
        let lang_is_es = g.i18n.resolve_lang_code(&lang) == "es";

        let selected_id = g
            .tools_selected_scan_id
            .clone()
            .filter(|id| g.tools_read_history.iter().any(|s| &s.id == id))
            .or_else(|| g.tools_read_history.first().map(|s| s.id.clone()));
        g.tools_selected_scan_id = selected_id.clone();

        SnapshotRead {
            lang_is_es,
            tools_sync_enabled: g.live.ui_settings.tools_sync_enabled,
            driver_online: g.live.driver_online,
            connected: g.live.connected,
            paused: g.live.paused,
            device_name: g.live.device_name.clone(),
            live_tag_present: g.live.tag_present,
            live_tag_uid: g.live.tag_uid.clone(),
            pcsc_readers: g.pcsc.readers(),
            history: g.tools_read_history.clone(),
            selected_id,
            raw_expanded: g.tools_read_raw_expanded,
            copied_key,
            ui_settings: g.live.ui_settings.clone(),
        }
    };

    let selected_scan = snap
        .selected_id
        .as_deref()
        .and_then(|id| snap.history.iter().find(|s| s.id == id))
        .or_else(|| snap.history.first());

    let is_split = !snap.history.is_empty() && selected_scan.is_some();
    let raw_t = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let target = if is_split { 1.0_f32 } else { 0.0_f32 };
        let now = Instant::now();
        if g.tools_read_last_split != is_split {
            g.tools_read_last_split = is_split;
            g.tools_read_anim_last_at = Some(now);
        }
        if (g.tools_read_anim_t - target).abs() > 0.001 {
            let dt = g
                .tools_read_anim_last_at
                .map(|t0| now.duration_since(t0).as_secs_f32())
                .unwrap_or(1.0 / 60.0)
                .clamp(1.0 / 240.0, 1.0 / 24.0);
            let step = dt / 0.34;
            if g.tools_read_anim_t < target {
                g.tools_read_anim_t = (g.tools_read_anim_t + step).min(target);
            } else {
                g.tools_read_anim_t = (g.tools_read_anim_t - step).max(target);
            }
            g.tools_read_anim_last_at = Some(now);
            ui.ctx().request_repaint();
        } else {
            g.tools_read_anim_t = target;
            g.tools_read_anim_last_at = None;
        }
        g.tools_read_anim_t
    };
    let t = if raw_t < 0.5 {
        4.0 * raw_t * raw_t * raw_t
    } else {
        1.0 - (-2.0 * raw_t + 2.0).powi(3) / 2.0
    };

    let avail_rect = ui.available_rect_before_wrap();
    if ui.ctx().input(|i| i.viewport().minimized == Some(true))
        || avail_rect.width() < 200.0
        || avail_rect.height() < 120.0
    {
        return;
    }
    let avail_w = avail_rect.width().max(260.0);
    let col_h = avail_rect.height().max(220.0);
    let col_gap = 12.0;
    // Misma proporción geométrica exacta que la vista Sync (`left_w : right_w = 1.16 : 1.04`)
    let full_left_w = ((avail_w - col_gap) * (1.16 / 2.20)).floor();
    let full_right_w = (avail_w - col_gap - full_left_w).max(200.0);

    let shift_x = (full_left_w + col_gap) * t;
    let right_x = avail_rect.left() + shift_x;
    let right_w = (avail_w - shift_x).max(full_right_w);
    let right_rect = Rect::from_min_size(Pos2::new(right_x, avail_rect.top()), Vec2::new(right_w, col_h));

    ui.allocate_rect(avail_rect, Sense::hover());

    let mut action: Option<Action> = None;

    // 1) Columna izquierda: Historial (se revela progresivamente con la animación)
    if t > 0.01 {
        let reveal_w = (right_x - avail_rect.left() - col_gap * t).clamp(0.0, full_left_w);
        if reveal_w > 4.0 {
            let left_rect = Rect::from_min_size(avail_rect.min, Vec2::new(full_left_w, col_h));
            let clip_rect = Rect::from_min_size(avail_rect.min, Vec2::new(reveal_w, col_h));
            let left_alpha = ((t - 0.12) / 0.88).clamp(0.0, 1.0);
            let mut left_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            left_ui.set_clip_rect(left_ui.clip_rect().intersect(clip_rect));
            left_ui.multiply_opacity(left_alpha);
            render_history_column(core, &mut left_ui, pal, &snap, selected_scan, &mut action);
        }
    }

    // 2) Panel derecho: Esperando NFC (full width en t=0) <-> Información NFC (tamaño Sync en t=1)
    let mut right_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    right_ui.set_clip_rect(right_ui.clip_rect().intersect(right_rect));
    let pad = (14.0 * t + 18.0 * (1.0 - t)).round() as i8;
    let rad = (8.0 * t + 10.0 * (1.0 - t)).round() as u8;
    egui::Frame::new()
        .fill(pal.surface_card)
        .stroke(Stroke::new(1.0, pal.outline))
        .corner_radius(CornerRadius::same(rad))
        .inner_margin(Margin::same(pad))
        .show(&mut right_ui, |ui| {
            ui.set_min_size(Vec2::new(
                (right_w - f32::from(pad) * 2.0 - 2.0).max(160.0),
                (col_h - f32::from(pad) * 2.0 - 2.0).max(180.0),
            ));

            if is_split && t >= 0.2 {
                if let Some(scan) = selected_scan {
                    let detail_alpha = ((t - 0.2) / 0.8).clamp(0.0, 1.0);
                    ui.multiply_opacity(detail_alpha);
                    render_scan_detail_panel(core, ui, pal, &snap, scan, &mut action);
                }
            } else {
                let hero_alpha = ((0.65 - t) / 0.65).clamp(0.0, 1.0);
                ui.multiply_opacity(hero_alpha);
                render_waiting_hero(core, ui, pal, &snap, &mut action);
            }
        });

    if let Some(act) = action {
        handle_action(core, ui.ctx(), &snap, act);
    }
}

fn handle_action(
    core: &Arc<Mutex<SharedUiCore>>,
    ctx: &egui::Context,
    snap: &SnapshotRead,
    act: Action,
) {
    match act {
        Action::SelectScan(idx) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(item) = g.tools_read_history.get(idx) {
                g.tools_selected_scan_id = Some(item.id.clone());
                g.tools_read_raw_expanded = false;
            }
        }
        Action::DeleteScan(idx) => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            if idx < g.tools_read_history.len() {
                let removed_id = g.tools_read_history[idx].id.clone();
                g.tools_read_history.remove(idx);
                if g.tools_read_history.len() > MAX_READ_HISTORY {
                    g.tools_read_history.truncate(MAX_READ_HISTORY);
                }
                if g.tools_selected_scan_id.as_deref() == Some(removed_id.as_str()) {
                    g.tools_selected_scan_id = g.tools_read_history.first().map(|s| s.id.clone());
                    g.tools_read_raw_expanded = false;
                }
                save_read_history(&g.tools_read_history);
            }
        }
        Action::ClearHistory => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_read_history.clear();
            g.tools_selected_scan_id = None;
            g.tools_read_raw_expanded = false;
            save_read_history(&g.tools_read_history);
        }
        Action::RereadSyncTag => {
            let g = core.lock().unwrap_or_else(|e| e.into_inner());
            let ipc = g.ipc.clone();
            g.rt.spawn(async move {
                let _ = ipc.send_command(IpcCommand::InspectAttachedTag).await;
            });
        }
        Action::ScanPcsc => {
            let g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.pcsc.request_rescan();
        }
        Action::EnableSync => {
            let mut next = snap.ui_settings.clone();
            next.tools_sync_enabled = true;
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.live.ui_settings.tools_sync_enabled = true;
            g.ui_settings_dirty_until = Some(Instant::now() + Duration::from_millis(1800));
            let ipc = g.ipc.clone();
            g.rt.spawn(async move {
                ipc.update_ui_settings(next).await;
                let _ = ipc.send_command(IpcCommand::SetPaused { paused: false }).await;
            });
        }
        Action::CopyText { key, value } => {
            ctx.copy_text(value);
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.copied_key = Some((key.to_string(), Instant::now() + Duration::from_millis(1400)));
        }
        Action::OpenUrl => {}
        Action::ToggleRawDump => {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_read_raw_expanded = !g.tools_read_raw_expanded;
        }
    }
}

fn render_waiting_hero(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &SnapshotRead,
    action: &mut Option<Action>,
) {
    let (title, badge_txt, desc, can_sync_btn, sync_btn_lbl, scan_btn_lbl, local_note) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let sync_ready = snap.tools_sync_enabled && snap.driver_online && snap.connected && !snap.paused;
        let has_pcsc = !snap.pcsc_readers.is_empty();
        let ready = sync_ready || has_pcsc;
        let badge = if ready {
            g.t("tools_read_ready_badge").to_string()
        } else {
            g.t("tools_read_no_reader_badge").to_string()
        };
        let desc = if ready {
            g.t("tools_read_wait_desc").to_string()
        } else {
            g.t("tools_read_wait_no_reader").to_string()
        };
        let local_note = if has_pcsc {
            Some(g.t_vars(
                "tools_read_local_readers",
                &[("count", &snap.pcsc_readers.len().to_string())],
            ))
        } else {
            None
        };
        (
            g.t("tools_shell_read_title").to_string(),
            badge,
            desc,
            !snap.tools_sync_enabled,
            g.t("tools_sync_enable_btn").to_string(),
            g.t("tools_read_scan_local_btn").to_string(),
            local_note,
        )
    };

    let sync_ready = snap.tools_sync_enabled && snap.driver_online && snap.connected && !snap.paused;
    let ready = sync_ready || !snap.pcsc_readers.is_empty();

    let avail = ui.available_size();
    let content_h = if can_sync_btn || local_note.is_some() { 248.0 } else { 206.0 };
    let top_pad = ((avail.y - content_h) * 0.44).max(12.0);
    ui.add_space(top_pad);

    ui.vertical_centered(|ui| {
        let badge_fg = if ready { pal.accent_on_soft } else { pal.on_surface_muted };
        let badge_bg = if ready { pal.accent_soft } else { pal.surface_elevated };
        let badge_border = if ready { pal.accent_border } else { pal.outline };
        let gal = ui
            .painter()
            .layout_no_wrap(badge_txt, FontId::proportional(11.0), badge_fg);
        let (br, _) = ui.allocate_exact_size(Vec2::new(gal.size().x + 20.0, 22.0), Sense::hover());
        ui.painter().rect(
            br,
            CornerRadius::same(11),
            badge_bg,
            Stroke::new(1.0, badge_border),
            StrokeKind::Inside,
        );
        ui.painter().galley(
            Pos2::new(br.left() + 10.0, br.center().y - gal.size().y * 0.5),
            gal,
            badge_fg,
        );

        ui.add_space(10.0);
        let (cr, _) = ui.allocate_exact_size(Vec2::splat(94.0), Sense::hover());
        let center = cr.center();
        if ready {
            let t_sec = ui.input(|i| i.time) as f32;
            let phase1 = (t_sec / 2.2).fract();
            let phase2 = ((t_sec - 0.40) / 2.2).rem_euclid(1.0);
            for ph in [phase1, phase2] {
                let r = 30.0 + ph * 17.0;
                let alpha = ((1.0 - ph) * 105.0).round().clamp(0.0, 255.0) as u8;
                ui.painter().circle_stroke(
                    center,
                    r,
                    Stroke::new(
                        1.8,
                        Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), alpha),
                    ),
                );
            }
            let breathe = 1.0 + 0.04 * (t_sec * std::f32::consts::PI / 1.1).sin();
            ui.painter().circle(
                center,
                29.0 * breathe,
                pal.accent_soft,
                Stroke::new(1.25, pal.accent_border),
            );
            paint_glyph(
                ui.painter(),
                center,
                glyph::NFC,
                26.0 * breathe,
                pal.accent_on_soft,
            );
            ui.ctx().request_repaint();
        } else {
            ui.painter().circle(
                center,
                29.0,
                pal.surface_elevated,
                Stroke::new(1.0, pal.outline),
            );
            paint_glyph(
                ui.painter(),
                center,
                glyph::NFC,
                26.0,
                pal.on_surface_muted,
            );
        }

        ui.add_space(10.0);
        ui.label(RichText::new(title).font(semibold(17.0)).color(pal.on_surface));
        ui.add_space(6.0);
        ui.allocate_ui_with_layout(
            Vec2::new(390.0_f32.min(avail.x - 24.0), 48.0),
            Layout::top_down(Align::Center),
            |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(desc).size(12.5).color(pal.on_surface_muted),
                    )
                    .wrap(),
                );
            },
        );

        if let Some(note) = local_note {
            ui.add_space(6.0);
            paint_inline_capsule(ui, &note, false, pal);
        }

        if can_sync_btn {
            ui.add_space(14.0);
            let font1 = semibold(12.2);
            let font2 = FontId::proportional(12.0);
            let gal1 = ui.painter().layout_no_wrap(sync_btn_lbl, font1.clone(), pal.on_accent);
            let gal2 = ui.painter().layout_no_wrap(scan_btn_lbl, font2.clone(), pal.on_surface);
            let icon_w = 15.0;
            let ic_gap = 7.0;
            let pad_x = 18.0;
            let w1 = (icon_w + ic_gap + gal1.size().x + pad_x * 2.0).max(132.0);
            let w2 = (icon_w + ic_gap + gal2.size().x + pad_x * 2.0).max(148.0);
            let btn_gap = 10.0;
            let total_row_w = w1 + btn_gap + w2;

            ui.horizontal(|ui| {
                let left_off = ((ui.available_width() - total_row_w) * 0.5).max(0.0);
                ui.add_space(left_off);

                let (r1, resp1) = ui.allocate_exact_size(Vec2::new(w1, 36.0), Sense::click());
                if resp1.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let fill1 = if resp1.hovered() {
                    pal.accent.gamma_multiply(0.92)
                } else {
                    pal.accent
                };
                ui.painter()
                    .rect(r1, CornerRadius::same(8), fill1, Stroke::NONE, StrokeKind::Inside);
                let inner1 = icon_w + ic_gap + gal1.size().x;
                let start1 = r1.center().x - inner1 * 0.5;
                paint_sync_icon(
                    ui.painter(),
                    Pos2::new(start1 + icon_w * 0.5, r1.center().y),
                    icon_w,
                    pal.on_accent,
                    false,
                    fill1,
                );
                let dy1 = cap_center_offset_y(ui.painter(), &font1);
                ui.painter().galley(
                    Pos2::new(start1 + icon_w + ic_gap, r1.center().y - dy1),
                    gal1,
                    pal.on_accent,
                );
                if resp1.clicked() {
                    *action = Some(Action::EnableSync);
                }

                ui.add_space(btn_gap);

                let (r2, resp2) = ui.allocate_exact_size(Vec2::new(w2, 36.0), Sense::click());
                if resp2.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().rect(
                    r2,
                    CornerRadius::same(8),
                    if resp2.hovered() { pal.surface_elevated } else { pal.surface },
                    Stroke::new(1.0, if resp2.hovered() { pal.accent_border } else { pal.outline }),
                    StrokeKind::Inside,
                );
                let inner2 = icon_w + ic_gap + gal2.size().x;
                let start2 = r2.center().x - inner2 * 0.5;
                paint_glyph(
                    ui.painter(),
                    Pos2::new(start2 + icon_w * 0.5, r2.center().y),
                    glyph::REFRESH,
                    icon_w,
                    if resp2.hovered() { pal.on_surface } else { pal.on_surface_muted },
                );
                let dy2 = cap_center_offset_y(ui.painter(), &font2);
                ui.painter().galley(
                    Pos2::new(start2 + icon_w + ic_gap, r2.center().y - dy2),
                    gal2,
                    pal.on_surface,
                );
                if resp2.clicked() {
                    *action = Some(Action::ScanPcsc);
                }
            });
        }
    });
}

fn render_history_column(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &SnapshotRead,
    selected_scan: Option<&TagScanResult>,
    action: &mut Option<Action>,
) {
    let (hist_title, count_txt, clear_lbl, no_ndef_lbl, reread_tip, reader_txt, reader_col, can_reread) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let cnt = snap.history.len().to_string();
        let sync_ready = snap.tools_sync_enabled && snap.driver_online && snap.connected && !snap.paused;
        let (r_txt, r_col, can_re) = if sync_ready && snap.live_tag_present {
            let uid = snap.live_tag_uid.as_deref().unwrap_or("-");
            (
                g.t_vars("tools_read_status_in_field", &[("uid", uid)]),
                pal.led_green,
                true,
            )
        } else if sync_ready {
            let dev = snap.device_name.as_deref().unwrap_or("Android");
            (
                g.t_vars("tools_read_status_sync_ready", &[("device", dev)]),
                pal.accent,
                false,
            )
        } else if let Some(first_reader) = snap.pcsc_readers.first() {
            (
                g.t_vars("tools_read_status_pcsc_ready", &[("reader", first_reader)]),
                pal.accent,
                true,
            )
        } else {
            (
                g.t("tools_read_status_idle").to_string(),
                pal.on_surface_muted,
                false,
            )
        };
        (
            g.t("tools_read_history_title").to_string(),
            g.t_vars("tools_read_history_count", &[("count", &cnt)]),
            g.t("tools_read_clear_history").to_string(),
            g.t("tools_read_no_ndef").to_string(),
            g.t("tools_read_reread_tip").to_string(),
            r_txt,
            r_col,
            can_re,
        )
    };

    ui.horizontal(|ui| {
        ui.label(RichText::new(hist_title).font(semibold(16.0)).color(pal.on_surface));
        ui.add_space(6.0);
        ui.label(RichText::new(count_txt).size(12.0).color(pal.on_surface_muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let gal = ui.painter().layout_no_wrap(clear_lbl.clone(), semibold(11.5), pal.accent_on_soft);
            let (cr, resp) = ui.allocate_exact_size(Vec2::new(gal.size().x + 16.0, 22.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(cr, CornerRadius::same(6), pal.red_soft);
            }
            let fg = if resp.hovered() { pal.red_disconnect } else { pal.on_surface_muted };
            ui.painter().text(
                cr.center(),
                egui::Align2::CENTER_CENTER,
                clear_lbl,
                semibold(11.5),
                fg,
            );
            if resp.clicked() {
                *action = Some(Action::ClearHistory);
            }
        });
    });

    ui.add_space(10.0);

    // Barra compacta de estado del lector activo (Sync móvil / PC/SC)
    let bar_w = ui.available_width();
    let (bar_r, _) = ui.allocate_exact_size(Vec2::new(bar_w, 32.0), Sense::hover());
    ui.painter().rect(
        bar_r,
        CornerRadius::same(8),
        pal.surface_card,
        Stroke::new(1.0, pal.outline),
        StrokeKind::Inside,
    );
    ui.painter()
        .circle_filled(Pos2::new(bar_r.left() + 13.0, bar_r.center().y), 3.5, reader_col);
    let max_bar_text_w = (bar_w - if can_reread { 58.0 } else { 30.0 }).max(80.0);
    ui.painter().with_clip_rect(Rect::from_min_size(
        Pos2::new(bar_r.left() + 24.0, bar_r.top()),
        Vec2::new(max_bar_text_w, bar_r.height()),
    )).text(
        Pos2::new(bar_r.left() + 24.0, bar_r.center().y),
        egui::Align2::LEFT_CENTER,
        reader_txt,
        FontId::proportional(11.5),
        pal.on_surface,
    );

    if can_reread {
        let btn_r = Rect::from_center_size(Pos2::new(bar_r.right() - 16.0, bar_r.center().y), Vec2::splat(24.0));
        let btn_resp = ui.interact(btn_r, Id::unique("tools_read_reread_btn"), Sense::click());
        if btn_resp.hovered() {
            ui.painter().rect_filled(btn_r, CornerRadius::same(6), pal.surface_elevated);
        }
        paint_glyph(
            ui.painter(),
            btn_r.center(),
            glyph::REFRESH,
            15.0,
            if btn_resp.hovered() { pal.accent } else { pal.on_surface_muted },
        );
        if btn_resp.clicked() {
            *action = Some(if snap.live_tag_present {
                Action::RereadSyncTag
            } else {
                Action::ScanPcsc
            });
        }
        btn_resp.on_hover_text(reread_tip);
    }

    ui.add_space(8.0);

    // Lista scrollable del historial de lecturas
    ScrollArea::vertical()
        .id_salt("tools_read_history_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for (idx, item) in snap.history.iter().enumerate() {
                let is_selected = selected_scan.is_some_and(|s| s.id == item.id);
                let row_w = ui.available_width();
                let row_h = 54.0;
                let (row_r, row_resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                let del_r = Rect::from_center_size(Pos2::new(row_r.right() - 20.0, row_r.center().y), Vec2::splat(26.0));
                let del_resp = ui.interact(del_r, ui.make_persistent_id(("hist_del", &item.id)), Sense::click());

                let (bg, border) = if is_selected {
                    (pal.accent_soft, pal.accent_border)
                } else if row_resp.hovered() {
                    (pal.surface_elevated, pal.outline_variant)
                } else {
                    (pal.surface_card, pal.outline)
                };
                ui.painter().rect(
                    row_r,
                    CornerRadius::same(8),
                    bg,
                    Stroke::new(1.0, border),
                    StrokeKind::Inside,
                );

                // Icono chip
                let ic_box = Rect::from_min_size(Pos2::new(row_r.left() + 8.0, row_r.center().y - 17.0), Vec2::splat(34.0));
                ui.painter().rect(
                    ic_box,
                    CornerRadius::same(7),
                    if is_selected { pal.accent_card_bg } else { pal.surface_elevated },
                    Stroke::new(1.0, if is_selected { pal.accent_border } else { pal.outline }),
                    StrokeKind::Inside,
                );
                paint_glyph(
                    ui.painter(),
                    ic_box.center(),
                    glyph::NFC,
                    17.0,
                    if is_selected { pal.accent } else { pal.on_surface_muted },
                );

                let text_x = ic_box.right() + 10.0;
                let text_max_w = (del_r.left() - text_x - 6.0).max(80.0);
                let text_clip = Rect::from_min_size(Pos2::new(text_x, row_r.top() + 4.0), Vec2::new(text_max_w, row_h - 8.0));

                let time_str = format_local_time(item.timestamp_unix_ms);
                let top_title = format!("{}  •  {}", item.chip_display_name, item.uid_colon_hex);
                ui.painter().with_clip_rect(text_clip).text(
                    Pos2::new(text_x, row_r.top() + 10.0),
                    egui::Align2::LEFT_TOP,
                    top_title,
                    semibold(12.5),
                    pal.on_surface,
                );

                let first_summary = item
                    .ndef_records
                    .first()
                    .map(|r| r.summary.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&no_ndef_lbl);
                let sub_txt = format!("{time_str}  •  {first_summary}");
                ui.painter().with_clip_rect(text_clip).text(
                    Pos2::new(text_x, row_r.top() + 29.0),
                    egui::Align2::LEFT_TOP,
                    sub_txt,
                    FontId::proportional(11.0),
                    pal.on_surface_muted,
                );

                if del_resp.hovered() {
                    ui.painter().rect_filled(del_r, CornerRadius::same(6), pal.red_soft);
                }
                paint_glyph(
                    ui.painter(),
                    del_r.center(),
                    glyph::DELETE,
                    15.0,
                    if del_resp.hovered() {
                        pal.red_disconnect
                    } else if row_resp.hovered() || is_selected {
                        pal.on_surface_muted
                    } else {
                        pal.on_surface_muted.gamma_multiply(0.55)
                    },
                );

                if del_resp.clicked() {
                    *action = Some(Action::DeleteScan(idx));
                } else if row_resp.clicked() {
                    *action = Some(Action::SelectScan(idx));
                }
            }
        });
}

fn render_scan_detail_panel(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &SnapshotRead,
    scan: &TagScanResult,
    action: &mut Option<Action>,
) {
    let is_live = snap.live_tag_present
        && snap
            .live_tag_uid
            .as_deref()
            .is_some_and(|u| u.eq_ignore_ascii_case(&scan.uid_hex));

    let (
        in_field_lbl,
        std_lbl,
        tech_lbl,
        atqa_sak_lbl,
        hist_lbl,
        cap_lbl,
        mem_lbl,
        prot_lbl,
        prot_val,
        ndef_title,
        ndef_empty_lbl,
        raw_title,
        open_url_lbl,
        rw_badge,
    ) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let prot_val = match scan.protection {
            TagMemoryProtection::None => g.t("tools_read_lock_none"),
            TagMemoryProtection::PasswordProtected => g.t("tools_read_lock_pwd"),
            TagMemoryProtection::ReadOnlyLocked => g.t("tools_read_lock_perm"),
            TagMemoryProtection::PartialLocked => g.t("tools_read_lock_partial"),
            TagMemoryProtection::Unknown => g.t(if scan.is_writable {
                "tools_read_writable"
            } else {
                "tools_read_readonly"
            }),
        }
        .to_string();
        let has_iso_dep = scan.technologies.iter().any(|t| t.eq_ignore_ascii_case("IsoDep"));
        let hist_lbl = if has_iso_dep {
            g.t("tools_read_ats_label").to_string()
        } else {
            g.t("tools_read_hist_label").to_string()
        };
        let rw_badge = if scan.protection == TagMemoryProtection::PasswordProtected {
            "PWD"
        } else if scan.max_ndef_bytes > 0 || scan.is_ndef_formatted {
            if scan.is_writable { "RW" } else { "RO" }
        } else if has_iso_dep {
            "ISO-DEP"
        } else {
            "NFC"
        };
        let raw_bytes_len = scan.pages_hex.len() / 2;
        let ndef_empty_key = if scan.is_ndef_formatted {
            "tools_read_ndef_empty"
        } else {
            "tools_read_no_ndef"
        };
        (
            g.t("tools_read_in_field").to_string(),
            g.t("tools_read_std_label").to_string(),
            g.t("tools_read_tech_label").to_string(),
            g.t("tools_read_atqa_sak_label").to_string(),
            hist_lbl,
            g.t("tools_read_capacity_label").to_string(),
            g.t("tools_read_memory_label").to_string(),
            g.t("tools_read_protection_label").to_string(),
            prot_val,
            g.t_vars("tools_read_ndef_title", &[("count", &scan.ndef_records.len().to_string())]),
            g.t(ndef_empty_key).to_string(),
            g.t_vars("tools_read_raw_title", &[("bytes", &raw_bytes_len.to_string())]),
            g.t("tools_read_open_url").to_string(),
            rw_badge.to_string(),
        )
    };

    // Cabecera superior idéntica al lenguaje visual de paneles Sync
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(&scan.chip_display_name)
                .font(semibold(16.0))
                .color(pal.on_surface),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            paint_status_badge(ui, &rw_badge, scan.is_writable, pal);
            if is_live {
                ui.add_space(4.0);
                paint_green_pill(ui, &in_field_lbl, pal);
            }
        });
    });

    ui.add_space(4.0);
    // UID clickable + origen
    ui.horizontal(|ui| {
        let uid_copied = snap.copied_key.as_deref() == Some("read_uid");
        let uid_txt = format!("UID: {}", scan.uid_colon_hex);
        let gal = ui.painter().layout_no_wrap(
            uid_txt.clone(),
            FontId::monospace(11.5),
            pal.accent_on_soft,
        );
        let (ur, uresp) = ui.allocate_exact_size(Vec2::new(gal.size().x + 30.0, 24.0), Sense::click());
        ui.painter().rect(
            ur,
            CornerRadius::same(7),
            if uresp.hovered() { pal.accent_soft } else { pal.surface_elevated },
            Stroke::new(1.0, if uresp.hovered() { pal.accent_border } else { pal.outline }),
            StrokeKind::Inside,
        );
        ui.painter().galley(
            Pos2::new(ur.left() + 8.0, ur.center().y - gal.size().y * 0.5),
            gal,
            pal.accent_on_soft,
        );
        paint_glyph(
            ui.painter(),
            Pos2::new(ur.right() - 12.0, ur.center().y),
            if uid_copied { glyph::CHECK } else { glyph::CONTENT_COPY },
            13.0,
            if uid_copied { pal.led_green } else { pal.on_surface_muted },
        );
        if uresp.clicked() {
            *action = Some(Action::CopyText {
                key: "read_uid",
                value: scan.uid_colon_hex.clone(),
            });
        }

        if !scan.source_label.is_empty() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(&scan.source_label)
                        .size(11.0)
                        .color(pal.on_surface_muted),
                );
            });
        }
    });

    ui.add_space(8.0);
    let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(div_r.left(), div_r.center().y), Pos2::new(div_r.right(), div_r.center().y)],
        Stroke::new(1.0, pal.outline),
    );
    ui.add_space(8.0);

    ScrollArea::vertical()
        .id_salt(("tools_read_detail_scroll", &scan.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;

            if let Some(ref err) = scan.read_error {
                egui::Frame::new()
                    .fill(pal.amber_soft)
                    .stroke(Stroke::new(1.0, pal.amber_pause.gamma_multiply(0.5)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.label(RichText::new(err).size(11.5).color(pal.on_amber_soft));
                    });
            }

            // Bloque compacto de metadatos técnicos
            egui::Frame::new()
                .fill(pal.surface_elevated)
                .stroke(Stroke::new(1.0, pal.outline))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if !scan.tag_standard_label.is_empty() {
                        kv_row(ui, pal, &std_lbl, &scan.tag_standard_label, false);
                    }
                    let techs_str = if scan.technologies.is_empty() {
                        "-".to_string()
                    } else {
                        scan.technologies.join(", ")
                    };
                    kv_row(ui, pal, &tech_lbl, &techs_str, false);
                    if !scan.atqa_hex.is_empty() || !scan.sak_hex.is_empty() {
                        let v = format!(
                            "ATQA {} • SAK {}",
                            if scan.atqa_hex.is_empty() { "--" } else { &scan.atqa_hex },
                            if scan.sak_hex.is_empty() { "--" } else { &scan.sak_hex }
                        );
                        kv_row(ui, pal, &atqa_sak_lbl, &v, true);
                    }
                    if !scan.historical_hex.is_empty() {
                        kv_row(ui, pal, &hist_lbl, &format!("0x{}", scan.historical_hex), true);
                    }
                    let cap_max = if scan.max_ndef_bytes > 0 {
                        scan.max_ndef_bytes
                    } else {
                        scan.total_user_bytes
                    };
                    if cap_max > 0 || scan.is_ndef_formatted {
                        let unit = if scan.page_size_bytes == 16 {
                            if snap.lang_is_es { "bloques" } else { "blocks" }
                        } else if snap.lang_is_es {
                            "págs"
                        } else {
                            "pages"
                        };
                        let cap_val = if scan.total_pages > 0 {
                            format!("{} / {} B ({} {unit})", scan.used_ndef_bytes, cap_max, scan.total_pages)
                        } else {
                            format!("{} / {} B", scan.used_ndef_bytes, cap_max)
                        };
                        kv_row(ui, pal, &cap_lbl, &cap_val, false);
                        if cap_max > 0 {
                            let pct = (scan.used_ndef_bytes as f32 / cap_max as f32).clamp(0.0, 1.0);
                            let (bar_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), Sense::hover());
                            ui.painter().rect_filled(bar_r, CornerRadius::same(3), pal.surface);
                            if pct > 0.0 {
                                let fill_w = (bar_r.width() * pct).max(4.0);
                                ui.painter().rect_filled(
                                    Rect::from_min_size(bar_r.min, Vec2::new(fill_w, bar_r.height())),
                                    CornerRadius::same(3),
                                    pal.accent,
                                );
                            }
                        }
                    }
                    if !scan.memory_summary.is_empty() {
                        kv_row(ui, pal, &mem_lbl, &scan.memory_summary, false);
                    }
                    kv_row(ui, pal, &prot_lbl, &prot_val, false);
                });

            // Registros NDEF
            ui.add_space(2.0);
            ui.label(RichText::new(ndef_title).font(semibold(13.0)).color(pal.on_surface));

            if scan.ndef_records.is_empty() {
                egui::Frame::new()
                    .fill(pal.surface_elevated)
                    .stroke(Stroke::new(1.0, pal.outline))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new(ndef_empty_lbl).size(12.0).color(pal.on_surface_muted));
                    });
            } else {
                for rec in &scan.ndef_records {
                    render_ndef_record_card(ui, pal, rec, snap.copied_key.as_deref(), &open_url_lbl, action);
                }
            }

            // Volcado hex de páginas (colapsable)
            if !scan.pages_hex.is_empty() {
                ui.add_space(2.0);
                let (hdr_r, hdr_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
                ui.painter().rect(
                    hdr_r,
                    CornerRadius::same(7),
                    if hdr_resp.hovered() { pal.surface_elevated } else { Color32::TRANSPARENT },
                    Stroke::new(1.0, pal.outline),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    Pos2::new(hdr_r.left() + 10.0, hdr_r.center().y),
                    egui::Align2::LEFT_CENTER,
                    raw_title,
                    semibold(12.0),
                    pal.on_surface_muted,
                );
                paint_glyph(
                    ui.painter(),
                    Pos2::new(hdr_r.right() - 14.0, hdr_r.center().y),
                    if snap.raw_expanded {
                        glyph::KEYBOARD_ARROW_UP
                    } else {
                        glyph::KEYBOARD_ARROW_DOWN
                    },
                    16.0,
                    pal.on_surface_muted,
                );
                if hdr_resp.clicked() {
                    *action = Some(Action::ToggleRawDump);
                }

                if snap.raw_expanded {
                    let dump_text = format_pages_dump(&scan.pages_hex, scan.page_size_bytes);
                    egui::Frame::new()
                        .fill(pal.surface)
                        .stroke(Stroke::new(1.0, pal.outline))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.add(
                                egui::Label::new(
                                    RichText::new(dump_text)
                                        .font(FontId::monospace(10.5))
                                        .color(pal.on_surface_muted),
                                )
                                .selectable(true),
                            );
                        });
                }
            }
        });
}

fn render_ndef_record_card(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    rec: &ParsedNdefRecord,
    copied_key: Option<&str>,
    open_url_lbl: &str,
    action: &mut Option<Action>,
) {
    egui::Frame::new()
        .fill(pal.surface_elevated)
        .stroke(Stroke::new(1.0, pal.outline))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let tag_lbl = format!("#{} • {}", rec.index + 1, rec.type_label);
                let gal = ui.painter().layout_no_wrap(tag_lbl, semibold(10.5), pal.accent_on_soft);
                let (br, _) = ui.allocate_exact_size(Vec2::new(gal.size().x + 14.0, 19.0), Sense::hover());
                ui.painter().rect(
                    br,
                    CornerRadius::same(6),
                    pal.accent_soft,
                    Stroke::new(1.0, pal.accent_border),
                    StrokeKind::Inside,
                );
                ui.painter().galley(
                    Pos2::new(br.left() + 7.0, br.center().y - gal.size().y * 0.5),
                    gal,
                    pal.accent_on_soft,
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let is_copied = copied_key == Some("rec_val");
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                    if cresp.hovered() {
                        ui.painter().rect_filled(cr, CornerRadius::same(5), pal.surface);
                    }
                    paint_glyph(
                        ui.painter(),
                        cr.center(),
                        if is_copied { glyph::CHECK } else { glyph::CONTENT_COPY },
                        13.0,
                        if is_copied { pal.led_green } else { pal.on_surface_muted },
                    );
                    if cresp.clicked() && !rec.copy_value.is_empty() {
                        *action = Some(Action::CopyText {
                            key: "rec_val",
                            value: rec.copy_value.clone(),
                        });
                    }

                    if let Some(ref url) = rec.open_url {
                        let (or, oresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                        if oresp.hovered() {
                            ui.painter().rect_filled(or, CornerRadius::same(5), pal.surface);
                        }
                        paint_glyph(
                            ui.painter(),
                            or.center(),
                            glyph::OPEN_IN_NEW,
                            13.0,
                            if oresp.hovered() { pal.accent } else { pal.on_surface_muted },
                        );
                        if oresp.clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                            *action = Some(Action::OpenUrl);
                        }
                        oresp.on_hover_text(open_url_lbl);
                    }

                    ui.label(
                        RichText::new(format!("{} B", rec.total_byte_size))
                            .font(FontId::monospace(10.5))
                            .color(pal.on_surface_muted),
                    );
                });
            });

            if !rec.summary.is_empty() {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(&rec.summary)
                            .font(semibold(12.5))
                            .color(pal.on_surface),
                    )
                    .wrap()
                    .selectable(true),
                );
            }

            for line in &rec.detail_lines {
                ui.add(
                    egui::Label::new(RichText::new(line).size(11.5).color(pal.on_surface_muted))
                        .wrap()
                        .selectable(true),
                );
            }

            if !rec.raw_payload_hex.is_empty() {
                let preview: String = rec
                    .raw_payload_hex
                    .chars()
                    .take(48)
                    .collect::<Vec<_>>()
                    .chunks(2)
                    .map(|c| c.iter().collect::<String>())
                    .collect::<Vec<_>>()
                    .join(" ");
                ui.label(
                    RichText::new(format!("HEX: {preview}"))
                        .font(FontId::monospace(10.0))
                        .color(pal.on_surface_muted.gamma_multiply(0.85)),
                );
            }
        });
}

fn kv_row(ui: &mut egui::Ui, pal: &ThemePalette, label: &str, value: &str, mono: bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5).color(pal.on_surface_muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut rt = RichText::new(value).color(pal.on_surface);
            rt = if mono {
                rt.font(FontId::monospace(11.0))
            } else {
                rt.size(11.5)
            };
            ui.add(egui::Label::new(rt).wrap().selectable(true));
        });
    });
}

fn paint_green_pill(ui: &mut egui::Ui, text: &str, pal: &ThemePalette) {
    let fg = pal.led_green;
    let bg = fg.gamma_multiply(0.14);
    let gal = ui.painter().layout_no_wrap(text.to_string(), semibold(10.5), fg);
    let (r, _) = ui.allocate_exact_size(Vec2::new(gal.size().x + 14.0, 21.0), Sense::hover());
    ui.painter().rect(
        r,
        CornerRadius::same(11),
        bg,
        Stroke::new(1.0, fg.gamma_multiply(0.4)),
        StrokeKind::Inside,
    );
    ui.painter().galley(
        Pos2::new(r.left() + 7.0, r.center().y - gal.size().y * 0.5),
        gal,
        fg,
    );
}

fn format_pages_dump(pages_hex: &str, page_size: usize) -> String {
    let bytes = decode_hex(pages_hex);
    let step = page_size.max(4);
    let mut lines = Vec::new();
    for (idx, chunk) in bytes.chunks(step).enumerate() {
        let hex_part = chunk
            .iter()
            .map(|b| format!("{:02X}", b))
            .collect::<Vec<_>>()
            .join(" ");
        let ascii_part: String = chunk
            .iter()
            .map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '.' })
            .collect();
        lines.push(format!("P{:02}: {:<12} | {}", idx, hex_part, ascii_part));
    }
    lines.join("\n")
}

#[repr(C)]
#[derive(Default)]
struct WinFileTime {
    low: u32,
    high: u32,
}

#[repr(C)]
#[derive(Default)]
struct WinSystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

extern "system" {
    fn FileTimeToLocalFileTime(lp_file_time: *const WinFileTime, lp_local_file_time: *mut WinFileTime) -> i32;
    fn FileTimeToSystemTime(lp_file_time: *const WinFileTime, lp_system_time: *mut WinSystemTime) -> i32;
}

fn format_local_time(unix_ms: u64) -> String {
    // 100-ns intervals between 1601-01-01 and 1970-01-01 = 116444736000000000
    let ft_ticks = unix_ms.saturating_mul(10_000).saturating_add(116_444_736_000_000_000);
    let utc = WinFileTime {
        low: (ft_ticks & 0xFFFF_FFFF) as u32,
        high: (ft_ticks >> 32) as u32,
    };
    let mut local = WinFileTime::default();
    let mut st = WinSystemTime::default();
    let ok = unsafe {
        FileTimeToLocalFileTime(&utc, &mut local) != 0 && FileTimeToSystemTime(&local, &mut st) != 0
    };
    if ok {
        format!(
            "{:02}/{:02} {:02}:{:02}:{:02}",
            st.day, st.month, st.hour, st.minute, st.second
        )
    } else {
        let secs = unix_ms / 1000;
        let h = (secs / 3600) % 24;
        let m = (secs / 60) % 60;
        let s = secs % 60;
        format!("{h:02}:{m:02}:{s:02}")
    }
}
