//! Shell lateral colapsable de NFC Bridge Tools, cascarones de pestañas y panel
//! de estado cuando Sync está desactivado en Windows.

use std::sync::{Arc, Mutex};

use egui::{
    Align, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, Sense, Stroke, Vec2,
};

use super::super::icons::{
    cap_center_offset_y, glyph, paint_glyph, paint_sync_icon, paint_task_alt_icon,
    paint_wrench_icon, semibold,
};
use super::super::state::{SharedUiCore, ToolsTab};
use super::super::theme::ThemePalette;

const SIDEBAR_COLLAPSED_W: f32 = 52.0;
const SIDEBAR_EXPANDED_W: f32 = 196.0;

#[derive(Clone, Copy)]
struct ToolsNavItem {
    tab: ToolsTab,
    label_key: &'static str,
}

const TOOLS_NAV_ITEMS: [ToolsNavItem; 5] = [
    ToolsNavItem {
        tab: ToolsTab::Read,
        label_key: "tools_nav_read",
    },
    ToolsNavItem {
        tab: ToolsTab::Write,
        label_key: "tools_nav_write",
    },
    ToolsNavItem {
        tab: ToolsTab::Other,
        label_key: "tools_nav_other",
    },
    ToolsNavItem {
        tab: ToolsTab::Tasks,
        label_key: "tools_nav_tasks",
    },
    ToolsNavItem {
        tab: ToolsTab::Sync,
        label_key: "tools_nav_sync",
    },
];

fn paint_tools_tab_icon(
    painter: &egui::Painter,
    tab: ToolsTab,
    center: Pos2,
    size: f32,
    color: Color32,
    cutout_bg: Color32,
) {
    match tab {
        ToolsTab::Read => paint_glyph(painter, center, glyph::NFC, size, color),
        ToolsTab::Write => paint_glyph(painter, center, glyph::EDIT, size, color),
        ToolsTab::Other => paint_wrench_icon(painter, center, size, color),
        ToolsTab::Tasks => paint_task_alt_icon(painter, center, size, color),
        ToolsTab::Sync => paint_sync_icon(painter, center, size, color, false, cutout_bg),
    }
}

/// Dibuja una sombra proyectada suave hacia la derecha cuando el sidebar se despliega sobre
/// el contenido principal. Con `t_anim == 0.0` no pinta sombra para mantener un borde plano.
fn paint_projected_right_shadow(
    painter: &egui::Painter,
    sb_rect: Rect,
    body_rect: Rect,
    t_anim: f32,
    is_dark: bool,
) {
    if t_anim <= 0.01 {
        return;
    }
    let layers = 7usize;
    let max_spread = 18.0 * t_anim;
    let base_alpha = if is_dark { 62.0 } else { 36.0 } * t_anim;
    let x0 = sb_rect.right();
    let max_x = body_rect.right();

    for i in 0..layers {
        let frac = (i as f32 + 1.0) / layers as f32;
        let w = (max_spread * frac).min((max_x - x0).max(0.0));
        if w <= 0.5 {
            continue;
        }
        let alpha = (base_alpha * (1.0 - frac).powi(2)).round().clamp(0.0, 255.0) as u8;
        if alpha == 0 {
            continue;
        }
        let r = Rect::from_min_max(
            Pos2::new(x0, body_rect.top()),
            Pos2::new(x0 + w, body_rect.bottom()),
        );
        painter.rect_filled(
            r,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(0, 0, 0, alpha),
        );
    }
}

