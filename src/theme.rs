use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Painter, Rect, Shape, Stroke, TextStyle, Ui,
    Visuals, vec2,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    PapayaSlate,
}

pub const WINDOW_SHADOW: egui::Shadow = egui::Shadow {
    offset: [0, 8],
    blur: 20,
    spread: 0,
    color: Color32::from_black_alpha(42),
};

pub const PRODUCT_NAME: &str = "RubyAI Synchrony";
pub const PRODUCT_MARK: &str = "RubyAI";
pub const PRODUCT_DESCRIPTOR: &str = "Synchrony";

#[derive(Clone, Debug)]
pub struct Palette {
    pub ui_scale: f32,
    pub bg: Color32,
    pub panel: Color32,
    pub panel_alt: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub border: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub link: Color32,
    pub negative: Color32,
    pub selection_bg: Color32,
    pub selection_text: Color32,
    pub active_foreground: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            ui_scale: 1.0,
            bg: Color32::from_rgb(22, 24, 26),
            panel: Color32::from_rgb(29, 31, 34),
            panel_alt: Color32::from_rgb(38, 41, 43),
            hover: Color32::from_rgb(49, 53, 55),
            active: Color32::from_rgb(67, 39, 43),
            text: Color32::from_rgb(239, 240, 237),
            muted: Color32::from_rgb(184, 191, 190),
            faint: Color32::from_rgb(142, 152, 152),
            accent: Color32::from_rgb(255, 119, 115),
            accent_soft: Color32::from_rgba_unmultiplied(219, 61, 50, 46),
            border: Color32::from_rgb(59, 65, 65),
            success: Color32::from_rgb(121, 202, 182),
            warning: Color32::from_rgb(222, 175, 108),
            link: Color32::from_rgb(255, 119, 115),
            negative: Color32::from_rgb(255, 119, 115),
            selection_bg: Color32::from_rgb(67, 39, 43),
            selection_text: Color32::from_rgb(255, 119, 115),
            active_foreground: Color32::from_rgb(255, 119, 115),
        }
    }

    pub fn light() -> Self {
        Self {
            ui_scale: 1.0,
            bg: Color32::from_rgb(249, 250, 249),
            panel: Color32::from_rgb(238, 242, 241),
            panel_alt: Color32::from_rgb(229, 235, 233),
            hover: Color32::from_rgb(220, 228, 225),
            active: Color32::from_rgb(247, 220, 223),
            text: Color32::from_rgb(35, 36, 36),
            muted: Color32::from_rgb(78, 82, 80),
            faint: Color32::from_rgb(94, 99, 95),
            accent: Color32::from_rgb(170, 42, 58),
            accent_soft: Color32::from_rgba_unmultiplied(183, 46, 35, 32),
            border: Color32::from_rgb(197, 208, 205),
            success: Color32::from_rgb(45, 108, 100),
            warning: Color32::from_rgb(131, 84, 29),
            link: Color32::from_rgb(170, 42, 58),
            negative: Color32::from_rgb(170, 42, 58),
            selection_bg: Color32::from_rgb(247, 220, 223),
            selection_text: Color32::from_rgb(170, 42, 58),
            active_foreground: Color32::from_rgb(170, 42, 58),
        }
    }

    pub fn papaya_slate() -> Self {
        Self {
            ui_scale: 1.0,
            bg: Color32::from_rgb(44, 55, 70),
            panel: Color32::from_rgb(49, 61, 78),
            panel_alt: Color32::from_rgb(39, 49, 63),
            // A quiet slate fill keeps hover states from turning the interface orange.
            hover: Color32::from_rgb(57, 68, 84),
            active: Color32::from_rgb(67, 82, 103),
            text: Color32::from_rgb(233, 229, 223),
            muted: Color32::from_rgb(185, 180, 172),
            faint: Color32::from_rgb(139, 136, 131),
            accent: Color32::from_rgb(255, 128, 0),
            accent_soft: Color32::from_rgba_unmultiplied(255, 128, 0, 42),
            border: Color32::from_rgb(82, 96, 116),
            success: Color32::from_rgb(168, 206, 147),
            warning: Color32::from_rgb(233, 196, 106),
            link: Color32::from_rgb(255, 166, 77),
            negative: Color32::from_rgb(242, 139, 112),
            selection_bg: Color32::from_rgb(189, 91, 0),
            selection_text: Color32::WHITE,
            active_foreground: Color32::from_rgb(255, 160, 64),
        }
    }

    pub fn ui_size(&self, base: f32) -> f32 {
        base * self.ui_scale
    }
}

