use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, Visuals};

use crate::config::{Palette, ThemeMode};

/// Semantic roles for one palette/mode, sourced verbatim from the project's
/// `color-system` skill (`signature-themes.md`).
struct PaletteColors {
    bg: &'static str,
    surface: &'static str,
    text: &'static str,
    muted: &'static str,
    primary: &'static str,
    on_primary: &'static str,
    /// Decorative accent: graphics only (never text; some pop colors are < 4.5:1).
    pop: &'static str,
}

fn palette_colors(palette: Palette, dark: bool) -> PaletteColors {
    match (palette, dark) {
        (Palette::SeaSalt, false) => PaletteColors {
            bg: "#EEF8F7",
            surface: "#FFFFFF",
            text: "#0B3438",
            muted: "#47696C",
            primary: "#00707A",
            on_primary: "#FFFFFF",
            pop: "#FF7A45",
        },
        (Palette::SeaSalt, true) => PaletteColors {
            bg: "#08191C",
            surface: "#10262A",
            text: "#E8F7F6",
            muted: "#97B9BB",
            primary: "#5FD4DA",
            on_primary: "#03282C",
            pop: "#FF7A45",
        },
        (Palette::SunsetGold, false) => PaletteColors {
            bg: "#FFF5EE",
            surface: "#FFFFFF",
            text: "#3A1620",
            muted: "#80565C",
            primary: "#B8324F",
            on_primary: "#FFFFFF",
            pop: "#5B2A86",
        },
        (Palette::SunsetGold, true) => PaletteColors {
            bg: "#1C0E13",
            surface: "#2A161D",
            text: "#FFEDE6",
            muted: "#CFA6A8",
            primary: "#FF8FA3",
            on_primary: "#3A0815",
            pop: "#5B2A86",
        },
        (Palette::MistIris, false) => PaletteColors {
            bg: "#F5F2FC",
            surface: "#FFFFFF",
            text: "#261E45",
            muted: "#645C85",
            primary: "#5A45B8",
            on_primary: "#FFFFFF",
            pop: "#FFC857",
        },
        (Palette::MistIris, true) => PaletteColors {
            bg: "#141026",
            surface: "#1F1938",
            text: "#F0ECFF",
            muted: "#ACA3CE",
            primary: "#B7A6FF",
            on_primary: "#1C1148",
            pop: "#FFC857",
        },
        (Palette::Matcha, false) => PaletteColors {
            bg: "#F3F6EA",
            surface: "#FDFFF8",
            text: "#1F2E1B",
            muted: "#566450",
            primary: "#3F6B2E",
            on_primary: "#FFFFFF",
            pop: "#E8735A",
        },
        (Palette::Matcha, true) => PaletteColors {
            bg: "#10180E",
            surface: "#1A2517",
            text: "#EEF5E4",
            muted: "#A6B59C",
            primary: "#A8D58A",
            on_primary: "#142A0C",
            pop: "#E8735A",
        },
        (Palette::Cinnabar, false) => PaletteColors {
            bg: "#F6F2EA",
            surface: "#FFFDF8",
            text: "#1C1B1A",
            muted: "#66605A",
            primary: "#B03A2E",
            on_primary: "#FFFFFF",
            pop: "#D9483B",
        },
        (Palette::Cinnabar, true) => PaletteColors {
            bg: "#161514",
            surface: "#21201E",
            text: "#F4EFE5",
            muted: "#ADA69B",
            primary: "#E8705F",
            on_primary: "#2B0703",
            pop: "#D9483B",
        },
        (Palette::MidnightNeon, false) => PaletteColors {
            bg: "#F7F5FF",
            surface: "#FFFFFF",
            text: "#1D1840",
            muted: "#5E5885",
            primary: "#5326C9",
            on_primary: "#FFFFFF",
            pop: "#FF4FA3",
        },
        (Palette::MidnightNeon, true) => PaletteColors {
            bg: "#100E1C",
            surface: "#1B1830",
            text: "#F4F1FF",
            muted: "#ABA4CC",
            primary: "#C6F24E",
            on_primary: "#14170A",
            pop: "#FF4FA3",
        },
        (Palette::DeepAurora, false) => PaletteColors {
            bg: "#EFF8F8",
            surface: "#FFFFFF",
            text: "#0A2430",
            muted: "#476673",
            primary: "#0B6F62",
            on_primary: "#FFFFFF",
            pop: "#8C7CFF",
        },
        (Palette::DeepAurora, true) => PaletteColors {
            bg: "#08141F",
            surface: "#10202E",
            text: "#EAF6F8",
            muted: "#93AEBB",
            primary: "#4FE0C0",
            on_primary: "#04201A",
            pop: "#8C7CFF",
        },
        (Palette::CreamBerry, false) => PaletteColors {
            bg: "#FFF6F1",
            surface: "#FFFFFF",
            text: "#3D1830",
            muted: "#7D5670",
            primary: "#9C2769",
            on_primary: "#FFFFFF",
            pop: "#4F7D4A",
        },
        (Palette::CreamBerry, true) => PaletteColors {
            bg: "#1D0E18",
            surface: "#2B1624",
            text: "#FFEDF5",
            muted: "#CBA3BA",
            primary: "#FF8CC6",
            on_primary: "#3B0524",
            pop: "#4F7D4A",
        },
    }
}

