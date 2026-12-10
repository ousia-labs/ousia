use super::*;

#[test]
fn integrated_coverage_accepts_many_to_many_links_and_explained_omissions() {
    let source = "Shared notes speed decisions because private notes slow decisions.\n\nShared access removes the delay.\n\nA description of the room.\n\nAnother argument awaits reconstruction.";
    let initial = assessment_fixture("Faster decisions are the purpose.");
    let mut candidate = integrated_candidate(&initial);
    let mut second_move = candidate["reasoningMoves"][0].clone();
    second_move["key"] = json!("move-access");
    second_move["missingPremises"] = json!([]);
    second_move["statedPremiseKeys"] = json!(["premise-access"]);
    candidate["propositions"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "key": "premise-access", "text": "Shared access removes the delay.",
            "draftAnchor": "Shared access removes the delay.", "paragraphId": "paragraph-2",
            "qualificationAnchors": []
        }));
    candidate["reasoningMoves"]
        .as_array_mut()
        .unwrap()
        .push(second_move);
    candidate["argumentFindings"] = json!([]);
    candidate["assessmentRevisions"] = json!([]);
    candidate["paragraphCoverage"] = json!([
        {"paragraphId": "paragraph-1", "role": "represented", "propositionKeys": ["claim-speed", "premise-delay"], "reasoningMoveKeys": ["move-share", "move-access"], "note": ""},
        {"paragraphId": "paragraph-2", "role": "represented", "propositionKeys": ["claim-speed", "premise-access"], "reasoningMoveKeys": ["move-access"], "note": "Supplies another reason for the earlier conclusion."},
        {"paragraphId": "paragraph-3", "role": "context", "propositionKeys": [], "reasoningMoveKeys": [], "note": "Describes the setting without offering a reason."},
        {"paragraphId": "paragraph-4", "role": "unrepresented_reasoning", "propositionKeys": [], "reasoningMoveKeys": [], "note": "This additional argument has not been reconstructed."}
    ]);
    let parsed = integrated_from_response(source, &initial, &candidate.to_string()).unwrap();
    assert_eq!(parsed.paragraph_coverage.len(), 4);
    assert_eq!(parsed.paragraph_coverage[0].scheme_ids.len(), 2);
    assert_eq!(
        parsed.paragraph_coverage[1].scheme_ids,
        [NodeId::new("scheme-2")]
    );
    assert_eq!(
        parsed.paragraph_coverage[3].role,
        CoverageRole::UnrepresentedReasoning
    );
    assert!(parsed.analysis.argument_findings.is_empty());
    assert!(serde_json::to_value(&parsed.analysis)
        .unwrap()
        .get("paragraphCoverage")
        .is_none());
    for entry in &parsed.paragraph_coverage {
        let paragraph = source_paragraphs(source)
            .into_iter()
            .find(|p| p.id == entry.paragraph_id)
            .unwrap();
        assert_eq!(
            &source[entry.source_span.start..entry.source_span.end],
            paragraph.text
        );
    }
}

