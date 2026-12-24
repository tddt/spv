use egui::{Color32, Context, PointerButton, Rect, Sense, TextureHandle, Ui, Vec2, vec2};

use crate::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FitMode {
    #[default]
    Fit,
    Actual,
    Fill,
    Custom,
}

#[derive(Debug, Clone)]
pub struct ViewerState {
    pub rotation: u16,
    pub flip_h: bool,
    pub flip_v: bool,
    pub zoom_factor: f32,
    pub pan: Vec2,
    pub fit_mode: FitMode,
    pub checkerboard: bool,
    pub frame_index: usize,
    pub frame_elapsed: f32,
}

impl Default for ViewerState {
    fn default() -> Self {
        Self {
            rotation: 0,
            flip_h: false,
            flip_v: false,
            zoom_factor: 1.0,
            pan: Vec2::ZERO,
            fit_mode: FitMode::Fit,
            checkerboard: false,
            frame_index: 0,
            frame_elapsed: 0.0,
        }
    }
}

impl ViewerState {
    pub fn reset_view(&mut self) {
        self.zoom_factor = 1.0;
        self.pan = Vec2::ZERO;
        self.fit_mode = FitMode::Fit;
    }

    pub fn reset_all(&mut self) {
        self.rotation = 0;
        self.flip_h = false;
        self.flip_v = false;
        self.frame_index = 0;
        self.frame_elapsed = 0.0;
        self.reset_view();
    }

    pub fn effective_scale(&self, avail: Vec2, img_w: f32, img_h: f32) -> f32 {
        self.fit_scale_for(avail, img_w, img_h) * self.zoom_factor
    }

    fn fit_scale_for(&self, avail: Vec2, img_w: f32, img_h: f32) -> f32 {
        if img_w <= 0.0 || img_h <= 0.0 || avail.x <= 0.0 || avail.y <= 0.0 {
            return 1.0;
        }
        (avail.x / img_w).min(avail.y / img_h).clamp(0.01, 64.0)
    }

    pub fn zoom_percent(&self, avail: Vec2, img_w: f32, img_h: f32) -> f32 {
        self.effective_scale(avail, img_w, img_h) * 100.0
    }

    pub fn set_actual_size(&mut self, avail: Vec2, img_w: f32, img_h: f32) {
        self.zoom_factor = (1.0 / self.fit_scale_for(avail, img_w, img_h)).clamp(0.05, 32.0);
        self.fit_mode = FitMode::Actual;
        self.pan = Vec2::ZERO;
    }

    pub fn set_fit(&mut self) {
        self.fit_mode = FitMode::Fit;
        self.zoom_factor = 1.0;
        self.pan = Vec2::ZERO;
    }

    pub fn zoom_by(&mut self, factor: f32, cursor_rel: Vec2, avail: Vec2, img_w: f32, img_h: f32) {
        let old_fit = self.fit_scale_for(avail, img_w, img_h);
        let old_scale = old_fit * self.zoom_factor;
        let new_factor = (self.zoom_factor * factor).clamp(0.05, 32.0);
        let new_scale = old_fit * new_factor;
        let ratio = new_scale / old_scale.max(0.0001);
        self.pan = cursor_rel - (cursor_rel - self.pan) * ratio;
        self.zoom_factor = new_factor;
        self.fit_mode = FitMode::Custom;
    }
}

pub struct ViewerOutput {
    pub interacted: bool,
    pub want_prev: bool,
    pub want_next: bool,
    pub toggle_fit_actual: bool,
}

impl Default for ViewerOutput {
    fn default() -> Self {
        Self {
            interacted: false,
            want_prev: false,
            want_next: false,
            toggle_fit_actual: false,
        }
    }
}