/// Semantic theme roles for a color-system palette, with light/dark mode.
/// Neutral surfaces inherit the palette's hue (never dead gray / pure black).
/// Professional desktop tool radii: 8-12px.
#[derive(Clone)]
pub struct Theme {
    pub dark: bool,
    pub palette: Palette,
    pub bg: Color32,
    pub surface: Color32,
    pub elevated: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    /// Text-safe emphasis color (same as primary, >= 4.5:1 on bg in every palette).
    pub accent: Color32,
    /// Decorative pop color: graphics only, never text.
    pub pop: Color32,
    pub border: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub hist_r: Color32,
    pub hist_g: Color32,
    pub hist_b: Color32,
}

impl Theme {
    pub fn from_mode(mode: ThemeMode, palette: Palette, system_dark: bool) -> Self {
        let dark = match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system_dark,
        };
        let c = palette_colors(palette, dark);
        let bg = hex(c.bg);
        let surface = hex(c.surface);
        let text = hex(c.text);
        let primary = hex(c.primary);

        // Layer by lightness: dark mode brightens the surface; light mode uses
        // borders and a subtle tint for separation.
        let elevated = if dark {
            mix(surface, text, 0.055)
        } else {
            mix(surface, bg, 0.55)
        };
        let border = if dark {
            mix(surface, text, 0.16)
        } else {
            mix(surface, text, 0.13)
        };

        // Status & RGB histogram colors from signature-themes.md.
        let (danger, success, hist_b) = if dark {
            (hex("#FF8A85"), hex("#5FD39A"), hex("#74B0E8"))
        } else {
            (hex("#BC2F32"), hex("#1F7A4D"), hex("#2F6DB5"))
        };

        Self {
            dark,
            palette,
            bg,
            surface,
            elevated,
            text,
            muted: hex(c.muted),
            primary,
            on_primary: hex(c.on_primary),
            accent: primary,
            pop: hex(c.pop),
            border,
            danger,
            success,
            hist_r: danger,
            hist_g: success,
            hist_b,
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
        visuals.widgets.inactive.bg_fill = mix(self.elevated, self.border, 0.65);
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
            style.spacing.scroll.bar_width = 10.0;
            style.spacing.scroll.floating = false;
            style.spacing.scroll.foreground_color = false;
        });
        ctx.set_theme(theme_kind);
    }
}

fn hex(s: &str) -> Color32 {
    Color32::from_hex(s).unwrap_or(Color32::WHITE)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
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
