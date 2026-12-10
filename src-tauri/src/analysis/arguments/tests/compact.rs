use super::*;

fn compact_move(key: &str, relation: &str, premises: &[&str], conclusion: &str) -> Value {
    json!({
        "key": key, "relation": relation, "conclusionKey": conclusion,
        "statedPremiseKeys": premises, "missingPremises": []
    })
}

fn compact_graph_candidate(moves: Value, findings: Value) -> (Assessment, Value) {
    let assessment = assessment_fixture("The draft connects its claims.");
    let mut candidate = qualified_integrated_candidate(&assessment);
    candidate["propositions"] = json!(["a", "b", "c", "d"].map(|key| {
        let text = format!("Claim {}.", key.to_uppercase());
        json!({"key": key, "text": text, "draftAnchor": text,
                "paragraphId": "paragraph-1", "qualificationAnchors": []})
    }));
    candidate["paragraphCoverage"] = json!([{
        "paragraphId": "paragraph-1", "role": "represented",
        "propositionKeys": ["a", "b", "c", "d"],
        "reasoningMoveKeys": moves.as_array().unwrap().iter().map(|m| m["key"].clone()).collect::<Vec<_>>(),
        "note": ""
    }]);
    candidate["reasoningMoves"] = moves;
    candidate["argumentFindings"] = findings;
    (assessment, candidate)
}

