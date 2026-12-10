use super::*;
use anyhow::ensure;
use rusqlite::Transaction;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct BundledAnalysis {
    format_version: u32,
    analysis_version: u32,
    pub title: String,
    pub content: String,
    provenance: InferenceProvenance,
    language: AppLanguage,
    assessment: Assessment,
    document_analysis: DocumentAnalysis,
    overview: String,
    guided_opening: String,
    argument_analysis: DocumentArgumentAnalysis,
    expression_findings: Vec<ExpressionFinding>,
    feedback: Vec<StoredFeedbackItem>,
}

impl BundledAnalysis {
    pub fn read(json: &str) -> Result<Self> {
        let bundle: Self = serde_json::from_str(json)?;
        ensure!(
            bundle.format_version == 1,
            "Unsupported welcome bundle format."
        );
        ensure!(
            bundle.analysis_version == CURRENT_ANALYSIS_VERSION,
            "Welcome analysis needs updating."
        );
        document::validated_document_title(&bundle.title)?;
        ensure!(
            !bundle.title.trim().is_empty() && !bundle.content.trim().is_empty(),
            "Welcome document is empty."
        );
        ensure!(
            store::assessment_is_complete(&bundle.assessment),
            "Welcome assessment is incomplete."
        );
        bundle.argument_analysis.validate(&bundle.content)?;
        ensure!(
            !bundle.overview.trim().is_empty() && !bundle.guided_opening.trim().is_empty(),
            "Welcome openings are missing."
        );
        paragraph_links::resolve_paragraph_links(
            &bundle.overview,
            &bundle.content,
            &paths::draft_hash(&bundle.content),
        )?;
        persistence::validate_feedback_anchors(&bundle.content, &bundle.feedback)?;
        for entry in &bundle.feedback {
            persistence::validate_feedback_kind(&entry.item)?;
        }
        Ok(bundle)
    }

    pub fn persist(
        self,
        transaction: &Transaction<'_>,
        document_id: &str,
        now: &str,
    ) -> Result<()> {
        let snapshot_id = format!("AN{}", Uuid::new_v4().simple());
        let feedback = self
            .feedback
            .into_iter()
            .enumerate()
            .map(|(index, mut entry)| {
                entry.item.id = format!("{snapshot_id}:welcome:{}", index + 1);
                entry.item.snapshot_id = snapshot_id.clone();
                entry.item.created_at = now.to_string();
                entry.item.updated_at = now.to_string();
                entry.item.status = FeedbackStatus::Active;
                entry.item.dependencies = entry.dependencies.clone();
                entry
            })
            .collect();
        let pending = PendingAnalysisSnapshot {
            id: snapshot_id,
            document_id: document_id.to_string(),
            draft_hash: paths::draft_hash(&self.content),
            source_text: self.content,
            assessment_run_id: format!("AR{}", Uuid::new_v4().simple()),
            payload: CurrentAnalysisPayload {
                version: CURRENT_ANALYSIS_VERSION,
                source_title: self.title,
                overview: Some(self.overview),
                guided_opening: Some(self.guided_opening),
                argument_analysis: self.argument_analysis,
                expression_findings: self.expression_findings,
                cause_assessments: self.assessment.lenses.clone(),
                raw_argument_response: String::new(),
                raw_diagnostic_response: String::new(),
                raw_expression_response: String::new(),
            },
            assessment: self.assessment,
            assessment_raw_response: String::new(),
            provenance: self.provenance,
            language: self.language,
            document_analysis: self.document_analysis,
            feedback,
            perspective_changes: PerspectiveChanges::all_changed(),
            created_at: now.to_string(),
        };
        persistence::persist_snapshot_in_transaction(transaction, &pending)
    }
}
