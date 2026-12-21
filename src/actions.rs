//! Only PC-defined commands can reach Windows. Network values never become
//! program names, arguments, paths, or virtual key codes.
use crate::audio;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

static CONTROLS: Mutex<()> = Mutex::new(());
const DENIED: &str = "Ação ou valor não autorizado.";
const BAD_CONFIG: &str = "Confira o arquivo shortcuts.json no PC.";

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

#[derive(Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct Shortcut {
    id: String,
    name: String,
    steps: Vec<String>,
    #[serde(default)]
    alternate: Option<Vec<String>>,
}

// Alternate state belongs to the approved definition, not just the ID.
static TOGGLED: LazyLock<Mutex<HashMap<String, Shortcut>>> = LazyLock::new(Default::default);

fn chord(step: &str) -> Result<Vec<u16>, String> {
    let lower = step.to_ascii_lowercase();
    let mut parts = lower.split('+');
    let key = parts.next_back().ok_or(BAD_CONFIG)?;
    let mut keys = Vec::new();
    for part in parts {
        let modifier = match part {
            "ctrl" => 0x11,
            "alt" => 0x12,
            "shift" => 0x10,
            "win" => 0x5b,
            _ => return Err(BAD_CONFIG.into()),
        };
        if keys.contains(&modifier) {
            return Err(BAD_CONFIG.into());
        }
        keys.push(modifier);
    }
    keys.push(match key {
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "enter" => 0x0d,
        "tab" => 0x09,
        "space" => 0x20,
        "escape" | "esc" => 0x1b,
        "backspace" => 0x08,
        "delete" | "del" => 0x2e,
        "insert" => 0x2d,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "printscreen" => 0x2c,
        "pause" => 0x13,
        "capslock" => 0x14,
        "mute" => 0xad,
        "volumedown" => 0xae,
        "volumeup" => 0xaf,
        "next" => 0xb0,
        "prev" => 0xb1,
        "stop" => 0xb2,
        "playpause" => 0xb3,
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => {
            s.as_bytes()[0].to_ascii_uppercase() as u16
        }
        s if s.starts_with('f') => {
            0x6f + (1..=24).find(|i| s == format!("f{i}")).ok_or(BAD_CONFIG)?
        }
        _ => return Err(BAD_CONFIG.into()),
    });
    Ok(keys)
}

enum Step<'a> {
    Press(Vec<u16>),
    Delay(u64),
    Text(&'a str),
    Open(&'a str),
    Get(&'a str),
    Close(&'a str),
    Focus(&'a str),
}

fn https(s: &str) -> bool {
    s.starts_with("https://")
        && !s.contains(['\\', '"'])
        && !s.chars().any(char::is_whitespace)
        && reqwest::Url::parse(s)
            .is_ok_and(|u| u.host().is_some() && u.username().is_empty() && u.password().is_none())
}

fn open_target(s: &str) -> bool {
    let b = s.as_bytes();
    s.strip_prefix(r"shell:AppsFolder\").is_some_and(|id| {
        id.len() <= 256
            && id.contains('!')
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-!".contains(&c))
    }) || https(s)
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'\\' | b'/')
            && !s[2..].contains([':', '"', '<', '>', '|', '*', '?']))
        || s.strip_prefix("ms-settings:").is_some_and(|page| {
            page.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        })
}

fn step(raw: &str) -> Result<Step<'_>, String> {
    if raw.len() > 8192 || raw.chars().any(char::is_control) {
        return Err(BAD_CONFIG.into());
    }
    match raw.split_once(':') {
        Some(("delay", s)) if s.bytes().all(|c| c.is_ascii_digit()) => Ok(Step::Delay(
            s.parse::<u64>()
                .ok()
                .filter(|n| (1..=5000).contains(n))
                .ok_or(BAD_CONFIG)?,
        )),
        Some(("text", s)) if (1..=1024).contains(&s.chars().count()) => Ok(Step::Text(s)),
        Some(("open", s)) if open_target(s) => Ok(Step::Open(s)),
        Some(("get", s)) if https(s) => Ok(Step::Get(s)),
        Some((op @ ("close" | "focus"), s))
            if (5..=255).contains(&s.len())
                && s.trim() == s
                && s.to_ascii_lowercase().ends_with(".exe")
                && !s.contains(['\\', '/', ':', '"', '<', '>', '|', '*', '?']) =>
        {
            Ok(if op == "focus" {
                Step::Focus(s)
            } else {
                Step::Close(s)
            })
        }
        None => Ok(Step::Press(chord(raw)?)),
        _ => Err(BAD_CONFIG.into()),
    }
}

