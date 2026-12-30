//! Signed HTTP requests to one bucket.

use std::time::{Duration, SystemTime};

use n0_future::stream::unfold;
use reqwest::{Body, Method, Response, Url};
use tokio::fs::File;
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

use super::sigv4::{EMPTY_SHA256, Request, SigningKey, authorize, timestamp};
use super::{CONNECT_TIMEOUT, S3Backend, backend_error};
use crate::config::Secret;
use crate::error::{DsotError, Result};
use crate::files::BandwidthLimiter;

const UPLOAD_CHUNK: usize = 64 * 1024;

pub(super) struct Payload {
    pub(super) sha256: String,
    pub(super) size: u64,
    pub(super) body: Body,
}

/// Send a file, not faster than allowed.
pub(super) fn file_body(file: File, limiter: BandwidthLimiter) -> Body {
    let chunks = unfold((file, limiter), |(mut file, limiter)| async {
        let mut chunk = vec![0; UPLOAD_CHUNK];
        let result = match file.read(&mut chunk).await {
            Ok(0) => return None,
            Ok(read) => {
                chunk.truncate(read);
                limiter.acquire(read as u64).await;
                Ok(chunk)
            }
            Err(error) => Err(error),
        };
        Some((result, (file, limiter)))
    });
    Body::wrap_stream(chunks)
}

impl S3Backend {
    /// Address of an object, or of the bucket if `key` is empty.
    pub(super) fn url(&self, key: &str) -> Result<Url> {
        let config = &self.config;
        let base = match &config.endpoint {
            Some(endpoint) => endpoint.clone(),
            None => format!("https://s3.{}.amazonaws.com", config.region),
        };
        let invalid = |reason: &str| {
            let hint = "check `endpoint` and `bucket`, or set `path_style = true`";
            self.error(format!("{reason}; {hint}"))
        };
        let mut url = Url::parse(&base).map_err(|_| invalid("invalid endpoint"))?;
        let mut path = url.path().trim_end_matches('/').to_string();
        if config.path_style {
            path = format!("{path}/{}", urlencoding::encode(&config.bucket));
        } else {
            let host = match url.host() {
                Some(url::Host::Domain(domain)) => format!("{}.{domain}", config.bucket),
                _ => return Err(invalid("the bucket cannot be part of this host name")),
            };
            url.set_host(Some(&host))
                .map_err(|_| invalid("the bucket cannot be part of a host name"))?;
        }
        for segment in key.split('/').filter(|segment| !segment.is_empty()) {
            path = format!("{path}/{}", urlencoding::encode(segment));
        }
        url.set_path(&path);
        Ok(url)
    }

    fn signing_key(&self) -> Result<SigningKey<'_>> {
        let config = &self.config;
        match (&config.access_key_id, &config.secret_access_key) {
            (Some(key_id), Some(secret)) => Ok(SigningKey {
                key_id: Secret::expose(key_id),
                secret: Secret::expose(secret),
                region: &config.region,
            }),
            _ => Err(DsotError::StorageUnavailable {
                name: self.name.clone(),
                reason: self.missing_credentials(),
            }),
        }
    }

    fn missing_credentials(&self) -> String {
        let name = self.name.replace('-', "_").to_uppercase();
        format!(
            "credentials are missing; set DSOT_S3_{name}_ACCESS_KEY_ID and \
             DSOT_S3_{name}_SECRET_ACCESS_KEY, or the keys below [storage.s3.{}]",
            self.name
        )
    }

    pub(super) async fn send(
        &self,
        method: Method,
        key: &str,
        payload: Option<Payload>,
        limit: Duration,
    ) -> Result<Response> {
        let signing_key = self.signing_key()?;
        let url = self.url(key)?;
        let host = match (url.host_str(), url.port()) {
            (Some(host), Some(port)) => format!("{host}:{port}"),
            (host, _) => host.unwrap_or_default().to_string(),
        };
        let timestamp = timestamp(SystemTime::now());
        let sha256 = payload.as_ref().map_or(EMPTY_SHA256, |p| &p.sha256);
        let headers = [
            ("host", host.as_str()),
            ("x-amz-content-sha256", sha256),
            ("x-amz-date", &timestamp),
        ];
        let authorization = authorize(
            &signing_key,
            &Request {
                method: method.as_str(),
                path: url.path(),
                headers: &headers,
                payload_sha256: sha256,
                timestamp: &timestamp,
            },
        );
        let mut request = self.client.request(method, url);
        for (name, value) in headers {
            request = request.header(name, value);
        }
        request = request.header("authorization", authorization);
        if let Some(payload) = payload {
            // S3 does not accept chunked uploads.
            request = request
                .header("content-length", payload.size)
                .body(payload.body);
        }
        timeout(limit, request.send())
            .await
            .map_err(|_| self.error("the server does not respond".to_string()))?
            .map_err(|error| self.error(describe(&error)))
    }

    pub(super) async fn expect_success(
        &self,
        operation: &str,
        response: Response,
    ) -> Result<Response> {
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let body = timeout(CONNECT_TIMEOUT, response.text()).await;
        let body = body.ok().and_then(|body| body.ok()).unwrap_or_default();
        // `<Code>AccessDenied</Code>`
        let code = body
            .split_once("<Code>")
            .and_then(|(_, rest)| rest.split_once("</Code>"))
            .map_or(String::new(), |(code, _)| format!(" ({code})"));
        Err(self.error(format!("{operation} failed with {status}{code}")))
    }

    pub(super) fn error(&self, message: String) -> DsotError {
        backend_error(&self.name, message)
    }
}

/// `reqwest` errors hide the interesting part in their sources.
pub(super) fn describe(error: &reqwest::Error) -> String {
    let mut message = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(error) = source {
        message = format!("{message}: {error}");
        source = error.source();
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::S3BackendConfig;

    const HASH: &str = "ab00000000000000000000000000000000000000000000000000000000000000";

    fn url(change: impl FnOnce(&mut S3BackendConfig)) -> Result<String> {
        let mut config = S3BackendConfig::new("music");
        change(&mut config);
        let backend = S3Backend::new("test", config)?;
        Ok(backend.url(&backend.object_key(HASH)?)?.to_string())
    }

    #[test]
    fn urls_follow_the_configured_style() {
        let aws = url(|c| c.region = "eu-west-1".into()).unwrap();
        assert_eq!(
            aws,
            format!("https://music.s3.eu-west-1.amazonaws.com/ab/{HASH}")
        );
        let path_style = url(|c| c.path_style = true).unwrap();
        assert_eq!(
            path_style,
            format!("https://s3.us-east-1.amazonaws.com/music/ab/{HASH}")
        );
        let endpoint = |path_style| {
            url(|c| {
                c.endpoint = Some("http://nas.lan:9000/".into());
                c.path_style = path_style;
                c.prefix = Some("/my audio//".into());
            })
        };
        assert_eq!(
            endpoint(true).unwrap(),
            format!("http://nas.lan:9000/music/my%20audio/ab/{HASH}")
        );
        assert_eq!(
            endpoint(false).unwrap(),
            format!("http://music.nas.lan:9000/my%20audio/ab/{HASH}")
        );
        let error = url(|c| c.endpoint = Some("http://127.0.0.1:9000".into())).unwrap_err();
        assert!(error.to_string().contains("path_style"), "{error}");
    }
}
