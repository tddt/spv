use std::borrow::Cow;
use std::path::Path;

use egui::{Color32, ColorImage};
use image::{DynamicImage, ImageEncoder, ImageFormat, RgbaImage};

/// Rotate by `rotation` * 90 degrees clockwise, then optionally flip.
pub fn transform_color_image(
    img: &ColorImage,
    rotation: u16,
    flip_h: bool,
    flip_v: bool,
) -> ColorImage {
    let [w, h] = img.size;
    if rotation % 4 == 0 && !flip_h && !flip_v {
        return img.clone();
    }
    let (dw, dh) = if rotation % 2 == 0 { (w, h) } else { (h, w) };
    let mut out = vec![Color32::TRANSPARENT; dw * dh];
    for y in 0..h {
        for x in 0..w {
            let p = img.pixels[y * w + x];
            let (nx, ny) = match rotation % 4 {
                1 => (h - 1 - y, x),
                2 => (w - 1 - x, h - 1 - y),
                3 => (y, w - 1 - x),
                _ => (x, y),
            };
            out[ny * dw + nx] = p;
        }
    }
    if flip_h || flip_v {
        let mut flipped = vec![Color32::TRANSPARENT; dw * dh];
        for y in 0..dh {
            for x in 0..dw {
                let sx = if flip_h { dw - 1 - x } else { x };
                let sy = if flip_v { dh - 1 - y } else { y };
                flipped[y * dw + x] = out[sy * dw + sx];
            }
        }
        out = flipped;
    }
    ColorImage {
        size: [dw, dh],
        pixels: out,
        source_size: egui::Vec2::new(dw as f32, dh as f32),
    }
}

pub fn copy_image_to_clipboard(rgba: &RgbaImage) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("剪贴板不可用: {e}"))?;
    let data = arboard::ImageData {
        width: rgba.width() as usize,
        height: rgba.height() as usize,
        bytes: Cow::Borrowed(rgba.as_raw()),
    };
    clipboard
        .set_image(data)
        .map_err(|e| format!("复制图像失败: {e}"))
}

pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("剪贴板不可用: {e}"))?;
    clipboard
        .set_text(text)
        .map_err(|e| format!("复制文本失败: {e}"))
}

pub fn move_to_trash(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| format!("移至回收站失败: {e}"))
}

pub fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("explorer.exe");
        cmd.arg("/select,").arg(path);
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("打开资源管理器失败: {e}"))
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R"])
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("打开访达失败: {e}"))
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        if let Some(parent) = path.parent() {
            std::process::Command::new("xdg-open")
                .arg(parent)
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("打开文件夹失败: {e}"))
        } else {
            Err("无父目录".into())
        }
    }
}

pub fn save_image(rgba: &RgbaImage, target: &Path, quality: u8) -> Result<(), String> {
    let format = ImageFormat::from_path(target)
        .map_err(|_| "不支持的导出格式（可选 PNG / JPG / WebP / BMP / TIFF）".to_string())?;
    let img = DynamicImage::ImageRgba8(rgba.clone());
    let res = match format {
        ImageFormat::Jpeg => {
            let mut out =
                std::io::BufWriter::new(std::fs::File::create(target).map_err(|e| e.to_string())?);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
                .encode_image(&img)
                .map_err(|e| e.to_string())
        }
        ImageFormat::WebP => {
            let mut out =
                std::io::BufWriter::new(std::fs::File::create(target).map_err(|e| e.to_string())?);
            image::codecs::webp::WebPEncoder::new_lossless(&mut out)
                .write_image(
                    img.as_bytes(),
                    img.width(),
                    img.height(),
                    img.color().into(),
                )
                .map_err(|e| e.to_string())
        }
        _ => img
            .save_with_format(target, format)
            .map_err(|e| e.to_string()),
    };
    res.map_err(|e| format!("保存失败: {e}"))
}