pub fn validate(raw: &str) -> Result<(), String> {
    parse(raw).map(|_| ())
}

fn parse(raw: &str) -> Result<Vec<Shortcut>, String> {
    if raw.len() > 2 * 1024 * 1024 {
        return Err(BAD_CONFIG.into());
    }
    let items: Vec<Shortcut> =
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|_| BAD_CONFIG)?;
    let mut seen = HashSet::new();
    if items.len() > 100 {
        return Err(BAD_CONFIG.into());
    }
    for item in &items {
        if !(1..=32).contains(&item.id.len())
            || !item
                .id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
            || !seen.insert(&item.id)
            || item.name.trim().is_empty()
            || item.name.chars().count() > 40
            || item.name.chars().any(char::is_control)
        {
            return Err(BAD_CONFIG.into());
        }
        for steps in std::iter::once(&item.steps).chain(item.alternate.iter()) {
            if !(1..=20).contains(&steps.len()) {
                return Err(BAD_CONFIG.into());
            }
            let mut delay = 0;
            for (i, raw) in steps.iter().enumerate() {
                if let Step::Delay(ms) = step(raw)
                    .map_err(|_| format!("Atalho {} com erro no passo {}.", item.id, i + 1))?
                {
                    delay += ms;
                }
            }
            if delay > 8000 {
                return Err("As pausas somadas excedem 8 segundos.".into());
            }
        }
    }
    Ok(items)
}

fn shortcuts() -> Result<Vec<Shortcut>, String> {
    match fs::read_to_string(crate::data_dir().join("shortcuts.json")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Ok(s) => parse(&s),
        _ => Err(BAD_CONFIG.into()),
    }
}

fn program(var: &str, relative: &str) -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os(var)?);
    let path = root.join(relative);
    (path.is_absolute() && path.is_file()).then_some(path)
}

fn discord() -> Option<PathBuf> {
    program("LOCALAPPDATA", r"Discord\Update.exe")
}

pub fn snapshot() -> Value {
    let _lock = CONTROLS.lock().unwrap_or_else(|p| p.into_inner());
    let mut result = audio::snapshot();
    let items = shortcuts();
    let mut toggles = TOGGLED.lock().unwrap();
    toggles.retain(|_, saved| items.as_ref().is_ok_and(|list| list.contains(saved)));
    result["customError"] = json!(items.as_ref().err());
    result["custom"] = Value::Array(
        items
            .unwrap_or_default()
            .iter()
            .map(|item| json!({"id":item.id, "name":item.name,"toggle":item.alternate.is_some(),"active":toggles.contains_key(&item.id)}))
            .collect(),
    );
    result["discordAvailable"] = json!(discord().is_some());
    result
}

#[cfg(test)]
fn run(action: &str, value: &Value) -> Result<(), String> {
    run_checked(action, value, || true)
}

pub fn run_checked(action: &str, value: &Value, allowed: impl Fn() -> bool) -> Result<(), String> {
    let _lock = CONTROLS.lock().map_err(|_| "Reinicie o Smoke Glass.")?;
    if !allowed() {
        return Err(DENIED.into());
    }
    match action {
        "volume" => {
            let amount = value
                .as_f64()
                .filter(|n| (0.0..=100.0).contains(n))
                .ok_or(DENIED)?;
            audio::run(audio::Action::Volume((amount / 100.0) as f32))
        }
        "text" => {
            let text = value.as_str().filter(|s| !s.is_empty() && s.chars().count() <= 1024).ok_or(DENIED)?;
            type_text(text)
        }
        "pointer" => pointer(value),
        "brightness" => brightness(value),
        "input" => audio::run(audio::Action::Select(value.as_str().ok_or(DENIED)?)),
        "custom" => {
            let id = value.as_str().ok_or(DENIED)?;
            let command = shortcuts()?
                .into_iter()
                .find(|c| c.id == id)
                .ok_or(DENIED)?;
            execute(command, allowed)
        }
        _ if !value.is_null() => Err(DENIED.into()),
        "mic" => audio::run(audio::Action::Mic),
        "mute" => audio::run(audio::Action::Output),
        "capture" => press(&[0x5b, 0x2c]), // Win + Print Screen
        "desktop" => press(&[0x5b, 0x44]), // Win + D
        "notes" => std::process::Command::new(
            program("SystemRoot", r"System32\notepad.exe").ok_or("Bloco de Notas indisponível.")?,
        )
        .spawn()
        .map(|_| ())
        .map_err(|_| "Não foi possível abrir o Bloco de Notas.".into()),
        "discord" => std::process::Command::new(discord().ok_or("Discord indisponível.")?)
            .args(["--processStart", "Discord.exe"])
            .spawn()
            .map(|_| ())
            .map_err(|_| "Não foi possível abrir o Discord.".into()),
        _ => Err(DENIED.into()),
    }
}

