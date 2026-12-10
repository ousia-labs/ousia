use super::*;

const SOURCE: &str = "Shared notes speed decisions because private notes slow decisions.";

fn mark_absent(candidate: &mut Value, causes: &[&str], adequacy: &str) {
    for cause in causes {
        candidate["finalAssessment"]["lenses"][*cause]["articulation"] = json!("absent");
        candidate["finalAssessment"]["lenses"][*cause]["adequacy"] = json!(adequacy);
    }
}

#[test]
fn absent_cause_coverage_is_normalized_without_changing_analysis_content() {
    let initial = assessment_fixture("Faster decisions are the purpose.");
    let mut candidate = integrated_candidate(&initial);
    candidate["views"][1]["propositionKeys"] = json!(["claim-speed"]);
    let baseline = integrated_from_response(SOURCE, &initial, &candidate.to_string()).unwrap();
    mark_absent(&mut candidate, &["why", "needs", "how"], "underdefined");

    let parsed = integrated_from_response(SOURCE, &initial, &candidate.to_string()).unwrap();
    assert!(!parsed.repaired);
    let mut expected = serde_json::to_value(&baseline.analysis).unwrap();
    for index in [0, 2, 3] {
        for field in [
            "propositionIds",
            "schemeIds",
            "relatedMissingPropositionIds",
        ] {
            expected["causeViews"][index][field] = json!([]);
        }
    }
    assert_eq!(serde_json::to_value(&parsed.analysis).unwrap(), expected);
    assert_eq!(
        serde_json::to_value(&parsed.paragraph_coverage).unwrap(),
        serde_json::to_value(&baseline.paragraph_coverage).unwrap()
    );
    assert_eq!(
        assessment_response_value(&parsed.final_assessment),
        candidate["finalAssessment"]
    );
    assert_eq!(
        parsed.cleared_absent_cause_views,
        [0, 2, 3].map(|index| baseline.analysis.cause_views[index].clone())
    );
    let diagnostics = serde_json::to_value(&parsed.cleared_absent_cause_views).unwrap();
    assert_eq!(diagnostics[1]["cause"], "needs");
    assert_eq!(
        diagnostics[1]["relatedMissingPropositionIds"],
        json!(["missing-1", "missing-1-2"])
    );
    parsed.analysis.validate(SOURCE).unwrap();
}

#[test]
fn already_empty_absent_views_need_no_normalization() {
    let initial = assessment_fixture("The purpose is unspecified.");
    for adequacy in ["underdefined", "not_required"] {
        let mut candidate = integrated_candidate(&initial);
        mark_absent(&mut candidate, &["why", "what", "needs", "how"], adequacy);
        for view in candidate["views"].as_array_mut().unwrap() {
            view["propositionKeys"] = json!([]);
            view["reasoningMoveKeys"] = json!([]);
            view["relatedMissingPremises"] = json!([]);
        }
        let parsed = integrated_from_response(SOURCE, &initial, &candidate.to_string()).unwrap();
        assert!(parsed.cleared_absent_cause_views.is_empty());
        assert_eq!(parsed.analysis.argument_findings.len(), 2);
        parsed.analysis.validate(SOURCE).unwrap();
    }
}

#[test]
fn final_implicit_and_explicit_causes_keep_their_links() {
    let initial = assessment_fixture("Faster decisions are the purpose.");
    let mut provisional = initial.clone();
    for lens in provisional.lenses.values_mut() {
        lens.articulation = ousia_argument_graph::CauseArticulation::Absent;
        lens.adequacy = ousia_argument_graph::CauseAdequacy::Underdefined;
    }
    let mut candidate = integrated_candidate(&initial);
    let baseline = integrated_from_response(SOURCE, &initial, &candidate.to_string()).unwrap();
    for articulation in ["implicit", "explicit"] {
        for lens in candidate["finalAssessment"]["lenses"]
            .as_object_mut()
            .unwrap()
            .values_mut()
        {
            lens["articulation"] = json!(articulation);
        }
        let parsed =
            integrated_from_response(SOURCE, &provisional, &candidate.to_string()).unwrap();
        assert!(parsed.cleared_absent_cause_views.is_empty());
        assert_eq!(parsed.analysis.cause_views, baseline.analysis.cause_views);
    }
}

#[test]
fn a_fragment_can_have_absent_causes_and_no_arguments() {
    let source = "I am thinking about buying";
    let initial = assessment_fixture("No purpose has been stated.");
    let mut candidate = integrated_candidate(&initial);
    mark_absent(&mut candidate, &["why", "needs", "how"], "underdefined");
    candidate["propositions"] = json!([{
        "key": "fragment", "text": source, "draftAnchor": source,
        "paragraphId": "paragraph-1", "qualificationAnchors": []
    }]);
    candidate["reasoningMoves"] = json!([]);
    candidate["argumentFindings"] = json!([]);
    candidate["assessmentRevisions"] = json!([]);
    candidate["paragraphCoverage"] = json!([{
        "paragraphId": "paragraph-1", "role": "represented",
        "propositionKeys": ["fragment"], "reasoningMoveKeys": [], "note": ""
    }]);
    for view in candidate["views"].as_array_mut().unwrap() {
        view["propositionKeys"] = json!(["fragment"]);
        view["reasoningMoveKeys"] = json!([]);
        view["relatedMissingPremises"] = json!([]);
    }
    let parsed = integrated_from_response(source, &initial, &candidate.to_string()).unwrap();
    assert_eq!(parsed.analysis.graph.nodes.len(), 1);
    assert!(parsed.analysis.inferences.is_empty());
    assert!(parsed.analysis.argument_findings.is_empty());
    assert_eq!(parsed.cleared_absent_cause_views.len(), 3);
    assert_eq!(
        parsed.analysis.cause_views[1].proposition_ids,
        [NodeId::new("proposition-1")]
    );
}

#[test]
fn absent_causes_do_not_hide_invalid_references_or_other_errors() {
    let initial = assessment_fixture("Faster decisions are the purpose.");
    let mut valid = integrated_candidate(&initial);
    mark_absent(&mut valid, &["why", "needs", "how"], "underdefined");
    for (path, value, expected) in [
        (
            "/views/0/propositionKeys",
            json!(["unknown"]),
            "unknown key",
        ),
        (
            "/views/0/reasoningMoveKeys",
            json!(["unknown"]),
            "unknown key",
        ),
        (
            "/views/2/relatedMissingPremises/0/missingPremiseIndex",
            json!(99),
            "missing premise",
        ),
        (
            "/views/2/reasoningMoveKeys",
            json!([]),
            "unrelated missing proposition",
        ),
        (
            "/propositions/0/draftAnchor",
            json!("Invented source"),
            "not an exact",
        ),
        (
            "/paragraphCoverage/0/role",
            json!("context"),
            "role is not represented",
        ),
        (
            "/finalAssessment/lenses/why/adequacy",
            json!("sufficient"),
            "absent",
        ),
    ] {
        let mut candidate = valid.clone();
        *candidate.pointer_mut(path).unwrap() = value;
        let issues =
            integrated_from_response(SOURCE, &initial, &candidate.to_string()).unwrap_err();
        assert!(issues.join("; ").contains(expected), "{path}: {issues:?}");
    }
}

#[test]
fn initial_and_repair_instructions_keep_absent_coverage_rule_concise() {
    let rule = "An absent cause's view has empty propositionKeys, reasoningMoveKeys, and relatedMissingPremises.";
    assert!(INTEGRATED_ANALYSIS_PROMPT.contains(rule));
    assert!(REPAIR_INTEGRATED_ANALYSIS_PROMPT.contains(rule));
}
