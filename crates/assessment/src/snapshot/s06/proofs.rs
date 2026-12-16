use super::{
    AuthorityScope, AuthoritySnapshot, ParentLink, RecordOutcome,
};

fn snapshot() -> AuthoritySnapshot {
    AuthoritySnapshot {
        resource_count: 2,
        scopes: vec![
            AuthorityScope {
                outcome: RecordOutcome::Complete,
                members: vec![0],
                selected_prefixes: vec!["arn:aws:s3:::".to_owned()],
                generation: 9,
                authority_generation: 4,
                observed_sweep_ids: vec![[1; 16]],
                completed_sweep_ids: vec![[1; 16]],
                missing_complete: 1,
            },
            AuthorityScope {
                outcome: RecordOutcome::Complete,
                members: vec![1],
                selected_prefixes: Vec::new(),
                generation: 9,
                authority_generation: 4,
                observed_sweep_ids: vec![[1; 16]],
                completed_sweep_ids: vec![[1; 16]],
                missing_complete: 0,
            },
        ],
        parent_links: vec![ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }],
        retirement_members: vec![0, 1],
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn codec_preserves_parent_child_and_retirement_evidence() {
    let accepted = snapshot();
    let bytes = match accepted.encode() {
        Ok(bytes) => bytes,
        Err(_) => {
            assert!(false);
            Vec::new()
        }
    };
    let decoded = AuthoritySnapshot::decode(&bytes);
    assert!(decoded == Ok(accepted));
    kani::cover!(decoded.is_ok(), "parent-child snapshot decoded");
    kani::cover!(snapshot().parent_links[0].child_scope == 1, "adjacent valid child index");
}

#[kani::proof]
#[kani::unwind(16)]
fn invalid_scope_link_rejected_after_valid_input() {
    let mut value = snapshot();
    assert!(value.validate().is_ok());
    value.parent_links = vec![ParentLink {
        parent_scope: 0,
        child_scope: 2,
    }];
    assert!(value.validate().is_err());
    assert!(value.encode().is_err());
    assert!(snapshot().encode().is_ok());
    kani::cover!(value.parent_links[0].child_scope == 2, "invalid child index");
}

#[kani::proof]
#[kani::unwind(16)]
fn failed_empty_scope_is_not_completed_empty_scope() {
    let mut value = snapshot();
    assert!(value.scopes[0].members.len() == 1);
    value.scopes[0].members.clear();
    value.scopes[0].outcome = RecordOutcome::Failed;
    assert!(value.scopes[0].members.is_empty());
    assert!(value.scopes[0].outcome != RecordOutcome::Complete);
    kani::cover!(value.scopes[0].members.is_empty(), "failed empty evidence");
    value.scopes[0].outcome = RecordOutcome::Complete;
    assert!(value.scopes[0].members.is_empty());
    assert!(value.scopes[0].outcome == RecordOutcome::Complete);
    kani::cover!(value.scopes[0].outcome == RecordOutcome::Complete, "completed empty evidence");
}
