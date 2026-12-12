//! Use Windows SMTC for Spotifast/Spotify or one source explicitly pinned on the PC.
//! Never send a global media key or use the system's current session by default.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};
use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};
use tokio::sync::watch::Sender;
use windows::{
    core::Result as WinResult,
    Foundation::{EventRegistrationToken, TypedEventHandler},
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionMediaProperties as Metadata,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::DataReader,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

struct Apartment(bool);
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            // Balance only successful initializations on this same worker thread.
            unsafe { RoUninitialize() };
        }
    }
}

pub(crate) fn init_winrt() {
    thread_local! {
        static APT: Apartment = Apartment(unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok());
    }
    APT.with(|_| ());
}

static MANAGER: OnceLock<Manager> = OnceLock::new();
static EVENTS: OnceLock<Sender<u64>> = OnceLock::new();
static OBSERVED: Mutex<Option<Observed>> = Mutex::new(None);

fn manager() -> WinResult<&'static Manager> {
    init_winrt();
    if let Some(m) = MANAGER.get() {
        return Ok(m);
    }
    let m = Manager::RequestAsync()?.get()?;
    Ok(MANAGER.get_or_init(|| m))
}

fn spotifast_id(id: &str) -> bool {
    ["spotifast.exe", "Spotifast", "rocks.spotifast.Spotifast"]
        .iter()
        .any(|known| id.eq_ignore_ascii_case(known))
}

fn spotify_id(id: &str) -> bool {
    [
        "Spotify.exe",
        "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify",
    ]
    .iter()
    .any(|allowed| id.eq_ignore_ascii_case(allowed))
}

fn sessions() -> WinResult<Vec<(String, Session)>> {
    let list = manager()?.GetSessions()?;
    let mut result = Vec::new();
    for i in 0..list.Size()? {
        let s = list.GetAt(i)?;
        let id = s.SourceAppUserModelId()?.to_string();
        if !id.is_empty() && !id.contains(char::is_control) {
            result.push((id, s));
        }
    }
    Ok(result)
}

/// This list is for the loopback PC settings only.
pub fn sources() -> Vec<String> {
    let mut ids: Vec<_> = sessions()
        .unwrap_or_default()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    if cli_path().is_some() {
        ids.push(CLI.to_owned());
    }
    ids.sort();
    ids.dedup();
    ids
}

fn choose_source<T>(
    rows: &[(String, T)],
    pinned: &str,
    playing: impl Fn(&T) -> bool,
) -> Option<usize> {
    let pinned = pinned.trim_start_matches('\u{feff}').trim();
    if !pinned.is_empty() {
        let mut matches = rows.iter().enumerate().filter(|(_, (id, _))| id == pinned);
        let (first, _) = matches.next()?;
        // Several browser tabs can share one ID. Never guess which one was meant.
        return matches.next().is_none().then_some(first);
    }
    rows.iter()
        .enumerate()
        .filter(|(_, (id, _))| spotify_id(id) || spotifast_id(id))
        .max_by_key(|(_, (id, s))| (playing(s), spotifast_id(id)))
        .map(|(index, _)| index)
}

const CLI: &str = "Spotifast CLI";

fn pinned_source() -> Option<String> {
    match std::fs::read_to_string(crate::data_dir().join("media-source.txt")) {
        Ok(id) => Some(id.trim_start_matches('\u{feff}').trim().to_owned()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        Err(_) => None,
    }
}

fn session(pinned: &str) -> Option<Session> {
    if pinned == CLI {
        return None;
    }
    let mut rows = sessions().ok()?;
    let index = choose_source(&rows, pinned, |s| {
        s.GetPlaybackInfo()
            .and_then(|p| p.PlaybackStatus())
            .is_ok_and(|status| status == Status::Playing)
    })?;
    Some(rows.swap_remove(index).1)
}

fn cli_path() -> Option<PathBuf> {
    let profile = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(r"AppData\Local"));
    [std::env::var_os("LOCALAPPDATA").map(PathBuf::from), profile]
        .into_iter()
        .flatten()
        .map(|root| root.join(r"Programs\Spotifast\spotifast.exe"))
        .find(|exe| exe.is_absolute() && exe.is_file())
}

