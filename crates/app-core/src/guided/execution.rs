use super::{
    context::{self, PreparedTurn},
    edits,
};
use crate::document::{GuidedDocument, ParagraphReference};
use anyhow::{anyhow, Result};
use ousia_inference::{
    Cancellation, ConversationTurnRequest, ConversationTurnResponse, InferenceProvenance,
    TurnRequest, TurnResponse,
};
use std::future::Future;

pub trait Executor: Sync {
    fn provenance(&self) -> InferenceProvenance;
    fn complete(&self, request: TurnRequest) -> impl Future<Output = Result<TurnResponse>> + Send;
    fn complete_conversation(
        &self,
        request: ConversationTurnRequest,
    ) -> impl Future<Output = Result<ConversationTurnResponse>> + Send;
    fn retire(&self, thread_id: &str) -> impl Future<Output = Result<()>> + Send;
}

pub struct CompletedTurn {
    pub reply: edits::GuidedReply,
    pub after: GuidedDocument,
    pub references: Vec<ParagraphReference>,
    pub provenance: InferenceProvenance,
    pub repaired: bool,
    pub response: ConversationTurnResponse,
}

pub async fn generate(
    executor: &impl Executor,
    prepared: &PreparedTurn,
    cancellation: &Cancellation,
) -> Result<CompletedTurn> {
    cancellation.check()?;
    let mut response = executor
        .complete_conversation(prepared.request.clone())
        .await?;
    let validated = async {
        let mut parsed = edits::parse_reply(&response.text, &prepared.document);
        let mut repaired = false;
        if let Err(error) = &parsed {
            cancellation.check()?;
            let repair = executor
                .complete(context::repair_request(prepared, &response.text, error))
                .await?;
            parsed = edits::parse_reply(&repair.text, &prepared.document);
            response.text = repair.text;
            repaired = true;
        }
        let (reply, after, references) = parsed.map_err(|_| anyhow!("guided.invalidResponse"))?;
        cancellation.check()?;
        Ok::<_, anyhow::Error>((reply, after, references, repaired))
    }
    .await;
    match validated {
        Ok((reply, after, references, repaired)) => Ok(CompletedTurn {
            reply,
            after,
            references,
            repaired,
            response,
            provenance: executor.provenance(),
        }),
        Err(error) => {
            retire(executor, &response, true).await;
            Err(error)
        }
    }
}

async fn retire(executor: &impl Executor, response: &ConversationTurnResponse, current: bool) {
    if current {
        if let Some(id) = &response.provider_thread_id {
            let _ = executor.retire(id).await;
        }
    }
}

pub async fn finish(executor: &impl Executor, turn: &CompletedTurn, published: bool) {
    retire(executor, &turn.response, turn.repaired || !published).await;
    if published {
        if let Some(id) = &turn.response.retired_provider_thread_id {
            let _ = executor.retire(id).await;
        }
    }
}