#[test]
fn integrated_coverage_rejects_missing_duplicate_unknown_and_inconsistent_entries() {
    let source = "Shared notes speed decisions because private notes slow decisions.";
    let initial = assessment_fixture("Faster decisions are the purpose.");
    let valid = integrated_candidate(&initial);
    let original_entry = valid["paragraphCoverage"][0].clone();
    let mut cases = vec![
        (json!([]), "missing `paragraph-1`"),
        (
            json!([original_entry.clone(), original_entry.clone()]),
            "repeats a paragraph",
        ),
    ];
    for (field, value, expected) in [
        ("paragraphId", json!("paragraph-99"), "unknown paragraph"),
        ("propositionKeys", json!(["unknown"]), "unknown key"),
        ("reasoningMoveKeys", json!(["claim-speed"]), "unknown key"),
        (
            "propositionKeys",
            json!(["claim-speed", "claim-speed"]),
            "repeats key",
        ),
        ("role", json!("context"), "role is not represented"),
    ] {
        let mut entry = original_entry.clone();
        entry[field] = value;
        cases.push((json!([entry]), expected));
    }
    let mut unlinked = original_entry;
    unlinked["propositionKeys"] = json!([]);
    unlinked["reasoningMoveKeys"] = json!([]);
    cases.push((json!([unlinked.clone()]), "no graph references"));
    unlinked["role"] = json!("repetition");
    cases.push((json!([unlinked]), "needs an explanation"));
    for (coverage, expected) in cases {
        let mut candidate = valid.clone();
        candidate["paragraphCoverage"] = coverage;
        let issues =
            integrated_from_response(source, &initial, &candidate.to_string()).unwrap_err();
        assert!(issues.join("; ").contains(expected), "{issues:?}");
    }
    let mut missing_field = valid;
    missing_field
        .as_object_mut()
        .unwrap()
        .remove("paragraphCoverage");
    let issues =
        integrated_from_response(source, &initial, &missing_field.to_string()).unwrap_err();
    assert!(issues.join("; ").contains("paragraphCoverage"));
}

#[test]
fn integrated_prompt_preserves_source_and_coverage_instructions_in_repair() {
    let source = "  First statement.\nA continuation.\n\n \n\nAnother statement.  ";
    let assessment = assessment_fixture("The purpose is explicit.");
    let indexed = indexed_draft(source);
    let mut recovered = indexed.clone();
    for paragraph in source_paragraphs(source) {
        recovered = recovered.replace(&format!("<source-paragraph id=\"{}\">\n", paragraph.id), "");
    }
    recovered = recovered.replace("\n</source-paragraph>", "");
    assert_eq!(recovered, source);
    for report in [false, true] {
        let prompt = integrated_prompt(source, &assessment, report).unwrap();
        assert!(prompt.contains(&indexed));
        assert!(prompt.contains("including sound arguments"));
        assert!(prompt.contains("condition itself is not missing"));
        assert!(prompt.contains("Do not hide unrepresented reasoning as context"));
        assert!(prompt.contains("Openings explain the issue without source quotations, internal labels, graph terminology, or proposed solutions."));
        assert!(!prompt.contains("two or three concise sentences"));
        let initial =
            integrated_request(prompt, crate::inference::AppLanguage::En, source).unwrap();
        assert!(initial
            .instructions
            .contains("## Document perspective openings"));
        assert!(initial.instructions.contains(
            "no incoming support move AND no incoming inference containing missing premises"
        ));
        assert!(initial
            .instructions
            .contains("Preserve source-grounded propositions and reasoning moves"));
        let repair_context = integrated_repair_context(source, &assessment, report).unwrap();
        let repair = format_repair_prompt(
            REPAIR_INTEGRATED_ANALYSIS_PROMPT,
            "{}",
            &["Paragraph coverage is missing `paragraph-2`.".into()],
            &repair_context,
        );
        assert!(repair.contains(&indexed));
        assert!(repair.contains("paragraph-2"));
        assert!(repair.contains(
                "Any paragraphCoverage entry with propositionKeys or reasoningMoveKeys must use represented"
            ));
        assert!(!repair.contains("including sound arguments"));
        assert!(!repair.contains("condition itself is not missing"));
        let repaired =
            integrated_request(repair, crate::inference::AppLanguage::En, source).unwrap();
        assert_eq!(repaired.instructions, initial.instructions);
    }
    let schema = integrated_json_schema();
    assert!(schema["required"]
        .as_array()
        .unwrap()
        .contains(&json!("paragraphCoverage")));
    let proposition = &schema["properties"]["propositions"]["items"];
    for field in ["paragraphId", "qualificationAnchors"] {
        assert!(proposition["required"]
            .as_array()
            .unwrap()
            .contains(&json!(field)));
    }
}

