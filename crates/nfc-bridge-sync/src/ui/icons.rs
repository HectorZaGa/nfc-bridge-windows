//! Iconos vectoriales y fuente Material Symbols Outlined incrustada (13 KB offline)
//! para la interfaz nativa `egui` de NFC Bridge Sync y Tools Desktop.

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::sync::Arc;

pub mod glyph {
    pub const ARROW_BACK: char = '\u{e5c4}';
    pub const BLUETOOTH: char = '\u{e1a7}';
    pub const BLUETOOTH_DISABLED: char = '\u{e1a9}';
    pub const CABLE: char = '\u{efe6}';
    pub const CHECK: char = '\u{e5ca}';
    pub const CHEVRON_RIGHT: char = '\u{e5cc}';
    pub const CLOSE: char = '\u{e5cd}';
    pub const COLORIZE: char = '\u{e3b8}';
    pub const CONTENT_COPY: char = '\u{e14d}';
    pub const CONTRAST: char = '\u{eb37}';
    pub const DARK_MODE: char = '\u{e51c}';
    pub const DELETE: char = '\u{e92e}';
    pub const DOCK_TO_LEFT: char = '\u{f7e5}';
    pub const EDIT: char = '\u{f097}';
    pub const INFO: char = '\u{e88e}';
    pub const LAN: char = '\u{eb2f}';
    pub const LIGHT_MODE: char = '\u{e518}';
    pub const LINK: char = '\u{e250}';
    pub const LINK_OFF: char = '\u{e16f}';
    pub const NFC: char = '\u{e1bb}';
    pub const OPEN_IN_NEW: char = '\u{e89e}';
    pub const PALETTE: char = '\u{e40a}';
    pub const PAUSE: char = '\u{e034}';
    pub const PHONELINK_OFF: char = '\u{f7a5}';
    pub const PLAY_ARROW: char = '\u{e037}';
    pub const POWER_SETTINGS_NEW: char = '\u{f8c7}';
    pub const QR_CODE: char = '\u{ef6b}';
    pub const REFRESH: char = '\u{e5d5}';
    pub const REMOVE: char = '\u{e15b}';
    pub const SETTINGS: char = '\u{e8b8}';
    pub const SMARTPHONE: char = '\u{e7ba}';
    pub const SWAP_HORIZ: char = '\u{e8d4}';
    pub const SYSTEM_UPDATE_ALT: char = '\u{e8d7}';
    pub const TUNE: char = '\u{e429}';
    pub const USB: char = '\u{e1e0}';
    pub const USB_OFF: char = '\u{e4fa}';
    pub const WARNING: char = '\u{f083}';
    pub const WIFI: char = '\u{e63e}';
    pub const WIFI_OFF: char = '\u{e648}';
    pub const WIFI_TETHERING: char = '\u{e1e2}';
}

static MATERIAL_SYMBOLS_TTF: &[u8] = include_bytes!("../../assets/material-symbols.ttf");

pub fn icon_family() -> FontFamily {
    FontFamily::Name("icons".into())
}

pub fn semibold_family() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, semibold_family())
}

