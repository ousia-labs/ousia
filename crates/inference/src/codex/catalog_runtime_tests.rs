use super::*;
use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};

pub(super) const CODEX_VERSION: &str = "0.177.4";

pub(super) fn matches_release(version: &str, user_agent: &str) -> bool {
    version == CODEX_VERSION && user_agent.contains(&format!("ousia/{CODEX_VERSION} "))
}

#[derive(Clone)]
struct Fixture {
    catalog: Arc<Mutex<Value>>,
    versions: Arc<Mutex<Vec<String>>>,
    inference_headers: Arc<Mutex<Vec<(String, String)>>>,
    turns: Arc<Mutex<Vec<Value>>>,
    fail: Arc<std::sync::atomic::AtomicBool>,
}

async fn models(
    State(fixture): State<Fixture>,
    Query(query): Query<HashMap<String, String>>,
) -> axum::response::Response {
    fixture
        .versions
        .lock()
        .unwrap()
        .push(query.get("client_version").cloned().unwrap_or_default());
    if fixture.fail.load(Ordering::SeqCst) {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    Json(fixture.catalog.lock().unwrap().clone()).into_response()
}

async fn respond(
    State(fixture): State<Fixture>,
    headers: axum::http::HeaderMap,
    bytes: axum::body::Bytes,
) -> axum::response::Response {
    let bytes = if headers
        .get(header::CONTENT_ENCODING)
        .is_some_and(|h| h == "zstd")
    {
        zstd::stream::decode_all(bytes.as_ref()).expect("synthetic compressed request")
    } else {
        bytes.to_vec()
    };
    let body: Value = serde_json::from_slice(&bytes).expect("synthetic request JSON");
    let version = headers
        .get("version")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    fixture
        .inference_headers
        .lock()
        .unwrap()
        .push((version.into(), user_agent.into()));
    let catalog_version = fixture
        .versions
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap_or_default();
    if version != catalog_version || !user_agent.contains(&format!("/{catalog_version} ")) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": {
                "type": "invalid_request_error", "code": "unsupported_model",
                "message": "Fixture rejected inconsistent catalog and inference build versions."
            }})),
        )
            .into_response();
    }
    let index = {
        let mut turns = fixture.turns.lock().unwrap();
        turns.push(body);
        turns.len()
    };
    let events = [
        json!({"type":"response.created","response":{"id":format!("response-{index}")}}),
        json!({"type":"response.output_item.done","item":{"type":"message","role":"assistant","id":format!("message-{index}"),"content":[{"type":"output_text","text":"Fixture reply"}]}}),
        json!({"type":"response.completed","response":{"id":format!("response-{index}"),"usage":{"input_tokens":10,"output_tokens":5,"total_tokens":15}}}),
    ];
    let body = events
        .iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap()
            )
        })
        .collect::<String>();
    // Exercise Codex's real upstream-refresh path, without waiting for its timer.
    (
        [
            (header::CONTENT_TYPE, "text/event-stream"),
            (
                header::HeaderName::from_static("x-models-etag"),
                "fixture-updated",
            ),
        ],
        body,
    )
        .into_response()
}

fn catalog(count: usize) -> Result<Value> {
    let bundled: Value = serde_json::from_str(&std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../codex/codex-rs/models-manager/models.json"
    ))?)?;
    let mut base = bundled["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["slug"] == "gpt-6.1-sol")
        .unwrap()
        .clone();
    base["base_instructions"] = json!("Reply to the writing task.");
    base["model_messages"] = Value::Null;
    base["visibility"] = json!("list");
    base["minimal_client_version"] = json!("0.1.0");
    base["default_reasoning_level"] = json!("xhigh");
    base["supported_reasoning_levels"] = json!([
        {"effort":"xhigh","description":"Extra high"},
        {"effort":"ultra","description":"Ultra"},
        {"effort":"future-depth","description":"Future depth"}
    ]);
    base["prefer_websockets"] = json!(false);
    base["use_responses_lite"] = json!(false);
    Ok(json!({"models": (0..count).map(|index| {
        let mut model = base.clone();
        model["slug"] = json!(format!("fixture-{index}"));
        model["display_name"] = json!(format!("Fixture {index}"));
        model["priority"] = json!(index);
        model
    }).collect::<Vec<_>>() }))
}

