use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

pub(crate) const ANALYSIS_PROGRESS_EVENT: &str = "analysis-progress";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AnalysisProgressStage {
    AssessingPerspectives,
    MappingArgument,
    CheckingFindings,
    ReviewingExpression,
    ComparingAnalyses,
    CreatingOverview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AnalysisProgressState {
    Running,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AnalysisProgress {
    run_id: String,
    document_id: String,
    stage: AnalysisProgressStage,
    stage_index: usize,
    stage_count: usize,
    state: AnalysisProgressState,
    headline: String,
    detail: Option<String>,
}

pub(crate) struct AnalysisProgressReporter {
    app: AppHandle,
    run_id: String,
    document_id: String,
    stages: Vec<AnalysisProgressStage>,
    current: Mutex<Option<AnalysisProgressStage>>,
}

impl AnalysisProgressReporter {
    pub(crate) fn new(
        app: &AppHandle,
        run_id: &str,
        document_id: &str,
        stages: Vec<AnalysisProgressStage>,
    ) -> Self {
        Self {
            app: app.clone(),
            run_id: run_id.to_string(),
            document_id: document_id.to_string(),
            stages,
            current: Mutex::new(None),
        }
    }

    pub(crate) fn start(
        &self,
        stage: AnalysisProgressStage,
        headline: impl Into<String>,
        detail: Option<String>,
    ) {
        *self
            .current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(stage);
        self.emit(
            stage,
            AnalysisProgressState::Running,
            headline.into(),
            detail,
        );
    }

    pub(crate) fn complete(
        &self,
        stage: AnalysisProgressStage,
        headline: impl Into<String>,
        detail: Option<String>,
    ) {
        self.emit(
            stage,
            AnalysisProgressState::Completed,
            headline.into(),
            detail,
        );
    }

    pub(crate) fn fail(&self, detail: impl Into<String>) {
        let stage = self
            .current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .unwrap_or_else(|| self.stages[0]);
        self.emit(
            stage,
            AnalysisProgressState::Failed,
            "Analysis stopped".to_string(),
            Some(detail.into()),
        );
    }

    fn emit(
        &self,
        stage: AnalysisProgressStage,
        state: AnalysisProgressState,
        headline: String,
        detail: Option<String>,
    ) {
        let Some(stage_index) = self.stages.iter().position(|candidate| *candidate == stage) else {
            return;
        };
        let _ = self.app.emit(
            ANALYSIS_PROGRESS_EVENT,
            AnalysisProgress {
                run_id: self.run_id.clone(),
                document_id: self.document_id.clone(),
                stage,
                stage_index,
                stage_count: self.stages.len(),
                state,
                headline,
                detail,
            },
        );
    }
}

pub(crate) fn refresh_stage_plan(has_previous_analysis: bool) -> Vec<AnalysisProgressStage> {
    let mut stages = Vec::with_capacity(6);
    stages.extend([
        AnalysisProgressStage::AssessingPerspectives,
        AnalysisProgressStage::MappingArgument,
        AnalysisProgressStage::CheckingFindings,
        AnalysisProgressStage::ReviewingExpression,
    ]);
    if has_previous_analysis {
        stages.push(AnalysisProgressStage::ComparingAnalyses);
    }
    stages.push(AnalysisProgressStage::CreatingOverview);
    stages
}

pub(crate) fn bounded_progress_summary(candidate: Option<&str>, fallback: &str) -> String {
    let candidate = candidate
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback);
    candidate
        .split_whitespace()
        .take(18)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reanalysis_adds_only_the_comparison_stage() {
        let first = refresh_stage_plan(false);
        let revised = refresh_stage_plan(true);
        assert_eq!(first.len(), 5);
        assert_eq!(revised.len(), 6);
        assert!(!first.contains(&AnalysisProgressStage::ComparingAnalyses));
        assert_eq!(revised[4], AnalysisProgressStage::ComparingAnalyses);
        assert_eq!(
            revised.last(),
            Some(&AnalysisProgressStage::CreatingOverview)
        );
    }

    #[test]
    fn progress_summaries_are_nonempty_and_bounded() {
        assert_eq!(
            bounded_progress_summary(Some("  "), "The draft has one central claim."),
            "The draft has one central claim."
        );
        let summary = bounded_progress_summary(
            Some("one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen"),
            "fallback",
        );
        assert_eq!(summary.split_whitespace().count(), 18);
        assert!(!summary.contains("nineteen"));
    }
}