/// Renderiza la barra lateral de NFC Bridge Tools como overlay sobre `body_rect` sin empujar ni
/// comprimir el contenido principal. Al elegir cualquier sección, contrae la barra suavemente.
pub(crate) fn render_tools_sidebar_overlay(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &egui::Ui,
    pal: &ThemePalette,
    body_rect: Rect,
) {
    let ctx = ui.ctx().clone();
    let (
        expanded,
        active_tab,
        sync_enabled,
        is_connected,
        is_paused,
        labels,
        toggle_tip,
    ) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let lbls = TOOLS_NAV_ITEMS.map(|item| g.t(item.label_key).to_string());
        (
            g.tools_sidebar_expanded,
            g.tools_tab,
            g.live.ui_settings.tools_sync_enabled,
            g.live.connected,
            g.live.paused,
            lbls,
            if g.tools_sidebar_expanded {
                g.t("opts_sidebar_collapse").to_string()
            } else {
                g.t("opts_sidebar_expand").to_string()
            },
        )
    };

    let t_anim = ctx.animate_bool_with_time(Id::unique("nb_tools_sb_anim"), expanded, 0.16);
    let sb_w = SIDEBAR_COLLAPSED_W + (SIDEBAR_EXPANDED_W - SIDEBAR_COLLAPSED_W) * t_anim;
    let label_alpha = ((t_anim - 0.22) / 0.78).clamp(0.0, 1.0);

    let sb_rect = Rect::from_min_max(
        body_rect.min,
        Pos2::new((body_rect.left() + sb_w).min(body_rect.right()), body_rect.bottom()),
    );

    // Contraer automáticamente al hacer clic fuera del sidebar cuando está desplegado.
    if expanded && t_anim > 0.08 {
        let clicked_outside = ctx.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| body_rect.contains(p) && !sb_rect.contains(p))
        });
        if clicked_outside {
            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
            g.tools_sidebar_expanded = false;
        }
    }

    egui::Area::new(Id::unique("nb_tools_sidebar_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(sb_rect.min)
        .constrain(false)
        .show(&ctx, |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(body_rect));

            // Sombra proyectada a la derecha cuando está expandido
            paint_projected_right_shadow(ui.painter(), sb_rect, body_rect, t_anim, pal.is_dark);

            // Fondo del sidebar (`pal.surface` en reposo como Opciones para distinguirse del titlebar;
            // al expandirse sobre el contenido adopta `pal.surface_card` gradualmente) + separador derecho
            let sb_bg = Color32::from_rgb(
                egui::lerp(f32::from(pal.surface.r())..=f32::from(pal.surface_card.r()), t_anim).round() as u8,
                egui::lerp(f32::from(pal.surface.g())..=f32::from(pal.surface_card.g()), t_anim).round() as u8,
                egui::lerp(f32::from(pal.surface.b())..=f32::from(pal.surface_card.b()), t_anim).round() as u8,
            );
            ui.painter()
                .rect_filled(sb_rect, CornerRadius::ZERO, sb_bg);
            ui.painter().line_segment(
                [
                    Pos2::new(sb_rect.right() - 0.5, sb_rect.top()),
                    Pos2::new(sb_rect.right() - 0.5, sb_rect.bottom()),
                ],
                Stroke::new(1.0, pal.outline),
            );

            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(sb_rect)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.set_clip_rect(ui.clip_rect().intersect(sb_rect));
                    ui.add_space(10.0);

                    // Botón de colapsar / expandir (mismo estilo que Options)
                    let toggle_pos = Pos2::new(sb_rect.left() + 8.0, ui.cursor().top());
                    let toggle_rect = Rect::from_min_size(toggle_pos, Vec2::new(36.0, 32.0));
                    let toggle_resp = ui.interact(
                        toggle_rect,
                        Id::unique("nb_tools_sb_toggle"),
                        Sense::click(),
                    );
                    if toggle_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let t_bg = if toggle_resp.is_pointer_button_down_on() {
                        pal.surface_elevated
                    } else if toggle_resp.hovered() {
                        pal.surface
                    } else {
                        Color32::TRANSPARENT
                    };
                    if t_bg != Color32::TRANSPARENT {
                        ui.painter()
                            .rect_filled(toggle_rect, CornerRadius::same(6), t_bg);
                    }
                    paint_glyph(
                        ui.painter(),
                        toggle_rect.center(),
                        if expanded {
                            glyph::DOCK_TO_LEFT
                        } else {
                            glyph::CHEVRON_RIGHT
                        },
                        16.5,
                        if toggle_resp.hovered() {
                            pal.on_surface
                        } else {
                            pal.on_surface_muted
                        },
                    );
                    if toggle_resp.clicked() {
                        let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                        g.tools_sidebar_expanded = !g.tools_sidebar_expanded;
                    }
                    toggle_resp.on_hover_text(&toggle_tip);

                    ui.advance_cursor_after_rect(Rect::from_min_size(
                        Pos2::new(sb_rect.left(), toggle_rect.top()),
                        Vec2::new(sb_w, toggle_rect.height()),
                    ));
                    ui.add_space(8.0);

                    // Pestañas principales: Leer, Escribir, Otros, Tareas, Sync
                    let btn_w = (sb_w - 16.0).max(36.0);
                    for (idx, item) in TOOLS_NAV_ITEMS.iter().enumerate() {
                        let is_selected = active_tab == item.tab;
                        let item_pos = Pos2::new(sb_rect.left() + 8.0, ui.cursor().top());
                        let btn_rect = Rect::from_min_size(item_pos, Vec2::new(btn_w, 36.0));
                        let resp = ui.interact(
                            btn_rect,
                            Id::unique(("nb_tools_nav", idx)),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }

                        let fill = if is_selected {
                            pal.accent_soft
                        } else if resp.hovered() {
                            pal.surface_elevated
                        } else {
                            Color32::TRANSPARENT
                        };
                        let border = if is_selected {
                            Stroke::new(1.0, pal.accent_border)
                        } else {
                            Stroke::NONE
                        };
                        ui.painter()
                            .rect(btn_rect, CornerRadius::same(7), fill, border, egui::StrokeKind::Inside);

                        let fg = if is_selected {
                            pal.accent_on_soft
                        } else if resp.hovered() {
                            pal.on_surface
                        } else {
                            pal.on_surface_muted
                        };

                        let icon_center = Pos2::new(btn_rect.left() + 18.0, btn_rect.center().y);
                        let cutout_bg = if fill == Color32::TRANSPARENT {
                            sb_bg
                        } else {
                            fill
                        };
                        paint_tools_tab_icon(
                            ui.painter(),
                            item.tab,
                            icon_center,
                            16.5,
                            fg,
                            cutout_bg,
                        );

                        // Indicador sutil en el icono de Sync cuando el modo Sync está activo
                        if item.tab == ToolsTab::Sync && sync_enabled {
                            let dot_col = if is_paused {
                                pal.amber_pause
                            } else if is_connected {
                                pal.led_green
                            } else {
                                pal.accent
                            };
                            let dot_c = Pos2::new(icon_center.x + 7.5, icon_center.y - 7.5);
                            ui.painter().circle_filled(dot_c, 3.3, sb_bg);
                            ui.painter().circle_filled(dot_c, 2.3, dot_col);
                        }

                        if label_alpha > 0.02 {
                            let a = (label_alpha * 255.0).round() as u8;
                            let txt_col = Color32::from_rgba_unmultiplied(
                                fg.r(),
                                fg.g(),
                                fg.b(),
                                a,
                            );
                            let font = if is_selected {
                                semibold(12.5)
                            } else {
                                FontId::proportional(12.5)
                            };
                            let cap_y = cap_center_offset_y(ui.painter(), &font);
                            ui.painter().text(
                                Pos2::new(btn_rect.left() + 38.0, btn_rect.center().y - cap_y),
                                egui::Align2::LEFT_TOP,
                                &labels[idx],
                                font,
                                txt_col,
                            );
                        }

                        if resp.clicked() {
                            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                            g.tools_tab = item.tab;
                            g.tools_sidebar_expanded = false;
                        }
                        if !expanded {
                            resp.on_hover_text(&labels[idx]);
                        }

                        ui.advance_cursor_after_rect(Rect::from_min_size(
                            Pos2::new(sb_rect.left(), btn_rect.top()),
                            Vec2::new(sb_w, btn_rect.height()),
                        ));
                        ui.add_space(4.0);
                    }
                },
            );
        });
}

