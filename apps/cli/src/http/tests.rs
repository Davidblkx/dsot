//! Requests to the router, without a network.

mod api;
#[allow(dead_code, reason = "shared with the tests of the core")]
#[path = "../../../../crates/core/tests/common/catalog.rs"]
mod catalog;
mod github;
#[allow(dead_code, reason = "shared with the tests of the core")]
#[path = "../../../../crates/core/tests/common/http.rs"]
mod mock_http;

use axum::body::{Body, to_bytes};
use axum::http::header::{CONTENT_TYPE, SET_COOKIE};
use axum::http::{Request, Response, StatusCode};
use axum::routing::get;
use dsot_core::config::ConfigLoadOptions;
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

use super::*;
use catalog::{FakeCatalog, chain, release};

const PASSWORD: &str = "correct horse";

struct Server {
    dir: TempDir,
    router: Router,
}

impl Server {
    fn new(http: &str) -> Self {
        Self::with(http, "").0
    }

    /// Also return the application, to let it go online.
    fn with(http: &str, more: &str) -> (Self, App) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("music")).unwrap();
        let path = |name: &str| dir.path().join(name).display().to_string();
        let text = format!(
            "# mine\ndata_dir = '{}'\n[catalog.discogs]\ntoken = \"t0ken\"\n\
             [storage.local.default]\npath = '{}'\n[http]\n{http}\n{more}\n",
            path("data"),
            path("music")
        );
        std::fs::write(path("config.toml"), text).unwrap();
        let sources = ConfigLoadOptions {
            config_path: Some(path("config.toml").into()),
            ..Default::default()
        };
        let trust = release(1, "Low", "Trust", &[&["Amazing Grace"]]);
        let catalogs = chain(&[&FakeCatalog::with([trust])]);
        let app = App::open_with_catalogs(sources, catalogs).unwrap();
        let auth = AuthState::new(&dir.path().join("data"));
        let router = build_router(AppState::new(app.clone(), auth));
        (Self { dir, router }, app)
    }

    /// Without a login.
    fn open() -> Self {
        Self::new("auth_required = false")
    }

    async fn send(&self, request: Request<Body>) -> Response<Body> {
        self.router.clone().oneshot(request).await.unwrap()
    }

    /// Send a request with these headers and return status and JSON.
    async fn call_with(
        &self,
        headers: &[(&str, &str)],
        method: &str,
        path: &str,
        body: Value,
    ) -> (u16, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"))
            .header("host", "localhost:8080");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let body = if body.is_null() {
            Body::empty()
        } else {
            request = request.header(CONTENT_TYPE, "application/json");
            Body::from(body.to_string())
        };
        read(self.send(request.body(body).unwrap()).await).await
    }

    async fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        self.call_with(&[], method, path, body).await
    }

    async fn get(&self, path: &str) -> Value {
        let (status, body) = self.call("GET", path, Value::Null).await;
        assert_eq!(status, 200, "{path}: {body}");
        body
    }

    /// Create something and return its id.
    async fn create(&self, path: &str, body: Value) -> String {
        let (status, body) = self.call("POST", path, body).await;
        assert_eq!(status, 201, "{path}: {body}");
        body["id"].as_str().unwrap().to_string()
    }

    /// Log in through `path` and return the cookie.
    async fn login(&self, path: &str, password: &str) -> Result<String, u16> {
        let request = Request::post(format!("/api/v1/auth/{path}"))
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(json!({ "password": password }).to_string()));
        let response = self.send(request.unwrap()).await;
        if response.status() != StatusCode::OK {
            return Err(response.status().as_u16());
        }
        let cookie = response.headers()[SET_COOKIE].to_str().unwrap().to_string();
        let attributes = "; HttpOnly; SameSite=Strict; Path=/; Max-Age=604800";
        assert!(cookie.contains(attributes), "{cookie}");
        assert_eq!(read(response).await.1, json!({ "authenticated": true }));
        Ok(cookie.split(';').next().unwrap().to_string())
    }
}

