use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::time::UNIX_EPOCH;

use exif::{In, Reader, Tag};

#[derive(Debug, Clone, Default)]
pub struct ImageMeta {
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub file_size: u64,
    pub modified: String,
    pub entries: Vec<(String, String)>,
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

fn format_time(secs: u64) -> String {
    // Local time formatting without pulling chrono: use PowerShell-free pure Rust conversion.
    // UTC timestamp -> civil date via Howard Hinnant's algorithm, then display as UTC+local offset hint.
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {hour:02}:{minute:02}:{second:02}")
}

pub fn modified_string(path: &Path) -> String {
    match std::fs::metadata(path).and_then(|m| m.modified()) {
        Ok(t) => match t.duration_since(UNIX_EPOCH) {
            Ok(d) => format_time(d.as_secs()),
            Err(_) => "-".into(),
        },
        Err(_) => "-".into(),
    }
}

pub fn collect(path: &Path, dimensions: Option<(u32, u32)>) -> ImageMeta {
    let (width, height) = dimensions.unwrap_or((0, 0));
    let format = image::ImageFormat::from_path(path)
        .map(|f| format!("{:?}", f).to_uppercase())
        .unwrap_or_else(|_| {
            path.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_uppercase())
                .unwrap_or_else(|| "UNKNOWN".into())
        });

    let mut meta = ImageMeta {
        width,
        height,
        format,
        file_size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        modified: modified_string(path),
        entries: Vec::new(),
    };

    meta.entries.push((
        "文件".into(),
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
    ));
    meta.entries.push(("格式".into(), meta.format.clone()));
    if width > 0 {
        meta.entries
            .push(("尺寸".into(), format!("{width} × {height}")));
        meta.entries.push((
            "像素".into(),
            format!("{} MP", (width as f64 * height as f64 / 1e6)),
        ));
    }
    meta.entries
        .push(("大小".into(), format_bytes(meta.file_size)));
    meta.entries
        .push(("修改时间".into(), meta.modified.clone()));

    if let Ok(file) = File::open(path) {
        if let Ok(exif) = Reader::new().read_from_container(&mut BufReader::new(file)) {
            let tags: [(Tag, &str); 18] = [
                (Tag::Make, "相机品牌"),
                (Tag::Model, "相机型号"),
                (Tag::LensModel, "镜头"),
                (Tag::DateTimeOriginal, "拍摄时间"),
                (Tag::DateTime, "EXIF 时间"),
                (Tag::ExposureTime, "快门"),
                (Tag::FNumber, "光圈"),
                (Tag::PhotographicSensitivity, "ISO"),
                (Tag::FocalLength, "焦距"),
                (Tag::FocalLengthIn35mmFilm, "等效焦距"),
                (Tag::ExposureBiasValue, "曝光补偿"),
                (Tag::MeteringMode, "测光模式"),
                (Tag::Flash, "闪光灯"),
                (Tag::WhiteBalance, "白平衡"),
                (Tag::ColorSpace, "色彩空间"),
                (Tag::Software, "软件"),
                (Tag::Artist, "作者"),
                (Tag::ImageDescription, "描述"),
            ];
            for (tag, label) in tags {
                if let Some(field) = exif.get_field(tag, In::PRIMARY) {
                    let value = field.display_value().to_string();
                    if !value.is_empty() && value != "None" {
                        meta.entries.push((label.into(), value));
                    }
                }
            }
            if exif.get_field(Tag::GPSLatitude, In::PRIMARY).is_some() {
                meta.entries.push(("GPS".into(), "包含定位信息".into()));
            }
        }
    }

    meta
}
