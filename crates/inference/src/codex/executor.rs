use super::*;
use crate::{recording, Cancellation, Cancelled};

impl CodexExecutor {
    pub async fn complete_managed_conversation(
        &self,
        request: crate::ConversationTurnRequest,
        cancellation: Option<&Cancellation>,
    ) -> Result<crate::ConversationTurnResponse> {
        let response = self
            .complete_conversation(
                CodexConversationRequest {
                    thread_id: request.thread_id,
                    retired_thread_id: request.retired_thread_id,
                    instructions: request.instructions,
                    seed_messages: request.seed_messages,
                    sync_messages: request.sync_messages,
                    canonical_user_message_ids: request.canonical_user_message_ids,
                    user_message_id: request.user_message_id,
                    user_message: request.user_message,
                    output: request.output,
                },
                cancellation,
            )
            .await?;
        Ok(crate::ConversationTurnResponse {
            text: response.text,
            provider_thread_id: Some(response.thread_id),
            retired_provider_thread_id: response.retired_thread_id,
        })
    }

    pub fn provenance(&self) -> InferenceProvenance {
        InferenceProvenance {
            provider: InferenceProviderId::OpenAi,
            model: self.model(),
        }
    }

    fn model(&self) -> String {
        self.model.clone()
    }

    pub async fn complete_with_recording(
        &self,
        request: TurnRequest,
        cancellation: Option<&Cancellation>,
        recording: Option<crate::EventRecorder>,
    ) -> Result<TurnResponse> {
        let recording = recording.map(recording::CodexTurnRecorder::new);
        if let Some(cancellation) = cancellation {
            cancellation.check()?;
        }
        validate_request(&request)?;
        let (last, history) = request
            .messages
            .split_last()
            .ok_or_else(|| anyhow!("OpenAI inference requires a user message."))?;
        if last.role != TurnRole::User {
            return Err(anyhow!("OpenAI inference must end with a user message."));
        }
        // Upstream cannot delete ephemeral threads or their agent graph. Use a
        // private disposable thread so every exit can stop and remove the tree.
        let thread_id = self
            .start_thread(&request.instructions, recording.as_ref())
            .await?;
        let result = async {
            if let Some(cancellation) = cancellation {
                cancellation.check()?;
            }
            self.inject_messages(&thread_id, history).await?;
            if let Some(recording) = &recording {
                recording.event("thread/context", json!({
                    "threadId": thread_id, "injectedHistoryMessages": history.len(),
                    "requestedMaxOutputTokens": request.max_output_tokens,
                    "outputBudgetForwarded": false,
                    "note": "The Ousia output budget is not passed to Codex turn/start. The provider controls the actual limit.",
                }));
            }
            self.run_turn(
                &thread_id,
                None,
                &last.content,
                &request.output,
                cancellation,
                recording.as_ref(),
            )
            .await
        }.await;
        let cleanup = self.delete_thread(&thread_id).await;
        if let Some(recording) = &recording {
            recording.event(
                "thread/delete",
                json!({
                    "threadId": thread_id, "deleted": cleanup.is_ok(),
                    "error": cleanup.as_ref().err().map(ToString::to_string),
                }),
            );
        }
        if let Err(error) = cleanup {
            if let Some(cancellation) = cancellation {
                cancellation.record_interruption_error(error.to_string());
            }
            return match result {
                Err(turn_error) => {
                    Err(turn_error.context(format!("Analysis thread cleanup failed: {error}")))
                }
                Ok(_) => Err(error.context("Analysis thread cleanup failed")),
            };
        }
        result.map(|text| TurnResponse { text })
    }

