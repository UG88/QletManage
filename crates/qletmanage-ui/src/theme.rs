use egui::{Color32, CornerRadius, FontId, Stroke, Style, TextStyle, Visuals};
use qletmanage_core::ThemeMode;

#[derive(Debug, Clone, Copy)]
pub struct QletTheme {
    pub is_dark: bool,
    pub app_bg: Color32,
    pub sidebar_bg: Color32,
    pub surface_1: Color32,
    pub surface_2: Color32,
    pub surface_hover: Color32,
    pub border_subtle: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_tint: Color32,
    pub nav_active_bg: Color32,
    pub button_text_on_accent: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,
}

impl QletTheme {
    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::WarmDark => Self::warm_dark(),
            ThemeMode::WarmLight => Self::warm_light(),
            ThemeMode::HighContrastWarmDark => Self::high_contrast_warm_dark(),
            ThemeMode::MidnightSlate => Self::midnight_slate(),
            ThemeMode::ForestPine => Self::forest_pine(),
            ThemeMode::NordicFrost => Self::nordic_frost(),
        }
    }

    pub fn warm_dark() -> Self {
        Self {
            is_dark: true,
            app_bg: Color32::from_rgb(0x16, 0x14, 0x12),
            sidebar_bg: Color32::from_rgb(0x12, 0x10, 0x0E),
            surface_1: Color32::from_rgb(0x1E, 0x1B, 0x18),
            surface_2: Color32::from_rgb(0x26, 0x22, 0x1E),
            surface_hover: Color32::from_rgb(0x30, 0x2B, 0x26),
            border_subtle: Color32::from_rgb(0x2C, 0x27, 0x22),
            text_primary: Color32::from_rgb(0xF3, 0xEF, 0xE9),
            text_secondary: Color32::from_rgb(0xC2, 0xBA, 0xB0),
            text_muted: Color32::from_rgb(0x8E, 0x86, 0x7C),
            accent: Color32::from_rgb(0xE8, 0x88, 0x16),
            accent_hover: Color32::from_rgb(0xF4, 0x9A, 0x2D),
            accent_tint: Color32::from_rgba_unmultiplied(0xE8, 0x88, 0x16, 36),
            nav_active_bg: Color32::from_rgb(0x3C, 0x2D, 0x1F),
            button_text_on_accent: Color32::from_rgb(0x18, 0x14, 0x10),
            success: Color32::from_rgb(0x4E, 0xC9, 0x8B),
            warning: Color32::from_rgb(0xED, 0xB6, 0x54),
            danger: Color32::from_rgb(0xE8, 0x74, 0x82),
            info: Color32::from_rgb(0x70, 0xAC, 0xE0),
        }
    }

    pub fn warm_light() -> Self {
        Self {
            is_dark: false,
            app_bg: Color32::from_rgb(0xF6, 0xF3, 0xEE),
            sidebar_bg: Color32::from_rgb(0xED, 0xE8, 0xE0),
            surface_1: Color32::from_rgb(0xFF, 0xFD, 0xFA),
            surface_2: Color32::from_rgb(0xF2, 0xED, 0xE6),
            surface_hover: Color32::from_rgb(0xE7, 0xE0, 0xD6),
            border_subtle: Color32::from_rgb(0xDC, 0xD4, 0xC9),
            text_primary: Color32::from_rgb(0x1F, 0x1B, 0x17),
            text_secondary: Color32::from_rgb(0x52, 0x4A, 0x42),
            text_muted: Color32::from_rgb(0x7C, 0x73, 0x69),
            accent: Color32::from_rgb(0xD9, 0x77, 0x06),
            accent_hover: Color32::from_rgb(0xEA, 0x88, 0x14),
            accent_tint: Color32::from_rgba_unmultiplied(0xD9, 0x77, 0x06, 30),
            nav_active_bg: Color32::from_rgb(0xF5, 0xE2, 0xCA),
            button_text_on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            success: Color32::from_rgb(0x16, 0x9B, 0x5B),
            warning: Color32::from_rgb(0xC8, 0x7D, 0x12),
            danger: Color32::from_rgb(0xC9, 0x3B, 0x4E),
            info: Color32::from_rgb(0x28, 0x74, 0xB8),
        }
    }

    pub fn high_contrast_warm_dark() -> Self {
        let mut t = Self::warm_dark();
        t.app_bg = Color32::from_rgb(0x14, 0x12, 0x10);
        t.sidebar_bg = Color32::from_rgb(0x0E, 0x0D, 0x0B);
        t.surface_1 = Color32::from_rgb(0x1D, 0x1A, 0x17);
        t.surface_2 = Color32::from_rgb(0x27, 0x23, 0x1F);
        t.border_subtle = Color32::from_rgb(0x63, 0x59, 0x4F);
        t.text_primary = Color32::from_rgb(0xFF, 0xFC, 0xF7);
        t.text_secondary = Color32::from_rgb(0xDE, 0xD6, 0xCC);
        t.nav_active_bg = Color32::from_rgb(0x4E, 0x36, 0x1E);
        t
    }

    pub fn midnight_slate() -> Self {
        Self {
            is_dark: true,
            app_bg: Color32::from_rgb(0x13, 0x17, 0x20),
            sidebar_bg: Color32::from_rgb(0x0F, 0x12, 0x19),
            surface_1: Color32::from_rgb(0x1B, 0x21, 0x2E),
            surface_2: Color32::from_rgb(0x24, 0x2C, 0x3D),
            surface_hover: Color32::from_rgb(0x2D, 0x37, 0x4C),
            border_subtle: Color32::from_rgb(0x2E, 0x38, 0x4D),
            text_primary: Color32::from_rgb(0xF1, 0xF5, 0xF9),
            text_secondary: Color32::from_rgb(0xB6, 0xC2, 0xD4),
            text_muted: Color32::from_rgb(0x7D, 0x8B, 0xA1),
            accent: Color32::from_rgb(0x38, 0xBD, 0xF8),
            accent_hover: Color32::from_rgb(0x5C, 0xCC, 0xFA),
            accent_tint: Color32::from_rgba_unmultiplied(0x38, 0xBD, 0xF8, 36),
            nav_active_bg: Color32::from_rgb(0x1C, 0x2E, 0x44),
            button_text_on_accent: Color32::from_rgb(0x0B, 0x11, 0x1A),
            success: Color32::from_rgb(0x34, 0xD3, 0x99),
            warning: Color32::from_rgb(0xFB, 0xBF, 0x24),
            danger: Color32::from_rgb(0xF8, 0x71, 0x71),
            info: Color32::from_rgb(0x60, 0xA5, 0xFA),
        }
    }

    pub fn forest_pine() -> Self {
        Self {
            is_dark: true,
            app_bg: Color32::from_rgb(0x14, 0x1B, 0x17),
            sidebar_bg: Color32::from_rgb(0x10, 0x16, 0x13),
            surface_1: Color32::from_rgb(0x1C, 0x26, 0x20),
            surface_2: Color32::from_rgb(0x24, 0x31, 0x29),
            surface_hover: Color32::from_rgb(0x2D, 0x3D, 0x33),
            border_subtle: Color32::from_rgb(0x31, 0x42, 0x37),
            text_primary: Color32::from_rgb(0xEC, 0xF5, 0xEF),
            text_secondary: Color32::from_rgb(0xB4, 0xC9, 0xBC),
            text_muted: Color32::from_rgb(0x7C, 0x93, 0x85),
            accent: Color32::from_rgb(0x34, 0xD3, 0x99),
            accent_hover: Color32::from_rgb(0x52, 0xE0, 0xAC),
            accent_tint: Color32::from_rgba_unmultiplied(0x34, 0xD3, 0x99, 36),
            nav_active_bg: Color32::from_rgb(0x1D, 0x36, 0x29),
            button_text_on_accent: Color32::from_rgb(0x0B, 0x17, 0x10),
            success: Color32::from_rgb(0x4E, 0xC9, 0x8B),
            warning: Color32::from_rgb(0xEA, 0xB3, 0x08),
            danger: Color32::from_rgb(0xF8, 0x71, 0x71),
            info: Color32::from_rgb(0x38, 0xBD, 0xF8),
        }
    }

    pub fn nordic_frost() -> Self {
        Self {
            is_dark: false,
            app_bg: Color32::from_rgb(0xF1, 0xF5, 0xF9),
            sidebar_bg: Color32::from_rgb(0xE2, 0xE8, 0xF0),
            surface_1: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            surface_2: Color32::from_rgb(0xEB, 0xF0, 0xF5),
            surface_hover: Color32::from_rgb(0xDC, 0xE4, 0xEE),
            border_subtle: Color32::from_rgb(0xCB, 0xD5, 0xE1),
            text_primary: Color32::from_rgb(0x0F, 0x17, 0x2A),
            text_secondary: Color32::from_rgb(0x47, 0x55, 0x69),
            text_muted: Color32::from_rgb(0x64, 0x74, 0x8B),
            accent: Color32::from_rgb(0x4F, 0x46, 0xE5),
            accent_hover: Color32::from_rgb(0x63, 0x66, 0xF1),
            accent_tint: Color32::from_rgba_unmultiplied(0x4F, 0x46, 0xE5, 28),
            nav_active_bg: Color32::from_rgb(0xE0, 0xE7, 0xFF),
            button_text_on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            success: Color32::from_rgb(0x16, 0xA3, 0x4A),
            warning: Color32::from_rgb(0xD9, 0x77, 0x06),
            danger: Color32::from_rgb(0xDC, 0x26, 0x26),
            info: Color32::from_rgb(0x25, 0x63, 0xEB),
        }
    }

    pub fn apply_to_ctx(&self, ctx: &egui::Context, reduced_motion: bool) {
        let mut style = Style::default();
        let mut visuals = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        visuals.override_text_color = Some(self.text_primary);
        visuals.panel_fill = self.app_bg;
        visuals.window_fill = self.surface_1;
        visuals.extreme_bg_color = self.sidebar_bg;
        visuals.faint_bg_color = self.surface_2;
        visuals.window_stroke = Stroke::new(1.0_f32, self.border_subtle);
        visuals.window_corner_radius = CornerRadius::same(12);

        visuals.widgets.noninteractive.bg_fill = self.surface_1;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border_subtle);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);

        visuals.widgets.inactive.bg_fill = self.surface_2;
        visuals.widgets.inactive.bg_stroke = Stroke::new(
            1.0_f32,
            if self.is_dark {
                Color32::from_rgb(0x4D, 0x45, 0x3D)
            } else {
                Color32::from_rgb(0xBF, 0xB6, 0xAA)
            },
        );
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

        visuals.widgets.hovered.bg_fill = self.surface_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent_hover);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.button_text_on_accent);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);

        visuals.selection.bg_fill = self.accent_tint;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);

        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(10.0, 10.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size = egui::vec2(40.0, 28.0);
        style.interaction.selectable_labels = false;
        style.animation_time = if reduced_motion { 0.0 } else { 0.14 };

        style.text_styles = [
            (TextStyle::Heading, FontId::proportional(19.0)),
            (TextStyle::Body, FontId::proportional(13.5)),
            (TextStyle::Button, FontId::proportional(13.0)),
            (TextStyle::Small, FontId::proportional(11.5)),
            (TextStyle::Monospace, FontId::monospace(12.5)),
        ]
        .into();

        ctx.set_style(style);
    }
}
