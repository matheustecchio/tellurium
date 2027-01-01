//! Read-only Model Context Protocol endpoint for a reader's own assistant.
//! It serves public stories with permission for external model use. Cookies are ignored, so a request can
//! never see or change an account, a bookmark or a reading position.
use super::Problem;
use crate::{db, dto::StorySummary};
use axum::{
    body::Bytes,
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;

mod render;
#[cfg(test)]
mod tests;

pub(super) const PATH: &str = "/api/v1/mcp";
/// Every request names this version, so no handshake or session is needed.
const VERSION: &str = "2026-07-28";
/// Clients of these versions start with `initialize`. The first is preferred.
const HANDSHAKE_VERSIONS: [&str; 2] = ["2025-11-25", "2025-06-18"];
const SUPPORTED_VERSIONS: [&str; 3] = [VERSION, HANDSHAKE_VERSIONS[0], HANDSHAKE_VERSIONS[1]];
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const TOPICS: [&str; 7] = [
    "transport",
    "climate",
    "science",
    "economy",
    "culture",
    "technology",
    "public-affairs",
];
const INSTRUCTIONS: &str = "Tellurium is a news reader. Readers refer to stories by number, such \
    as #1. Read a story with get_story before discussing it. Separate the reported facts from your \
    own interpretation.";
const PARSE: i32 = -32700;
const INVALID_REQUEST: i32 = -32600;
const UNKNOWN_METHOD: i32 = -32601;
const INVALID_PARAMS: i32 = -32602;
const HEADER_MISMATCH: i32 = -32020;
const UNSUPPORTED_VERSION: i32 = -32022;

#[derive(Debug, PartialEq)]
struct Failure {
    status: StatusCode,
    id: Value,
    code: i32,
    message: &'static str,
    data: Option<Value>,
}
impl Failure {
    fn new(status: StatusCode, id: &Value, code: i32, message: &'static str) -> Self {
        Self {
            status,
            id: id.clone(),
            code,
            message,
            data: None,
        }
    }
    fn rejected(id: &Value, code: i32, message: &'static str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, id, code, message)
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let mut error = json!({"code":self.code,"message":self.message});
        if let Some(data) = self.data {
            error["data"] = data;
        }
        (
            self.status,
            Json(json!({"jsonrpc":"2.0","id":self.id,"error":error})),
        )
            .into_response()
    }
}

#[derive(Debug, PartialEq)]
enum Action {
    Discover,
    Initialize(&'static str),
    Ping,
    Tools,
    Story(StoryInput),
    Stories(StoriesInput),
    /// The tool exists, but the assistant has to correct its arguments.
    Correct(&'static str),
}

#[derive(Debug, PartialEq)]
struct Call {
    id: Value,
    /// The per-request protocol. Its results carry extra required fields.
    current: bool,
    action: Action,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "pt-BR")]
    Portuguese,
}
impl Language {
    fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Portuguese => "pt-BR",
        }
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct StoryInput {
    number: i32,
    #[serde(default)]
    language: Language,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct StoriesInput {
    query: String,
    topic: String,
    language: Language,
}

pub(super) async fn handle(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // Assistants are not web pages. A page on another site must not use the
    // reader's browser to reach a server on their own machine.
    if headers.contains_key(header::ORIGIN) {
        return Problem::new(
            StatusCode::FORBIDDEN,
            "origin_not_allowed",
            "Connect from an assistant, not from a web page",
        )
        .into_response();
    }
    let call = match parse(&headers, &body) {
        Ok(Some(call)) => call,
        Ok(None) => return StatusCode::ACCEPTED.into_response(),
        Err(failure) => return failure.into_response(),
    };
    let mut result = match &call.action {
        Action::Discover => json!({
            "supportedVersions":SUPPORTED_VERSIONS,"capabilities":{"tools":{}},
            "instructions":INSTRUCTIONS,"ttlMs":3_600_000,"cacheScope":"public",
        }),
        Action::Initialize(version) => json!({
            "protocolVersion":version,"capabilities":{"tools":{}},
            "serverInfo":server(),"instructions":INSTRUCTIONS,
        }),
        Action::Ping => json!({}),
        Action::Tools if call.current => {
            json!({"tools":tools(),"ttlMs":3_600_000,"cacheScope":"public"})
        }
        Action::Tools => json!({"tools":tools()}),
        Action::Story(input) => content(read_story(&pool, input).await),
        Action::Stories(input) => content(list_stories(&pool, input).await),
        Action::Correct(message) => content(Err((*message).into())),
    };
    if call.current {
        result["resultType"] = "complete".into();
        result["_meta"] = json!({"io.modelcontextprotocol/serverInfo":server()});
    }
    Json(json!({"jsonrpc":"2.0","id":call.id,"result":result})).into_response()
}

fn server() -> Value {
    json!({"name":"tellurium","title":"Tellurium","version":env!("CARGO_PKG_VERSION")})
}

fn tools() -> Value {
    let language = json!({
        "type":"string","enum":["en","pt-BR"],
        "description":"Language of the story text. Use the reader's language. The default is en.",
    });
    let read_only = json!({
        "readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false,
    });
    json!([
        {
            "name":"get_story","title":"Read a Tellurium story","annotations":read_only,
            "description":"Read one Tellurium news story by its number, for example 1 when the reader says \"#1\". Returns the reported facts, figures, unknowns, timeline and sources.",
            "inputSchema":{
                "type":"object","additionalProperties":false,"required":["number"],
                "properties":{"number":{"type":"integer","minimum":1},"language":language},
            },
        },
        {
            "name":"list_stories","title":"List Tellurium stories","annotations":read_only,
            "description":"List recent Tellurium stories with their numbers. Use it to find a story when the reader does not give a number.",
            "inputSchema":{
                "type":"object","additionalProperties":false,
                "properties":{
                    "query":{"type":"string","maxLength":120,"description":"Words to find in titles and summaries."},
                    "topic":{"type":"string","enum":TOPICS},
                    "language":language,
                },
            },
        },
    ])
}

/// Read one JSON-RPC message. A notification needs no answer and returns None.
fn parse(headers: &HeaderMap, body: &[u8]) -> Result<Option<Call>, Failure> {
    let message: Value = serde_json::from_slice(body)
        .map_err(|_| Failure::rejected(&Value::Null, PARSE, "Parse error"))?;
    let id = message.get("id").cloned();
    let method = message.get("method").and_then(Value::as_str);
    let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
    let (Some("2.0"), Some(method), true) = (
        message.get("jsonrpc").and_then(Value::as_str),
        method,
        params.is_object()
            && id
                .as_ref()
                .is_none_or(|id| id.is_string() || id.is_i64() || id.is_u64()),
    ) else {
        return Err(Failure::rejected(
            &Value::Null,
            INVALID_REQUEST,
            "Invalid request",
        ));
    };
    let Some(id) = id else {
        return Ok(None);
    };
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let version = header("mcp-protocol-version");
    let named = params.pointer("/_meta").and_then(|m| m.get(META_VERSION));
    let current = named.is_some() || version == Some(VERSION);
    if current {
        check_current(&id, method, &params, header)?;
    } else if method != "initialize" {
        match version {
            None => {
                return Err(Failure::rejected(
                    &id,
                    HEADER_MISMATCH,
                    "Missing protocol version header",
                ));
            }
            Some(version) if !HANDSHAKE_VERSIONS.contains(&version) => {
                return Err(unsupported(&id, version.into()));
            }
            Some(_) => {}
        }
    }
    let action = match method {
        "server/discover" if current => Action::Discover,
        "initialize" if !current => {
            let requested = params.get("protocolVersion").and_then(Value::as_str);
            Action::Initialize(
                HANDSHAKE_VERSIONS
                    .into_iter()
                    .find(|version| Some(*version) == requested)
                    .unwrap_or(HANDSHAKE_VERSIONS[0]),
            )
        }
        "ping" if !current => Action::Ping,
        "tools/list" => Action::Tools,
        "tools/call" => tool(&params)
            .ok_or_else(|| Failure::new(StatusCode::OK, &id, INVALID_PARAMS, "Unknown tool"))?,
        _ => {
            let status = if current {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::OK
            };
            return Err(Failure::new(
                status,
                &id,
                UNKNOWN_METHOD,
                "Method not found",
            ));
        }
    };
    Ok(Some(Call {
        id,
        current,
        action,
    }))
}

/// The current version repeats the routing fields in headers. They must agree.
fn check_current<'a>(
    id: &Value,
    method: &str,
    params: &Value,
    header: impl Fn(&str) -> Option<&'a str>,
) -> Result<(), Failure> {
    let meta = |name: &str| params.get("_meta").and_then(|meta| meta.get(name));
    let version = meta(META_VERSION).and_then(Value::as_str);
    if version.is_none() || !meta(META_CAPABILITIES).is_some_and(Value::is_object) {
        return Err(Failure::rejected(
            id,
            INVALID_PARAMS,
            "Missing request metadata",
        ));
    }
    if header("mcp-protocol-version") != version
        || header("mcp-method") != Some(method)
        || (method == "tools/call"
            && header("mcp-name") != params.get("name").and_then(Value::as_str))
    {
        return Err(Failure::rejected(
            id,
            HEADER_MISMATCH,
            "Request headers and body do not match",
        ));
    }
    if version != Some(VERSION) {
        return Err(unsupported(id, version.into()));
    }
    Ok(())
}

fn unsupported(id: &Value, requested: Value) -> Failure {
    Failure {
        data: Some(json!({"supported":SUPPORTED_VERSIONS,"requested":requested})),
        ..Failure::rejected(id, UNSUPPORTED_VERSION, "Unsupported protocol version")
    }
}

fn tool(params: &Value) -> Option<Action> {
    let input = params
        .get("arguments")
        .filter(|value| !value.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    Some(match params.get("name")?.as_str()? {
        "get_story" => match serde_json::from_value::<StoryInput>(input) {
            Ok(input) if input.number >= 1 => Action::Story(input),
            _ => Action::Correct(
                "Give the story number as a positive whole number. The language can be en or pt-BR.",
            ),
        },
        "list_stories" => match serde_json::from_value::<StoriesInput>(input) {
            Ok(input)
                if input.query.chars().count() <= 120
                    && (input.topic.is_empty() || TOPICS.contains(&input.topic.as_str())) =>
            {
                Action::Stories(input)
            }
            _ => Action::Correct(
                "Use a query of up to 120 characters, a listed topic and the language en or pt-BR.",
            ),
        },
        _ => return None,
    })
}

fn content(answer: Result<String, String>) -> Value {
    let failed = answer.is_err();
    let text = answer.unwrap_or_else(|message| message);
    json!({"content":[{"type":"text","text":text}],"isError":failed})
}

fn unavailable(_: sqlx::Error) -> String {
    "Tellurium is temporarily unavailable. Try again later.".into()
}

async fn read_story(pool: &PgPool, input: &StoryInput) -> Result<String, String> {
    let missing = || {
        format!(
            "There is no story #{}. Use list_stories to find the right number.",
            input.number
        )
    };
    let story = db::assistant_story(pool, input.number, input.language.tag())
        .await
        .map_err(unavailable)?
        .ok_or_else(missing)?;
    Ok(render::story(&story))
}

async fn list_stories(pool: &PgPool, input: &StoriesInput) -> Result<String, String> {
    let query = db::FeedQuery {
        lang: input.language.tag().into(),
        q: input.query.clone(),
        topic: input.topic.clone(),
        view: "latest".into(),
        ..Default::default()
    };
    let stories: Vec<StorySummary> = db::assistant_list(pool, &query)
        .await
        .map_err(unavailable)?;
    Ok(render::list(&stories))
}
