use crate::inference::InferenceExecutor;
use ousia_inference::{
    ConversationTurnRequest, ConversationTurnResponse, InferenceProvenance, TurnRequest,
    TurnResponse,
};

impl ousia_app_core::guided::execution::Executor for InferenceExecutor {
    fn provenance(&self) -> InferenceProvenance {
        self.provenance()
    }
    async fn complete(&self, request: TurnRequest) -> anyhow::Result<TurnResponse> {
        self.complete(request).await
    }
    async fn complete_conversation(
        &self,
        request: ConversationTurnRequest,
    ) -> anyhow::Result<ConversationTurnResponse> {
        self.complete_conversation(request).await
    }
    async fn retire(&self, thread_id: &str) -> anyhow::Result<()> {
        self.retire_conversation_thread(thread_id).await
    }
}
