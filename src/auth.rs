use rand::{rngs::OsRng, Rng, RngCore};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashSet, VecDeque},
    time::{Duration, Instant},
};
pub fn secret() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}
pub struct Gate {
    pub code: String,
    pub deadline: Instant,
    pub paused: bool,
    pub saved: Option<String>,
    attempts: u8,
}
impl Gate {
    pub fn new(saved: Option<String>) -> Self {
        let mut gate = Self {
            code: String::new(),
            deadline: Instant::now(),
            paused: false,
            saved,
            attempts: 0,
        };
        gate.refresh();
        gate
    }
    pub fn refresh(&mut self) {
        self.code = format!("{:06}", OsRng.gen_range(0..1000000));
        self.attempts = 0;
        self.deadline = Instant::now() + Duration::from_secs(300);
    }
    pub fn check(&mut self, code: &str) -> bool {
        if self.paused || Instant::now() >= self.deadline || self.attempts >= 5 {
            return false;
        }
        self.attempts += 1;
        if code != self.code {
            return false;
        }
        self.deadline = Instant::now();
        true
    }
    pub fn grant(&mut self) -> String {
        let t = secret();
        self.saved = Some(hash(&t));
        t
    }
    pub fn revoke(&mut self) {
        self.saved = None;
        self.refresh()
    }
    pub fn allowed(&self, token: &str) -> bool {
        !self.paused && self.saved.as_ref().is_some_and(|d| *d == hash(token))
    }
    pub fn remaining(&self) -> u64 {
        if self.attempts >= 5 {
            0
        } else {
            self.deadline
                .saturating_duration_since(Instant::now())
                .as_secs()
        }
    }
}
pub fn same_origin(origin: &str, host: &str) -> bool {
    origin == format!("https://{host}")
}
pub fn action_ok(a: &str) -> bool {
    matches!(
        a,
        "state"
            | "mic"
            | "mute"
            | "discord"
            | "capture"
            | "notes"
            | "desktop"
            | "volume"
            | "text"
            | "pointer"
            | "brightness"
            | "input"
            | "custom"
            | "play"
            | "pause"
            | "prev"
            | "next"
            | "seek"
    ) || matches!(
        a.strip_prefix("spotify."),
        Some(
            "status"
                | "devices"
                | "transfer"
                | "search"
                | "playlists"
                | "tracks"
                | "play"
                | "pause"
                | "next"
                | "prev"
                | "seek"
                | "volume"
                | "save"
                | "shuffle"
                | "repeat"
        )
    )
}
#[derive(Default)]
pub struct Replay {
    seen: HashSet<String>,
    order: VecDeque<String>,
}
impl Replay {
    pub fn accept(&mut self, id: &str) -> bool {
        if id.is_empty() || id.len() > 96 || !self.seen.insert(id.to_string()) {
            return false;
        }
        self.order.push_back(id.to_string());
        if self.order.len() > 1024 {
            if let Some(k) = self.order.pop_front() {
                self.seen.remove(&k);
            }
        }
        true
    }
}