fn spotifast_running() -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
    };
    // Snapshot is read-only and closed on every successful acquisition.
    unsafe {
        let handle = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if handle == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of_val(&entry) as u32;
        let mut ok = Process32FirstW(handle, &mut entry);
        while ok != 0 {
            let name = entry
                .szExeFile
                .split(|w| *w == 0)
                .next()
                .unwrap_or_default();
            if name.len() == "spotifast.exe".len()
                && String::from_utf16_lossy(name).eq_ignore_ascii_case("spotifast.exe")
            {
                break;
            }
            ok = Process32NextW(handle, &mut entry);
        }
        CloseHandle(handle);
        ok != 0
    }
}

type CliCache = Option<(String, std::time::Instant, Option<String>)>;
static LAST_CLI: std::sync::Mutex<CliCache> = std::sync::Mutex::new(None);
fn cli(pinned: &str, args: &[&str]) -> Option<String> {
    let mut cache = LAST_CLI.lock().unwrap();
    if args.first() != Some(&"now-playing") {
        *cache = None;
        return run_cli(pinned, args);
    }
    if let Some((source, at, value)) = &*cache {
        if source == pinned && at.elapsed() < std::time::Duration::from_millis(2500) {
            return value.clone();
        }
    }
    let value = run_cli(pinned, args);
    *cache = Some((pinned.into(), std::time::Instant::now(), value.clone()));
    value
}
fn run_cli(pinned: &str, args: &[&str]) -> Option<String> {
    if !pinned.is_empty() && pinned != CLI {
        return None;
    }
    let exe = cli_path()?;
    if pinned != CLI && !spotifast_running() {
        return None;
    }
    let mut command = Command::new(exe);
    command.args(args).creation_flags(0x08000000);
    bounded_output(&mut command, std::time::Duration::from_secs(2))
}

pub(crate) fn bounded_output(command: &mut Command, limit: std::time::Duration) -> Option<String> {
    use std::{io::Read, process::Stdio, thread, time::Instant};
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let pipe = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut out = Vec::new();
        if pipe.take(65537).read_to_end(&mut out).is_ok() && out.len() <= 65536 {
            let _ = tx.send(out);
        }
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                let bytes = rx
                    .recv_timeout(limit.saturating_sub(start.elapsed()))
                    .ok()?;
                return Some(String::from_utf8_lossy(&bytes).into_owned());
            }
            Ok(None) if start.elapsed() < limit => {
                thread::sleep(std::time::Duration::from_millis(20))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}
#[test]
fn cli_timeout() {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.arg("--list");
    assert!(bounded_output(&mut cmd, std::time::Duration::ZERO).is_none());
}

fn cli_state(raw: &str) -> Option<Value> {
    let fields: Vec<_> = raw.lines().next()?.split('\t').collect();
    if fields.len() < 6 || fields[1].is_empty() {
        return None;
    }
    let seconds = |s: &str| s.parse::<u64>().unwrap_or_default() as f64 / 1000.0;
    let duration = seconds(fields[5]);
    let mut controls = vec!["play", "pause", "next", "prev"];
    if duration > 0.0 {
        controls.push("seek");
    }
    let art = fields
        .get(9)
        .filter(|url| url.starts_with("https://i.scdn.co/"));
    Some(json!({
        "available":true,"source":CLI,"title":fields[1],"artist":fields[2],
        "cover":art.copied().unwrap_or(""),"playing":fields[0].eq_ignore_ascii_case("playing"),
        "position":seconds(fields[4]).min(duration),"duration":duration,
        "device":fields.get(11),"controls":controls
    }))
}

fn cli_control(pinned: &str, action: &str, value: &Value) -> Result<(), String> {
    let seconds;
    let args: &[&str] = match action {
        "play" => &["play"],
        "pause" => &["pause"],
        "prev" => &["previous"],
        "next" => &["next"],
        "seek" => {
            let pos = value
                .as_f64()
                .filter(|s| (0.0..=86400.0).contains(s))
                .ok_or("Posição inválida.")?;
            seconds = (pos.round() as u64).to_string();
            &["seek-to", &seconds]
        }
        _ => return Err("Controle inválido.".into()),
    };
    cli(pinned, args)
        .map(|_| ())
        .ok_or_else(|| "Abra o Spotifast ou o Spotify e confira a fonte no PC.".into())
}

