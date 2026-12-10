use std::collections::HashMap;

pub(crate) use super::assessment_contract::assessment_completion_issues;
pub use super::assessment_contract::{
    assessment_from_json_response, assessment_is_complete, normalize_assessment, parse_json_response,
};
use crate::analysis::types::{CauseLens, LensHealth, RecommendedLens, RiskLevel};

fn risk_weight(risk: RiskLevel) -> i64 {
    match risk {
        RiskLevel::Low => 1,
        RiskLevel::Medium => 2,
        RiskLevel::High => 3,
    }
}

pub(crate) fn recommended_lens_for_assessment(
    lenses: &HashMap<CauseLens, LensHealth>,
) -> Option<RecommendedLens> {
    let order = CauseLens::all();
    let mut best: Option<(i64, usize, RecommendedLens)> = None;
    for lens in order {
        let Some(lens_state) = lenses.get(&lens) else {
            continue;
        };
        if lens_state.opening.is_empty() {
            continue;
        }
        let reason = lens_state.opening.clone();
        if reason.is_empty() {
            continue;
        }
        let order_index = order
            .iter()
            .position(|entry| *entry == lens)
            .unwrap_or(order.len());
        let candidate = (
            risk_weight(lens_state.risk),
            order_index,
            RecommendedLens { lens, reason },
        );
        let replace = match &best {
            None => true,
            Some((best_risk, best_order, _)) => {
                candidate.0 > *best_risk || (candidate.0 == *best_risk && candidate.1 < *best_order)
            }
        };
        if replace {
            best = Some(candidate);
        }
    }
    best.map(|(_, _, recommendation)| recommendation)
}
