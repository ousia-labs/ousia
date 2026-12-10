//! Capture real embedded app-server model requests without contacting OpenAI.
use super::catalog_runtime_tests::{accounts, write_fixture_auth};
use super::*;
use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use codex_app_server_protocol::{ThreadCompactStartParams, ThreadCompactStartResponse};

type Requests = Arc<Mutex<Vec<Value>>>;

async fn respond(
    State(requests): State<Requests>,
    headers: HeaderMap,
    bytes: axum::body::Bytes,
) -> impl axum::response::IntoResponse {
    let bytes = if headers
        .get(header::CONTENT_ENCODING)
        .is_some_and(|v| v == "zstd")
    {
        zstd::stream::decode_all(bytes.as_ref()).unwrap()
    } else {
        bytes.to_vec()
    };
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    let remote_compaction = body["input"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["type"] == "compaction_trigger");
    let capacity_failure = body["input"].to_string().contains("CAPACITY_FAILURE");
    let index = {
        let mut r = requests.lock().unwrap();
        r.push(body);
        r.len()
    };
    let id = format!("response-{index}");
    let events = if capacity_failure {
        vec![
            json!({"type":"response.failed","response":{"id":id,"error":{
            "code":"context_length_exceeded","message":"Your input exceeds the context window of this model."}}}),
        ]
    } else if remote_compaction {
        vec![
            json!({"type":"response.created","response":{"id":id}}),
            json!({"type":"response.output_item.done","item":{"type":"compaction","encrypted_content":"SYNTHETIC_COMPACTION"}}),
            json!({"type":"response.completed","response":{"id":id,"usage":{"input_tokens":10,"output_tokens":5,"total_tokens":15}}}),
        ]
    } else {
        vec![
            json!({"type":"response.created","response":{"id":id}}),
            json!({"type":"response.output_item.done","item":{"type":"message","role":"assistant",
            "id":format!("answer-{index}"),"content":[{"type":"output_text","text":format!("Fixture answer {index}")}]}}),
            json!({"type":"response.completed","response":{"id":id,"usage":{"input_tokens":10,"output_tokens":5,"total_tokens":15}}}),
        ]
    };
    let sse = events
        .iter()
        .map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap()))
        .collect::<String>();
    ([(header::CONTENT_TYPE, "text/event-stream")], sse)
}

fn source_paragraphs(cycle: &str) -> Value {
    json!([{"id":"p1","text":format!("## SOURCE_{cycle} Café 🖋")},
        {"id":"p2","text":format!("- Exact {cycle} first item\n- Exact **second** item")}])
}

