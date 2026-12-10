use super::*;
use crate::{Cancellation, Cancelled};
use axum::{extract::State, http::header, routing::post, Json, Router};
use tokio::sync::Notify;

#[derive(Clone, Default)]
struct Fixture {
    requests: Arc<Mutex<Vec<Value>>>,
    pending_started: Arc<Notify>,
}

async fn respond(
    State(fixture): State<Fixture>,
    Json(body): Json<Value>,
) -> impl axum::response::IntoResponse {
    let index = {
        let mut requests = fixture.requests.lock().unwrap();
        requests.push(body);
        requests.len()
    };
    if index == 4 {
        fixture.pending_started.notify_one();
        std::future::pending::<()>().await;
    }
    let id = format!("response-{index}");
    let text = if index == 3 {
        r#"{"answer":"Structured fixture reply"}"#.to_string()
    } else {
        format!("Fixture reply {index}")
    };
    let events = [
        json!({"type":"response.created","response":{"id":id}}),
        json!({"type":"response.output_item.done","item":{"type":"message","role":"assistant","id":format!("message-{index}"),"content":[{"type":"output_text","text":text}]}}),
        json!({"type":"response.completed","response":{"id":id,"usage":{"input_tokens":10,"output_tokens":5,"total_tokens":15}}}),
    ];
    let sse = events
        .iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap()
            )
        })
        .collect::<String>();
    ([(header::CONTENT_TYPE, "text/event-stream")], sse)
}

fn request(
    thread_id: Option<String>,
    id: &str,
    text: &str,
    canonical: Vec<String>,
) -> CodexConversationRequest {
    CodexConversationRequest {
        thread_id,
        retired_thread_id: None,
        instructions: "Reply briefly.".into(),
        seed_messages: vec![TurnMessage::assistant("A saved opening")],
        sync_messages: Vec::new(),
        canonical_user_message_ids: canonical,
        user_message_id: id.into(),
        user_message: text.into(),
        output: TurnOutput::Text,
    }
}

#[test]
#[ignore = "starts an embedded app-server and loopback model fixture"]
fn persistent_turns_resume_after_restart_and_cancel() -> Result<()> {
    let runtime = crate::async_runtime()?;
    let result = runtime.block_on(runtime.spawn(Box::pin(exercise_runtime())))?;
    runtime.shutdown_timeout(Duration::from_secs(5));
    result
}

async fn exercise_runtime() -> Result<()> {
    let fixture = Fixture::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/v1", listener.local_addr()?);
    let router = Router::new()
        .route("/v1/responses", post(respond))
        .with_state(fixture.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await });
    let home = std::env::temp_dir().join(format!("ousia-runtime-{}", Uuid::new_v4()));
    let mut inference = CodexInference::new(home.clone(), None);
    Arc::get_mut(&mut inference.inner).unwrap().test_overrides = vec![
        ("model_provider".into(), TomlValue::String("fixture".into())),
        ("model_providers.fixture".into(), toml::from_str(&format!(
            "name = 'Fixture'\nbase_url = '{url}'\nwire_api = 'responses'\nrequires_openai_auth = false\nrequest_max_retries = 0\nstream_max_retries = 0\nsupports_websockets = false\n"
        ))?),
    ];
    let executor = CodexExecutor {
        inference: inference.clone(),
        model: "gpt-5.4".into(),
        reasoning_effort: "xhigh".into(),
    };
    let result = timeout(Duration::from_secs(45), async {
        let first = executor
            .complete_conversation(request(None, "user-1", "First question", vec![]), None)
            .await?;
        assert_eq!(first.text, "Fixture reply 1");
        // Exercise persisted thread recovery, not only an in-memory resume.
        inference.shutdown().await;
        let second = executor
            .complete_conversation(
                request(
                    Some(first.thread_id.clone()),
                    "user-2",
                    "Follow-up",
                    vec!["user-1".into()],
                ),
                None,
            )
            .await?;
        assert_eq!(second.thread_id, first.thread_id);
        assert_eq!(second.text, "Fixture reply 2");
        let structured = executor.complete_with_recording(TurnRequest {
            instructions: "Return an answer object.".into(),
            messages: vec![
                TurnMessage::user("Saved question"),
                TurnMessage::assistant("Saved answer"),
                TurnMessage::user("Continue with JSON"),
            ],
            max_output_tokens: 100,
            reasoning_effort: ReasoningEffort::Medium,
            output: TurnOutput::JsonSchema { schema: json!({
                "type":"object", "properties":{"answer":{"type":"string","minLength":1}},
                "required":["answer"], "additionalProperties":false,
            }) },
        }, None, None).await?;
        assert_eq!(
            serde_json::from_str::<Value>(&structured.text)?["answer"],
            "Structured fixture reply"
        );
        let bodies = fixture.requests.lock().unwrap().clone();
        assert_eq!(bodies.len(), 3);
        assert!(bodies[1]["input"].to_string().contains("First question"));
        assert!(bodies[1]["input"].to_string().contains("Fixture reply 1"));
        assert!(bodies[2]["input"].to_string().contains("Saved answer"));
        assert_eq!(bodies[2]["text"]["format"]["type"], "json_schema");
        assert!(
            bodies[2]["text"]["format"]["schema"]["properties"]["answer"]
                .get("minLength")
                .is_none()
        );
        for body in &bodies {
            super::wire_runtime_tests::assert_contained_tools(body);
            assert_eq!(body["reasoning"]["effort"], "xhigh");
            assert_eq!(body["model"], "gpt-5.4");
        }
        let cancel = Cancellation::default();
        let turn = executor.complete_conversation(
            request(
                Some(second.thread_id),
                "user-3",
                "Cancel this turn",
                vec!["user-1".into(), "user-2".into()],
            ),
            Some(&cancel),
        );
        tokio::pin!(turn);
        tokio::select! {
            result = &mut turn => panic!("turn completed before cancellation: {result:?}"),
            _ = fixture.pending_started.notified() => {},
        }
        cancel.cancel();
        let error = timeout(Duration::from_secs(10), &mut turn).await??.text;
        anyhow::bail!("Cancelled turn unexpectedly returned: {error}")
    })
    .await;
    inference.shutdown().await;
    server.abort();
    let _ = server.await;
    std::fs::remove_dir_all(home)?;
    // The cancelled operation must use our shared typed error, not a dropped client future.
    match result {
        Ok(Err(error)) if error.is::<Cancelled>() => Ok(()),
        Ok(result) => result,
        Err(error) => Err(error.into()),
    }
}