    pub async fn complete_conversation(
        &self,
        request: CodexConversationRequest,
        cancellation: Option<&Cancellation>,
    ) -> Result<CodexConversationResponse> {
        if let Some(cancellation) = cancellation {
            cancellation.check()?;
        }
        if request.instructions.trim().is_empty() || request.user_message.trim().is_empty() {
            return Err(anyhow!("OpenAI conversation input cannot be empty."));
        }
        let mut retired_thread_id = request.retired_thread_id;
        let thread_id = if let Some(thread_id) = request.thread_id {
            let model = self.model();
            let resumed: Result<ThreadResumeResponse> = self
                .inference
                .request(ClientRequest::ThreadResume {
                    request_id: request_id(),
                    params: contained_resume_params(
                        thread_id.clone(),
                        &request.instructions,
                        &model,
                    ),
                })
                .await;
            match resumed {
                Ok(_)
                    if !self
                        .thread_has_divergent_user(&thread_id, &request.canonical_user_message_ids)
                        .await
                        .unwrap_or(true) =>
                {
                    self.inject_messages(&thread_id, &request.sync_messages)
                        .await?;
                    thread_id
                }
                Ok(_) | Err(_) => {
                    retired_thread_id = Some(thread_id);
                    let replacement = self.start_thread(&request.instructions, None).await?;
                    self.inject_messages(&replacement, &request.seed_messages)
                        .await?;
                    replacement
                }
            }
        } else {
            let thread_id = self.start_thread(&request.instructions, None).await?;
            self.inject_messages(&thread_id, &request.seed_messages)
                .await?;
            thread_id
        };
        let text = self
            .run_turn(
                &thread_id,
                Some(request.user_message_id),
                &request.user_message,
                &request.output,
                cancellation,
                None,
            )
            .await;
        let text = match text {
            Ok(text) => text,
            Err(error) => {
                // Rebuild from SQLite after an interrupted provider-only turn.
                let _ = self.delete_thread(&thread_id).await;
                return Err(error);
            }
        };
        Ok(CodexConversationResponse {
            text,
            thread_id,
            retired_thread_id,
        })
    }

    pub async fn delete_thread(&self, thread_id: &str) -> Result<()> {
        self.inference.delete_thread(thread_id).await
    }

    async fn thread_has_divergent_user(
        &self,
        thread_id: &str,
        canonical_user_message_ids: &[String],
    ) -> Result<bool> {
        let mut cursor = None;
        loop {
            let response: ThreadItemsListResponse = self
                .inference
                .request(ClientRequest::ThreadItemsList {
                    request_id: request_id(),
                    params: ThreadItemsListParams {
                        thread_id: thread_id.to_string(),
                        turn_id: None,
                        cursor,
                        limit: Some(100),
                        sort_direction: None,
                        defer_output: None,
                    },
                })
                .await?;
            if response.data.iter().any(|entry| {
                matches!(
                    &entry.item.payload,
                    codex_app_server_protocol::ThreadItemPayload::UserMessage {
                        client_id: Some(client_id),
                        ..
                    } if !canonical_user_message_ids.contains(client_id)
                )
            }) {
                return Ok(true);
            }
            cursor = response.next_cursor.map(ThreadItemsListCursor::Opaque);
            if cursor.is_none() {
                return Ok(false);
            }
        }
    }

    async fn start_thread(
        &self,
        instructions: &str,
        recording: Option<&recording::CodexTurnRecorder>,
    ) -> Result<String> {
        let runtime = self.inference.runtime().await?;
        let model = self.model();
        let id = request_id();
        let params = contained_thread_params(runtime.cwd.clone(), model, instructions);
        if let Some(recording) = recording {
            recording.event(
                "thread/start/request",
                json!({
                    "requestId": id, "model": params.model, "ephemeral": params.ephemeral,
                    "baseInstructions": params.base_instructions,
                    "developerInstructions": params.developer_instructions,
                    "approvalPolicy": params.approval_policy, "sandbox": params.sandbox,
                    "personality": params.personality, "dynamicTools": params.dynamic_tools,
                    "environments": params.environments, "featureOverrides": params.config,
                }),
            );
        }
        let response: ThreadStartResponse = self
            .inference
            .request(ClientRequest::ThreadStart {
                request_id: id.clone(),
                params,
            })
            .await?;
        if let Some(recording) = recording {
            recording.event("thread/start/response", json!({
                "requestId": id, "threadId": response.thread.id,
                "model": response.model, "modelProvider": response.model_provider,
                "serviceTier": response.service_tier, "reasoningEffort": response.reasoning_effort,
            }));
        }
        anyhow::ensure!(
            response.model == self.model,
            "Codex selected a different model. Choose a supported model in Settings."
        );
        Ok(response.thread.id)
    }

    async fn inject_messages(&self, thread_id: &str, messages: &[TurnMessage]) -> Result<()> {
        if messages.is_empty() {
            return Ok(());
        }
        let items = messages.iter().map(response_item).collect();
        let _: ThreadInjectItemsResponse = self
            .inference
            .request(ClientRequest::ThreadInjectItems {
                request_id: request_id(),
                params: ThreadInjectItemsParams {
                    thread_id: thread_id.to_string(),
                    items,
                },
            })
            .await?;
        Ok(())
    }

