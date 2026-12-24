//! Vector icons drawn with egui's painter.
//!
//! No Unicode glyph is used for iconography, so there are never missing-glyph
//! tofu boxes regardless of which system font is installed. All icons share one
//! 16x16 grid and one stroke weight (1.5px at 16px size).

use egui::epaint::PathStroke;
use egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2, vec2,
};

use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Brand,
    Image,
    Folder,
    ChevronLeft,
    ChevronRight,
    Grid,
    Fit,
    RotateCcw,
    RotateCw,
    FlipH,
    FlipV,
    Checker,
    Play,
    Stop,
    Star { filled: bool },
    Help,
    Sidebar,
    Info,
    Fullscreen,
    Sun,
    Moon,
    Palette,
    Settings,
    Ellipsis,
    Search,
    Check { checked: bool },
    ArrowUp,
    ArrowDown,
    Warning,
}

struct Canvas<'a> {
    p: &'a Painter,
    rect: Rect,
    s: f32,
    stroke: Stroke,
    color: Color32,
}

impl Canvas<'_> {
    /// Icon artwork is authored on a 0..16 grid; scale it into `rect`.
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        let k = self.s / 16.0;
        self.rect.min + vec2(x * k, y * k)
    }

    fn line(&self, pts: &[(f32, f32)]) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p
            .line(v, PathStroke::new(self.stroke.width, self.color));
    }

    fn seg(&self, a: (f32, f32), b: (f32, f32)) {
        self.p
            .line_segment([self.pt(a.0, a.1), self.pt(b.0, b.1)], self.stroke);
    }

    fn circle(&self, c: (f32, f32), r: f32) {
        self.p
            .circle_stroke(self.pt(c.0, c.1), r * self.s / 16.0, self.stroke);
    }

    fn disc(&self, c: (f32, f32), r: f32) {
        self.p
            .circle_filled(self.pt(c.0, c.1), r * self.s / 16.0, self.color);
    }

    fn box_stroke(&self, a: (f32, f32), b: (f32, f32), radius: f32) {
        self.p.rect_stroke(
            Rect::from_min_max(self.pt(a.0, a.1), self.pt(b.0, b.1)),
            radius * self.s,
            self.stroke,
            StrokeKind::Inside,
        );
    }

    fn box_filled(&self, a: (f32, f32), b: (f32, f32), radius: f32) {
        self.p.rect_filled(
            Rect::from_min_max(self.pt(a.0, a.1), self.pt(b.0, b.1)),
            radius * self.s,
            self.color,
        );
    }

    fn triangle(&self, pts: [(f32, f32); 3], filled: bool) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        if filled {
            self.p
                .add(Shape::convex_polygon(v, self.color, PathStroke::NONE));
        } else {
            self.p.add(Shape::closed_line(
                v,
                PathStroke::new(self.stroke.width, self.color),
            ));
        }
    }

    fn arc(&self, c: (f32, f32), r: f32, start_deg: f32, end_deg: f32, steps: usize) {
        let pts: Vec<(f32, f32)> = (0..=steps)
            .map(|i| {
                let a = (start_deg + (end_deg - start_deg) * i as f32 / steps as f32).to_radians();
                (c.0 + r * a.cos(), c.1 + r * a.sin())
            })
            .collect();
        self.line(&pts);
    }

    fn star(&self, filled: bool) {
        // Authored on the same 0..16 grid as every other icon.
        let cx = 8.0;
        let cy = 8.4;
        let outer = 6.3;
        let inner = 2.75;
        let mut pts = Vec::with_capacity(10);
        for i in 0..10 {
            let a = (-90.0 + i as f32 * 36.0).to_radians();
            let r = if i % 2 == 0 { outer } else { inner };
            pts.push((cx + r * a.cos(), cy + r * a.sin()));
        }
        if filled {
            // Decompose the concave star into 10 convex triangles around its center.
            for i in 0..10 {
                self.triangle([(cx, cy), pts[i], pts[(i + 1) % 10]], true);
            }
        }
        for i in 0..10 {
            self.seg(pts[i], pts[(i + 1) % 10]);
        }
    }
}