/// Panel derecho mostrado dentro de la pestaña Sync de NFC Bridge Tools cuando el modo Sync
/// está desactivado (equivalente a `ToolsSyncDisabledScreen` de Android Tools).
pub(crate) fn render_tools_sync_disabled_panel(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
) {
    let (title, desc, btn_label) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        (
            g.t("tools_sync_disabled_title").to_string(),
            g.t("tools_sync_disabled_desc").to_string(),
            g.t("tools_sync_enable_btn").to_string(),
        )
    };

    let avail = ui.available_size();
    let max_text_w = (avail.x - 24.0).clamp(180.0, 268.0);

    ui.allocate_ui_with_layout(
        avail,
        Layout::top_down(Align::Center),
        |ui| {
            // Centrado vertical equilibrado dentro del panel derecho
            let content_est_h = 216.0;
            let top_pad = ((avail.y - content_est_h) * 0.46).max(18.0);
            ui.add_space(top_pad);

            // Hero circular con icono SyncDisabled
            let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
            ui.painter().circle(
                badge_rect.center(),
                27.5,
                pal.surface_elevated,
                Stroke::new(1.0, pal.outline),
            );
            paint_sync_icon(
                ui.painter(),
                badge_rect.center(),
                26.0,
                pal.on_surface_muted,
                true,
                pal.surface_elevated,
            );

            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(title)
                    .font(semibold(15.5))
                    .color(pal.on_surface),
            );

            ui.add_space(8.0);
            ui.allocate_ui_with_layout(
                Vec2::new(max_text_w, 0.0),
                Layout::top_down(Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(desc)
                                .size(12.2)
                                .color(pal.on_surface_muted),
                        )
                        .wrap(),
                    );
                },
            );

            ui.add_space(20.0);

            // Botón principal de activación con ícono Sync + etiqueta
            let btn_font = semibold(12.8);
            let txt_gal = ui.painter().layout_no_wrap(
                btn_label.clone(),
                btn_font.clone(),
                pal.on_accent,
            );
            let btn_w = (txt_gal.size().x + 54.0).clamp(144.0, avail.x - 16.0);
            let (btn_rect, btn_resp) =
                ui.allocate_exact_size(Vec2::new(btn_w, 36.0), Sense::click());
            if btn_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }

            let fill = if btn_resp.is_pointer_button_down_on() {
                Color32::from_rgb(
                    pal.accent.r().saturating_sub(24),
                    pal.accent.g().saturating_sub(24),
                    pal.accent.b().saturating_sub(24),
                )
            } else if btn_resp.hovered() {
                Color32::from_rgb(
                    pal.accent.r().saturating_add(14),
                    pal.accent.g().saturating_add(14),
                    pal.accent.b().saturating_add(14),
                )
            } else {
                pal.accent
            };
            ui.painter()
                .rect_filled(btn_rect, CornerRadius::same(8), fill);

            let icon_w = 15.0;
            let gap = 7.0;
            let total_w = icon_w + gap + txt_gal.size().x;
            let start_x = btn_rect.center().x - total_w * 0.5;
            let icon_c = Pos2::new(start_x + icon_w * 0.5, btn_rect.center().y);
            paint_sync_icon(ui.painter(), icon_c, icon_w, pal.on_accent, false, fill);

            let cap_y = cap_center_offset_y(ui.painter(), &btn_font);
            ui.painter().galley(
                Pos2::new(start_x + icon_w + gap, btn_rect.center().y - cap_y),
                txt_gal,
                pal.on_accent,
            );

            if btn_resp.clicked() {
                let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                g.set_tools_sync_enabled(true);
            }
        },
    );
}

