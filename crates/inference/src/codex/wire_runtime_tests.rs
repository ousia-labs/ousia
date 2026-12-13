//! Exercise the built-in provider's release identity and Responses Lite transports.
use super::catalog_runtime_tests::{accounts, matches_release, write_fixture_auth, CODEX_VERSION};
use super::*;
use axum::{
    extract::{
        ws::{Message, WebSocketUpgrade},
        Query, State,
    },
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};

const MODELS: [&str; 6] = [
    "gpt-6-sol",
    "gpt-6-luna",
    "gpt-6.1-sol",
    "gpt-6.2-astra",
    "gpt-6.2-sol",
    "gpt-6.3-astra",
];
const LITE_HEADER: &str = "x-openai-internal-codex-responses-lite";
const WS_LITE_METADATA: &str = "ws_request_header_x_openai_internal_codex_responses_lite";

#[derive(Clone, Default)]
struct Fixture {
    catalog: Arc<Mutex<Value>>,
    versions: Arc<Mutex<Vec<String>>>,
    requests: Arc<Mutex<Vec<(String, Value)>>>,
    headers: Arc<Mutex<Vec<(String, String, String, bool)>>>,
    websocket: Arc<std::sync::atomic::AtomicBool>,
    incomplete: Arc<std::sync::atomic::AtomicBool>,
}

async fn models(State(f): State<Fixture>, Query(q): Query<HashMap<String, String>>) -> Json<Value> {
    f.versions
        .lock()
        .unwrap()
        .push(q.get("client_version").cloned().unwrap_or_default());
    Json(f.catalog.lock().unwrap().clone())
}

fn record_headers(f: &Fixture, headers: &HeaderMap, transport: &str) {
    let value = |name: &str| {
        headers
            .get(name)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("")
            .to_string()
    };
    f.headers.lock().unwrap().push((
        transport.into(),
        value("version"),
        value("user-agent"),
        headers.contains_key(LITE_HEADER),
    ));
}

fn response_events(f: &Fixture, transport: &str, body: Value) -> Vec<Value> {
    if transport == "websocket" {
        // Codex signals Lite per WebSocket message, not on the reusable handshake.
        assert_eq!(body["client_metadata"][WS_LITE_METADATA], "true");
    }
    let index = {
        let mut requests = f.requests.lock().unwrap();
        requests.push((transport.into(), body.clone()));
        requests.len()
    };
    let id = format!("wire-response-{index}");
    let mut events = vec![json!({"type":"response.created","response":{"id":id}})];
    if f.incomplete.load(Ordering::SeqCst) && body["generate"] != false {
        events.push(json!({"type":"response.incomplete","response":{
            "id":id,"incomplete_details":{"reason":"max_output_tokens"},
            "error":{"code":"output_limit"},
            "usage":{"input_tokens":10,"output_tokens":5,"total_tokens":15}
        }}));
        return events;
    }
    if body["generate"] != false {
        let text = if body["text"]["format"]["type"] == "json_schema" {
            r#"{"answer":"Synthetic answer"}"#
        } else {
            "Synthetic answer"
        };
        events.push(json!({"type":"response.output_item.done","item":{
            "type":"message","role":"assistant","id":format!("wire-answer-{index}"),
            "content":[{"type":"output_text","text":text}]
        }}));
    }
    events.push(json!({"type":"response.completed","response":{
        "id":id,"usage":{"input_tokens":10,"output_tokens":5,"total_tokens":15}
    }}));
    events
}

async fn respond(
    State(f): State<Fixture>,
    headers: HeaderMap,
    bytes: axum::body::Bytes,
) -> Response {
    record_headers(&f, &headers, "http");
    // Retain the built-in provider's compression; do not turn it off for the fixture.
    assert_eq!(headers.get(header::CONTENT_ENCODING).unwrap(), "zstd");
    let bytes = zstd::stream::decode_all(bytes.as_ref()).unwrap();
    let events = response_events(&f, "http", serde_json::from_slice(&bytes).unwrap());
    let sse = events
        .iter()
        .map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap()))
        .collect::<String>();
    ([(header::CONTENT_TYPE, "text/event-stream")], sse).into_response()
}

async fn websocket(State(f): State<Fixture>, headers: HeaderMap, ws: WebSocketUpgrade) -> Response {
    record_headers(&f, &headers, "websocket");
    if !f.websocket.load(Ordering::SeqCst) {
        // A normal unsupported-WebSocket response must fall back to HTTP.
        return StatusCode::UPGRADE_REQUIRED.into_response();
    }
    ws.on_upgrade(move |mut socket| async move {
        while let Some(Ok(message)) = socket.recv().await {
            match message {
                Message::Text(text) => {
                    let body: Value = serde_json::from_str(text.as_str()).unwrap();
                    assert_eq!(body["type"], "response.create");
                    for event in response_events(&f, "websocket", body) {
                        if socket
                            .send(Message::Text(event.to_string().into()))
                            .await
                            .is_err()
                        {
                            return;
                        }
                    }
                }
                Message::Ping(bytes) => {
                    let _ = socket.send(Message::Pong(bytes)).await;
                }
                Message::Close(_) => return,
                _ => {}
            }
        }
    })
}