#[test]
fn integrated_validation_reports_independent_errors_in_one_repair() {
    let source = "Shared notes speed decisions because private notes slow decisions.";
    let assessment = assessment_fixture("Faster decisions are the purpose.");
    let mut candidate = integrated_candidate(&assessment);
    candidate["propositions"][0]["draftAnchor"] = json!("Shared notes accelerate decisions");
    candidate["paragraphCoverage"][0]["role"] = json!("illustration");
    candidate["paragraphCoverage"][0]["note"] = json!("Illustrates the proposed effect.");

    let first = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap_err();
    let second = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap_err();
    assert_eq!(first, second);
    assert_eq!(first.len(), 2, "only the independent errors should remain");
    assert!(first
        .iter()
        .any(|issue| issue.contains("proposition `claim-speed` anchor")));
    assert!(first.iter().any(|issue| {
        issue.contains("paragraph coverage `paragraph-1`")
            && issue.contains("role is not represented")
    }));
    assert_eq!(
        first.iter().collect::<HashSet<_>>().len(),
        first.len(),
        "validation issues should be deduplicated"
    );

    let repair_context = integrated_repair_context(source, &assessment, true).unwrap();
    let repair = format_repair_prompt(
        REPAIR_INTEGRATED_ANALYSIS_PROMPT,
        &candidate.to_string(),
        &first,
        &repair_context,
    );
    assert!(repair.contains("proposition `claim-speed` anchor"));
    assert!(repair.contains("paragraph coverage `paragraph-1`"));
    assert!(!repair.contains("## Reconstruction"));

    candidate["propositions"][0]["draftAnchor"] = json!("Shared notes speed decisions");
    candidate["paragraphCoverage"][0]["role"] = json!("represented");
    integrated_from_response(source, &assessment, &candidate.to_string()).unwrap();
}

#[test]
fn integrated_validation_skips_checks_dependent_on_ambiguous_keys() {
    let source = "Shared notes speed decisions because private notes slow decisions.";
    let assessment = assessment_fixture("Faster decisions are the purpose.");
    let mut candidate = integrated_candidate(&assessment);
    candidate["reasoningMoves"][0]["key"] = json!("claim-speed");
    candidate["argumentFindings"] = json!([]);
    candidate["paragraphCoverage"][0]["reasoningMoveKeys"] = json!([]);
    for view in candidate["views"].as_array_mut().unwrap() {
        view["reasoningMoveKeys"] = json!([]);
        view["relatedMissingPremises"] = json!([]);
        view["propositionKeys"] = json!([]);
    }

    let issues = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap_err();
    assert_eq!(issues.len(), 1, "ambiguous elements should not cascade");
    assert!(issues[0].contains("repeats response-local key `claim-speed`"));
}

#[test]
fn integrated_qualifications_preserve_primary_anchor_and_repeated_utf8_source() {
    let source = "Café: Only after training.\n\nShorter hours might be possible.\n\nTraining is available.\n\nTraining is available.";
    let assessment = assessment_fixture("Leisure is the purpose.");
    let mut candidate = qualified_integrated_candidate(&assessment);
    candidate["propositions"][0]["draftAnchor"] = json!("“Shorter hours might be possible.”");
    candidate["propositions"][0]["qualificationAnchors"][0]["quote"] =
        json!("\"Only after training.\"");
    candidate["propositions"][0]["qualificationAnchors"][1]["quote"] =
        json!("„Training is available.“");
    let parsed = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap();
    let atom = parsed
        .analysis
        .graph
        .atom(&NodeId::new("proposition-1"))
        .unwrap();
    assert_eq!(
        atom.text,
        candidate["propositions"][0]["text"].as_str().unwrap()
    );
    assert_eq!(atom.source_spans.len(), 3);
    assert_eq!(
        &source[atom.source_spans[0].start..atom.source_spans[0].end],
        "Shorter hours might be possible."
    );
    assert!(atom.source_spans[1].start < atom.source_spans[0].start);
    assert_eq!(
        atom.source_spans[2].start,
        source.rfind("Training is available.").unwrap()
    );
    assert!(parsed.analysis.argument_findings.is_empty());
    assert!(parsed.analysis.inferences.is_empty());
}

