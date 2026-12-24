//! Windows 单实例机制：命名互斥保证全局只有一个主窗口，
//! 后续启动通过 `WM_COPYDATA` 把命令行传入的图片路径转发给已有实例并激活其窗口。

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_CLASS_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM,
    LRESULT, WPARAM,
};
#[cfg(windows)]
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
#[cfg(windows)]
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(windows)]
use windows::Win32::System::Threading::CreateMutexW;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, FindWindowW, GetMessageW,
    GetWindowTextLengthW, GetWindowTextW, HWND_TOP, IsWindowVisible, MSG, PostQuitMessage,
    RegisterClassW, SMTO_ABORTIFHUNG, SMTO_NORMAL, SW_RESTORE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SendMessageTimeoutW, SetForegroundWindow, SetWindowPos, ShowWindow,
    TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COPYDATA, WM_DESTROY, WNDCLASSW,
};
#[cfg(windows)]
use windows::core::PCWSTR;

#[cfg(windows)]
const MUTEX_NAME: &str = r"Local\SPV_SingleInstance_Mutex_7b3d";
#[cfg(windows)]
const RECEIVER_CLASS: &str = "SPV_SingleInstance_Receiver_7b3d";
#[cfg(windows)]
const MAIN_WINDOW_TITLE: &str = "简单图片浏览器";

static INCOMING_TX: OnceLock<Mutex<Option<Sender<Vec<PathBuf>>>>> = OnceLock::new();
static REPAINT_CTX: OnceLock<egui::Context> = OnceLock::new();

/// 主窗口首次绘制时登记 egui Context，用于跨线程唤醒空闲中的事件循环。
pub fn register_context(ctx: &egui::Context) {
    if REPAINT_CTX.get().is_none() {
        let _ = REPAINT_CTX.set(ctx.clone());
    }
}

pub struct Instance {
    /// 主实例用来接收后续启动转发过来的路径；非 Windows 平台为 None。
    pub incoming: Option<Receiver<Vec<PathBuf>>>,
    #[cfg(windows)]
    _mutex: windows::Win32::Foundation::HANDLE,
}

/// 返回 `Some` 表示本进程成为唯一主实例；`None` 表示已有实例，本进程应直接退出。
pub fn acquire(startup_args: &[String]) -> Option<Instance> {
    #[cfg(windows)]
    {
        unsafe {
            let name = wide(MUTEX_NAME);
            let mutex = match CreateMutexW(None, false, PCWSTR(name.as_ptr())) {
                Ok(h) => h,
                Err(_) => {
                    return Some(Instance {
                        incoming: None,
                        _mutex: Default::default(),
                    });
                }
            };
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = windows::Win32::Foundation::CloseHandle(mutex);
                forward_to_existing(startup_args);
                return None;
            }

            let (tx, rx) = mpsc::channel::<Vec<PathBuf>>();
            INCOMING_TX
                .set(Mutex::new(Some(tx)))
                .expect("single instance sender initialized once");
            let (ready_tx, ready_rx) = mpsc::channel::<()>();
            std::thread::spawn(move || receiver_loop(ready_tx));
            // 等待隐藏接收窗口就绪，避免紧随其后的第二次启动找不到窗口
            let _ = ready_rx.recv_timeout(std::time::Duration::from_secs(2));

            return Some(Instance {
                incoming: Some(rx),
                _mutex: mutex,
            });
        }
    }

    #[cfg(not(windows))]
    {
        let _ = startup_args;
        Some(Instance { incoming: None })
    }
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[cfg(windows)]
fn encode_args(args: &[String]) -> Vec<u8> {
    let mut units: Vec<u16> = Vec::new();
    for arg in args {
        units.extend(arg.encode_utf16());
        units.push(0);
    }
    if units.is_empty() {
        units.push(0);
    }
    let mut bytes = Vec::with_capacity(units.len() * 2);
    for u in units {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    bytes
}

#[cfg(windows)]
fn decode_args(bytes: &[u8]) -> Vec<PathBuf> {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    units
        .split(|&u| u == 0)
        .filter(|s| !s.is_empty())
        .map(|s| PathBuf::from(String::from_utf16_lossy(s)))
        .collect()
}

#[cfg(windows)]
unsafe fn forward_to_existing(args: &[String]) {
    let payload = encode_args(args);
    // 主实例正在初始化时接收窗口可能还没建好，短暂轮询等待
    let class_name = wide(RECEIVER_CLASS);
    let mut receiver = HWND::default();
    for _ in 0..20 {
        receiver = unsafe { FindWindowW(PCWSTR(class_name.as_ptr()), None) }.unwrap_or_default();
        if !receiver.0.is_null() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if !receiver.0.is_null() {
        let cds = COPYDATASTRUCT {
            dwData: 1,
            cbData: payload.len() as u32,
            lpData: payload.as_ptr() as *mut std::ffi::c_void,
        };
        let mut result: usize = 0;
        let _ = unsafe {
            SendMessageTimeoutW(
                receiver,
                WM_COPYDATA,
                WPARAM(0),
                LPARAM(&cds as *const COPYDATASTRUCT as isize),
                SMTO_ABORTIFHUNG | SMTO_NORMAL,
                2000,
                Some(&mut result),
            )
        };
    }

    // 把已有主窗口还原并置前
    unsafe extern "system" fn enum_cb(hwnd: HWND, _: LPARAM) -> windows::core::BOOL {
        if unsafe { IsWindowVisible(hwnd) }.into() {
            let len = unsafe { GetWindowTextLengthW(hwnd) };
            if len > 0 {
                let mut buf = vec![0u16; len as usize + 1];
                unsafe { GetWindowTextW(hwnd, &mut buf) };
                if String::from_utf16_lossy(&buf[..len as usize]) == MAIN_WINDOW_TITLE {
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                        let _ = SetWindowPos(
                            hwnd,
                            Some(HWND_TOP),
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                        );
                        let _ = SetForegroundWindow(hwnd);
                    }
                }
            }
        }
        windows::Win32::Foundation::TRUE
    }
    let _ = unsafe { EnumWindows(Some(enum_cb), LPARAM(0)) };
}

#[cfg(windows)]
unsafe extern "system" fn receiver_proc(
    hwnd: HWND,
    msg: u32,
    _wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COPYDATA => {
            let cds = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
            if cds.dwData == 1 && !cds.lpData.is_null() && cds.cbData >= 2 {
                let bytes = unsafe {
                    std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize)
                };
                let paths = decode_args(bytes);
                if !paths.is_empty() {
                    if let Some(tx) = INCOMING_TX
                        .get()
                        .and_then(|cell| cell.lock().ok())
                        .and_then(|guard| guard.as_ref().cloned())
                    {
                        let _ = tx.send(paths);
                        if let Some(ctx) = REPAINT_CTX.get() {
                            ctx.request_repaint();
                        }
                    }
                }
            }
            LRESULT(1)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, _wparam, lparam) },
    }
}

#[cfg(windows)]
fn receiver_loop(ready_tx: Sender<()>) {
    unsafe {
        let hmodule = GetModuleHandleW(None).unwrap_or_default();
        let hinstance = HINSTANCE(hmodule.0);
        let class_name = wide(RECEIVER_CLASS);
        let class = WNDCLASSW {
            lpfnWndProc: Some(receiver_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            let _ = ready_tx.send(());
            return;
        }
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            None,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance),
            None,
        )
        .unwrap_or_default();
        let _ = ready_tx.send(());
        if hwnd.0.is_null() {
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