pub fn icon_rich(ch: char, size: f32, color: Color32) -> RichText {
    let mut s = String::with_capacity(4);
    s.push(ch);
    RichText::new(s)
        .font(FontId::new(size, icon_family()))
        .color(color)
}

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "material_symbols".to_owned(),
        Arc::new(FontData::from_static(MATERIAL_SYMBOLS_TTF)),
    );

    if let Some(segoe_bytes) = load_windows_font(&["segoeui.ttf", "SegUIVar.ttf"]) {
        fonts.font_data.insert(
            "segoe_ui".to_owned(),
            Arc::new(FontData::from_owned(segoe_bytes)),
        );
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "segoe_ui".to_owned());
        }
    }

    if let Some(sb_bytes) = load_windows_font(&["seguisb.ttf", "segoeuib.ttf", "segoeui.ttf"]) {
        fonts.font_data.insert(
            "segoe_ui_sb".to_owned(),
            Arc::new(FontData::from_owned(sb_bytes)),
        );
        fonts.families.insert(
            semibold_family(),
            vec!["segoe_ui_sb".to_owned(), "material_symbols".to_owned()],
        );
    } else {
        fonts.families.insert(
            semibold_family(),
            vec!["material_symbols".to_owned()],
        );
    }

    if let Some(mono_bytes) = load_windows_font(&["CascadiaMono.ttf", "consola.ttf"]) {
        fonts.font_data.insert(
            "win_mono".to_owned(),
            Arc::new(FontData::from_owned(mono_bytes)),
        );
        if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
            list.insert(0, "win_mono".to_owned());
        }
    }

    fonts
        .families
        .insert(icon_family(), vec!["material_symbols".to_owned()]);

    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.push("material_symbols".to_owned());
    }

    ctx.set_fonts(fonts);
}

fn load_windows_font(candidates: &[&str]) -> Option<Vec<u8>> {
    let win_dir = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    let fonts_dir = win_dir.join("Fonts");
    for name in candidates {
        let path = fonts_dir.join(name);
        if let Ok(bytes) = std::fs::read(&path) {
            if !bytes.is_empty() {
                return Some(bytes);
            }
        }
    }
    None
}

pub fn paint_glyph(painter: &egui::Painter, center: Pos2, ch: char, size: f32, color: Color32) {
    let mut s = String::with_capacity(4);
    s.push(ch);
    let gal = painter.layout_no_wrap(s, FontId::new(size, icon_family()), color);
    let b = gal.mesh_bounds;
    let cx = if b.is_finite() { b.center().x } else { gal.size().x * 0.5 };
    let cy = if b.is_finite() { b.center().y } else { gal.size().y * 0.5 };
    painter.galley(Pos2::new(center.x - cx, center.y - cy), gal, color);
}

pub fn paint_edit_off_glyph(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
    cutout_bg: Color32,
) {
    paint_glyph(painter, center, glyph::EDIT, size, color);
    let r = size * 0.34;
    let p0 = Pos2::new(center.x - r, center.y - r);
    let p1 = Pos2::new(center.x + r, center.y + r);
    let off = Vec2::new(1.1, -1.1);
    painter.line_segment(
        [p0 + off, p1 + off],
        Stroke::new((size * 0.18).max(2.6), cutout_bg),
    );
    painter.line_segment(
        [p0, p1],
        Stroke::new((size * 0.095).max(1.45), color),
    );
}

pub fn font_cap_bounds_y(painter: &egui::Painter, font: &FontId) -> (f32, f32) {
    let h_gal = painter.layout_no_wrap("H".to_string(), font.clone(), Color32::WHITE);
    let b = h_gal.mesh_bounds;
    if b.is_finite() && b.height() > 0.5 {
        (b.min.y, b.max.y)
    } else {
        (0.0, h_gal.size().y)
    }
}

pub fn cap_center_offset_y(painter: &egui::Painter, font: &FontId) -> f32 {
    let (top, bot) = font_cap_bounds_y(painter, font);
    (top + bot) * 0.5
}

#[allow(clippy::too_many_arguments)]
pub fn paint_two_line_centered(
    painter: &egui::Painter,
    x: f32,
    center_y: f32,
    title: &str,
    title_font: FontId,
    title_col: Color32,
    desc: &str,
    desc_font: FontId,
    desc_col: Color32,
    cap_gap: f32,
) {
    let (t_cap_top, t_cap_bot) = font_cap_bounds_y(painter, &title_font);
    let (d_cap_top, d_cap_bot) = font_cap_bounds_y(painter, &desc_font);
    let t_gal = painter.layout_no_wrap(title.to_string(), title_font, title_col);
    let d_gal = painter.layout_no_wrap(desc.to_string(), desc_font, desc_col);

    let title_cap_h = (t_cap_bot - t_cap_top).max(1.0);
    let desc_cap_h = (d_cap_bot - d_cap_top).max(1.0);
    let total_ink_h = title_cap_h + cap_gap + desc_cap_h;
    let ink_top = center_y - total_ink_h * 0.5;
    let title_y = ink_top - t_cap_top;
    let desc_y = ink_top + title_cap_h + cap_gap - d_cap_top;

    painter.galley(Pos2::new(x, title_y), t_gal, title_col);
    painter.galley(Pos2::new(x, desc_y), d_gal, desc_col);
}