#[test]
fn source_anchors_accept_one_harmless_outer_quote_pair() {
    let source = "There is far too much work done in the world.";
    let expected = SourceSpan::new(0, source.len());
    for quote in [
        "\"There is far too much work done in the world.\"",
        "“There is far too much work done in the world.”",
        "„There is far too much work done in the world.“",
    ] {
        assert_eq!(unique_source_span(source, quote).unwrap(), expected);
    }
    assert!(
        unique_source_span(source, "“There is far too much work done in this world.”").is_err()
    );
    assert!(unique_source_span(source, "“There is far too much work done in the world.").is_err());
}

#[test]
fn integrated_preserves_conditions_attribution_and_hypotheticals_without_forced_gaps() {
    let assessment = assessment_fixture("Leisure is the purpose.");
    for source in [
        "If everyone worked four hours there would be enough, assuming sensible organization.",
        "The opponents claim that leisure inevitably leads to mischief.",
        "Suppose an invention allowed the same workers to make twice as many pins.",
    ] {
        let mut candidate = qualified_integrated_candidate(&assessment);
        candidate["propositions"] = json!([{
            "key": "claim", "text": source, "draftAnchor": source,
            "paragraphId": "paragraph-1", "qualificationAnchors": []
        }]);
        candidate["paragraphCoverage"] = json!([{
            "paragraphId": "paragraph-1", "role": "represented",
            "propositionKeys": ["claim"], "reasoningMoveKeys": [], "note": ""
        }]);
        let parsed = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap();
        let atom = parsed
            .analysis
            .graph
            .atom(&NodeId::new("proposition-1"))
            .unwrap();
        assert_eq!(atom.text, source);
        assert_eq!(atom.source_spans, [SourceSpan::new(0, source.len())]);
        assert!(parsed.analysis.inferences.is_empty());
        assert!(parsed.analysis.argument_findings.is_empty());
    }
}

#[test]
fn integrated_qualifications_reject_invented_mislocated_and_discontinuous_quotes() {
    let source = "Only after training.\n\nShorter hours might be possible.\n\nTraining is available.\n\nTraining is available.";
    let assessment = assessment_fixture("Leisure is the purpose.");
    let valid = qualified_integrated_candidate(&assessment);
    for (pointer, value, expected) in [
        (
            "/propositions/0/paragraphId",
            json!("paragraph-1"),
            "not an exact",
        ),
        (
            "/propositions/0/qualificationAnchors/0/paragraphId",
            json!("paragraph-99"),
            "unknown paragraph",
        ),
        (
            "/propositions/0/qualificationAnchors/0/quote",
            json!("Training is unnecessary."),
            "not an exact",
        ),
        (
            "/propositions/0/qualificationAnchors/0/quote",
            json!("Only after training. Training is available."),
            "not an exact",
        ),
    ] {
        let mut candidate = valid.clone();
        *candidate.pointer_mut(pointer).unwrap() = value;
        let issues =
            integrated_from_response(source, &assessment, &candidate.to_string()).unwrap_err();
        assert!(issues.join("; ").contains(expected), "{issues:?}");
    }
}

