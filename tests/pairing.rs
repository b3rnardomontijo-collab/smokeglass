#[path = "../src/auth.rs"]
mod auth;
use auth::*;
#[test]
fn session_and_revocation() {
    let mut gate = Gate::new(None);
    assert!(!gate.allowed("guess"));
    let token = gate.grant();
    assert!(gate.allowed(&token));
    gate.revoke();
    assert!(!gate.allowed(&token));
}
#[test]
fn origin_and_commands() {
    assert!(same_origin("https://192.168.0.2:8765", "192.168.0.2:8765"));
    assert!(!same_origin("https://example.org", "192.168.0.2:8765"));
    assert!(!action_ok("cmd"));
    assert!(!action_ok("spotify.shell"));
    assert!(action_ok("mic"));
}
#[test]
fn code_and_replay() {
    let mut gate = Gate::new(None);
    let code = gate.code.clone();
    assert!(!gate.check("abc"));
    assert!(gate.check(&code));
    assert!(!gate.check(&code));
    gate.refresh();
    gate.deadline = std::time::Instant::now();
    assert!(!gate.check(&gate.code.clone()));
    let mut ids = Replay::default();
    assert!(ids.accept("1"));
    assert!(!ids.accept("1"));
    assert!(!ids.accept(""));
}
