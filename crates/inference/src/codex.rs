use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use codex_app_server_client::legacy_core::config::ConfigBuilder;
use codex_app_server_client::{
    EnvironmentManager, ExecServerRuntimeOptions, InProcessAppServerClient,
    InProcessAppServerRequestHandle, InProcessClientStartArgs, InProcessServerEvent,
    DEFAULT_IN_PROCESS_CHANNEL_CAPACITY,
};
use codex_app_server_protocol::{
    Account, AskForApproval, CancelLoginAccountParams, ClientRequest, GetAccountParams,
    GetAccountResponse, JSONRPCErrorError, LoginAccountParams, LoginAccountResponse, RequestId,
    SandboxMode, ServerNotification, ThreadDeleteParams, ThreadDeleteResponse,
    ThreadInjectItemsParams, ThreadInjectItemsResponse, ThreadItemsListCursor,
    ThreadItemsListParams, ThreadItemsListResponse, ThreadResumeParams, ThreadResumeResponse,
    ThreadStartParams, ThreadStartResponse, TurnCompletedNotification, TurnInterruptParams,
    TurnInterruptResponse, TurnStartParams, TurnStartResponse, TurnStatus, UserInput,
};
use codex_arg0::Arg0DispatchPaths;
use codex_config::{CloudConfigBundleLoader, LoaderOverrides};
use codex_feedback::CodexFeedback;
use codex_protocol::config_types::Personality;
use codex_protocol::openai_models::ReasoningEffort as CodexReasoningEffort;
use codex_protocol::protocol::SessionSource;
use serde::Serialize;
use serde_json::{json, Value};
use tokio::sync::{broadcast, oneshot, Mutex as AsyncMutex};
use tokio::task::JoinHandle;
use tokio::time::timeout;
use toml::Value as TomlValue;
#[cfg(test)]
use uuid::Uuid;

#[cfg(test)]
use super::ReasoningEffort;
use super::{
    InferenceProvenance, InferenceProviderId, InferenceReadiness, InferenceState, TurnMessage,
    TurnOutput, TurnRequest, TurnResponse, TurnRole,
};
use crate::paths;

mod catalog;
#[cfg(test)]
mod catalog_live_check;
#[cfg(test)]
mod catalog_runtime_tests;
#[cfg(test)]
mod cycle_runtime_tests;
mod executor;
mod protocol;
mod selection;
pub use selection::{OpenAiCatalog, OpenAiSelection, SelectionStatus};
#[cfg(test)]
mod runtime_tests;
#[cfg(test)]
mod wire_runtime_tests;

#[cfg(test)]
mod tool_runtime_tests;

use protocol::*;

const LABEL: &str = "OpenAI through ChatGPT";
const CLIENT_NAME: &str = "ousia";
const BASE_INSTRUCTIONS: &str = "You are the inference engine inside Ousia, a writing and reasoning application. Follow the supplied developer instructions and ground your response in the supplied text and analysis. You may use internal computation and delegate bounded reasoning tasks when useful. Finish delegated work before returning the requested final response; keep all tool work internal. Do not inspect local files, run shell commands, browse, or modify the environment. Ousia applies document edits through its own revision workflow.";
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
const EVENT_CAPACITY: usize = 4_096;
static NEXT_REQUEST_ID: AtomicI64 = AtomicI64::new(1);

#[derive(Clone)]
pub struct CodexInference {
    inner: Arc<CodexInferenceInner>,
}

struct CodexInferenceInner {
    app_data_dir: PathBuf,
    runtime: AsyncMutex<Option<Arc<CodexRuntime>>>,
    status: Arc<Mutex<InferenceState>>,
    selection: Mutex<Option<OpenAiSelection>>,
    model_catalog_refresh: AsyncMutex<()>,
    login_id: Mutex<Option<String>>,
    #[cfg(test)]
    test_overrides: Vec<(String, TomlValue)>,
}

struct CodexRuntime {
    requests: InProcessAppServerRequestHandle,
    events: broadcast::Sender<ServerNotification>,
    shutdown_tx: Mutex<Option<oneshot::Sender<()>>>,
    event_task: Mutex<Option<JoinHandle<()>>>,
    cwd: PathBuf,
}

#[derive(Clone)]
pub struct CodexExecutor {
    inference: CodexInference,
    model: String,
    reasoning_effort: String,
}

