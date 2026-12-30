//! Checks before any handler runs.

use axum::extract::{Request, State};
use axum::http::header::{AUTHORIZATION, COOKIE, HOST, ORIGIN};
use axum::http::{HeaderMap, HeaderName, StatusCode};
use axum::middleware::Next;
use axum::response::Response;

use super::AppState;
use super::error::ApiError;

pub const SESSION_COOKIE: &str = "dsot_session";

fn header<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

/// The session of a browser.
pub fn session_token(headers: &HeaderMap) -> Option<String> {
    let cookies = headers.get_all(COOKIE).into_iter();
    let mut cookies = cookies
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'));
    let token = cookies.find_map(|cookie| {
        let (name, value) = cookie.trim().split_once('=')?;
        (name == SESSION_COOKIE).then_some(value)
    });
    token.map(str::to_string)
}

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let (scheme, token) = header(headers, &AUTHORIZATION)?.split_once(' ')?;
    let is_bearer = scheme.eq_ignore_ascii_case("bearer");
    is_bearer.then(|| token.trim().to_string())
}

/// Whether a request comes from somebody who is logged in, if that matters.
pub async fn is_authenticated(state: &AppState, headers: &HeaderMap) -> Result<bool, ApiError> {
    if !state.auth_required {
        return Ok(true);
    }
    let (bearer, session) = (bearer_token(headers), session_token(headers));
    if bearer.is_none() && session.is_none() {
        return Ok(false);
    }
    state
        .with_auth(move |auth| {
            if let Some(token) = bearer
                && auth.verify_bearer(&token)?
            {
                return Ok(true);
            }
            session.map_or(Ok(false), |token| auth.verify_session(&token))
        })
        .await
}

pub async fn require_login(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if is_authenticated(&state, request.headers()).await? {
        return Ok(next.run(request).await);
    }
    Err(ApiError::unauthorized("log in or send an API token"))
}

/// Without a login, a web page opened in the browser of this machine could
/// use the API as well. Such requests name another host or origin.
pub async fn require_local(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if !state.auth_required {
        let headers = request.headers();
        let host = header(headers, &HOST).unwrap_or_default();
        let origin = header(headers, &ORIGIN);
        let is_foreign = origin.is_some_and(|origin| {
            origin.split_once("://").map(|(_, authority)| authority) != Some(host)
        });
        if is_foreign || (state.local_only && !is_local(host)) {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "forbidden_origin",
                "without `http.auth_required`, requests have to be made to localhost",
            ));
        }
    }
    Ok(next.run(request).await)
}

fn is_local(host: &str) -> bool {
    if let Ok(address) = host.parse::<std::net::SocketAddr>() {
        return address.ip().is_loopback();
    }
    let name = host.rsplit_once(':').map_or(host, |(name, port)| {
        if port.bytes().all(|byte| byte.is_ascii_digit()) {
            name
        } else {
            host
        }
    });
    let name = name.trim_start_matches('[').trim_end_matches(']');
    let address = name.parse::<std::net::IpAddr>();
    name.eq_ignore_ascii_case("localhost") || address.is_ok_and(|address| address.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::is_local;

    #[test]
    fn local_hosts_are_recognized() {
        for host in [
            "localhost",
            "LOCALHOST:80",
            "127.0.0.1",
            "127.0.0.1:1",
            "[::1]:1",
            "[::1]",
        ] {
            assert!(is_local(host), "{host}");
        }
        for host in [
            "",
            "example.com",
            "example.com:80",
            "10.0.0.1:80",
            "localhost.evil.com",
        ] {
            assert!(!is_local(host), "{host}");
        }
    }
}