pub fn reader_heading() -> FontFamily {
    FontFamily::Name("ruby-reader".into())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut serif = fonts.families[&FontFamily::Proportional].clone();
    let name = "vera-serif-bold".to_owned();
    fonts.font_data.insert(
        name.clone(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/VeraSeBd.ttf"
        ))),
    );
    serif.insert(0, name);
    fonts.families.insert(reader_heading(), serif);
    ctx.set_fonts(fonts);
}

pub fn palette(mode: ThemeMode, ui_scale: f32) -> Palette {
    let mut palette = match mode {
        ThemeMode::Dark => Palette::dark(),
        ThemeMode::Light => Palette::light(),
        ThemeMode::PapayaSlate => Palette::papaya_slate(),
    };
    palette.ui_scale = ui_scale.clamp(0.75, 2.0);
    palette
}

pub fn configure(ui: &mut Ui, mode: ThemeMode, ui_scale: f32) {
    let p = palette(mode, ui_scale);
    let mut style = (**ui.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.indent = 18.0;
    style.visuals = match mode {
        ThemeMode::Dark | ThemeMode::PapayaSlate => Visuals::dark(),
        ThemeMode::Light => Visuals::light(),
    };

    let v = &mut style.visuals;
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.panel_alt;
    v.hyperlink_color = p.link;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.negative;
    v.selection.bg_fill = p.selection_bg;
    v.selection.stroke = Stroke::new(1.0, p.selection_text);
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(2);
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_shadow = WINDOW_SHADOW;
    v.popup_shadow = v.window_shadow;
    v.widgets.noninteractive.bg_fill = p.panel;
    v.widgets.noninteractive.weak_bg_fill = p.panel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.bg_fill = p.panel_alt;
    v.widgets.inactive.weak_bg_fill = p.panel_alt;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.muted);
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.faint);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.active.bg_fill = p.active;
    v.widgets.active.weak_bg_fill = p.active;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.active_foreground);
    v.widgets.open = v.widgets.active;
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(2);
        widget.expansion = 0.0;
    }

    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(p.ui_size(26.0), FontFamily::Proportional),
        ),
        (
            TextStyle::Body,
            FontId::new(p.ui_size(15.0), FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(p.ui_size(14.0), FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(p.ui_size(12.0), FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(p.ui_size(14.0), FontFamily::Monospace),
        ),
    ]
    .into();

    ui.ctx().set_global_style(style.clone());
    ui.set_style(style);
}

pub fn brand_image() -> image::RgbaImage {
    image::load_from_memory_with_format(
        include_bytes!("../assets/ruby-pixel.png"),
        image::ImageFormat::Png,
    )
    .expect("embedded product mark must be a valid PNG")
    .into_rgba8()
}

pub fn gemstone(ui: &mut Ui, size: f32) {
    let ctx = ui.ctx();
    let id = egui::Id::unique("ruby-brand-texture");
    let cached = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id));
    let texture = cached.unwrap_or_else(|| {
        let image = brand_image();
        let pixels = egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        );
        let texture = ctx.load_texture(PRODUCT_NAME, pixels, egui::TextureOptions::NEAREST);
        ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
        texture
    });
    ui.add(egui::Image::new((texture.id(), vec2(size, size))).alt_text(PRODUCT_NAME));
}

/// A rectangular surface with opposing chamfered corners.
pub fn paint_cut_panel(painter: &Painter, rect: Rect, cut: f32, fill: Color32, stroke: Stroke) {
    if !rect.is_positive() || !painter.clip_rect().intersects(rect) {
        return;
    }
    let cut = cut.clamp(0.0, rect.width().min(rect.height()) * 0.5);
    painter.add(Shape::convex_polygon(
        vec![
            rect.left_top(),
            rect.right_top() - vec2(cut, 0.0),
            rect.right_top() + vec2(0.0, cut),
            rect.right_bottom(),
            rect.left_bottom() + vec2(cut, 0.0),
            rect.left_bottom() - vec2(0.0, cut),
        ],
        fill,
        stroke,
    ));
}

