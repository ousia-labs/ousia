use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use crate::inference::Cancellation;
use anyhow::{anyhow, Result};

#[derive(Default, Clone)]
pub struct AnalysisRuns(Arc<Mutex<RunRegistry>>);

#[derive(Default)]
struct RunRegistry {
    active: HashMap<String, (String, Cancellation)>,
    pending_cancellations: VecDeque<(String, String)>,
}

pub struct AnalysisRun {
    runs: AnalysisRuns,
    document_id: String,
    run_id: String,
    pub cancellation: Cancellation,
}

impl AnalysisRuns {
    pub fn cancel_document(&self, document_id: &str) {
        let runs = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((_, cancellation)) = runs.active.get(document_id) {
            cancellation.cancel();
        }
    }

    pub fn start(&self, document_id: &str, run_id: &str) -> Result<AnalysisRun> {
        let mut runs = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if runs.active.contains_key(document_id) {
            return Err(anyhow!("An analysis is already running for this document."));
        }
        let cancellation = Cancellation::default();
        if let Some(index) = runs
            .pending_cancellations
            .iter()
            .position(|(document, run)| document == document_id && run == run_id)
        {
            runs.pending_cancellations.remove(index);
            cancellation.cancel();
        }
        runs.active.insert(
            document_id.to_owned(),
            (run_id.to_owned(), cancellation.clone()),
        );
        Ok(AnalysisRun {
            runs: self.clone(),
            document_id: document_id.to_owned(),
            run_id: run_id.to_owned(),
            cancellation,
        })
    }

    pub fn cancel(&self, document_id: &str, run_id: &str) -> bool {
        let mut runs = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((id, cancellation)) = runs.active.get(document_id) {
            return id == run_id && cancellation.cancel();
        }
        // A synchronous cancel command can arrive before the async refresh is
        // first polled. Remember that exact run without affecting later runs.
        if runs.pending_cancellations.len() == 64 {
            runs.pending_cancellations.pop_front();
        }
        runs.pending_cancellations
            .push_back((document_id.to_owned(), run_id.to_owned()));
        true
    }
}

impl Drop for AnalysisRun {
    fn drop(&mut self) {
        let mut runs = self.runs.0.lock().unwrap_or_else(|p| p.into_inner());
        if runs
            .active
            .get(&self.document_id)
            .is_some_and(|(id, _)| id == &self.run_id)
        {
            runs.active.remove(&self.document_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_cancellation_stops_whichever_run_owns_the_idea() {
        let runs = AnalysisRuns::default();
        let guided = runs.start("guided-doc", "guided:turn").unwrap();
        let analysis = runs.start("analysis-doc", "analysis-run").unwrap();
        runs.cancel_document("guided-doc");
        assert!(guided.cancellation.is_cancelled());
        assert!(!analysis.cancellation.is_cancelled());
        assert!(runs.start("guided-doc", "second-turn").is_err());
        runs.cancel_document("analysis-doc");
        assert!(analysis.cancellation.is_cancelled());
    }

    #[test]
    fn cancellation_is_scoped_and_a_finished_run_can_restart() {
        let runs = AnalysisRuns::default();
        let first = runs.start("first", "run-1").unwrap();
        let second = runs.start("second", "run-2").unwrap();
        assert!(runs.start("first", "duplicate").is_err());
        assert!(!runs.cancel("first", "old-run"));
        assert!(runs.cancel("first", "run-1"));
        assert!(first.cancellation.is_cancelled());
        assert!(!second.cancellation.is_cancelled());
        drop(first);
        let retry = runs.start("first", "retry").unwrap();
        assert!(!runs.cancel("first", "run-1"));
        assert!(!retry.cancellation.is_cancelled());
    }

    #[test]
    fn cancel_can_arrive_before_the_refresh_command_starts() {
        let runs = AnalysisRuns::default();
        assert!(runs.cancel("document", "early"));
        let run = runs.start("document", "early").unwrap();
        assert!(run.cancellation.is_cancelled());
        drop(run);
        assert!(!runs
            .start("document", "next")
            .unwrap()
            .cancellation
            .is_cancelled());
    }
}
