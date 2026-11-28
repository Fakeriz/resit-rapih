/* Lucian UX/UI Prompt theme tokens · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/ */
/* Lucian UX/UI Prompt #416 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#416 */
/* Lucian UX/UI Prompt #447 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#447 */
/* Lucian UX/UI Prompt #433 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#433 */
/* Lucian UX/UI Prompt #432 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#432 */
/* Lucian UX/UI Prompt #273 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#273 */
/* Lucian UX/UI Prompt #430 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#430 */
/* Lucian UX/UI Prompt #435 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#435 */
/* Lucian UX/UI Prompt #438 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#438 */

use crate::config::{
    TeacherContact, ThemeMode, DEFAULT_GLASS_OPACITY_PCT, MAX_GLASS_OPACITY_PCT,
    MIN_GLASS_OPACITY_PCT,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Id,
    Layout, Margin, Order, Painter, Pos2, Rect, Response, RichText, Sense, Shadow, Shape, Stroke,
    StrokeKind, Ui, Vec2,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::hash::Hash;
use std::sync::Arc;

static INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.otf");
static INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.otf");
static JETBRAINS_MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf");

pub const AVATAR_COLORS: [Color32; 6] = [
    Color32::from_rgb(0x15, 0x6F, 0x3D), // Forest Jade
    Color32::from_rgb(0x1D, 0x4E, 0xD8), // Cobalt
    Color32::from_rgb(0xB4, 0x53, 0x09), // Warm Ochre
    Color32::from_rgb(0x0F, 0x76, 0x6E), // Deep Teal
    Color32::from_rgb(0x9A, 0x34, 0x12), // Terracotta
    Color32::from_rgb(0x33, 0x41, 0x55), // Slate Ink
];

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "inter_regular".to_owned(),
        Arc::new(FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "inter_semibold".to_owned(),
        Arc::new(FontData::from_static(INTER_SEMIBOLD)),
    );
    fonts.font_data.insert(
        "jetbrains_mono".to_owned(),
        Arc::new(FontData::from_static(JETBRAINS_MONO)),
    );

    let prop_fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, "inter_regular".to_owned());
    }

    let mut semibold_stack = vec!["inter_semibold".to_owned(), "inter_regular".to_owned()];
    semibold_stack.extend(prop_fallbacks);
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semibold_stack);

    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        mono.insert(0, "jetbrains_mono".to_owned());
    }

    ctx.set_fonts(fonts);
}

pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn regular_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn mono_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn semibold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(semibold_font(size)).color(color)
}

pub fn regular(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(regular_font(size)).color(color)
}

