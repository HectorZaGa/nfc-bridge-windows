use super::super::icons::cap_center_offset_y;
use super::super::state::SharedUiCore;
use super::super::theme::{hsv_to_rgb, parse_hex_rgb, rgb_to_hex, rgb_to_hsv, ThemePalette};
use super::super::widgets::{paint_status_badge, small_accent_btn, small_secondary_btn};
use egui::{
    Align, Color32, ColorImage, CornerRadius, FontId, Id, Layout, Margin, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2,
};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct ColorPickerTexCache {
    sv: Option<(i32, usize, usize, TextureHandle)>,
    hue: Option<(usize, usize, TextureHandle)>,
}

fn hue_to_rgb_unit(h_deg: f32) -> (f32, f32, f32) {
    let h = h_deg.rem_euclid(360.0);
    let x = 1.0 - ((h / 60.0) % 2.0 - 1.0).abs();
    if h < 60.0 {
        (1.0, x, 0.0)
    } else if h < 120.0 {
        (x, 1.0, 0.0)
    } else if h < 180.0 {
        (0.0, 1.0, x)
    } else if h < 240.0 {
        (0.0, x, 1.0)
    } else if h < 300.0 {
        (x, 0.0, 1.0)
    } else {
        (1.0, 0.0, x)
    }
}

fn rounded_rect_edge_alpha(px: f32, py: f32, w: f32, h: f32, radius: f32) -> u8 {
    let cx = px + 0.5 - w * 0.5;
    let cy = py + 0.5 - h * 0.5;
    let max_r = (w * 0.5 - 0.5).min(h * 0.5 - 0.5).max(0.0);
    let r = radius.clamp(0.0, max_r);
    let bx = (w * 0.5 - 0.5 - r).max(0.0);
    let by = (h * 0.5 - 0.5 - r).max(0.0);
    let qx = cx.abs() - bx;
    let qy = cy.abs() - by;
    let dist = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
    let cov = (0.5 - dist).clamp(0.0, 1.0);
    (cov * 255.0).round() as u8
}

pub(crate) fn build_sv_panel_image(
    h_deg: f32,
    out_w: usize,
    out_h: usize,
    radius_px: f32,
) -> ColorImage {
    let (hr, hg, hb) = hue_to_rgb_unit(h_deg);
    let wf = out_w as f32;
    let hf = out_h as f32;
    let mut rgba = vec![0u8; out_w * out_h * 4];
    for py in 0..out_h {
        let v = (1.0 - (py as f32 + 0.5) / hf).clamp(0.0, 1.0);
        for px in 0..out_w {
            let s = ((px as f32 + 0.5) / wf).clamp(0.0, 1.0);
            let r = (v * (1.0 - s * (1.0 - hr)) * 255.0).round().clamp(0.0, 255.0) as u8;
            let g = (v * (1.0 - s * (1.0 - hg)) * 255.0).round().clamp(0.0, 255.0) as u8;
            let b = (v * (1.0 - s * (1.0 - hb)) * 255.0).round().clamp(0.0, 255.0) as u8;
            let a = rounded_rect_edge_alpha(px as f32, py as f32, wf, hf, radius_px);
            let idx = (py * out_w + px) * 4;
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = a;
        }
    }
    ColorImage::from_rgba_unmultiplied([out_w, out_h], &rgba)
}

pub(crate) fn build_hue_bar_image(out_w: usize, out_h: usize, radius_px: f32) -> ColorImage {
    let wf = out_w as f32;
    let hf = out_h as f32;
    let mut rgba = vec![0u8; out_w * out_h * 4];
    for px in 0..out_w {
        let hue = ((px as f32 + 0.5) / wf).clamp(0.0, 1.0) * 360.0;
        let (hr, hg, hb) = hue_to_rgb_unit(hue);
        let r = (hr * 255.0).round().clamp(0.0, 255.0) as u8;
        let g = (hg * 255.0).round().clamp(0.0, 255.0) as u8;
        let b = (hb * 255.0).round().clamp(0.0, 255.0) as u8;
        for py in 0..out_h {
            let a = rounded_rect_edge_alpha(px as f32, py as f32, wf, hf, radius_px);
            let idx = (py * out_w + px) * 4;
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = a;
        }
    }
    ColorImage::from_rgba_unmultiplied([out_w, out_h], &rgba)
}