pub(super) fn write_fixture_auth(home: &std::path::Path, account: &str) -> Result<()> {
    std::fs::create_dir_all(home.join("codex"))?;
    // External synthetic tokens prevent refresh_token=true from contacting the real auth service.
    codex_login::auth::login_with_chatgpt_auth_tokens(
        &home.join("codex"),
        "eyJhbGciOiJub25lIn0.e30.fixture",
        account,
        Some("pro"),
    )?;
    Ok(())
}

pub(super) async fn accounts(headers: axum::http::HeaderMap) -> Json<Value> {
    let account = headers
        .get("chatgpt-account-id")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("fixture-account-1");
    Json(
        json!({"accounts":[{"id":account,"workspace_backend_origin":"https://chatgpt.com","account_routing_override":"NO_CONSTRAINT"}]}),
    )
}

#[test]
#[ignore = "starts a contained app-server and a loopback-only catalog/provider fixture"]
fn wire_version_refresh_pagination_restart_and_explicit_operation_selection() -> Result<()> {
    let runtime = crate::async_runtime()?;
    let result = runtime.block_on(runtime.spawn(Box::pin(exercise())))?;
    runtime.shutdown_timeout(Duration::from_secs(5));
    result
}

async fn exercise() -> Result<()> {
    let fixture = Fixture {
        catalog: Arc::new(Mutex::new(catalog(1)?)),
        versions: Default::default(),
        inference_headers: Default::default(),
        turns: Default::default(),
        fail: Default::default(),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/v1", listener.local_addr()?);
    let router = Router::new()
        .route("/v1/models", get(models))
        .route("/v1/responses", post(respond))
        .route("/backend-api/wham/accounts/check", get(accounts))
        .route("/api/codex/accounts/check", get(accounts))
        .with_state(fixture.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await });
    let home = std::env::temp_dir().join(format!("ousia-catalog-{}", Uuid::new_v4()));
    write_fixture_auth(&home, "fixture-account-1")?;
    let mut inference = CodexInference::new(home.clone(), None);
    Arc::get_mut(&mut inference.inner).unwrap().test_overrides = vec![
        (
            "chatgpt_base_url".into(),
            TomlValue::String(url.trim_end_matches("/v1").into()),
        ),
        (
            "features.secret_auth_storage".into(),
            TomlValue::Boolean(false),
        ),
        // Override endpoints only: retain the built-in OpenAI provider's auth
        // and version headers, which a custom provider would bypass.
        ("openai_base_url".into(), TomlValue::String(url.clone())),
    ];
    let result = timeout(Duration::from_secs(90), async {
        inference.runtime().await?;
        let first = inference.refresh_catalog().await;
        assert_eq!(first.status, SelectionStatus::Ready, "{:?}", first.error);
        assert_eq!(first.models.len(), 1);
        let saved = first.selection.unwrap();
        // Host persistence precedes publication; round-trip the canonical pair.
        let saved = OpenAiSelection::decode_saved(Some(serde_json::to_value(saved)?)).unwrap();
        inference.restore_selection(Some(saved.clone()));
        let operation = inference.executor().await?;
        let requests = Arc::new(Mutex::new(Vec::<Value>::new()));
        let captured = requests.clone();
        let recording: crate::EventRecorder = Arc::new(move |name, body| {
            if name == "turn/start/request" {
                captured.lock().unwrap().push(body);
            }
        });
        *fixture.catalog.lock().unwrap() = catalog(103)?;
        let stage = |effort| TurnRequest {
            instructions: "Reply briefly.".into(),
            messages: vec![TurnMessage::user("Fixture stage or repair")],
            max_output_tokens: 100,
            reasoning_effort: effort,
            output: TurnOutput::Text,
        };
        operation
            .complete_with_recording(stage(ReasoningEffort::Low), None, Some(recording.clone()))
            .await?;
        let refreshed = timeout(Duration::from_secs(15), async {
            loop {
                let catalog = inference.refresh_catalog().await;
                if catalog.models.len() == 103 {
                    break catalog;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await?;
        assert_eq!(
            refreshed.models[102].model.supported_reasoning_efforts[2].id,
            "future-depth"
        );
        let next = OpenAiSelection {
            model: "fixture-102".into(),
            reasoning_effort: "ultra".into(),
        };
        next.validate(&inference.list_models().await?)?;
        inference.restore_selection(Some(next));
        operation
            .complete_with_recording(stage(ReasoningEffort::High), None, Some(recording.clone()))
            .await?;
        inference
            .executor()
            .await?
            .complete_with_recording(stage(ReasoningEffort::Low), None, Some(recording.clone()))
            .await?;
        let turns = fixture.turns.lock().unwrap().clone();
        for body in &turns[..2] {
            assert_eq!(body["model"], "fixture-0");
            assert_eq!(body["reasoning"]["effort"], "xhigh");
        }
        assert_eq!(turns[2]["model"], "fixture-102");
        // Codex translates Ultra to its model-specific multi-agent effort / highest supported depth.
        // Ousia must pass the exact selected ID to the app-server, not reimplement that policy.
        assert_eq!(turns[2]["reasoning"]["effort"], "xhigh");
        let requests = requests.lock().unwrap().clone();
        assert_eq!(
            requests
                .iter()
                .map(|r| (&r["model"], &r["effort"]))
                .collect::<Vec<_>>(),
            vec![
                (&json!("fixture-0"), &json!("xhigh")),
                (&json!("fixture-0"), &json!("xhigh")),
                (&json!("fixture-102"), &json!("ultra"))
            ]
        );
        let future = OpenAiSelection {
            model: "fixture-102".into(),
            reasoning_effort: "future-depth".into(),
        };
        inference.restore_selection(Some(future));
        inference
            .executor()
            .await?
            .complete_with_recording(stage(ReasoningEffort::Low), None, None)
            .await?;
        assert_eq!(
            fixture.turns.lock().unwrap()[3]["reasoning"]["effort"],
            "future-depth"
        );
        let (left, right) = tokio::join!(inference.list_models(), inference.list_models());
        assert_eq!(left?, right?);
        let before_restart = fixture.versions.lock().unwrap().len();
        inference.shutdown().await;
        // Same email (absent), different account: Codex must not reuse account 1's cached catalog.
        write_fixture_auth(&home, "fixture-account-2")?;
        *fixture.catalog.lock().unwrap() = catalog(1)?;
        let changed = inference.refresh_catalog().await;
        assert_eq!(changed.models.len(), 1);
        assert_eq!(changed.status, SelectionStatus::NeedsSelection);
        assert!(inference.executor().await.is_err());
        assert!(fixture.versions.lock().unwrap().len() > before_restart);
        assert!(fixture
            .versions
            .lock()
            .unwrap()
            .iter()
            .all(|version| version == CODEX_VERSION));
        assert!(fixture
            .inference_headers
            .lock()
            .unwrap()
            .iter()
            .all(|(version, user_agent)| matches_release(version, user_agent)));
        // A failed fetch may still yield Codex's cache or bundled catalog, never verified freshness.
        inference.shutdown().await;
        fixture.fail.store(true, Ordering::SeqCst);
        write_fixture_auth(&home, "fixture-account-3")?;
        let fallback = inference.refresh_catalog().await;
        assert_ne!(fallback.status, SelectionStatus::Ready);
        assert_eq!(fallback.freshness, "codex_managed_snapshot");
        Ok::<(), anyhow::Error>(())
    })
    .await;
    inference.shutdown().await;
    server.abort();
    let _ = server.await;
    std::fs::remove_dir_all(home)?;
    result?
}
