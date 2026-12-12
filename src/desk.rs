use crate::{open_browser, server::App, spotify, AppResult};
use axum::{
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use qrcode::{render::svg, QrCode};
use serde_json::{json, Value};
use tokio::net::TcpListener;
pub fn open(a: &App, tab: &str) {
    let _ = open_browser(&format!(
        "http://127.0.0.1:{}/#{}:{}",
        a.admin_port, a.admin, tab
    ));
}
fn qr(text: &str) -> String {
    QrCode::new(text.as_bytes())
        .unwrap()
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .build()
}
static MACRO_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());
static APP_TARGETS: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());
pub fn resolve_apps(p: &mut Value) -> bool {
    let targets = APP_TARGETS.lock().unwrap();
    for field in ["steps", "alternate"] {
        if let Some(steps) = p.get_mut(field).and_then(Value::as_array_mut) {
            for raw in steps {
                if let Some(id) = raw.as_str().and_then(|s| s.strip_prefix("app:")) {
                    let Some((_, target)) = targets.iter().find(|(key, _)| key == id) else {
                        return false;
                    };
                    *raw = json!(format!("open:{target}"));
                }
            }
        }
    }
    true
}
pub async fn applications(pc: bool) -> Response {
    let catalog = tokio::task::spawn_blocking(|| {
        let mut files = Vec::new();
        for key in ["APPDATA", "ProgramData"] {
            if let Some(base) = std::env::var_os(key) {
                programs(
                    &std::path::PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs"),
                    6,
                    &mut files,
                )
            }
        }
        for key in ["USERPROFILE", "PUBLIC", "OneDrive"] {
            if let Some(base) = std::env::var_os(key) {
                programs(
                    &std::path::PathBuf::from(base).join("Desktop"),
                    1,
                    &mut files,
                );
            }
        }
        files.sort();
        files.dedup();
        let mut apps = files
            .into_iter()
            .map(|target| {
                let name = std::path::Path::new(&target)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                json!({"name":name,"target":target})
            })
            .collect::<Vec<_>>();
        let mut windows: Vec<Value> = Vec::new();
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            if let Some(root) = std::env::var_os("SystemRoot") {
                let mut ps = std::process::Command::new(
                    std::path::PathBuf::from(root)
                        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
                );
                ps.creation_flags(0x08000000).args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    include_str!("apps.ps1"),
                ]);
                if let Some(v) =
                    crate::media::bounded_output(&mut ps, std::time::Duration::from_secs(8))
                        .and_then(|s| {
                            serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok()
                        })
                {
                    if let Some(xs) = v["apps"].as_array() {
                        apps.extend(xs.iter().cloned())
                    }
                    if let Some(xs) = v["windows"].as_array() {
                        windows.extend(xs.iter().cloned())
                    }
                }
            }
        }
        json!({"apps":apps,"windows":windows})
    })
    .await
    .unwrap_or_default();
    let mut catalog = catalog;
    if !pc {
        if let Some(apps) = catalog["apps"].as_array_mut() {
            let mut targets = Vec::new();
            for item in apps {
                let path = item["target"].as_str().unwrap_or_default().to_owned();
                let id = crate::auth::hash(&path);
                item["target"] = json!(format!("app:{id}"));
                targets.push((id, path))
            }
            *APP_TARGETS.lock().unwrap() = targets;
        }
    }
    Json(catalog).into_response()
}
fn programs(path: &std::path::Path, depth: u8, files: &mut Vec<String>) {
    if depth == 0 {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(path) {
        for item in entries.flatten() {
            if files.len() >= 1500 {
                break;
            }
            let Ok(kind) = item.file_type() else { continue };
            if kind.is_dir() {
                programs(&item.path(), depth - 1, files)
            } else if kind.is_file()
                && item
                    .path()
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("lnk") || s.eq_ignore_ascii_case("url"))
            {
                files.push(item.path().to_string_lossy().into_owned());
            }
        }
    }
}
async fn command(State(a): State<App>, headers: HeaderMap, Json(v): Json<Value>) -> Response {
    let host = format!("127.0.0.1:{}", a.admin_port);
    if headers.get("host").and_then(|s| s.to_str().ok()) != Some(host.as_str())
        || headers.get("origin").and_then(|s| s.to_str().ok())
            != Some(format!("http://{host}").as_str())
        || headers.get("x-admin").and_then(|s| s.to_str().ok()) != Some(a.admin.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let op = v["op"].as_str().unwrap_or("");
    match op {
        "monitor-start" | "monitor-stop" => {
            let start = op == "monitor-start";
            let ok = tokio::task::spawn_blocking(move || monitor(start))
                .await
                .unwrap_or(false);
            return if ok { Json(json!({"ok":true})) } else { Json(json!({"error":"Confira a instalação do spacedesk DRIVER e a permissão de administrador. Verifique o serviço no Windows."})) }.into_response();
        }
        "layout" => return crate::server::settings(&v, true),
        "input" => {
            return match crate::actions::run_checked("input", &v["value"], || true) {
                Ok(()) => Json(json!({"ok":true})).into_response(),
                Err(e) => Json(json!({"error":e})).into_response(),
            }
        }
        "proposal" => return crate::server::review(&v),
        "programs" => return applications(true).await,
        "chooseFile" => {
            #[cfg(windows)]
            {
                let path = tokio::task::spawn_blocking(|| {
                    use std::os::windows::process::CommandExt;
                    let root = std::env::var_os("SystemRoot")?;
                    let out = std::process::Command::new(
                        std::path::PathBuf::from(root)
                            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
                    )
                    .creation_flags(0x08000000)
                    .args(["-NoProfile", "-STA", "-Command", include_str!("picker.ps1")])
                    .output()
                    .ok()?;
                    out.status
                        .success()
                        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
                })
                .await
                .unwrap_or_default();
                return Json(json!({"path":path})).into_response();
            }
            #[cfg(not(windows))]
            return StatusCode::NOT_IMPLEMENTED.into_response();
        }
        "read" | "listMacros" => {
            let dir = crate::data_dir();
            let data =
                std::fs::read_to_string(dir.join("shortcuts.json")).unwrap_or_else(|_| "[]".into());
            if op == "listMacros" {
                return Json(json!({"raw":data})).into_response();
            }
            let source = std::fs::read_to_string(dir.join("media-source.txt")).unwrap_or_default();
            let list = tokio::task::spawn_blocking(crate::media::sources)
                .await
                .unwrap_or_default();
            return Json(json!({"raw":data,"source":source.trim(),"list":list})).into_response();
        }
        "macros" | "append" | "source" => {
            let _lock = MACRO_WRITE.lock().unwrap();
            let dir = crate::data_dir();
            let (name, data) = if op != "source" {
                let path = dir.join("shortcuts.json");
                let old = match std::fs::read_to_string(path) {
                    Ok(s) => s,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => "[]".into(),
                    Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                };
                let raw = if op == "append" {
                    let Ok(mut items) =
                        serde_json::from_str::<Vec<Value>>(old.trim_start_matches('\u{feff}'))
                    else {
                        return StatusCode::CONFLICT.into_response();
                    };
                    items.push(v["item"].clone());
                    json!(items).to_string()
                } else {
                    if v["before"].as_str() != Some(old.as_str()) {
                        return Json(
                            json!({"error":"As ações mudaram. Reabra a página antes de salvar."}),
                        )
                        .into_response();
                    }
                    v["items"].to_string()
                };
                if let Err(reason) = crate::actions::validate(&raw) {
                    return Json(json!({"error":reason})).into_response();
                }
                ("shortcuts.json", raw)
            } else {
                let id = v["source"].as_str().unwrap_or("");
                if id.len() > 1024 || id.chars().any(char::is_control) {
                    return StatusCode::BAD_REQUEST.into_response();
                }
                ("media-source.txt", id.to_owned())
            };
            let tmp = dir.join(format!("{name}.{}.tmp", crate::auth::secret()));
            if std::fs::write(&tmp, &data)
                .and_then(|_| std::fs::rename(&tmp, dir.join(name)))
                .is_err()
            {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            return Json(json!({"ok":true,"raw":data})).into_response();
        }
        "init" => {
            let panel = format!("https://{}/", a.host);
            let cert = format!(
                "http://{}:8764/SmokeGlass.cer",
                a.host.split(':').next().unwrap()
            );
            return Json(json!({"url":panel,"panel":qr(&panel),"cert":qr(&cert),"fingerprint":a.fingerprint,"renewed":a.renewed})).into_response();
        }
        "refresh" => {
            a.gate.lock().unwrap().refresh();
        }
        "yes" | "no" => {
            let mut p = a.pending.lock().unwrap();
            if p.as_ref()
                .is_some_and(|(id, _)| Some(id.as_str()) == v["nonce"].as_str())
            {
                if let Some((_, tx)) = p.take() {
                    let _ = tx.send(op == "yes");
                }
            }
        }
        "spotify" => {
            let id = v["client"].as_str().unwrap_or("").trim().to_string();
            if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return StatusCode::BAD_REQUEST.into_response();
            }
            let mut note = a.spotify_note.lock().unwrap();
            if !note.starts_with("Aguardando") {
                *note = "Aguardando autorização no navegador…".into();
                let app = a.clone();
                tokio::spawn(async move {
                    let result = spotify::authorize(&id).await;
                    *app.spotify_note.lock().unwrap() = match result {
                        Ok(()) => "Conta vinculada.".into(),
                        Err(e) => e,
                    };
                });
            }
        }
        "status" => {}
        _ => return StatusCode::BAD_REQUEST.into_response(),
    }
    let g = a.gate.lock().unwrap();
    let pending = a.pending.lock().unwrap();
    let data = json!({"code":g.code,"seconds":g.remaining(),"paused":g.paused,"paired":g.saved.is_some(),"pending":pending.as_ref().map(|p|&p.0),"note":a.spotify_note.lock().unwrap().clone()});
    ([("cache-control", "no-store")], Json(data)).into_response()
}
async fn home() -> impl IntoResponse {
    ([("cache-control","no-store"),("referrer-policy","no-referrer"),("content-security-policy","default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'")],Html(include_str!("desk.html")))
}
pub async fn serve(
    a: App,
    local: TcpListener,
    download: TcpListener,
    root: Vec<u8>,
) -> AppResult<()> {
    let public = Router::new().route(
        "/SmokeGlass.cer",
        get(move || async move {
            (
                [
                    ("content-type", "application/x-x509-ca-cert"),
                    ("cache-control", "no-store"),
                ],
                root,
            )
        }),
    );
    let desk = Router::new()
        .route("/", get(home))
        .route("/api", post(command))
        .fallback(|uri: axum::http::Uri| async move { crate::server::serve_asset(uri) })
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024))
        .with_state(a);
    tokio::try_join!(
        axum::serve(local, desk).into_future(),
        axum::serve(download, public).into_future()
    )?;
    Ok(())
}
use std::future::IntoFuture;

