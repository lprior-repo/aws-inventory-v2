use inventory_assessment::snapshot::s06::{
    AuthorityCodecError, AuthorityScope, AuthoritySnapshot, ParentLink, RecordOutcome,
};

fn fixture() -> AuthoritySnapshot {
    AuthoritySnapshot {
        resource_count: 3,
        scopes: vec![
            AuthorityScope {
                outcome: RecordOutcome::Complete,
                members: vec![0, 1],
                selected_prefixes: vec!["arn:aws:s3:::bucket/".to_owned()],
                generation: 17,
                authority_generation: 8,
                observed_sweep_ids: vec![[0x11; 16], [0x12; 16]],
                completed_sweep_ids: vec![[0x11; 16]],
                missing_complete: 2,
            },
            AuthorityScope {
                outcome: RecordOutcome::Partial,
                members: vec![2],
                selected_prefixes: vec!["arn:aws:s3:::bucket/child/".to_owned()],
                generation: 18,
                authority_generation: 9,
                observed_sweep_ids: vec![[0x13; 16]],
                completed_sweep_ids: Vec::new(),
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

#[test]
fn authority_roundtrip_preserves_links_generations_and_retirement_scope() {
    let original = fixture();
    let encoded = original.encode().expect("valid fixture encodes");
    let decoded = AuthoritySnapshot::decode(&encoded).expect("encoded fixture decodes");
    assert_eq!(decoded, original);
    assert_eq!(decoded.parent_links[0].parent_scope, 0);
    assert_eq!(decoded.parent_links[0].child_scope, 1);
    assert_eq!(decoded.retirement_members, vec![0, 1]);
    assert_eq!(decoded.scopes[0].generation, 17);
    assert_eq!(decoded.scopes[0].authority_generation, 8);
}

#[test]
fn failed_empty_scope_is_not_completed_empty_scope() {
    let mut failed = fixture();
    failed.scopes[0].members.clear();
    failed.scopes[0].outcome = RecordOutcome::Failed;
    let mut complete = failed.clone();
    complete.scopes[0].outcome = RecordOutcome::Complete;
    assert_ne!(failed.encode(), complete.encode());
    assert_eq!(AuthoritySnapshot::decode(&failed.encode().expect("failed evidence encodes")), Ok(failed));
    assert_eq!(AuthoritySnapshot::decode(&complete.encode().expect("complete evidence encodes")), Ok(complete));
}

#[test]
fn invalid_scope_link_after_valid_decode_is_rejected_without_stale_success() {
    let valid = fixture().encode().expect("valid fixture encodes");
    assert!(AuthoritySnapshot::decode(&valid).is_ok());

    let mut invalid_bytes = valid.clone();
    let link_offset = invalid_bytes
        .windows(4)
        .position(|window| window == [0x81, 0x82, 0, 1])
        .expect("parent-child link appears in encoded fixture");
    invalid_bytes[link_offset + 3] = 2;
    assert_eq!(
        AuthoritySnapshot::decode(&invalid_bytes),
        Err(AuthorityCodecError::Invalid("parent link scope index out of range"))
    );

    let mut invalid = fixture();
    invalid.parent_links[0] = ParentLink {
        parent_scope: 0,
        child_scope: 2,
    };
    assert_eq!(
        invalid.encode(),
        Err(AuthorityCodecError::Invalid("parent link scope index out of range"))
    );
    assert!(AuthoritySnapshot::decode(&valid).is_ok());
}

#[test]
fn invalid_member_and_unobserved_completion_are_rejected() {
    let mut invalid_member = fixture();
    invalid_member.scopes[0].members[0] = invalid_member.resource_count;
    assert_eq!(
        invalid_member.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );

    let mut unobserved_completion = fixture();
    unobserved_completion.scopes[0].completed_sweep_ids = vec![[0x99; 16]];
    assert_eq!(
        unobserved_completion.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
}

#[test]
fn decoder_rejects_trailing_and_wrong_version_data() {
    let mut encoded = fixture().encode().expect("valid fixture encodes");
    encoded.push(0);
    assert_eq!(AuthoritySnapshot::decode(&encoded), Err(AuthorityCodecError::TrailingBytes));
    assert_eq!(AuthoritySnapshot::decode(&[0x85, 0x02, 0, 0x80, 0x80, 0x80]), Err(AuthorityCodecError::Invalid("unsupported version")));
}
