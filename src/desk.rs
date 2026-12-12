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
                    .is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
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
        "programs" => {
            let files = tokio::task::spawn_blocking(|| {
                let mut files = Vec::new();
                for key in ["ProgramData", "APPDATA"] {
                    if let Some(base) = std::env::var_os(key) {
                        programs(
                            &std::path::PathBuf::from(base)
                                .join(r"Microsoft\Windows\Start Menu\Programs"),
                            6,
                            &mut files,
                        )
                    }
                }
                files
            })
            .await
            .unwrap_or_default();
            return Json(json!(files)).into_response();
        }
        "read" => {
            let dir = crate::data_dir();
            let data =
                std::fs::read_to_string(dir.join("shortcuts.json")).unwrap_or_else(|_| "[]".into());
            let source = std::fs::read_to_string(dir.join("media-source.txt")).unwrap_or_default();
            let list = tokio::task::spawn_blocking(crate::media::sources)
                .await
                .unwrap_or_default();
            return Json(json!({"raw":data,"source":source.trim(),"list":list})).into_response();
        }
        "macros" | "source" => {
            let dir = crate::data_dir();
            let (name, data) = if op == "macros" {
                let raw = v["items"].to_string();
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
            if std::fs::write(&tmp, data)
                .and_then(|_| std::fs::rename(&tmp, dir.join(name)))
                .is_err()
            {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            return Json(json!({"ok":true})).into_response();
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