pub fn mono(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(mono_font(size)).color(color)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UxTokens {
    pub is_dark: bool,
    pub is_glass: bool,
    pub has_semibold_font: bool,
    pub page: Color32,
    pub surface: Color32,
    pub surface_2: Color32,
    pub surface_3: Color32,
    pub ink: Color32,
    pub ink_2: Color32,
    pub ink_3: Color32,
    pub line: Color32,
    pub line_2: Color32,
    pub glass_highlight: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_ink: Color32,
    pub mint_fg: Color32,
    pub mint_bg: Color32,
    pub mint_dot: Color32,
    pub warn_fg: Color32,
    pub warn_bg: Color32,
    pub warn_dot: Color32,
    pub danger_fg: Color32,
    pub danger_bg: Color32,
    pub danger_dot: Color32,
    pub info_fg: Color32,
    pub info_bg: Color32,
    pub info_dot: Color32,
    pub scrim: Color32,
    pub shadow_soft: Color32,
    pub shadow_strong: Color32,
}

impl UxTokens {
    pub fn for_ctx(ctx: &egui::Context, theme: ThemeMode) -> Self {
        Self::for_ctx_with_opacity(ctx, theme, DEFAULT_GLASS_OPACITY_PCT)
    }

    pub fn for_ctx_with_opacity(
        ctx: &egui::Context,
        theme: ThemeMode,
        glass_opacity_pct: u8,
    ) -> Self {
        let mut t = Self::for_theme_with_opacity(theme, glass_opacity_pct);
        t.has_semibold_font = ctx.fonts(|f| {
            f.families()
                .iter()
                .any(|fam| *fam == FontFamily::Name("semibold".into()))
        });
        t
    }

    pub fn semibold_font(&self, size: f32) -> FontId {
        if self.has_semibold_font {
            semibold_font(size)
        } else {
            regular_font(size)
        }
    }

    pub fn semibold(&self, text: impl Into<String>, size: f32, color: Color32) -> RichText {
        RichText::new(text)
            .font(self.semibold_font(size))
            .color(color)
    }

    pub fn for_theme(theme: ThemeMode) -> Self {
        Self::for_theme_with_opacity(theme, DEFAULT_GLASS_OPACITY_PCT)
    }

    pub fn for_theme_with_opacity(theme: ThemeMode, glass_opacity_pct: u8) -> Self {
        let pct = glass_opacity_pct.clamp(MIN_GLASS_OPACITY_PCT, MAX_GLASS_OPACITY_PCT);
        let span = (MAX_GLASS_OPACITY_PCT - MIN_GLASS_OPACITY_PCT) as f32;
        let norm = (pct - MIN_GLASS_OPACITY_PCT) as f32 / span;
        let surface_alpha = ((pct as f32 / 100.0) * 255.0).round().clamp(184.0, 240.0) as u8;
        let page_alpha = ((0.34 + norm * 0.22) * 255.0).round().clamp(87.0, 143.0) as u8;
        let surface_2_alpha = surface_alpha.saturating_sub(12).max(168);
        let surface_3_alpha = surface_alpha.saturating_sub(6).max(176);

        match theme {
            ThemeMode::Light => Self {
                is_dark: false,
                is_glass: false,
                has_semibold_font: true,
                page: Color32::from_rgb(0xF4, 0xF2, 0xEE),
                surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface_2: Color32::from_rgb(0xF5, 0xF3, 0xEF),
                surface_3: Color32::from_rgb(0xEA, 0xE7, 0xE1),
                ink: Color32::from_rgb(0x16, 0x15, 0x1B),
                ink_2: Color32::from_rgb(0x52, 0x4E, 0x5A),
                ink_3: Color32::from_rgb(0x6E, 0x6A, 0x78),
                line: Color32::from_rgb(0xE2, 0xDF, 0xD8),
                line_2: Color32::from_rgb(0xCE, 0xC9, 0xBF),
                glass_highlight: Color32::TRANSPARENT,
                accent: Color32::from_rgb(0x15, 0x6F, 0x3D),
                accent_hover: Color32::from_rgb(0x11, 0x5B, 0x32),
                accent_soft: Color32::from_rgba_unmultiplied(0x15, 0x6F, 0x3D, 28),
                accent_ink: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                mint_fg: Color32::from_rgb(0x14, 0x53, 0x2D),
                mint_bg: Color32::from_rgb(0xDC, 0xFC, 0xE7),
                mint_dot: Color32::from_rgb(0x11, 0x9C, 0x72),
                warn_fg: Color32::from_rgb(0x92, 0x40, 0x0E),
                warn_bg: Color32::from_rgb(0xFE, 0xF3, 0xC7),
                warn_dot: Color32::from_rgb(0xD6, 0x73, 0x1E),
                danger_fg: Color32::from_rgb(0x9F, 0x12, 0x39),
                danger_bg: Color32::from_rgb(0xFF, 0xE4, 0xE6),
                danger_dot: Color32::from_rgb(0xD9, 0x3A, 0x55),
                info_fg: Color32::from_rgb(0x1E, 0x40, 0xAF),
                info_bg: Color32::from_rgb(0xDB, 0xEA, 0xFE),
                info_dot: Color32::from_rgb(0x2F, 0x8F, 0xE0),
                scrim: Color32::from_rgba_unmultiplied(18, 20, 24, 118),
                shadow_soft: Color32::from_rgba_unmultiplied(16, 18, 24, 18),
                shadow_strong: Color32::from_rgba_unmultiplied(16, 18, 24, 46),
            },
            ThemeMode::Dark => Self {
                is_dark: true,
                is_glass: false,
                has_semibold_font: true,
                page: Color32::from_rgb(0x0C, 0x0E, 0x13),
                surface: Color32::from_rgb(0x15, 0x18, 0x21),
                surface_2: Color32::from_rgb(0x1D, 0x21, 0x2D),
                surface_3: Color32::from_rgb(0x27, 0x2C, 0x3B),
                ink: Color32::from_rgb(0xF4, 0xF0, 0xE8),
                ink_2: Color32::from_rgb(0xB8, 0xB4, 0xAC),
                ink_3: Color32::from_rgb(0x8E, 0x8A, 0x84),
                line: Color32::from_rgb(0x26, 0x2B, 0x38),
                line_2: Color32::from_rgb(0x36, 0x3D, 0x4E),
                glass_highlight: Color32::TRANSPARENT,
                accent: Color32::from_rgb(0x34, 0xD3, 0x99),
                accent_hover: Color32::from_rgb(0x6E, 0xE7, 0xB7),
                accent_soft: Color32::from_rgba_unmultiplied(0x34, 0xD3, 0x99, 36),
                accent_ink: Color32::from_rgb(0x06, 0x20, 0x16),
                mint_fg: Color32::from_rgb(0x86, 0xEF, 0xAC),
                mint_bg: Color32::from_rgb(0x11, 0x32, 0x26),
                mint_dot: Color32::from_rgb(0x7E, 0xE8, 0xC0),
                warn_fg: Color32::from_rgb(0xFC, 0xD3, 0x4D),
                warn_bg: Color32::from_rgb(0x38, 0x25, 0x0E),
                warn_dot: Color32::from_rgb(0xFF, 0xB2, 0x6B),
                danger_fg: Color32::from_rgb(0xFD, 0xA4, 0xAF),
                danger_bg: Color32::from_rgb(0x3C, 0x15, 0x20),
                danger_dot: Color32::from_rgb(0xFF, 0x7D, 0x8C),
                info_fg: Color32::from_rgb(0x93, 0xC5, 0xFD),
                info_bg: Color32::from_rgb(0x16, 0x27, 0x44),
                info_dot: Color32::from_rgb(0x7D, 0xB4, 0xFF),
                scrim: Color32::from_rgba_unmultiplied(4, 6, 10, 168),
                shadow_soft: Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                shadow_strong: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
            },
            ThemeMode::LightBlur => Self {
                is_dark: false,
                is_glass: true,
                has_semibold_font: true,
                page: Color32::from_rgba_unmultiplied(0xEC, 0xE9, 0xE2, page_alpha),
                surface: Color32::from_rgba_unmultiplied(0xFA, 0xF9, 0xF6, surface_alpha),
                surface_2: Color32::from_rgba_unmultiplied(0xF1, 0xEF, 0xEA, surface_2_alpha),
                surface_3: Color32::from_rgba_unmultiplied(0xE5, 0xE2, 0xDB, surface_3_alpha),
                ink: Color32::from_rgb(0x11, 0x12, 0x17),
                ink_2: Color32::from_rgb(0x2C, 0x2A, 0x35),
                ink_3: Color32::from_rgb(0x40, 0x3E, 0x4A),
                line: Color32::from_rgba_unmultiplied(0xC4, 0xBF, 0xB6, 165),
                line_2: Color32::from_rgba_unmultiplied(0xAC, 0xA6, 0x9C, 195),
                glass_highlight: Color32::from_rgba_unmultiplied(255, 255, 255, 135),
                accent: Color32::from_rgb(0x15, 0x6F, 0x3D),
                accent_hover: Color32::from_rgb(0x11, 0x5B, 0x32),
                accent_soft: Color32::from_rgba_unmultiplied(0x15, 0x6F, 0x3D, 36),
                accent_ink: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                mint_fg: Color32::from_rgb(0x14, 0x53, 0x2D),
                mint_bg: Color32::from_rgb(0xDC, 0xFC, 0xE7),
                mint_dot: Color32::from_rgb(0x11, 0x9C, 0x72),
                warn_fg: Color32::from_rgb(0x92, 0x40, 0x0E),
                warn_bg: Color32::from_rgb(0xFE, 0xF3, 0xC7),
                warn_dot: Color32::from_rgb(0xD6, 0x73, 0x1E),
                danger_fg: Color32::from_rgb(0x9F, 0x12, 0x39),
                danger_bg: Color32::from_rgb(0xFF, 0xE4, 0xE6),
                danger_dot: Color32::from_rgb(0xD9, 0x3A, 0x55),
                info_fg: Color32::from_rgb(0x1E, 0x40, 0xAF),
                info_bg: Color32::from_rgb(0xDB, 0xEA, 0xFE),
                info_dot: Color32::from_rgb(0x2F, 0x8F, 0xE0),
                scrim: Color32::from_rgba_unmultiplied(16, 20, 26, 124),
                shadow_soft: Color32::from_rgba_unmultiplied(16, 18, 24, 24),
                shadow_strong: Color32::from_rgba_unmultiplied(16, 18, 24, 56),
            },
            ThemeMode::DarkBlur => Self {
                is_dark: true,
                is_glass: true,
                has_semibold_font: true,
                page: Color32::from_rgba_unmultiplied(0x08, 0x0C, 0x14, page_alpha),
                surface: Color32::from_rgba_unmultiplied(0x0E, 0x12, 0x1A, surface_alpha),
                surface_2: Color32::from_rgba_unmultiplied(0x18, 0x1E, 0x2A, surface_2_alpha),
                surface_3: Color32::from_rgba_unmultiplied(0x24, 0x2C, 0x3C, surface_3_alpha),
                ink: Color32::from_rgb(0xF8, 0xFA, 0xFC),
                ink_2: Color32::from_rgb(0xE2, 0xE8, 0xF0),
                ink_3: Color32::from_rgb(0xCB, 0xD5, 0xE1),
                line: Color32::from_rgba_unmultiplied(0x94, 0xA3, 0xB8, 52),
                line_2: Color32::from_rgba_unmultiplied(0x94, 0xA3, 0xB8, 84),
                glass_highlight: Color32::from_rgba_unmultiplied(255, 255, 255, 38),
                accent: Color32::from_rgb(0x34, 0xD3, 0x99),
                accent_hover: Color32::from_rgb(0x6E, 0xE7, 0xB7),
                accent_soft: Color32::from_rgba_unmultiplied(0x34, 0xD3, 0x99, 44),
                accent_ink: Color32::from_rgb(0x06, 0x20, 0x16),
                mint_fg: Color32::from_rgb(0x86, 0xEF, 0xAC),
                mint_bg: Color32::from_rgb(0x11, 0x32, 0x26),
                mint_dot: Color32::from_rgb(0x7E, 0xE8, 0xC0),
                warn_fg: Color32::from_rgb(0xFC, 0xD3, 0x4D),
                warn_bg: Color32::from_rgb(0x38, 0x25, 0x0E),
                warn_dot: Color32::from_rgb(0xFF, 0xB2, 0x6B),
                danger_fg: Color32::from_rgb(0xFD, 0xA4, 0xAF),
                danger_bg: Color32::from_rgb(0x3C, 0x15, 0x20),
                danger_dot: Color32::from_rgb(0xFF, 0x7D, 0x8C),
                info_fg: Color32::from_rgb(0x93, 0xC5, 0xFD),
                info_bg: Color32::from_rgb(0x16, 0x27, 0x44),
                info_dot: Color32::from_rgb(0x7D, 0xB4, 0xFF),
                scrim: Color32::from_rgba_unmultiplied(3, 6, 12, 172),
                shadow_soft: Color32::from_rgba_unmultiplied(0, 0, 0, 84),
                shadow_strong: Color32::from_rgba_unmultiplied(0, 0, 0, 152),
            },
        }
    }
}

pub fn relative_luminance(c: Color32) -> f32 {
    fn channel(v: u8) -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

pub fn composite_over(fg: Color32, bg: Color32) -> Color32 {
    let [fr, fg_g, fb, fa] = fg.to_srgba_unmultiplied();
    let [br, bg_g, bb, _] = bg.to_srgba_unmultiplied();
    let a = fa as f32 / 255.0;
    let r = (fr as f32 * a + br as f32 * (1.0 - a))
        .round()
        .clamp(0.0, 255.0) as u8;
    let g = (fg_g as f32 * a + bg_g as f32 * (1.0 - a))
        .round()
        .clamp(0.0, 255.0) as u8;
    let b = (fb as f32 * a + bb as f32 * (1.0 - a))
        .round()
        .clamp(0.0, 255.0) as u8;
    Color32::from_rgb(r, g, b)
}

fn with_scaled_alpha(c: Color32, target_alpha: u8) -> Color32 {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    if a == 0 {
        return Color32::TRANSPARENT;
    }
    let scaled = ((a as u16 * target_alpha as u16) / 255) as u8;
    Color32::from_rgba_unmultiplied(r, g, b, scaled)
}

pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn anim_time(base_seconds: f32, reduced_motion: bool) -> f32 {
    if reduced_motion {
        0.0
    } else {
        base_seconds
    }
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let k = t.clamp(0.0, 1.0);
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = b.to_srgba_unmultiplied();
    let r = (ar as f32 + (br as f32 - ar as f32) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let g = (ag as f32 + (bg as f32 - ag as f32) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let bl = (ab as f32 + (bb as f32 - ab as f32) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let al = (aa as f32 + (ba as f32 - aa as f32) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(r, g, bl, al)
}

pub fn paint_glass_specular_edge(painter: &Painter, rect: Rect, radius: u8, highlight: Color32) {
    if highlight == Color32::TRANSPARENT || rect.width() <= (radius as f32) * 2.0 + 4.0 {
        return;
    }
    let inset = (radius as f32).max(2.0);
    let y = rect.top() + 0.75;
    painter.line_segment(
        [
            Pos2::new(rect.left() + inset, y),
            Pos2::new(rect.right() - inset, y),
        ],
        Stroke::new(1.0_f32, highlight),
    );
}

fn scale_rect_center(rect: Rect, scale: f32) -> Rect {
    Rect::from_center_size(rect.center(), rect.size() * scale)
}

pub fn avatar_color_for(name: &str) -> Color32 {
    let mut hash: u32 = 2166136261;
    for b in name.trim().to_ascii_lowercase().bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    AVATAR_COLORS[(hash as usize) % AVATAR_COLORS.len()]
}

pub fn avatar_initials(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().filter(|w| !w.is_empty()).collect();
    if parts.is_empty() {
        return "?".to_string();
    }
    if parts.len() == 1 {
        return parts[0]
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".to_string());
    }
    let first = parts[0]
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    let second = parts[1]
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    format!("{first}{second}")
}

pub fn paint_avatar(painter: &Painter, center: Pos2, radius: f32, name: &str, t: &UxTokens) {
    let bg = avatar_color_for(name);
    painter.circle_filled(center, radius, bg);
    let initials = avatar_initials(name);
    let font_size = (radius * 0.84).clamp(9.5, 14.0);
    painter.text(
        center,
        Align2::CENTER_CENTER,
        initials,
        t.semibold_font(font_size),
        Color32::WHITE,
    );
}

pub fn paint_brand_mark(painter: &Painter, rect: Rect, t: &UxTokens) {
    let radius = (rect.width() * 0.28).round() as u8;
    painter.rect_filled(rect, CornerRadius::same(radius), t.accent);
    // Subtle top sheen
    let top_bar = Rect::from_min_max(
        Pos2::new(rect.left() + 3.0, rect.top() + 1.0),
        Pos2::new(rect.right() - 3.0, rect.top() + 2.0),
    );
    painter.rect_filled(
        top_bar,
        CornerRadius::same(1),
        Color32::from_rgba_unmultiplied(255, 255, 255, 55),
    );

    let inner = rect.shrink(rect.width() * 0.23);
    painter.rect_filled(inner, CornerRadius::same(3), t.accent_ink);

    let line_h = (rect.height() * 0.075).max(1.5);
    for (idx, width_ratio) in [(0, 0.56_f32), (1, 0.72_f32), (2, 0.44_f32)] {
        let y = inner.top() + inner.height() * (0.27 + idx as f32 * 0.23);
        let x1 = inner.left() + inner.width() * 0.14;
        let x2 = x1 + inner.width() * width_ratio;
        painter.line_segment(
            [Pos2::new(x1, y), Pos2::new(x2, y)],
            Stroke::new(line_h, t.accent),
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UxIcon {
    Folder,
    FilePlus,
    Refresh,
    Send,
    Sliders,
    Search,
    Check,
    AlertTriangle,
    AlertCircle,
    Info,
    Close,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    Undo,
    ExternalLink,
    Upload,
    UserPlus,
    Trash,
    Eye,
    EyeOff,
    Clipboard,
    Download,
    Shield,
    History,
    CloudSync,
    FrostGlass,
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: UxIcon, color: Color32) {
    let p = |nx: f32, ny: f32| {
        Pos2::new(
            rect.left() + rect.width() * nx,
            rect.top() + rect.height() * ny,
        )
    };
    let sw = (rect.width() / 16.0 * 1.6).clamp(1.3, 2.2);
    let stroke = Stroke::new(sw, color);

    match icon {
        UxIcon::Folder => {
            let pts = vec![
                p(0.12, 0.26),
                p(0.42, 0.26),
                p(0.50, 0.36),
                p(0.88, 0.36),
                p(0.88, 0.80),
                p(0.12, 0.80),
            ];
            painter.add(Shape::closed_line(pts, stroke));
        }
        UxIcon::FilePlus => {
            let outline = vec![
                p(0.22, 0.12),
                p(0.60, 0.12),
                p(0.80, 0.32),
                p(0.80, 0.88),
                p(0.22, 0.88),
            ];
            painter.add(Shape::closed_line(outline, stroke));
            painter.line_segment([p(0.58, 0.12), p(0.58, 0.34)], stroke);
            painter.line_segment([p(0.58, 0.34), p(0.80, 0.34)], stroke);
            painter.line_segment([p(0.50, 0.50), p(0.50, 0.74)], stroke);
            painter.line_segment([p(0.38, 0.62), p(0.62, 0.62)], stroke);
        }
        UxIcon::Refresh => {
            let c = rect.center();
            let r = rect.width() * 0.34;
            paint_arc_stroke(painter, c, r, -PI * 0.78, PI * 0.82, stroke);
            painter.line_segment([p(0.76, 0.18), p(0.78, 0.38)], stroke);
            painter.line_segment([p(0.58, 0.36), p(0.78, 0.38)], stroke);
        }
        UxIcon::Send => {
            let pts = vec![p(0.88, 0.14), p(0.12, 0.48), p(0.44, 0.58), p(0.54, 0.88)];
            painter.add(Shape::closed_line(pts, stroke));
            painter.line_segment([p(0.88, 0.14), p(0.44, 0.58)], stroke);
        }
        UxIcon::Sliders => {
            painter.line_segment([p(0.14, 0.28), p(0.86, 0.28)], stroke);
            painter.line_segment([p(0.14, 0.52), p(0.86, 0.52)], stroke);
            painter.line_segment([p(0.14, 0.76), p(0.86, 0.76)], stroke);
            let kr = (rect.width() * 0.11).max(1.8);
            painter.circle_filled(p(0.36, 0.28), kr, color);
            painter.circle_filled(p(0.66, 0.52), kr, color);
            painter.circle_filled(p(0.42, 0.76), kr, color);
        }
        UxIcon::Search => {
            let c = p(0.45, 0.45);
            let r = rect.width() * 0.28;
            painter.circle_stroke(c, r, stroke);
            painter.line_segment([p(0.66, 0.66), p(0.86, 0.86)], stroke);
        }
        UxIcon::Check => {
            painter.add(Shape::line(
                vec![p(0.20, 0.54), p(0.42, 0.76), p(0.82, 0.28)],
                Stroke::new((sw * 1.15).min(2.6), color),
            ));
        }
        UxIcon::AlertTriangle => {
            let tri = vec![p(0.50, 0.15), p(0.88, 0.83), p(0.12, 0.83)];
            painter.add(Shape::closed_line(tri, stroke));
            painter.line_segment([p(0.50, 0.40), p(0.50, 0.61)], stroke);
            painter.circle_filled(p(0.50, 0.72), (sw * 0.65).max(1.0), color);
        }
        UxIcon::AlertCircle => {
            painter.circle_stroke(rect.center(), rect.width() * 0.38, stroke);
            painter.line_segment([p(0.50, 0.30), p(0.50, 0.56)], stroke);
            painter.circle_filled(p(0.50, 0.70), (sw * 0.65).max(1.0), color);
        }
        UxIcon::Info => {
            painter.circle_stroke(rect.center(), rect.width() * 0.38, stroke);
            painter.circle_filled(p(0.50, 0.32), (sw * 0.65).max(1.0), color);
            painter.line_segment([p(0.50, 0.46), p(0.50, 0.72)], stroke);
        }
        UxIcon::Close => {
            painter.line_segment([p(0.24, 0.24), p(0.76, 0.76)], stroke);
            painter.line_segment([p(0.76, 0.24), p(0.24, 0.76)], stroke);
        }
        UxIcon::ChevronLeft => {
            painter.add(Shape::line(
                vec![p(0.62, 0.22), p(0.34, 0.50), p(0.62, 0.78)],
                stroke,
            ));
        }
        UxIcon::ChevronRight => {
            painter.add(Shape::line(
                vec![p(0.38, 0.22), p(0.66, 0.50), p(0.38, 0.78)],
                stroke,
            ));
        }
        UxIcon::ChevronDown => {
            painter.add(Shape::line(
                vec![p(0.22, 0.38), p(0.50, 0.66), p(0.78, 0.38)],
                stroke,
            ));
        }
        UxIcon::Undo => {
            painter.add(Shape::line(
                vec![p(0.36, 0.22), p(0.16, 0.40), p(0.36, 0.58)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![
                    p(0.18, 0.40),
                    p(0.64, 0.40),
                    p(0.78, 0.47),
                    p(0.82, 0.60),
                    p(0.76, 0.74),
                    p(0.62, 0.80),
                    p(0.42, 0.80),
                ],
                stroke,
            ));
        }
        UxIcon::ExternalLink => {
            painter.add(Shape::line(
                vec![
                    p(0.48, 0.22),
                    p(0.18, 0.22),
                    p(0.18, 0.82),
                    p(0.78, 0.82),
                    p(0.78, 0.52),
                ],
                stroke,
            ));
            painter.line_segment([p(0.46, 0.54), p(0.84, 0.16)], stroke);
            painter.add(Shape::line(
                vec![p(0.60, 0.16), p(0.84, 0.16), p(0.84, 0.40)],
                stroke,
            ));
        }
        UxIcon::Upload => {
            painter.line_segment([p(0.50, 0.66), p(0.50, 0.18)], stroke);
            painter.add(Shape::line(
                vec![p(0.28, 0.40), p(0.50, 0.18), p(0.72, 0.40)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![p(0.18, 0.62), p(0.18, 0.80), p(0.82, 0.80), p(0.82, 0.62)],
                stroke,
            ));
        }
        UxIcon::UserPlus => {
            painter.circle_stroke(p(0.38, 0.32), rect.width() * 0.16, stroke);
            painter.add(Shape::line(
                vec![
                    p(0.14, 0.82),
                    p(0.18, 0.66),
                    p(0.30, 0.58),
                    p(0.46, 0.58),
                    p(0.58, 0.66),
                    p(0.62, 0.82),
                ],
                stroke,
            ));
            painter.line_segment([p(0.78, 0.36), p(0.78, 0.62)], stroke);
            painter.line_segment([p(0.65, 0.49), p(0.91, 0.49)], stroke);
        }
        UxIcon::Trash => {
            painter.line_segment([p(0.18, 0.28), p(0.82, 0.28)], stroke);
            painter.add(Shape::line(
                vec![p(0.38, 0.28), p(0.38, 0.16), p(0.62, 0.16), p(0.62, 0.28)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![p(0.26, 0.28), p(0.30, 0.84), p(0.70, 0.84), p(0.74, 0.28)],
                stroke,
            ));
            painter.line_segment([p(0.43, 0.44), p(0.43, 0.70)], stroke);
            painter.line_segment([p(0.57, 0.44), p(0.57, 0.70)], stroke);
        }
        UxIcon::Eye => {
            painter.add(Shape::line(
                vec![
                    p(0.10, 0.50),
                    p(0.26, 0.30),
                    p(0.50, 0.24),
                    p(0.74, 0.30),
                    p(0.90, 0.50),
                    p(0.74, 0.70),
                    p(0.50, 0.76),
                    p(0.26, 0.70),
                    p(0.10, 0.50),
                ],
                stroke,
            ));
            painter.circle_stroke(p(0.50, 0.50), rect.width() * 0.13, stroke);
        }
        UxIcon::EyeOff => {
            painter.add(Shape::line(
                vec![
                    p(0.10, 0.50),
                    p(0.28, 0.30),
                    p(0.50, 0.25),
                    p(0.72, 0.30),
                    p(0.90, 0.50),
                ],
                stroke,
            ));
            painter.add(Shape::line(
                vec![
                    p(0.14, 0.56),
                    p(0.30, 0.72),
                    p(0.50, 0.76),
                    p(0.70, 0.72),
                    p(0.86, 0.56),
                ],
                stroke,
            ));
            painter.line_segment([p(0.18, 0.18), p(0.82, 0.82)], stroke);
        }
        UxIcon::Clipboard => {
            let clip = vec![p(0.36, 0.14), p(0.64, 0.14), p(0.64, 0.28), p(0.36, 0.28)];
            painter.add(Shape::closed_line(clip, stroke));
            let board = vec![
                p(0.36, 0.22),
                p(0.20, 0.22),
                p(0.20, 0.86),
                p(0.80, 0.86),
                p(0.80, 0.22),
                p(0.64, 0.22),
            ];
            painter.add(Shape::line(board, stroke));
            painter.line_segment([p(0.34, 0.48), p(0.66, 0.48)], stroke);
            painter.line_segment([p(0.34, 0.66), p(0.58, 0.66)], stroke);
        }
        UxIcon::Download => {
            painter.line_segment([p(0.50, 0.16), p(0.50, 0.64)], stroke);
            painter.add(Shape::line(
                vec![p(0.28, 0.44), p(0.50, 0.66), p(0.72, 0.44)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![p(0.18, 0.64), p(0.18, 0.82), p(0.82, 0.82), p(0.82, 0.64)],
                stroke,
            ));
        }
        UxIcon::Shield => {
            let pts = vec![
                p(0.50, 0.12),
                p(0.84, 0.26),
                p(0.82, 0.56),
                p(0.50, 0.88),
                p(0.18, 0.56),
                p(0.16, 0.26),
            ];
            painter.add(Shape::closed_line(pts, stroke));
            painter.add(Shape::line(
                vec![p(0.35, 0.52), p(0.46, 0.63), p(0.66, 0.38)],
                stroke,
            ));
        }
        UxIcon::History => {
            let c = rect.center();
            let r = rect.width() * 0.34;
            paint_arc_stroke(painter, c, r, -PI * 0.65, PI * 1.15, stroke);
            painter.line_segment([p(0.16, 0.22), p(0.18, 0.42)], stroke);
            painter.line_segment([p(0.18, 0.42), p(0.36, 0.36)], stroke);
            painter.line_segment([p(0.50, 0.32), p(0.50, 0.52)], stroke);
            painter.line_segment([p(0.50, 0.52), p(0.64, 0.60)], stroke);
        }
        UxIcon::CloudSync => {
            // Geometric cloud outline with upward sync arrow
            let cloud = vec![
                p(0.28, 0.72),
                p(0.18, 0.70),
                p(0.13, 0.60),
                p(0.16, 0.48),
                p(0.26, 0.43),
                p(0.32, 0.28),
                p(0.47, 0.20),
                p(0.63, 0.24),
                p(0.71, 0.38),
                p(0.82, 0.43),
                p(0.87, 0.55),
                p(0.83, 0.68),
                p(0.72, 0.72),
            ];
            painter.add(Shape::line(cloud, stroke));
            painter.line_segment([p(0.50, 0.84), p(0.50, 0.48)], stroke);
            painter.add(Shape::line(
                vec![p(0.37, 0.60), p(0.50, 0.47), p(0.63, 0.60)],
                stroke,
            ));
        }
        UxIcon::FrostGlass => {
            // Crisp geometric frosted glass pane with diagonal specular sheen lines
            let pane = rect.shrink(rect.width() * 0.14);
            painter.rect_stroke(pane, CornerRadius::same(3), stroke, StrokeKind::Inside);
            painter.line_segment([p(0.28, 0.56), p(0.56, 0.28)], stroke);
            painter.line_segment([p(0.46, 0.72), p(0.72, 0.46)], stroke);
            painter.circle_filled(p(0.33, 0.33), (sw * 0.62).max(1.0), color);
        }
    }
}

fn paint_arc_stroke(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    stroke: Stroke,
) {
    let steps = 20usize;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start_angle + (end_angle - start_angle) * (i as f32 / steps as f32);
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    painter.add(Shape::line(pts, stroke));
}

pub fn paint_progress_ring(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    progress: f32,
    track: Color32,
    fill: Color32,
    width: f32,
) {
    painter.circle_stroke(center, radius, Stroke::new(width, track));
    let p = progress.clamp(0.0, 1.0);
    if p > 0.005 {
        paint_arc_stroke(
            painter,
            center,
            radius,
            -FRAC_PI_2,
            -FRAC_PI_2 + TAU * p,
            Stroke::new(width, fill),
        );
    }
}

pub fn paint_spinner(painter: &Painter, center: Pos2, radius: f32, color: Color32, time: f64) {
    let track = with_scaled_alpha(color, 72);
    painter.circle_stroke(center, radius, Stroke::new(2.0_f32, track));
    let start = ((time * 5.2) % (TAU as f64)) as f32;
    paint_arc_stroke(
        painter,
        center,
        radius,
        start,
        start + PI * 0.72,
        Stroke::new(2.2_f32, color),
    );
}

// ---------------------------------------------------------------------------
// #416 Segmented Pill Tabs with sliding animated thumb
// ---------------------------------------------------------------------------

pub struct SegTab<'a> {
    pub label: &'a str,
    pub count: Option<usize>,
}

pub fn ux_segmented_tabs(
    ui: &mut Ui,
    id_salt: impl Hash,
    tabs: &[SegTab<'_>],
    selected: &mut usize,
    t: &UxTokens,
    reduced_motion: bool,
) -> bool {
    if tabs.is_empty() {
        return false;
    }
    let cur = (*selected).min(tabs.len() - 1);
    let base_id = ui.make_persistent_id(id_salt);
    let pad = 4.0;
    let tab_h = 30.0;
    let gap = 2.0;

    // Measure each tab
    let mut tab_widths = Vec::with_capacity(tabs.len());
    for tab in tabs {
        let lbl_galley =
            ui.painter()
                .layout_no_wrap(tab.label.to_string(), t.semibold_font(12.5), t.ink);
        let mut w = lbl_galley.size().x + 22.0;
        if let Some(c) = tab.count {
            let cnt_galley =
                ui.painter()
                    .layout_no_wrap(c.to_string(), t.semibold_font(10.5), t.ink_2);
            w += cnt_galley.size().x + 16.0;
        }
        tab_widths.push(w.max(66.0));
    }

    let total_w =
        pad * 2.0 + tab_widths.iter().sum::<f32>() + gap * (tabs.len().saturating_sub(1) as f32);
    let total_h = tab_h + pad * 2.0;

    let (rail_rect, rail_resp) =
        ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click());

    // Compute per-tab rects
    let mut rects = Vec::with_capacity(tabs.len());
    let mut cursor_x = rail_rect.left() + pad;
    for w in &tab_widths {
        let r = Rect::from_min_size(
            Pos2::new(cursor_x, rail_rect.top() + pad),
            Vec2::new(*w, tab_h),
        );
        rects.push(r);
        cursor_x += *w + gap;
    }

    // Handle pointer clicks & keyboard arrows when focused
    let mut changed = false;
    let mut hovered_idx = None;
    if let Some(pointer) = rail_resp.hover_pos() {
        for (i, r) in rects.iter().enumerate() {
            if r.contains(pointer) {
                hovered_idx = Some(i);
                break;
            }
        }
    }
    if rail_resp.clicked() {
        if let Some(i) = hovered_idx {
            if i != cur {
                *selected = i;
                changed = true;
            }
        }
    }
    if rail_resp.has_focus() {
        let n = tabs.len();
        let next = ui.input(|inp| {
            if inp.key_pressed(egui::Key::ArrowRight) {
                Some((cur + 1) % n)
            } else if inp.key_pressed(egui::Key::ArrowLeft) {
                Some((cur + n - 1) % n)
            } else if inp.key_pressed(egui::Key::Home) {
                Some(0)
            } else if inp.key_pressed(egui::Key::End) {
                Some(n - 1)
            } else {
                None
            }
        });
        if let Some(to) = next {
            if to != cur {
                *selected = to;
                changed = true;
            }
        }
    }

    let active_idx = (*selected).min(tabs.len() - 1);
    let target_rect = rects[active_idx];
    let target_l = target_rect.left() - rail_rect.left();
    let target_r = target_rect.right() - rail_rect.left();

    // Jelly-like asymmetric edge timing from #416 (leading edge slightly quicker than trailing)
    let prev_idx: usize = ui.ctx().memory_mut(|m| {
        let id = base_id.with("prev_idx");
        let prev = m.data.get_temp::<usize>(id).unwrap_or(active_idx);
        m.data.insert_temp(id, active_idx);
        prev
    });
    let dir = active_idx.cmp(&prev_idx);
    let (dur_l, dur_r) = match dir {
        std::cmp::Ordering::Greater => (0.24, 0.16),
        std::cmp::Ordering::Less => (0.16, 0.24),
        std::cmp::Ordering::Equal => (0.20, 0.20),
    };

    let anim_l = ui.ctx().animate_value_with_time(
        base_id.with("thumb_l"),
        target_l,
        anim_time(dur_l, reduced_motion),
    );
    let anim_r = ui.ctx().animate_value_with_time(
        base_id.with("thumb_r"),
        target_r,
        anim_time(dur_r, reduced_motion),
    );

    let painter = ui.painter();
    // Rail background + stroke
    painter.rect_filled(rail_rect, CornerRadius::same(11), t.surface_2);
    painter.rect_stroke(
        rail_rect,
        CornerRadius::same(11),
        Stroke::new(1.0_f32, t.line),
        StrokeKind::Inside,
    );

    // Floating active thumb with soft drop shadow
    let thumb_rect = Rect::from_min_max(
        Pos2::new(rail_rect.left() + anim_l, rail_rect.top() + pad),
        Pos2::new(rail_rect.left() + anim_r, rail_rect.bottom() - pad),
    );
    let shadow_rect = thumb_rect.translate(Vec2::new(0.0, 1.5));
    painter.rect_filled(shadow_rect, CornerRadius::same(8), t.shadow_soft);
    painter.rect_filled(thumb_rect, CornerRadius::same(8), t.surface);
    painter.rect_stroke(
        thumb_rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, t.line),
        StrokeKind::Inside,
    );

    // Paint tab labels and optional count pills
    for (i, (tab, r)) in tabs.iter().zip(rects.iter()).enumerate() {
        let is_active = i == active_idx;
        let is_hov = hovered_idx == Some(i);
        let text_color = if is_active {
            t.ink
        } else if is_hov {
            t.ink_2
        } else {
            t.ink_3
        };

        let lbl_font = if is_active {
            t.semibold_font(12.5)
        } else {
            regular_font(12.5)
        };
        let lbl_galley = painter.layout_no_wrap(tab.label.to_string(), lbl_font, text_color);

        if let Some(count) = tab.count {
            let cnt_color = if is_active { t.ink } else { t.ink_2 };
            let cnt_bg = if is_active { t.surface_2 } else { t.surface_3 };
            let cnt_galley =
                painter.layout_no_wrap(count.to_string(), t.semibold_font(10.5), cnt_color);
            let pill_w = (cnt_galley.size().x + 10.0).max(19.0);
            let pill_h = 17.0;
            let content_w = lbl_galley.size().x + 6.0 + pill_w;
            let start_x = r.center().x - content_w * 0.5;

            painter.galley(
                Pos2::new(start_x, r.center().y - lbl_galley.size().y * 0.5),
                lbl_galley,
                text_color,
            );
            let pill_rect = Rect::from_min_size(
                Pos2::new(start_x + content_w - pill_w, r.center().y - pill_h * 0.5),
                Vec2::new(pill_w, pill_h),
            );
            painter.rect_filled(pill_rect, CornerRadius::same(9), cnt_bg);
            painter.galley(
                Pos2::new(
                    pill_rect.center().x - cnt_galley.size().x * 0.5,
                    pill_rect.center().y - cnt_galley.size().y * 0.5,
                ),
                cnt_galley,
                cnt_color,
            );
        } else {
            painter.galley(
                Pos2::new(
                    r.center().x - lbl_galley.size().x * 0.5,
                    r.center().y - lbl_galley.size().y * 0.5,
                ),
                lbl_galley,
                text_color,
            );
        }
    }

    if rail_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    changed
}

// ---------------------------------------------------------------------------
// #447 Day-night dark mode switch (58 x 28 self-contained sky pill)
// ---------------------------------------------------------------------------

pub fn ux_day_night_switch(
    ui: &mut Ui,
    is_dark: &mut bool,
    t: &UxTokens,
    reduced_motion: bool,
) -> Response {
    let desired = Vec2::new(58.0, 28.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *is_dark = !*is_dark;
        resp.mark_changed();
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let k = ui.ctx().animate_bool_with_time(
        resp.id.with("day_night_k"),
        *is_dark,
        anim_time(0.32, reduced_motion),
    );
    let draw_rect = if resp.is_pointer_button_down_on() {
        scale_rect_center(rect, 0.96)
    } else {
        rect
    };

    let radius = CornerRadius::same(14);
    let painter = ui.painter();

    // Sky fill (self-contained day #4FA8F7 -> night #1B2054)
    let sky_color = lerp_color(
        Color32::from_rgb(0x4F, 0xA8, 0xF7),
        Color32::from_rgb(0x1B, 0x20, 0x54),
        k,
    );
    painter.rect_filled(draw_rect, radius, sky_color);

    // Clipped interior artwork
    let clipped = painter.with_clip_rect(draw_rect);

    // Subtle upper-sky tint band
    let top_tint = lerp_color(
        Color32::from_rgba_unmultiplied(0x2E, 0x84, 0xDC, 120),
        Color32::from_rgba_unmultiplied(0x11, 0x14, 0x3A, 150),
        k,
    );
    let top_half = Rect::from_min_max(
        draw_rect.min,
        Pos2::new(draw_rect.right(), draw_rect.center().y),
    );
    clipped.rect_filled(top_half, CornerRadius::ZERO, top_tint);

    // Knob center glides x + 14 -> x + 44 (22x22 knob at x+3 -> x+33)
    let knob_r = 11.0;
    let knob_x = draw_rect.left() + 3.0 + knob_r + k * 30.0;
    let knob_center = Pos2::new(knob_x, draw_rect.center().y);

    // 2 subtle concentric white alpha halo circles around knob
    clipped.circle_filled(
        knob_center,
        16.5,
        Color32::from_rgba_unmultiplied(255, 255, 255, 30),
    );
    clipped.circle_filled(
        knob_center,
        22.5,
        Color32::from_rgba_unmultiplied(255, 255, 255, 18),
    );

    // Clouds on lower-right that sink down as k -> 1.0
    let cloud_sink = k * 22.0;
    let cloud_back = Color32::from_rgba_unmultiplied(0xCF, 0xE7, 0xFF, ((1.0 - k) * 235.0) as u8);
    let cloud_front = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, ((1.0 - k) * 255.0) as u8);
    if k < 0.98 {
        for (ox, oy, r) in [(32.0, 22.0, 6.5), (41.0, 19.0, 7.2), (50.0, 21.0, 6.8)] {
            clipped.circle_filled(
                Pos2::new(draw_rect.left() + ox, draw_rect.top() + oy + cloud_sink),
                r,
                cloud_back,
            );
        }
        for (ox, oy, r) in [
            (28.0, 26.5, 6.0),
            (37.0, 24.5, 6.8),
            (46.0, 25.0, 7.0),
            (54.0, 24.0, 6.5),
        ] {
            clipped.circle_filled(
                Pos2::new(draw_rect.left() + ox, draw_rect.top() + oy + cloud_sink),
                r,
                cloud_front,
            );
        }
    }

    // Stars on the left that drop in as k -> 1.0
    if k > 0.05 {
        let star_drop = (1.0 - k) * 14.0;
        let star_alpha = (k * 245.0).round() as u8;
        let star_col = Color32::from_rgba_unmultiplied(255, 255, 255, star_alpha);
        // 4-point sparkles
        for (sx, sy, sz) in [(10.5, 8.5, 2.6), (22.0, 11.5, 2.0), (14.5, 19.5, 2.2)] {
            let c = Pos2::new(draw_rect.left() + sx, draw_rect.top() + sy - star_drop);
            clipped.line_segment(
                [Pos2::new(c.x - sz, c.y), Pos2::new(c.x + sz, c.y)],
                Stroke::new(1.1_f32, star_col),
            );
            clipped.line_segment(
                [Pos2::new(c.x, c.y - sz), Pos2::new(c.x, c.y + sz)],
                Stroke::new(1.1_f32, star_col),
            );
        }
        // Star dots
        for (sx, sy, sr) in [(6.5, 15.5, 1.0), (18.5, 6.5, 0.9), (26.5, 20.0, 1.0)] {
            clipped.circle_filled(
                Pos2::new(draw_rect.left() + sx, draw_rect.top() + sy - star_drop),
                sr,
                star_col,
            );
        }
    }

    // Knob shadow + sun -> moon morph
    clipped.circle_filled(
        knob_center + Vec2::new(0.0, 1.2),
        knob_r,
        Color32::from_rgba_unmultiplied(0, 0, 0, 60),
    );
    let knob_fill = lerp_color(
        Color32::from_rgb(0xFF, 0xC2, 0x1F),
        Color32::from_rgb(0xD6, 0xD3, 0xE6),
        k,
    );
    let knob_rim = lerp_color(
        Color32::from_rgb(0xFF, 0xE2, 0x7A),
        Color32::from_rgb(0xF4, 0xF3, 0xFA),
        k,
    );
    clipped.circle_filled(knob_center, knob_r, knob_fill);
    clipped.circle_filled(
        knob_center + Vec2::new(-2.2, -2.2),
        knob_r * 0.52,
        with_scaled_alpha(knob_rim, 110),
    );

    // 3 subtle moon craters (#A9A4C4)
    if k > 0.15 {
        let crater_a = ((k - 0.15) / 0.85 * 225.0).clamp(0.0, 225.0) as u8;
        let crater_col = Color32::from_rgba_unmultiplied(0xA9, 0xA4, 0xC4, crater_a);
        clipped.circle_filled(knob_center + Vec2::new(-3.2, -2.2), 2.5, crater_col);
        clipped.circle_filled(knob_center + Vec2::new(3.0, 2.8), 3.0, crater_col);
        clipped.circle_filled(knob_center + Vec2::new(2.8, -4.0), 1.5, crater_col);
    }

    // Crisp outer rim
    let rim_col = if resp.hovered() {
        t.accent
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 40)
    };
    painter.rect_stroke(
        draw_rect,
        radius,
        Stroke::new(1.0_f32, rim_col),
        StrokeKind::Inside,
    );

    resp.on_hover_text("Ganti tema Terang / Gelap (mempertahankan mode Solid / Kaca Blur)")
}

// ---------------------------------------------------------------------------
// #433 Checkbox, Radio, and Switch
// ---------------------------------------------------------------------------

pub fn ux_checkbox(
    ui: &mut Ui,
    checked: &mut bool,
    enabled: bool,
    t: &UxTokens,
    reduced_motion: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::splat(18.0), sense);
    if enabled && resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let k = ui.ctx().animate_bool_with_time(
        resp.id.with("cb_k"),
        *checked,
        anim_time(0.16, reduced_motion),
    );
    let draw_rect = if enabled && resp.is_pointer_button_down_on() {
        scale_rect_center(rect, 0.90)
    } else {
        rect
    };

    let base_bg = if t.is_dark { t.surface_2 } else { t.surface };
    let ink_on_active = if t.is_dark {
        Color32::from_rgb(0x0C, 0x0E, 0x13)
    } else {
        Color32::WHITE
    };
    let mut fill = lerp_color(base_bg, t.ink, k);
    let mut stroke_col = if enabled && resp.hovered() {
        t.accent
    } else if *checked {
        t.ink
    } else {
        t.line_2
    };
    if !enabled {
        fill = if *checked {
            with_scaled_alpha(fill, 130)
        } else {
            t.surface_2
        };
        stroke_col = t.line;
    }

    let painter = ui.painter();
    painter.rect_filled(draw_rect, CornerRadius::same(5), fill);
    painter.rect_stroke(
        draw_rect,
        CornerRadius::same(5),
        Stroke::new(1.6_f32, stroke_col),
        StrokeKind::Inside,
    );

    if k > 0.08 {
        let check_col = if enabled {
            with_scaled_alpha(ink_on_active, (k * 255.0) as u8)
        } else {
            with_scaled_alpha(ink_on_active, 130)
        };
        paint_icon(painter, draw_rect.shrink(2.0), UxIcon::Check, check_col);
    }

    resp
}

pub fn ux_radio(
    ui: &mut Ui,
    selected: bool,
    label: &str,
    t: &UxTokens,
    reduced_motion: bool,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), regular_font(13.0), t.ink);
    let circle_d = 18.0;
    let gap = 9.0;
    let total_size = Vec2::new(circle_d + gap + galley.size().x, galley.size().y.max(22.0));
    let (rect, resp) = ui.allocate_exact_size(total_size, Sense::click());

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let k = ui.ctx().animate_bool_with_time(
        resp.id.with("rd_k"),
        selected,
        anim_time(0.18, reduced_motion),
    );
    let press_scale = if resp.is_pointer_button_down_on() {
        0.90
    } else {
        1.0
    };
    let center = Pos2::new(rect.left() + circle_d * 0.5, rect.center().y);
    let r = (circle_d * 0.5) * press_scale;

    let base_bg = if t.is_dark { t.surface_2 } else { t.surface };
    let ink_on_active = if t.is_dark {
        Color32::from_rgb(0x0C, 0x0E, 0x13)
    } else {
        Color32::WHITE
    };
    let fill = lerp_color(base_bg, t.ink, k);
    let border = if resp.hovered() {
        t.accent
    } else if selected {
        t.ink
    } else {
        t.line_2
    };

    let painter = ui.painter();
    painter.circle_filled(center, r, fill);
    painter.circle_stroke(center, r, Stroke::new(1.6_f32, border));
    if k > 0.05 {
        painter.circle_filled(center, 4.0 * k * press_scale, ink_on_active);
    }
    painter.galley(
        Pos2::new(
            rect.left() + circle_d + gap,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        t.ink,
    );

    resp
}

pub fn ux_switch(
    ui: &mut Ui,
    on: &mut bool,
    label: &str,
    enabled: bool,
    t: &UxTokens,
    reduced_motion: bool,
) -> Response {
    let track_size = Vec2::new(40.0, 22.0);
    let galley = if label.is_empty() {
        None
    } else {
        let col = if enabled { t.ink } else { t.ink_3 };
        Some(
            ui.painter()
                .layout_no_wrap(label.to_string(), regular_font(12.5), col),
        )
    };
    let gap = if galley.is_some() { 9.0 } else { 0.0 };
    let total_w = track_size.x + gap + galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
    let total_h = track_size
        .y
        .max(galley.as_ref().map(|g| g.size().y).unwrap_or(0.0));

    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(total_w, total_h), sense);
    if enabled && resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let k =
        ui.ctx()
            .animate_bool_with_time(resp.id.with("sw_k"), *on, anim_time(0.22, reduced_motion));
    let pressed = enabled && resp.is_pointer_button_down_on();
    let stretch = ui.ctx().animate_bool_with_time(
        resp.id.with("sw_press"),
        pressed,
        anim_time(0.12, reduced_motion),
    );

    let track_rect = Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - track_size.y * 0.5),
        track_size,
    );
    let (off_track, on_track, off_thumb, on_thumb, on_border) = if t.is_dark {
        (
            t.surface_2,
            Color32::from_rgb(0x4E, 0x5B, 0x73),
            Color32::from_rgb(0x94, 0xA3, 0xB8),
            Color32::WHITE,
            Color32::from_rgb(0x74, 0x84, 0x9E),
        )
    } else {
        (t.surface_3, t.ink, Color32::WHITE, Color32::WHITE, t.ink)
    };
    let mut track_fill = lerp_color(off_track, on_track, k);
    if !enabled {
        track_fill = with_scaled_alpha(track_fill, 120);
    }
    let track_border = if enabled && resp.hovered() {
        t.accent
    } else if *on {
        on_border
    } else {
        t.line_2
    };

    let painter = ui.painter();
    painter.rect_filled(track_rect, CornerRadius::same(11), track_fill);
    painter.rect_stroke(
        track_rect,
        CornerRadius::same(11),
        Stroke::new(1.0_f32, track_border),
        StrokeKind::Inside,
    );

    // Thumb: 16x16 normally, widens to 20px when pressed (anchored on its current side like #433)
    let thumb_h = 16.0;
    let thumb_w = 16.0 + stretch * 4.0;
    let pad = 3.0;
    let travel = track_size.x - pad * 2.0 - thumb_w;
    let thumb_x = track_rect.left() + pad + k * travel;
    let thumb_rect = Rect::from_min_size(
        Pos2::new(thumb_x, track_rect.center().y - thumb_h * 0.5),
        Vec2::new(thumb_w, thumb_h),
    );
    let thumb_fill = lerp_color(off_thumb, on_thumb, k);

    painter.rect_filled(
        thumb_rect.translate(Vec2::new(0.0, 1.0)),
        CornerRadius::same(8),
        Color32::from_rgba_unmultiplied(0, 0, 0, 48),
    );
    painter.rect_filled(thumb_rect, CornerRadius::same(8), thumb_fill);

    if let Some(g) = galley {
        let col = if enabled { t.ink } else { t.ink_3 };
        painter.galley(
            Pos2::new(track_rect.right() + gap, rect.center().y - g.size().y * 0.5),
            g,
            col,
        );
    }

    resp
}

// ---------------------------------------------------------------------------
// #432 File type badge, dashed rounded dropzone border, and kbd badges
// ---------------------------------------------------------------------------

pub fn file_type_tag(filename: &str) -> (&'static str, Color32) {
    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => ("PDF", Color32::from_rgb(0xBE, 0x12, 0x3C)),
        "jpg" | "jpeg" => ("JPG", Color32::from_rgb(0x1D, 0x4E, 0xD8)),
        "png" => ("PNG", Color32::from_rgb(0x0F, 0x76, 0x6E)),
        _ => ("DOC", Color32::from_rgb(0x47, 0x55, 0x69)),
    }
}

pub fn ux_file_type_badge(ui: &mut Ui, filename: &str, t: &UxTokens) {
    let (label, color) = file_type_tag(filename);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 18.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(5), color);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        t.semibold_font(9.5),
        Color32::WHITE,
    );
}

pub fn paint_mini_doc_badge(
    painter: &Painter,
    center: Pos2,
    tag: &str,
    tag_color: Color32,
    t: &UxTokens,
) {
    let doc_rect = Rect::from_center_size(center, Vec2::new(32.0, 38.0));
    let paper = if t.is_dark { t.surface_2 } else { t.surface };
    painter.rect_filled(doc_rect, CornerRadius::same(6), paper);
    painter.rect_stroke(
        doc_rect,
        CornerRadius::same(6),
        Stroke::new(1.2_f32, t.line_2),
        StrokeKind::Inside,
    );
    // Folded corner hint
    let fold = Rect::from_min_max(
        Pos2::new(doc_rect.right() - 9.0, doc_rect.top() + 1.0),
        Pos2::new(doc_rect.right() - 1.0, doc_rect.top() + 9.0),
    );
    painter.rect_filled(fold, CornerRadius::same(2), t.surface_3);
    // Two text lines
    painter.line_segment(
        [
            Pos2::new(doc_rect.left() + 6.0, doc_rect.top() + 13.0),
            Pos2::new(doc_rect.right() - 9.0, doc_rect.top() + 13.0),
        ],
        Stroke::new(1.8_f32, t.line_2),
    );
    painter.line_segment(
        [
            Pos2::new(doc_rect.left() + 6.0, doc_rect.top() + 18.0),
            Pos2::new(doc_rect.right() - 6.0, doc_rect.top() + 18.0),
        ],
        Stroke::new(1.8_f32, t.line_2),
    );
    // Colored format pill
    let pill = Rect::from_min_size(
        Pos2::new(doc_rect.left() - 3.0, doc_rect.bottom() - 15.0),
        Vec2::new(28.0, 12.0),
    );
    painter.rect_filled(pill, CornerRadius::same(3), tag_color);
    painter.text(
        pill.center(),
        Align2::CENTER_CENTER,
        tag,
        t.semibold_font(8.0),
        Color32::WHITE,
    );
}

pub fn paint_dashed_rounded_rect(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    stroke: Stroke,
    dash_len: f32,
    gap_len: f32,
) {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let mut pts = Vec::with_capacity(96);
    let corner_steps = 8usize;

    // Top-right corner
    let tr = Pos2::new(rect.right() - r, rect.top() + r);
    for i in 0..=corner_steps {
        let a = -FRAC_PI_2 + FRAC_PI_2 * (i as f32 / corner_steps as f32);
        pts.push(Pos2::new(tr.x + r * a.cos(), tr.y + r * a.sin()));
    }
    // Bottom-right corner
    let br = Pos2::new(rect.right() - r, rect.bottom() - r);
    for i in 0..=corner_steps {
        let a = FRAC_PI_2 * (i as f32 / corner_steps as f32);
        pts.push(Pos2::new(br.x + r * a.cos(), br.y + r * a.sin()));
    }
    // Bottom-left corner
    let bl = Pos2::new(rect.left() + r, rect.bottom() - r);
    for i in 0..=corner_steps {
        let a = FRAC_PI_2 + FRAC_PI_2 * (i as f32 / corner_steps as f32);
        pts.push(Pos2::new(bl.x + r * a.cos(), bl.y + r * a.sin()));
    }
    // Top-left corner
    let tl = Pos2::new(rect.left() + r, rect.top() + r);
    for i in 0..=corner_steps {
        let a = PI + FRAC_PI_2 * (i as f32 / corner_steps as f32);
        pts.push(Pos2::new(tl.x + r * a.cos(), tl.y + r * a.sin()));
    }
    pts.push(pts[0]);

    let period = (dash_len + gap_len).max(1.0);
    let mut dist = 0.0_f32;
    let mut current_dash: Vec<Pos2> = Vec::new();

    for seg in pts.windows(2) {
        let a = seg[0];
        let b = seg[1];
        let seg_len = a.distance(b);
        if seg_len < 0.001 {
            continue;
        }
        let dir = (b - a) / seg_len;
        let mut s = 0.0_f32;
        while s < seg_len {
            let phase = dist % period;
            let in_dash = phase < dash_len;
            let remain_in_phase = if in_dash {
                dash_len - phase
            } else {
                period - phase
            };
            let step = remain_in_phase.min(seg_len - s);
            let p0 = a + dir * s;
            let p1 = a + dir * (s + step);
            if in_dash {
                if current_dash.is_empty() {
                    current_dash.push(p0);
                }
                current_dash.push(p1);
            } else if current_dash.len() >= 2 {
                painter.add(Shape::line(std::mem::take(&mut current_dash), stroke));
            } else {
                current_dash.clear();
            }
            s += step;
            dist += step;
        }
    }
    if current_dash.len() >= 2 {
        painter.add(Shape::line(current_dash, stroke));
    }
}

pub fn ux_kbd_badge(ui: &mut Ui, key: &str, desc: &str, t: &UxTokens) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        egui::Frame::new()
            .fill(t.surface_2)
            .stroke(Stroke::new(1.0_f32, t.line_2))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(7, 2))
            .show(ui, |ui| {
                ui.label(mono(key, 11.0, t.ink));
            });
        ui.label(regular(desc, 11.5, t.ink_2));
    });
}

