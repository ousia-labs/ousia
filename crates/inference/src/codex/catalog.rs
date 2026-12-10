use anyhow::{anyhow, Result};
use codex_app_server_protocol::{ClientRequest, ModelListParams, ModelListResponse};

use super::{
    request_id, CodexInference, OpenAiCatalog, OpenAiModelOption, OpenAiReasoningEffortOption,
};

impl CodexInference {
    pub async fn refresh_catalog(&self) -> OpenAiCatalog {
        match self.list_models().await {
            Ok(models) => OpenAiCatalog::new(models, self.selection()),
            Err(error) => OpenAiCatalog::failed(self.selection(), error.to_string()),
        }
    }

    pub async fn list_models(&self) -> Result<Vec<OpenAiModelOption>> {
        let _refresh = self.inner.model_catalog_refresh.lock().await;
        let account = self.read_account(false).await?;
        let codex_app_server_protocol::Account::Chatgpt { email, .. } = account else {
            return Err(anyhow!("Sign in with ChatGPT to use OpenAI."));
        };
        // Codex owns account identity, cache invalidation and online refresh.
        // No app TTL: each explicit read asks the running app-server.
        let models = self.models().await?;
        self.set_ready_state(
            email.as_deref(),
            self.selection().as_ref().map_or("", |s| &s.model),
        );
        Ok(models)
    }

    pub(super) async fn models(&self) -> Result<Vec<OpenAiModelOption>> {
        let mut cursor = None;
        let mut models = Vec::new();
        let mut seen_cursors = std::collections::HashSet::new();
        loop {
            let response: ModelListResponse = self
                .request(ClientRequest::ModelList {
                    request_id: request_id(),
                    params: ModelListParams {
                        model_provider: None,
                        cursor,
                        limit: Some(100),
                        include_hidden: Some(false),
                    },
                })
                .await?;
            models.extend(
                response
                    .data
                    .into_iter()
                    .filter(|model| !model.hidden)
                    .map(|model| OpenAiModelOption {
                        id: model.model,
                        display_name: model.display_name,
                        description: model.description,
                        is_default: model.is_default,
                        default_reasoning_effort: model
                            .default_reasoning_effort
                            .as_str()
                            .to_string(),
                        supported_reasoning_efforts: model
                            .supported_reasoning_efforts
                            .into_iter()
                            .map(|effort| OpenAiReasoningEffortOption {
                                id: effort.reasoning_effort.as_str().to_string(),
                                description: effort.description,
                            })
                            .collect(),
                    }),
            );
            cursor = response.next_cursor;
            match &cursor {
                None => return Ok(models),
                Some(next) if !seen_cursors.insert(next.clone()) => {
                    return Err(anyhow!("Codex returned a repeated model-list cursor."))
                }
                Some(_) => {}
            }
        }
    }
}
