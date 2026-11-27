//! Typed Fornex public API client. See docs/api.md for verification limits.
use reqwest::{Url, header};
use secrecy::{ExposeSecret, SecretString};
use serde::de::DeserializeOwned;
use std::time::Duration;

pub const API_ORIGIN: &str = "https://fornex.com";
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
    async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        token: Option<&SecretString>,
    ) -> Result<T, Error> {
        self.request(reqwest::Method::GET, path, token, None).await
    }
    async fn request<T: DeserializeOwned>(
        &self,
        method: reqwest::Method,
        path: &str,
        token: Option<&SecretString>,
        body: Option<&serde_json::Value>,
    ) -> Result<T, Error> {
        if !path.starts_with('/') || path.starts_with("//") || path.contains(['\\', '#']) {
            return Err(Error::Input);
        }
        let url = self.origin.join(path).map_err(|_| Error::Input)?;
        if url.origin() != self.origin.origin() {
            return Err(Error::Input);
        }
        let mut request = self
            .http
            .request(method, url)
            .header(header::ACCEPT, "application/json");
        if let Some(body) = body {
            request = request.json(body);
        }
        if let Some(token) = token {
            if token.expose_secret().is_empty() {
                return Err(Error::Input);
            }
            let mut value =
                header::HeaderValue::from_str(&format!("Api-Key {}", token.expose_secret()))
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

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Account {
    pub name: String,
    pub email: Option<String>,
}
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Balance {
    pub balance: f64,
    pub currency: String,
}
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Plan {
    pub id: u64,
    pub name: String,
    pub cpu_count: u32,
    pub ram: String,
    pub disk: String,
    pub bandwidth: String,
    pub price: f64,
}
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Location {
    pub value: String,
    pub label: String,
    pub location_os_types: Vec<String>,
    pub disabled_by_slots: Option<bool>,
    pub disabled_by_cpu_freq: Option<bool>,
    pub disabled_by_os: Option<bool>,
    pub disabled_by_cpu_type: Option<bool>,
}
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Template {
    pub id: u64,
    pub name: String,
    pub os: String,
    pub panel: Option<String>,
    pub arch: Option<String>,
    pub min_storage_space: Option<u64>,
    pub min_ram_volume: Option<u64>,
    pub min_cpu_cores: Option<u64>,
}
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct SshKey {
    pub id: u64,
    pub title: String,
    pub key: String,
}
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Status {
    pub status: String,
}
/// Power operations use fixed provider paths; reboot maps to restart.
#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerAction {
    Start,
    Stop,
    Reboot,
}
impl PowerAction {
    pub fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Reboot => "reboot",
        }
    }
    fn endpoint(self) -> &'static str {
        match self {
            Self::Reboot => "restart",
            _ => self.name(),
        }
    }
}
/// Selected fields only: omit free-form notes and user identifiers.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct PowerJob {
    pub pk: u64,
    pub time: String,
    pub completed: bool,
    pub job_state: String,
    pub job_action: String,
}
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Order {
    pub id: String,
    pub name: String,
    pub tariff: String,
    pub status: String,
    pub hostname: Option<String>,
    pub ipaddress_set: Option<Vec<String>>,
    pub cost_month: f64,
}
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Orders {
    pub count: u64,
    #[serde(skip_serializing)]
    pub next: Option<String>,
    pub results: Vec<Order>,
}
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Created {
    pub order_id: String,
}
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Ticket {
    pub id: String,
    pub status: String,
}
#[derive(Debug, Clone, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRequest {
    pub name: String,
    pub tariff: u64,
    pub template: u64,
    pub location: String,
    pub term: u32,
    pub ssh_keys: Vec<u64>,
}
impl CreateRequest {
    pub fn validate(&self) -> Result<(), Error> {
        if self.name.is_empty()
            || self.name.chars().count() > 25
            || self.name.chars().any(char::is_control)
            || self.tariff == 0
            || self.template == 0
            || ![1, 3, 6, 12].contains(&self.term)
            || self.location.len() != 2
            || !self.location.bytes().all(|c| c.is_ascii_uppercase())
            || self.ssh_keys.is_empty()
            || self.ssh_keys.contains(&0)
        {
            return Err(Error::Input);
        }
        Ok(())
    }
}
pub fn validate_order_id(id: &str) -> Result<(), Error> {
    if let Some((prefix, number)) = id.split_once('-')
        && prefix.len() == 2
        && !number.is_empty()
        && number.len() <= 20
        && prefix
            .bytes()
            .chain(number.bytes())
            .all(|c| c.is_ascii_digit())
    {
        return Ok(());
    }
    Err(Error::Input)
}
pub const PERMISSION_SUBJECT: &str = "Enable VPS creation through the public API";
pub const PERMISSION_MESSAGE: &str = "Hello Fornex support, please enable VPS creation through POST /api/orders/vps/ for this account. We want to provision a VPS using your public API and understand that orders are paid from the account balance. Please confirm when access is enabled and let us know any requirements. This ticket requests API access only; please do not create or purchase a server on our behalf. Thank you.";
impl Client {
    pub async fn account(&self, key: &SecretString) -> Result<Account, Error> {
        self.get_json("/api/account/info", Some(key)).await
    }
    pub async fn balance(&self, key: &SecretString) -> Result<Balance, Error> {
        self.get_json("/api/account/balance", Some(key)).await
    }
    pub async fn plans(&self, key: &SecretString) -> Result<Vec<Plan>, Error> {
        self.get_json("/api/plans/vps", Some(key)).await
    }
    pub async fn locations(&self, key: &SecretString) -> Result<Vec<Location>, Error> {
        self.get_json("/api/orders/vps/locations/", Some(key)).await
    }
    pub async fn templates(&self, key: &SecretString) -> Result<Vec<Template>, Error> {
        self.get_json("/api/orders/vps/templates/", Some(key)).await
    }
    pub async fn ssh_keys(&self, key: &SecretString) -> Result<Vec<SshKey>, Error> {
        self.get_json("/api/ssh_keys/", Some(key)).await
    }
    pub async fn orders(&self, key: &SecretString, page: u32) -> Result<Orders, Error> {
        if page == 0 {
            return Err(Error::Input);
        }
        self.get_json(
            &format!("/api/orders/?page={page}&page_size=100"),
            Some(key),
        )
        .await
    }
    pub async fn order(&self, key: &SecretString, id: &str) -> Result<Order, Error> {
        validate_order_id(id)?;
        self.get_json(&format!("/api/orders/{id}/"), Some(key))
            .await
    }
    pub async fn status(&self, key: &SecretString, id: &str) -> Result<Status, Error> {
        validate_order_id(id)?;
        self.get_json(&format!("/api/vps/{id}/status/"), Some(key))
            .await
    }
    /// Caller must inspect the target, confirm the effect, and journal before submission.
    /// Acceptance does not imply completion. Never automatically retry.
    pub async fn power(
        &self,
        key: &SecretString,
        id: &str,
        action: PowerAction,
    ) -> Result<PowerJob, Error> {
        validate_order_id(id)?;
        self.request(
            reqwest::Method::POST,
            &format!("/api/vps/{id}/{}/", action.endpoint()),
            Some(key),
            None,
        )
        .await
    }
    /// Charges the account. The caller must review price, confirm, and journal first.
    /// No retries; any error after submission requires reconciliation.
    pub async fn create(
        &self,
        key: &SecretString,
        request: &CreateRequest,
    ) -> Result<Created, Error> {
        request.validate()?;
        self.request(
            reqwest::Method::POST,
            "/api/orders/vps/",
            Some(key),
            Some(&serde_json::to_value(request).map_err(|_| Error::Input)?),
        )
        .await
    }
    /// Sends a support ticket. The caller must preview, confirm, and journal first.
    pub async fn request_permission(&self, key: &SecretString) -> Result<Ticket, Error> {
        self.request(
            reqwest::Method::POST,
            "/api/tickets/ticket/",
            Some(key),
            Some(
                &serde_json::json!({"subject": PERMISSION_SUBJECT, "message": PERMISSION_MESSAGE}),
            ),
        )
        .await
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
            .and(header("authorization", "Api-Key synthetic-secret"))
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

#[cfg(test)]
mod provider_tests {
    use super::*;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_json, header, method, path, query_param},
    };
    fn key() -> SecretString {
        SecretString::from("synthetic-key")
    }
    fn request() -> CreateRequest {
        CreateRequest {
            name: "beanledger-test".into(),
            tariff: 1,
            template: 2,
            location: "DE".into(),
            term: 1,
            ssh_keys: vec![3],
        }
    }
    #[tokio::test]
    async fn reads_use_documented_paths_and_strip_unlisted_fields() {
        let server = MockServer::start().await;
        let client = Client::build(&server.uri()).unwrap();
        let fixtures = [
            (
                "/api/account/info",
                serde_json::json!({"name":"Fixture","email":"test@example.invalid","token":"hidden"}),
            ),
            (
                "/api/account/balance",
                serde_json::json!({"balance":18.5,"currency":"EUR"}),
            ),
            (
                "/api/plans/vps",
                serde_json::json!([{"id":1,"name":"Test","cpu_count":2,"ram":"4 GB","disk":"40 GB","bandwidth":"300 Mbps","price":18,"disk_class":null}]),
            ),
            (
                "/api/orders/vps/locations/",
                serde_json::json!([{"value":"DE","label":"Germany","location_os_types":["linux"]}]),
            ),
            (
                "/api/orders/vps/templates/",
                serde_json::json!([{"id":2,"name":"Test OS","os":"Linux","panel":null,"arch":"x86-64"}]),
            ),
            (
                "/api/ssh_keys/",
                serde_json::json!([{"id":3,"title":"Test","key":"ssh-ed25519 synthetic"}]),
            ),
            ("/api/vps/34-1/status/", serde_json::json!({"status":"on"})),
            (
                "/api/orders/34-1/",
                serde_json::json!({"id":"34-1","name":"Test","tariff":"Test","status":"active","hostname":null,"ipaddress_set":null,"cost_month":18,"password":"hidden"}),
            ),
        ];
        for (url, body) in fixtures {
            Mock::given(method("GET"))
                .and(path(url))
                .and(header("authorization", "Api-Key synthetic-key"))
                .respond_with(ResponseTemplate::new(200).set_body_json(body))
                .expect(1)
                .mount(&server)
                .await;
        }
        assert!(
            !serde_json::to_string(&client.account(&key()).await.unwrap())
                .unwrap()
                .contains("hidden")
        );
        assert_eq!(client.balance(&key()).await.unwrap().currency, "EUR");
        assert_eq!(client.plans(&key()).await.unwrap()[0].cpu_count, 2);
        assert_eq!(
            client.locations(&key()).await.unwrap()[0].disabled_by_slots,
            None
        );
        assert_eq!(client.templates(&key()).await.unwrap()[0].panel, None);
        assert_eq!(client.ssh_keys(&key()).await.unwrap()[0].id, 3);
        assert_eq!(client.status(&key(), "34-1").await.unwrap().status, "on");
        assert!(
            !serde_json::to_string(&client.order(&key(), "34-1").await.unwrap())
                .unwrap()
                .contains("password")
        );
    }
    #[tokio::test]
    async fn pagination_never_follows_or_exports_provider_urls() {
        let server = MockServer::start().await;
        let client = Client::build(&server.uri()).unwrap();
        Mock::given(method("GET")).and(path("/api/orders/")).and(query_param("page","2")).and(query_param("page_size","100")).respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"count":101,"next":"https://foreign.invalid/?token=hidden","results":[]}))).expect(1).mount(&server).await;
        let data = client.orders(&key(), 2).await.unwrap();
        assert!(data.next.is_some());
        assert!(!serde_json::to_string(&data).unwrap().contains("hidden"));
    }
    #[tokio::test]
    async fn purchase_and_ticket_bodies_match_documentation() {
        let server = MockServer::start().await;
        let client = Client::build(&server.uri()).unwrap();
        Mock::given(method("POST"))
            .and(path("/api/orders/vps/"))
            .and(header("authorization", "Api-Key synthetic-key"))
            .and(body_json(serde_json::to_value(request()).unwrap()))
            .respond_with(
                ResponseTemplate::new(201)
                    .set_body_json(serde_json::json!({"order_id":"34-1","password":"hidden"})),
            )
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(
            serde_json::to_string(&client.create(&key(), &request()).await.unwrap()).unwrap(),
            r#"{"order_id":"34-1"}"#
        );
        Mock::given(method("POST")).and(path("/api/tickets/ticket/")).and(body_json(serde_json::json!({"subject":PERMISSION_SUBJECT,"message":PERMISSION_MESSAGE}))).respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({"id":"synthetic-ticket","status":"new","url":"https://example.invalid/private"}))).expect(1).mount(&server).await;
        let ticket = client.request_permission(&key()).await.unwrap();
        assert_eq!(ticket.id, "synthetic-ticket");
        assert!(!serde_json::to_string(&ticket).unwrap().contains("url"));
    }
    #[tokio::test]
    async fn failed_mutations_are_never_retried() {
        for status in [403, 429, 500, 503] {
            let server = MockServer::start().await;
            let client = Client::build(&server.uri()).unwrap();
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(status).set_body_string("private-secret"))
                .expect(1)
                .mount(&server)
                .await;
            let error = client.create(&key(), &request()).await.unwrap_err();
            assert!(!error.to_string().contains("private-secret"));
        }
    }
    #[tokio::test]
    async fn power_paths_jobs_and_failures() {
        for (action, endpoint) in [
            (PowerAction::Start, "start"),
            (PowerAction::Stop, "stop"),
            (PowerAction::Reboot, "restart"),
        ] {
            let server = MockServer::start().await;
            let client = Client::build(&server.uri()).unwrap();
            Mock::given(method("POST"))
                .and(path(format!("/api/vps/34-1/{endpoint}/")))
                .and(header("authorization", "Api-Key synthetic-key"))
                .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "pk": 7, "time": "2026-11-27T12:00:00Z", "completed": false,
                    "job_state": "ready", "job_action": endpoint, "user": "private", "note": "private"
                }))).expect(1).mount(&server).await;
            let job = client.power(&key(), "34-1", action).await.unwrap();
            assert!(!job.completed);
            assert_eq!(job.job_state, "ready");
            assert!(!serde_json::to_string(&job).unwrap().contains("private"));
            assert!(server.received_requests().await.unwrap()[0].body.is_empty());
            server.verify().await;
            for status in [302, 403, 429, 500, 503] {
                server.reset().await;
                Mock::given(method("POST"))
                    .respond_with(ResponseTemplate::new(status).set_body_string("private"))
                    .expect(1)
                    .mount(&server)
                    .await;
                assert!(
                    !client
                        .power(&key(), "34-1", action)
                        .await
                        .unwrap_err()
                        .to_string()
                        .contains("private")
                );
                server.verify().await;
            }
            server.reset().await;
            for id in ["../bad", "34-1/stop", "34-1?x=y"] {
                assert!(matches!(
                    client.power(&key(), id, action).await,
                    Err(Error::Input)
                ));
            }
            assert!(server.received_requests().await.unwrap().is_empty());
        }
    }
    #[tokio::test]
    async fn invalid_inputs_never_reach_transport() {
        let server = MockServer::start().await;
        let client = Client::build(&server.uri()).unwrap();
        for id in [
            "../foo",
            "34-1?token=bad",
            "34-1/stop",
            "34-",
            "-1",
            "34-1-2",
        ] {
            assert!(matches!(client.status(&key(), id).await, Err(Error::Input)));
        }
        let mut r = request();
        r.term = 2;
        assert!(matches!(client.create(&key(), &r).await, Err(Error::Input)));
        r = request();
        r.ssh_keys.clear();
        assert!(r.validate().is_err());
        assert!(
            client
                .account(&SecretString::from("bad\r\nkey"))
                .await
                .is_err()
        );
        assert!(server.received_requests().await.unwrap().is_empty());
    }
}
