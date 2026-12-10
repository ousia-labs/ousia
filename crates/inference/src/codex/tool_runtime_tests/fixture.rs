use super::*;
use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scenario {
    Compute,
    Delegate,
    Unavailable,
    Client,
    Cancel,
}

pub(super) struct StateData {
    pub scenario: Scenario,
    pub root: Option<String>,
    pub requests: Vec<(String, Value)>,
    pub steps: HashMap<String, usize>,
    pub child_finished: bool,
    pub document: PathBuf,
}

#[derive(Clone)]
pub(super) struct Fixture(pub Arc<Mutex<StateData>>);

impl Fixture {
    pub fn reset(&self, scenario: Scenario) {
        let mut state = self.0.lock().unwrap();
        state.scenario = scenario;
        state.root = None;
        state.requests.clear();
        state.steps.clear();
        state.child_finished = false;
    }

    pub fn requests(&self) -> Vec<(String, Value)> {
        self.0.lock().unwrap().requests.clone()
    }
}

fn exec(id: &str, code: &str) -> Value {
    json!({"type":"custom_tool_call", "namespace":"functions", "name":"exec", "call_id":id, "input":code})
}

fn spawn() -> Value {
    json!({"type":"function_call", "namespace":"collaboration", "name":"spawn_agent", "call_id":"delegate", "arguments":json!({
        "task_name":"proof", "message":"Compute seven times nine and return the result.", "fork_turns":"none"
    }).to_string()})
}

fn answer(text: &str) -> Value {
    json!({"type":"message", "role":"assistant", "phase":"final_answer", "content":[{"type":"output_text", "text":text}]})
}

async fn respond(
    State(f): State<Fixture>,
    headers: HeaderMap,
    bytes: axum::body::Bytes,
) -> impl IntoResponse {
    let decoded = if headers
        .get(header::CONTENT_ENCODING)
        .is_some_and(|h| h == "zstd")
    {
        zstd::stream::decode_all(bytes.as_ref()).unwrap()
    } else {
        bytes.to_vec()
    };
    let body: Value = serde_json::from_slice(&decoded).unwrap();
    let thread = headers
        .get("thread-id")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let (scenario, step, child, document, index) = {
        let mut state = f.0.lock().unwrap();
        let root = state.root.get_or_insert_with(|| thread.clone()).clone();
        let step = *state.steps.entry(thread.clone()).or_default();
        if body["generate"] != false {
            *state.steps.get_mut(&thread).unwrap() += 1;
        }
        state.requests.push((thread.clone(), body.clone()));
        (
            state.scenario,
            step,
            thread != root,
            state.document.clone(),
            state.requests.len(),
        )
    };
    let id = format!("tool-response-{index}");
    let item = if body["generate"] == false {
        None
    } else {
        Some(match (scenario, child, step) {
            (Scenario::Compute, _, 0) => exec("compute", "text(6 * 7);"),
            (Scenario::Compute, _, _) => answer(if body["text"]["format"]["type"] == "json_schema" {
                r#"{"answer":42}"#
            } else { "Computed 42" }),
            (Scenario::Delegate | Scenario::Cancel, false, 0) => spawn(),
            (Scenario::Delegate, true, 0) => exec("child-compute", "text(7 * 9);"),
            (Scenario::Delegate, true, _) => {
                f.0.lock().unwrap().child_finished = true;
                answer("Child computed 63")
            }
            (Scenario::Delegate, false, _) => {
                timeout(Duration::from_secs(20), async {
                    while !f.0.lock().unwrap().child_finished {
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                }).await.expect("Child must actually run");
                answer("Delegated result 63")
            }
            (Scenario::Cancel, false, 1) | (Scenario::Cancel, true, 0) => exec("waiting", "// @exec: {\"yield_time_ms\": 1}\ntext('started'); await new Promise(resolve => setTimeout(resolve, 600000));"),
            (Scenario::Cancel, _, _) => std::future::pending().await,
            (Scenario::Unavailable, _, 0) => {
                let patch = format!("*** Begin Patch\n*** Update File: {}\n@@\n-original\n+changed\n*** End Patch", document.display());
                exec("unavailable", &format!(
                    "try {{ text(await tools.read_mcp_resource({{server:'missing',uri:'missing://resource'}})); }} catch(e) {{ text(String(e)); }}\ntry {{ text(await tools.apply_patch({})); }} catch(e) {{ text(String(e)); }}",
                    serde_json::to_string(&patch).unwrap()))
            }
            (Scenario::Unavailable, _, _) => answer("Unavailable operations handled"),
            (Scenario::Client, _, 0) => exec("client", "try { text(await tools.client_probe({})); } catch(e) { text(String(e)); }"),
            (Scenario::Client, _, _) => answer("Unsupported client request handled"),
        })
    };
    let mut events = vec![json!({"type":"response.created","response":{"id":id}})];
    if let Some(item) = item {
        events.push(json!({"type":"response.output_item.done","item":item}));
    }
    events.push(json!({"type":"response.completed","response":{"id":id,"usage":{"input_tokens":10,"output_tokens":5,"total_tokens":15}}}));
    (
        [(header::CONTENT_TYPE, "text/event-stream")],
        events
            .iter()
            .map(|event| {
                format!(
                    "event: {}\ndata: {event}\n\n",
                    event["type"].as_str().unwrap()
                )
            })
            .collect::<String>(),
    )
}

pub(super) async fn start(
    document: PathBuf,
) -> Result<(Fixture, String, JoinHandle<std::io::Result<()>>)> {
    let f = Fixture(Arc::new(Mutex::new(StateData {
        scenario: Scenario::Compute,
        root: None,
        requests: Vec::new(),
        steps: HashMap::new(),
        child_finished: false,
        document,
    })));
    let models = super::super::wire_runtime_tests::catalog()?;
    let router = Router::new()
        .route("/v1/models", get(move || async move { Json(models) }))
        .route(
            "/v1/responses",
            post(respond).get(|| async { StatusCode::UPGRADE_REQUIRED }),
        )
        .route(
            "/backend-api/wham/accounts/check",
            get(super::super::catalog_runtime_tests::accounts),
        )
        .route(
            "/api/codex/accounts/check",
            get(super::super::catalog_runtime_tests::accounts),
        )
        .with_state(f.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let root = format!("http://{}", listener.local_addr()?);
    let server = tokio::spawn(async move { axum::serve(listener, router).await });
    Ok((f, root, server))
}
