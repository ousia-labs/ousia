//! Synthetic provider, real upstream JavaScript worker and collaboration dispatch.
use super::*;
use crate::{Cancellation, Cancelled};
mod fixture;
use fixture::{Fixture, Scenario};

fn conversation(
    thread_id: Option<String>,
    id: &str,
    canonical: Vec<String>,
) -> CodexConversationRequest {
    CodexConversationRequest {
        thread_id,
        retired_thread_id: None,
        instructions: "Complete the synthetic task using the requested internal computation."
            .into(),
        seed_messages: vec![],
        sync_messages: vec![],
        canonical_user_message_ids: canonical,
        user_message_id: id.into(),
        user_message: format!("Synthetic task {id}"),
        output: TurnOutput::Text,
    }
}

fn tool_output(f: &Fixture, call: &str) -> String {
    f.requests()
        .iter()
        .flat_map(|(_, body)| body["input"].as_array().unwrap().iter())
        .filter(|item| {
            item["call_id"] == call
                && item["type"]
                    .as_str()
                    .is_some_and(|s| s.ends_with("_output"))
        })
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
#[ignore = "loopback provider plus the real desktop Code Mode helper; run npm run test:inference"]
fn native_tools_execute_resume_delegate_reject_and_cancel() -> Result<()> {
    let helper = std::env::current_exe()?
        .parent()
        .unwrap()
        .join(if cfg!(windows) {
            "codex-code-mode-host.exe"
        } else {
            "codex-code-mode-host"
        });
    anyhow::ensure!(
        helper.is_file(),
        "Build and stage the desktop helper with npm run test:inference"
    );
    let runtime = crate::async_runtime()?;
    let result = runtime.block_on(runtime.spawn(Box::pin(exercise())))?;
    runtime.shutdown_timeout(Duration::from_secs(5));
    result
}

async fn exercise() -> Result<()> {
    let home = std::env::temp_dir().join(format!("ousia-tools-{}", Uuid::new_v4()));
    super::catalog_runtime_tests::write_fixture_auth(&home, "synthetic-tool-account")?;
    let document = home.join("document.txt");
    std::fs::write(&document, "original\n")?;
    let (f, root, server) = fixture::start(document.clone()).await?;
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
        inference.restore_selection(Some(OpenAiSelection { model: "gpt-6.2-sol".into(), reasoning_effort: "low".into() }));
        let executor = inference.executor().await?;
        let first = executor.complete_conversation(conversation(None, "compute", vec![]), None).await?;
        assert_eq!(first.text, "Computed 42");
        assert!(tool_output(&f, "compute").contains("42"), "Actual JS output: {}", tool_output(&f, "compute"));
        inference.shutdown().await;

        f.reset(Scenario::Delegate);
        let second = executor.complete_conversation(conversation(Some(first.thread_id.clone()), "delegate", vec!["compute".into()]), None).await?;
        assert_eq!(second.thread_id, first.thread_id, "Cold resume must preserve the analysis thread");
        assert_eq!(second.text, "Delegated result 63", "Child/tool messages must not replace the final answer");
        assert!(tool_output(&f, "child-compute").contains("63"));
        assert!(f.requests().iter().any(|(_, body)| body["input"].to_string().contains("Computed 42")));

        f.reset(Scenario::Compute);
        let structured = executor.complete_with_recording(TurnRequest {
            instructions: "Compute the synthetic result and return JSON.".into(), messages: vec![TurnMessage::user("Compute six times seven")],
            max_output_tokens: 100, reasoning_effort: ReasoningEffort::Low,
            output: TurnOutput::JsonSchema { schema: json!({"type":"object","properties":{"answer":{"type":"integer"}},"required":["answer"],"additionalProperties":false}) },
        }, None, None).await?;
        assert_eq!(serde_json::from_str::<Value>(&structured.text)?["answer"], 42);
        assert!(tool_output(&f, "compute").contains("42"));
        for (_, body) in f.requests() { super::wire_runtime_tests::assert_contained_tools(&body); }

        f.reset(Scenario::Unavailable);
        let reply = executor.complete_conversation(conversation(None, "unavailable", vec![]), None).await?;
        assert_eq!(reply.text, "Unavailable operations handled");
        let output = tool_output(&f, "unavailable");
        assert!(output.contains("missing"), "Resource error must reach model: {output}");
        assert_eq!(std::fs::read_to_string(&document)?, "original\n");

        f.reset(Scenario::Client);
        let mut params = contained_thread_params(inference.runtime().await?.cwd.clone(), "gpt-6.2-sol".into(), "Exercise unsupported client requests");
        // Test-only injected client tool exercises the real rejection handler.
        params.selected_capability_roots = None;
        params.dynamic_tools = Some(vec![serde_json::from_value(json!({"type":"function", "name":"client_probe", "description":"Unsupported client request fixture", "inputSchema":{"type":"object","properties":{}}}))?]);
        let client: ThreadStartResponse = inference.request(ClientRequest::ThreadStart {request_id: request_id(), params}).await?;
        let reply = executor.run_turn(&client.thread.id, None, "Exercise client rejection", &TurnOutput::Text, None, None).await?;
        assert_eq!(reply, "Unsupported client request handled");
        assert!(tool_output(&f, "client").contains("dynamic tool request failed"), "{}", tool_output(&f, "client"));

        f.reset(Scenario::Cancel);
        let cancellation = Cancellation::default();
        let turn = executor.complete_conversation(conversation(None, "cancel", vec![]), Some(&cancellation));
        let cancel = async {
            timeout(Duration::from_secs(20), async {
                loop {
                    let running = tool_output(&f, "waiting");
                    if running.matches("Script running with cell ID").count() >= 2 { break; }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }).await.expect("Parent and child JS must actually start");
            cancellation.cancel();
        };
        let (reply, _) = tokio::join!(turn, cancel);
        assert!(reply.unwrap_err().downcast_ref::<Cancelled>().is_some());
        assert!(cancellation.interruption_error().is_none());
        let loaded: codex_app_server_protocol::ThreadLoadedListResponse = inference.request(ClientRequest::ThreadLoadedList {
            request_id: request_id(), params: Default::default(),
        }).await?;
        for thread in f.0.lock().unwrap().steps.keys() {
            assert!(!loaded.data.contains(thread), "Cancelled parent and child must both unload: {thread}");
        }
        // Analysis uses temporary threads, so verify its own cancellation path too.
        f.reset(Scenario::Cancel);
        let cancellation = Cancellation::default();
        let analysis = executor.complete_with_recording(TurnRequest {
            instructions: "Complete a synthetic analysis.".into(),
            messages: vec![TurnMessage::user("Synthetic analysis cancellation")],
            max_output_tokens: 100, reasoning_effort: ReasoningEffort::Low, output: TurnOutput::Text,
        }, Some(&cancellation), None);
        let cancel = async {
            timeout(Duration::from_secs(20), async {
                while tool_output(&f, "waiting").matches("Script running with cell ID").count() < 2 {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }).await.expect("Analysis parent and child JS must start");
            cancellation.cancel();
        };
        let (reply, _) = tokio::join!(analysis, cancel);
        assert!(reply.unwrap_err().downcast_ref::<Cancelled>().is_some());
        let loaded: codex_app_server_protocol::ThreadLoadedListResponse = inference.request(ClientRequest::ThreadLoadedList {
            request_id: request_id(), params: Default::default(),
        }).await?;
        for thread in f.0.lock().unwrap().steps.keys() {
            assert!(!loaded.data.contains(thread), "Cancelled analysis and child must unload: {thread}");
        }
        assert_eq!(std::fs::read_to_string(&document)?, "original\n");
        f.reset(Scenario::Compute);
        assert_eq!(executor.complete_conversation(conversation(None, "after-cancel", vec![]), None).await?.text, "Computed 42");
        Ok::<(), anyhow::Error>(())
    }).await;
    #[cfg(unix)]
    let helpers = helper_processes()?;
    inference.shutdown().await;
    #[cfg(unix)]
    {
        anyhow::ensure!(
            !helpers.is_empty(),
            "The test must exercise real helper processes"
        );
        timeout(Duration::from_secs(5), async {
            while helpers.iter().any(|pid| process_alive(*pid)) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .context("Codex helpers did not exit after runtime shutdown")?;
    }
    server.abort();
    let _ = server.await;
    std::fs::remove_dir_all(home)?;
    result?
}

#[cfg(unix)]
fn helper_processes() -> Result<Vec<u32>> {
    let output = std::process::Command::new("ps")
        .args(["-axo", "pid=,ppid=,command="])
        .output()?;
    anyhow::ensure!(
        output.status.success(),
        "Could not inspect helper lifecycle"
    );
    let rows = String::from_utf8(output.stdout)?
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse::<u32>().ok()?;
            let parent = fields.next()?.parse::<u32>().ok()?;
            Some((pid, parent, fields.collect::<Vec<_>>().join(" ")))
        })
        .collect::<Vec<_>>();
    let mut descendants = vec![std::process::id()];
    loop {
        let next = rows
            .iter()
            .filter(|(pid, parent, _)| descendants.contains(parent) && !descendants.contains(pid))
            .map(|(pid, _, _)| *pid)
            .collect::<Vec<_>>();
        if next.is_empty() {
            break;
        }
        descendants.extend(next);
    }
    Ok(rows
        .into_iter()
        .filter(|(pid, _, command)| {
            descendants.contains(pid) && command.contains("codex-code-mode-host")
        })
        .map(|(pid, _, _)| pid)
        .collect())
}

#[cfg(unix)]
fn process_alive(pid: u32) -> bool {
    std::process::Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "stat="])
        .output()
        .is_ok_and(|o| {
            o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().starts_with('Z')
        })
}