#[cfg(windows)]
fn monitor(start: bool) -> bool {
    let mut owned = MONITOR.lock().unwrap();
    track_service(&mut owned, start, service_command(start))
}
fn track_service(owned: &mut bool, start: bool, status: Option<i32>) -> bool {
    if status == Some(0) {
        *owned = start;
        return true;
    }
    start && status == Some(10)
}
#[test]
fn stop_only_owned_session() {
    let mut owned = false;
    assert!(track_service(&mut owned, true, Some(10)));
    assert!(!owned);
    assert!(track_service(&mut owned, true, Some(0)));
    assert!(!track_service(&mut owned, false, None));
    assert!(owned);
    assert!(track_service(&mut owned, false, Some(0)));
    assert!(!owned);
}
static MONITOR: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
pub fn finish_monitor() -> bool {
    let mut owned = MONITOR.lock().unwrap();
    if !*owned {
        return true;
    }
    if service_command(false) != Some(0) {
        return false;
    }
    *owned = false;
    true
}
#[cfg(not(windows))]
fn service_command(_: bool) -> Option<i32> {
    None
}
#[cfg(windows)]
fn service_command(start: bool) -> Option<i32> {
    use std::os::windows::process::CommandExt;
    let action = if start {
        "if ($service.Status -eq 'Running') {exit 10}; Start-Service -InputObject $service; $state='Running'"
    } else {
        "Stop-Service -InputObject $service; $state='Stopped'"
    };
    // Only fixed commands reach the elevated process.
    let script = include_str!("monitor.ps1").replace("#ACTION", action);
    let root = std::env::var_os("SystemRoot")?;
    std::process::Command::new(
        std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    )
    .creation_flags(0x08000000)
    .args(["-NoProfile", "-NonInteractive", "-Command", &script])
    .status()
    .ok()?
    .code()
}
#[cfg(not(windows))]
fn monitor(_: bool) -> bool {
    false
}

#[test]
fn app_ids_are_resolved_before_review() {
    let path = r"C:\Games\Minecraft Launcher.lnk";
    let id = crate::auth::hash(path);
    *APP_TARGETS.lock().unwrap() = vec![(id.clone(), path.to_string())];
    let mut pending = json!({"steps":[format!("app:{id}")],"alternate":["ctrl+m"]});
    assert!(resolve_apps(&mut pending));
    assert_eq!(pending["steps"][0], format!("open:{path}"));
    assert_eq!(pending["alternate"][0], "ctrl+m");
    assert!(!resolve_apps(&mut json!({"steps":["app:missing"]})));
}
