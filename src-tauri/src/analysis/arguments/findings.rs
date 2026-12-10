use super::*;

impl RawLocalArgumentFinding {
    fn kind(&self) -> ArgumentFeedbackKind {
        match self {
            Self::MissingPremise { .. } => ArgumentFeedbackKind::MissingPremise,
            Self::UnsupportedClaim { .. } => ArgumentFeedbackKind::UnsupportedClaim,
            Self::ScopeLeap { .. } => ArgumentFeedbackKind::ScopeLeap,
            Self::IrrelevantSupport { .. } => ArgumentFeedbackKind::IrrelevantSupport,
            Self::RestrictedAlternatives { .. } => ArgumentFeedbackKind::RestrictedAlternatives,
            Self::UnansweredObjection { .. } => ArgumentFeedbackKind::UnansweredObjection,
            Self::Contradiction { .. } => ArgumentFeedbackKind::Contradiction,
            Self::MeaningShift { .. } => ArgumentFeedbackKind::MeaningShift,
            Self::CircularSupport { .. } => ArgumentFeedbackKind::CircularSupport,
        }
    }
}

pub(super) fn expand_finding(
    raw: RawLocalArgumentFinding,
    partial: &PartialArgumentAnalysis,
    label: &str,
    issues: &mut Vec<String>,
) -> Option<ArgumentFinding> {
    let kind = raw.kind();
    let (opening, risk, verification_mode, anchor, proposition_ids, scheme_ids) = match raw {
        RawLocalArgumentFinding::MissingPremise {
            reasoning_move_key,
            missing_premise_index,
            opening,
        } => {
            let (inference, missing) = resolve_missing_premise_ref(
                partial,
                &reasoning_move_key,
                missing_premise_index,
                label,
                issues,
            )?;
            let id = missing.proposition_id.clone();
            let mut propositions = inference.premise_ids.clone();
            propositions.push(id.clone());
            propositions.push(inference.conclusion_id.clone());
            (
                opening,
                missing.risk,
                Some(missing.verification_mode),
                inference.conclusion_id.clone(),
                propositions,
                vec![inference.scheme_id.clone()],
            )
        }
        RawLocalArgumentFinding::UnsupportedClaim {
            proposition_key,
            opening,
            risk,
            verification_mode,
        } => {
            let id = resolve_stated_ref(partial, &proposition_key, label, issues)?;
            (
                opening,
                risk,
                verification_mode,
                id.clone(),
                vec![id],
                Vec::new(),
            )
        }
        RawLocalArgumentFinding::ScopeLeap {
            reasoning_move_key,
            opening,
            risk,
            verification_mode,
        }
        | RawLocalArgumentFinding::IrrelevantSupport {
            reasoning_move_key,
            opening,
            risk,
            verification_mode,
        }
        | RawLocalArgumentFinding::RestrictedAlternatives {
            reasoning_move_key,
            opening,
            risk,
            verification_mode,
        } => {
            let inference = resolve_inference(partial, &reasoning_move_key, label, issues)?;
            let mut propositions = inference.premise_ids.clone();
            propositions.push(inference.conclusion_id.clone());
            (
                opening,
                risk,
                verification_mode,
                inference.conclusion_id.clone(),
                propositions,
                vec![inference.scheme_id.clone()],
            )
        }
        RawLocalArgumentFinding::UnansweredObjection {
            reasoning_move_key,
            anchor_proposition_key,
            opening,
            risk,
            verification_mode,
        } => {
            let inference = resolve_inference(partial, &reasoning_move_key, label, issues)?;
            let anchor = resolve_stated_ref(partial, &anchor_proposition_key, label, issues)?;
            let mut propositions = inference.premise_ids.clone();
            propositions.push(inference.conclusion_id.clone());
            (
                opening,
                risk,
                verification_mode,
                anchor,
                propositions,
                vec![inference.scheme_id.clone()],
            )
        }
        RawLocalArgumentFinding::Contradiction {
            proposition_keys,
            reasoning_move_keys,
            anchor_proposition_key,
            opening,
            risk,
            verification_mode,
        }
        | RawLocalArgumentFinding::MeaningShift {
            proposition_keys,
            reasoning_move_keys,
            anchor_proposition_key,
            opening,
            risk,
            verification_mode,
        } => {
            if proposition_keys.len() < 2 {
                issues.push(format!(
                    "{label} must select at least two stated propositions."
                ));
            }
            let mut propositions = resolve_local_refs(
                &partial.proposition_refs,
                &partial.unavailable_local_keys,
                &proposition_keys,
                label,
                issues,
            );
            for key in &proposition_keys {
                resolve_stated_ref(partial, key, label, issues);
            }
            let schemes = resolve_local_refs(
                &partial.scheme_refs,
                &partial.unavailable_local_keys,
                &reasoning_move_keys,
                label,
                issues,
            );
            for key in &reasoning_move_keys {
                if let Some(inference) = resolve_inference(partial, key, label, issues) {
                    for id in inference
                        .premise_ids
                        .iter()
                        .chain(std::iter::once(&inference.conclusion_id))
                    {
                        if !propositions.contains(id) {
                            propositions.push(id.clone());
                        }
                    }
                }
            }
            let anchor = resolve_stated_ref(partial, &anchor_proposition_key, label, issues)?;
            (
                opening,
                risk,
                verification_mode,
                anchor,
                propositions,
                schemes,
            )
        }
        RawLocalArgumentFinding::CircularSupport {
            reasoning_move_keys,
            opening,
            risk,
            verification_mode,
        } => {
            let schemes = resolve_local_refs(
                &partial.scheme_refs,
                &partial.unavailable_local_keys,
                &reasoning_move_keys,
                label,
                issues,
            );
            let inferences = reasoning_move_keys
                .iter()
                .filter_map(|key| resolve_inference(partial, key, label, issues))
                .collect::<Vec<_>>();
            if inferences.len() < 2 {
                issues.push(format!("{label} must select at least two cycle moves."));
                return None;
            }
            // Each preceding conclusion is the next move's cycle premise.
            let anchor = inferences.last()?.conclusion_id.clone();
            let propositions = std::iter::once(anchor.clone())
                .chain(
                    inferences
                        .iter()
                        .take(inferences.len() - 1)
                        .map(|m| m.conclusion_id.clone()),
                )
                .collect();
            (
                opening,
                risk,
                verification_mode,
                anchor,
                propositions,
                schemes,
            )
        }
    };
    if !proposition_ids.contains(&anchor) {
        issues.push(format!(
            "{label} placement anchor is outside its selected evidence."
        ));
    }
    Some(ArgumentFinding {
        kind,
        opening: required_text(&opening, &format!("{label} opening"), issues),
        risk,
        anchor_proposition_id: anchor,
        proposition_ids,
        scheme_ids,
        verification_mode,
    })
}