/// Paint a single vector icon inside `rect`.
pub fn paint(painter: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let s = rect.width().min(rect.height());
    if s <= 1.0 {
        return;
    }
    let c = Canvas {
        p: painter,
        rect,
        s,
        stroke: Stroke::new((s * 0.095).max(1.2), color),
        color,
    };

    match icon {
        Icon::Brand | Icon::Image => {
            c.box_stroke((1.5, 2.0), (14.5, 14.0), 0.16);
            c.disc((5.2, 5.6), 1.7);
            c.line(&[
                (2.2, 12.4),
                (6.0, 8.8),
                (8.6, 11.2),
                (11.2, 8.6),
                (13.8, 12.0),
            ]);
        }
        Icon::Folder => {
            c.line(&[
                (1.6, 13.2),
                (1.6, 4.4),
                (6.0, 4.4),
                (7.3, 2.8),
                (14.4, 2.8),
                (14.4, 13.2),
                (1.6, 13.2),
            ]);
            c.seg((1.6, 6.2), (14.4, 6.2));
        }
        Icon::ChevronLeft => c.line(&[(10.2, 3.4), (5.4, 8.0), (10.2, 12.6)]),
        Icon::ChevronRight => c.line(&[(5.8, 3.4), (10.6, 8.0), (5.8, 12.6)]),
        Icon::Grid => {
            for &(x, y) in &[(2.0, 2.0), (9.0, 2.0), (2.0, 9.0), (9.0, 9.0)] {
                c.box_stroke((x, y), (x + 5.0, y + 5.0), 0.12);
            }
        }
        Icon::Fit => {
            // Four inward corners
            c.line(&[(2.0, 6.2), (2.0, 2.0), (6.2, 2.0)]);
            c.line(&[(9.8, 2.0), (14.0, 2.0), (14.0, 6.2)]);
            c.line(&[(14.0, 9.8), (14.0, 14.0), (9.8, 14.0)]);
            c.line(&[(6.2, 14.0), (2.0, 14.0), (2.0, 9.8)]);
            c.seg((5.5, 8.0), (10.5, 8.0));
            c.line(&[(6.8, 6.5), (5.4, 8.0), (6.8, 9.5)]);
            c.line(&[(9.2, 6.5), (10.6, 8.0), (9.2, 9.5)]);
        }
        // Screen coordinates: increasing angle = clockwise.
        // A 270-degree arc leaves the arrow corner in the upper quadrant.
        Icon::RotateCcw => {
            c.arc((8.0, 8.0), 5.0, 180.0, -90.0, 28);
            c.line(&[(2.6, 6.0), (2.6, 2.6), (6.0, 2.6)]);
        }
        Icon::RotateCw => {
            c.arc((8.0, 8.0), 5.0, 0.0, 270.0, 28);
            c.line(&[(10.0, 2.6), (13.4, 2.6), (13.4, 6.0)]);
        }
        Icon::FlipH => {
            c.seg((8.0, 2.0), (8.0, 14.0));
            c.triangle([(5.8, 8.0), (2.4, 5.4), (2.4, 10.6)], false);
            c.triangle([(10.2, 8.0), (13.6, 5.4), (13.6, 10.6)], false);
        }
        Icon::FlipV => {
            c.seg((2.0, 8.0), (14.0, 8.0));
            c.triangle([(8.0, 5.8), (5.4, 2.4), (10.6, 2.4)], false);
            c.triangle([(8.0, 10.2), (5.4, 13.6), (10.6, 13.6)], false);
        }
        Icon::Checker => {
            c.box_stroke((2.0, 2.0), (14.0, 14.0), 0.10);
            c.box_filled((2.5, 2.5), (7.7, 7.7), 0.04);
            c.box_filled((8.3, 8.3), (13.5, 13.5), 0.04);
        }
        Icon::Play => c.triangle([(4.6, 3.0), (13.2, 8.0), (4.6, 13.0)], true),
        Icon::Stop => c.box_filled((4.0, 4.0), (12.0, 12.0), 0.12),
        Icon::Star { filled } => c.star(filled),
        Icon::Help => {
            c.circle((8.0, 8.0), 6.0);
            c.p.text(
                c.pt(8.0, 8.0),
                Align2::CENTER_CENTER,
                "?",
                FontId::proportional(c.s * 0.78),
                c.color,
            );
        }
        Icon::Sidebar => {
            c.box_stroke((1.8, 2.4), (14.2, 13.6), 0.12);
            c.box_filled((2.4, 3.0), (5.8, 13.0), 0.05);
        }
        Icon::Info => {
            c.box_stroke((1.8, 2.4), (14.2, 13.6), 0.12);
            c.box_filled((10.2, 3.0), (13.6, 13.0), 0.05);
        }
        Icon::Fullscreen => {
            c.line(&[(2.0, 6.0), (2.0, 2.0), (6.0, 2.0)]);
            c.line(&[(10.0, 2.0), (14.0, 2.0), (14.0, 6.0)]);
            c.line(&[(14.0, 10.0), (14.0, 14.0), (10.0, 14.0)]);
            c.line(&[(6.0, 14.0), (2.0, 14.0), (2.0, 10.0)]);
        }
        Icon::Sun => {
            c.circle((8.0, 8.0), 3.0);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                c.seg(
                    (8.0 + 4.4 * a.cos(), 8.0 + 4.4 * a.sin()),
                    (8.0 + 6.0 * a.cos(), 8.0 + 6.0 * a.sin()),
                );
            }
        }
        Icon::Moon => {
            c.arc((9.0, 8.0), 5.6, 62.0, 298.0, 22);
            c.arc((12.4, 8.0), 6.2, 245.0, 115.0, 22);
        }
        Icon::Palette => {
            c.circle((8.0, 8.0), 6.0);
            c.disc((5.4, 6.2), 1.0);
            c.disc((8.2, 4.9), 1.0);
            c.disc((10.8, 6.2), 1.0);
            c.disc((5.8, 9.8), 1.0);
            c.circle((10.2, 10.2), 1.35);
        }
        Icon::Settings => {
            // Sliders / adjustments: clearly distinct from the Sun theme icon
            for (y, x) in [(4.0, 5.2), (8.0, 10.8), (12.0, 6.4)] {
                c.seg((2.0, y), (14.0, y));
                c.disc((x, y), 1.7);
            }
        }
        Icon::Ellipsis => {
            c.disc((3.4, 8.0), 1.5);
            c.disc((8.0, 8.0), 1.5);
            c.disc((12.6, 8.0), 1.5);
        }
        Icon::Search => {
            c.circle((6.8, 6.8), 4.2);
            c.seg((9.9, 9.9), (14.0, 14.0));
        }
        Icon::Check { checked } => {
            c.box_stroke((2.2, 2.2), (13.8, 13.8), 0.14);
            if checked {
                c.line(&[(4.4, 8.2), (7.0, 10.8), (11.8, 5.0)]);
            }
        }
        Icon::ArrowUp => {
            c.seg((8.0, 13.4), (8.0, 3.0));
            c.line(&[(4.4, 6.6), (8.0, 3.0), (11.6, 6.6)]);
        }
        Icon::ArrowDown => {
            c.seg((8.0, 2.6), (8.0, 13.0));
            c.line(&[(4.4, 9.4), (8.0, 13.0), (11.6, 9.4)]);
        }
        Icon::Warning => {
            c.line(&[(8.0, 2.2), (14.4, 13.4), (1.6, 13.4), (8.0, 2.2)]);
            c.seg((8.0, 6.2), (8.0, 9.8));
            c.disc((8.0, 11.6), 1.2);
        }
    }
}