fn assert_exact_source(body: &Value, cycle: &str) {
    let texts = body["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["content"].as_array())
        .flatten()
        .filter_map(|part| part["text"].as_str())
        .collect::<Vec<_>>();
    let sources = texts
        .iter()
        .filter_map(|text| text.split_once("CHECKPOINT:\n"))
        .map(|(_, text)| serde_json::from_str::<Value>(text).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        sources.len(),
        1,
        "Exactly one restored immutable checkpoint is required"
    );
    assert_eq!(sources[0]["source"]["paragraphs"], source_paragraphs(cycle));
    assert_eq!(
        sources[0]["source"]["textVersion"],
        format!("{cycle}-source-version")
    );
    let latest = texts
        .iter()
        .rev()
        .find_map(|text| {
            serde_json::from_str::<Value>(text)
                .ok()
                .filter(|value| value.get("applicationContext").is_some())
        })
        .unwrap();
    let current = &latest["applicationContext"]["currentDocument"];
    if current["textSource"] == "analysisCheckpoint" {
        assert_eq!(current["textVersion"], sources[0]["source"]["textVersion"]);
        assert!(current.get("paragraphs").is_none());
    } else {
        assert!(current["paragraphs"].is_array());
        assert_ne!(current["textVersion"], sources[0]["source"]["textVersion"]);
    }
}

fn request(
    thread: Option<String>,
    cycle: &str,
    index: usize,
    focus: &str,
) -> CodexConversationRequest {
    let mut current = json!({"title":"Title", "revision":format!("{cycle}-revision-{index}"),
        "textVersion":format!("{cycle}-source-version"), "textSource":"analysisCheckpoint"});
    if (2..=4).contains(&index) {
        current["textVersion"] = json!(format!("{cycle}-edited-version-{index}"));
        current["textSource"] = json!("currentDocument");
        current["paragraphs"] = json!([{"id":"p1","text":format!("{cycle}-draft-{index}")}]);
    }
    CodexConversationRequest {
        thread_id: thread,
        retired_thread_id: None,
        instructions: format!(
            "Follow the latest applicationContext. CHECKPOINT:\n{}",
            json!({
            "analysis":format!("ANALYSIS_{cycle}"),"source":{
                "textVersion":format!("{cycle}-source-version"),"paragraphs":source_paragraphs(cycle)}})
        ),
        seed_messages: vec![],
        sync_messages: vec![],
        canonical_user_message_ids: (1..index).map(|i| format!("{cycle}-user-{i}")).collect(),
        user_message_id: format!("{cycle}-user-{index}"),
        user_message: json!({"applicationContext":{"snapshotId":cycle,"focus":{"id":focus},
            "currentDocument":current,
            "proposalOutcomes":[{"status":if index==1 {"pending"} else {"rejected"}}]},
            "userMessage":format!("{cycle}-question-{index}")})
        .to_string(),
        output: TurnOutput::Text,
    }
}

#[test]
#[ignore = "starts an embedded app-server and loopback model fixture"]
fn analysis_cycles_refresh_focus_and_text_through_resume_compaction_and_recovery() -> Result<()> {
    let runtime = crate::async_runtime()?;
    let result = runtime.block_on(runtime.spawn(Box::pin(exercise(false))))?;
    runtime.shutdown_timeout(Duration::from_secs(5));
    result
}

#[test]
#[ignore = "starts the built-in OpenAI provider with synthetic auth and loopback compaction"]
fn builtin_provider_restores_versioned_text_after_remote_compaction_and_restart() -> Result<()> {
    let runtime = crate::async_runtime()?;
    let result = runtime.block_on(runtime.spawn(Box::pin(exercise(true))))?;
    runtime.shutdown_timeout(Duration::from_secs(5));
    result
}

async fn exercise(builtin: bool) -> Result<()> {
    let requests = Requests::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let root = format!("http://{}", listener.local_addr()?);
    let url = format!("{root}/v1");
    let router = Router::new()
        .route(
            "/v1/responses",
            post(respond).get(|| async { StatusCode::UPGRADE_REQUIRED }),
        )
        .route(
            "/v1/models",
            get(|| async {
                Json(
                    serde_json::from_str::<Value>(include_str!(
                        "../../../../codex/codex-rs/models-manager/models.json"
                    ))
                    .unwrap(),
                )
            }),
        )
        .route("/backend-api/wham/accounts/check", get(accounts))
        .route("/api/codex/accounts/check", get(accounts))
        .with_state(requests.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await });
    let fixture_dir = std::env::temp_dir().join(format!("ousia-cycle-fixture-{}", Uuid::new_v4()));
    if builtin {
        write_fixture_auth(&fixture_dir, "synthetic-compaction-account")?;
    }
    let mut inference = CodexInference::new(fixture_dir.clone(), None);
    Arc::get_mut(&mut inference.inner).unwrap().test_overrides = if builtin {
        vec![
            ("chatgpt_base_url".into(), TomlValue::String(root)),
            ("openai_base_url".into(), TomlValue::String(url)),
            (
                "features.secret_auth_storage".into(),
                TomlValue::Boolean(false),
            ),
        ]
    } else {
        vec![
        ("model_provider".into(),TomlValue::String("fixture".into())),
        ("model_providers.fixture".into(),toml::from_str(&format!(
            "name = 'Fixture'\nbase_url = '{url}'\nwire_api = 'responses'\nrequires_openai_auth = false\nrequest_max_retries = 0\nstream_max_retries = 0\nsupports_websockets = false\n"))?),
    ]
    };
    let executor = CodexExecutor {
        inference: inference.clone(),
        model: if builtin { "gpt-6.1-sol" } else { "gpt-5.4" }.into(),
        reasoning_effort: "xhigh".into(),
    };
    let result = timeout(Duration::from_secs(90), async {
        let first = executor
            .complete_conversation(request(None, "A", 1, "marker-a"), None)
            .await?;
        let second = executor
            .complete_conversation(
                request(Some(first.thread_id.clone()), "A", 2, "marker-b"),
                None,
            )
            .await?;
        assert_eq!(first.thread_id, second.thread_id);
        inference.shutdown().await;
        let third = executor
            .complete_conversation(
                request(Some(first.thread_id.clone()), "A", 3, "guided"),
                None,
            )
            .await?;
        assert_eq!(first.thread_id, third.thread_id);
        {
            let bodies = requests.lock().unwrap();
            assert_eq!(bodies.len(), 3);
            for body in bodies.iter() {
                assert_exact_source(body, "A");
            }
            let warm = bodies[1]["input"].to_string();
            for marker in [
                "ANALYSIS_A",
                "SOURCE_A",
                "marker-a",
                "marker-b",
                "A-draft-2",
                "rejected",
                "Fixture answer 1",
            ] {
                assert!(warm.contains(marker), "Missing {marker} from warm request");
            }
            assert_eq!(warm.matches("SOURCE_A").count(), 1);
            let cold = bodies[2]["input"].to_string();
            for marker in ["guided", "A-draft-3", "marker-b", "Fixture answer 2"] {
                assert!(cold.contains(marker), "Missing {marker} from cold request");
            }
        }
        let runtime = inference.runtime().await?;
        let mut events = runtime.events.subscribe();
        let _: ThreadCompactStartResponse = inference
            .request(ClientRequest::ThreadCompactStart {
                request_id: request_id(),
                params: ThreadCompactStartParams {
                    thread_id: first.thread_id.clone(),
                },
            })
            .await?;
        timeout(Duration::from_secs(30), async {
            loop {
                if let ServerNotification::TurnCompleted(done) = events.recv().await? {
                    if done.thread_id == first.thread_id {
                        anyhow::ensure!(
                            done.turn.status == TurnStatus::Completed,
                            "Compaction failed: {:?}",
                            done.turn
                        );
                        return Ok::<_, anyhow::Error>(());
                    }
                }
            }
        })
        .await??;
        let after = executor
            .complete_conversation(
                request(Some(first.thread_id.clone()), "A", 4, "marker-c"),
                None,
            )
            .await?;
        assert_eq!(after.thread_id, first.thread_id);
        {
            let bodies = requests.lock().unwrap();
            assert!(
                bodies.len() >= 5,
                "Compaction must send a real model request"
            );
            let compact = &bodies[3]["input"].to_string();
            assert!(compact.contains("A-question-1"));
            if builtin {
                assert!(compact.contains("compaction_trigger"));
                assert!(bodies.last().unwrap()["input"]
                    .to_string()
                    .contains("SYNTHETIC_COMPACTION"));
            }
            let post = bodies.last().unwrap()["input"].to_string();
            assert_exact_source(bodies.last().unwrap(), "A");
            for marker in ["SOURCE_A", "marker-c", "A-draft-4", "rejected"] {
                assert!(post.contains(marker), "Missing {marker} after compaction");
            }
        }
        // Revert to the analyzed text after restarting the compacted runtime.
        inference.shutdown().await;
        let reverted = executor
            .complete_conversation(
                request(Some(first.thread_id.clone()), "A", 5, "guided"),
                None,
            )
            .await?;
        assert_eq!(reverted.thread_id, first.thread_id);
        assert_exact_source(requests.lock().unwrap().last().unwrap(), "A");
        // A new analysis never inherits earlier dialogue, source, or compaction output.
        let next = executor
            .complete_conversation(request(None, "B", 1, "guided"), None)
            .await?;
        assert_ne!(next.thread_id, first.thread_id);
        {
            let bodies = requests.lock().unwrap();
            let body = bodies.last().unwrap()["input"].to_string();
            assert_exact_source(bodies.last().unwrap(), "B");
            for marker in [
                "ANALYSIS_A",
                "SOURCE_A",
                "A-question",
                "A-draft",
                "Fixture answer",
            ] {
                assert!(!body.contains(marker), "Leaked {marker} into new cycle");
            }
            assert!(body.contains("ANALYSIS_B"));
        }
        // Simulate a provider turn that never committed to canonical host storage.
        let mut recovery = request(Some(next.thread_id.clone()), "B", 2, "marker-b");
        recovery.canonical_user_message_ids.clear();
        recovery.seed_messages = vec![TurnMessage::assistant("Committed B opening")];
        let recovered = executor.complete_conversation(recovery, None).await?;
        assert_ne!(recovered.thread_id, next.thread_id);
        assert_eq!(
            recovered.retired_thread_id.as_deref(),
            Some(next.thread_id.as_str())
        );
        {
            let bodies = requests.lock().unwrap();
            let body = bodies.last().unwrap()["input"].to_string();
            assert!(body.contains("Committed B opening"));
            assert_exact_source(bodies.last().unwrap(), "B");
            assert!(!body.contains("B-question-1"));
            for body in bodies.iter() {
                // Remote compaction omits tools entirely; ordinary turns expose none.
                super::wire_runtime_tests::assert_contained_tools(body);
            }
        }
        executor.delete_thread(&recovered.thread_id).await?;
        let recovered_missing = executor
            .complete_conversation(request(Some(recovered.thread_id), "B", 3, "guided"), None)
            .await?;
        assert_ne!(recovered_missing.thread_id, next.thread_id);
        assert_exact_source(requests.lock().unwrap().last().unwrap(), "B");
        let mut failure = request(None, "C", 1, "guided");
        failure.user_message.push_str(" CAPACITY_FAILURE");
        let error = executor
            .complete_conversation(failure, None)
            .await
            .err()
            .unwrap();
        let error = format!("{error:#}");
        assert!(
            error.contains("context window"),
            "Provider capacity error was lost: {error}"
        );
        assert!(!error.contains("guided.contextLimit"));
        Ok::<_, anyhow::Error>(())
    })
    .await;
    inference.shutdown().await;
    server.abort();
    let _ = server.await;
    std::fs::remove_dir_all(&fixture_dir)?;
    result?
}