#[derive(Debug, Clone)]
pub struct CodexConversationRequest {
    pub thread_id: Option<String>,
    pub retired_thread_id: Option<String>,
    pub instructions: String,
    pub seed_messages: Vec<TurnMessage>,
    pub sync_messages: Vec<TurnMessage>,
    pub canonical_user_message_ids: Vec<String>,
    pub user_message_id: String,
    pub user_message: String,
    pub output: TurnOutput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexConversationResponse {
    pub text: String,
    pub thread_id: String,
    pub retired_thread_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenAiModelOption {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub is_default: bool,
    pub supported_reasoning_efforts: Vec<OpenAiReasoningEffortOption>,
    pub default_reasoning_effort: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenAiReasoningEffortOption {
    pub id: String,
    pub description: String,
}

impl CodexInference {
    pub fn new(app_data_dir: PathBuf, selection: Option<OpenAiSelection>) -> Self {
        Self {
            inner: Arc::new(CodexInferenceInner {
                app_data_dir,
                runtime: AsyncMutex::new(None),
                status: Arc::new(Mutex::new(signed_out_state())),
                selection: Mutex::new(selection),
                model_catalog_refresh: AsyncMutex::new(()),
                login_id: Mutex::new(None),
                #[cfg(test)]
                test_overrides: Vec::new(),
            }),
        }
    }

    async fn runtime(&self) -> Result<Arc<CodexRuntime>> {
        let mut runtime = self.inner.runtime.lock().await;
        if let Some(runtime) = runtime.as_ref() {
            return Ok(Arc::clone(runtime));
        }
        let started = self
            .start_runtime()
            .await
            .map(Arc::new)
            .inspect_err(|error| {
                self.set_error(&error.to_string());
            })?;
        *runtime = Some(Arc::clone(&started));
        Ok(started)
    }

    async fn start_runtime(&self) -> Result<CodexRuntime> {
        let codex_home = self.inner.app_data_dir.join("codex");
        let cwd = self.inner.app_data_dir.join("codex-workspace");
        std::fs::create_dir_all(&codex_home)?;
        std::fs::create_dir_all(&cwd)?;

        let mut cli_overrides = contained_config_overrides();
        #[cfg(test)]
        cli_overrides.extend(self.inner.test_overrides.clone());
        if !cfg!(debug_assertions) {
            cli_overrides.retain(|(key, _)| key != "cli_auth_credentials_store");
            cli_overrides.push((
                "cli_auth_credentials_store".into(),
                TomlValue::String("keyring".into()),
            ));
        }
        let loader_overrides = LoaderOverrides {
            ignore_user_config: true,
            ignore_project_config: true,
            ignore_user_and_project_exec_policy_rules: true,
            ..LoaderOverrides::default()
        };
        let cloud_config_bundle = CloudConfigBundleLoader::default();
        let config = ConfigBuilder::default()
            .codex_home(codex_home)
            .fallback_cwd(Some(cwd.clone()))
            .cli_overrides(cli_overrides.clone())
            .loader_overrides(loader_overrides.clone())
            .cloud_config_bundle(cloud_config_bundle.clone())
            .build()
            .await
            .context("Failed to initialize Ousia's private Codex configuration.")?;
        let arg0_paths = Arg0DispatchPaths {
            codex_self_exe: std::env::current_exe().ok(),
            ..Arg0DispatchPaths::default()
        };
        let runtime_paths = ExecServerRuntimeOptions::from_optional_paths(
            arg0_paths.codex_self_exe.clone(),
            arg0_paths.codex_linux_sandbox_exe.clone(),
        )?;
        let state_db = codex_core::init_state_db(&config).await;
        let environment_manager = EnvironmentManager::from_codex_home(
            config.codex_home.clone(),
            Some(runtime_paths),
            config.http_client_factory(),
        )
        .await
        .context("Failed to initialize the embedded Codex environment.")?;
        let config_warnings = config
            .startup_warnings
            .iter()
            .map(
                |warning| codex_app_server_protocol::ConfigWarningNotification {
                    summary: warning.clone(),
                    details: None,
                    path: None,
                    range: None,
                },
            )
            .collect();
        let mut client = InProcessAppServerClient::start(InProcessClientStartArgs {
            required_human_approval: false,
            arg0_paths,
            config: Arc::new(config),
            cli_overrides,
            loader_overrides,
            strict_config: false,
            cloud_config_bundle,
            embedded_network_policy: Default::default(),
            feedback: CodexFeedback::new(),
            log_db: None,
            state_db,
            environment_manager: Arc::new(environment_manager),
            config_warnings,
            session_source: SessionSource::Custom(CLIENT_NAME.to_string()),
            enable_codex_api_key_env: false,
            client_name: CLIENT_NAME.to_string(),
            client_version: env!("CARGO_PKG_VERSION").to_string(),
            experimental_api: true,
            mcp_server_openai_form_elicitation: false,
            opt_out_notification_methods: Vec::new(),
            channel_capacity: DEFAULT_IN_PROCESS_CHANNEL_CAPACITY,
        })
        .await
        .context("Failed to start the embedded Codex app-server.")?;

        let requests = client.request_handle();
        let (events, _) = broadcast::channel(EVENT_CAPACITY);
        let (shutdown_tx, mut shutdown_rx) = oneshot::channel();
        let event_status = Arc::clone(&self.inner.status);
        let event_sender = events.clone();
        let event_task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => break,
                    event = client.next_event() => {
                        let Some(event) = event else { break };
                        match event {
                            InProcessServerEvent::ServerNotification(notification) => {
                                update_status_from_notification(&event_status, &notification);
                                let _ = event_sender.send(*notification);
                            }
                            InProcessServerEvent::ServerRequest(request) => {
                                let _ = client.reject_server_request(
                                    request.id().clone(),
                                    JSONRPCErrorError {
                                        code: -32601,
                                        message: "Ousia does not support client-side tool calls or interactive requests.".to_string(),
                                        data: None,
                                    },
                                ).await;
                            }
                            InProcessServerEvent::Lagged { .. } => {}
                        }
                    }
                }
            }
            let _ = client.shutdown().await;
        });