const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// Paints an ordered dot screen; `density` is the number of filled cells per 4x4 tile (0..=16).
pub fn paint_stipple(painter: &Painter, rect: Rect, ink: Color32, density: u8) {
    let visible = rect.intersect(painter.clip_rect());
    if !rect.is_finite() || !visible.is_positive() || density == 0 || ink == Color32::TRANSPARENT {
        return;
    }
    let step = 4.0_f32.max(rect.width() / 160.0).max(rect.height() / 100.0);
    let first = (visible.min - rect.min) / step;
    let end = (visible.max - rect.min) / step;
    let mut mesh = egui::Mesh::default();
    for y in first.y as usize..(end.y.ceil() as usize).min(160) {
        for x in first.x as usize..(end.x.ceil() as usize).min(160) {
            if BAYER[y % 4][x % 4] < density {
                let start = rect.min + step * vec2(x as f32 + 0.35, y as f32 + 0.35);
                mesh.add_colored_rect(Rect::from_min_size(start, vec2(1.0, 1.0)), ink);
            }
        }
    }
    if !mesh.indices.is_empty() {
        painter.with_clip_rect(visible).add(Shape::mesh(mesh));
    }
}

/// Paints the restrained repeat used by the title bar and tab chrome.
pub fn paint_chrome_dither(painter: &Painter, rect: Rect, ink: Color32) {
    paint_stipple(painter, rect, ink, 2);
}

/// Paints a bounded ASCII halftone, with the ink becoming more open toward the panel center.
pub fn paint_ascii_texture(painter: &Painter, rect: Rect, ink: Color32) {
    let visible = rect.intersect(painter.clip_rect());
    if !rect.is_finite() || !visible.is_positive() || ink == Color32::TRANSPARENT {
        return;
    }
    let painter = painter.with_clip_rect(visible);
    let step = vec2(
        (rect.width() / 32.0).max(8.0),
        (rect.height() / 16.0).max(10.0),
    );
    let columns = ((rect.width() / step.x) as usize).min(32);
    let rows = ((rect.height() / step.y) as usize).min(16);
    let glyphs = [".", ":", "+", "#"]
        .map(|glyph| painter.layout_no_wrap(glyph.to_owned(), FontId::monospace(9.0), ink));
    for y in 0..rows {
        for x in 0..columns {
            let coverage =
                (12.0 * (1.0 - x as f32 / columns as f32) * (1.0 - y as f32 / rows as f32)) as u8;
            let level = BAYER[y % 4][x % 4];
            if level < coverage {
                let pos = rect.min + vec2(x as f32 * step.x, y as f32 * step.y);
                painter.galley(
                    pos,
                    glyphs[((coverage - level) / 3).min(3) as usize].clone(),
                    ink,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn papaya_slate_uses_the_reference_anchor_colors() {
        let p = palette(ThemeMode::PapayaSlate, 1.0);
        assert_eq!(p.bg, Color32::from_rgb(44, 55, 70));
        assert_eq!(p.panel, Color32::from_rgb(49, 61, 78));
        assert_eq!(p.panel_alt, Color32::from_rgb(39, 49, 63));
        assert_eq!(p.accent, Color32::from_rgb(255, 128, 0));
        assert_eq!(p.link, Color32::from_rgb(255, 166, 77));
        assert_eq!(p.selection_bg, Color32::from_rgb(189, 91, 0));
        assert_eq!(p.selection_text, Color32::WHITE);
        assert_eq!(p.text, Color32::from_rgb(233, 229, 223));
    }

    #[test]
    fn palette_scale_is_shared_by_all_theme_modes() {
        for mode in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::PapayaSlate] {
            assert_eq!(palette(mode, 2.5).ui_scale, 2.0);
            assert_eq!(palette(mode, 0.1).ui_scale, 0.75);
        }
    }
}