pub fn paint_chevron_y(painter: &egui::Painter, center: Pos2, up: bool, size: f32, color: Color32) {
    let dx = size * 0.25;
    let dy = size * 0.14 * if up { -1.0 } else { 1.0 };
    let stroke = Stroke::new((size * 0.105).max(1.4), color);
    painter.line_segment(
        [
            Pos2::new(center.x - dx, center.y - dy),
            Pos2::new(center.x, center.y + dy),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y + dy),
            Pos2::new(center.x + dx, center.y - dy),
        ],
        stroke,
    );
}

pub fn paint_refresh_spin(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    angle: f32,
    color: Color32,
) {
    let segs = 20usize;
    let start_a = angle + std::f32::consts::FRAC_PI_4;
    let sweep = std::f32::consts::PI * 1.50;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let a = start_a + sweep * (i as f32 / segs as f32);
        pts.push(Pos2::new(
            center.x + a.cos() * radius,
            center.y + a.sin() * radius,
        ));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(1.45, color)));

    let tip_a = start_a + sweep;
    let norm = Vec2::new(tip_a.cos(), tip_a.sin());
    let dir = Vec2::new(-tip_a.sin(), tip_a.cos());
    let tip = center + norm * radius + dir * 2.0;
    let base = center + norm * radius - dir * 1.3;
    let p1 = base - norm * 2.35;
    let p2 = base + norm * 2.35;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, p1, p2],
        color,
        Stroke::NONE,
    ));
}

use super::brand_svg::{paint_brand_icon, BrandIcon};

pub fn paint_device_os_icon(painter: &egui::Painter, rect: Rect, os: &str, color: Color32) {
    let icon = match os.trim().to_ascii_lowercase().as_str() {
        "ios" | "macos" | "mac" | "apple" | "ipados" | "darwin" => BrandIcon::Apple,
        "windows" | "win" | "win32" => BrandIcon::Windows,
        _ => BrandIcon::Android,
    };
    paint_brand_icon(painter, rect, icon, color);
}

pub fn paint_update_down_badge(
    painter: &egui::Painter,
    btn_rect: Rect,
    bg: Color32,
    accent: Color32,
) {
    let badge_center = Pos2::new(btn_rect.right() - 7.5, btn_rect.bottom() - 7.5);
    painter.circle_filled(badge_center, 6.2, bg);
    painter.circle_stroke(badge_center, 6.2, Stroke::new(1.0, bg));
    painter.line_segment(
        [
            Pos2::new(badge_center.x, badge_center.y - 3.2),
            Pos2::new(badge_center.x, badge_center.y + 2.8),
        ],
        Stroke::new(1.7, accent),
    );
    painter.line_segment(
        [
            Pos2::new(badge_center.x - 2.4, badge_center.y + 0.6),
            Pos2::new(badge_center.x, badge_center.y + 3.1),
        ],
        Stroke::new(1.7, accent),
    );
    painter.line_segment(
        [
            Pos2::new(badge_center.x + 2.4, badge_center.y + 0.6),
            Pos2::new(badge_center.x, badge_center.y + 3.1),
        ],
        Stroke::new(1.7, accent),
    );
}

fn paint_arc_poly(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_rad: f32,
    sweep_rad: f32,
    stroke: Stroke,
) {
    let steps = 14usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = start_rad + sweep_rad * (i as f32 / steps as f32);
        pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    painter.add(egui::Shape::line(pts, stroke));
}

