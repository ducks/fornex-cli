//! Transport foundation. Add typed operations only after documenting evidence.
use reqwest::{Url, header};
use secrecy::{ExposeSecret, SecretString};
use serde::de::DeserializeOwned;
use std::time::Duration;

// Replace only after verifying the service's production origin.
pub const API_ORIGIN: &str = "https://api.example.invalid";
const MAX_BODY: usize = 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("network or TLS request failed; details suppressed")]
    Network,
    #[error("provider returned HTTP {0}; response body suppressed")]
    Http(u16),
    #[error("provider rate limited the request; no retry performed")]
    RateLimited,
    #[error("response exceeds size limit")]
    TooLarge,
    #[error("unexpected response schema; details suppressed")]
    Schema,
    #[error("invalid request path or credential")]
    Input,
}

// Deliberately no Debug: the client can contain authorization credentials.
pub struct Client {
    http: reqwest::Client,
    origin: Url,
}
impl Client {
    pub fn new() -> Result<Self, Error> {
        Self::build(API_ORIGIN)
    }
    fn build(origin: &str) -> Result<Self, Error> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("fornex-cli/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| Error::Network)?;
        Ok(Self {
            http,
            origin: Url::parse(origin).map_err(|_| Error::Input)?,
        })
    }
    /// Internal transport, not a public arbitrary-URL fetch API.
    /// Bearer auth is an example transport option, not a verified login protocol.
    /// Service modules should add typed methods and adapt auth to actual evidence.
    #[allow(dead_code)]
    pub(crate) async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        token: Option<&SecretString>,
    ) -> Result<T, Error> {
        if !path.starts_with('/') || path.starts_with("//") || path.contains(['\\', '#']) {
            return Err(Error::Input);
        }
        let url = self.origin.join(path).map_err(|_| Error::Input)?;
        if url.origin() != self.origin.origin() {
            return Err(Error::Input);
        }
        let mut request = self.http.get(url);
        if let Some(token) = token {
            let mut value =
                header::HeaderValue::from_str(&format!("Bearer {}", token.expose_secret()))
                    .map_err(|_| Error::Input)?;
            value.set_sensitive(true);
            request = request.header(header::AUTHORIZATION, value);
        }
        let mut response = request.send().await.map_err(|_| Error::Network)?;
        let status = response.status();
        if status.as_u16() == 429 {
            return Err(Error::RateLimited);
        }
        if !status.is_success() {
            return Err(Error::Http(status.as_u16()));
        }
        if response
            .content_length()
            .is_some_and(|n| n > MAX_BODY as u64)
        {
            return Err(Error::TooLarge);
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| Error::Network)? {
            if chunk.len() > MAX_BODY - body.len() {
                return Err(Error::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&body).map_err(|_| Error::Schema)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path},
    };
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Account {
        name: String,
    }
    #[tokio::test]
    async fn typed_output_omits_secrets_and_http_errors_are_redacted() {
        let server = MockServer::start().await;
        let client = Client::build(&server.uri()).unwrap();
        Mock::given(method("GET"))
            .and(path("/fixture"))
            .and(header("authorization", "Bearer synthetic-secret"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"name":"fixture","token":"do-not-export"})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let data: Account = client
            .get_json("/fixture", Some(&SecretString::from("synthetic-secret")))
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_string(&data).unwrap(),
            r#"{"name":"fixture"}"#
        );
        for status in [401, 403, 429, 500] {
            server.reset().await;
            Mock::given(method("GET"))
                .respond_with(
                    ResponseTemplate::new(status).set_body_string("private provider details"),
                )
                .expect(1)
                .mount(&server)
                .await;
            let error = client
                .get_json::<Account>("/fixture", None)
                .await
                .err()
                .unwrap();
            assert!(!error.to_string().contains("private"));
            if status == 429 {
                assert!(matches!(error, Error::RateLimited));
            }
        }
    }
    #[tokio::test]
    async fn refuses_redirects_bad_json_large_bodies_and_foreign_urls() {
        let server = MockServer::start().await;
        let client = Client::build(&server.uri()).unwrap();
        Mock::given(method("GET"))
            .respond_with(
                ResponseTemplate::new(302)
                    .insert_header("Location", "https://example.invalid/private"),
            )
            .expect(1)
            .mount(&server)
            .await;
        assert!(matches!(
            client.get_json::<Account>("/fixture", None).await,
            Err(Error::Http(302))
        ));
        for path in ["//example.org/", "https://example.org/", "/\\example.org/"] {
            assert!(matches!(
                client.get_json::<Account>(path, None).await,
                Err(Error::Input)
            ));
        }
        server.reset().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_string("private invalid json"))
            .mount(&server)
            .await;
        assert!(matches!(
            client.get_json::<Account>("/fixture", None).await,
            Err(Error::Schema)
        ));
        server.reset().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![b'x'; MAX_BODY + 1]))
            .mount(&server)
            .await;
        assert!(matches!(
            client.get_json::<Account>("/fixture", None).await,
            Err(Error::TooLarge)
        ));
    }
}