#[cfg(windows)]
fn pointer(value: &Value) -> Result<(), String> {
    use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SetCursorPos, SM_CXSCREEN, SM_CYSCREEN}};
    let dx=value["dx"].as_i64().filter(|n|(-240..=240).contains(n)).ok_or(DENIED)? as i32;
    let dy=value["dy"].as_i64().filter(|n|(-240..=240).contains(n)).ok_or(DENIED)? as i32;
    let button=value["button"].as_str().unwrap_or("");
    if !matches!(button,""|"left"|"right"|"double") { return Err(DENIED.into()); }
    unsafe {
        let mut point=windows::Win32::Foundation::POINT::default();
        GetCursorPos(&mut point).map_err(|_| "Não foi possível ler o cursor.")?;
        let x=(point.x+dx).clamp(0,GetSystemMetrics(SM_CXSCREEN)-1);
        let y=(point.y+dy).clamp(0,GetSystemMetrics(SM_CYSCREEN)-1);
        SetCursorPos(x,y).map_err(|_| "Não foi possível mover o cursor.")?;
        if !button.is_empty() {
            let (down,up)=if button=="right" {(MOUSEEVENTF_RIGHTDOWN,MOUSEEVENTF_RIGHTUP)} else {(MOUSEEVENTF_LEFTDOWN,MOUSEEVENTF_LEFTUP)};
            let events=[down,up];
            for flags in events {
                let input=INPUT{r#type:INPUT_MOUSE,Anonymous:INPUT_0{mi:MOUSEINPUT{dwFlags:flags,..Default::default()}}};
                if SendInput(&[input],std::mem::size_of::<INPUT>() as i32)!=1 { return Err("O Windows bloqueou o clique.".into()); }
            }
            if button=="double" {
                for flags in [MOUSEEVENTF_LEFTDOWN,MOUSEEVENTF_LEFTUP] {
                    let input=INPUT{r#type:INPUT_MOUSE,Anonymous:INPUT_0{mi:MOUSEINPUT{dwFlags:flags,..Default::default()}}};
                    SendInput(&[input],std::mem::size_of::<INPUT>() as i32);
                }
            }
        }
    }
    Ok(())
}
#[cfg(not(windows))]
fn pointer(_: &Value) -> Result<(), String> { Err("Recurso exclusivo do Windows.".into()) }

#[cfg(windows)]
fn brightness(value: &Value) -> Result<(), String> {
    let amount=value.as_u64().filter(|n|*n<=100).ok_or(DENIED)?;
    let script=format!("$b=Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods -ErrorAction Stop; if (!$b) {{ exit 3 }}; foreach($m in $b) {{ $m.WmiSetBrightness(1,{amount}) }}");
    let encoded=base64::Engine::encode(&base64::engine::general_purpose::STANDARD,script.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
    let path=std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows indisponível")?).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let out=std::process::Command::new(path).args(["-NoProfile","-NonInteractive","-EncodedCommand",&encoded]).creation_flags(0x08000000).output().map_err(|_|"Não foi possível alterar o brilho.")?;
    if out.status.success(){Ok(())}else{Err("O brilho não está disponível neste monitor.".into())}
}
#[cfg(not(windows))]
fn brightness(_: &Value) -> Result<(), String> { Err("Recurso exclusivo do Windows.".into()) }

#[cfg(windows)]
mod desktop {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HWND},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
    };

    pub fn open(target: &str) -> Result<(), String> {
        let wide: Vec<_> = target.encode_utf16().chain(Some(0)).collect();
        let status = unsafe {
            ShellExecuteW(
                null_mut(),
                windows_sys::core::w!("open"),
                wide.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        };
        if status as isize > 32 {
            Ok(())
        } else {
            Err("O Windows não conseguiu abrir o destino.".into())
        }
    }

    fn process(hwnd: HWND) -> Option<(u32, String)> {
        let mut pid = 0;
        let mut path = vec![0u16; 32768];
        let mut len = path.len() as u32;
        unsafe {
            if hwnd.is_null() || GetWindowThreadProcessId(hwnd, &mut pid) == 0 {
                return None;
            }
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut len);
            CloseHandle(handle);
            if ok == 0 {
                return None;
            }
        }
        let path = String::from_utf16(&path[..len as usize]).ok()?;
        Some((pid, path.rsplit('\\').next()?.to_owned()))
    }

    pub fn foreground() -> String {
        process(unsafe { GetForegroundWindow() })
            .map(|(_, name)| name)
            .unwrap_or_default()
    }

    struct Search<'a> {
        exe: &'a str,
        sent: bool,
        focus: bool,
    }
    unsafe extern "system" fn visit(hwnd: HWND, param: isize) -> i32 {
        // EnumWindows is synchronous. The context lives for the whole enumeration.
        let search = &mut *(param as *mut Search<'_>);
        if IsWindowVisible(hwnd) != 0 {
            if let Some((pid, name)) = process(hwnd) {
                let mut verify = 0;
                if pid != std::process::id()
                    && name.eq_ignore_ascii_case(search.exe)
                    && GetWindowThreadProcessId(hwnd, &mut verify) != 0
                    && verify == pid
                {
                    if search.focus {
                        if IsIconic(hwnd) != 0 {
                            ShowWindowAsync(hwnd, SW_RESTORE);
                        }
                        search.sent = SetForegroundWindow(hwnd) != 0;
                        return 0;
                    }
                    search.sent |= PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0;
                }
            }
        }
        1
    }
    pub fn focus(exe: &str) -> Result<(), String> {
        let mut search = Search {
            exe,
            sent: false,
            focus: true,
        };
        unsafe {
            EnumWindows(Some(visit), &mut search as *mut _ as isize);
        }
        for _ in 0..12 {
            if foreground().eq_ignore_ascii_case(exe) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        Err(format!(
            "Abra {exe} e permita que o Windows traga a janela para frente."
        ))
    }
    pub fn close(exe: &str) -> Result<(), String> {
        let mut search = Search {
            exe,
            sent: false,
            focus: false,
        };
        unsafe {
            EnumWindows(Some(visit), &mut search as *mut _ as isize);
        }
        if search.sent {
            Ok(())
        } else {
            Err("Nenhuma janela aceitou o pedido de fechamento.".into())
        }
    }
}

#[cfg(not(windows))]
mod desktop {
    pub fn foreground() -> String {
        String::new()
    }
    pub fn open(_: &str) -> Result<(), String> {
        Err("Recurso exclusivo do Windows.".into())
    }
    pub fn focus(_: &str) -> Result<(), String> {
        Err(super::BAD_CONFIG.into())
    }
    pub fn close(s: &str) -> Result<(), String> {
        open(s)
    }
}

pub use desktop::foreground;

fn webhook(url: &str, remaining: Duration) -> Result<(), String> {
    const FAILED: &str = "Falha no webhook HTTPS.";
    tokio::runtime::Handle::try_current()
        .map_err(|_| FAILED)?
        .block_on(async {
            let client = reqwest::Client::builder()
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .timeout(remaining.min(Duration::from_secs(5)))
                .build()
                .map_err(|_| FAILED)?;
            let response = client.get(url).send().await.map_err(|_| FAILED)?;
            if response.status().is_success() {
                Ok(())
            } else {
                Err(FAILED.into())
            }
        })
}

fn verify_target(expected: Option<&str>, current: &str) -> Result<(), String> {
    if expected.is_some_and(|exe| !current.eq_ignore_ascii_case(exe)) {
        return Err("O app perdeu o foco. A sequência foi interrompida.".into());
    }
    Ok(())
}
#[test]
fn focus_and_app_targets() {
    assert!(verify_target(Some("Obs64.exe"), "obs64.exe").is_ok());
    assert!(verify_target(Some("obs64.exe"), "game.exe").is_err());
    assert!(verify_target(Some("obs64.exe"), "").is_err());
    assert!(step("focus:obs64.exe").is_ok());
    assert!(step("focus:folder/game.exe").is_err());
    assert!(step(r"open:shell:AppsFolder\Microsoft.MinecraftUWP_8wekyb3d8bbwe!App").is_ok());
    assert!(step(r"open:shell:AppsFolder\invalido").is_err());
    assert!(step("open:steam://run/0").is_err());
}
fn execute(command: Shortcut, allowed: impl Fn() -> bool) -> Result<(), String> {
    let alternate = TOGGLED.lock().unwrap().get(&command.id) == Some(&command);
    let steps = if alternate {
        command.alternate.as_ref().ok_or(BAD_CONFIG)?
    } else {
        &command.steps
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    let check = || {
        if !allowed() {
            return Err("Acesso encerrado.");
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("O atalho excedeu 10 segundos.");
        }
        Ok(remaining)
    };
    let mut target = None;
    for raw in steps {
        let remaining = check()?;
        let parsed = step(raw)?;
        if target.is_some() && matches!(parsed, Step::Press(_) | Step::Text(_)) {
            verify_target(target, &foreground())?;
        }
        match parsed {
            Step::Focus(exe) => {
                desktop::focus(exe)?;
                target = Some(exe);
            }
            Step::Press(keys) => press(&keys)?,
            Step::Text(s) => type_text(s)?,
            Step::Open(target) => desktop::open(target)?,
            Step::Close(exe) => desktop::close(exe)?,
            Step::Get(url) => webhook(url, remaining)?,
            Step::Delay(mut ms) => {
                while ms > 0 {
                    check()?;
                    let n = ms.min(50);
                    std::thread::sleep(Duration::from_millis(n));
                    ms -= n;
                }
            }
        }
    }
    let mut active = TOGGLED.lock().unwrap();
    if command.alternate.is_some() && !alternate {
        active.insert(command.id.clone(), command);
    } else {
        active.remove(&command.id);
    }
    Ok(())
}

#[cfg(windows)]
fn type_text(text: &str) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    if [0x10, 0x11, 0x12, 0x5b, 0x5c]
        .into_iter()
        .any(|k| unsafe { GetAsyncKeyState(k) < 0 })
    {
        return Err("Solte as teclas do PC antes de enviar texto.".into());
    }
    let inputs: Vec<_> = text
        .encode_utf16()
        .flat_map(|unit| {
            [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP].map(|flags| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wScan: unit,
                        dwFlags: flags,
                        ..Default::default()
                    },
                },
            })
        })
        .collect();
    let size = std::mem::size_of::<INPUT>() as i32;
    let count = unsafe { SendInput(&inputs, size) } as usize;
    if count != inputs.len() {
        if count % 2 == 1 && count < inputs.len() {
            unsafe {
                SendInput(&inputs[count..=count], size);
            }
        }
        return Err("O Windows não recebeu o texto completo.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn type_text(_: &str) -> Result<(), String> {
    Err("Recurso exclusivo do Windows.".into())
}

// Submit the entire chord together to avoid interleaving keyboard input.
// If Windows accepts a prefix, release only keys left down by that prefix.
fn send_chord(keys: &[u16], mut send: impl FnMut(&[(u16, bool)]) -> usize) -> Result<(), String> {
    let events: Vec<_> = keys
        .iter()
        .map(|&k| (k, false))
        .chain(keys.iter().rev().map(|&k| (k, true)))
        .collect();
    let count = send(&events);
    if count == events.len() {
        return Ok(());
    }
    let held = count.min(events.len().saturating_sub(count));
    let mut release = &events[events.len() - held..];
    for _ in 0..=held {
        if release.is_empty() {
            break;
        }
        release = &release[send(release).min(release.len())..];
    }
    Err("O Windows bloqueou o atalho ou recebeu apenas parte dele.".into())
}

#[cfg(windows)]
fn press(keys: &[u16]) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    // Physical modifiers would change the meaning of an approved shortcut.
    if [0x10, 0x11, 0x12, 0x5b, 0x5c]
        .iter()
        .chain(keys)
        .any(|&key| unsafe { GetAsyncKeyState(i32::from(key)) < 0 })
    {
        return Err("Solte as teclas do PC antes de usar o atalho.".into());
    }
    send_chord(keys, |events| {
        let inputs: Vec<_> = events
            .iter()
            .map(|&(key, up)| {
                let mut flags = KEYBD_EVENT_FLAGS(0);
                if up {
                    flags |= KEYEVENTF_KEYUP;
                }
                if matches!(key, 0x5b | 0x21..=0x28 | 0x2c..=0x2e | 0xad..=0xb3) {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VIRTUAL_KEY(key),
                            dwFlags: flags,
                            ..Default::default()
                        },
                    },
                }
            })
            .collect();
        unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) as usize }
    })
}

