//! The PC owns the OAuth flow. The panel never receives authorization codes or tokens.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::{rngs::OsRng, RngCore};
use reqwest::{Client, Method, RequestBuilder, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Mutex,
    time::timeout,
};
use windows::{
    core::{Array, Result as WinResult, HSTRING},
    Security::Cryptography::{CryptographicBuffer, DataProtection::DataProtectionProvider},
};

const HOST: &str = "127.0.0.1:8789";
const CALLBACK: &str = "http://127.0.0.1:8789/callback";
const SCOPES: &str = "user-read-playback-state user-modify-playback-state user-library-modify playlist-read-private playlist-read-collaborative";
const AUTH_ERROR: &str = "Autorize o Spotify novamente no PC.";
const NETWORK_ERROR: &str = "Não foi possível conectar ao Spotify.";
const INVALID: &str = "Parâmetro inválido para o Spotify.";
const CONFIRM: &str = "Escolha e confirme uma saída no Spotify Connect.";
const FILE_ERROR: &str = "Falha na proteção das credenciais pelo Windows.";

type Result<T> = std::result::Result<T, String>;

#[derive(Serialize, Deserialize)]
struct Credentials {
    client: String,
    refresh: String,
    access: String,
    expires: u64,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
}

#[derive(Default)]
struct State {
    target: Option<String>,
    blocked_until: u64,
    credentials: Option<Credentials>,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn state() -> &'static Mutex<State> {
    STATE.get_or_init(|| Mutex::new(State::default()))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn client() -> Result<Client> {
    static HTTP: OnceLock<Client> = OnceLock::new();
    if let Some(client) = HTTP.get() {
        return Ok(client.clone());
    }
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| NETWORK_ERROR)?;
    Ok(HTTP.get_or_init(|| client).clone())
}

fn credential_path() -> std::path::PathBuf {
    crate::data_dir().join("spotify.dpapi")
}

pub fn is_authorized() -> bool {
    credential_path().is_file()
}

pub(crate) fn crypt(bytes: &[u8], protect: bool) -> WinResult<Vec<u8>> {
    crate::media::init_winrt();
    let buf = CryptographicBuffer::CreateFromByteArray(bytes)?;
    let out = if protect {
        DataProtectionProvider::CreateOverloadExplicit(&HSTRING::from("LOCAL=user"))?
            .ProtectAsync(&buf)?
            .get()?
    } else {
        DataProtectionProvider::new()?.UnprotectAsync(&buf)?.get()?
    };
    let mut bytes = Array::<u8>::new();
    CryptographicBuffer::CopyToByteArray(&out, &mut bytes)?;
    Ok(bytes.to_vec())
}

fn read_credentials() -> Result<Credentials> {
    let file = fs::read(credential_path()).map_err(|_| AUTH_ERROR)?;
    let data = crypt(&file, false).map_err(|_| AUTH_ERROR)?;
    serde_json::from_slice(&data).map_err(|_| AUTH_ERROR.into())
}

fn write_credentials(c: &Credentials) -> Result<()> {
    let bytes = serde_json::to_vec(c).map_err(|_| FILE_ERROR)?;
    let encrypted = crypt(&bytes, true).map_err(|_| FILE_ERROR)?;
    let path = credential_path();
    let tmp = path.with_extension("tmp");
    fs::create_dir_all(crate::data_dir()).map_err(|_| FILE_ERROR)?;
    fs::write(&tmp, encrypted).map_err(|_| FILE_ERROR)?;
    fs::rename(tmp, path).map_err(|_| FILE_ERROR.into())
}

fn random() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn callback_code(request: &str, expected: &str) -> Option<String> {
    let mut lines = request.lines();
    let line = lines
        .next()?
        .strip_prefix("GET /callback?")?
        .strip_suffix(" HTTP/1.1")?;
    let mut hosts = lines.take_while(|l| !l.is_empty()).filter_map(|l| {
        let (name, value) = l.split_once(':')?;
        name.eq_ignore_ascii_case("host").then_some(value.trim())
    });
    if hosts.next() != Some(HOST) || hosts.next().is_some() {
        return None;
    }
    let url = Url::parse(&format!("{CALLBACK}?{line}")).ok()?;
    let mut code = None;
    let mut valid = false;
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "state" if !valid && v == expected => valid = true,
            "code" if code.is_none() && !v.is_empty() => code = Some(v.to_string()),
            "error" | "state" | "code" => return None,
            _ => {}
        }
    }
    code.filter(|_| valid)
}