/// Cascarón visual base para las pestañas aún no implementadas (`Leer`, `Escribir`, `Otros`,
/// `Tareas`) de NFC Bridge Tools.
pub(crate) fn render_tools_placeholder_panel(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    tab: ToolsTab,
) {
    let (badge, title, desc) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        let (tk, dk) = match tab {
            ToolsTab::Read => ("tools_shell_read_title", "tools_shell_read_desc"),
            ToolsTab::Write => ("tools_shell_write_title", "tools_shell_write_desc"),
            ToolsTab::Other => ("tools_shell_other_title", "tools_shell_other_desc"),
            ToolsTab::Tasks => ("tools_shell_tasks_title", "tools_shell_tasks_desc"),
            ToolsTab::Sync => ("tools_nav_sync", "tools_sync_disabled_desc"),
        };
        (
            g.t("tools_shell_badge").to_string(),
            g.t(tk).to_string(),
            g.t(dk).to_string(),
        )
    };

    let avail = ui.available_size();
    egui::Frame::new()
        .fill(pal.surface_card)
        .stroke(Stroke::new(1.0, pal.outline))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            let inner_w = (avail.x - 50.0).max(200.0);
            let inner_h = (avail.y - 50.0).max(200.0);
            ui.set_min_size(Vec2::new(inner_w, inner_h));

            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, inner_h),
                Layout::top_down(Align::Center),
                |ui| {
                    let top_pad = ((inner_h - 196.0) * 0.45).max(16.0);
                    ui.add_space(top_pad);

                    // Badge superior sutil
                    let badge_font = semibold(10.5);
                    let badge_gal = ui.painter().layout_no_wrap(
                        badge,
                        badge_font.clone(),
                        pal.accent_on_soft,
                    );
                    let badge_w = badge_gal.size().x + 20.0;
                    let (badge_rect, _) =
                        ui.allocate_exact_size(Vec2::new(badge_w, 22.0), Sense::hover());
                    ui.painter().rect(
                        badge_rect,
                        CornerRadius::same(11),
                        pal.accent_soft,
                        Stroke::new(1.0, pal.accent_border),
                        egui::StrokeKind::Inside,
                    );
                    let b_cap = cap_center_offset_y(ui.painter(), &badge_font);
                    ui.painter().galley(
                        Pos2::new(
                            badge_rect.center().x - badge_gal.size().x * 0.5,
                            badge_rect.center().y - b_cap,
                        ),
                        badge_gal,
                        pal.accent_on_soft,
                    );

                    ui.add_space(16.0);
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(60.0), Sense::hover());
                    ui.painter().circle(
                        icon_rect.center(),
                        29.5,
                        pal.accent_soft,
                        Stroke::new(1.0, pal.accent_border),
                    );
                    paint_tools_tab_icon(
                        ui.painter(),
                        tab,
                        icon_rect.center(),
                        26.0,
                        pal.accent_on_soft,
                        pal.accent_soft,
                    );

                    ui.add_space(16.0);
                    ui.label(
                        egui::RichText::new(title)
                            .font(semibold(17.0))
                            .color(pal.on_surface),
                    );

                    ui.add_space(8.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new((inner_w - 40.0).min(420.0), 0.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(desc)
                                        .size(12.8)
                                        .color(pal.on_surface_muted),
                                )
                                .wrap(),
                            );
                        },
                    );
                },
            );
        });
}
