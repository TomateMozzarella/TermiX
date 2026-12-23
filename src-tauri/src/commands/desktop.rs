use crate::error::AppError;
#[tauri::command]
pub fn set_title_bar_appearance(window: tauri::WebviewWindow, dark: bool, custom: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
        };
        let Ok(hwnd) = window.hwnd() else { return };
        // COLORREF packs colours as 0x00BBGGRR. Keep the native window frame.
        let (caption, text): (u32, u32) = if !custom {
            (u32::MAX, u32::MAX) // Use the system colours in high contrast.
        } else if dark {
            (0x002b1d14, 0x00efe3db)
        } else {
            (0x00ffffff, 0x00473023)
        };
        for (attribute, colour) in [(DWMWA_CAPTION_COLOR, caption), (DWMWA_TEXT_COLOR, text)] {
            // Older Windows versions ignore unsupported caption attributes.
            unsafe {
                DwmSetWindowAttribute(
                    hwnd.0 as _,
                    attribute as u32,
                    (&colour as *const u32).cast(),
                    size_of::<u32>() as u32,
                );
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (window, dark, custom);
}

#[tauri::command]
pub fn ui_ready(window: tauri::WebviewWindow) -> Result<(), AppError> {
    window.show().map_err(|_| "window_unavailable".into())
}

#[tauri::command]
pub async fn open_project_link(app: tauri::AppHandle, page: String) -> Result<(), AppError> {
    let suffix = match page.as_str() {
        "project" => "",
        "changelog" => concat!("/releases/tag/v", env!("CARGO_PKG_VERSION")),
        "updates" => "/releases",
        "documentation" => "#readme",
        _ => return Err("invalid_project_link".into()),
    };
    let url = format!("https://github.com/TomateMozzarella/TermiX{suffix}");
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE},
            UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW},
        };
        let (sender, receiver) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let open = || {
                let target: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
                // Windows opens the allowlisted HTTPS URL using its registered handler.
                let result = unsafe {
                    let initialized = CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
                    if initialized < 0 {
                        return Err("open_project_link_failed".to_string());
                    }
                    let mut launch: SHELLEXECUTEINFOW = std::mem::zeroed();
                    launch.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
                    launch.lpFile = target.as_ptr();
                    launch.nShow = 1; // SW_SHOWNORMAL
                    let result = ShellExecuteExW(&mut launch);
                    CoUninitialize();
                    result
                };
                if result == 0 {
                    Err("open_project_link_failed".into())
                } else {
                    Ok(())
                }
            };
            let _ = sender.send(open());
        }).map_err(|_| "open_project_link_failed")?;
        receiver.await.map_err(|_| "open_project_link_failed".to_string())?
        .map_err(AppError::from)
    }
    #[cfg(not(windows))]
    let _ = app;
    #[cfg(target_os = "linux")]
    let opener = "xdg-open";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    return Err("open_project_link_failed".into());
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let mut child = std::process::Command::new(opener)
            .arg(url)
            .spawn()
            .map_err(|_| "open_project_link_failed".to_string())?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

#[tauri::command]
pub fn write_terminal_clipboard(window: tauri::WebviewWindow, text: String) -> Result<(), AppError> {
    const LIMIT: usize = 8 * 1024 * 1024;
    if text.len() > LIMIT {
        return Err("clipboard_too_large".into());
    }
    if text.contains('\0') {
        return Err("clipboard_unavailable".into());
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            Foundation::GlobalFree,
            System::{
                DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
                Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
                Ole::CF_UNICODETEXT,
            },
        };

        let owner = window.hwnd().map_err(|_| "clipboard_unavailable")?.0;
        let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        // Allocate and fill the movable buffer before opening the clipboard.
        // On success the clipboard owns it; otherwise this function frees it.
        unsafe {
            let buffer = GlobalAlloc(GMEM_MOVEABLE, units.len() * size_of::<u16>());
            if buffer.is_null() {
                return Err("clipboard_unavailable".into());
            }
            let pointer = GlobalLock(buffer).cast::<u16>();
            if pointer.is_null() {
                GlobalFree(buffer);
                return Err("clipboard_unavailable".into());
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), pointer, units.len());
            GlobalUnlock(buffer);
            if OpenClipboard(owner as windows_sys::Win32::Foundation::HWND) == 0 {
                GlobalFree(buffer);
                return Err("clipboard_unavailable".into());
            }
            let written = EmptyClipboard() != 0
                && !SetClipboardData(CF_UNICODETEXT.into(), buffer).is_null();
            CloseClipboard();
            if written {
                Ok(())
            } else {
                GlobalFree(buffer);
                Err("clipboard_unavailable".into())
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        Err("clipboard_unavailable".into())
    }
}

#[tauri::command]
pub fn read_terminal_clipboard() -> Result<String, AppError> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::{
            DataExchange::{
                CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
            },
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::CF_UNICODETEXT,
        };
        const LIMIT: usize = 256 * 1024;
        // Clipboard and memory handles are valid only until unlocked and closed on this thread.
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err("clipboard_unavailable".into());
            }
            let result = (|| {
                if IsClipboardFormatAvailable(CF_UNICODETEXT.into()) == 0 {
                    return Ok(String::new());
                }
                let handle = GetClipboardData(CF_UNICODETEXT.into());
                if handle.is_null() {
                    return Err("clipboard_unavailable");
                }
                let units = (GlobalSize(handle) / 2).min(LIMIT + 1);
                if units == 0 {
                    return Err("clipboard_unavailable");
                }
                let pointer = GlobalLock(handle).cast::<u16>();
                if pointer.is_null() {
                    return Err("clipboard_unavailable");
                }
                let data = std::slice::from_raw_parts(pointer, units);
                let text = data
                    .iter()
                    .position(|&unit| unit == 0)
                    .ok_or("clipboard_too_large")
                    .map(|end| String::from_utf16_lossy(&data[..end]));
                GlobalUnlock(handle);
                let text = text?;
                if text.len() > LIMIT {
                    return Err("clipboard_too_large");
                }
                Ok(text)
            })();
            CloseClipboard();
            result.map_err(AppError::from)
        }
    }
    #[cfg(not(windows))]
    Err("clipboard_unavailable".into())
}