async fn callback(stream: &mut TcpStream, state: &str) -> Option<String> {
    let mut bytes = [0u8; 8192];
    let mut n = 0;
    while !bytes[..n].windows(4).any(|w| w == b"\r\n\r\n") {
        let got = stream.read(&mut bytes[n..]).await.ok()?;
        if got == 0 {
            return None;
        }
        n += got;
    }
    let code = callback_code(std::str::from_utf8(&bytes[..n]).ok()?, state);
    let (status, message) = if code.is_some() {
        (
            "200 OK",
            "Retorno recebido. Feche esta janela e confira o resultado no Smoke Glass.",
        )
    } else {
        (
            "400 Bad Request",
            "Retorno recusado. Tente novamente no Smoke Glass.",
        )
    };
    let response = format!("HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{message}");
    let _ = stream.write_all(response.as_bytes()).await;
    code
}

pub async fn authorize(client_id: &str) -> Result<()> {
    let id = client_id.trim();
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("Confira o Client ID no painel do Spotify.".into());
    }
    let listener = TcpListener::bind(HOST)
        .await
        .map_err(|_| "Porta local 8789 ocupada.")?;
    let nonce = random();
    let verifier = random();
    let mut url = Url::parse("https://accounts.spotify.com/authorize").map_err(|_| INVALID)?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", id)
        .append_pair("redirect_uri", CALLBACK)
        .append_pair("scope", SCOPES)
        .append_pair("state", &nonce)
        .append_pair("code_challenge_method", "S256")
        .append_pair("code_challenge", &challenge(&verifier));
    crate::open_browser(url.as_str())?;
    let code = timeout(Duration::from_secs(180), async {
        loop {
            let (mut stream, _) = listener.accept().await.map_err(|_| NETWORK_ERROR)?;
            if let Ok(Some(code)) =
                timeout(Duration::from_secs(3), callback(&mut stream, &nonce)).await
            {
                break Ok::<_, String>(code);
            }
        }
    })
    .await
    .map_err(|_| "Tempo de autorização esgotado.")??;
    drop(listener);
    let mut app = state().lock().await;
    let token = app
        .exchange(
            &client()?,
            id,
            &[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", CALLBACK),
                ("code_verifier", &verifier),
            ],
        )
        .await?;
    let auth = Credentials {
        client: id.into(),
        refresh: token.refresh_token.ok_or(AUTH_ERROR)?,
        access: token.access_token,
        expires: now().saturating_add(token.expires_in),
    };
    write_credentials(&auth)?;
    app.target = None;
    app.credentials = Some(auth);
    Ok(())
}

fn needs_refresh(clock: u64, expires: u64) -> bool {
    clock.saturating_add(60) >= expires
}

fn api_error(status: u16, retry: Option<&str>) -> (String, u64) {
    match status {
        401 => (AUTH_ERROR.into(), 0),
        403 => (
            "Sem acesso. Confira o Premium e as permissões do aplicativo.".into(),
            0,
        ),
        404 => (
            "Abra o Spotify no dispositivo e confirme a saída.".into(),
            0,
        ),
        429 => {
            let seconds = retry
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(30)
                .max(1);
            (format!("Limite do Spotify. Aguarde {seconds} s."), seconds)
        }
        _ => (format!("O Spotify recusou o pedido ({status})."), 0),
    }
}

