//! Who may use the API.

use super::*;

#[tokio::test]
async fn the_first_visitor_sets_the_password() {
    let server = Server::new("");
    let health = server.get("/health").await;
    assert_eq!(health["setup_required"], true);
    assert_eq!(health["authenticated"], false);
    let (status, body) = server.call("GET", "/artists", Value::Null).await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (401, &json!("unauthorized"))
    );
    assert_eq!(server.login("login", PASSWORD).await, Err(401));

    assert_eq!(server.login("setup", "short").await, Err(400));
    let cookie = server.login("setup", PASSWORD).await.unwrap();
    assert_eq!(server.login("setup", PASSWORD).await, Err(409));
    let headers = [("cookie", cookie.as_str())];
    let call = |method, path| server.call_with(&headers, method, path, Value::Null);
    assert_eq!(call("GET", "/artists").await, (200, json!([])));
    let (_, health) = call("GET", "/health").await;
    assert_eq!(health["setup_required"], false);
    assert_eq!(health["authenticated"], true);

    assert_eq!(call("POST", "/auth/logout").await.0, 200);
    assert_eq!(call("GET", "/auth/me").await.0, 401);
    assert_eq!(server.login("login", "wrong password").await, Err(401));
    assert!(server.login("login", PASSWORD).await.is_ok());
}

#[tokio::test]
async fn every_route_but_the_login_is_private() {
    let server = Server::new("secure_cookies = true");
    for path in [
        "/search?q=x",
        "/artists",
        "/artists/duplicates",
        "/catalog/artists/search?q=x",
        "/catalog/artists/deezer/115",
        "/tasks",
        "/release-groups",
        "/albums",
        "/composers",
        "/composers/0193c8a0-0000-7000-8000-000000000000",
        "/releases/0193c8a0-0000-7000-8000-000000000000/edition-candidates",
        "/releases",
        "/recordings",
        "/tracks",
        "/catalog/providers",
        "/inbox",
        "/storage/status",
        "/storage/dangling",
        "/storage/mirror/status",
        "/files",
        "/files/cache",
        "/files/0193c8a0-0000-7000-8000-000000000000/stream",
        "/devices",
        "/config",
        "/github/status",
        "/auth/me",
        "/auth/tokens",
    ] {
        let (status, _) = server.call("GET", path, Value::Null).await;
        assert_eq!(status, 401, "{path}");
    }
    for path in [
        "/storage/mirror",
        "/artists/merge",
        "/artists/0193c8a0-0000-7000-8000-000000000000/enrich",
        "/tasks/1/cancel",
        "/tasks/clear",
    ] {
        let (status, _) = server.call("POST", path, Value::Null).await;
        assert_eq!(status, 401, "{path}");
    }
    const ID: &str = "0193c8a0-0000-7000-8000-000000000000";
    for (method, path) in [
        ("POST", "/composers".to_string()),
        ("PATCH", format!("/composers/{ID}")),
        ("DELETE", format!("/composers/{ID}")),
        ("PATCH", format!("/release-groups/{ID}")),
        ("PUT", format!("/release-groups/{ID}/composers")),
        ("POST", format!("/release-groups/{ID}/contributors")),
        ("DELETE", format!("/release-groups/{ID}/contributors/{ID}")),
        ("POST", format!("/releases/{ID}/virtual-edition")),
        ("POST", format!("/releases/{ID}/virtual-edition/preview")),
    ] {
        let (status, _) = server.call(method, &path, Value::Null).await;
        assert_eq!(status, 401, "{method} {path}");
    }
    let request = Request::post("/api/v1/auth/setup")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "password": PASSWORD }).to_string()));
    let response = server.send(request.unwrap()).await;
    let cookie = response.headers()[SET_COOKIE].to_str().unwrap();
    assert!(cookie.ends_with("; Secure"), "{cookie}");
}

#[tokio::test]
async fn playlists_and_queues_are_private() {
    const ID: &str = "0193c8a0-0000-7000-8000-000000000000";
    let server = Server::new("");
    for (method, path) in [
        ("GET", "/playlists".to_string()),
        ("POST", "/playlists".to_string()),
        ("GET", format!("/playlists/{ID}")),
        ("PATCH", format!("/playlists/{ID}")),
        ("DELETE", format!("/playlists/{ID}")),
        ("POST", format!("/playlists/{ID}/duplicate")),
        ("POST", format!("/playlists/{ID}/items")),
        ("DELETE", format!("/playlists/{ID}/items/{ID}")),
        ("POST", format!("/playlists/{ID}/reorder")),
        ("GET", "/queues".to_string()),
        ("GET", "/queues/active".to_string()),
        ("POST", "/queues/start".to_string()),
        ("POST", "/queues/enqueue".to_string()),
        ("GET", format!("/queues/{ID}")),
        ("DELETE", format!("/queues/{ID}")),
        ("POST", format!("/queues/{ID}/resume")),
        ("POST", format!("/queues/{ID}/shuffle")),
        ("POST", format!("/queues/{ID}/sync-playlist")),
        ("POST", format!("/queues/{ID}/save-playlist")),
        ("POST", format!("/queues/{ID}/next")),
        ("POST", format!("/queues/{ID}/previous")),
        ("POST", format!("/queues/{ID}/reorder")),
        ("PUT", format!("/queues/{ID}/loop")),
        ("PUT", format!("/queues/{ID}/active-item")),
        ("DELETE", format!("/queues/{ID}/items/{ID}")),
    ] {
        let (status, _) = server.call(method, &path, Value::Null).await;
        assert_eq!(status, 401, "{method} {path}");
    }
}

#[tokio::test]
async fn api_tokens_work_until_revoked() {
    let server = Server::new("");
    let cookie = server.login("setup", PASSWORD).await.unwrap();
    let headers = [("cookie", cookie.as_str())];
    let body = json!({ "name": "backup" });
    let (status, created) = server
        .call_with(&headers, "POST", "/auth/tokens", body)
        .await;
    assert_eq!(status, 201);
    let bearer = format!("Bearer {}", created["token"].as_str().unwrap());
    let with_token = [("authorization", bearer.as_str())];
    let (status, tokens) = server
        .call_with(&with_token, "GET", "/auth/tokens", Value::Null)
        .await;
    assert_eq!((status, &tokens[0]["name"]), (200, &json!("backup")));
    assert!(tokens[0].get("hash").is_none() && tokens[0].get("token").is_none());

    let path = format!("/auth/tokens/{}", created["id"].as_str().unwrap());
    let revoke = || server.call_with(&headers, "DELETE", &path, Value::Null);
    assert_eq!(revoke().await, (200, json!({ "revoked": true })));
    assert_eq!(revoke().await.0, 404);
    let after = server.call_with(&with_token, "GET", "/artists", Value::Null);
    assert_eq!(after.await.0, 401);
}
