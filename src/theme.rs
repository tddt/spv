use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, Visuals};

use crate::config::ThemeMode;

/// "暗房 / Darkroom": the image is the only protagonist.
/// Cool blue-tinted neutrals, restrained steel-blue identity, amber accent.
/// Professional desktop tool radii: 8-12px.
#[derive(Clone)]
pub struct Theme {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub elevated: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub accent: Color32,
    pub border: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub hist_r: Color32,
    pub hist_g: Color32,
    pub hist_b: Color32,
}

impl Theme {
    pub fn from_mode(mode: ThemeMode, system_dark: bool) -> Self {
        let dark = match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system_dark,
        };
        if dark { Self::dark() } else { Self::light() }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: hex("#15181E"),
            surface: hex("#1C212A"),
            elevated: hex("#252C37"),
            text: hex("#E9EDF3"),
            muted: hex("#9BA6B6"),
            primary: hex("#74B0E8"),
            on_primary: hex("#101720"),
            accent: hex("#E8A857"),
            border: hex("#303947"),
            danger: hex("#E57373"),
            success: hex("#6DBE8E"),
            hist_r: hex("#E57373"),
            hist_g: hex("#6DBE8E"),
            hist_b: hex("#74B0E8"),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg: hex("#EEF1F5"),
            surface: hex("#FFFFFF"),
            elevated: hex("#F7F9FC"),
            text: hex("#1B222C"),
            muted: hex("#5E6B7C"),
            primary: hex("#2C6BA6"),
            on_primary: hex("#FFFFFF"),
            accent: hex("#A35F12"),
            border: hex("#D3DBE5"),
            danger: hex("#C23B45"),
            success: hex("#2E7D55"),
            hist_r: hex("#C23B45"),
            hist_g: hex("#2E7D55"),
            hist_b: hex("#2C6BA6"),
        }
    }

    pub fn apply(&self, ctx: &Context) {
        let mut visuals = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.panel_fill = self.bg;
        visuals.window_fill = self.surface;
        visuals.extreme_bg_color = self.bg;
        visuals.faint_bg_color = self.elevated;
        visuals.override_text_color = Some(self.text);
        visuals.selection.bg_fill = self.primary.gamma_multiply(0.28);
        visuals.selection.stroke.color = self.primary;
        visuals.hyperlink_color = self.primary;

        visuals.widgets.noninteractive.bg_fill = self.surface;
        visuals.widgets.noninteractive.bg_stroke.color = self.border;
        visuals.widgets.noninteractive.fg_stroke.color = self.muted;
        visuals.widgets.inactive.bg_fill = self.elevated;
        visuals.widgets.inactive.bg_stroke.color = self.border;
        visuals.widgets.inactive.fg_stroke.color = self.text;
        visuals.widgets.hovered.bg_fill =
            self.primary
                .gamma_multiply(if self.dark { 0.22 } else { 0.14 });
        visuals.widgets.hovered.bg_stroke.color = self.primary;
        visuals.widgets.hovered.fg_stroke.color = self.text;
        visuals.widgets.active.bg_fill = self.primary.gamma_multiply(0.35);
        visuals.widgets.active.bg_stroke.color = self.primary;
        visuals.widgets.active.fg_stroke.color = self.text;
        visuals.widgets.open.bg_fill = self.elevated;
        visuals.widgets.open.fg_stroke.color = self.text;

        visuals.widgets.noninteractive.corner_radius = 8.0.into();
        visuals.widgets.inactive.corner_radius = 8.0.into();
        visuals.widgets.hovered.corner_radius = 8.0.into();
        visuals.widgets.active.corner_radius = 8.0.into();
        visuals.widgets.open.corner_radius = 8.0.into();

        let theme_kind = if self.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.set_visuals_of(theme_kind, visuals);
        ctx.style_mut_of(theme_kind, |style| {
            style.spacing.item_spacing = egui::vec2(8.0, 4.0);
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
            style.spacing.window_margin = egui::Margin::same(16);
            style.spacing.scroll.bar_width = 8.0;
        });
        ctx.set_theme(theme_kind);
    }
}

fn hex(s: &str) -> Color32 {
    Color32::from_hex(s).unwrap_or(Color32::WHITE)
}

/// Load a CJK-capable system font plus a symbol fallback so text renders cleanly.
/// Iconography itself is vector-drawn in `icons.rs` and never depends on glyphs.
pub fn setup_fonts(ctx: &Context) {
    let candidates = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyhbd.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ];
    let mut fonts = FontDefinitions::default();
    for (i, path) in candidates.iter().enumerate() {
        if let Ok(bytes) = std::fs::read(path) {
            let data = FontData::from_owned(bytes);
            let name = format!("cjk-{i}");
            fonts
                .font_data
                .insert(name.clone(), std::sync::Arc::new(data));
            if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
                family.insert(0, name.clone());
            }
            if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
                family.insert(0, name);
            }
            break;
        }
    }

    // Segoe UI Symbol fills in dingbats / arrows / geometric marks missing from CJK fonts.
    let symbol_candidates = [
        r"C:\Windows\Fonts\seguisym.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for (i, path) in symbol_candidates.iter().enumerate() {
        if let Ok(bytes) = std::fs::read(path) {
            let name = format!("symbols-{i}");
            fonts.font_data.insert(
                name.clone(),
                std::sync::Arc::new(FontData::from_owned(bytes)),
            );
            if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
                family.insert(1, name.clone());
            }
            if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
                family.insert(1, name);
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
}
