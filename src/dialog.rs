//! Windows 原生文件对话框（Win32 通用对话框，无外部构建脚本依赖）。
//!
//! 使用 `GetOpenFileNameW` / `GetSaveFileNameW` / `SHBrowseForFolderW`，
//! 避免引入需要自定义 build script 的对话框库。

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::Once;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_ALLOWMULTISELECT, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_HIDEREADONLY, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Shell::{
    BIF_EDITBOX, BIF_NEWDIALOGSTYLE, BIF_NONEWFOLDERBUTTON, BIF_RETURNONLYFSDIRS, BROWSEINFOW,
    SHBrowseForFolderW, SHGetPathFromIDListW,
};
use windows::core::{PCWSTR, PWSTR};

const IMAGE_FILTER: &str = "图片文件\0\
*.jpg;*.jpeg;*.png;*.gif;*.webp;*.bmp;*.tif;*.tiff;*.ico;*.tga;*.pnm;*.pbm;*.pgm;*.ppm;*.qoi;*.dds;*.exr;*.hdr;*.ff;*.avif;*.jxl;*.heic;*.heif\0\
所有文件\0*.*\0\0";

static COM_INIT: Once = Once::new();

fn ensure_com() {
    COM_INIT.call_once(|| unsafe {
        // RPC_E_CHANGED_MODE 等失败可忽略：目录浏览对话框在非 COM 线程也能自行初始化。
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    });
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 构造 `lpstrFilter` 需要的双 NUL 结尾 UTF-16 缓冲区。
fn wide_filter(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v.push(0);
    v
}

fn initial_dir_wide(dir: Option<&Path>) -> Option<Vec<u16>> {
    dir.filter(|d| d.exists())
        .map(|d| wide(&d.to_string_lossy()))
}

fn pcwstr(v: Option<&Vec<u16>>) -> PCWSTR {
    v.map(|x| PCWSTR(x.as_ptr())).unwrap_or_default()
}

/// 解析 Explorer 风格的多选结果：单文件为完整路径，多文件为「目录 + 文件名...」。
fn parse_multi_select(buf: &[u16]) -> Vec<PathBuf> {
    let mut segments: Vec<String> = Vec::new();
    let mut cur: Vec<u16> = Vec::new();
    for &unit in buf {
        if unit == 0 {
            if cur.is_empty() {
                if !segments.is_empty() {
                    break; // 双 NUL 结束
                }
            } else {
                segments.push(String::from_utf16_lossy(&cur));
                cur.clear();
            }
        } else {
            cur.push(unit);
        }
    }
    if segments.is_empty() {
        return Vec::new();
    }
    if segments.len() == 1 {
        return vec![PathBuf::from(&segments[0])];
    }
    let dir = PathBuf::from(&segments[0]);
    segments[1..].iter().map(|name| dir.join(name)).collect()
}

/// 打开图片文件（支持多选）。
pub fn pick_image_files(initial_dir: Option<&Path>) -> Option<Vec<PathBuf>> {
    ensure_com();
    let filter = wide_filter(IMAGE_FILTER);
    let init = initial_dir_wide(initial_dir);
    let mut buf = vec![0u16; 65_536];

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = HWND::default();
    ofn.lpstrFilter = PCWSTR(filter.as_ptr());
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = PWSTR(buf.as_mut_ptr());
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrInitialDir = pcwstr(init.as_ref());
    ofn.Flags = OFN_EXPLORER
        | OFN_FILEMUSTEXIST
        | OFN_PATHMUSTEXIST
        | OFN_HIDEREADONLY
        | OFN_ALLOWMULTISELECT;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) }.as_bool();
    if !ok {
        return None;
    }
    let files = parse_multi_select(&buf);
    (!files.is_empty()).then_some(files)
}

/// 选择文件夹。
pub fn pick_folder(_initial_dir: Option<&Path>) -> Option<PathBuf> {
    ensure_com();
    let title = wide("选择图片文件夹");
    let mut display = vec![0u16; 260];
    let mut bi: BROWSEINFOW = unsafe { std::mem::zeroed() };
    bi.hwndOwner = HWND::default();
    bi.pszDisplayName = PWSTR(display.as_mut_ptr());
    bi.lpszTitle = PCWSTR(title.as_ptr());
    bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_NONEWFOLDERBUTTON | BIF_EDITBOX;
    bi.lParam = LPARAM(0);

    let pidl = unsafe { SHBrowseForFolderW(&bi) };
    if pidl.is_null() {
        return None;
    }
    let mut path = [0u16; 260];
    let ok = unsafe { SHGetPathFromIDListW(pidl, &mut path) }.as_bool();
    unsafe { CoTaskMemFree(Some(pidl as *const c_void)) };
    if !ok {
        return None;
    }
    let end = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    let s = String::from_utf16_lossy(&path[..end]);
    (!s.is_empty()).then(|| PathBuf::from(s))
}

/// 另存为图片。
pub fn save_image_file(
    initial_dir: Option<&Path>,
    default_name: &str,
    extension: &str,
) -> Option<PathBuf> {
    ensure_com();
    let filter = wide_filter(IMAGE_FILTER);
    let init = initial_dir_wide(initial_dir);
    let def_ext = wide(extension);
    let mut buf = wide(default_name);
    buf.resize(1024, 0);

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = HWND::default();
    ofn.lpstrFilter = PCWSTR(filter.as_ptr());
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = PWSTR(buf.as_mut_ptr());
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrInitialDir = pcwstr(init.as_ref());
    ofn.lpstrDefExt = PCWSTR(def_ext.as_ptr());
    ofn.Flags = OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY;

    let ok = unsafe { GetSaveFileNameW(&mut ofn) }.as_bool();
    if !ok {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..end]);
    (!s.is_empty()).then(|| PathBuf::from(s))
}