pub(super) fn resolve_stated_ref(
    partial: &PartialArgumentAnalysis,
    key: &str,
    label: &str,
    issues: &mut Vec<String>,
) -> Option<NodeId> {
    let id = resolve_local_ref(
        &partial.proposition_refs,
        &partial.unavailable_local_keys,
        key,
        label,
        issues,
    )?;
    if partial
        .graph
        .atom(&id)
        .is_some_and(|atom| atom.origin == PropositionOrigin::Stated)
    {
        Some(id)
    } else {
        issues.push(format!(
            "{label} key `{key}` must identify a stated proposition."
        ));
        None
    }
}

pub(super) fn resolve_inference<'a>(
    partial: &'a PartialArgumentAnalysis,
    key: &str,
    label: &str,
    issues: &mut Vec<String>,
) -> Option<&'a ArgumentInference> {
    let id = resolve_local_ref(
        &partial.scheme_refs,
        &partial.unavailable_local_keys,
        key,
        label,
        issues,
    )?;
    partial
        .inferences
        .iter()
        .find(|inference| inference.scheme_id == id)
}

pub(super) fn resolve_missing_premise_ref<'a>(
    partial: &'a PartialArgumentAnalysis,
    reasoning_move_key: &str,
    missing_premise_index: usize,
    label: &str,
    issues: &mut Vec<String>,
) -> Option<(&'a ArgumentInference, &'a MissingPremise)> {
    let inference = resolve_inference(partial, reasoning_move_key, label, issues)?;
    let Some(offset) = missing_premise_index.checked_sub(1) else {
        issues.push(format!(
            "{label} missing-premise index must be one-based for reasoning move `{reasoning_move_key}`."
        ));
        return None;
    };
    let Some(missing) = inference.missing_premises.get(offset) else {
        issues.push(format!(
            "{label} references missing premise {missing_premise_index} of reasoning move `{reasoning_move_key}`, which has {} missing premises.",
            inference.missing_premises.len()
        ));
        return None;
    };
    Some((inference, missing))
}

pub(super) fn resolve_missing_premise_refs(
    partial: &PartialArgumentAnalysis,
    refs: &[RawMissingPremiseReference],
    label: &str,
    issues: &mut Vec<String>,
) -> Vec<NodeId> {
    let mut seen = HashSet::new();
    refs.iter()
        .filter_map(|reference| {
            let identity = (
                reference.reasoning_move_key.trim().to_string(),
                reference.missing_premise_index,
            );
            if !seen.insert(identity) {
                issues.push(format!(
                    "{label} repeats missing premise {} of reasoning move `{}`.",
                    reference.missing_premise_index, reference.reasoning_move_key
                ));
                return None;
            }
            resolve_missing_premise_ref(
                partial,
                &reference.reasoning_move_key,
                reference.missing_premise_index,
                label,
                issues,
            )
            .map(|(_, missing)| missing.proposition_id.clone())
        })
        .collect()
}