pub(super) fn catalog() -> Result<Value> {
    let bundled: Value = serde_json::from_str(include_str!(
        "../../../../codex/codex-rs/models-manager/models.json"
    ))?;
    let models = MODELS
        .iter()
        .enumerate()
        .map(|(priority, id)| {
            let mut model = bundled["models"]
                .as_array()
                .unwrap()
                .iter()
                .find(|m| m["slug"] == *id)
                .unwrap()
                .clone();
            model["slug"] = json!(id);
            model["display_name"] = json!(id);
            assert_eq!(
                model["use_responses_lite"], true,
                "Exercise the release's real capability"
            );
            model["base_instructions"] = json!("Reply to the synthetic writing task.");
            model["model_messages"] = Value::Null;
            model["visibility"] = json!("list");
            model["priority"] = json!(priority);
            model
        })
        .collect::<Vec<_>>();
    Ok(json!({"models":models}))
}

fn turn(output: TurnOutput) -> TurnRequest {
    TurnRequest {
        instructions: "Reply to this synthetic test.".into(),
        messages: vec![TurnMessage::user("Synthetic writing question")],
        max_output_tokens: 100,
        reasoning_effort: ReasoningEffort::Low,
        output,
    }
}

fn conversation(
    thread_id: Option<String>,
    id: &str,
    canonical: Vec<String>,
) -> CodexConversationRequest {
    CodexConversationRequest {
        thread_id,
        retired_thread_id: None,
        instructions: "Discuss a synthetic analysis checkpoint.".into(),
        seed_messages: vec![],
        sync_messages: vec![],
        canonical_user_message_ids: canonical,
        user_message_id: id.into(),
        user_message: format!("Synthetic question {id}"),
        output: TurnOutput::Text,
    }
}

#[test]
#[ignore = "starts a contained app-server and loopback-only built-in OpenAI transport fixture"]
fn builtin_provider_models_lite_websocket_http_fallback_and_restart() -> Result<()> {
    let runtime = crate::async_runtime()?;
    let result = runtime.block_on(runtime.spawn(Box::pin(exercise())))?;
    runtime.shutdown_timeout(Duration::from_secs(5));
    result
}

