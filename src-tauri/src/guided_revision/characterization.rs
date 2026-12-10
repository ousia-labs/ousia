use super::*;

#[test]
fn desktop_guided_characterization() {
    let stored = json!({"id":"guided-existing","documentId":"doc","snapshotId":"epoch",
        "messages":[{"id":"old","role":"user","text":"Old intention","references":[],
            "snapshotId":"previous","origin":"conversation_turn","timestamp":"before","provenance":null,"language":null},
            {"id":"current","role":"user","text":"Keep the opening.","references":[],
            "snapshotId":"epoch","origin":"conversation_turn","timestamp":"now","provenance":null,"language":null}],
        "proposals":[],"revealedMessageIds":["opening:previous"]});
    let state: GuidedConversation = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(serde_json::to_value(&state).unwrap(), stored);

    let document = GuidedDocument::new("Idea".into(), "Café.\n\nConclusion.".into());
    assert_eq!(
        document.revision,
        "bbaa072b80a2230e48d958d0390c384306ca8436"
    );

    for (language, expected) in [
        (AppLanguage::En, "7e627e85e7792baec817749ec2aeb78bafffe6a3"),
        (AppLanguage::De, "f0a104e1fe91c213fc89d05a4fc89850a3c72da2"),
        (AppLanguage::Fr, "90f32e28bccae43fa0e5342d2a6169ba4d3c070a"),
        (AppLanguage::Es, "f7049b1151b0b9a696300313b766490bf4a7b4de"),
    ] {
        assert_eq!(paths::draft_hash(&instructions(language)), expected);
    }
    assert_eq!(
        paths::draft_hash(&edits::schema().to_string()),
        "aae100bc6049e87d4af184d53ded832930e23ee4"
    );
    assert!(edits::apply_operations(
        &document,
        &[ParagraphEdit {
            kind: "replace".into(),
            paragraph_id: "title".into(),
            expected: "Idea".into(),
            replacement: String::new()
        }],
        &[]
    )
    .is_ok());
}