// ---------------------------------------------------------------------------
// #273 Icon Button & Key-Value Summary Tile
// ---------------------------------------------------------------------------

pub fn ux_icon_button(
    ui: &mut Ui,
    icon: UxIcon,
    size: f32,
    enabled: bool,
    tooltip: &str,
    t: &UxTokens,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let draw_rect = if enabled && resp.is_pointer_button_down_on() {
        scale_rect_center(rect, 0.93)
    } else {
        rect
    };

    let bg = if !enabled {
        with_scaled_alpha(t.surface_2, 140)
    } else if resp.hovered() {
        t.surface_3
    } else {
        t.surface_2
    };
    let fg = if !enabled {
        with_scaled_alpha(t.ink_3, 100)
    } else if resp.hovered() {
        t.ink
    } else {
        t.ink_2
    };

    let painter = ui.painter();
    painter.rect_filled(draw_rect, CornerRadius::same(8), bg);
    painter.rect_stroke(
        draw_rect,
        CornerRadius::same(8),
        Stroke::new(
            1.0_f32,
            if enabled && resp.hovered() {
                t.line_2
            } else {
                t.line
            },
        ),
        StrokeKind::Inside,
    );
    paint_icon(painter, draw_rect.shrink(size * 0.25), icon, fg);

    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

pub fn ux_kv_tile(ui: &mut Ui, label: &str, value: &str, value_color: Color32, t: &UxTokens) {
    egui::Frame::new()
        .fill(t.surface_2)
        .stroke(Stroke::new(1.0_f32, t.line))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(t.semibold(label, 9.8, t.ink_3));
            ui.add_space(1.5);
            ui.label(t.semibold(value, 12.2, value_color));
        });
}