struct Observed {
    session: Session,
    meta: Option<EventRegistrationToken>,
    playback: Option<EventRegistrationToken>,
    timeline: Option<EventRegistrationToken>,
}

impl Drop for Observed {
    fn drop(&mut self) {
        if let Some(t) = self.meta {
            let _ = self.session.RemoveMediaPropertiesChanged(t);
        }
        if let Some(t) = self.playback {
            let _ = self.session.RemovePlaybackInfoChanged(t);
        }
        if let Some(t) = self.timeline {
            let _ = self.session.RemoveTimelinePropertiesChanged(t);
        }
    }
}

fn changed() -> WinResult<()> {
    if let Some(tx) = EVENTS.get() {
        tx.send_modify(|n| *n = n.wrapping_add(1));
    }
    Ok(())
}

// When Windows adds/removes a session the next snapshot rebinds its listeners.
fn observe(current: Option<&Session>) {
    if EVENTS.get().is_none() {
        return;
    }
    let Ok(mut last) = OBSERVED.lock() else {
        return;
    };
    if last.as_ref().map(|o| &o.session) == current {
        return;
    }
    *last = current.map(|s| Observed {
        session: s.clone(),
        meta: s
            .MediaPropertiesChanged(&TypedEventHandler::new(|_, _| changed()))
            .ok(),
        playback: s
            .PlaybackInfoChanged(&TypedEventHandler::new(|_, _| changed()))
            .ok(),
        timeline: s
            .TimelinePropertiesChanged(&TypedEventHandler::new(|_, _| changed()))
            .ok(),
    });
}

pub fn watch(tx: Sender<u64>) -> Result<(), String> {
    let m = manager().map_err(|e| e.to_string())?;
    if EVENTS.set(tx).is_ok() {
        m.SessionsChanged(&TypedEventHandler::new(|_, _| changed()))
            .map_err(|e| e.to_string())?;
        observe(pinned_source().and_then(|id| session(&id)).as_ref());
    }
    Ok(())
}

fn cover(metadata: &Metadata) -> WinResult<String> {
    let stream = metadata.Thumbnail()?.OpenReadAsync()?.get()?;
    let bytes = stream.Size()?;
    if !(1..=524_288).contains(&bytes) {
        return Ok(String::new());
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let count = reader.LoadAsync(bytes as u32)?.get()?;
    let mut image = vec![0; count as usize];
    reader.ReadBytes(&mut image)?;
    let kind = if image.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if image.starts_with(&[0xff, 0xd8, 0xff]) {
        "jpeg"
    } else {
        return Ok(String::new());
    };
    Ok(format!(
        "data:image/{kind};base64,{}",
        STANDARD.encode(image)
    ))
}

fn controls(s: &Session) -> WinResult<Vec<&'static str>> {
    let c = s.GetPlaybackInfo()?.Controls()?;
    Ok([
        ("play", c.IsPlayEnabled()?),
        ("pause", c.IsPauseEnabled()?),
        ("next", c.IsNextEnabled()?),
        ("prev", c.IsPreviousEnabled()?),
        ("seek", c.IsPlaybackPositionEnabled()?),
    ]
    .into_iter()
    .filter_map(|(name, enabled)| enabled.then_some(name))
    .collect())
}

fn read(s: &Session) -> WinResult<Value> {
    let meta = s.TryGetMediaPropertiesAsync()?.get()?;
    let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
    let mut duration = 0.0;
    let mut position = 0.0;
    if let Ok(timeline) = s.GetTimelineProperties() {
        duration = timeline.EndTime()?.Duration.max(0) as f64 / 1e7;
        position = timeline.Position()?.Duration.max(0) as f64 / 1e7;
        if playing {
            if let Ok(last) = timeline.LastUpdatedTime() {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs_f64();
                position += (now + 11644473600.0 - last.UniversalTime as f64 / 1e7).max(0.0);
            }
        }
        position = position.min(duration);
    }
    Ok(json!({
        "available":true, "title":meta.Title()?.to_string(), "artist":meta.Artist()?.to_string(),
        "cover":cover(&meta).unwrap_or_default(), "playing":playing, "position":position,
        "duration":duration, "controls":controls(s).unwrap_or_default()
    }))
}

