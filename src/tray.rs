//! Native Windows notification area. No polling or resident browser.
use std::io;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Registry::*},
    UI::{Shell::*, WindowsAndMessaging::*},
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP: &str = "Smoke Glass";
const ICON_EVENT: u32 = WM_APP + 1;
const ACTIVATE: u32 = WM_APP + 2;
const RESTORE: u32 = WM_APP + 3;
const OPEN: usize = 1;
const PAUSE: usize = 2;
const SPOTIFY: usize = 3;
const REVOKE: usize = 4;
const STARTUP: usize = 5;
const QUIT: usize = 6;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn startup_command(path: &std::path::Path) -> io::Result<Vec<u16>> {
    let command: Vec<u16> = [b'"' as u16]
        .into_iter()
        .chain(path.as_os_str().encode_wide())
        .chain(wide("\" --background"))
        .collect();
    if command.len() > 261 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Mova o Smoke Glass para uma pasta com caminho mais curto.",
        ));
    }
    Ok(command)
}

fn startup_enabled() -> io::Result<bool> {
    let mut value = [0u16; 261];
    let mut bytes = std::mem::size_of_val(&value) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            wide("SmokeGlass").as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND => Ok(false),
        ERROR_SUCCESS => {
            let expected = startup_command(&std::env::current_exe()?)?;
            if value[..bytes as usize / 2] != expected[..] {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "Já existe outra entrada SmokeGlass na inicialização do Windows.",
                ));
            }
            Ok(true)
        }
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

fn toggle_startup() -> io::Result<()> {
    let key = wide(RUN_KEY);
    let name = wide("SmokeGlass");
    let status = if startup_enabled()? {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) }
    } else {
        let cmd = startup_command(&std::env::current_exe()?)?;
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            )
        }
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(())
}

// Four light keys on graphite. The symmetrical pattern also works bottom-up.
unsafe fn make_icon(instance: HINSTANCE) -> HICON {
    let mut pixels = [0u32; 32 * 32];
    let mut mask = [0xffu8; 32 * 4];
    for y in 1..31usize {
        for x in 1..31usize {
            let dx = x.min(31 - x);
            let dy = y.min(31 - y);
            if dx + dy < 6 {
                continue;
            }
            mask[y * 4 + x / 8] &= !(0x80 >> (x % 8));
            pixels[y * 32 + x] = if (6..14).contains(&dx) && (6..14).contains(&dy) {
                0xffc7e7f7
            } else if dx == 1 || dy == 1 || dx + dy == 6 {
                0xff91a5b7
            } else {
                0xff232831
            };
        }
    }
    CreateIcon(
        instance,
        32,
        32,
        1,
        32,
        mask.as_ptr(),
        pixels.as_ptr().cast(),
    )
}

unsafe fn show_icon(data: &mut NOTIFYICONDATAW, paused: bool) -> bool {
    let tip = wide(if paused { "Smoke Glass (pausado)" } else { APP });
    let mut buffer = [0; 128];
    buffer[..tip.len()].copy_from_slice(&tip);
    data.szTip = buffer;
    if Shell_NotifyIconW(NIM_MODIFY, data) == 0 && Shell_NotifyIconW(NIM_ADD, data) == 0 {
        return false;
    }
    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    Shell_NotifyIconW(NIM_SETVERSION, data) != 0
}

unsafe fn menu(hwnd: HWND, paused: bool, coords: WPARAM) -> usize {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return 0;
    }
    let pause = if paused {
        "&Retomar controle"
    } else {
        "&Pausar controle"
    };
    for (id, title) in [
        (OPEN, "&Configurar e parear iPad…"),
        (SPOTIFY, "Conectar &Spotify…"),
        (0, ""),
        (PAUSE, pause),
        (REVOKE, "Re&vogar todos os acessos…"),
        (STARTUP, "&Iniciar com o Windows"),
        (0, ""),
        (QUIT, "Sa&ir do Smoke Glass"),
    ] {
        let flags = match id {
            0 => MF_SEPARATOR,
            STARTUP if startup_enabled().unwrap_or(false) => MF_CHECKED,
            _ => MF_STRING,
        };
        AppendMenuW(menu, flags, id, wide(title).as_ptr());
    }
    let mut pos = POINT {
        x: coords as i16 as i32,
        y: (coords >> 16) as i16 as i32,
    };
    if pos.x == -1 && pos.y == -1 {
        GetCursorPos(&mut pos);
    }
    SetForegroundWindow(hwnd);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        pos.x,
        pos.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    choice as usize
}