#[test]
fn compact_propositions_are_shared_without_text_deduplication() {
    let source = "Claim A. Claim B. Claim C. Claim D.";
    let moves = vec![
        compact_move("first", "support", &["a", "b"], "c"),
        compact_move("second", "attack", &["c"], "b"),
    ];
    for moves in [moves.clone(), moves.into_iter().rev().collect()] {
        let (assessment, candidate) = compact_graph_candidate(json!(moves), json!([]));
        let parsed = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap();
        assert_eq!(parsed.analysis.graph.nodes.len(), 6);
        let atoms = (1..=4)
            .map(|n| {
                parsed
                    .analysis
                    .graph
                    .atom(&NodeId::new(format!("proposition-{n}")))
                    .unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(atoms[0].role, AtomRole::Premise);
        assert_eq!(atoms[1].role, AtomRole::Claim);
        assert_eq!(atoms[2].role, AtomRole::Claim);
        assert_eq!(atoms[3].role, AtomRole::Claim);
        assert!(atoms.iter().all(|atom| atom.source_spans.len() == 1));
        assert!(parsed.analysis.argument_findings.is_empty());
    }
    let (assessment, mut candidate) = compact_graph_candidate(json!([]), json!([]));
    for field in ["text", "draftAnchor"] {
        candidate["propositions"][1][field] = candidate["propositions"][0][field].clone();
    }
    let parsed = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap();
    let first = parsed
        .analysis
        .graph
        .atom(&NodeId::new("proposition-1"))
        .unwrap();
    let second = parsed
        .analysis
        .graph
        .atom(&NodeId::new("proposition-2"))
        .unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!(first.text, second.text);
    assert_eq!(first.source_spans, second.source_spans);
}

#[test]
fn compact_missing_premise_identity_is_owned_by_rust() {
    let source = "Claim A. Claim B. Claim C. Claim D.";
    let missing = json!({
        "text": "The same absent condition holds.",
        "whyNeeded": "Each inference depends on that condition.",
        "risk": "medium",
        "verificationMode": "reasoning_only"
    });
    let mut first = compact_move("first", "support", &["b"], "a");
    first["missingPremises"] = json!([missing.clone()]);
    let mut second = compact_move("second", "support", &["c"], "d");
    second["missingPremises"] = json!([missing]);
    let findings = json!([{
        "kind": "missing_premise",
        "reasoningMoveKey": "first",
        "missingPremiseIndex": 1,
        "opening": "The first inference depends on an absent condition."
    }, {
        "kind": "missing_premise",
        "reasoningMoveKey": "second",
        "missingPremiseIndex": 1,
        "opening": "The second inference depends on an absent condition."
    }]);
    let (assessment, candidate) = compact_graph_candidate(json!([first, second]), findings);

    let parsed = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap();
    let missing_ids = parsed
        .analysis
        .inferences
        .iter()
        .map(|inference| inference.missing_premises[0].proposition_id.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        missing_ids,
        [NodeId::new("missing-1"), NodeId::new("missing-2")]
    );
    assert_eq!(parsed.analysis.argument_findings.len(), 2);
}

#[test]
fn compact_graph_rejects_invalid_keys_and_missing_premise_positions() {
    let source = "Shared notes speed decisions because private notes slow decisions.";
    let assessment = assessment_fixture("Faster decisions are the purpose.");
    let valid = integrated_candidate(&assessment);
    for (pointer, value, expected) in [
        (
            "/propositions/1/key",
            json!("claim-speed"),
            "repeats response-local key",
        ),
        ("/propositions/0/key", json!(""), "no response-local key"),
        (
            "/reasoningMoves/0/key",
            json!("claim-speed"),
            "repeats response-local key",
        ),
        (
            "/reasoningMoves/0/conclusionKey",
            json!("unknown"),
            "unknown key",
        ),
        (
            "/reasoningMoves/0/statedPremiseKeys",
            json!(["move-share"]),
            "unknown key",
        ),
        (
            "/reasoningMoves/0/statedPremiseKeys",
            json!(["premise-delay", "premise-delay"]),
            "repeats key",
        ),
        (
            "/reasoningMoves/0/statedPremiseKeys",
            json!(["claim-speed"]),
            "same proposition",
        ),
        (
            "/argumentFindings/0/reasoningMoveKey",
            json!("unknown"),
            "unknown key",
        ),
        (
            "/argumentFindings/0/missingPremiseIndex",
            json!(3),
            "which has 2 missing premises",
        ),
        (
            "/argumentFindings/0/missingPremiseIndex",
            json!(0),
            "must be one-based",
        ),
        (
            "/views/2/relatedMissingPremises/0/missingPremiseIndex",
            json!(3),
            "which has 2 missing premises",
        ),
    ] {
        let mut candidate = valid.clone();
        *candidate.pointer_mut(pointer).unwrap() = value;
        let errors =
            integrated_from_response(source, &assessment, &candidate.to_string()).unwrap_err();
        assert!(
            errors.join("; ").contains(expected),
            "{pointer}: {errors:?}"
        );
    }
    let mut obsolete = valid;
    obsolete["standaloneClaims"] = json!([]);
    let errors = integrated_from_response(source, &assessment, &obsolete.to_string()).unwrap_err();
    assert!(errors
        .join("; ")
        .contains("unknown field `standaloneClaims`"));
}

#[test]
fn compact_selectors_expand_all_nine_finding_kinds() {
    let source = "Claim A. Claim B. Claim C. Claim D.";
    let mut support = compact_move("support-a", "support", &["b", "c"], "a");
    support["missingPremises"] = json!([{
        "text": "The conditions needed for the result hold.",
        "whyNeeded": "The result depends on those conditions.",
        "risk": "high", "verificationMode": "build_test"
    }]);
    let moves = json!([
        support,
        compact_move("support-b", "support", &["a"], "b"),
        compact_move("objection", "attack", &["d"], "c")
    ]);
    let cases = [
        (
            "missing_premise",
            json!({"reasoningMoveKey": "support-a", "missingPremiseIndex": 1}),
            vec![
                "proposition-2",
                "proposition-3",
                "missing-1",
                "proposition-1",
            ],
            vec!["scheme-1"],
            "proposition-1",
        ),
        (
            "unsupported_claim",
            json!({"propositionKey": "d"}),
            vec!["proposition-4"],
            vec![],
            "proposition-4",
        ),
        (
            "scope_leap",
            json!({"reasoningMoveKey": "support-a"}),
            vec!["proposition-2", "proposition-3", "proposition-1"],
            vec!["scheme-1"],
            "proposition-1",
        ),
        (
            "irrelevant_support",
            json!({"reasoningMoveKey": "support-a"}),
            vec!["proposition-2", "proposition-3", "proposition-1"],
            vec!["scheme-1"],
            "proposition-1",
        ),
        (
            "restricted_alternatives",
            json!({"reasoningMoveKey": "support-a"}),
            vec!["proposition-2", "proposition-3", "proposition-1"],
            vec!["scheme-1"],
            "proposition-1",
        ),
        (
            "unanswered_objection",
            json!({"reasoningMoveKey": "objection", "anchorPropositionKey": "d"}),
            vec!["proposition-4", "proposition-3"],
            vec!["scheme-3"],
            "proposition-4",
        ),
        (
            "contradiction",
            json!({"propositionKeys": ["a", "d"], "reasoningMoveKeys": ["support-a"], "anchorPropositionKey": "d"}),
            vec![
                "proposition-1",
                "proposition-4",
                "proposition-2",
                "proposition-3",
            ],
            vec!["scheme-1"],
            "proposition-4",
        ),
        (
            "meaning_shift",
            json!({"propositionKeys": ["b", "a"], "reasoningMoveKeys": ["support-a"], "anchorPropositionKey": "b"}),
            vec!["proposition-2", "proposition-1", "proposition-3"],
            vec!["scheme-1"],
            "proposition-2",
        ),
        (
            "circular_support",
            json!({"reasoningMoveKeys": ["support-a", "support-b"]}),
            vec!["proposition-2", "proposition-1"],
            vec!["scheme-1", "scheme-2"],
            "proposition-2",
        ),
    ];
    for (kind, mut finding, propositions, schemes, anchor) in cases {
        finding["kind"] = json!(kind);
        finding["opening"] = json!("The stated reasons leave this dependency unresolved.");
        if kind != "missing_premise" {
            finding["risk"] = json!("medium");
            finding["verificationMode"] = json!("reasoning_only");
        }
        let (assessment, candidate) = compact_graph_candidate(moves.clone(), json!([finding]));
        let parsed = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap();
        let actual = &parsed.analysis.argument_findings[0];
        assert_eq!(
            actual.proposition_ids,
            propositions
                .into_iter()
                .map(NodeId::new)
                .collect::<Vec<_>>(),
            "{kind}"
        );
        assert_eq!(
            actual.scheme_ids,
            schemes.into_iter().map(NodeId::new).collect::<Vec<_>>(),
            "{kind}"
        );
        assert_eq!(actual.anchor_proposition_id, NodeId::new(anchor), "{kind}");
        assert_eq!(actual.kind.to_string(), kind);
        assert_eq!(
            actual.risk,
            if kind == "missing_premise" {
                RiskLevel::High
            } else {
                RiskLevel::Medium
            }
        );
        assert_eq!(
            actual.verification_mode,
            Some(if kind == "missing_premise" {
                VerificationMode::BuildTest
            } else {
                VerificationMode::ReasoningOnly
            })
        );
        parsed.analysis.validate(source).unwrap();
        let stored = serde_json::to_value(&parsed.analysis).unwrap();
        assert!(stored["argumentFindings"][0]
            .get("propositionIds")
            .is_some());
        assert!(stored["argumentFindings"][0]
            .get("reasoningMoveKey")
            .is_none());
    }
}

#[test]
fn compact_selectors_preserve_finding_validation_failures() {
    let source = "Claim A. Claim B. Claim C. Claim D.";
    let moves = json!([
        compact_move("support", "support", &["b"], "a"),
        compact_move("objection", "attack", &["c"], "a"),
        compact_move("answer", "attack", &["d"], "c")
    ]);
    for (kind, selector) in [
        ("unsupported_claim", json!({"propositionKey": "a"})),
        (
            "irrelevant_support",
            json!({"reasoningMoveKey": "objection"}),
        ),
        (
            "restricted_alternatives",
            json!({"reasoningMoveKey": "objection"}),
        ),
        (
            "unanswered_objection",
            json!({"reasoningMoveKey": "support", "anchorPropositionKey": "a"}),
        ),
        (
            "unanswered_objection",
            json!({"reasoningMoveKey": "objection", "anchorPropositionKey": "c"}),
        ),
        (
            "unanswered_objection",
            json!({"reasoningMoveKey": "answer", "anchorPropositionKey": "b"}),
        ),
        (
            "circular_support",
            json!({"reasoningMoveKeys": ["support", "objection"]}),
        ),
        (
            "circular_support",
            json!({"reasoningMoveKeys": ["support", "support"]}),
        ),
        ("scope_leap", json!({"reasoningMoveKey": "a"})),
        (
            "meaning_shift",
            json!({"propositionKeys": ["a", "b"], "reasoningMoveKeys": [], "anchorPropositionKey": "a"}),
        ),
    ] {
        let mut finding = selector;
        finding["kind"] = json!(kind);
        finding["opening"] = json!("The claim leaves this question unresolved.");
        finding["risk"] = json!("medium");
        finding["verificationMode"] = Value::Null;
        let (assessment, candidate) = compact_graph_candidate(moves.clone(), json!([finding]));
        assert!(
            integrated_from_response(source, &assessment, &candidate.to_string()).is_err(),
            "{kind}"
        );
    }
}

#[test]
fn compact_response_allows_context_without_graph_padding() {
    let source = "A description of the setting.";
    let (assessment, mut candidate) = compact_graph_candidate(json!([]), json!([]));
    candidate["propositions"] = json!([]);
    candidate["paragraphCoverage"] = json!([{
        "paragraphId": "paragraph-1", "role": "context", "propositionKeys": [],
        "reasoningMoveKeys": [], "note": "Describes the setting without offering an argument."
    }]);
    let parsed = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap();
    assert!(parsed.analysis.graph.nodes.is_empty());
    assert!(parsed.analysis.graph.major_claim_id.is_none());
    assert!(parsed.analysis.inferences.is_empty());
    assert!(parsed.analysis.argument_findings.is_empty());
    assert!(!structurally_blank_integrated_response(
        source,
        &candidate.to_string()
    ));
}

#[test]
fn blank_integrated_reconstruction_is_not_repairable() {
    let assessment = assessment_fixture("The draft has a stated purpose.");
    let mut candidate = integrated_candidate(&assessment);
    candidate["propositions"] = json!([]);
    candidate["reasoningMoves"] = json!([]);
    candidate["paragraphCoverage"] = json!([]);
    candidate["views"] = json!([]);

    assert!(structurally_blank_integrated_response(
        "A non-empty draft.",
        &candidate.to_string()
    ));
    assert!(!structurally_blank_integrated_response(
        "",
        &candidate.to_string()
    ));
    assert!(!structurally_blank_integrated_response(
        "A non-empty draft.",
        "not json"
    ));
}

#[test]
fn compact_schema_exposes_only_selectors_and_single_definitions() {
    let schema = integrated_json_schema();
    assert!(schema["properties"].get("standaloneClaims").is_none());
    let moves = &schema["properties"]["reasoningMoves"]["items"]["properties"];
    assert!(moves.get("conclusionKey").is_some());
    assert!(moves.get("conclusion").is_none());
    assert!(moves.get("statedPremises").is_none());
    assert!(moves["missingPremises"]["items"]["properties"]
        .get("key")
        .is_none());
    let variants = schema["properties"]["argumentFindings"]["items"]["anyOf"]
        .as_array()
        .unwrap();
    let kinds = variants
        .iter()
        .flat_map(|v| v["properties"]["kind"]["enum"].as_array().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(kinds.len(), 9);
    let missing = variants
        .iter()
        .find(|v| v["properties"]["kind"]["enum"] == json!(["missing_premise"]))
        .unwrap();
    assert!(missing["properties"].get("reasoningMoveKey").is_some());
    assert!(missing["properties"].get("missingPremiseIndex").is_some());
    for derived in [
        "risk",
        "verificationMode",
        "anchorPropositionKey",
        "propositionKeys",
        "reasoningMoveKeys",
    ] {
        assert!(missing["properties"].get(derived).is_none());
    }
    for variant in variants {
        assert_eq!(variant["additionalProperties"], false);
        assert_eq!(
            variant["required"].as_array().unwrap().len(),
            variant["properties"].as_object().unwrap().len()
        );
    }
    let revision = &schema["properties"]["assessmentRevisions"]["items"];
    assert_eq!(
        revision["properties"]["scope"]["enum"],
        json!(["why", "what", "needs", "how", "global_fit"])
    );
    assert!(revision["properties"].get("fields").is_none());
}

#[test]
fn unchanged_assessment_needs_no_revision_notes() {
    let assessment = assessment_fixture("Shared access is the purpose.");
    let (notes, warnings) = resolve_revision_notes(
        "Shared notes speed decisions.",
        &assessment,
        &assessment,
        vec![],
        &HashMap::new(),
        &HashMap::new(),
    );

    assert!(notes.is_empty());
    assert!(warnings.is_empty());
}

#[test]
fn revision_notes_derive_paths_and_flag_mismatched_scopes_and_invalid_evidence() {
    let source = "Shared notes speed decisions.";
    let initial = assessment_fixture("Shared access is the purpose.");
    let final_assessment = assessment_fixture("Faster decisions are the purpose.");
    let notes = vec![RawAssessmentRevisionNote {
        scope: AssessmentRevisionScope::How,
        explanation: String::new(),
        source_anchors: vec!["Not in the source".to_string()],
        proposition_keys: vec!["unknown-proposition".to_string()],
        reasoning_move_keys: vec!["unknown-move".to_string()],
    }];
    let (resolved, warnings) = resolve_revision_notes(
        source,
        &initial,
        &final_assessment,
        notes,
        &HashMap::new(),
        &HashMap::new(),
    );

    assert!(resolved[0].fields.is_empty());
    assert!(warnings
        .iter()
        .any(|warning| warning.contains("no explanation")));
    assert!(warnings
        .iter()
        .any(|warning| warning.contains("unchanged assessment scope `how`")));
    assert!(warnings
        .iter()
        .any(|warning| warning.contains("invalid source reference")));
    assert!(warnings
        .iter()
        .any(|warning| warning.contains("unknown proposition key")));
    assert!(warnings
        .iter()
        .any(|warning| warning.contains("unknown reasoning-move key")));
    assert!(warnings.iter().any(|warning| {
        warning.contains("/lenses/why/summary") && warning.contains("no revision note")
    }));
}

#[test]
fn assessment_paragraph_links_must_target_supplied_paragraphs() {
    let mut assessment = assessment_fixture("Shared access is the purpose.");
    assessment.lenses.get_mut(&CauseLens::Why).unwrap().opening =
        "[Shared access is presented as the purpose.](ousia-paragraph:paragraph-1)".into();
    assessment.global_fit.coherence =
        "[The proposal and purpose appear compatible.](ousia-paragraph:paragraph-9)".into();
    let mut issues = Vec::new();

    validate_assessment_paragraph_links("Shared notes speed decisions.", &assessment, &mut issues);

    assert_eq!(issues.len(), 1);
    assert!(issues[0].contains("Coherence opening"));
    assert!(issues[0].contains("paragraph-9"));
}

#[test]
fn paragraph_link_markup_is_not_an_assessment_revision() {
    let initial = assessment_fixture("Shared access is the purpose.");
    let mut final_assessment = initial.clone();
    let opening = &initial.lenses[&CauseLens::Why].opening;
    final_assessment
        .lenses
        .get_mut(&CauseLens::Why)
        .unwrap()
        .opening = format!("[{opening}](ousia-paragraph:paragraph-1)");

    let (notes, warnings) = resolve_revision_notes(
        "Shared notes speed decisions.",
        &initial,
        &final_assessment,
        vec![],
        &HashMap::new(),
        &HashMap::new(),
    );

    assert!(notes.is_empty());
    assert!(warnings.is_empty());
}
