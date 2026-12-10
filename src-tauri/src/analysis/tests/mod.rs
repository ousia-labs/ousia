use super::*;
use crate::analysis::types::{
    CauseAdequacy, CauseArticulation, GlobalFit, LensHealth, RecommendedLens,
};

fn assessment_response_value(assessment: &Assessment) -> serde_json::Value {
    let mut value = serde_json::to_value(assessment).unwrap();
    for lens in value["lenses"].as_object_mut().unwrap().values_mut() {
        lens.as_object_mut().unwrap().remove("lens");
    }
    value["globalFit"]
        .as_object_mut()
        .unwrap()
        .remove("recommendedLens");
    value
}

fn integrated_candidate(draft: &str, assessment: &Assessment) -> String {
    let coverage = source_paragraphs::source_paragraphs(draft)
        .into_iter()
        .enumerate()
        .map(|(index, paragraph)| {
            if index == 0 {
                serde_json::json!({
                    "paragraphId": paragraph.id,
                    "role": "represented",
                    "propositionKeys": ["claim-speed", "premise-delay"],
                    "reasoningMoveKeys": ["move-share"],
                    "note": ""
                })
            } else {
                serde_json::json!({
                    "paragraphId": paragraph.id,
                    "role": "context",
                    "propositionKeys": [],
                    "reasoningMoveKeys": [],
                    "note": "Additional context."
                })
            }
        })
        .collect::<Vec<_>>();
    serde_json::json!({
        "progressSummary": "Checking why shared notes should speed decisions.",
        "propositions": [{
            "key": "claim-speed",
            "text": "Shared notes speed decisions.",
            "draftAnchor": "Teams share notes",
            "paragraphId": "paragraph-1",
            "qualificationAnchors": []
        }, {
            "key": "premise-delay",
            "text": "Private notes slow decisions.",
            "draftAnchor": "private notes slow decisions",
            "paragraphId": "paragraph-1",
            "qualificationAnchors": []
        }],
        "reasoningMoves": [{
            "key": "move-share",
            "relation": "support",
            "conclusionKey": "claim-speed",
            "statedPremiseKeys": ["premise-delay"],
            "missingPremises": [{
                "text": "Making notes shared removes the source of delay.",
                "whyNeeded": "Otherwise the proposed change does not follow from the observed delay.",
                "risk": "high",
                "verificationMode": "build_test"
            }]
        }],
        "documentViews": [
            {"kind": "coherence", "causeSources": ["why", "needs", "how"]},
            {"kind": "cohesion", "causeSources": ["why", "needs", "how"]}
        ],
        "argumentFindings": [{
            "kind": "missing_premise",
            "opening": "Sharing notes can remove the delay only if private access causes it. The account leaves that dependency unestablished.",
            "reasoningMoveKey": "move-share",
            "missingPremiseIndex": 1
        }],
        "views": [
            {"cause": "why", "propositionKeys": ["claim-speed"], "reasoningMoveKeys": ["move-share"], "relatedMissingPremises": []},
            {"cause": "what", "propositionKeys": [], "reasoningMoveKeys": [], "relatedMissingPremises": []},
            {"cause": "needs", "propositionKeys": [], "reasoningMoveKeys": ["move-share"], "relatedMissingPremises": [{"reasoningMoveKey": "move-share", "missingPremiseIndex": 1}]},
            {"cause": "how", "propositionKeys": ["claim-speed", "premise-delay"], "reasoningMoveKeys": ["move-share"], "relatedMissingPremises": []}
        ],
        "paragraphCoverage": coverage,
        "finalAssessment": assessment_response_value(assessment),
        "assessmentRevisions": []
    })
    .to_string()
}

fn assessment_state(document_id: &str, draft: &str) -> AssessmentState {
    let lenses = CauseLens::all()
        .into_iter()
        .map(|lens| {
            (
                lens,
                LensHealth {
                    lens,
                    summary: format!("{lens} summary"),
                    opening: "The proposal gives this commitment a defined role.".to_string(),
                    articulation: if lens == CauseLens::What {
                        CauseArticulation::Absent
                    } else if lens == CauseLens::Needs {
                        CauseArticulation::Implicit
                    } else {
                        CauseArticulation::Explicit
                    },
                    adequacy: if lens == CauseLens::What {
                        CauseAdequacy::NotRequired
                    } else if lens == CauseLens::Needs {
                        CauseAdequacy::Underdefined
                    } else {
                        CauseAdequacy::Sufficient
                    },
                    risk: if lens == CauseLens::Needs {
                        RiskLevel::High
                    } else {
                        RiskLevel::Low
                    },
                    watchouts: vec![format!("{lens} watchout")],
                    tensions: vec![format!("{lens} tension")],
                },
            )
        })
        .collect();
    AssessmentState {
        document_id: document_id.to_string(),
        current_draft_hash: paths::draft_hash(draft),
        current_assessment_run_id: Some("assessment-1".to_string()),
        assessment_draft_hash: Some(paths::draft_hash(draft)),
        assessment_provenance: Some(InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        }),
        assessment_language: Some(AppLanguage::En),
        dirty_since_assessment: false,
        lenses,
        global_fit: GlobalFit {
            summary: "The draft has one load-bearing gap.".to_string(),
            coherence: "The conclusion needs support.".to_string(),
            cohesion: "The sections concern one practice.".to_string(),
            tensions: vec!["Sharing may not remove delay.".to_string()],
            recommended_lens: Some(RecommendedLens {
                lens: CauseLens::Why,
                reason: "The purpose needs support.".to_string(),
            }),
        },
    }
}

fn assessment_from_state(state: &AssessmentState) -> Assessment {
    Assessment {
        lenses: state.lenses.clone(),
        global_fit: state.global_fit.clone(),
    }
}

fn argument_extraction(draft: &str) -> argument_extract::ArgumentExtraction {
    let state = assessment_state("fixture", draft);
    let assessment = assessment_from_state(&state);
    argument_extract::quality_gate_extraction(
        draft,
        &assessment,
        &integrated_candidate(draft, &assessment),
    )
    .unwrap()
}

fn pending(document_id: &str, draft: &str) -> PendingAnalysisSnapshot {
    let extraction = argument_extraction(draft);
    let assessment_run_id = format!("assessment-{}", Uuid::new_v4().simple());
    let mut pending = build_pending_snapshot(
        document_id,
        draft,
        &assessment_run_id,
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        },
        &assessment_state(document_id, draft),
        extraction,
        ExpressionAnalysis::empty(),
    )
    .unwrap();
    pending.payload.source_title = "Draft".to_string();
    pending
}

fn test_connection(document_id: &str) -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::init_schema(&conn).unwrap();
    conn.execute(
        "INSERT INTO documents (id, title, created_at, updated_at) VALUES (?, 'Draft', 'now', 'now')",
        [document_id],
    )
    .unwrap();
    conn
}

mod build;
mod persistence;