async fn read(response: Response<Body>) -> (u16, Value) {
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = serde_json::from_slice(&bytes);
    let body = body.unwrap_or_else(|_| Value::from(String::from_utf8_lossy(&bytes)));
    (status, body)
}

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
        "/release-groups",
        "/releases",
        "/recordings",
        "/tracks",
        "/catalog/providers",
        "/inbox",
        "/storage/status",
        "/storage/dangling",
        "/files",
        "/files/cache",
        "/devices",
        "/config",
        "/github/status",
        "/auth/me",
        "/auth/tokens",
    ] {
        let (status, _) = server.call("GET", path, Value::Null).await;
        assert_eq!(status, 401, "{path}");
    }
    let request = Request::post("/api/v1/auth/setup")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "password": PASSWORD }).to_string()));
    let response = server.send(request.unwrap()).await;
    let cookie = response.headers()[SET_COOKIE].to_str().unwrap();
    assert!(cookie.ends_with("; Secure"), "{cookie}");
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

#[tokio::test]
async fn other_web_pages_cannot_use_a_server_without_login() {
    let server = Server::open();
    let status = async |headers: &[(&str, &str)]| {
        let mut request = Request::get("/api/v1/artists");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        server
            .send(request.body(Body::empty()).unwrap())
            .await
            .status()
    };
    let same = [("host", "localhost:1"), ("origin", "http://localhost:1")];
    assert_eq!(status(&same).await, 200);
    let foreign = [("host", "localhost:1"), ("origin", "https://evil.com")];
    assert_eq!(status(&foreign).await, 403);
    assert_eq!(status(&[("host", "evil.com")]).await, 403); // DNS rebinding
}

#[tokio::test]
async fn the_web_interface_is_public() {
    let server = Server::new("");
    let get_file = async |path: &str| {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = server.send(request).await;
        let kind = response.headers().get(CONTENT_TYPE).cloned();
        let kind = kind.map_or_else(String::new, |k| k.to_str().unwrap().to_string());
        let (status, body) = read(response).await;
        (status, kind, body.as_str().unwrap_or_default().to_string())
    };
    let (status, _, hint) = get_file("/").await;
    assert!(status == 200 && hint.contains("dsot web install"));

    let web = server.dir.path().join("data/web");
    std::fs::create_dir_all(web.join("assets")).unwrap();
    std::fs::write(web.join("index.html"), "<p>app").unwrap();
    std::fs::write(web.join("assets/app.js"), "run()").unwrap();
    for path in ["/", "/index.html", "/artists/123", "/settings"] {
        let (status, kind, body) = get_file(path).await;
        assert_eq!((status, body.as_str()), (200, "<p>app"), "{path}");
        assert!(kind.starts_with("text/html"));
    }
    let (_, kind, body) = get_file("/assets/app.js").await;
    assert_eq!((kind.as_str(), body.as_str()), ("text/javascript", "run()"));
    for path in ["/assets/old.js", "/api/v1/does-not-exist", "/api/x", "/api"] {
        let (status, kind, _) = get_file(path).await;
        assert_eq!((status, kind.as_str()), (404, "application/json"), "{path}");
    }
    let secret = std::fs::read_to_string(server.dir.path().join("config.toml")).unwrap();
    for path in [
        "/../../config.toml",
        "/%2e%2e/%2e%2e/config.toml",
        "/..%2f..%2fconfig.toml",
    ] {
        assert_ne!(get_file(path).await.2, secret, "{path}");
    }
}

#[tokio::test]
async fn running_requests_are_finished_on_shutdown() {
    let (started, mut handler) = tokio::sync::mpsc::channel(1);
    let slow = move || async move {
        started.send(()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        "done"
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let (stop, stopped) = watch::channel(false);
    let router = Router::new().route("/", get(slow));
    let server = tokio::spawn(serve_http(listener, router, stopped));
    let request = tokio::spawn(async move { reqwest::get(url).await?.text().await });
    handler.recv().await.unwrap();
    stop.send(true).unwrap();
    assert_eq!(request.await.unwrap().unwrap(), "done");
    server.await.unwrap().unwrap();
}