// ---------------------------------------------------------------------------
// Semantic Status Pill Badge (6px dot + SemiBold label)
// ---------------------------------------------------------------------------

pub fn ux_status_pill(
    ui: &mut Ui,
    label: &str,
    fg: Color32,
    bg: Color32,
    dot: Color32,
    t: &UxTokens,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), t.semibold_font(10.8), fg);
    let pad_x = 8.0;
    let dot_d = 6.0;
    let gap = 5.0;
    let w = pad_x * 2.0 + dot_d + gap + galley.size().x;
    let h = 22.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(11), bg);
    painter.circle_filled(
        Pos2::new(rect.left() + pad_x + dot_d * 0.5, rect.center().y),
        dot_d * 0.5,
        dot,
    );
    painter.galley(
        Pos2::new(
            rect.left() + pad_x + dot_d + gap,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    resp
}

// ---------------------------------------------------------------------------
// #438 Tactile Button with optional icon, status dot, press squish & spinner
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UxButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub struct UxButton<'a> {
    pub label: &'a str,
    pub variant: UxButtonVariant,
    pub icon: Option<UxIcon>,
    pub dot_color: Option<Color32>,
    pub busy: bool,
    pub enabled: bool,
    pub min_size: Vec2,
    pub corner_radius: u8,
}

