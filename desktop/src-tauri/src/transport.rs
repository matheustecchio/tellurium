use reqwest::{header, Client, Method};
use serde::Serialize;
use std::{collections::HashSet, time::Duration};
use tokio::sync::Mutex;
use url::Url;

const ERROR: &str = "Native request rejected or unavailable";
const MAX_BODY: usize = 64 * 1024;
const MAX_RESPONSE: usize = 4 * 1024 * 1024;
pub struct Transport {
    client: Client,
    origin: Url,
    cookie: Option<String>,
    links: HashSet<String>,
}
#[derive(Serialize)]
pub struct Response {
    pub status: u16,
    pub body: String,
}
fn client_builder() -> reqwest::ClientBuilder {
    Client::builder()
        .no_proxy()
        .min_tls_version(reqwest::tls::Version::TLS_1_2)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
}

impl Transport {
    pub fn new(origin: &str) -> Result<Self, &'static str> {
        let origin = Url::parse(origin).map_err(|_| ERROR)?;
        let local = origin.scheme() == "http"
            && origin.host_str() == Some("127.0.0.1")
            && origin.port().is_some_and(|p| p > 0);
        if !(local || origin.scheme() == "https")
            || origin.host_str().is_none()
            || !origin.username().is_empty()
            || origin.password().is_some()
            || origin.path() != "/"
            || origin.query().is_some()
            || origin.fragment().is_some()
        {
            return Err(ERROR);
        }
        let client = client_builder().build().map_err(|_| ERROR)?;
        Ok(Self {
            client,
            origin,
            cookie: None,
            links: HashSet::new(),
        })
    }
    pub async fn request(
        &mut self,
        method: &str,
        path: &str,
        body: Option<String>,
    ) -> Result<Response, &'static str> {
        validate(method, path, body.as_deref())?;
        let url = self.origin.join(path).map_err(|_| ERROR)?;
        if url.origin() != self.origin.origin() {
            return Err(ERROR);
        }
        let mut request = self
            .client
            .request(
                Method::from_bytes(method.as_bytes()).map_err(|_| ERROR)?,
                url,
            )
            .header(header::ACCEPT, "application/json");
        if let Some(cookie) = &self.cookie {
            request = request.header(header::COOKIE, format!("tellurium_session={cookie}"));
        }
        if method != "GET" {
            request = request.header("X-Tellurium-Client", "1");
        }
        if let Some(body) = body {
            request = request
                .header(header::CONTENT_TYPE, "application/json")
                .body(body);
        }
        let mut response = request.send().await.map_err(|_| ERROR)?;
        let status = response.status().as_u16();
        if response.status().is_redirection() {
            return Err(ERROR);
        }
        let mut next_cookie = None;
        for value in response.headers().get_all(header::SET_COOKIE) {
            let value = value.to_str().map_err(|_| ERROR)?;
            if let Some(value) = value
                .split(';')
                .next()
                .and_then(|v| v.strip_prefix("tellurium_session="))
            {
                if value.len() > 4096
                    || !value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                {
                    return Err(ERROR);
                }
                next_cookie = Some(if value.is_empty() {
                    None
                } else {
                    Some(value.to_owned())
                });
            }
        }
        if response
            .content_length()
            .is_some_and(|n| n > MAX_RESPONSE as u64)
        {
            return Err(ERROR);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| ERROR)? {
            if bytes.len() + chunk.len() > MAX_RESPONSE {
                return Err(ERROR);
            }
            bytes.extend_from_slice(&chunk);
        }
        let body = String::from_utf8(bytes).map_err(|_| ERROR)?;
        if !body.is_empty() {
            let value: serde_json::Value = serde_json::from_str(&body).map_err(|_| ERROR)?;
            if (200..300).contains(&status) && method == "GET" {
                self.update_links(path, &value);
            }
        }
        if let Some(cookie) = next_cookie {
            if self.cookie != cookie {
                self.links.clear();
            }
            self.cookie = cookie;
        }
        if (path == "/api/v1/auth/logout"
            || path == "/api/v1/auth/reset"
            || (path == "/api/v1/account" && method == "DELETE"))
            && (200..300).contains(&status)
        {
            self.cookie = None;
            self.links.clear();
        }
        Ok(Response { status, body })
    }
    fn update_links(&mut self, path: &str, value: &serde_json::Value) {
        // A new page replaces the previous set. Expanding one citation must
        // keep the other citations on the same page usable.
        if path.starts_with("/api/v1/stories/") || path == "/api/v1/sources" {
            self.links.clear();
        }
        if path.starts_with("/api/v1/stories/") || path.starts_with("/api/v1/evidence/") {
            collect_links(value, &mut self.links);
        } else if path == "/api/v1/sources" {
            collect_source_links(value, &mut self.links);
        }
    }
    pub fn external(&self, url: &str) -> Result<(), &'static str> {
        if !safe_external(url) || !self.links.contains(url) {
            return Err(ERROR);
        }
        Ok(())
    }
}
fn safe_external(value: &str) -> bool {
    value.len() <= 4096
        && Url::parse(value).is_ok_and(|u| {
            u.scheme() == "https"
                && u.host_str().is_some()
                && u.username().is_empty()
                && u.password().is_none()
                && u.port_or_known_default() == Some(443)
        })
}
fn collect_source_links(value: &serde_json::Value, links: &mut HashSet<String>) {
    if let Some(sources) = value.get("sources").and_then(|v| v.as_array()) {
        for source in sources {
            if source.get("review_status").and_then(|v| v.as_str()) != Some("approved") {
                continue;
            }
            for key in ["terms_url", "license_url"] {
                if let Some(url) = source.get(key).and_then(|v| v.as_str()) {
                    if safe_external(url) && links.len() < 2048 {
                        links.insert(url.to_owned());
                    }
                }
            }
        }
    }
}
fn collect_links(value: &serde_json::Value, links: &mut HashSet<String>) {
    for key in ["url", "license_url"] {
        if let Some(url) = value.get(key).and_then(|v| v.as_str()) {
            if safe_external(url) && links.len() < 2048 {
                links.insert(url.to_owned());
            }
        }
    }
    if let Some(sources) = value.get("sources").and_then(|v| v.as_array()) {
        for source in sources {
            collect_links(source, links);
        }
    }
}
fn valid_query(parts: &[&str], query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let feed = matches!(parts, ["stories"]);
    if !feed
        && !matches!(
            parts,
            ["topics"] | ["stories" | "evidence", _] | ["stories", _, "analysis"]
        )
    {
        return false;
    }
    let mut keys = HashSet::new();
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if !keys.insert(key.clone()) || value.chars().any(char::is_control) {
            return false;
        }
        let valid = match key.as_ref() {
            "lang" => matches!(value.as_ref(), "en" | "pt-BR"),
            "q" if feed => value.chars().count() <= 120,
            "topic" if feed => true,
            "view" if feed => matches!(
                value.as_ref(),
                "home" | "latest" | "following" | "updates" | "bookmarks" | "history"
            ),
            "limit" if feed => value.parse::<u16>().is_ok_and(|n| (1..=100).contains(&n)),
            "offset" if feed => value.parse::<u16>().is_ok_and(|n| n <= 10_000),
            _ => false,
        };
        if !valid {
            return false;
        }
    }
    !keys.is_empty()
}