async fn exercise() -> Result<()> {
    let f = Fixture::default();
    *f.catalog.lock().unwrap() = catalog()?;
    f.websocket.store(true, Ordering::SeqCst);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let root = format!("http://{}", listener.local_addr()?);
    let router = Router::new()
        .route("/v1/models", get(models))
        .route("/v1/responses", post(respond).get(websocket))
        .route("/backend-api/wham/accounts/check", get(accounts))
        .route("/api/codex/accounts/check", get(accounts))
        .with_state(f.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await });
    let home = std::env::temp_dir().join(format!("ousia-wire-{}", Uuid::new_v4()));
    write_fixture_auth(&home, "synthetic-wire-account")?;
    let mut inference = CodexInference::new(home.clone(), None);
    Arc::get_mut(&mut inference.inner).unwrap().test_overrides = vec![
        ("chatgpt_base_url".into(), TomlValue::String(root.clone())),
        (
            "openai_base_url".into(),
            TomlValue::String(format!("{root}/v1")),
        ),
        (
            "features.secret_auth_storage".into(),
            TomlValue::Boolean(false),
        ),
    ];
    let result = timeout(Duration::from_secs(90), async {
        let catalog = inference.refresh_catalog().await;
        assert_eq!(catalog.status, SelectionStatus::Ready, "{:?}", catalog.error);
        assert_eq!(catalog.models.len(), MODELS.len());
        for model in MODELS {
            let option = catalog.models.iter().find(|m| m.model.id == model).unwrap();
            let selection = OpenAiSelection { model: model.into(), reasoning_effort: option.model.default_reasoning_effort.clone() };
            inference.restore_selection(Some(selection.clone()));
            let executor = inference.executor().await?;
            assert_eq!(executor.complete_with_recording(turn(TurnOutput::Text), None, None).await?.text, "Synthetic answer");
            let schema = TurnOutput::JsonSchema { schema: json!({
                "type":"object","properties":{"answer":{"type":"string"}},"required":["answer"],"additionalProperties":false
            }) };
            let answer = executor.complete_with_recording(turn(schema), None, None).await?;
            assert_eq!(serde_json::from_str::<Value>(&answer.text)?["answer"], "Synthetic answer");
            // Disable only the fixture's listener, not Codex's capability: exercise fallback.
            inference.shutdown().await;
            f.websocket.store(false, Ordering::SeqCst);
            let first = executor.complete_conversation(conversation(None, "one", vec![]), None).await?;
            inference.shutdown().await;
            let next = executor.complete_conversation(conversation(Some(first.thread_id.clone()), "two", vec!["one".into()]), None).await?;
            assert_eq!(first.thread_id, next.thread_id);
            assert_eq!(inference.selection(), Some(selection.clone()));
            let requests = f.requests.lock().unwrap().clone();
            let last = &requests.last().unwrap().1;
            assert!(last["input"].to_string().contains("Synthetic question one"));
            assert!(last["input"].to_string().contains("Synthetic answer"));
            assert_eq!(last["model"], selection.model);
            assert_eq!(last["reasoning"]["effort"], selection.reasoning_effort);
            inference.shutdown().await;
            f.websocket.store(true, Ordering::SeqCst);
        }
        for model in MODELS {
            let requests = f.requests.lock().unwrap();
            let requests = requests.iter().filter(|(_, b)| b["model"] == model && b["generate"] != false).collect::<Vec<_>>();
            assert!(requests.iter().any(|(t, _)| t == "websocket"));
            assert!(requests.iter().any(|(t, _)| t == "http"));
            assert!(requests.iter().any(|(_, b)| b["text"]["format"]["type"] == "json_schema"));
            for (_, body) in requests {
                assert_contained_tools(body);
                assert!(body.get("instructions").is_none());
            }
        }
        // Preserve upstream terminal errors without requiring patched diagnostics.
        f.incomplete.store(true, Ordering::SeqCst);
        let errors = Arc::new(Mutex::new(Vec::new()));
        let captured = errors.clone();
        let usage = Arc::new(Mutex::new(Vec::new()));
        let captured_usage = usage.clone();
        let recording: crate::EventRecorder = Arc::new(move |name, body| {
            if name == "error" { captured.lock().unwrap().push(body); }
            else if name == "thread/tokenUsage/updated" { captured_usage.lock().unwrap().push(body); }
        });
        let failure = inference.executor().await?.complete_with_recording(
            turn(TurnOutput::Text), None, Some(recording),
        ).await.unwrap_err();
        assert!(failure.to_string().contains("max_output_tokens"));
        let errors = errors.lock().unwrap();
        assert_eq!(errors.len(), 1, "Incomplete responses must not be retried: {errors:?}");
        assert_eq!(errors[0]["willRetry"], false);
        assert!(errors[0]["error"]["message"].as_str().unwrap().contains("max_output_tokens"));
        assert!(usage.lock().unwrap().iter().any(|u| u["tokenUsage"]["total"]["totalTokens"] == 15), "Upstream usage must survive a terminal incomplete response: {:?}", usage.lock().unwrap());
        assert!(f.versions.lock().unwrap().iter().all(|v| v == CODEX_VERSION));
        let headers = f.headers.lock().unwrap();
        assert!(!headers.is_empty());
        assert!(headers.iter().all(|(transport, version, ua, lite)| {
            matches_release(version, ua) && (transport != "http" || *lite)
        }), "Captured transport, version, user-agent, HTTP Lite flag: {headers:?}");
        Ok::<(), anyhow::Error>(())
    }).await;
    inference.shutdown().await;
    server.abort();
    let _ = server.await;
    std::fs::remove_dir_all(home)?;
    result?
}

// Inspect declarations rather than prose examples in the Code Mode help text.
pub(super) fn assert_contained_tools(body: &Value) {
    fn collect(tools: &Value, names: &mut Vec<String>) {
        for tool in tools.as_array().into_iter().flatten() {
            if let Some(name) = tool["name"].as_str() {
                names.push(name.into());
            }
            collect(&tool["tools"], names);
            if let Some(description) = tool["description"].as_str() {
                for line in description.lines() {
                    if let Some(declaration) = line.strip_prefix("declare const tools: { ") {
                        names.push(declaration.split('(').next().unwrap().into());
                    }
                }
            }
        }
    }
    let mut names = Vec::new();
    collect(&body["tools"], &mut names);
    for item in body["input"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["type"] == "additional_tools")
    {
        collect(&item["tools"], &mut names);
    }
    for forbidden in [
        "web_search",
        "web__run",
        "exec_command",
        "shell_command",
        "computer_use",
        "browser_use",
    ] {
        assert!(
            !names.iter().any(|name| name == forbidden),
            "Unexpected {forbidden}: {names:?}"
        );
    }
}
