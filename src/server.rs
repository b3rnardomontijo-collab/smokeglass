use crate::{actions, auth::*, data_dir, media, spotify, AppResult};
use axum::{
    body::Body,
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        DefaultBodyLimit, State,
    },
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use hyper_util::{rt::TokioIo, service::TowerToHyperService};
use serde_json::{json, Value};
use std::{
    fs,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    sync::{oneshot, watch, Semaphore},
    time::timeout,
};
use tokio_rustls::TlsAcceptor;
#[derive(rust_embed::RustEmbed)]
#[folder = "web/"]
pub(crate) struct Web;
pub type App = Arc<Shared>;
pub struct Shared {
    pub host: String,
    pub gate: Mutex<Gate>,
    pub pending: Mutex<Option<(String, oneshot::Sender<bool>)>>,
    pub epoch: watch::Sender<u64>,
    pub changes: watch::Sender<u64>,
    pub admin: String,
    pub spotify_note: Mutex<String>,
    pub fingerprint: String,
    pub renewed: bool,
    pub admin_port: u16,
    pub replay: Mutex<Replay>,
    pub serial: tokio::sync::Mutex<()>,
}
impl Shared {
    pub fn signal(&self) {
        self.epoch.send_modify(|v| *v = v.wrapping_add(1));
    }
    pub fn invalidate(&self, pause: bool) {
        let mut guard = self.gate.lock().unwrap();
        self.pending.lock().unwrap().take();
        if pause {
            guard.paused = !guard.paused;
            guard.refresh()
        } else {
            guard.revoke();
            let file = data_dir().join("paired");
            if fs::write(&file, b"revoked").is_err() && file.exists() {
                self.signal();
                drop(guard);
                crate::alert("Acesso interrompido nesta sessão. Não foi possível gravar a revogação. Apague o arquivo paired em %LOCALAPPDATA%\\SmokeGlass antes de reiniciar.");
                return;
            }
            let _ = fs::remove_file(file);
        }
        self.signal();
    }
    fn check(&self, h: &HeaderMap) -> bool {
        let header = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
        header("host") == self.host && same_origin(header("origin"), &self.host)
    }
}
async fn pair(State(a): State<App>, h: HeaderMap, Json(body): Json<Value>) -> Response {
    let denied = || StatusCode::UNAUTHORIZED.into_response();
    if !a.check(&h) {
        return denied();
    }
    let (tx, rx) = oneshot::channel();
    let nonce = secret();
    let epoch = a.epoch.subscribe();
    {
        let mut gate = a.gate.lock().unwrap();
        let mut pending = a.pending.lock().unwrap();
        if pending.as_ref().is_some_and(|(_, tx)| tx.is_closed()) {
            pending.take();
        }
        if pending.is_some() || !gate.check(body["code"].as_str().unwrap_or("")) {
            return denied();
        }
        *pending = Some((nonce.clone(), tx));
    }
    let ok = matches!(timeout(Duration::from_secs(40), rx).await, Ok(Ok(true)));
    let mut gate = a.gate.lock().unwrap();
    let mut pending = a.pending.lock().unwrap();
    if pending.as_ref().is_some_and(|(n, _)| n == &nonce) {
        pending.take();
    }
    if !ok || gate.paused || epoch.has_changed().unwrap_or(true) {
        return denied();
    }
    let token = gate.grant();
    if fs::write(data_dir().join("paired"), gate.saved.as_ref().unwrap()).is_err() {
        gate.revoke();
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    a.signal();
    (
        [("cache-control", "no-store")],
        Json(json!({"token":token})),
    )
        .into_response()
}
async fn ws(State(a): State<App>, h: HeaderMap, upgrade: WebSocketUpgrade) -> Response {
    if !a.check(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    static SLOTS: Semaphore = Semaphore::const_new(6);
    let Ok(slot) = SLOTS.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    upgrade
        .max_message_size(8192)
        .max_frame_size(8192)
        .on_upgrade(move |s| async move {
            let _slot = slot;
            session(a, s).await;
        })
}
async fn execute(a: &App, token: &str, req: Value) -> Result<Value, String> {
    let id = req["id"].as_str().unwrap_or("");
    let action = req["action"].as_str().unwrap_or("");
    let value = req["value"].clone();
    if !action_ok(action) || !a.replay.lock().unwrap().accept(id) {
        return Err("Comando inválido ou repetido.".into());
    }
    let _lock = a
        .serial
        .try_lock()
        .map_err(|_| "Um comando já está em andamento.")?;
    if !a.gate.lock().unwrap().allowed(token) {
        return Err("Sem acesso.".into());
    }
    if let Some(name) = action.strip_prefix("spotify.") {
        return spotify::request(name, &value).await;
    }
    let action = action.to_owned();
    let app = a.clone();
    let key = token.to_owned();
    tokio::task::spawn_blocking(move || {
        if !app.gate.lock().unwrap().allowed(&key) {
            return Err("Acesso encerrado.".to_owned());
        }
        match action.as_str() {
            "state" => Ok(()),
            "play" | "pause" | "next" | "prev" | "seek" => media::control(&action, &value),
            _ => actions::run_checked(&action, &value, || app.gate.lock().unwrap().allowed(&key)),
        }
    })
    .await
    .map_err(|_| "Falha no Windows".to_string())??;
    Ok(Value::Null)
}
async fn snapshot() -> Value {
    tokio::task::spawn_blocking(|| {
        let mut state = actions::snapshot();
        state["foreground"] = json!(actions::foreground());
        state["layoutRev"] = layout_revision();
        state["media"] = media::snapshot();
        state["spotify"] = json!(spotify::is_authorized());
        state
    })
    .await
    .unwrap_or_else(|_| json!({}))
}
async fn session(a: App, mut socket: WebSocket) {
    let Ok(Some(Ok(Message::Text(text)))) = timeout(Duration::from_secs(6), socket.recv()).await
    else {
        return;
    };
    let Ok(msg) = serde_json::from_str::<Value>(&text) else {
        return;
    };
    let token = msg["token"].as_str().unwrap_or("");
    let mut epoch = a.epoch.subscribe();
    let mut changes = a.changes.subscribe();
    let mut ticker = tokio::time::interval(Duration::from_secs(3));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut last = Instant::now() - Duration::from_secs(1);
    let mut last_cover = String::new();
    loop {
        let (paused, allowed) = {
            let g = a.gate.lock().unwrap();
            (g.paused, g.allowed(token))
        };
        if !allowed {
            let _ = socket
                .send(Message::Close(Some(CloseFrame {
                    code: if paused { 4002 } else { 4001 },
                    reason: "Acesso encerrado".into(),
                })))
                .await;
            return;
        }
        let mut reply = tokio::select! {
        biased;
        _=epoch.changed()=>continue,
        incoming=socket.recv()=>{
        let Some(Ok(frame))=incoming else{return};
        let text=match frame{Message::Text(t)=>t,Message::Close(_)=>return,_=>continue};
        let Ok(req)=serde_json::from_str::<Value>(&text) else{return};
        let id=req["id"].clone();
        if last.elapsed()<Duration::from_millis(35){tokio::time::sleep(Duration::from_millis(35)).await}
        last=Instant::now();
        let advanced=req["action"].as_str().unwrap_or("").starts_with("spotify.");
        let completion=tokio::select! {
        biased;
        _=epoch.changed()=>continue,
        result=timeout(Duration::from_secs(12),execute(&a,token,req))=>result
        };
        match completion{
        Ok(Ok(result))=>{
        let mut r=json!({"id":id,"ok":true,"result":result});
        if !advanced{r["state"]=snapshot().await}r
        },
        Ok(Err(e))=>json!({"id":id,"ok":false,"error":e}),
        Err(_)=>json!({"id":id,"ok":false,"error":"Tempo esgotado. Confira o PC."})
        }
        },
        _=ticker.tick()=>json!({"state":snapshot().await}),
        _=changes.changed()=>json!({"state":snapshot().await}),
        };
        if !a.gate.lock().unwrap().allowed(token) {
            continue;
        }
        if let Some(m) = reply.get_mut("state").and_then(|s| s.get_mut("media")) {
            if let Some(cover) = m["cover"].as_str() {
                if !cover.is_empty() && cover == last_cover {
                    m["cover"] = Value::Null
                } else {
                    last_cover = cover.to_owned()
                }
            }
        }
        if !matches!(
            timeout(
                Duration::from_secs(5),
                socket.send(Message::Text(reply.to_string()))
            )
            .await,
            Ok(Ok(()))
        ) {
            return;
        }
    }
}
async fn asset(State(a): State<App>, uri: Uri, h: HeaderMap) -> Response {
    if h.get("host").and_then(|v| v.to_str().ok()) != Some(a.host.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    serve_asset(uri)
}
pub fn serve_asset(uri: Uri) -> Response {
    let path = match uri.path() {
        "/" => "index.html",
        p => p.trim_start_matches('/'),
    };
    let Some(f) = Web::get(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    Response::builder().header("Content-Type",mime.as_ref()).header("Cache-Control","no-cache")
 .header("X-Content-Type-Options","nosniff").header("Referrer-Policy","strict-origin-when-cross-origin")
 .header("Content-Security-Policy","default-src 'self'; connect-src 'self' wss: https://api.iconify.design; img-src 'self' data: https:; style-src 'self' 'unsafe-inline'; frame-src https:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'")
 .body(Body::from(f.data.into_owned())).unwrap()
}
pub async fn serve(a: App, listener: TcpListener, tls: TlsAcceptor) -> AppResult<()> {
    let router = Router::new()
        .route(
            "/layout",
            post(layout).layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
        .route("/ws", get(ws))
        .route("/pair", post(pair))
        .fallback(asset)
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024))
        .with_state(a);
    let limit = Arc::new(Semaphore::new(24));
    loop {
        let (stream, addr) = listener.accept().await?;
        if !matches!(addr.ip(),std::net::IpAddr::V4(v) if v.is_private()) {
            continue;
        }
        let Ok(permit) = limit.clone().try_acquire_owned() else {
            continue;
        };
        let accept = tls.clone();
        let svc = TowerToHyperService::new(router.clone());
        tokio::spawn(async move {
            let _permit = permit;
            if let Ok(Ok(s)) = timeout(Duration::from_secs(6), accept.accept(stream)).await {
                let conn = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(s), svc)
                    .with_upgrades();
                let _ = timeout(Duration::from_secs(60), conn).await;
            }
        });
    }
}
static STORE: Mutex<Option<Value>> = Mutex::new(None);
fn layout_revision() -> Value {
    STORE
        .lock()
        .unwrap()
        .as_ref()
        .map(|d| d["rev"].clone())
        .unwrap_or(Value::Null)
}
static PROPOSAL: Mutex<Option<Value>> = Mutex::new(None);
pub fn review(req: &Value) -> Response {
    let mut slot = PROPOSAL.lock().unwrap();
    if req["dismiss"].is_string() && slot.as_ref().is_some_and(|s| s["id"] == req["dismiss"]) {
        slot.take();
    }
    Json(slot.clone()).into_response()
}
async fn layout(State(a): State<App>, h: HeaderMap, Json(v): Json<Value>) -> Response {
    if !a.check(&h)
        || !a
            .gate
            .lock()
            .unwrap()
            .allowed(h.get("x-panel").and_then(|s| s.to_str().ok()).unwrap_or(""))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if v["op"] == "programs" {
        return crate::desk::applications(false).await;
    }
    if v["proposal"].is_object() {
        let mut p = v["proposal"].clone();
        if !crate::desk::resolve_apps(&mut p) {
            return StatusCode::BAD_REQUEST.into_response();
        }
        p["id"] = json!(&secret()[..24]);
        if actions::validate(&json!([p.clone()]).to_string()).is_err() {
            return StatusCode::BAD_REQUEST.into_response();
        }
        let mut slot = PROPOSAL.lock().unwrap();
        if slot.is_some() {
            return StatusCode::CONFLICT.into_response();
        }
        let id = p["id"].clone();
        *slot = Some(p);
        return Json(json!({"ok":true,"id":id})).into_response();
    }
    settings(&v, false)
}
fn valid_item(k: &str, x: &Value) -> bool {
    let url = |v: &Value| {
        v.as_str()
            .and_then(|s| reqwest::Url::parse(s).ok())
            .is_some_and(|u| {
                u.scheme() == "https" && u.username().is_empty() && u.password().is_none()
            })
    };
    let image = |v: &Value| {
        v.as_str().is_some_and(|src| {
            src.len() < 950000
                && [
                    "data:image/jpeg;base64,",
                    "data:image/png;base64,",
                    "data:image/webp;base64,",
                ]
                .iter()
                .any(|prefix| src.starts_with(prefix))
        })
    };
    match k {
        "wallpaper" => {
            x.as_str()
                .is_some_and(|s| matches!(s, "default" | "sky" | "dusk" | "forest"))
                || image(x)
        }
        "shade" => x.as_u64().is_some_and(|n| n <= 85),
        "library" => x.as_array().is_some_and(|a| {
            a.len() <= 32
                && a.iter()
                    .all(|v| image(v) && v.as_str().unwrap().len() < 105000)
        }),
        "theme" => matches!(
            x.as_str(),
            Some(
                "smoke"
                    | "crystal"
                    | "prism"
                    | "ocean"
                    | "t0"
                    | "t1"
                    | "t2"
                    | "t3"
                    | "t4"
                    | "t5"
                    | "t6"
                    | "t7"
                    | "t8"
                    | "t9"
            )
        ),
        "solid" => x.is_boolean(),
        "onlyflix" => url(x),
        "links" => x
            .as_array()
            .is_some_and(|xs| xs.iter().all(|i| url(&i["url"]) && i["name"].is_string())),
        "profiles" => x["profiles"].as_array().is_some_and(|ps| {
            x["active"].as_u64().is_some_and(|n| n < ps.len() as u64)
                && ps.iter().all(|p| {
                    p["name"].is_string()
                        && p["id"].is_string()
                        && p["keys"].as_array().is_some_and(|ks| {
                            ks.len() == 6
                                && ks.iter().all(|b| {
                                    b["name"].is_string()
                                        && b["action"].is_string()
                                        && (b["glyph"].is_string() || b["glyph"].is_u64())
                                })
                        })
                })
        }),
        _ => false,
    }
}
pub fn settings(v: &Value, pc: bool) -> Response {
    let mut cache = STORE.lock().unwrap();
    let path = data_dir().join("layout.json");
    if cache.is_none() {
        *cache = Some(match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(x) => x,
                Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({"rev":"","data":{}}),
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        });
    }
    let current = cache.as_ref().unwrap();
    if let Some(patch) = v["patch"].as_object() {
        if !patch.is_empty() {
            if v["rev"] != current["rev"] {
                return StatusCode::CONFLICT.into_response();
            }
            let mut doc = current.clone();
            for (key, val) in patch {
                if !valid_item(key, val) {
                    return StatusCode::BAD_REQUEST.into_response();
                }
                doc["data"][key] = val.clone();
            }
            doc["rev"] = json!(secret());
            let tmp = path.with_extension("tmp");
            let bytes = doc.to_string();
            if bytes.len() > 3500000 {
                return StatusCode::PAYLOAD_TOO_LARGE.into_response();
            }
            if fs::write(&tmp, bytes)
                .and_then(|_| fs::rename(&tmp, &path))
                .is_err()
            {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            *cache = Some(doc);
        }
    }
    let current = cache.as_ref().unwrap();
    let mut doc = if v["known"] == current["rev"] {
        json!({"rev":current["rev"],"data":null})
    } else {
        current.clone()
    };
    drop(cache);
    if pc {
        doc["controls"] = actions::snapshot();
    }
    ([("cache-control", "no-store")], Json(doc)).into_response()
}
#[test]
fn layout_rejects_unrelated_settings() {
    assert!(!valid_item("token", &json!("abc")));
    assert!(!valid_item(
        "links",
        &json!([{"name":"x","url":"javascript:abc"}])
    ));
    assert!(!valid_item("wallpaper", &json!("javascript:test")));
    assert!(valid_item(
        "library",
        &json!(["data:image/png;base64,QQ=="])
    ));
    assert!(valid_item("theme", &json!("smoke")));
    assert!(!valid_item("profiles", &json!({"active":0,"profiles":[]})));
}
