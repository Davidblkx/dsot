//! Audio for the player of the web interface.

use axum::http::HeaderMap;

use super::*;

#[allow(dead_code, reason = "shared with the tests of the core")]
#[path = "../../../../../crates/core/tests/common/audio.rs"]
mod audio;

async fn stream(server: &Server, id: &str, range: Option<&str>) -> (u16, HeaderMap, Vec<u8>) {
    let mut request =
        Request::get(format!("/api/v1/files/{id}/stream")).header("host", "localhost");
    if let Some(range) = range {
        request = request.header("range", range);
    }
    let response = server.send(request.body(Body::empty()).unwrap()).await;
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();
    (parts.status.as_u16(), parts.headers, bytes.to_vec())
}

#[tokio::test]
async fn files_are_streamed_whole_or_in_parts() {
    let server = Server::open();
    let content = audio::wav(1);
    audio::write(&server.dir.path().join("music/a.wav"), &content, &[]);
    let (status, _) = server.call("POST", "/storage/scan", json!({})).await;
    assert_eq!(status, 200);
    let files = server.get("/files").await;
    let id = files[0]["id"].as_str().unwrap();

    let (status, headers, body) = stream(&server, id, None).await;
    assert_eq!((status, &body), (200, &content));
    for (name, value) in [
        ("content-type", "audio/wav"),
        ("accept-ranges", "bytes"),
        ("content-length", "1644"),
        ("cache-control", "private, max-age=3600"),
    ] {
        assert_eq!(headers[name], value, "{name}");
    }
    for (range, expected, bytes) in [
        ("bytes=10-19", "bytes 10-19/1644", 10..20),
        ("bytes=1600-", "bytes 1600-1643/1644", 1600..1644),
        ("bytes=-4", "bytes 1640-1643/1644", 1640..1644),
    ] {
        let (status, headers, body) = stream(&server, id, Some(range)).await;
        assert_eq!((status, body.as_slice()), (206, &content[bytes]), "{range}");
        assert_eq!(headers["content-range"], expected);
        assert_eq!(headers["content-length"], body.len().to_string());
        assert_eq!(headers["content-type"], "audio/wav");
    }
    for range in ["bytes=1644-", "bytes=20-10", "bytes=x"] {
        let (status, headers, _) = stream(&server, id, Some(range)).await;
        assert_eq!(status, 416, "{range}");
        assert_eq!(headers["content-range"], "bytes */1644", "{range}");
    }

    let unknown = "0193c8a0-0000-7000-8000-000000000000";
    assert_eq!(stream(&server, unknown, None).await.0, 404);
    std::fs::remove_file(server.dir.path().join("music/a.wav")).unwrap();
    assert_eq!(stream(&server, id, None).await.0, 503);
}
