use super::super::icons::{cap_center_offset_y, glyph, paint_glyph, semibold};
use super::super::state::SharedUiCore;
use super::super::theme::ThemePalette;
use super::super::widgets::{about_row, paint_divider};
use crate::app_log::{
    build_diagnostic_report, clear as clear_logs, counts as log_counts, export_report_to_file,
    get_entries as get_log_entries, is_error_line,
};
use egui::{
    Align, Color32, CornerRadius, FontId, Layout, Margin, Pos2, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Vec2,
};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) fn render_opt_about(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
) {
    let (
        hdr,
        diag_hdr,
        app_name,
        app_ver,
        mode_lbl,
        mode_val,
        drv_ver_lbl,
        drv_state_lbl,
        drv_state_val,
        drv_online,
        proto_lbl,
        proto_val,
        errors_only,
        crash_banner,
        filter_all_lbl,
        filter_err_lbl,
        copy_lbl,
        copied_now,
        export_lbl,
        export_notice,
        clear_lbl,
        empty_lbl,
        product_slug,
        live_snap,
        app_ver_raw,
        app_build_raw,
        is_portable,
    ) = {
        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if let Some((_, exp)) = g.copied_key {
            if now >= exp {
                g.copied_key = None;
            }
        }
        if let Some((_, exp)) = g.logs_export_msg {
            if now >= exp {
                g.logs_export_msg = None;
            }
        }

        let u = &g.updates;
        let name = g.app_display_name();
        let ver = format!("v{} ({})", g.live.sync_version, g.live.sync_build_id);
        let dver = match (
            &g.live.snapshot.driver_version,
            &g.live.snapshot.driver_build_id,
        ) {
            (Some(v), Some(b)) => format!("v{} ({})", v, b),
            (Some(v), None) => format!("v{}", v),
            _ => g.t("about_driver_missing").to_string(),
        };
        let dst = g
            .t(if g.live.driver_online {
                "about_driver_active"
            } else {
                "about_driver_stopped"
            })
            .to_string();
        let (total_cnt, err_cnt, _) = log_counts();
        let copied_now = g.copied_key.as_ref().is_some_and(|(k, _)| k == "about_logs");
        let export_notice = g.logs_export_msg.as_ref().map(|(s, _)| s.clone());

        (
            g.t("settings_about_header").to_uppercase(),
            g.t("about_diag_header").to_uppercase(),
            name,
            ver,
            g.t("about_exec_mode_label").to_string(),
            g.t(if u.is_portable {
                "about_exec_portable"
            } else {
                "about_exec_installed"
            })
            .to_string(),
            dver,
            g.t("about_driver_state_label").to_string(),
            dst,
            g.live.driver_online,
            g.t("about_protocol_label").to_string(),
            g.t("about_protocol_val").to_string(),
            g.logs_errors_only,
            g.t("about_logs_crash_banner").to_string(),
            g.t_vars("about_logs_filter_all", &[("count", &total_cnt.to_string())]),
            g.t_vars("about_logs_filter_errors", &[("count", &err_cnt.to_string())]),
            g.t(if copied_now {
                "about_logs_copied"
            } else {
                "about_logs_copy"
            })
            .to_string(),
            copied_now,
            g.t("about_logs_export").to_string(),
            export_notice,
            g.t("about_logs_clear").to_string(),
            g.t("about_logs_empty").to_string(),
            g.product_slug.clone(),
            g.live.clone(),
            g.live.sync_version.clone(),
            g.live.sync_build_id.clone(),
            u.is_portable,
        )
    };

    super::options_section_header(ui, pal, &hdr, |_| {});

    egui::Frame::new()
        .fill(pal.surface_elevated)
        .stroke(Stroke::new(1.0, pal.outline))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            about_row(ui, pal, &app_name, &app_ver, true, pal.on_surface);
            ui.add_space(10.0);
            paint_divider(ui, pal);
            ui.add_space(10.0);
            about_row(ui, pal, "NFC Bridge Driver", &drv_ver_lbl, true, pal.on_surface);
            ui.add_space(10.0);
            paint_divider(ui, pal);
            ui.add_space(10.0);
            about_row(ui, pal, &mode_lbl, &mode_val, false, pal.on_surface_muted);
            ui.add_space(8.0);
            about_row(
                ui,
                pal,
                &drv_state_lbl,
                &drv_state_val,
                false,
                if drv_online {
                    pal.led_green
                } else {
                    pal.red_disconnect
                },
            );
            ui.add_space(8.0);
            about_row(ui, pal, &proto_lbl, &proto_val, false, pal.on_surface_muted);
        });

    ui.add_space(18.0);
    super::options_section_header(ui, pal, &diag_hdr, |_| {});

    let (_, _, has_crash) = log_counts();
    let entries = get_log_entries(errors_only);

    egui::Frame::new()
        .fill(pal.surface_elevated)
        .stroke(Stroke::new(1.0, pal.outline))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            if has_crash {
                egui::Frame::new()
                    .fill(pal.red_soft)
                    .stroke(Stroke::new(1.0, pal.red_border))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(crash_banner)
                                    .size(11.5)
                                    .color(pal.red_disconnect),
                            );
                        });
                    });
                ui.add_space(8.0);
            }

            // Filtros: Todo (N) | Errores y crashes (M)
            ui.horizontal(|ui| {
                let half_w = ((ui.available_width() - 8.0) * 0.5).max(110.0);
                if pill_filter_btn(ui, pal, half_w, &filter_all_lbl, !errors_only, false) {
                    core.lock().unwrap_or_else(|e| e.into_inner()).logs_errors_only = false;
                }
                ui.add_space(8.0);
                if pill_filter_btn(ui, pal, half_w, &filter_err_lbl, errors_only, true) {
                    core.lock().unwrap_or_else(|e| e.into_inner()).logs_errors_only = true;
                }
            });

            ui.add_space(8.0);

            // Visor monospace de actividad y crashes
            egui::Frame::new()
                .fill(pal.surface)
                .stroke(Stroke::new(1.0, pal.outline))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ScrollArea::vertical()
                        .id_salt(("about_logs_scroll", errors_only))
                        .max_height(175.0)
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if entries.is_empty() {
                                ui.label(
                                    RichText::new(&empty_lbl)
                                        .font(FontId::monospace(10.5))
                                        .color(pal.on_surface_muted),
                                );
                            } else {
                                for line in &entries {
                                    let is_err = is_error_line(line) || line.starts_with("    ");
                                    let col = if is_err {
                                        pal.red_disconnect
                                    } else {
                                        pal.on_surface_muted
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(line)
                                                .font(FontId::monospace(10.0))
                                                .color(col),
                                        )
                                        .wrap()
                                        .selectable(true),
                                    );
                                }
                            }
                        });
                });

            ui.add_space(8.0);

            // Barra de acciones: Copiar informe, Exportar .txt, Limpiar
            ui.horizontal(|ui| {
                let copy_fg = if copied_now {
                    pal.led_green
                } else {
                    pal.accent_on_soft
                };
                if diag_action_btn(
                    ui,
                    pal,
                    if copied_now { glyph::CHECK } else { glyph::CONTENT_COPY },
                    &copy_lbl,
                    copy_fg,
                    false,
                ) {
                    let report = build_diagnostic_report(
                        &live_snap,
                        &app_name,
                        &app_ver_raw,
                        &app_build_raw,
                        is_portable,
                        errors_only,
                    );
                    ui.ctx().copy_text(report);
                    let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                    g.copied_key =
                        Some(("about_logs".to_string(), Instant::now() + Duration::from_millis(1400)));
                }

                ui.add_space(6.0);
                if diag_action_btn(
                    ui,
                    pal,
                    glyph::OPEN_IN_NEW,
                    &export_lbl,
                    pal.accent_on_soft,
                    false,
                ) {
                    let report = build_diagnostic_report(
                        &live_snap,
                        &app_name,
                        &app_ver_raw,
                        &app_build_raw,
                        is_portable,
                        errors_only,
                    );
                    if let Ok(path) = export_report_to_file(&report, &product_slug) {
                        let fname = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("report.txt")
                            .to_string();
                        let _ = std::process::Command::new("notepad.exe").arg(&path).spawn();
                        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                        let msg = g.t_vars("about_logs_exported", &[("name", &fname)]);
                        g.logs_export_msg = Some((msg, Instant::now() + Duration::from_secs(4)));
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if diag_action_btn(
                        ui,
                        pal,
                        glyph::DELETE,
                        &clear_lbl,
                        pal.red_disconnect,
                        true,
                    ) {
                        clear_logs();
                    }
                });
            });

            if let Some(msg) = export_notice {
                ui.add_space(6.0);
                ui.label(RichText::new(msg).size(11.0).color(pal.led_green));
            }
        });
}