fn sv_panel_texture(ctx: &egui::Context, h_deg: f32, rect: Rect) -> TextureHandle {
    let ppp = ctx.pixels_per_point().max(1.0);
    let out_w = (rect.width() * ppp).round().clamp(32.0, 1024.0) as usize;
    let out_h = (rect.height() * ppp).round().clamp(16.0, 512.0) as usize;
    let h_key = (h_deg.rem_euclid(360.0) * 10.0).round() as i32;
    let cache_arc = ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Arc<Mutex<ColorPickerTexCache>>>(Id::unique(
            "nb_cp_tex_cache",
        ))
        .clone()
    });
    let mut cache = cache_arc.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((kh, kw, khh, ref tex)) = cache.sv {
        if kh == h_key && kw == out_w && khh == out_h {
            return tex.clone();
        }
    }
    let img = build_sv_panel_image(h_deg, out_w, out_h, 8.0 * ppp);
    let tex = ctx.load_texture("nb_cp_sv_panel", img, TextureOptions::LINEAR);
    cache.sv = Some((h_key, out_w, out_h, tex.clone()));
    tex
}

fn hue_bar_texture(ctx: &egui::Context, rect: Rect) -> TextureHandle {
    let ppp = ctx.pixels_per_point().max(1.0);
    let out_w = (rect.width() * ppp).round().clamp(32.0, 1024.0) as usize;
    let out_h = (rect.height() * ppp).round().clamp(8.0, 128.0) as usize;
    let cache_arc = ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Arc<Mutex<ColorPickerTexCache>>>(Id::unique(
            "nb_cp_tex_cache",
        ))
        .clone()
    });
    let mut cache = cache_arc.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((kw, khh, ref tex)) = cache.hue {
        if kw == out_w && khh == out_h {
            return tex.clone();
        }
    }
    let img = build_hue_bar_image(out_w, out_h, 7.0 * ppp);
    let tex = ctx.load_texture("nb_cp_hue_bar", img, TextureOptions::LINEAR);
    cache.hue = Some((out_w, out_h, tex.clone()));
    tex
}

fn render_centered_hex_input(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    hex_buf: &mut String,
) -> egui::Response {
    let (box_r, box_resp) = ui.allocate_exact_size(Vec2::new(82.0, 22.0), Sense::click());
    ui.painter().rect(
        box_r,
        CornerRadius::same(6),
        pal.surface,
        Stroke::new(1.0, pal.outline),
        StrokeKind::Inside,
    );
    let mono = FontId::monospace(11.5);
    let gal = ui
        .painter()
        .layout_no_wrap("#000000".to_string(), mono.clone(), pal.on_surface);
    let text_h = gal.size().y.ceil().clamp(12.0, 20.0);
    let cap_mid = cap_center_offset_y(ui.painter(), &mono);
    let y_center = box_r.center().y + (gal.size().y * 0.5 - cap_mid);
    let text_rect = Rect::from_center_size(
        Pos2::new(box_r.center().x, y_center),
        Vec2::new((box_r.width() - 16.0).max(20.0), text_h),
    );
    let mut inner_resp: Option<egui::Response> = None;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.set_clip_rect(box_r.shrink2(Vec2::new(7.0, 1.0)));
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let te = ui.add_sized(
                Vec2::new(text_rect.width(), text_h),
                egui::TextEdit::singleline(hex_buf)
                    .frame(egui::Frame::NONE)
                    .margin(Margin::ZERO)
                    .font(mono)
                    .text_color(pal.on_surface)
                    .clip_text(true),
            );
            if box_resp.clicked() {
                te.request_focus();
            }
            if te.has_focus() {
                ui.painter().rect_stroke(
                    box_r,
                    CornerRadius::same(6),
                    Stroke::new(1.0, pal.accent),
                    StrokeKind::Inside,
                );
            }
            inner_resp = Some(te);
        },
    );
    inner_resp.expect("centered hex TextEdit always rendered")
}

