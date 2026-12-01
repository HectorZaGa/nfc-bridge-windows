//! Iconos vectoriales y fuente Material Symbols Outlined incrustada (13 KB offline)
//! para la interfaz nativa `egui` de NFC Bridge Sync y Tools Desktop.

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::sync::Arc;

pub mod glyph {
    pub const ACCOUNT_BALANCE_WALLET: char = '\u{e850}';
    pub const ADD: char = '\u{e145}';
    pub const ALL_INCLUSIVE: char = '\u{eb3d}';
    pub const ALTERNATE_EMAIL: char = '\u{e0e6}';
    pub const APPS: char = '\u{e5c3}';
    pub const ARROW_BACK: char = '\u{e5c4}';
    pub const ARROW_DOWNWARD: char = '\u{e5db}';
    pub const ARROW_UPWARD: char = '\u{e5d8}';
    pub const BLUETOOTH: char = '\u{e1a7}';
    pub const BLUETOOTH_DISABLED: char = '\u{e1a9}';
    pub const BLUETOOTH_SEARCHING: char = '\u{e60f}';
    pub const BOLT: char = '\u{ea0b}';
    pub const BOOKMARKS: char = '\u{e98b}';
    pub const BOOKMARK_ADD: char = '\u{e598}';
    pub const BUILD: char = '\u{f8cd}';
    pub const CABLE: char = '\u{efe6}';
    pub const CALENDAR_MONTH: char = '\u{ebcc}';
    pub const CHECK: char = '\u{e5ca}';
    pub const CHECK_CIRCLE: char = '\u{f0be}';
    pub const CHEVRON_RIGHT: char = '\u{e5cc}';
    pub const CLOSE: char = '\u{e5cd}';
    pub const CODE: char = '\u{e86f}';
    pub const COLORIZE: char = '\u{e3b8}';
    pub const CONTACTLESS: char = '\u{ea71}';
    pub const CONTACTS: char = '\u{e0ba}';
    pub const CONTACT_PAGE: char = '\u{f22e}';
    pub const CONTENT_COPY: char = '\u{e14d}';
    pub const CONTRAST: char = '\u{eb37}';
    pub const DARK_MODE: char = '\u{e51c}';
    pub const DATABASE_SEARCH: char = '\u{f38e}';
    pub const DELETE: char = '\u{e92e}';
    pub const DELETE_SWEEP: char = '\u{e16c}';
    pub const DESCRIPTION: char = '\u{e873}';
    pub const DIRECTIONS: char = '\u{e52e}';
    pub const DOCK_TO_LEFT: char = '\u{f7e5}';
    pub const DOCUMENT_SEARCH: char = '\u{f385}';
    pub const DOWNLOAD: char = '\u{f090}';
    pub const EDIT: char = '\u{f097}';
    pub const EDIT_OFF: char = '\u{e950}';
    pub const ERROR: char = '\u{f8b6}';
    pub const EXTENSION: char = '\u{e87b}';
    pub const FILE_EXPORT: char = '\u{f3b2}';
    pub const FLAG: char = '\u{f0c6}';
    pub const FOLDER_OPEN: char = '\u{e2c8}';
    pub const GLOBE_LOCATION_PIN: char = '\u{f35d}';
    pub const GROUPS: char = '\u{f233}';
    pub const GROUP_SEARCH: char = '\u{f3ce}';
    pub const HTTP: char = '\u{e902}';
    pub const INFO: char = '\u{e88e}';
    pub const INK_ERASER: char = '\u{e6d0}';
    pub const KEY: char = '\u{e73c}';
    pub const KEYBOARD_ARROW_DOWN: char = '\u{e313}';
    pub const KEYBOARD_ARROW_UP: char = '\u{e316}';
    pub const LAN: char = '\u{eb2f}';
    pub const LIGHT_MODE: char = '\u{e518}';
    pub const LINK: char = '\u{e250}';
    pub const LINK_OFF: char = '\u{e16f}';
    pub const LOCAL_FLORIST: char = '\u{e545}';
    pub const LOCATION_ON: char = '\u{f1db}';
    pub const LOCK: char = '\u{e899}';
    pub const MAP: char = '\u{e55b}';
    pub const MEDICAL_SERVICES: char = '\u{f109}';
    pub const MEMORY: char = '\u{e322}';
    pub const MONEY: char = '\u{e57d}';
    pub const MY_LOCATION: char = '\u{e55c}';
    pub const NFC: char = '\u{e1bb}';
    pub const NFC_OFF: char = '\u{f369}';
    pub const OPEN_IN_NEW: char = '\u{e89e}';
    pub const PALETTE: char = '\u{e40a}';
    pub const PAUSE: char = '\u{e034}';
    pub const PAYMENT: char = '\u{e8a1}';
    pub const PERSON: char = '\u{f0d3}';
    pub const PERSON_SEARCH: char = '\u{f106}';
    pub const PHONE: char = '\u{f0d4}';
    pub const PHONELINK_OFF: char = '\u{f7a5}';
    pub const PLAY_ARROW: char = '\u{e037}';
    pub const POWER_SETTINGS_NEW: char = '\u{f8c7}';
    pub const PUBLIC: char = '\u{e80b}';
    pub const QR_CODE: char = '\u{ef6b}';
    pub const REFRESH: char = '\u{e5d5}';
    pub const REMOVE: char = '\u{e15b}';
    pub const SEARCH: char = '\u{ef7a}';
    pub const SELL: char = '\u{f05b}';
    pub const SETTINGS: char = '\u{e8b8}';
    pub const SHARE: char = '\u{e80d}';
    pub const SHIELD: char = '\u{e9e0}';
    pub const SMARTPHONE: char = '\u{e7ba}';
    pub const SMS: char = '\u{e625}';
    pub const STREETVIEW: char = '\u{e56e}';
    pub const SWAP_HORIZ: char = '\u{e8d4}';
    pub const SYNC: char = '\u{e627}';
    pub const SYNC_DISABLED: char = '\u{e628}';
    pub const SYSTEM_UPDATE_ALT: char = '\u{e8d7}';
    pub const TABLE_CHART: char = '\u{e265}';
    pub const TASK_ALT: char = '\u{e2e6}';
    pub const TERMINAL: char = '\u{eb8e}';
    pub const TEXT_FIELDS: char = '\u{e262}';
    pub const TRAVEL_EXPLORE: char = '\u{e2db}';
    pub const TUNE: char = '\u{e429}';
    pub const UPLOAD_2: char = '\u{f521}';
    pub const USB: char = '\u{e1e0}';
    pub const USB_OFF: char = '\u{e4fa}';
    pub const VERIFIED: char = '\u{ef76}';
    pub const VIDEOCAM: char = '\u{e04b}';
    pub const VIDEO_SEARCH: char = '\u{efc6}';
    pub const VIEW_IN_AR: char = '\u{efc9}';
    pub const VOLUNTEER_ACTIVISM: char = '\u{ea70}';
    pub const WARNING: char = '\u{f083}';
    pub const WIFI: char = '\u{e63e}';
    pub const WIFI_FIND: char = '\u{eb31}';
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
    _cutout_bg: Color32,
) {
    paint_glyph(painter, center, glyph::EDIT_OFF, size, color);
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
    let ch = if up {
        glyph::KEYBOARD_ARROW_UP
    } else {
        glyph::KEYBOARD_ARROW_DOWN
    };
    paint_glyph(painter, center, ch, size, color);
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

/// Dibuja el ícono oficial de Material Symbols (`sync` / `sync_disabled`) desde `material-symbols.ttf`.
pub fn paint_sync_icon(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
    disabled: bool,
    _cutout_bg: Color32,
) {
    let ch = if disabled {
        glyph::SYNC_DISABLED
    } else {
        glyph::SYNC
    };
    paint_glyph(painter, center, ch, size, color);
}

/// Dibuja el ícono oficial de Material Symbols (`refresh`) desde `material-symbols.ttf`.
pub fn paint_refresh_symbol(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    paint_glyph(painter, center, glyph::REFRESH, size, color);
}

/// Dibuja el ícono oficial de Material Symbols (`build`) para la sección "Otros".
pub fn paint_wrench_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    paint_glyph(painter, center, glyph::BUILD, size, color);
}

/// Dibuja el ícono oficial de Material Symbols (`task_alt`) para la sección "Tareas".
pub fn paint_task_alt_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    paint_glyph(painter, center, glyph::TASK_ALT, size, color);
}