#[test]
fn integrated_distinct_commitments_sharing_a_quote_are_not_merged() {
    let source = "Some people value work as a means, not an end.";
    let assessment = assessment_fixture("The distinction is explicit.");
    let mut candidate = qualified_integrated_candidate(&assessment);
    candidate["propositions"] = json!([
        {"key": "means", "text": "Some people value work as a means.", "draftAnchor": source, "paragraphId": "paragraph-1", "qualificationAnchors": []},
        {"key": "end", "text": "Those people do not value work as an end.", "draftAnchor": source, "paragraphId": "paragraph-1", "qualificationAnchors": []}
    ]);
    candidate["paragraphCoverage"] = json!([{
        "paragraphId": "paragraph-1", "role": "represented", "propositionKeys": ["means", "end"], "reasoningMoveKeys": [], "note": ""
    }]);
    let parsed = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap();
    assert_eq!(parsed.analysis.graph.nodes.len(), 2);
    assert!(parsed
        .analysis
        .graph
        .atom(&NodeId::new("proposition-2"))
        .unwrap()
        .text
        .contains("do not"));
    candidate["propositions"][1]["key"] = json!("means");
    let issues = integrated_from_response(source, &assessment, &candidate.to_string()).unwrap_err();
    assert!(issues.join("; ").contains("repeats response-local key"));
}

#[test]
fn integrated_response_revises_assessment_and_keeps_multiple_missing_premises() {
    let source = "Shared notes speed decisions because private notes slow decisions.";
    let initial = assessment_fixture("Shared access is the purpose.");
    let final_assessment = assessment_fixture("Faster decisions are the purpose.");
    let parsed = integrated_from_response(
        source,
        &initial,
        &integrated_candidate(&final_assessment).to_string(),
    )
    .unwrap();

    assert_eq!(parsed.analysis.inferences[0].missing_premises.len(), 2);
    assert_eq!(parsed.analysis.argument_findings.len(), 2);
    assert_eq!(
        parsed.analysis.cause_views[2].related_missing_proposition_ids,
        [NodeId::new("missing-1"), NodeId::new("missing-1-2")]
    );
    assert_eq!(
        parsed.final_assessment.lenses[&CauseLens::Why].summary,
        "Faster decisions are the purpose."
    );
    assert_eq!(
        parsed.assessment_revisions[0].scope,
        AssessmentRevisionScope::Why
    );
    assert_eq!(
        parsed.assessment_revisions[0].fields,
        ["/lenses/why/summary"]
    );
    assert!(parsed.revision_warnings.is_empty());
}

#[test]
fn integrated_response_rejects_dangling_local_references() {
    let source = "Shared notes speed decisions because private notes slow decisions.";
    let initial = assessment_fixture("Shared access is the purpose.");
    let mut candidate = integrated_candidate(&initial);
    candidate["argumentFindings"][0]["reasoningMoveKey"] = json!("unknown");

    let issues = integrated_from_response(source, &initial, &candidate.to_string()).unwrap_err();
    assert!(issues.iter().any(|issue| issue.contains("unknown key")));
}

#[test]
fn integrated_response_accepts_unsupported_stated_premise() {
    let source = "Shared notes speed decisions because private notes slow decisions.";
    let initial = assessment_fixture("Shared access is the purpose.");
    let mut candidate = integrated_candidate(&initial);
    candidate["argumentFindings"] = json!([{
        "kind": "unsupported_claim",
        "opening": "Private notes are blamed for slow decisions without establishing that connection.",
        "risk": "medium",
        "propositionKey": "premise-delay",
        "verificationMode": "web_checkable"
    }]);

    let parsed = integrated_from_response(source, &initial, &candidate.to_string()).unwrap();
    let finding = &parsed.analysis.argument_findings[0];
    assert_eq!(finding.kind, ArgumentFeedbackKind::UnsupportedClaim);
    assert_eq!(
        parsed
            .analysis
            .graph
            .atom(&finding.anchor_proposition_id)
            .unwrap()
            .role,
        AtomRole::Premise
    );
}

