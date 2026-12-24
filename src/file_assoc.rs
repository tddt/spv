//! Windows 文件关联（仅写入当前用户 HKCU，无需管理员权限）。
//!
//! 每个扩展名使用独立 ProgID `SPV.<ext>`，关联到当前 exe：
//!   HKCU\Software\Classes\.ext                      -> "SPV.ext"
//!   HKCU\Software\Classes\SPV.ext                   -> "SPV 图像文件"
//!   HKCU\Software\Classes\SPV.ext\DefaultIcon       -> "\"<exe>\",0"
//!   HKCU\Software\Classes\SPV.ext\shell\open\command -> "\"<exe>\" \"%1\""
//!
//! 还原：在「设置 → 文件关联」点「取消全部关联」，或删除上述注册表项。

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, REG_SZ, REG_VALUE_TYPE,
    RegCloseKey, RegCreateKeyW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW,
};
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

/// 本程序真正能解码的图片格式（与 `image` crate 启用的解码器对应）。
pub const COMMON_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "bmp", "tiff", "ico"];
pub const EXTRA_EXTENSIONS: &[&str] = &[
    "jpe", "jfif", "dib", "tif", "cur", "tga", "pnm", "pbm", "pgm", "ppm", "pam", "qoi", "dds",
    "hdr", "exr", "ff",
];
pub const ALL_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "tiff", "ico", "jpe", "jfif", "dib", "tif", "cur",
    "tga", "pnm", "pbm", "pgm", "ppm", "pam", "qoi", "dds", "hdr", "exr", "ff",
];

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn prog_id(ext: &str) -> String {
    format!("SPV.{ext}")
}

fn classes_subkey(ext: &str) -> String {
    format!(r"Software\Classes\.{ext}")
}

fn prog_subkey(ext: &str, suffix: &str) -> String {
    if suffix.is_empty() {
        format!(r"Software\Classes\{}", prog_id(ext))
    } else {
        format!(r"Software\Classes\{}\{suffix}", prog_id(ext))
    }
}

fn open_key(path: &str, write: bool) -> Option<HKEY> {
    let mut handle = HKEY::default();
    let p = wide(path);
    let access = if write {
        KEY_SET_VALUE
    } else {
        KEY_QUERY_VALUE
    };
    // SAFETY: valid wide string and out-pointer; handle closed by caller.
    unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(p.as_ptr()),
            None,
            access,
            &mut handle,
        )
        .is_ok()
        .then_some(handle)
    }
}

fn create_key(path: &str) -> Option<HKEY> {
    let mut handle = HKEY::default();
    let p = wide(path);
    // SAFETY: valid wide string and out-pointer; handle closed by caller.
    unsafe {
        RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()), &mut handle)
            .is_ok()
            .then_some(handle)
    }
}

fn close_key(handle: HKEY) {
    // SAFETY: handle is owned and not used afterwards.
    unsafe {
        let _ = RegCloseKey(handle);
    }
}

fn read_default_value(path: &str) -> Option<String> {
    let handle = open_key(path, false)?;
    let mut buf = [0u16; 2048];
    let mut len = (buf.len() * 2) as u32;
    let mut ty = REG_VALUE_TYPE::default();
    let name = wide("");
    // SAFETY: buf is large enough and len is its byte size.
    let res = unsafe {
        RegQueryValueExW(
            handle,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr().cast::<u8>()),
            Some(&mut len),
        )
    };
    close_key(handle);
    if res.is_err() || ty != REG_SZ {
        return None;
    }
    let chars = (len as usize / 2).min(buf.len());
    Some(
        String::from_utf16_lossy(&buf[..chars])
            .trim_end_matches('\0')
            .to_string(),
    )
}

fn write_value(path: &str, value: &str) -> Result<(), String> {
    let handle = create_key(path).ok_or_else(|| format!("无法创建注册表项 {path}"))?;
    let bytes: Vec<u8> = wide(value).iter().flat_map(|u| u.to_le_bytes()).collect();
    let name = wide("");
    // SAFETY: bytes outlives the call and matches REG_SZ UTF-16 layout.
    let res = unsafe { RegSetValueExW(handle, PCWSTR(name.as_ptr()), None, REG_SZ, Some(&bytes)) };
    close_key(handle);
    (res == ERROR_SUCCESS)
        .then_some(())
        .ok_or_else(|| format!("写入注册表失败: {res:?}"))
}

fn write_named_value(path: &str, value_name: &str) -> Result<(), String> {
    let handle = create_key(path).ok_or_else(|| format!("无法创建注册表项 {path}"))?;
    let name = wide(value_name);
    let empty: [u8; 2] = [0, 0];
    // SAFETY: fixed empty REG_SZ buffer.
    let res = unsafe { RegSetValueExW(handle, PCWSTR(name.as_ptr()), None, REG_SZ, Some(&empty)) };
    close_key(handle);
    (res == ERROR_SUCCESS)
        .then_some(())
        .ok_or_else(|| format!("写入注册表失败: {res:?}"))
}