/// A consistent toolbar/action button: optional vector icon + optional label.
pub fn action_button(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: Option<&str>,
    tooltip: &str,
    active: bool,
    theme: &Theme,
    height: f32,
) -> bool {
    let icon_size = 16.0;
    let gap = if icon.is_some() && label.is_some() {
        6.0
    } else {
        0.0
    };
    let pad_x = if icon.is_some() || label.is_some() {
        10.0
    } else {
        8.0
    };
    let font = FontId::proportional(12.0);
    let text_w = label
        .map(|t| {
            ui.painter()
                .layout_no_wrap(t.to_owned(), font.clone(), theme.text)
                .size()
                .x
        })
        .unwrap_or(0.0);
    let width = pad_x * 2.0 + icon.map(|_| icon_size).unwrap_or(0.0) + gap + text_w;
    let desired = Vec2::new(width.max(height), height);

    let bg = if active {
        theme.primary
    } else {
        theme.elevated
    };
    let stroke_col = if active { theme.primary } else { theme.border };
    let btn = egui::Button::new("")
        .fill(bg)
        .stroke(Stroke::new(1.0, stroke_col))
        .corner_radius(8.0)
        .min_size(desired);
    let resp = ui.add(btn);

    let highlighted = resp.hovered() || resp.has_focus();
    let fg = if active {
        theme.on_primary
    } else if highlighted {
        theme.primary
    } else {
        theme.text
    };
    if !active && highlighted {
        ui.painter().rect_filled(
            resp.rect,
            8.0,
            theme
                .primary
                .gamma_multiply(if theme.dark { 0.16 } else { 0.10 }),
        );
        ui.painter().rect_stroke(
            resp.rect,
            8.0,
            Stroke::new(1.0, theme.primary),
            StrokeKind::Inside,
        );
    }
    if resp.has_focus() && !active {
        ui.painter().rect_stroke(
            resp.rect.shrink(1.5),
            7.0,
            Stroke::new(1.5, theme.primary),
            StrokeKind::Inside,
        );
    }

    let mut x = resp.rect.min.x + pad_x;
    let cy = resp.rect.center().y;
    if let Some(ic) = icon {
        paint(
            ui.painter(),
            ic,
            Rect::from_min_size(
                egui::pos2(x, cy - icon_size / 2.0),
                vec2(icon_size, icon_size),
            ),
            fg,
        );
        x += icon_size + gap;
    }
    if let Some(text) = label {
        ui.painter()
            .text(egui::pos2(x, cy), Align2::LEFT_CENTER, text, font, fg);
    }
    if tooltip.is_empty() {
        resp.clicked()
    } else {
        resp.on_hover_text(tooltip).clicked()
    }
}

/// Compact icon-only button (32x32 by default).
pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, active: bool, theme: &Theme) -> bool {
    action_button(ui, Some(icon), None, tooltip, active, theme, 32.0)
}

/// Small secondary button used inside side panels.
pub fn small_action(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: &str,
    tooltip: &str,
    active: bool,
    theme: &Theme,
) -> bool {
    action_button(ui, icon, Some(label), tooltip, active, theme, 28.0)
}