pub fn snapshot() -> Value {
    let pinned = pinned_source();
    let current = pinned.as_deref().and_then(session);
    observe(current.as_ref());
    current
        .as_ref()
        .and_then(|s| read(s).ok())
        .or_else(|| {
            if current.is_some() {
                return None;
            }
            let raw = cli(pinned.as_deref()?, &["now-playing", "--raw"])?;
            cli_state(&raw)
        })
        .unwrap_or_else(|| {
            json!({"available":false, "controls":[], "playing":false, "title":"", "artist":"",
            "cover":"", "position":0, "duration":0})
        })
}

fn seek_ticks(v: &Value, end: i64) -> Option<i64> {
    let ticks = v.as_f64()? * 1e7;
    (end > 0 && (0.0..=end as f64).contains(&ticks)).then_some(ticks as i64)
}

pub fn control(action: &str, value: &Value) -> Result<(), String> {
    let pinned = pinned_source().ok_or("Confira a fonte de música no PC.")?;
    let Some(s) = session(&pinned) else {
        return cli_control(&pinned, action, value);
    };
    if !controls(&s).unwrap_or_default().contains(&action) {
        return Err("Controle indisponível nesta sessão.".into());
    }
    let op = match action {
        "play" => s.TryPlayAsync(),
        "pause" => s.TryPauseAsync(),
        "prev" => s.TrySkipPreviousAsync(),
        "next" => s.TrySkipNextAsync(),
        "seek" => {
            let end = s
                .GetTimelineProperties()
                .and_then(|p| p.EndTime())
                .map_err(|_| "Tempo indisponível.")?;
            let ticks = seek_ticks(value, end.Duration).ok_or("Posição inválida.")?;
            s.TryChangePlaybackPositionAsync(ticks)
        }
        _ => return Err("Controle inválido.".into()),
    };
    if op.and_then(|op| op.get()).unwrap_or(false) {
        Ok(())
    } else {
        Err("O Spotify não aceitou o comando.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_session_is_never_a_play_target() {
        assert!(spotify_id("Spotify.exe"));
        assert!(spotify_id("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"));
        for other in [
            "Chrome",
            "video.exe",
            "Spotify.exe.fake",
            "notspotify.exe",
            "",
        ] {
            assert!(!spotify_id(other));
        }
    }

    #[test]
    fn spotifast_or_spotify_without_a_global_fallback() {
        let mut rows = vec![
            ("spotifast.EXE".to_string(), false),
            ("Spotify.exe".to_string(), true),
            ("video.exe".to_string(), true),
            ("fake-spotifast.exe".to_string(), true),
        ];
        assert_eq!(choose_source(&rows, "", |v| *v), Some(1));
        rows[0].1 = true;
        assert_eq!(choose_source(&rows, "", |v| *v), Some(0));
        assert!(choose_source(&rows[2..], "", |v| *v).is_none());
    }

    #[test]
    fn custom_source_must_be_present_and_unambiguous() {
        let mut rows = vec![
            ("CustomID".to_string(), false),
            ("Spotify.exe".into(), true),
        ];
        assert_eq!(
            choose_source(&rows, "\u{feff}CustomID\r\n", |v| *v),
            Some(0)
        );
        assert!(choose_source(&rows, "Missing", |v| *v).is_none());
        rows.push(("CustomID".into(), true));
        assert!(choose_source(&rows, "CustomID", |v| *v).is_none());
    }

    #[test]
    fn spotifast_cli_reads_milliseconds_and_rejects_untrusted_art() {
        let raw = "playing\tSong\tBand\tAlbum\t12500\t60000\t20\ton\toff\thttps://i.scdn.co/art\tyes\tPC\textra\r\n";
        let item = cli_state(raw).unwrap();
        assert_eq!(item["playing"], true);
        assert_eq!(item["position"], 12.5);
        assert_eq!(item["device"], "PC");
        assert_eq!(item["duration"], 60.0);
        assert_eq!(item["cover"], "https://i.scdn.co/art");
        assert_eq!(
            cli_state(&raw.replace("i.scdn.co", "evil.com")).unwrap()["cover"],
            ""
        );
        assert!(cli_state("unavailable").is_none());
    }

    #[test]
    fn seek_must_be_in_range() {
        assert_eq!(seek_ticks(&json!(12.5), 130_000_000), Some(125_000_000));
        for v in [json!(-1), json!("1"), json!(4.5)] {
            assert_eq!(seek_ticks(&v, 40_000_000), None);
        }
    }
}