// Forward events to the outer loop. User callbacks never run across the FFI
// boundary or recursively inside the modal menu and confirmation dialogs.
unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        ICON_EVENT => {
            PostMessageW(hwnd, ACTIVATE, w, l);
            0
        }
        WM_CLOSE => {
            PostQuitMessage(0);
            0
        }
        _ if msg >= 0xc000 && msg == RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) => {
            PostMessageW(hwnd, RESTORE, 0, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

unsafe fn message_loop(
    hwnd: HWND,
    data: &mut NOTIFYICONDATAW,
    callback: &impl Fn(&str),
) -> Result<(), String> {
    let mut paused = false;
    let mut failures = 0;
    let mut msg: MSG = zeroed();
    PostMessageW(hwnd, RESTORE, 0, 0);
    loop {
        match GetMessageW(&mut msg, null_mut(), 0, 0) {
            -1 => return Err(io::Error::last_os_error().to_string()),
            0 => return Ok(()),
            _ => {}
        }
        if msg.hwnd == hwnd && matches!(msg.message, RESTORE | WM_TIMER) {
            // Explorer may still be starting when the user signs in.
            KillTimer(hwnd, 1);
            if show_icon(data, paused) {
                failures = 0;
            } else {
                failures += 1;
                if failures >= 15 || SetTimer(hwnd, 1, 2000, None) == 0 {
                    return Err("Não foi possível mostrar o ícone na bandeja do Windows.".into());
                }
            }
            continue;
        }
        if msg.hwnd != hwnd || msg.message != ACTIVATE {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            continue;
        }
        const KEY_SELECT: u32 = WM_USER + 1;
        let choice = match msg.lParam as u32 & 0xffff {
            WM_USER | KEY_SELECT => OPEN, // NIN_SELECT and NIN_KEYSELECT
            WM_CONTEXTMENU => menu(hwnd, paused, msg.wParam),
            _ => continue,
        };
        match choice {
            OPEN => callback("open"),
            SPOTIFY => callback("spotify"),
            PAUSE => {
                callback("pause");
                paused = !paused;
                PostMessageW(hwnd, RESTORE, 0, 0);
            }
            REVOKE => {
                let prompt = wide("Revogar os acessos? Será preciso parear o iPad novamente.");
                if MessageBoxW(
                    hwnd,
                    prompt.as_ptr(),
                    wide(APP).as_ptr(),
                    MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                ) == IDYES
                {
                    callback("revoke");
                }
            }
            STARTUP => {
                if let Err(err) = toggle_startup() {
                    let text = wide(&format!("Não foi possível alterar a inicialização.\n{err}"));
                    MessageBoxW(hwnd, text.as_ptr(), wide(APP).as_ptr(), MB_ICONERROR);
                }
            }
            QUIT => return Ok(()),
            _ => {
                Shell_NotifyIconW(NIM_SETFOCUS, data);
            }
        }
    }
}

pub fn run(callback: impl Fn(&str) + Send + Sync + 'static) -> Result<(), String> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = wide("SmokeGlass.NotificationArea");
        let wc = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(wnd_proc),
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        // A hidden top-level window receives TaskbarCreated after Explorer restarts.
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide(APP).as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            let err = io::Error::last_os_error();
            UnregisterClassW(class.as_ptr(), instance);
            return Err(err.to_string());
        }
        let icon = make_icon(instance);
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uCallbackMessage: ICON_EVENT,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            hIcon: if icon.is_null() {
                LoadIconW(null_mut(), IDI_APPLICATION)
            } else {
                icon
            },
            ..zeroed()
        };
        let result = message_loop(hwnd, &mut data, &callback);
        Shell_NotifyIconW(NIM_DELETE, &data);
        if !icon.is_null() {
            DestroyIcon(icon);
        }
        DestroyWindow(hwnd);
        UnregisterClassW(class.as_ptr(), instance);
        callback("quit");
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_quotes_non_ascii_path_and_uses_background_mode() {
        let path = std::path::Path::new(r"C:\Área pessoal\SmokeGlass.exe");
        assert_eq!(
            startup_command(path).unwrap(),
            wide(r#""C:\Área pessoal\SmokeGlass.exe" --background"#)
        );
    }

    #[test]
    fn rejects_overlong_run_entry() {
        assert!(startup_command(std::path::Path::new(&"a".repeat(260))).is_err());
    }
}