pub(crate) fn render_hsv_color_popover(
    core: &Arc<Mutex<SharedUiCore>>,
    ui: &mut egui::Ui,
    pal: &ThemePalette,
) {
    let (anchor, mut h, mut s, mut v, mut hex_buf, recents, cp_title, cp_reset, cp_good, cp_low, cp_recent, cp_cancel, cp_apply) = {
        let g = core.lock().unwrap_or_else(|e| e.into_inner());
        if !g.color_picker_open {
            return;
        }
        (
            g.color_picker_anchor,
            g.hsv_h,
            g.hsv_s,
            g.hsv_v,
            g.hsv_hex_buf.clone(),
            g.recent_accents.clone(),
            g.t("cp_title").to_string(),
            g.t("cp_reset").to_string(),
            g.t("cp_good_contrast").to_string(),
            g.t("cp_low_contrast").to_string(),
            g.t("cp_recent").to_string(),
            g.t("cp_cancel").to_string(),
            g.t("cp_apply").to_string(),
        )
    };

    let pos = Pos2::new(
        (anchor.x - 280.0).clamp(16.0, 354.0),
        (anchor.y + 8.0).clamp(52.0, 140.0),
    );
    egui::Area::new(Id::unique("nb_hsv_popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(pal.surface_card)
                .stroke(Stroke::new(1.0, pal.outline_variant))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(282.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(cp_title)
                                .size(13.5)
                                .strong()
                                .color(pal.on_surface),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .link(RichText::new(cp_reset).size(11.5).color(pal.accent))
                                .clicked()
                            {
                                h = 217.0;
                                s = 0.76;
                                v = 0.96;
                                let (r, gr, b) = hsv_to_rgb(h, s, v);
                                hex_buf = rgb_to_hex(r, gr, b);
                            }
                        });
                    });
                    ui.add_space(10.0);

                    let (sv_rect, sv_resp) =
                        ui.allocate_exact_size(Vec2::new(282.0, 108.0), Sense::click_and_drag());
                    let (hr, hg, hb) = hsv_to_rgb(h, 1.0, 1.0);
                    let pure_hue = Color32::from_rgb(hr, hg, hb);
                    let sv_tex = sv_panel_texture(ui.ctx(), h, sv_rect);
                    ui.painter().image(
                        sv_tex.id(),
                        sv_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    ui.painter().rect_stroke(
                        sv_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0, pal.outline),
                        StrokeKind::Inside,
                    );

                    if (sv_resp.clicked() || sv_resp.dragged())
                        && sv_resp.interact_pointer_pos().is_some()
                    {
                        let p = sv_resp.interact_pointer_pos().unwrap();
                        s = ((p.x - sv_rect.left()) / sv_rect.width()).clamp(0.0, 1.0);
                        v = 1.0 - ((p.y - sv_rect.top()) / sv_rect.height()).clamp(0.0, 1.0);
                        let (r, gr, b) = hsv_to_rgb(h, s, v);
                        hex_buf = rgb_to_hex(r, gr, b);
                    }
                    let thumb = Pos2::new(
                        sv_rect.left() + s * sv_rect.width(),
                        sv_rect.top() + (1.0 - v) * sv_rect.height(),
                    );
                    let (cr, cg, cb) = hsv_to_rgb(h, s, v);
                    ui.painter().circle(
                        thumb,
                        6.5,
                        Color32::from_rgb(cr, cg, cb),
                        Stroke::new(2.0, Color32::WHITE),
                    );

                    ui.add_space(10.0);

                    let (hue_rect, hue_resp) =
                        ui.allocate_exact_size(Vec2::new(282.0, 14.0), Sense::click_and_drag());
                    let hue_tex = hue_bar_texture(ui.ctx(), hue_rect);
                    ui.painter().image(
                        hue_tex.id(),
                        hue_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    ui.painter().rect_stroke(
                        hue_rect,
                        CornerRadius::same(7),
                        Stroke::new(1.0, pal.outline),
                        StrokeKind::Inside,
                    );

                    if (hue_resp.clicked() || hue_resp.dragged())
                        && hue_resp.interact_pointer_pos().is_some()
                    {
                        let p = hue_resp.interact_pointer_pos().unwrap();
                        h = (((p.x - hue_rect.left()) / hue_rect.width()).clamp(0.0, 1.0)) * 360.0;
                        let (r, gr, b) = hsv_to_rgb(h, s, v);
                        hex_buf = rgb_to_hex(r, gr, b);
                    }
                    let hthumb = Pos2::new(
                        hue_rect.left() + (h / 360.0) * hue_rect.width(),
                        hue_rect.center().y,
                    );
                    ui.painter().circle(
                        hthumb,
                        7.5,
                        pure_hue,
                        Stroke::new(2.0, Color32::WHITE),
                    );

                    ui.add_space(10.0);

                    let (cr, cg, cb) = hsv_to_rgb(h, s, v);
                    let lum = (0.299 * cr as f32 + 0.587 * cg as f32 + 0.114 * cb as f32) / 255.0;
                    egui::Frame::new()
                        .fill(pal.surface_elevated)
                        .stroke(Stroke::new(1.0, pal.outline))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (pr, _) =
                                    ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                                ui.painter().circle_filled(
                                    pr.center(),
                                    13.0,
                                    Color32::from_rgb(cr, cg, cb),
                                );
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    let hex_resp = render_centered_hex_input(ui, pal, &mut hex_buf);
                                    if hex_resp.changed()
                                        && hex_buf.trim().trim_start_matches('#').len() == 6
                                    {
                                        let (nr, ng, nb) = parse_hex_rgb(&hex_buf);
                                        let (nh, ns, nv) = rgb_to_hsv(nr, ng, nb);
                                        h = nh;
                                        s = ns;
                                        v = nv;
                                    }
                                    ui.label(
                                        RichText::new(format!("RGB({}, {}, {})", cr, cg, cb))
                                            .monospace()
                                            .size(10.0)
                                            .color(pal.on_surface_muted),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let good = (0.28..=0.85).contains(&lum);
                                    paint_status_badge(
                                        ui,
                                        if good { &cp_good } else { &cp_low },
                                        good,
                                        pal,
                                    );
                                });
                            });
                        });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(cp_recent)
                                .size(11.0)
                                .color(pal.on_surface_muted),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            for rhex in recents.iter().rev() {
                                let (rr, rg, rb) = parse_hex_rgb(rhex);
                                let (r_rect, r_resp) =
                                    ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                ui.painter().circle(
                                    r_rect.center(),
                                    9.0,
                                    Color32::from_rgb(rr, rg, rb),
                                    Stroke::new(1.0, Color32::from_white_alpha(64)),
                                );
                                if r_resp.clicked() {
                                    let (nh, ns, nv) = rgb_to_hsv(rr, rg, rb);
                                    h = nh;
                                    s = ns;
                                    v = nv;
                                    hex_buf = rhex.clone();
                                }
                                ui.add_space(4.0);
                            }
                        });
                    });

                    ui.add_space(10.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if small_accent_btn(ui, pal, &cp_apply, 96.0, 28.0) {
                            let (ar, ag, ab) = hsv_to_rgb(h, s, v);
                            let final_hex = rgb_to_hex(ar, ag, ab);
                            let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
                            g.recent_accents
                                .retain(|x| !x.eq_ignore_ascii_case(&final_hex));
                            g.recent_accents.insert(0, final_hex.clone());
                            g.recent_accents.truncate(5);
                            g.live.ui_settings.use_windows_accent = false;
                            g.live.ui_settings.custom_accent_hex = final_hex;
                            g.color_picker_open = false;
                            g.persist_ui_settings();
                            super::super::repaint_active_from_guard(ui.ctx(), &g);
                            return;
                        }
                        ui.add_space(6.0);
                        if small_secondary_btn(ui, pal, &cp_cancel, 78.0, 28.0) {
                            core.lock().unwrap_or_else(|e| e.into_inner()).color_picker_open = false;
                        }
                    });
                });
        });

    let mut g = core.lock().unwrap_or_else(|e| e.into_inner());
    if g.color_picker_open {
        g.hsv_h = h;
        g.hsv_s = s;
        g.hsv_v = v;
        g.hsv_hex_buf = hex_buf;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sv_and_hue_images_clip_corners_and_avoid_diagonal_seam() {
        let sv = build_sv_panel_image(217.0, 282, 108, 8.0);
        // Esquinas exteriores transparentes (no sobresalen del borde redondeado)
        assert_eq!(sv.pixels[0].a(), 0);
        assert_eq!(sv.pixels[281].a(), 0);
        assert_eq!(sv.pixels[107 * 282].a(), 0);
        assert_eq!(sv.pixels[107 * 282 + 281].a(), 0);
        // Centro de saturación-brillo en azul debe conservar tono azulado y no gris puro (r == g == b)
        let mid = sv.pixels[54 * 282 + 141];
        assert_eq!(mid.a(), 255);
        assert!(mid.b() > mid.r() + 40, "mid pixel {:?} debe conservar componente azul suave", mid);

        let hue = build_hue_bar_image(282, 14, 7.0);
        assert_eq!(hue.pixels[0].a(), 0);
        assert_eq!(hue.pixels[281].a(), 0);
        assert_eq!(hue.pixels[13 * 282].a(), 0);
        assert_eq!(hue.pixels[13 * 282 + 281].a(), 0);
        let center_green = hue.pixels[7 * 282 + 94];
        assert_eq!(center_green.a(), 255);
        assert!(center_green.g() > 220);
    }
}