#[cfg(not(windows))]
fn press(_: &[u16]) -> Result<(), String> {
    Err("Recurso exclusivo do Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_remote_programs_or_raw_keys() {
        for name in ["cmd.exe", "powershell", "ctrl+f1", "win+r", "open"] {
            assert!(run(name, &Value::Null).is_err());
        }
        assert!(run("discord", &json!("evil.exe")).is_err());
        assert!(run("volume", &json!(-1)).is_err());
        assert!(run("volume", &json!(101)).is_err());
        assert!(run("volume", &json!("10")).is_err());
    }

    #[test]
    fn strict_shortcut_vocabulary_and_limits() {
        let config = |steps: Value| json!([{"id":"game","name":"Jogo","steps":steps}]).to_string();
        let valid = config(json!(["ctrl+shift+f10", "f12"]));
        assert_eq!(parse(&valid).unwrap()[0].steps.len(), 2);
        for bad in [
            "cmd.exe",
            "ctrl+ctrl+x",
            "win+",
            "f0",
            "f25",
            "f01",
            "a+b",
            "get:http://example.org",
            "open:cmd.exe",
            "open:javascript:alert(1)",
            "close:C:\\x.exe",
            "delay:5001",
            "text:",
            "text:a\0b",
            "open:https://u:p@host/",
        ] {
            assert!(parse(&config(json!([bad]))).is_err());
        }
        assert!(parse(&config(json!([]))).is_err());
        assert!(parse(&config(json!(vec!["f1"; 21]))).is_err());
        assert!(parse(&config(json!(["delay:5000", "delay:4000"]))).is_err());
        let mut entries: Vec<_> = (0..100).map(|i| json!({
            "id":i.to_string(),"name":"A","steps":vec!["alt+ctrl+shift+win+A";20],
            "alternate":["close:game.exe","get:https://example.org","text:olá 🎵","playpause",
                "ctrl+f24","open:C:\\Program Files\\Music.exe","open:ms-settings:sound","delay:500"]
        })).collect();
        assert!(validate(&json!(entries).to_string()).is_ok());
        entries.push(json!({"id":"more","name":"Extra","steps":["f1"]}));
        assert!(validate(&json!(entries).to_string()).is_err());
        let mut data: Vec<Value> = serde_json::from_str(&valid).unwrap();
        data.push(data[0].clone());
        assert!(parse(&json!(data).to_string()).is_err());
    }

    #[test]
    fn toggle_changes_only_after_success_and_checks_access_during_delay() {
        let raw =
            r#"[{"id":"test_tick","name":"Tick","steps":["delay:1"],"alternate":["delay:2"]}]"#;
        let command = parse(raw).unwrap().pop().unwrap();
        let checks = std::cell::Cell::new(0);
        let cancelled = execute(command.clone(), || {
            checks.set(checks.get() + 1);
            checks.get() == 1
        });
        assert!(cancelled.is_err());
        assert_eq!(checks.get(), 2);
        assert!(!TOGGLED.lock().unwrap().contains_key(&command.id));
        execute(command.clone(), || true).unwrap();
        assert!(TOGGLED.lock().unwrap().contains_key(&command.id));
        execute(command.clone(), || true).unwrap();
        assert!(!TOGGLED.lock().unwrap().contains_key(&command.id));
    }

    #[test]
    fn incomplete_input_releases_only_pressed_keys() {
        let mut batches = vec![];
        let result = send_chord(&[1, 2, 3], |batch| {
            batches.push(batch.to_vec());
            if batches.len() == 1 {
                4
            } else {
                batch.len()
            }
        });
        assert!(result.is_err());
        assert_eq!(batches[1], vec![(2, true), (1, true)]);
    }
}