impl State {
    async fn send(&mut self, req: RequestBuilder) -> Result<reqwest::Response> {
        let wait = self.blocked_until.saturating_sub(now());
        if wait > 0 {
            return Err(format!("Aguarde {wait} s antes de consultar o Spotify."));
        }
        // Some gateways require an explicit length even for empty Spotify requests.
        // All payloads here are buffered JSON or URL-encoded forms.
        let (client, request) = req.build_split();
        let mut request = request.map_err(|_| NETWORK_ERROR)?;
        let size = match request.body() {
            None => 0,
            Some(body) => body.as_bytes().ok_or(NETWORK_ERROR)?.len(),
        };
        request
            .headers_mut()
            .insert(reqwest::header::CONTENT_LENGTH, size.into());
        let response = client.execute(request).await.map_err(|_| NETWORK_ERROR)?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            let retry = response
                .headers()
                .get("retry-after")
                .and_then(|s| s.to_str().ok());
            let (message, seconds) = api_error(status, retry);
            self.blocked_until = now().saturating_add(seconds);
            if status == 401 {
                if let Some(c) = &mut self.credentials {
                    c.expires = 0;
                }
            }
            return Err(message);
        }
        Ok(response)
    }

    async fn exchange(
        &mut self,
        http: &Client,
        id: &str,
        params: &[(&str, &str)],
    ) -> Result<Token> {
        let mut form = params.to_vec();
        form.push(("client_id", id));
        let req = http
            .post("https://accounts.spotify.com/api/token")
            .form(&form);
        self.send(req)
            .await?
            .json()
            .await
            .map_err(|_| AUTH_ERROR.into())
    }

    async fn ensure_token(&mut self, http: &Client) -> Result<()> {
        if self.credentials.is_none() {
            self.credentials = Some(read_credentials()?);
        }
        let c = self.credentials.as_ref().ok_or(AUTH_ERROR)?;
        if needs_refresh(now(), c.expires) {
            let (id, refresh) = (c.client.clone(), c.refresh.clone());
            let token = self
                .exchange(
                    http,
                    &id,
                    &[("grant_type", "refresh_token"), ("refresh_token", &refresh)],
                )
                .await?;
            let c = Credentials {
                client: id,
                refresh: token.refresh_token.unwrap_or(refresh),
                expires: now().saturating_add(token.expires_in),
                access: token.access_token,
            };
            write_credentials(&c)?;
            self.credentials = Some(c);
        }
        Ok(())
    }

    async fn api(&mut self, request: RequestBuilder) -> Result<Value> {
        let auth = self.credentials.as_ref().ok_or(AUTH_ERROR)?;
        let req = request.bearer_auth(&auth.access);
        let raw = self
            .send(req)
            .await?
            .bytes()
            .await
            .map_err(|_| NETWORK_ERROR)?;
        if raw.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&raw).map_err(|_| "Resposta inesperada do Spotify.".into())
    }
}

fn items(data: &Value) -> impl Iterator<Item = &Value> {
    data.as_array().into_iter().flatten()
}

fn outputs(devices: &Value) -> impl Iterator<Item = &Value> {
    items(&devices["devices"]).filter(|d| {
        d["is_restricted"] == false && d["id"].as_str().is_some_and(|id| !id.is_empty())
    })
}

fn transfer_target<'a>(value: &Value, devices: &'a Value) -> Option<&'a str> {
    if value["confirm"] != true {
        return None;
    }
    outputs(devices)
        .find(|d| d["id"] == value["id"])?
        .get("id")?
        .as_str()
}