impl<'a> UxButton<'a> {
    pub fn primary(label: &'a str) -> Self {
        Self {
            label,
            variant: UxButtonVariant::Primary,
            icon: None,
            dot_color: None,
            busy: false,
            enabled: true,
            min_size: Vec2::new(0.0, 32.0),
            corner_radius: 10,
        }
    }

    pub fn secondary(label: &'a str) -> Self {
        Self {
            label,
            variant: UxButtonVariant::Secondary,
            icon: None,
            dot_color: None,
            busy: false,
            enabled: true,
            min_size: Vec2::new(0.0, 30.0),
            corner_radius: 9,
        }
    }

    pub fn ghost(label: &'a str) -> Self {
        Self {
            label,
            variant: UxButtonVariant::Ghost,
            icon: None,
            dot_color: None,
            busy: false,
            enabled: true,
            min_size: Vec2::new(0.0, 28.0),
            corner_radius: 9,
        }
    }

    pub fn icon(mut self, icon: UxIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn dot(mut self, color: Color32) -> Self {
        self.dot_color = Some(color);
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn min_size(mut self, min_size: Vec2) -> Self {
        self.min_size = min_size;
        self
    }

    pub fn corner_radius(mut self, radius: u8) -> Self {
        self.corner_radius = radius;
        self
    }

    pub fn show(self, ui: &mut Ui, t: &UxTokens) -> Response {
        let interactive = self.enabled && !self.busy;
        let is_primary = self.variant == UxButtonVariant::Primary;
        let font = if is_primary {
            t.semibold_font(12.5)
        } else {
            regular_font(12.5)
        };
        let measure_galley =
            ui.painter()
                .layout_no_wrap(self.label.to_string(), font.clone(), t.ink);

        let icon_w = if self.busy || self.icon.is_some() {
            15.0
        } else {
            0.0
        };
        let icon_gap = if icon_w > 0.0 && !self.label.is_empty() {
            6.0
        } else {
            0.0
        };
        let dot_w = if self.dot_color.is_some() { 6.0 } else { 0.0 };
        let dot_gap = if dot_w > 0.0 { 6.0 } else { 0.0 };
        let pad_x = if is_primary { 13.0 } else { 9.5 };

        let content_w = icon_w + icon_gap + measure_galley.size().x + dot_gap + dot_w;
        let desired = Vec2::new(
            (content_w + pad_x * 2.0).max(self.min_size.x),
            (measure_galley.size().y + 12.0).max(self.min_size.y),
        );

        let sense = if interactive {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, resp) = ui.allocate_exact_size(desired, sense);
        if interactive && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let draw_rect = if interactive && resp.is_pointer_button_down_on() {
            scale_rect_center(rect, 0.97)
        } else {
            rect
        };

        let (mut bg, mut border, mut fg) = match self.variant {
            UxButtonVariant::Primary => (
                if interactive && resp.hovered() {
                    t.accent_hover
                } else {
                    t.accent
                },
                if interactive && resp.hovered() {
                    t.accent_hover
                } else {
                    t.accent
                },
                t.accent_ink,
            ),
            UxButtonVariant::Secondary => (
                if interactive && resp.hovered() {
                    t.surface_3
                } else {
                    t.surface_2
                },
                if interactive && resp.hovered() {
                    t.line_2
                } else {
                    t.line
                },
                t.ink,
            ),
            UxButtonVariant::Ghost => (
                if interactive && resp.hovered() {
                    t.surface_2
                } else {
                    Color32::TRANSPARENT
                },
                Color32::TRANSPARENT,
                if interactive && resp.hovered() {
                    t.ink
                } else {
                    t.ink_2
                },
            ),
            UxButtonVariant::Danger => (
                if interactive && resp.hovered() {
                    t.danger_dot
                } else {
                    t.danger_bg
                },
                t.danger_dot,
                if interactive && resp.hovered() {
                    Color32::WHITE
                } else {
                    t.danger_fg
                },
            ),
        };

        if !self.enabled && !self.busy {
            bg = with_scaled_alpha(bg, 125);
            border = with_scaled_alpha(border, 120);
            fg = with_scaled_alpha(fg, 135);
        }

        let galley = ui
            .painter()
            .layout_no_wrap(self.label.to_string(), font, fg);

        let cr = CornerRadius::same(self.corner_radius);
        let painter = ui.painter();

        if is_primary && self.enabled {
            painter.rect_filled(draw_rect.translate(Vec2::new(0.0, 2.0)), cr, t.shadow_soft);
        }

        painter.rect_filled(draw_rect, cr, bg);
        if border != Color32::TRANSPARENT {
            painter.rect_stroke(
                draw_rect,
                cr,
                Stroke::new(1.0_f32, border),
                StrokeKind::Inside,
            );
        }

        // #438 1px top inner highlight on primary button
        if is_primary && self.enabled {
            let hl = Rect::from_min_max(
                Pos2::new(draw_rect.left() + 6.0, draw_rect.top() + 1.0),
                Pos2::new(draw_rect.right() - 6.0, draw_rect.top() + 2.0),
            );
            painter.rect_filled(
                hl,
                CornerRadius::same(1),
                Color32::from_rgba_unmultiplied(255, 255, 255, 52),
            );
        }

        let mut x = draw_rect.center().x - content_w * 0.5;
        let cy = draw_rect.center().y;

        if self.busy {
            let time = ui.ctx().input(|i| i.time);
            paint_spinner(painter, Pos2::new(x + 7.5, cy), 6.0, fg, time);
            ui.ctx().request_repaint();
            x += icon_w + icon_gap;
        } else if let Some(icon) = self.icon {
            let icon_rect = Rect::from_center_size(Pos2::new(x + 7.5, cy), Vec2::splat(14.5));
            paint_icon(painter, icon_rect, icon, fg);
            x += icon_w + icon_gap;
        }

        if !self.label.is_empty() {
            painter.galley(Pos2::new(x, cy - galley.size().y * 0.5), galley, fg);
            x += content_w - icon_w - icon_gap - dot_gap - dot_w;
        }

        if let Some(dot_col) = self.dot_color {
            painter.circle_filled(Pos2::new(x + dot_gap + 3.0, cy), 3.0, dot_col);
        }

        resp
    }
}

// ---------------------------------------------------------------------------
// #430 Searchable Assignee (Guru) Picker
// ---------------------------------------------------------------------------

pub struct TeacherPickerOutput {
    pub changed: bool,
    pub popup_open: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn ux_teacher_picker(
    ui: &mut Ui,
    id_salt: impl Hash,
    teachers: &[TeacherContact],
    selected: &mut Option<usize>,
    open_picker_id: &mut Option<Id>,
    search_query: &mut String,
    enabled: bool,
    t: &UxTokens,
) -> TeacherPickerOutput {
    let picker_id = ui.make_persistent_id(id_salt);
    let is_open = *open_picker_id == Some(picker_id);
    let width = ui.available_width().clamp(260.0, 440.0);
    let trigger_h = 42.0;

    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, trigger_h), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    if enabled && resp.clicked() {
        if is_open {
            *open_picker_id = None;
        } else {
            *open_picker_id = Some(picker_id);
            search_query.clear();
        }
    }

    let draw_rect = if enabled && resp.is_pointer_button_down_on() {
        scale_rect_center(rect, 0.985)
    } else {
        rect
    };

    let bg = if t.is_dark { t.surface_2 } else { t.surface };
    let painter = ui.painter();
    if is_open {
        painter.rect_stroke(
            draw_rect.expand(2.5),
            CornerRadius::same(13),
            Stroke::new(3.0_f32, t.accent_soft),
            StrokeKind::Outside,
        );
    }
    painter.rect_filled(draw_rect, CornerRadius::same(11), bg);
    painter.rect_stroke(
        draw_rect,
        CornerRadius::same(11),
        Stroke::new(
            if is_open { 1.5_f32 } else { 1.0_f32 },
            if is_open {
                t.accent
            } else if enabled && resp.hovered() {
                t.ink_3
            } else {
                t.line_2
            },
        ),
        StrokeKind::Inside,
    );

    let av_center = Pos2::new(draw_rect.left() + 23.0, draw_rect.center().y);
    let text_left = draw_rect.left() + 45.0;
    let text_right = draw_rect.right() - 32.0;

    let selected_teacher = selected.and_then(|idx| teachers.get(idx));
    if let Some(teacher) = selected_teacher {
        paint_avatar(painter, av_center, 14.0, &teacher.name, t);
        let subtitle = if teacher.student_keywords.trim().is_empty() {
            teacher.phone.clone()
        } else {
            format!("{} · {}", teacher.phone, teacher.student_keywords)
        };
        let clipped = painter.with_clip_rect(Rect::from_min_max(
            Pos2::new(text_left, draw_rect.top()),
            Pos2::new(text_right, draw_rect.bottom()),
        ));
        clipped.text(
            Pos2::new(text_left, draw_rect.center().y - 7.0),
            Align2::LEFT_CENTER,
            &teacher.name,
            t.semibold_font(12.5),
            t.ink,
        );
        clipped.text(
            Pos2::new(text_left, draw_rect.center().y + 8.0),
            Align2::LEFT_CENTER,
            subtitle,
            regular_font(11.0),
            t.ink_3,
        );
    } else {
        painter.circle_filled(av_center, 14.0, t.surface_3);
        paint_icon(
            painter,
            Rect::from_center_size(av_center, Vec2::splat(13.0)),
            UxIcon::UserPlus,
            t.ink_2,
        );
        painter.text(
            Pos2::new(text_left, draw_rect.center().y - 7.0),
            Align2::LEFT_CENTER,
            "Input Nomor Manual\u{2026}",
            t.semibold_font(12.5),
            t.ink,
        );
        painter.text(
            Pos2::new(text_left, draw_rect.center().y + 8.0),
            Align2::LEFT_CENTER,
            "Ketik nama & nomor WhatsApp secara manual",
            regular_font(11.0),
            t.ink_3,
        );
    }

    // Chevron on right
    let chev_rect = Rect::from_center_size(
        Pos2::new(draw_rect.right() - 16.0, draw_rect.center().y),
        Vec2::splat(14.0),
    );
    paint_icon(
        painter,
        chev_rect,
        UxIcon::ChevronDown,
        if is_open { t.accent } else { t.ink_3 },
    );

    let mut changed = false;
    let still_open = *open_picker_id == Some(picker_id);

    if still_open && enabled {
        let popup_pos = Pos2::new(rect.left(), rect.bottom() + 6.0);
        let screen = ui.ctx().screen_rect();
        let clamped_y = if popup_pos.y + 240.0 > screen.bottom() {
            (rect.top() - 230.0).max(screen.top() + 12.0)
        } else {
            popup_pos.y
        };
        let area_resp = egui::Area::new(picker_id.with("popup"))
            .order(Order::Tooltip)
            .fixed_pos(Pos2::new(popup_pos.x, clamped_y))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(bg)
                    .stroke(Stroke::new(1.0_f32, t.line_2))
                    .corner_radius(CornerRadius::same(14))
                    .shadow(Shadow {
                        offset: [0, 10],
                        blur: 26,
                        spread: 0,
                        color: t.shadow_strong,
                    })
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(width - 16.0);

                        // Search box with magnifier icon
                        egui::Frame::new()
                            .fill(if t.is_dark { t.surface_3 } else { t.surface_2 })
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (ic_r, _) =
                                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    paint_icon(ui.painter(), ic_r, UxIcon::Search, t.ink_3);
                                    ui.add(
                                        egui::TextEdit::singleline(search_query)
                                            .frame(false)
                                            .desired_width(f32::INFINITY)
                                            .hint_text("Cari guru atau kelas\u{2026}"),
                                    );
                                });
                            });

                        ui.add_space(6.0);

                        let q = search_query.trim().to_ascii_lowercase();
                        let mut matched_any = false;

                        egui::ScrollArea::vertical()
                            .id_salt(picker_id.with("scroll"))
                            .max_height(168.0)
                            .show(ui, |ui| {
                                for (t_idx, teacher) in teachers.iter().enumerate() {
                                    if !q.is_empty()
                                        && !teacher.name.to_ascii_lowercase().contains(&q)
                                        && !teacher.phone.to_ascii_lowercase().contains(&q)
                                        && !teacher
                                            .student_keywords
                                            .to_ascii_lowercase()
                                            .contains(&q)
                                    {
                                        continue;
                                    }
                                    matched_any = true;
                                    let is_sel = *selected == Some(t_idx);
                                    let row_w = ui.available_width();
                                    let (row_r, row_resp) = ui.allocate_exact_size(
                                        Vec2::new(row_w, 40.0),
                                        Sense::click(),
                                    );
                                    if row_resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let row_bg = if is_sel {
                                        t.accent_soft
                                    } else if row_resp.hovered() {
                                        t.surface_2
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let rp = ui.painter();
                                    rp.rect_filled(row_r, CornerRadius::same(9), row_bg);
                                    paint_avatar(
                                        rp,
                                        Pos2::new(row_r.left() + 20.0, row_r.center().y),
                                        13.0,
                                        &teacher.name,
                                        t,
                                    );
                                    let sub = if teacher.student_keywords.trim().is_empty() {
                                        teacher.phone.clone()
                                    } else {
                                        format!("{} · {}", teacher.phone, teacher.student_keywords)
                                    };
                                    let tx_clip = rp.with_clip_rect(Rect::from_min_max(
                                        Pos2::new(row_r.left() + 40.0, row_r.top()),
                                        Pos2::new(row_r.right() - 28.0, row_r.bottom()),
                                    ));
                                    tx_clip.text(
                                        Pos2::new(row_r.left() + 40.0, row_r.center().y - 6.5),
                                        Align2::LEFT_CENTER,
                                        &teacher.name,
                                        t.semibold_font(12.5),
                                        t.ink,
                                    );
                                    tx_clip.text(
                                        Pos2::new(row_r.left() + 40.0, row_r.center().y + 7.5),
                                        Align2::LEFT_CENTER,
                                        sub,
                                        regular_font(10.5),
                                        t.ink_3,
                                    );
                                    if is_sel {
                                        let ck_r = Rect::from_center_size(
                                            Pos2::new(row_r.right() - 14.0, row_r.center().y),
                                            Vec2::splat(14.0),
                                        );
                                        paint_icon(rp, ck_r, UxIcon::Check, t.accent);
                                    }
                                    if row_resp.clicked() {
                                        *selected = Some(t_idx);
                                        *open_picker_id = None;
                                        changed = true;
                                    }
                                }

                                if !matched_any && !teachers.is_empty() {
                                    ui.add_space(4.0);
                                    ui.label(regular("Tidak ada guru yang cocok.", 12.0, t.ink_3));
                                    ui.add_space(4.0);
                                }

                                // Separator + Manual option
                                ui.add_space(4.0);
                                let sep_y = ui.cursor().top();
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(ui.min_rect().left(), sep_y),
                                        Pos2::new(
                                            ui.min_rect().left() + ui.available_width(),
                                            sep_y,
                                        ),
                                    ],
                                    Stroke::new(1.0_f32, t.line),
                                );
                                ui.add_space(4.0);

                                let manual_sel = selected.is_none();
                                let row_w = ui.available_width();
                                let (m_r, m_resp) =
                                    ui.allocate_exact_size(Vec2::new(row_w, 36.0), Sense::click());
                                if m_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let m_bg = if manual_sel {
                                    t.accent_soft
                                } else if m_resp.hovered() {
                                    t.surface_2
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let mp = ui.painter();
                                mp.rect_filled(m_r, CornerRadius::same(9), m_bg);
                                let ic_c = Pos2::new(m_r.left() + 20.0, m_r.center().y);
                                mp.circle_filled(ic_c, 12.0, t.surface_3);
                                paint_icon(
                                    mp,
                                    Rect::from_center_size(ic_c, Vec2::splat(12.0)),
                                    UxIcon::UserPlus,
                                    t.ink_2,
                                );
                                mp.text(
                                    Pos2::new(m_r.left() + 40.0, m_r.center().y),
                                    Align2::LEFT_CENTER,
                                    "Input Nomor Manual\u{2026}",
                                    t.semibold_font(12.0),
                                    t.ink,
                                );
                                if manual_sel {
                                    let ck_r = Rect::from_center_size(
                                        Pos2::new(m_r.right() - 14.0, m_r.center().y),
                                        Vec2::splat(14.0),
                                    );
                                    paint_icon(mp, ck_r, UxIcon::Check, t.accent);
                                }
                                if m_resp.clicked() {
                                    *selected = None;
                                    *open_picker_id = None;
                                    changed = true;
                                }
                            });
                    });
            });

        // Close popup if clicked outside both trigger and popup
        let clicked_outside = ui.ctx().input(|i| {
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !rect.contains(p) && !area_resp.response.rect.contains(p))
        });
        if clicked_outside {
            *open_picker_id = None;
        }
    }

    TeacherPickerOutput {
        changed,
        popup_open: *open_picker_id == Some(picker_id),
    }
}