fn pill_filter_btn(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    w: f32,
    label: &str,
    active: bool,
    danger: bool,
) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    let (bg, border, fg) = if active && danger {
        (pal.red_soft, pal.red_border, pal.red_disconnect)
    } else if active {
        (pal.accent_soft, pal.accent_border, pal.accent_on_soft)
    } else if resp.hovered() {
        (pal.surface_card, pal.outline_variant, pal.on_surface)
    } else {
        (pal.surface, pal.outline, pal.on_surface_muted)
    };
    ui.painter().rect(
        r,
        CornerRadius::same(7),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    ui.painter().text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        label,
        if active {
            semibold(11.5)
        } else {
            FontId::proportional(11.5)
        },
        fg,
    );
    resp.clicked()
}

fn diag_action_btn(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    ic: char,
    label: &str,
    fg: Color32,
    danger: bool,
) -> bool {
    let font = semibold(11.0);
    let gal = ui.painter().layout_no_wrap(label.to_string(), font.clone(), fg);
    let icon_w = 13.0;
    let gap = 6.0;
    let pad_x = 12.0;
    let btn_w = icon_w + gap + gal.size().x + pad_x * 2.0;
    let (r, resp) = ui.allocate_exact_size(Vec2::new(btn_w, 28.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if resp.hovered() {
        if danger {
            pal.red_soft
        } else {
            pal.surface_card
        }
    } else {
        pal.surface
    };
    let border = if resp.hovered() && danger {
        pal.red_border
    } else if resp.hovered() {
        pal.accent_border
    } else {
        pal.outline
    };
    ui.painter().rect(
        r,
        CornerRadius::same(7),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let inner_w = icon_w + gap + gal.size().x;
    let start_x = r.center().x - inner_w * 0.5;
    paint_glyph(
        ui.painter(),
        Pos2::new(start_x + icon_w * 0.5, r.center().y),
        ic,
        icon_w,
        fg,
    );
    let dy = cap_center_offset_y(ui.painter(), &font);
    ui.painter().galley(
        Pos2::new(start_x + icon_w + gap, r.center().y - dy),
        gal,
        fg,
    );
    resp.clicked()
}