fn delete_named_value(path: &str, value_name: &str) {
    if let Some(handle) = open_key(path, true) {
        let name = wide(value_name);
        // SAFETY: valid handle and value name.
        unsafe {
            let _ = RegDeleteValueW(handle, PCWSTR(name.as_ptr()));
        }
        close_key(handle);
    }
}

pub fn current_exe() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

fn command_line(exe: &std::path::Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

/// 该扩展名是否已关联到当前 exe 的 ProgID。
pub fn is_associated(ext: &str) -> bool {
    let Some(exe) = current_exe() else {
        return false;
    };
    let Some(prog) = read_default_value(&classes_subkey(ext)) else {
        return false;
    };
    if prog != prog_id(ext) {
        return false;
    }
    read_default_value(&prog_subkey(ext, r"shell\open\command"))
        .is_some_and(|cmd| cmd.eq_ignore_ascii_case(&command_line(&exe)))
}

pub fn associated_count() -> usize {
    ALL_EXTENSIONS
        .iter()
        .filter(|ext| is_associated(ext))
        .count()
}

pub fn set_associated(ext: &str, enable: bool) -> Result<(), String> {
    let exe = current_exe().ok_or("无法获取当前程序路径")?;
    if enable {
        write_value(&prog_subkey(ext, ""), "SPV 图像文件")?;
        write_value(
            &prog_subkey(ext, "DefaultIcon"),
            &format!("\"{}\",0", exe.display()),
        )?;
        write_value(
            &prog_subkey(ext, r"shell\open\command"),
            &command_line(&exe),
        )?;
        write_value(&classes_subkey(ext), &prog_id(ext))?;
        write_named_value(
            &format!(r"Software\Classes\.{ext}\OpenWithProgids"),
            &prog_id(ext),
        )?;
    } else {
        // 只清理属于本程序的关联，不动其他软件的默认程序
        if read_default_value(&classes_subkey(ext)).as_deref() == Some(prog_id(ext).as_str()) {
            delete_named_value(&classes_subkey(ext), "");
        }
        delete_named_value(
            &format!(r"Software\Classes\.{ext}\OpenWithProgids"),
            &prog_id(ext),
        );
        let prog = wide(&prog_id(ext));
        // SAFETY: valid wide string.
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(prog.as_ptr()));
        }
    }
    // 通知资源管理器刷新图标与关联
    // SAFETY: no pointers required for SHCNE_ASSOCCHANGED.
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

pub fn set_all(enable: bool) -> Result<usize, String> {
    for ext in ALL_EXTENSIONS {
        set_associated(ext, enable)?;
    }
    Ok(ALL_EXTENSIONS.len())
}

/// 检测是否存在第三方 UserChoice 覆盖（可能导致双击仍走别的程序）。
pub fn has_user_choice_overrides() -> bool {
    ALL_EXTENSIONS.iter().any(|ext| {
        let path = format!(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{ext}\UserChoice"
        );
        read_default_value(&path).is_some_and(|p| p != prog_id(ext))
    })
}

/// 读取 Windows「应用模式」深浅色偏好（`AppsUseLightTheme`）。
/// 直接调用 Win32 注册表 API，避免启动 `reg.exe` 子进程（附带控制台窗口，且可能被安全策略拦截）。
pub fn system_uses_dark_theme() -> bool {
    let Some(handle) = open_key(
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        false,
    ) else {
        return true;
    };
    let name = wide("AppsUseLightTheme");
    let mut data: u32 = 1;
    let mut len = std::mem::size_of::<u32>() as u32;
    let mut ty = REG_VALUE_TYPE::default();
    // SAFETY: `data` is a valid u32 out-buffer and `len` is its byte size.
    let res = unsafe {
        RegQueryValueExW(
            handle,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut ty),
            Some(std::ptr::addr_of_mut!(data).cast::<u8>()),
            Some(&mut len),
        )
    };
    close_key(handle);
    if res.is_err() || ty != REG_DWORD || len as usize != std::mem::size_of::<u32>() {
        return true;
    }
    data == 0
}

/// 打开 Windows 11/10 的「默认应用」设置页，供用户手动确认 UserChoice。
pub fn open_default_apps_settings() -> Result<(), String> {
    let verb = wide("open");
    let target = wide("ms-settings:defaultapps");
    // SAFETY: both strings are null-terminated wide buffers.
    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(target.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if res.0 as usize > 32 {
        Ok(())
    } else {
        Err(format!("打开系统设置失败（代码 {}）", res.0 as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "writes and restores a temporary HKCU file association"]
    fn associate_roundtrip() {
        let ext = "png";
        let originally_associated = is_associated(ext);
        set_associated(ext, true).expect("associate png");
        assert!(
            is_associated(ext),
            "png should be associated with current exe"
        );
        set_associated(ext, false).expect("restore png");
        assert!(!is_associated(ext), "SPV association should be removed");
        if originally_associated {
            set_associated(ext, true).expect("restore original SPV association");
        }
    }
}