#[test]
fn integrated_response_explains_unsupported_claim_repair_in_local_keys() {
    let source = "Shared notes speed decisions because private notes slow decisions.";
    let initial = assessment_fixture("Shared access is the purpose.");
    let valid = integrated_candidate(&initial);
    let mut candidate = valid.clone();
    candidate["argumentFindings"] = json!([{
        "kind": "unsupported_claim",
        "opening": "The expected speed gain has not been established.",
        "risk": "high",
        "propositionKey": "claim-speed",
        "verificationMode": "build_test"
    }]);
    let context = integrated_prompt(source, &initial, false).unwrap();

    for (relation, has_missing, expected) in [
        ("support", false, "conclusion of modeled support"),
        ("support", true, "conclusion of modeled support"),
        ("depends_on", true, "with reconstructed missing premises"),
    ] {
        candidate["reasoningMoves"][0]["relation"] = json!(relation);
        candidate["reasoningMoves"][0]["missingPremises"] = if has_missing {
            valid["reasoningMoves"][0]["missingPremises"].clone()
        } else {
            json!([])
        };
        if !has_missing {
            for view in candidate["views"].as_array_mut().unwrap() {
                view["relatedMissingPremises"] = json!([]);
            }
        } else {
            candidate["views"] = valid["views"].clone();
        }
        let response = candidate.to_string();
        let issues = integrated_from_response(source, &initial, &response).unwrap_err();
        let repair = format_repair_prompt(
            REPAIR_INTEGRATED_ANALYSIS_PROMPT,
            &response,
            &issues,
            &context,
        );
        assert!(issues[0].contains(expected), "{}", issues[0]);
        assert!(issues[0].contains("Response-local proposition key: `claim-speed`"));
        assert!(issues[0].contains("Incoming response-local reasoning move: `move-share`"));
        assert!(repair.contains(expected));
        assert!(repair.contains(source));
    }

    let parsed = integrated_from_response(source, &initial, &valid.to_string()).unwrap();
    assert_eq!(parsed.analysis.inferences.len(), 1);
    assert_eq!(parsed.analysis.argument_findings.len(), 2);
}