/// Dibuja el ícono vectorial de Sync (dos flechas circulares opuestas), con barra diagonal
/// de corte cuando `disabled` es `true`.
pub fn paint_sync_icon(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
    disabled: bool,
    cutout_bg: Color32,
) {
    let r = size * 0.34;
    let sw = (size * 0.105).max(1.5);
    let stroke = Stroke::new(sw, color);
    let pi = std::f32::consts::PI;

    // Arco superior (izquierda -> derecha arriba) + punta derecha
    paint_arc_poly(painter, center, r, -pi * 0.82, pi * 0.68, stroke);
    let top_tip_a = -pi * 0.14;
    let top_p = Pos2::new(center.x + top_tip_a.cos() * r, center.y + top_tip_a.sin() * r);
    let head = size * 0.19;
    painter.add(egui::Shape::convex_polygon(
        vec![
            top_p + Vec2::new(head * 0.25, head * 0.55),
            top_p + Vec2::new(head * 0.55, -head * 0.85),
            top_p + Vec2::new(-head * 0.85, -head * 0.10),
        ],
        color,
        Stroke::NONE,
    ));

    // Arco inferior (derecha -> izquierda abajo) + punta izquierda
    paint_arc_poly(painter, center, r, pi * 0.18, pi * 0.68, stroke);
    let bot_tip_a = pi * 0.86;
    let bot_p = Pos2::new(center.x + bot_tip_a.cos() * r, center.y + bot_tip_a.sin() * r);
    painter.add(egui::Shape::convex_polygon(
        vec![
            bot_p + Vec2::new(-head * 0.25, -head * 0.55),
            bot_p + Vec2::new(-head * 0.55, head * 0.85),
            bot_p + Vec2::new(head * 0.85, head * 0.10),
        ],
        color,
        Stroke::NONE,
    ));

    if disabled {
        let d = size * 0.36;
        let p0 = Pos2::new(center.x - d, center.y - d);
        let p1 = Pos2::new(center.x + d, center.y + d);
        let off = Vec2::new(1.1, -1.1);
        painter.line_segment(
            [p0 + off, p1 + off],
            Stroke::new((size * 0.18).max(2.6), cutout_bg),
        );
        painter.line_segment(
            [p0, p1],
            Stroke::new((size * 0.10).max(1.5), color),
        );
    }
}

/// Dibuja una llave inglesa diagonal limpia para la sección "Otros".
pub fn paint_wrench_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let d = size * 0.31;
    let sw = (size * 0.14).max(2.0);
    let handle_start = Pos2::new(center.x - d, center.y + d);
    let handle_end = Pos2::new(center.x + d * 0.45, center.y - d * 0.45);
    painter.line_segment([handle_start, handle_end], Stroke::new(sw, color));

    // Cabeza de llave abierta (dos mordazas en ángulo arriba-derecha)
    let jaw_c = Pos2::new(center.x + d * 0.68, center.y - d * 0.68);
    let jaw_r = size * 0.20;
    let pi = std::f32::consts::PI;
    paint_arc_poly(
        painter,
        jaw_c,
        jaw_r,
        pi * 0.08,
        pi * 1.48,
        Stroke::new((size * 0.115).max(1.6), color),
    );
}

/// Dibuja un círculo con verificación limpia para la sección "Tareas".
pub fn paint_task_alt_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.36;
    let sw = (size * 0.105).max(1.5);
    painter.circle_stroke(center, r, Stroke::new(sw, color));
    let p0 = Pos2::new(center.x - r * 0.45, center.y + r * 0.02);
    let p1 = Pos2::new(center.x - r * 0.08, center.y + r * 0.38);
    let p2 = Pos2::new(center.x + r * 0.50, center.y - r * 0.32);
    painter.line_segment([p0, p1], Stroke::new(sw, color));
    painter.line_segment([p1, p2], Stroke::new(sw, color));
}