// ---------------------------------------------------------------------------
// #435 Floating Toast Notification
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct ToastState {
    pub kind: ToastKind,
    pub message: String,
    pub can_undo: bool,
}

pub struct ToastAction {
    pub dismiss: bool,
    pub undo: bool,
}

pub fn ux_floating_toast(
    ctx: &egui::Context,
    toast: &ToastState,
    bottom_offset: f32,
    t: &UxTokens,
) -> ToastAction {
    let mut action = ToastAction {
        dismiss: false,
        undo: false,
    };

    let (badge_bg, badge_icon, bar_col) = match toast.kind {
        ToastKind::Success => (t.mint_dot, UxIcon::Check, t.mint_dot),
        ToastKind::Error => (t.danger_dot, UxIcon::AlertCircle, t.danger_dot),
        ToastKind::Info => (t.info_dot, UxIcon::Info, t.info_dot),
    };

    let card_bg = if t.is_dark { t.surface_2 } else { t.surface };
    let area_resp = egui::Area::new(Id::new("ux_floating_toast"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -bottom_offset))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(card_bg)
                .stroke(Stroke::new(1.0_f32, t.line_2))
                .corner_radius(CornerRadius::same(14))
                .shadow(Shadow {
                    offset: [0, 10],
                    blur: 26,
                    spread: 0,
                    color: t.shadow_strong,
                })
                .inner_margin(Margin {
                    left: 14,
                    right: 10,
                    top: 10,
                    bottom: 12,
                })
                .show(ui, |ui| {
                    ui.set_max_width(560.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (badge_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                        ui.painter()
                            .circle_filled(badge_rect.center(), 11.0, badge_bg);
                        paint_icon(
                            ui.painter(),
                            badge_rect.shrink(4.5),
                            badge_icon,
                            Color32::WHITE,
                        );

                        ui.label(t.semibold(&toast.message, 12.5, t.ink));

                        if toast.can_undo
                            && UxButton::secondary("Undo")
                                .icon(UxIcon::Undo)
                                .min_size(Vec2::new(66.0, 26.0))
                                .corner_radius(8)
                                .show(ui, t)
                                .clicked()
                        {
                            action.undo = true;
                        }

                        if ux_icon_button(ui, UxIcon::Close, 26.0, true, "Tutup notifikasi", t)
                            .clicked()
                        {
                            action.dismiss = true;
                        }
                    });
                });
        });

    // Thin 2px semantic accent bar inset along bottom edge (#435)
    let card_rect = area_resp.response.rect;
    let bar_rect = Rect::from_min_max(
        Pos2::new(card_rect.left() + 16.0, card_rect.bottom() - 3.0),
        Pos2::new(card_rect.right() - 16.0, card_rect.bottom() - 1.0),
    );
    ctx.layer_painter(egui::LayerId::new(
        Order::Foreground,
        Id::new("ux_toast_bar"),
    ))
    .rect_filled(bar_rect, CornerRadius::same(1), bar_col);

    action
}