    pub fn configured_reasoning_effort(&self) -> String {
        self.reasoning_effort.clone()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn run_turn(
        &self,
        thread_id: &str,
        client_user_message_id: Option<String>,
        user_message: &str,
        output: &TurnOutput,
        cancellation: Option<&Cancellation>,
        recording: Option<&recording::CodexTurnRecorder>,
    ) -> Result<String> {
        let runtime = self.inference.runtime().await?;
        if let Some(cancellation) = cancellation {
            cancellation.check()?;
        }
        let mut events = runtime.events.subscribe();
        let requested_model = self.model();
        let reasoning_effort = codex_reasoning_effort_from_id(&self.reasoning_effort);
        let id = request_id();
        let params = TurnStartParams {
            thread_id: thread_id.to_string(),
            client_user_message_id,
            input: vec![UserInput::Text {
                text: user_message.to_string(),
                text_elements: Vec::new(),
            }],
            environments: Some(Vec::new()),
            model: Some(requested_model.clone()),
            effort: Some(reasoning_effort),
            personality: Some(Personality::None),
            output_schema: match output {
                TurnOutput::Text => None,
                TurnOutput::JsonSchema { schema } => Some(openai_json_schema(schema)),
            },
            ..TurnStartParams::default()
        };
        if let Some(recording) = recording {
            recording.event(
                "turn/start/request",
                json!({
                    "requestId": id, "threadId": thread_id,
                    "input": params.input, "model": params.model, "effort": params.effort,
                    "personality": params.personality, "outputSchema": params.output_schema,
                    "environments": params.environments,
                }),
            );
        }
        let response: TurnStartResponse = self
            .inference
            .request(ClientRequest::TurnStart {
                request_id: id.clone(),
                params,
            })
            .await?;
        if let Some(recording) = recording {
            recording.event(
                "turn/start/response",
                json!({
                    "requestId": id, "threadId": thread_id,
                    "turn": recording::turn_details(&response.turn),
                }),
            );
        }
        let turn_id = response.turn.id;
        let mut actual_model = requested_model;
        let completion =
            async {
                loop {
                    let event = events.recv().await;
                    if let (Some(recording), Ok(notification)) = (recording, &event) {
                        recording.notification(notification, thread_id, &turn_id);
                    }
                    match event {
                        Ok(ServerNotification::ModelRerouted(notification))
                            if notification.thread_id == thread_id
                                && notification.turn_id == turn_id =>
                        {
                            actual_model = notification.to_model;
                        }
                        Ok(ServerNotification::TurnCompleted(notification))
                            if notification.thread_id == thread_id
                                && notification.turn.id == turn_id =>
                        {
                            return Ok((notification, actual_model))
                        }
                        Ok(_) => {}
                        Err(broadcast::error::RecvError::Lagged(skipped)) => {
                            if let Some(recording) = recording {
                                recording.event("stream/lagged", json!({
                                "threadId": thread_id, "turnId": turn_id, "skipped": skipped,
                            }));
                            }
                            return Err(anyhow!(
                                "OpenAI inference event stream fell behind by {skipped} events."
                            ));
                        }
                        Err(broadcast::error::RecvError::Closed) => {
                            if let Some(recording) = recording {
                                recording.event(
                                    "stream/closed",
                                    json!({"threadId": thread_id, "turnId": turn_id}),
                                );
                            }
                            return Err(anyhow!("The embedded Codex app-server stopped."));
                        }
                    }
                }
            };
        let cancelled = async {
            match cancellation {
                Some(cancellation) => cancellation.cancelled().await,
                None => std::future::pending::<()>().await,
            }
        };
        let result = tokio::select! {
            biased;
            _ = cancelled => {
                if let Some(recording) = recording {
                    recording.event("turn/interrupt/request", json!({"threadId": thread_id, "turnId": turn_id}));
                }
                let interrupted: Result<TurnInterruptResponse> = self.inference.request(ClientRequest::TurnInterrupt {
                    request_id: request_id(),
                    params: TurnInterruptParams {
                        thread_id: thread_id.to_string(), turn_id: turn_id.clone(),
                    },
                }).await;
                if let Some(recording) = recording {
                    recording.event("turn/interrupt/response", json!({
                        "threadId": thread_id, "turnId": turn_id, "acknowledged": interrupted.is_ok(),
                        "error": interrupted.as_ref().err().map(|error| format!("{error:#}")),
                    }));
                }
                if let Err(error) = interrupted {
                    if let Some(cancellation) = cancellation {
                        cancellation.record_interruption_error(error.to_string());
                    }
                }
                return Err(Cancelled.into());
            },
            result = completion => result,
        };
        let completed = result?;
        anyhow::ensure!(completed.1 == self.model, "OpenAI rerouted the turn to a different model. The configured selection was not changed.");
        completed_text(completed.0)
    }
}