#[test]
fn integrated_repair_receives_all_invalid_findings_without_losing_reasoning() {
    let source = "Shared notes speed decisions because private notes slow decisions. Shared notes improve coordination.";
    let initial = assessment_fixture("Shared access is the purpose.");
    let mut candidate = integrated_candidate(&initial);
    let missing_finding = candidate["argumentFindings"][0].clone();
    candidate["propositions"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "key": "p245c", "text": "Shared notes improve coordination.",
            "draftAnchor": "Shared notes improve coordination.", "paragraphId": "paragraph-1",
            "qualificationAnchors": []
        }));
    let mut next_move = candidate["reasoningMoves"][0].clone();
    next_move["key"] = json!("m245c");
    next_move["conclusionKey"] = json!("p245c");
    candidate["reasoningMoves"]
        .as_array_mut()
        .unwrap()
        .push(next_move);
    candidate["paragraphCoverage"][0]["propositionKeys"]
        .as_array_mut()
        .unwrap()
        .push(json!("p245c"));
    candidate["paragraphCoverage"][0]["reasoningMoveKeys"]
        .as_array_mut()
        .unwrap()
        .push(json!("m245c"));
    candidate["argumentFindings"] = json!(["claim-speed", "p245c"].map(|key| json!({
        "kind": "unsupported_claim", "propositionKey": key,
        "opening": "The expected improvement has not been established.",
        "risk": "high", "verificationMode": "build_test"
    })));
    let (before, graph_issues) = build_integrated_graph(
        serde_json::from_value(candidate["propositions"].clone()).unwrap(),
        serde_json::from_value(candidate["reasoningMoves"].clone()).unwrap(),
        source,
    );
    assert!(graph_issues.is_empty());
    let response = candidate.to_string();
    let issues = integrated_from_response(source, &initial, &response).unwrap_err();
    assert_eq!(issues.len(), 2, "{issues:?}");
    for (issue, (proposition, reasoning)) in issues
        .iter()
        .zip([("claim-speed", "move-share"), ("p245c", "m245c")])
    {
        assert!(issue.contains(&format!("Response-local proposition key: `{proposition}`")));
        assert!(issue.contains(&format!(
            "Incoming response-local reasoning move: `{reasoning}`"
        )));
    }
    let repair = format_repair_prompt(
        REPAIR_INTEGRATED_ANALYSIS_PROMPT,
        &response,
        &issues,
        &integrated_repair_context(source, &initial, false).unwrap(),
    );
    for issue in &issues {
        assert!(repair.contains(issue));
    }

    // Independent coverage errors must not hide valid-graph finding diagnostics.
    let mut bad_coverage = candidate.clone();
    bad_coverage["paragraphCoverage"] = json!([]);
    let combined =
        integrated_from_response(source, &initial, &bad_coverage.to_string()).unwrap_err();
    assert!(combined
        .iter()
        .any(|issue| issue.contains("missing `paragraph-1`")));
    for issue in &issues {
        assert!(combined.contains(issue));
    }
    // Broken graph inputs cannot justify downstream classification diagnostics.
    let mut bad_graph = candidate.clone();
    bad_graph["reasoningMoves"][0]["statedPremiseKeys"] = json!(["unknown"]);
    let graph_errors =
        integrated_from_response(source, &initial, &bad_graph.to_string()).unwrap_err();
    assert!(graph_errors
        .iter()
        .any(|issue| issue.contains("unknown key `unknown`")));
    assert!(!graph_errors
        .iter()
        .any(|issue| issue.contains("InvalidUnsupportedClaim")
            || issue.contains("UnsupportedClaim finding")));

    let mut next_finding = missing_finding.clone();
    next_finding["reasoningMoveKey"] = json!("m245c");
    candidate["argumentFindings"] = json!([missing_finding, next_finding]);
    let repaired = integrated_from_response(source, &initial, &candidate.to_string()).unwrap();
    assert_eq!(repaired.analysis.graph, before.graph);
    assert_eq!(repaired.analysis.inferences, before.inferences);
    assert_eq!(repaired.analysis.argument_findings.len(), 2);
    assert!(repaired
        .analysis
        .argument_findings
        .iter()
        .all(|finding| finding.kind == ArgumentFeedbackKind::MissingPremise));
}

#[test]
fn integrated_response_rejects_unknown_and_extra_selectors() {
    let source = "Shared notes speed decisions because private notes slow decisions.";
    let initial = assessment_fixture("Shared access is the purpose.");
    let mut candidate = integrated_candidate(&initial);
    candidate["argumentFindings"] = json!([{
        "kind": "unsupported_claim",
        "opening": "Private notes are blamed for slow decisions without establishing that connection.",
        "risk": "medium",
        "propositionKey": "unknown",
        "verificationMode": "web_checkable"
    }]);
    let issues = integrated_from_response(source, &initial, &candidate.to_string()).unwrap_err();
    assert!(issues[0].contains("unknown key `unknown`"));

    candidate["argumentFindings"][0]["propositionKey"] = json!("premise-delay");
    candidate["argumentFindings"][0]["reasoningMoveKey"] = json!("move-share");
    let issues = integrated_from_response(source, &initial, &candidate.to_string()).unwrap_err();
    assert!(issues[0].contains("unknown field `reasoningMoveKey`"));
}