// ---------------------------------------------------------------------------
// Custom Frameless Modal over Dimmed Scrim (replaces egui::Window gray bar)
// ---------------------------------------------------------------------------

pub struct UxModalConfig<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub icon: UxIcon,
    pub width: f32,
    pub closable: bool,
    pub suppress_backdrop_close: bool,
}

pub fn ux_modal<R>(
    ctx: &egui::Context,
    cfg: &UxModalConfig<'_>,
    t: &UxTokens,
    reduced_motion: bool,
    body: impl FnOnce(&mut Ui) -> R,
) -> (bool, R) {
    let screen = ctx.screen_rect();
    let mut should_close = false;

    // 1. Full-screen dimmed scrim backdrop absorbing pointer input
    let scrim_resp = egui::Area::new(Id::new(cfg.id).with("scrim"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, t.scrim);
            resp
        })
        .inner;

    if scrim_resp.clicked() && cfg.closable && !cfg.suppress_backdrop_close {
        should_close = true;
    }

    // Subtle entrance animation (0.96 -> 1.0)
    let anim_k = ctx.animate_bool_with_time(
        Id::new(cfg.id).with("enter_k"),
        true,
        anim_time(0.18, reduced_motion),
    );
    let modal_w = cfg.width.min((screen.width() - 40.0).max(360.0));
    let y_offset = (1.0 - anim_k) * 10.0;

    // 2. Centered frameless modal surface card
    let mut header_close = false;
    let body_out = egui::Area::new(Id::new(cfg.id).with("card"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, y_offset))
        .show(ctx, |ui| {
            let frame_resp = egui::Frame::new()
                .fill(t.surface)
                .stroke(Stroke::new(1.0_f32, t.line_2))
                .corner_radius(CornerRadius::same(20))
                .shadow(Shadow {
                    offset: [0, 14],
                    blur: 36,
                    spread: 0,
                    color: t.shadow_strong,
                })
                .inner_margin(Margin::symmetric(22, 18))
                .show(ui, |ui| {
                    ui.set_width(modal_w);

                    // Custom frameless header
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let (badge_r, _) =
                            ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                        ui.painter()
                            .rect_filled(badge_r, CornerRadius::same(10), t.accent_soft);
                        paint_icon(ui.painter(), badge_r.shrink(9.0), cfg.icon, t.accent);

                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(t.semibold(cfg.title, 16.5, t.ink));
                            ui.label(regular(cfg.subtitle, 12.0, t.ink_2));
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ux_icon_button(
                                ui,
                                UxIcon::Close,
                                28.0,
                                cfg.closable,
                                "Tutup (Esc)",
                                t,
                            )
                            .clicked()
                            {
                                header_close = true;
                            }
                        });
                    });

                    ui.add_space(12.0);
                    paint_hairline(ui, t.line);
                    ui.add_space(12.0);

                    body(ui)
                });
            if t.is_glass {
                paint_glass_specular_edge(
                    ui.painter(),
                    frame_resp.response.rect,
                    20,
                    t.glass_highlight,
                );
            }
            frame_resp.inner
        })
        .inner;

    if header_close {
        should_close = true;
    }

    (should_close, body_out)
}

pub fn paint_hairline(ui: &mut Ui, color: Color32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left(), rect.center().y),
            Pos2::new(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0_f32, color),
    );
}
