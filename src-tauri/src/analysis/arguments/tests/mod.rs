use super::*;

fn assessment_fixture(why_summary: &str) -> Assessment {
    let lenses = CauseLens::all()
            .into_iter()
            .map(|cause| {
                (
                    cause.to_string(),
                    json!({
                        "summary": if cause == CauseLens::Why { why_summary } else { "The draft states this cause clearly." },
                        "opening": "The draft gives this part of the idea a clear role.",
                        "articulation": "explicit",
                        "adequacy": "sufficient",
                        "risk": "low",
                        "watchouts": [],
                        "tensions": []
                    }),
                )
            })
            .collect::<serde_json::Map<_, _>>();
    let value = json!({
        "lenses": lenses,
        "globalFit": {
            "summary": "The draft connects the proposal and its reason.",
            "coherence": "The commitments are compatible.",
            "cohesion": "The reason contributes to the proposal.",
            "tensions": []
        }
    });
    store::assessment_from_json_response(value.as_object().unwrap()).unwrap()
}

fn assessment_response_value(assessment: &Assessment) -> Value {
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

fn integrated_candidate(final_assessment: &Assessment) -> Value {
    json!({
        "progressSummary": "Checking why shared notes should speed decisions.",
        "propositions": [{
                "key": "claim-speed",
                "text": "Shared notes speed decisions.",
                "draftAnchor": "Shared notes speed decisions",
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
                "text": "Shared access removes the delay.",
                "whyNeeded": "The proposed access change must address the observed cause.",
                "risk": "high",
                "verificationMode": "build_test"
            }, {
                "text": "The team will use the shared notes.",
                "whyNeeded": "Unused shared notes cannot change decision speed.",
                "risk": "medium",
                "verificationMode": "build_test"
            }]
        }],
        "documentViews": [
            {"kind": "coherence", "causeSources": ["why", "how"]},
            {"kind": "cohesion", "causeSources": ["why", "how"]}
        ],
        "argumentFindings": [{
            "kind": "missing_premise",
            "opening": "The expected speed gain depends on shared access removing the delay.",
            "reasoningMoveKey": "move-share",
            "missingPremiseIndex": 1
        }, {
            "kind": "missing_premise",
            "opening": "The expected speed gain also depends on the team using the shared notes.",
            "reasoningMoveKey": "move-share",
            "missingPremiseIndex": 2
        }],
        "views": [
            {"cause": "why", "propositionKeys": ["claim-speed"], "reasoningMoveKeys": ["move-share"], "relatedMissingPremises": []},
            {"cause": "what", "propositionKeys": [], "reasoningMoveKeys": [], "relatedMissingPremises": []},
            {"cause": "needs", "propositionKeys": [], "reasoningMoveKeys": ["move-share"], "relatedMissingPremises": [{"reasoningMoveKey": "move-share", "missingPremiseIndex": 1}, {"reasoningMoveKey": "move-share", "missingPremiseIndex": 2}]},
            {"cause": "how", "propositionKeys": ["premise-delay", "claim-speed"], "reasoningMoveKeys": ["move-share"], "relatedMissingPremises": []}
        ],
        "paragraphCoverage": [{
            "paragraphId": "paragraph-1", "role": "represented",
            "propositionKeys": ["claim-speed", "premise-delay"],
            "reasoningMoveKeys": ["move-share"], "note": ""
        }],
        "finalAssessment": assessment_response_value(final_assessment),
        "assessmentRevisions": [{
            "scope": "why",
            "explanation": "The reason is specifically decision speed, not merely access.",
            "sourceAnchors": ["Shared notes speed decisions"],
            "propositionKeys": ["claim-speed"],
            "reasoningMoveKeys": ["move-share"]
        }]
    })
}

fn qualified_integrated_candidate(assessment: &Assessment) -> Value {
    let mut candidate = integrated_candidate(assessment);
    candidate["reasoningMoves"] = json!([]);
    candidate["argumentFindings"] = json!([]);
    candidate["assessmentRevisions"] = json!([]);
    candidate["views"] = json!(CauseLens::all().map(|cause| json!({
        "cause": cause, "propositionKeys": [], "reasoningMoveKeys": [],
        "relatedMissingPremises": []
    })));
    candidate["propositions"] = json!([{
        "key": "claim", "text": "The author conditionally proposes shorter hours after training; its availability is acknowledged.",
        "draftAnchor": "Shorter hours might be possible.", "paragraphId": "paragraph-2",
        "qualificationAnchors": [
            {"paragraphId": "paragraph-1", "quote": "Only after training."},
            {"paragraphId": "paragraph-4", "quote": "Training is available."}
        ]
    }]);
    candidate["paragraphCoverage"] = json!((1..=4)
        .map(|index| json!({
            "paragraphId": format!("paragraph-{index}"), "role": "represented",
            "propositionKeys": ["claim"], "reasoningMoveKeys": [], "note": ""
        }))
        .collect::<Vec<_>>());
    candidate
}

mod absent_causes;
mod compact;
mod integrated;