#[test]
fn integrated_response_accepts_city_sample_new_finding_kinds() {
    let source = "Our city should become a free city. A free city allows residents to make their own choices without unnecessary restrictions. Public transport charges fares, so it is not free. Because a city cannot be free while its transport is not free, all buses and trains should charge nothing.\n\nWe should fund this change by increasing the hotel tax. The mayor is an excellent pianist and has represented the city with dignity for years. This shows that the hotel-tax plan is economically sound and deserves approval.\n\nWe have only two choices: abolish transit fares next year or accept that traffic congestion will grow forever. Continuing the existing fare system would be irresponsible, so abolishing fares next year is the only rational option.";
    let cases = [
            (
                ArgumentFeedbackKind::MeaningShift,
                "A free city allows residents to make their own choices without unnecessary restrictions.",
                "all buses and trains should charge nothing.",
                "Freedom from restrictions does not establish that transport should have no monetary cost.",
            ),
            (
                ArgumentFeedbackKind::IrrelevantSupport,
                "The mayor is an excellent pianist and has represented the city with dignity for years.",
                "the hotel-tax plan is economically sound and deserves approval.",
                "The mayor's musical skill and conduct do not establish the tax plan's economic soundness.",
            ),
            (
                ArgumentFeedbackKind::RestrictedAlternatives,
                "We have only two choices: abolish transit fares next year or accept that traffic congestion will grow forever.",
                "abolishing fares next year is the only rational option.",
                "Declaring fare abolition the only rational option depends on excluding every other way of addressing congestion.",
            ),
        ];
    let initial = assessment_fixture("The proposal seeks more freedom in the city.");
    let mut candidate = integrated_candidate(&initial);
    candidate["propositions"] = json!(cases.iter().enumerate().flat_map(|(index, (_, premise, conclusion, _))| {
            [
                json!({"key": format!("claim-{index}"), "text": conclusion, "draftAnchor": conclusion,
                    "paragraphId": format!("paragraph-{}", index + 1), "qualificationAnchors": []}),
                json!({"key": format!("premise-{index}"), "text": premise, "draftAnchor": premise,
                    "paragraphId": format!("paragraph-{}", index + 1), "qualificationAnchors": []}),
            ]
        }).collect::<Vec<_>>());
    candidate["reasoningMoves"] = json!(cases
        .iter()
        .enumerate()
        .map(|(index, _)| {
            json!({
                "key": format!("move-{index}"),
                "relation": "support",
                "conclusionKey": format!("claim-{index}"),
                "statedPremiseKeys": [format!("premise-{index}")],
                "missingPremises": []
            })
        })
        .collect::<Vec<_>>());
    candidate["argumentFindings"] = json!(cases
        .iter()
        .enumerate()
        .map(|(index, (kind, _, _, opening))| {
            let mut finding = json!({
                "kind": kind,
                "opening": opening,
                "risk": "high",
                "verificationMode": "reasoning_only"
            });
            if *kind == ArgumentFeedbackKind::MeaningShift {
                finding["anchorPropositionKey"] = json!(format!("claim-{index}"));
                finding["propositionKeys"] =
                    json!([format!("premise-{index}"), format!("claim-{index}")]);
                finding["reasoningMoveKeys"] = json!([format!("move-{index}")]);
            } else {
                finding["reasoningMoveKey"] = json!(format!("move-{index}"));
            }
            finding
        })
        .collect::<Vec<_>>());
    candidate["views"] = json!(CauseLens::all().map(|cause| json!({
        "cause": cause, "propositionKeys": [], "reasoningMoveKeys": [],
        "relatedMissingPremises": []
    })));
    candidate["assessmentRevisions"] = json!([]);

    candidate["paragraphCoverage"] = json!(cases
        .iter()
        .enumerate()
        .map(|(index, _)| {
            json!({
                "paragraphId": format!("paragraph-{}", index + 1), "role": "represented",
                "propositionKeys": [format!("premise-{index}"), format!("claim-{index}")],
                "reasoningMoveKeys": [format!("move-{index}")], "note": ""
            })
        })
        .collect::<Vec<_>>());

    let parsed = integrated_from_response(source, &initial, &candidate.to_string()).unwrap();
    assert_eq!(parsed.analysis.inferences.len(), 3);
    assert_eq!(
        parsed
            .analysis
            .argument_findings
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>(),
        cases
            .iter()
            .map(|(kind, _, _, _)| *kind)
            .collect::<Vec<_>>()
    );
}
