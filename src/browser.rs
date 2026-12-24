use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::config::SortKey;

/// Extensions we attempt to open. Formats beyond `image`'s built-in decoders
/// (AVIF / JXL / HEIC) are listed so they show up with a clear error message
/// if the optional decoder feature is not available.
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "gif", "webp", "bmp", "dib", "tif", "tiff", "ico", "cur",
    "tga", "pnm", "pbm", "pgm", "ppm", "pam", "qoi", "dds", "hdr", "exr", "ff", "avif", "avifs",
    "jxl", "heic", "heif",
];

#[derive(Debug, Clone)]
pub struct MediaFile {
    pub path: PathBuf,
    pub name: String,
    pub ext: String,
    pub size: u64,
    pub modified: SystemTime,
}

impl MediaFile {
    pub fn from_path(path: PathBuf) -> Option<Self> {
        let name = path.file_name()?.to_string_lossy().into_owned();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let meta = fs::metadata(&path).ok()?;
        Some(Self {
            path,
            name,
            ext,
            size: meta.len(),
            modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        })
    }
}

pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| SUPPORTED_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Natural comparison so `img2.jpg` comes before `img10.jpg`.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&ac), Some(&bc)) => {
                if ac.is_ascii_digit() && bc.is_ascii_digit() {
                    let mut an = 0u128;
                    let mut bn = 0u128;
                    while let Some(&d) = ai.peek() {
                        if d.is_ascii_digit() {
                            an = an
                                .saturating_mul(10)
                                .saturating_add((d as u8 - b'0') as u128);
                            ai.next();
                        } else {
                            break;
                        }
                    }
                    while let Some(&d) = bi.peek() {
                        if d.is_ascii_digit() {
                            bn = bn
                                .saturating_mul(10)
                                .saturating_add((d as u8 - b'0') as u128);
                            bi.next();
                        } else {
                            break;
                        }
                    }
                    match an.cmp(&bn) {
                        Ordering::Equal => continue,
                        other => return other,
                    }
                } else {
                    let ac = ac.to_ascii_lowercase();
                    let bc = bc.to_ascii_lowercase();
                    match ac.cmp(&bc) {
                        Ordering::Equal => {
                            ai.next();
                            bi.next();
                        }
                        other => return other,
                    }
                }
            }
        }
    }
}

pub fn sort_files(files: &mut [MediaFile], key: SortKey, desc: bool) {
    files.sort_by(|a, b| {
        let ord = match key {
            SortKey::Name => natural_cmp(&a.name, &b.name),
            SortKey::Modified => a.modified.cmp(&b.modified),
            SortKey::Size => a.size.cmp(&b.size),
            SortKey::Type => a
                .ext
                .cmp(&b.ext)
                .then_with(|| natural_cmp(&a.name, &b.name)),
        };
        if desc { ord.reverse() } else { ord }
    });
}

pub fn scan_directory(dir: &Path, recursive: bool, key: SortKey, desc: bool) -> Vec<MediaFile> {
    let mut files = Vec::new();
    collect(dir, recursive, 0, &mut files);
    sort_files(&mut files, key, desc);
    files
}

fn collect(dir: &Path, recursive: bool, depth: usize, out: &mut Vec<MediaFile>) {
    if depth > 12 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            if recursive
                && !path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n.starts_with('.'))
            {
                collect(&path, recursive, depth + 1, out);
            }
        } else if ft.is_file() && is_supported(&path) {
            if let Some(mf) = MediaFile::from_path(path) {
                out.push(mf);
            }
        }
    }
}

/// Called when a single file is dropped onto the window: if the parent folder
/// has images, load the folder and select that file; otherwise load just the file.
pub fn open_target(
    path: PathBuf,
    recursive: bool,
    key: SortKey,
    desc: bool,
) -> (PathBuf, Vec<MediaFile>, Option<usize>) {
    if path.is_dir() {
        let files = scan_directory(&path, recursive, key, desc);
        return (path, files, None);
    }
    if is_supported(&path) {
        if let Some(parent) = path.parent() {
            let mut files = scan_directory(parent, false, key, desc);
            if let Some(idx) = files.iter().position(|f| f.path == path) {
                return (parent.to_path_buf(), files, Some(idx));
            }
        }
        if let Some(mf) = MediaFile::from_path(path.clone()) {
            return (
                path.parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| PathBuf::from("/")),
                vec![mf],
                Some(0),
            );
        }
    }
    (path, Vec::new(), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort_order() {
        let mut names = vec!["img10.png", "img2.png", "img1.png", "IMG3.PNG"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, vec!["img1.png", "img2.png", "IMG3.PNG", "img10.png"]);
    }

    #[test]
    fn extension_detection() {
        assert!(is_supported(Path::new("photo.JPEG")));
        assert!(is_supported(Path::new("a.webp")));
        assert!(!is_supported(Path::new("readme.txt")));
    }
}
