use super::*;

const PASSWORD: &str = "correct horse";

fn state() -> (tempfile::TempDir, AuthState) {
    let dir = tempfile::tempdir().unwrap();
    let state = AuthState::new(dir.path());
    (dir, state)
}

fn file(dir: &tempfile::TempDir) -> String {
    std::fs::read_to_string(dir.path().join("http_auth.json")).unwrap()
}

#[test]
fn the_first_password_can_be_set_once() {
    let (dir, state) = state();
    assert!(state.is_setup_required().unwrap());
    let weak = state.setup_password("1234567");
    assert!(matches!(weak, Err(AuthError::WeakPassword)));
    assert!(state.is_setup_required().unwrap());

    let session = state.setup_password(PASSWORD).unwrap();
    assert!(state.verify_session(&session).unwrap());
    assert!(!state.is_setup_required().unwrap());
    let again = state.setup_password("another one");
    assert!(matches!(again, Err(AuthError::AlreadyConfigured)));

    let stored = file(&dir);
    assert!(stored.contains("$argon2id$"), "{stored}");
    assert!(!stored.contains(PASSWORD) && !stored.contains(&session));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let metadata = std::fs::metadata(dir.path().join("http_auth.json")).unwrap();
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    }
}

#[test]
fn a_token_also_ends_the_setup() {
    let (_dir, state) = state();
    state.create_token("script").unwrap();
    assert!(!state.is_setup_required().unwrap());
    let setup = state.setup_password(PASSWORD);
    assert!(matches!(setup, Err(AuthError::AlreadyConfigured)));
    assert_eq!(state.login(PASSWORD).unwrap(), None);
}

#[test]
fn sessions_expire_and_end_with_the_password() {
    let (dir, state) = state();
    state.set_password(PASSWORD).unwrap();
    assert_eq!(state.login("wrong password").unwrap(), None);
    let login = || state.login(PASSWORD).unwrap().unwrap();
    let (a, b, c) = (login(), login(), login());
    assert_ne!(a, b);
    assert!(!state.verify_session("bogus").unwrap());
    state.revoke_session(&a);
    assert!(!state.verify_session(&a).unwrap());

    // Every use prolongs a session.
    let later = |days: u64| Instant::now() + Duration::from_secs(days * 24 * 60 * 60);
    assert!(state.verify_session_at(&b, later(6)).unwrap());
    assert!(state.verify_session_at(&b, later(12)).unwrap());
    assert!(!state.verify_session_at(&b, later(20)).unwrap());
    assert!(!state.verify_session(&b).unwrap());

    // Another process, like the command line, sets a new password.
    AuthState::new(dir.path())
        .set_password("something new")
        .unwrap();
    assert!(!state.verify_session(&c).unwrap());
    assert!(state.login("something new").unwrap().is_some());
}

#[test]
fn tokens_work_until_they_are_revoked() {
    let (dir, state) = state();
    let (summary, token) = state.create_token(" backup ").unwrap();
    assert!(token.starts_with("dsot_tok_") && token.len() == 9 + 64);
    assert_eq!(summary.name, "backup");
    assert!(!file(&dir).contains(&token));
    for name in ["backup", " "] {
        let error = state.create_token(name).unwrap_err();
        assert!(matches!(error, AuthError::InvalidToken(_)));
    }

    assert_eq!(state.list_tokens().unwrap()[0].last_used_ms, None);
    assert!(state.verify_bearer(&token).unwrap());
    assert!(state.list_tokens().unwrap()[0].last_used_ms.is_some());
    let wrong = format!("dsot_tok_{}", "0".repeat(64));
    assert!(!state.verify_bearer(&wrong).unwrap());
    assert!(!state.verify_bearer("").unwrap());

    let (by_id, second) = state.create_token("second").unwrap();
    let other_process = AuthState::new(dir.path());
    assert!(other_process.revoke_token("backup").unwrap());
    assert!(!other_process.revoke_token("backup").unwrap());
    assert!(!state.verify_bearer(&token).unwrap());
    assert!(state.verify_bearer(&second).unwrap());
    assert!(state.revoke_token(&by_id.id.to_string()).unwrap());
    assert_eq!(state.list_tokens().unwrap(), []);
}

#[test]
fn the_environment_only_sets_a_missing_password() {
    let (_dir, state) = state();
    assert!(!state.bootstrap(None).unwrap());
    assert!(!state.bootstrap(Some("")).unwrap());
    assert!(state.bootstrap(Some("short")).is_err());
    assert!(state.bootstrap(Some(PASSWORD)).unwrap());
    assert!(!state.bootstrap(Some("another one")).unwrap());
    assert!(state.login(PASSWORD).unwrap().is_some());
}

#[test]
fn a_damaged_file_does_not_open_the_setup() {
    let (dir, state) = state();
    for text in [
        "",
        "{",
        r#"{"version":2,"password_hash":null,"api_tokens":[]}"#,
    ] {
        std::fs::write(dir.path().join("http_auth.json"), text).unwrap();
        let error = state.is_setup_required().unwrap_err();
        assert!(matches!(error, AuthError::Damaged { .. }));
        assert!(state.setup_password(PASSWORD).is_err());
        assert_eq!(file(&dir), text);
    }
}

#[test]
fn only_loopback_works_without_a_login() {
    let check = |bind: &str, auth, insecure| {
        validate_bind_policy(bind.parse().unwrap(), auth, insecure).is_ok()
    };
    assert!(!check("0.0.0.0:8080", false, false));
    assert!(!check("[::]:8080", false, false));
    assert!(check("0.0.0.0:8080", true, false));
    assert!(check("0.0.0.0:8080", false, true));
    assert!(check("127.0.0.1:8080", false, false));
    assert!(check("[::1]:8080", false, false));
}
