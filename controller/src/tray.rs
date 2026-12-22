use crate::ipc::{Command, Tx};
use std::sync::OnceLock;
use windows::{
    Win32::{
        Foundation::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};
static TX: OnceLock<Tx> = OnceLock::new();
static ICON: OnceLock<usize> = OnceLock::new();
const CALLBACK: u32 = WM_APP + 10;
fn icon(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut tip = [0u16; 128];
    for (v, c) in tip.iter_mut().zip("GoXLR Control Studio".encode_utf16()) {
        *v = c
    }
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: CALLBACK,
        hIcon: HICON(*ICON.get_or_init(|| unsafe {
            let path = std::env::current_exe()
                .unwrap_or_default()
                .with_file_name("Studio.Editor.exe");
            let h = ExtractIconW(None, &windows::core::HSTRING::from(path.as_os_str()), 0);
            if h.0 as usize <= 1 {
                LoadIconW(None, IDI_APPLICATION).unwrap_or_default().0 as usize
            } else {
                h.0 as usize
            }
        }) as *mut _),
        szTip: tip,
        ..Default::default()
    }
}
unsafe extern "system" fn handler(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == CALLBACK {
            let action = match lp.0 as u32 {
                WM_LBUTTONUP => Some(Command::Open),
                WM_RBUTTONUP => {
                    if let Ok(menu) = CreatePopupMenu() {
                        let _ = AppendMenuW(menu, MF_STRING, 1, w!("Studio öffnen"));
                        let _ = AppendMenuW(menu, MF_STRING, 2, w!("Pause / Fortsetzen"));
                        let _ = AppendMenuW(menu, MF_STRING, 3, w!("Beenden"));
                        let mut pt = POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        let _ = SetForegroundWindow(hwnd);
                        let item = TrackPopupMenu(
                            menu,
                            TPM_RETURNCMD | TPM_RIGHTBUTTON,
                            pt.x,
                            pt.y,
                            None,
                            hwnd,
                            None,
                        );
                        let _ = DestroyMenu(menu);
                        match item.0 {
                            1 => Some(Command::Open),
                            2 => Some(Command::Pause),
                            3 => {
                                let _ = Shell_NotifyIconW(NIM_DELETE, &icon(hwnd));
                                Some(Command::Exit)
                            }
                            _ => None,
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let (Some(tx), Some(a)) = (TX.get(), action) {
                let _ = tx.try_send(a);
            }
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}
pub fn start(tx: Tx) {
    let _ = TX.set(tx);
    std::thread::spawn(|| unsafe {
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("GoXLR Control Studio"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        ) else {
            return;
        };
        SetWindowLongPtrW(hwnd, GWLP_WNDPROC, handler as *const () as isize);
        let _ = Shell_NotifyIconW(NIM_ADD, &icon(hwnd));
        let taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == taskbar {
                let _ = Shell_NotifyIconW(NIM_ADD, &icon(hwnd));
            }
            DispatchMessageW(&m);
        }
    });
}
pub fn open(sim: bool) -> anyhow::Result<()> {
    let path = std::env::current_exe()?.with_file_name("Studio.Editor.exe");
    let mut cmd = std::process::Command::new(path);
    if sim {
        cmd.arg("--simulate");
    }
    cmd.spawn()?;
    Ok(())
}
pub fn startup(enabled: bool) -> anyhow::Result<()> {
    use winreg::{RegKey, enums::*};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        KEY_SET_VALUE,
    )?;
    if enabled {
        key.set_value(
            "GoXlrControlStudio",
            &format!("\"{}\" --tray", std::env::current_exe()?.display()),
        )?
    } else if let Err(e) = key.delete_value("GoXlrControlStudio")
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(e.into());
    }
    Ok(())
}
