use egui::{Color32, Pos2, Rect, Stroke, Ui};
use image::RgbaImage;

#[derive(Debug, Clone)]
pub struct Histogram {
    pub r: [u32; 256],
    pub g: [u32; 256],
    pub b: [u32; 256],
    pub peak: u32,
}

impl Histogram {
    pub fn compute(rgba: &RgbaImage) -> Self {
        let mut h = Self {
            r: [0; 256],
            g: [0; 256],
            b: [0; 256],
            peak: 0,
        };
        let total = rgba.width() as u64 * rgba.height() as u64;
        let stride = (total / 300_000).max(1) as usize;
        for (i, px) in rgba.as_raw().chunks_exact(4).enumerate() {
            if i % stride != 0 || px[3] == 0 {
                continue;
            }
            h.r[px[0] as usize] += 1;
            h.g[px[1] as usize] += 1;
            h.b[px[2] as usize] += 1;
        }
        h.peak =
            h.r.iter()
                .chain(h.g.iter())
                .chain(h.b.iter())
                .copied()
                .max()
                .unwrap_or(1)
                .max(1);
        h
    }

    pub fn paint(
        &self,
        ui: &mut Ui,
        height: f32,
        colors: (Color32, Color32, Color32),
        bg: Color32,
    ) {
        let avail = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(avail, height), egui::Sense::hover());
        ui.painter().rect_filled(rect, 4.0, bg);
        let pad = 4.0;
        let inner = Rect::from_min_max(
            Pos2::new(rect.min.x + pad, rect.min.y + pad),
            Pos2::new(rect.max.x - pad, rect.max.y - pad),
        );
        let bw = inner.width() / 256.0;
        let h = inner.height();

        for (bins, color) in [(self.r, colors.0), (self.g, colors.1), (self.b, colors.2)] {
            let mut prev = None;
            for (i, &v) in bins.iter().enumerate() {
                let x = inner.min.x + (i as f32 + 0.5) * bw;
                let y = inner.max.y - (v as f32 / self.peak as f32) * h;
                let p = Pos2::new(x, y);
                if let Some(last) = prev {
                    ui.painter()
                        .line_segment([last, p], Stroke::new(1.0, color));
                }
                prev = Some(p);
            }
        }
    }
}
