#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod actions;
mod audio;
mod auth;
mod cert;
mod desk;
mod media;
mod server;
mod spotify;
mod tray;
use sha2::{Digest, Sha256};
use std::ptr::{null, null_mut};
use std::{
    env, fs,
    net::Ipv4Addr,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
};
use tokio::{net::TcpListener, sync::watch};
use windows_sys::Win32::UI::{
    Shell::ShellExecuteW,
    WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, SW_SHOWNORMAL},
};
type AppResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn data_dir() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA")).join("SmokeGlass")
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn open_browser(url: &str) -> Result<(), String> {
    if !(url.starts_with("http://127.0.0.1:") || url.starts_with("https://accounts.spotify.com/")) {
        return Err("Destino inesperado".into());
    }
    let code = unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if code <= 32 {
        Err("Não foi possível abrir o navegador.".into())
    } else {
        Ok(())
    }
}
fn alert(text: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            wide("Smoke Glass").as_ptr(),
            MB_ICONERROR,
        );
    }
}
fn select_ip(list: &str, preferred: &str) -> Option<Ipv4Addr> {
    let candidates = list
        .lines()
        .filter_map(|s| s.trim().parse::<Ipv4Addr>().ok())
        .filter(Ipv4Addr::is_private);
    let wanted = preferred.trim().parse::<Ipv4Addr>().ok();
    candidates
        .clone()
        .find(|ip| Some(*ip) == wanted)
        .or_else(|| candidates.into_iter().next())
}
#[test]
fn address_tracks_pc() {
    let ips = "127.0.0.1\n192.168.1.20\n10.0.0.6";
    assert_eq!(
        select_ip(ips, "192.168.0.99").unwrap().octets(),
        [192, 168, 1, 20]
    );
    assert_eq!(select_ip(ips, "10.0.0.6").unwrap().octets(), [10, 0, 0, 6]);
    assert!(select_ip("169.254.1.1\n8.8.8.8", "").is_none());
}
fn private_address() -> AppResult<Ipv4Addr> {
    // Rank trusted Windows network profiles first, then fall back to any active
    // interface. select_ip still rejects addresses outside RFC 1918 ranges.
    let path = PathBuf::from(env::var_os("SystemRoot").ok_or("Windows indisponível")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let output=Command::new(path).creation_flags(0x08000000).args(["-NoProfile","-NonInteractive","-Command",
 r#"$ids=@(Get-NetConnectionProfile -ErrorAction SilentlyContinue | Where-Object {$_.NetworkCategory -in @('Private','DomainAuthenticated')} | Select-Object -ExpandProperty InterfaceIndex); Get-NetIPConfiguration | Where-Object {$_.NetAdapter.Status -eq 'Up'} | Sort-Object @{Expression={if ($ids -contains $_.InterfaceIndex){0}else{1}}},@{Expression={if ($_.IPv4DefaultGateway){0}else{1}}},@{Expression={if ($_.NetAdapter.HardwareInterface){0}else{1}}},@{Expression={$_.NetIPv4Interface.InterfaceMetric}} | ForEach-Object { $_.IPv4Address.IPAddress }"#]).output()?;
    let preferred = fs::read_to_string(data_dir().join("ip.txt")).unwrap_or_default();
    select_ip(&String::from_utf8_lossy(&output.stdout),&preferred)
 .ok_or_else(||"Não encontrei um IPv4 privado ativo. Conecte o PC à rede local e confira o endereço em ip.txt, se existir. Depois abra o Smoke Glass novamente.".into())
}
fn start() -> AppResult<()> {
    media::init_winrt();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let _ctx = rt.enter();
    fs::create_dir_all(data_dir())?;
    let ip = private_address()?;
    let panel = rt
        .block_on(TcpListener::bind((ip, 8765)))
        .map_err(|_| "Porta 8765 indisponível. Verifique se o Smoke Glass já está na bandeja.")?;
    let download = rt.block_on(TcpListener::bind((ip, 8764)))?;
    let local = rt.block_on(TcpListener::bind(("127.0.0.1", 0)))?;
    let (tls, root, renewed) = cert::load(&ip.to_string())?;
    let fp = Sha256::digest(&root)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":");
    let app = Arc::new(server::Shared {
        host: format!("{ip}:8765"),
        gate: Mutex::new(auth::Gate::new(
            fs::read_to_string(data_dir().join("paired"))
                .ok()
                .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())),
        )),
        pending: Mutex::new(None),
        epoch: watch::channel(0u64).0,
        changes: watch::channel(0u64).0,
        admin: auth::secret(),
        admin_port: local.local_addr()?.port(),
        spotify_note: Mutex::new(String::new()),
        fingerprint: fp,
        renewed,
        replay: Mutex::new(auth::Replay::default()),
        serial: tokio::sync::Mutex::new(()),
    });
    let tx = app.changes.clone();
    rt.spawn_blocking(move || {
        let _ = media::watch(tx);
    });
    let a = app.clone();
    rt.spawn(async move {
        let result = tokio::select! {
        r=server::serve(a.clone(),panel,tls)=>r,
        r=desk::serve(a.clone(),local,download,root)=>r
        };
        if let Err(e) = result {
            alert(&format!("Falha na rede. Reinicie o Smoke Glass.\n{e}"))
        }
    });
    if !env::args().any(|a| a == "--background") {
        desk::open(&app, "home");
    }
    let tray_result = tray::run(move |cmd| match cmd {
        "open" | "spotify" => desk::open(&app, cmd),
        "pause" => app.invalidate(true),
        "revoke" => app.invalidate(false),
        _ => {}
    });
    if !desk::finish_monitor() {
        alert("O spacedesk pode estar ativo. Encerre pelo painel do driver.");
    }
    tray_result?;
    Ok(())
}
fn main() {
    if let Err(e) = start() {
        alert(&e.to_string())
    }
}
