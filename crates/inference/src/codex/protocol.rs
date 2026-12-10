use super::*;

pub(super) fn contained_thread_params(
    cwd: PathBuf,
    model: String,
    instructions: &str,
) -> ThreadStartParams {
    ThreadStartParams {
        model: Some(model),
        cwd: Some(cwd.to_string_lossy().into_owned()),
        approval_policy: Some(AskForApproval::Never),
        sandbox: Some(SandboxMode::ReadOnly),
        config: Some(contained_thread_config()),
        base_instructions: Some(BASE_INSTRUCTIONS.to_string()),
        developer_instructions: Some(instructions.to_string()),
        personality: Some(Personality::None),
        ephemeral: Some(false),
        environments: Some(Vec::new()),
        dynamic_tools: Some(Vec::new()),
        selected_capability_roots: Some(Vec::new()),
        ..ThreadStartParams::default()
    }
}

pub(super) fn contained_resume_params(
    thread_id: String,
    instructions: &str,
    model: &str,
) -> ThreadResumeParams {
    ThreadResumeParams {
        thread_id,
        model: Some(model.to_string()),
        approval_policy: Some(AskForApproval::Never),
        sandbox: Some(SandboxMode::ReadOnly),
        config: Some(contained_thread_config()),
        base_instructions: Some(BASE_INSTRUCTIONS.to_string()),
        developer_instructions: Some(instructions.to_string()),
        personality: Some(Personality::None),
        exclude_turns: true,
        ..ThreadResumeParams::default()
    }
}

pub(super) fn contained_config_overrides() -> Vec<(String, TomlValue)> {
    let mut overrides = vec![(
        "cli_auth_credentials_store".to_string(),
        TomlValue::String("file".to_string()),
    )];
    for feature in disabled_features() {
        overrides.push((format!("features.{feature}"), TomlValue::Boolean(false)));
    }
    overrides.push((
        "web_search".to_string(),
        TomlValue::String("disabled".to_string()),
    ));
    overrides.push((
        "tools.experimental_request_user_input.enabled".to_string(),
        TomlValue::Boolean(false),
    ));
    overrides.push((
        "tools.update_plan.enabled".to_string(),
        TomlValue::Boolean(false),
    ));
    overrides.push((
        "skills.bundled.enabled".to_string(),
        TomlValue::Boolean(false),
    ));
    overrides.push((
        "skills.include_instructions".to_string(),
        TomlValue::Boolean(false),
    ));
    overrides
}

pub(super) fn contained_thread_config() -> HashMap<String, Value> {
    disabled_features()
        .iter()
        .map(|feature| (format!("features.{feature}"), Value::Bool(false)))
        .chain([
            (
                "web_search".to_string(),
                Value::String("disabled".to_string()),
            ),
            (
                "tools.experimental_request_user_input.enabled".to_string(),
                Value::Bool(false),
            ),
            ("tools.update_plan.enabled".to_string(), Value::Bool(false)),
        ])
        .collect()
}

pub(super) fn disabled_features() -> &'static [&'static str] {
    &[
        "apps",
        "artifact",
        "auth_elicitation",
        "browser_use",
        "browser_use_external",
        "browser_use_full_cdp_access",
        "computer_use",
        "current_time_reminder",
        "deferred_executor",
        "enable_mcp_apps",
        "goals",
        "hooks",
        "image_generation",
        "in_app_browser",
        "in_app_chat",
        "in_app_dictation",
        "in_app_local_automation",
        "in_app_updates",
        "memories",
        "plugins",
        "remote_plugin",
        "request_permissions_tool",
        "shell_tool",
        "skill_mcp_dependency_install",
        "skill_search",
        "sleep_tool",
        "standalone_web_search",
        "token_budget",
        "tool_call_mcp_elicitation",
        "tool_suggest",
        "unified_exec",
        "view_image",
        "workspace_dependencies",
    ]
}

pub(super) fn completed_text(notification: TurnCompletedNotification) -> Result<String> {
    if notification.turn.status != TurnStatus::Completed {
        return Err(notification
            .turn
            .error
            .map(|error| anyhow!(error.to_string()))
            .unwrap_or_else(|| anyhow!("OpenAI inference did not complete.")));
    }
    let text = notification
        .turn
        .items
        .iter()
        .rev()
        .find_map(|item| match &item.payload {
            codex_app_server_protocol::ThreadItemPayload::AgentMessage { text, phase, .. }
                if !matches!(
                    phase,
                    Some(codex_protocol::models::MessagePhase::Commentary)
                ) =>
            {
                Some(text.trim().to_string())
            }
            _ => None,
        })
        .filter(|text| !text.is_empty())
        .ok_or_else(|| anyhow!("OpenAI returned an empty response."))?;
    Ok(text)
}

pub(super) fn response_item(message: &TurnMessage) -> Value {
    let (role, content_type) = match message.role {
        TurnRole::User => ("user", "input_text"),
        TurnRole::Assistant => ("assistant", "output_text"),
    };
    json!({
        "type": "message",
        "role": role,
        "content": [{"type": content_type, "text": message.content}],
    })
}

pub(super) fn codex_reasoning_effort_from_id(effort: &str) -> CodexReasoningEffort {
    match effort {
        "none" => CodexReasoningEffort::None,
        "minimal" => CodexReasoningEffort::Minimal,
        "low" => CodexReasoningEffort::Low,
        "medium" => CodexReasoningEffort::Medium,
        "high" => CodexReasoningEffort::High,
        "xhigh" => CodexReasoningEffort::XHigh,
        "max" => CodexReasoningEffort::Max,
        "ultra" => CodexReasoningEffort::Ultra,
        "persistent" => CodexReasoningEffort::Persistent,
        custom => CodexReasoningEffort::Custom(custom.to_string()),
    }
}

pub(super) fn validate_request(request: &TurnRequest) -> Result<()> {
    if request.instructions.trim().is_empty() {
        return Err(anyhow!("OpenAI inference instructions cannot be empty."));
    }
    if request.messages.is_empty()
        || request
            .messages
            .iter()
            .any(|message| message.content.trim().is_empty())
    {
        return Err(anyhow!(
            "OpenAI inference requires at least one non-empty message."
        ));
    }
    if request.max_output_tokens == 0 {
        return Err(anyhow!(
            "OpenAI inference output token limit must be positive."
        ));
    }
    Ok(())
}

pub(super) use crate::json_schema::openai_json_schema;

pub(super) fn request_id() -> RequestId {
    RequestId::Integer(NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed))
}

pub(super) fn signed_out_state() -> InferenceState {
    InferenceState {
        label: LABEL.to_string(),
        readiness: InferenceReadiness::SignedOut,
        account_email: None,
        model: None,
        error: None,
        last_checked_at: paths::now_iso(),
    }
}

pub(super) fn update_status_from_notification(
    status: &Arc<Mutex<InferenceState>>,
    notification: &ServerNotification,
) {
    let next = match notification {
        ServerNotification::AccountLoginCompleted(notification) => Some(if notification.success {
            (InferenceReadiness::Ready, None)
        } else {
            (InferenceReadiness::Error, notification.error.clone())
        }),
        ServerNotification::AccountUpdated(notification) => {
            Some(if notification.auth_mode.is_some() {
                (InferenceReadiness::Ready, None)
            } else {
                (InferenceReadiness::SignedOut, None)
            })
        }
        _ => None,
    };
    if let Some((readiness, error)) = next {
        *status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = InferenceState {
            label: LABEL.to_string(),
            readiness,
            account_email: None,
            model: None,
            error,
            last_checked_at: paths::now_iso(),
        };
    }
}