fn validate(method: &str, path: &str, body: Option<&str>) -> Result<(), &'static str> {
    if path.len() > 4096
        || path
            .bytes()
            .any(|b| b.is_ascii_control() || b == b'\\' || b == b'#')
    {
        return Err(ERROR);
    }
    let (resource, query) = path.split_once('?').unwrap_or((path, ""));
    if query.contains('?') || resource.contains('%') {
        return Err(ERROR);
    }
    let parts: Vec<_> = resource
        .strip_prefix("/api/v1/")
        .ok_or(ERROR)?
        .split('/')
        .collect();
    if parts.iter().any(|p| {
        p.is_empty()
            || !p
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    }) {
        return Err(ERROR);
    }
    let allowed = matches!(
        (method, parts.as_slice()),
        (
            "GET",
            ["health" | "stories" | "session" | "topics" | "sources" | "provider"]
        ) | ("GET", ["stories" | "evidence", _])
            | ("GET", ["auth", "options"])
            | ("GET", ["account", "sessions"])
            | (
                "POST",
                [
                    "auth",
                    "register" | "login" | "logout" | "verify" | "recover" | "reset"
                ]
            )
            | ("POST", ["account", "password" | "export"])
            | ("POST", ["account", "sessions", "revoke-others"])
            | ("POST", ["stories", _, "analysis"])
            | ("PUT", ["account" | "provider"])
            | ("PUT", ["stories", _, "read" | "bookmark"])
            | ("PUT", ["topics", _, "follow"])
            | ("PUT", ["sources", _])
            | ("DELETE", ["provider" | "account"])
    );
    if !allowed || !valid_query(&parts, query) || (method == "GET" && body.is_some()) {
        return Err(ERROR);
    }
    if let Some(body) = body {
        if body.len() > MAX_BODY || serde_json::from_str::<serde_json::Value>(body).is_err() {
            return Err(ERROR);
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn api_request(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, Mutex<Transport>>,
    method: String,
    path: String,
    body: Option<String>,
) -> Result<Response, &'static str> {
    if window.label() != "main" {
        return Err(ERROR);
    }
    state.lock().await.request(&method, &path, body).await
}
#[tauri::command]
pub async fn open_external(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, Mutex<Transport>>,
    url: String,
) -> Result<(), &'static str> {
    if window.label() != "main" {
        return Err(ERROR);
    }
    state.lock().await.external(&url)?;
    open::that_detached(url).map_err(|_| ERROR)
}
#[cfg(test)]
mod tests;