fn artists(track: &Value) -> String {
    items(&track["artists"])
        .filter_map(|a| a["name"].as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn supports(playback: &Value, action: &str) -> bool {
    let denied = &playback["actions"]["disallows"];
    match action {
        "play" => denied["resuming"] != true,
        "pause" => denied["pausing"] != true,
        "seek" => denied["seeking"] != true,
        "next" => denied["skipping_next"] != true,
        "prev" => denied["skipping_prev"] != true,
        "shuffle" => denied["toggling_shuffle"] != true,
        "repeat" => {
            denied["toggling_repeat_context"] != true && denied["toggling_repeat_track"] != true
        }
        "volume" => playback["device"]["supports_volume"] != false,
        _ => false,
    }
}

fn status(playback: &Value, target: Option<&str>) -> Value {
    let device = &playback["device"];
    let track = &playback["item"];
    let active = device["id"].as_str();
    let confirmed = active.is_some() && active == target && device["is_restricted"] == false;
    let controls: Vec<_> = [
        "play", "pause", "next", "prev", "seek", "shuffle", "repeat", "volume",
    ]
    .into_iter()
    .filter(|name| confirmed && supports(playback, name))
    .collect();
    let volume = device["volume_percent"]
        .as_u64()
        .filter(|_| supports(playback, "volume"));
    let cover = items(&track["album"]["images"])
        .filter_map(|img| img["url"].as_str())
        .find(|url| url.starts_with("https://i.scdn.co/"))
        .unwrap_or_default();
    json!({
        "available":active.is_some(), "authorized":true, "device":device["name"],
        "deviceId":active, "confirmed":confirmed, "volume":volume, "controls":controls,
        "shuffle":playback["shuffle_state"], "repeat":playback["repeat_state"],
        "title":track["name"], "artist":artists(track), "cover":cover,
        "playing":playback["is_playing"], "uri":track["uri"],
        "position":playback["progress_ms"].as_f64().unwrap_or(0.0)/1000.0,
        "duration":track["duration_ms"].as_f64().unwrap_or(0.0)/1000.0
    })
}

fn spotify_uri(value: &Value, kind: &str) -> bool {
    value
        .as_str()
        .and_then(|v| v.strip_prefix(kind))
        .is_some_and(|id| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn thumbnail(images: &Value) -> Option<&str> {
    items(images)
        .filter_map(|i| i["url"].as_str())
        .filter(|url| {
            url.starts_with("https://i.scdn.co/")
                || url.starts_with("https://image-cdn-ak.spotifycdn.com/")
                || url.starts_with("https://mosaic.scdn.co/")
        })
        .last()
}
fn song(i: &Value) -> Value {
    json!({"title":i["name"],"artist":artists(i),"uri":i["uri"],"duration":i["duration_ms"].as_u64().unwrap_or_default()/1000,"cover":thumbnail(&i["album"]["images"])})
}
fn library_page(result: &Value, tracks: bool, offset: u64) -> Value {
    let mut rows = Vec::new();
    let mut count = 0;
    for entry in items(&result["items"]) {
        let position = offset + count;
        count += 1;
        if tracks {
            let track = entry
                .get("item")
                .filter(|v| !v.is_null())
                .unwrap_or(&entry["track"]);
            if entry["is_local"] == true
                || track["is_playable"] == false
                || !spotify_uri(&track["uri"], "spotify:track:")
            {
                continue;
            }
            let mut row = song(track);
            row["position"] = json!(position);
            rows.push(row)
        } else if spotify_uri(&entry["uri"], "spotify:playlist:") {
            rows.push(json!({"title":entry["name"],"artist":entry["owner"]["display_name"],"uri":entry["uri"],"cover":thumbnail(&entry["images"])}))
        }
    }
    let next = if count > 0 && result["next"].is_string() {
        Some(offset + count)
    } else {
        None
    };
    json!({"rows":rows,"next":next})
}
fn player_command(
    http: &Client,
    action: &str,
    value: &Value,
    target: &str,
) -> Result<RequestBuilder> {
    let method = match action {
        "next" | "prev" => Method::POST,
        "play" | "pause" | "seek" | "repeat" | "shuffle" | "volume" => Method::PUT,
        _ => return Err(INVALID.into()),
    };
    let endpoint = if action == "prev" { "previous" } else { action };
    let req = http
        .request(
            method,
            format!("https://api.spotify.com/v1/me/player/{endpoint}"),
        )
        .query(&[("device_id", target)]);
    Ok(match action {
        "play" if value.is_object() && spotify_uri(&value["playlist"], "spotify:playlist:") => {
            let pos = value["position"]
                .as_u64()
                .filter(|p| *p < 100000)
                .ok_or(INVALID)?;
            req.json(
                &json!({"context_uri":value["playlist"],"offset":{"position":pos},"position_ms":0}),
            )
        }
        "play" if spotify_uri(value, "spotify:track:") => req.json(&json!({"uris":[value]})),
        "play" if spotify_uri(value, "spotify:playlist:") => {
            req.json(&json!({"context_uri":value}))
        }
        "play" | "pause" | "prev" | "next" if value.is_null() => req,
        "seek" => {
            let sec = value
                .as_f64()
                .filter(|x| (0.0..=86400.0).contains(x))
                .ok_or(INVALID)?;
            req.query(&[("position_ms", (sec * 1000.0).round() as u64)])
        }
        "volume" => {
            let volume = value.as_u64().filter(|x| *x <= 100).ok_or(INVALID)?;
            req.query(&[("volume_percent", volume)])
        }
        "shuffle" => req.query(&[("state", value.as_bool().ok_or(INVALID)?)]),
        "repeat" => {
            let mode = value
                .as_str()
                .filter(|m| matches!(*m, "off" | "track" | "context"))
                .ok_or(INVALID)?;
            req.query(&[("state", mode)])
        }
        _ => return Err(INVALID.into()),
    })
}

pub async fn request(action: &str, value: &Value) -> Result<Value> {
    const PLAYER: &str = "https://api.spotify.com/v1/me/player";
    const DEVICES: &str = "https://api.spotify.com/v1/me/player/devices";

    // No pending operations on reconnect and no replay on HTTP errors.
    let mut app = state()
        .try_lock()
        .map_err(|_| "O Spotify está ocupado. Tente de novo.")?;
    if !is_authorized() {
        app.credentials = None;
        app.target = None;
        return if action == "status" {
            Ok(json!({"available":false, "authorized":false, "confirmed":false}))
        } else {
            Err(AUTH_ERROR.into())
        };
    }
    let http = client()?;
    app.ensure_token(&http).await?;
    match action {
        "status" => {
            let playback = app.api(http.get(PLAYER)).await?;
            let view = status(&playback, app.target.as_deref());
            // A transfer can take a moment to appear. Only a command issued
            // against a mismatched device invalidates the pending selection.
            Ok(view)
        }
        "devices" => {
            let list = app.api(http.get(DEVICES)).await?;
            Ok(Value::Array(
                outputs(&list)
                    .map(|d| json!({"id":d["id"], "name":d["name"],"type":d["type"],"active":d["is_active"]}))
                    .collect(),
            ))
        }
        "transfer" => {
            let list = app.api(http.get(DEVICES)).await?;
            let id = transfer_target(value, &list).ok_or(CONFIRM)?;
            app.target = None;
            app.api(
                http.put(PLAYER)
                    .json(&json!({"device_ids":[id],"play":false})),
            )
            .await?;
            app.target = Some(id.to_owned());
            Ok(Value::Null)
        }
        "search" => {
            let q = value
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.len() <= 200)
                .ok_or(INVALID)?;
            let result = app
                .api(http.get("https://api.spotify.com/v1/search").query(&[
                    ("q", q),
                    ("type", "track"),
                    ("limit", "10"),
                ]))
                .await?;
            Ok(Value::Array(
                items(&result["tracks"]["items"])
                    .filter(|i| spotify_uri(&i["uri"], "spotify:track:"))
                    .map(song)
                    .collect(),
            ))
        }
        "playlists" | "tracks" => {
            let offset = value.get("offset").and_then(Value::as_u64).unwrap_or(0);
            if offset >= 100000 {
                return Err(INVALID.into());
            }
            let tracks = action == "tracks";
            let url = if tracks {
                let uri = &value["playlist"];
                if !spotify_uri(uri, "spotify:playlist:") {
                    return Err(INVALID.into());
                }
                format!(
                    "https://api.spotify.com/v1/playlists/{}/items",
                    uri.as_str()
                        .unwrap()
                        .trim_start_matches("spotify:playlist:")
                )
            } else {
                "https://api.spotify.com/v1/me/playlists".to_string()
            };
            let result=app.api(http.get(url).query(&[("limit",30u64),("offset",offset)])).await.map_err(|err|{
                if tracks && err==api_error(404,None).0 {"O Spotify não disponibilizou as faixas desta playlist. Tente tocar a lista inteira.".to_string()}else{err}
            })?;
            Ok(library_page(&result, tracks, offset))
        }
        "save" if spotify_uri(value, "spotify:track:") => {
            let uri = value.as_str().ok_or(INVALID)?;
            app.api(
                http.put("https://api.spotify.com/v1/me/library")
                    .query(&[("uris", uri)]),
            )
            .await
        }
        "play" | "pause" | "next" | "prev" | "seek" | "volume" | "shuffle" | "repeat" => {
            let id = app.target.clone().ok_or(CONFIRM)?;
            let command = player_command(&http, action, value, &id)?;
            // A new active Connect device must not be silently replaced or controlled.
            let playback = app.api(http.get(PLAYER)).await?;
            if status(&playback, Some(&id))["confirmed"] != true {
                app.target = None;
                return Err(CONFIRM.into());
            }
            let allowed = if action == "play" && !value.is_null() {
                playback["actions"]["disallows"]["interrupting_playback"] != true
            } else {
                supports(&playback, action)
            };
            if !allowed {
                return Err("Este controle está indisponível no Spotify.".into());
            }
            app.api(command).await
        }
        _ => Err(INVALID.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn spotify_requests_declare_exact_lengths_on_the_wire() {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let http = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let mut app = State::default();
        for req in [
            http.get(format!("{url}/me/player/devices")),
            http.get(format!("{url}/me/playlists")),
            http.put(format!("{url}/me/player/pause")),
            http.post(format!("{url}/me/player/next")),
            http.put(format!("{url}/me/player"))
                .json(&json!({"device_ids":["echo"],"play":false})),
            http.put(format!("{url}/me/player/play"))
                .json(&json!({"context_uri":"spotify:playlist:demo","offset":{"position":2}})),
            http.post(format!("{url}/api/token"))
                .form(&[("code", "música")]),
        ] {
            let built = req.try_clone().unwrap().build().unwrap();
            let expected = built
                .body()
                .and_then(|body| body.as_bytes())
                .unwrap_or_default();
            let receive = async {
                let (stream, _) = server.accept().await.unwrap();
                let mut reader = BufReader::new(stream);
                let mut lengths = Vec::new();
                loop {
                    let mut line = String::new();
                    assert!(reader.read_line(&mut line).await.unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        lengths.push(value.trim().parse::<usize>().unwrap());
                    }
                }
                let status = if lengths == [expected.len()] {
                    let mut body = vec![0; expected.len()];
                    reader.read_exact(&mut body).await.unwrap();
                    assert_eq!(body, expected);
                    "204 No Content"
                } else {
                    "411 Length Required"
                };
                let reply = format!("HTTP/1.1 {status}\r\nConnection: close\r\n\r\n");
                reader.get_mut().write_all(reply.as_bytes()).await.unwrap();
            };
            let (result, ()) = tokio::join!(app.send(req), receive);
            result.unwrap();
        }
    }

    #[test]
    fn destination_requires_explicit_confirmation_and_unrestricted_device() {
        let list = json!({"devices":[
            {"name":"PC","id":"A","type":"Computer","is_restricted":false},
            {"name":"Outro","id":"B","type":"Smartphone","is_restricted":false},
            {"name":"Echo","id":"E","type":"Speaker","is_restricted":false},
            {"name":"TV","id":"C","type":"Computer","is_restricted":true}
        ]});
        assert_eq!(
            transfer_target(&json!({"id":"A","confirm":true}), &list),
            Some("A")
        );
        assert!(transfer_target(&json!({"id":"A"}), &list).is_none());
        for id in ["B", "E"] {
            assert_eq!(
                transfer_target(&json!({"id":id,"confirm":true}), &list),
                Some(id)
            );
        }
        for id in ["C", "D"] {
            assert!(transfer_target(&json!({"id":id,"confirm":true}), &list).is_none());
        }
    }

    #[test]
    fn playlist_positions_include_skipped_rows() {
        let uri = "spotify:track:1234567890123456789012";
        let items = json!({"items":[{"item":null},{"item":{"uri":uri,"name":"Song"}},{"track":{"uri":uri}},{"item":{"is_playable":false,"uri":uri}}],"next":"page2"});
        let data = library_page(&items, true, 30);
        assert_eq!(data["rows"].as_array().unwrap().len(), 2);
        assert_eq!(data["rows"][0]["position"], 31);
        assert_eq!(data["rows"][1]["position"], 32);
        assert_eq!(data["next"], 34);
    }
    #[test]
    fn playlist_plays_in_context() {
        let h = client().unwrap();
        let p = "spotify:playlist:1234567890123456789012";
        let r = player_command(&h, "play", &json!({"playlist":p,"position":31}), "echo")
            .unwrap()
            .build()
            .unwrap();
        let body: Value = serde_json::from_slice(r.body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(body["offset"]["position"], 31);
        assert_eq!(body["context_uri"], p);
        assert!(r.url().as_str().contains("device_id=echo"));
        assert!(player_command(&h, "play", &json!({"playlist":p,"position":-1}), "echo").is_err());
    }
    #[test]
    fn an_unrelated_active_device_never_inherits_confirmation() {
        let playing = json!({"device":{"id":"A","name":"PC","is_restricted":false}});
        assert_eq!(status(&playing, Some("A"))["confirmed"], true);
        assert_eq!(status(&playing, Some("B"))["confirmed"], false);
        assert_eq!(status(&playing, None)["confirmed"], false);
        assert_eq!(status(&Value::Null, None)["confirmed"], false);
    }

    #[test]
    fn unconfirmed_devices_can_show_metadata_without_playback_controls() {
        let playback = json!({"device":{"id":"A","is_restricted":false},"item":{"name":"Song"}});
        let preview = status(&playback, None);
        assert_eq!(preview["title"], "Song");
        assert_eq!(preview["controls"], json!([]));
        assert_eq!(preview["confirmed"], false);
    }

    #[test]
    fn commands_are_bound_to_one_device_and_validated() {
        let http = client().unwrap();
        let req = player_command(&http, "prev", &Value::Null, "pc")
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(
            req.url().as_str(),
            "https://api.spotify.com/v1/me/player/previous?device_id=pc"
        );
        assert!(player_command(&http, "volume", &json!(101), "pc").is_err());
        assert!(player_command(&http, "seek", &json!(-1), "pc").is_err());
        assert!(player_command(&http, "play", &json!("https://example.com"), "pc").is_err());
        assert!(player_command(&http, "next/../play", &Value::Null, "pc").is_err());
    }

    #[test]
    fn respects_playback_restrictions() {
        let item = json!({"device":{"supports_volume":false,"volume_percent":31},
            "actions":{"disallows":{"skipping_prev":true,"seeking":true}}});
        assert!(supports(&item, "next"));
        assert!(!supports(&item, "prev"));
        assert!(!supports(&item, "seek"));
        assert!(status(&item, None)["volume"].is_null());
    }

    #[test]
    fn token_expiry_and_account_limits() {
        assert!(needs_refresh(100, 101));
        assert!(needs_refresh(100, 90));
        assert!(!needs_refresh(100, 3600));
        assert!(api_error(403, None).0.contains("Premium"));
        assert_eq!(api_error(429, Some("125")).1, 125);
        assert_eq!(api_error(429, None).1, 30);
    }

    #[test]
    fn callback_checks_origin_path_and_state() {
        let request =
            "GET /callback?code=abc&state=random HTTP/1.1\r\nHost: 127.0.0.1:8789\r\n\r\n";
        assert_eq!(callback_code(request, "random").as_deref(), Some("abc"));
        assert_eq!(callback_code(request, "wrong"), None);
        for bad in [
            request.replace("callback", "wrong"),
            request.replace("127.0.0.1", "evil.com"),
        ] {
            assert!(callback_code(&bad, "random").is_none());
        }
    }

    #[test]
    fn pkce_rfc7636_vector() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
}