pub fn show(
    ctx: &Context,
    ui: &mut Ui,
    texture: &TextureHandle,
    img_size: [usize; 2],
    state: &mut ViewerState,
    theme: &Theme,
    overlay_open: bool,
) -> ViewerOutput {
    let mut out = ViewerOutput::default();
    let avail = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(avail, Sense::click_and_drag());

    let img_w = img_size[0] as f32;
    let img_h = img_size[1] as f32;
    let scale = state.effective_scale(avail, img_w, img_h);
    let draw_w = img_w * scale;
    let draw_h = img_h * scale;
    let center = rect.center() + state.pan;
    let img_rect = Rect::from_center_size(center, vec2(draw_w, draw_h));

    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, theme.bg);

    if state.checkerboard {
        let cell = 16.0;
        let c1 = if theme.dark {
            Color32::from_gray(38)
        } else {
            Color32::from_gray(224)
        };
        let c2 = if theme.dark {
            Color32::from_gray(50)
        } else {
            Color32::from_gray(238)
        };
        let mut row = 0;
        let mut y = img_rect.min.y;
        while y < img_rect.max.y {
            let mut col = 0;
            let mut x = img_rect.min.x;
            while x < img_rect.max.x {
                let color = if (row + col) % 2 == 0 { c1 } else { c2 };
                painter.rect_filled(
                    egui::Rect::from_two_pos(
                        egui::pos2(x, y),
                        egui::pos2(
                            (x + cell).min(img_rect.max.x),
                            (y + cell).min(img_rect.max.y),
                        ),
                    ),
                    0.0,
                    color,
                );
                x += cell;
                col += 1;
            }
            y += cell;
            row += 1;
        }
    }

    painter.image(
        texture.id(),
        img_rect,
        egui::Rect::from_two_pos(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );

    // Subtle outline helps light images on light background and vice versa.
    painter.rect_stroke(
        img_rect,
        0.0,
        egui::Stroke::new(1.0, theme.border.gamma_multiply(0.7)),
        egui::StrokeKind::Inside,
    );

    // egui reports downward wheel rotation as a negative delta.y, and converts
    // Ctrl + wheel into `zoom_delta` (> 1 = wheel up, < 1 = wheel down) while
    // clearing `smooth_scroll_delta` (InputOptions::zoom_modifier = COMMAND).
    // Ctrl + wheel zooms anchored at cursor; plain wheel switches images.
    // A floating dialog (settings / palette / etc.) is drawn on top of the central
    // area and receives wheel & pointer events itself; never let them fall through
    // to image switching, zoom, pan or double-click.
    let hover_in_view = !overlay_open
        && ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|pos| rect.contains(pos));
    if hover_in_view {
        let zoom_delta = ctx.input(|i| i.zoom_delta());
        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        if ctrl || zoom_delta != 1.0 {
            if zoom_delta != 1.0 {
                if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
                    state.zoom_by(zoom_delta, pos - rect.center(), avail, img_w, img_h);
                    out.interacted = true;
                }
            }
        } else {
            // Discrete wheel events so one notch equals exactly one image.
            let step: f32 = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                        _ => None,
                    })
                    .sum()
            });
            if step < 0.0 {
                out.want_next = true;
            } else if step > 0.0 {
                out.want_prev = true;
            }
            if step != 0.0 {
                out.interacted = true;
                ctx.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
            }
        }
    }

    if !overlay_open
        && (response.dragged_by(PointerButton::Primary)
            || response.dragged_by(PointerButton::Middle))
    {
        state.pan += response.drag_delta();
        state.fit_mode = FitMode::Custom;
        out.interacted = true;
    }

    if !overlay_open && response.double_clicked_by(PointerButton::Primary) {
        out.toggle_fit_actual = true;
        out.interacted = true;
    }

    if !overlay_open && response.clicked_by(PointerButton::Extra1) {
        out.want_prev = true;
    }
    if !overlay_open && response.clicked_by(PointerButton::Extra2) {
        out.want_next = true;
    }

    // Hover cursor feedback
    if !overlay_open && response.hovered() && !response.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::Grab);
    } else if !overlay_open && response.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }

    out
}
