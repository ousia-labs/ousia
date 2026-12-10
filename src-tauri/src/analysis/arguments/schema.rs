use super::*;

pub(super) fn integrated_json_schema() -> Value {
    let anchored_proposition = json!({
        "type": "object",
        "properties": {
            "key": {"type": "string", "minLength": 1},
            "text": {"type": "string", "minLength": 1},
            "draftAnchor": {"type": "string", "minLength": 1},
            "paragraphId": {"type": ["string", "null"]},
            "qualificationAnchors": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "paragraphId": {"type": "string", "minLength": 1},
                        "quote": {"type": "string", "minLength": 1}
                    },
                    "required": ["paragraphId", "quote"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["key", "text", "draftAnchor", "paragraphId", "qualificationAnchors"],
        "additionalProperties": false
    });
    let missing_premise = json!({
        "type": "object",
        "properties": {
            "text": {"type": "string", "minLength": 1},
            "whyNeeded": {"type": "string", "minLength": 1},
            "risk": {"enum": ["low", "medium", "high"]},
            "verificationMode": {
                "enum": ["web_checkable", "build_test", "reasoning_only"]
            }
        },
        "required": ["text", "whyNeeded", "risk", "verificationMode"],
        "additionalProperties": false
    });
    let missing_premise_reference = json!({
        "type": "object",
        "properties": {
            "reasoningMoveKey": {"type": "string", "minLength": 1},
            "missingPremiseIndex": {"type": "integer", "minimum": 1}
        },
        "required": ["reasoningMoveKey", "missingPremiseIndex"],
        "additionalProperties": false
    });
    let local_keys = || {
        json!({
            "type": "array",
            "uniqueItems": true,
            "items": {"type": "string", "minLength": 1}
        })
    };
    let assessment_schema = crate::analysis::assessment::assessment_json_schema();
    let assessment_properties = assessment_schema
        .get("properties")
        .and_then(Value::as_object)
        .expect("assessment schema has properties");
    let final_assessment = json!({
        "type": "object",
        "properties": {
            "lenses": assessment_properties.get("lenses").expect("assessment lenses schema"),
            "globalFit": assessment_properties.get("globalFit").expect("assessment global fit schema")
        },
        "required": ["lenses", "globalFit"],
        "additionalProperties": false
    });

    json!({
        "type": "object",
        "properties": {
            "progressSummary": {"type": "string", "minLength": 1, "maxLength": 180},
            "propositions": {
                "type": "array",
                "items": anchored_proposition
            },
            "reasoningMoves": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "key": {"type": "string", "minLength": 1},
                        "relation": {"enum": ["support", "attack", "depends_on"]},
                        "conclusionKey": {"type": "string", "minLength": 1},
                        "statedPremiseKeys": local_keys(),
                        "missingPremises": {
                            "type": "array",
                            "items": missing_premise
                        }
                    },
                    "required": ["key", "relation", "conclusionKey", "statedPremiseKeys", "missingPremises"],
                    "additionalProperties": false
                }
            },
            "paragraphCoverage": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "paragraphId": {"type": "string", "minLength": 1},
                        "role": {"enum": ["represented", "context", "repetition", "illustration", "unrepresented_reasoning"]},
                        "propositionKeys": local_keys(),
                        "reasoningMoveKeys": local_keys(),
                        "note": {"type": "string"}
                    },
                    "required": ["paragraphId", "role", "propositionKeys", "reasoningMoveKeys", "note"],
                    "additionalProperties": false
                }
            },
            "documentViews": {
                "type": "array",
                "minItems": 2,
                "maxItems": 2,
                "items": {
                    "type": "object",
                    "properties": {
                        "kind": {"enum": ["coherence", "cohesion"]},
                        "causeSources": {
                            "type": "array",
                            "minItems": 1,
                            "uniqueItems": true,
                            "items": {"enum": ["why", "what", "needs", "how"]}
                        }
                    },
                    "required": ["kind", "causeSources"],
                    "additionalProperties": false
                }
            },
            "argumentFindings": {
                "type": "array",
                "items": finding_selector_schema()
            },
            "views": {
                "type": "array",
                "minItems": 4,
                "maxItems": 4,
                "items": {
                    "type": "object",
                    "properties": {
                        "cause": {"enum": ["why", "what", "needs", "how"]},
                        "propositionKeys": local_keys(),
                        "reasoningMoveKeys": local_keys(),
                        "relatedMissingPremises": {
                            "type": "array",
                            "items": missing_premise_reference
                        }
                    },
                    "required": [
                        "cause", "propositionKeys", "reasoningMoveKeys",
                        "relatedMissingPremises"
                    ],
                    "additionalProperties": false
                }
            },
            "finalAssessment": final_assessment,
            "assessmentRevisions": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "scope": {"enum": ["why", "what", "needs", "how", "global_fit"]},
                        "explanation": {"type": "string", "minLength": 1},
                        "sourceAnchors": local_keys(),
                        "propositionKeys": local_keys(),
                        "reasoningMoveKeys": local_keys()
                    },
                    "required": [
                        "scope", "explanation", "sourceAnchors",
                        "propositionKeys", "reasoningMoveKeys"
                    ],
                    "additionalProperties": false
                }
            }
        },
        "required": [
            "progressSummary", "propositions", "reasoningMoves", "paragraphCoverage", "documentViews",
            "argumentFindings", "views", "finalAssessment", "assessmentRevisions"
        ],
        "additionalProperties": false
    })
}

pub(super) fn finding_selector_schema() -> Value {
    let key = json!({"type": "string", "minLength": 1});
    let keys = json!({"type": "array", "uniqueItems": true, "items": key});
    let variant = |kinds: &[&str], selectors: Value, judged: bool| {
        let mut properties = selectors.as_object().expect("selector properties").clone();
        properties.insert("kind".into(), json!({"type": "string", "enum": kinds}));
        properties.insert("opening".into(), json!({"type": "string", "minLength": 1}));
        if judged {
            properties.insert("risk".into(), json!({"enum": ["low", "medium", "high"]}));
            properties.insert(
                "verificationMode".into(),
                json!({
                    "type": ["string", "null"],
                    "enum": ["web_checkable", "build_test", "reasoning_only", null]
                }),
            );
        }
        let required = properties.keys().cloned().collect::<Vec<_>>();
        json!({
            "type": "object", "properties": properties,
            "required": required, "additionalProperties": false
        })
    };
    json!({"anyOf": [
        variant(
            &["missing_premise"],
            json!({
                "reasoningMoveKey": key,
                "missingPremiseIndex": {"type": "integer", "minimum": 1}
            }),
            false
        ),
        variant(&["unsupported_claim"], json!({"propositionKey": key}), true),
        variant(
            &["scope_leap", "irrelevant_support", "restricted_alternatives"],
            json!({"reasoningMoveKey": key}), true
        ),
        variant(
            &["unanswered_objection"],
            json!({"reasoningMoveKey": key, "anchorPropositionKey": key}), true
        ),
        variant(
            &["contradiction", "meaning_shift"],
            json!({"propositionKeys": keys, "reasoningMoveKeys": keys, "anchorPropositionKey": key}), true
        ),
        variant(&["circular_support"], json!({"reasoningMoveKeys": keys}), true)
    ]})
}