        Ok(CodexRuntime {
            requests,
            events,
            shutdown_tx: Mutex::new(Some(shutdown_tx)),
            event_task: Mutex::new(Some(event_task)),
            cwd,
        })
    }

    pub fn state(&self) -> InferenceState {
        self.inner
            .status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub async fn executor(&self) -> Result<CodexExecutor> {
        let selection = self
            .selection()
            .ok_or_else(|| anyhow!("Choose an OpenAI model and reasoning depth in Settings."))?;
        selection.validate(&self.list_models().await?)?;
        Ok(CodexExecutor {
            inference: self.clone(),
            model: selection.model,
            reasoning_effort: selection.reasoning_effort,
        })
    }

    pub fn selection(&self) -> Option<OpenAiSelection> {
        self.inner
            .selection
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// Hosts validate and persist the complete pair before publishing it here.
    pub fn restore_selection(&self, selection: Option<OpenAiSelection>) {
        *self
            .inner
            .selection
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = selection;
    }

    pub async fn start_login(&self) -> Result<String> {
        let response: LoginAccountResponse = self
            .request(ClientRequest::LoginAccount {
                request_id: request_id(),
                params: LoginAccountParams::Chatgpt {
                    codex_streamlined_login: false,
                    use_hosted_login_success_page: true,
                    app_brand: None,
                },
            })
            .await?;
        let LoginAccountResponse::Chatgpt { login_id, auth_url } = response else {
            return Err(anyhow!("Codex returned an unexpected login method."));
        };
        *self
            .inner
            .login_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(login_id);
        self.set_status(InferenceReadiness::SigningIn);
        Ok(auth_url)
    }

    pub async fn cancel_login(&self) {
        let login_id = self
            .inner
            .login_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        let Some(login_id) = login_id else { return };
        if let Ok(runtime) = self.runtime().await {
            let _: Result<codex_app_server_protocol::CancelLoginAccountResponse, _> = runtime
                .requests
                .request_typed(ClientRequest::CancelLoginAccount {
                    request_id: request_id(),
                    params: CancelLoginAccountParams { login_id },
                })
                .await;
        }
        self.set_status(InferenceReadiness::SignedOut);
    }

    pub async fn delete_thread(&self, thread_id: &str) -> Result<()> {
        let _: ThreadDeleteResponse = self
            .request(ClientRequest::ThreadDelete {
                request_id: request_id(),
                params: ThreadDeleteParams {
                    thread_id: thread_id.to_string(),
                    saved_side_chat_ids: None,
                },
            })
            .await?;
        Ok(())
    }

    pub async fn sign_out(&self) -> Result<()> {
        let _: codex_app_server_protocol::LogoutAccountResponse = self
            .request(ClientRequest::LogoutAccount {
                request_id: request_id(),
                params: None,
            })
            .await?;
        self.set_status(InferenceReadiness::SignedOut);
        Ok(())
    }

    pub async fn shutdown(&self) {
        let Some(runtime) = self.inner.runtime.lock().await.take() else {
            return;
        };
        if let Some(shutdown_tx) = runtime
            .shutdown_tx
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            let _ = shutdown_tx.send(());
        }
        let task = runtime
            .event_task
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(mut task) = task {
            if timeout(SHUTDOWN_TIMEOUT, &mut task).await.is_err() {
                task.abort();
                let _ = task.await;
            }
        }
        self.set_status(InferenceReadiness::SignedOut);
    }

    pub async fn refresh_state(&self) {
        let response = self.account_response(false).await;
        match response {
            Ok(GetAccountResponse {
                account: Some(Account::Chatgpt { email, .. }),
                ..
            }) => {
                self.set_ready_state(
                    email.as_deref(),
                    self.selection().as_ref().map_or("", |s| &s.model),
                );
            }
            Ok(_) => {
                self.set_status(InferenceReadiness::SignedOut);
            }
            Err(error) => self.set_error(&error.to_string()),
        }
    }

    async fn read_account(&self, refresh_token: bool) -> Result<Account> {
        self.account_response(refresh_token)
            .await?
            .account
            .ok_or_else(|| anyhow!("Sign in with ChatGPT to use OpenAI."))
    }

    async fn account_response(&self, refresh_token: bool) -> Result<GetAccountResponse> {
        self.request(ClientRequest::GetAccount {
            request_id: request_id(),
            params: GetAccountParams { refresh_token },
        })
        .await
    }

    async fn request<T>(&self, request: ClientRequest) -> Result<T>
    where
        T: serde::de::DeserializeOwned,
    {
        self.runtime()
            .await?
            .requests
            .request_typed(request)
            .await
            .map_err(|error| anyhow!(error))
    }

    fn set_ready_state(&self, email: Option<&str>, model: &str) {
        *self
            .inner
            .status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = InferenceState {
            label: LABEL.to_string(),
            readiness: InferenceReadiness::Ready,
            account_email: email.map(str::to_string),
            model: (!model.is_empty()).then(|| model.to_string()),
            error: None,
            last_checked_at: paths::now_iso(),
        };
    }

    fn set_status(&self, readiness: InferenceReadiness) {
        self.replace_status(readiness, None);
    }

    fn set_error(&self, error: &str) {
        self.replace_status(InferenceReadiness::Error, Some(error.to_string()));
    }

    fn replace_status(&self, readiness: InferenceReadiness, error: Option<String>) {
        let model = matches!(
            readiness,
            InferenceReadiness::Ready | InferenceReadiness::Error
        )
        .then(|| self.selection().map(|s| s.model))
        .flatten();
        *self
            .inner
            .status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = InferenceState {
            label: LABEL.to_string(),
            readiness,
            account_email: None,
            model,
            error,
            last_checked_at: paths::now_iso(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn construction_leaves_the_runtime_unstarted() {
        let app_data_dir = std::env::temp_dir().join(format!("ousia-codex-{}", Uuid::new_v4()));
        let inference = CodexInference::new(app_data_dir.clone(), None);

        assert!(inference.inner.runtime.lock().await.is_none());
        assert!(!app_data_dir.exists());
    }

    #[test]
    #[ignore = "starts the full embedded Codex runtime"]
    fn concurrent_callers_share_one_contained_runtime() -> Result<()> {
        let runtime = crate::async_runtime()?;
        let result = runtime.block_on(runtime.spawn(Box::pin(contained_runtime_smoke())))?;
        runtime.shutdown_timeout(Duration::from_secs(5));
        result
    }

    async fn contained_runtime_smoke() -> Result<()> {
        let app_data_dir = std::env::temp_dir().join(format!("ousia-codex-{}", Uuid::new_v4()));
        let inference = CodexInference::new(app_data_dir.clone(), None);
        let (first, second) = tokio::join!(inference.runtime(), inference.runtime());

        assert!(Arc::ptr_eq(&first?, &second?));
        assert!(app_data_dir.join("codex").is_dir());
        assert!(app_data_dir.join("codex-workspace").is_dir());
        let _: codex_app_server_protocol::ConfigRequirementsReadResponse = timeout(
            Duration::from_secs(5),
            inference.request(ClientRequest::ConfigRequirementsRead {
                request_id: request_id(),
                params: None,
            }),
        )
        .await
        .expect("typed request should resolve")?;
        timeout(Duration::from_secs(5), inference.refresh_state())
            .await
            .expect("account state should resolve");
        assert_eq!(inference.state().readiness, InferenceReadiness::SignedOut);

        timeout(Duration::from_secs(5), inference.shutdown())
            .await
            .expect("runtime shutdown should resolve");
        std::fs::remove_dir_all(app_data_dir)?;
        Ok(())
    }

    #[test]
    fn account_notifications_update_only_public_readiness() {
        let status = Arc::new(Mutex::new(signed_out_state()));
        update_status_from_notification(
            &status,
            &ServerNotification::AccountUpdated(
                codex_app_server_protocol::AccountUpdatedNotification {
                    auth_mode: Some(codex_app_server_protocol::AuthMode::Chatgpt),
                    plan_type: None,
                    reason: None,
                },
            ),
        );
        assert_eq!(status.lock().unwrap().readiness, InferenceReadiness::Ready);

        update_status_from_notification(
            &status,
            &ServerNotification::AccountUpdated(
                codex_app_server_protocol::AccountUpdatedNotification {
                    auth_mode: None,
                    plan_type: None,
                    reason: None,
                },
            ),
        );
        let signed_out = status.lock().unwrap();
        assert_eq!(signed_out.readiness, InferenceReadiness::SignedOut);
        assert_eq!(signed_out.account_email, None);
        assert_eq!(signed_out.model, None);
        assert_eq!(signed_out.error, None);
    }

    #[test]
    fn thread_configuration_contains_external_access_on_start_and_resume() {
        let params = contained_thread_params(
            PathBuf::from("/tmp/ousia"),
            "model".to_string(),
            "instructions",
        );
        assert_eq!(params.environments, Some(Vec::new()));
        assert_eq!(params.dynamic_tools, Some(Vec::new()));
        assert_eq!(params.selected_capability_roots, Some(Vec::new()));
        assert_eq!(params.approval_policy, Some(AskForApproval::Never));
        assert_eq!(params.sandbox, Some(SandboxMode::ReadOnly));
        assert_eq!(params.personality, Some(Personality::None));
        for feature in disabled_features() {
            assert_eq!(
                params
                    .config
                    .as_ref()
                    .and_then(|config| config.get(&format!("features.{feature}"))),
                Some(&Value::Bool(false))
            );
        }
        let overrides = contained_config_overrides();
        let resumed = contained_resume_params("thread".into(), "instructions", "model");
        assert_eq!(params.config, resumed.config);
        for capability in [
            "code_mode",
            "code_mode_host",
            "multi_agent",
            "multi_agent_v2",
        ] {
            assert!(!disabled_features().contains(&capability));
        }
        assert!(overrides.contains(&(
            "web_search".to_string(),
            TomlValue::String("disabled".to_string())
        )));
        assert_eq!(
            contained_thread_config().get("web_search"),
            Some(&Value::String("disabled".to_string()))
        );
        assert!(overrides.contains(&(
            "skills.bundled.enabled".to_string(),
            TomlValue::Boolean(false)
        )));
        assert!(overrides.contains(&(
            "skills.include_instructions".to_string(),
            TomlValue::Boolean(false)
        )));
    }

    #[test]
    fn response_history_preserves_roles() {
        assert_eq!(
            response_item(&TurnMessage::user("question"))["role"],
            "user"
        );
        assert_eq!(
            response_item(&TurnMessage::assistant("answer"))["role"],
            "assistant"
        );
    }

    #[test]
    fn schema_normalization_removes_unsupported_validation_keywords() {
        let schema = json!({
            "type": "object",
            "properties": {"answer": {"type": "string", "minLength": 1}},
            "required": ["answer"],
            "additionalProperties": false
        });
        let normalized = openai_json_schema(&schema);
        assert!(normalized["properties"]["answer"]
            .get("minLength")
            .is_none());
    }
}
