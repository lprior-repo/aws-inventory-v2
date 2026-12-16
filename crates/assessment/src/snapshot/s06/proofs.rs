use minicbor::Decoder;

use super::{
    AuthorityCodecError, ParentLink, RecordOutcome, decision, decode_outcome_record,
    decode_parent_link, decode_scope, outcome_code,
};

#[kani::proof]
#[kani::unwind(40)]
fn low_level_parent_link_decoder_checks_symbolic_indices() {
    let parent: u32 = kani::any();
    let child: u32 = kani::any();
    let [parent_0, parent_1, parent_2, parent_3] = parent.to_be_bytes();
    let [child_0, child_1, child_2, child_3] = child.to_be_bytes();
    let bytes = [
        0x82, 0x1a, parent_0, parent_1, parent_2, parent_3, 0x1a, child_0, child_1, child_2,
        child_3,
    ];
    let mut decoder = Decoder::new(&bytes);
    let result = decode_parent_link(&mut decoder, 2);

    if parent < 2 && child < 2 {
        assert_eq!(
            result,
            Ok(ParentLink {
                parent_scope: parent,
                child_scope: child
            })
        );
        assert_eq!(decoder.position(), 11);
        kani::cover!(
            parent == 0 && child == 1,
            "adjacent valid parent-child link"
        );
    } else {
        assert_eq!(
            result,
            Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range"
            ))
        );
        kani::cover!(parent == 2 && child == 1, "invalid parent only");
        kani::cover!(parent == 0 && child == 2, "invalid child only");
        kani::cover!(
            parent == u32::MAX && child == u32::MAX,
            "max invalid endpoints"
        );
    }
}

#[kani::proof]
#[kani::unwind(40)]
fn low_level_outcome_decoder_checks_every_symbolic_code() {
    let code: u8 = kani::any();
    let [code_0, code_1, code_2, code_3] = u32::from(code).to_be_bytes();
    let bytes = [0x1a, code_0, code_1, code_2, code_3];
    let mut decoder = Decoder::new(&bytes);
    let result = decode_outcome_record(&mut decoder);
    assert_eq!(decoder.position(), 5);

    if code <= 5 {
        assert!(result.is_ok());
        if let Ok(outcome) = result {
            assert_eq!(outcome_code(outcome), code);
            assert_eq!(outcome == RecordOutcome::Complete, code == 0);
            assert_eq!(outcome == RecordOutcome::Failed, code == 4);
            kani::cover!(
                code == 0 && outcome == RecordOutcome::Complete,
                "complete outcome"
            );
            kani::cover!(
                code == 1 && outcome == RecordOutcome::Partial,
                "partial outcome"
            );
            kani::cover!(
                code == 2 && outcome == RecordOutcome::Inaccessible,
                "inaccessible outcome"
            );
            kani::cover!(
                code == 3 && outcome == RecordOutcome::Unsupported,
                "unsupported outcome"
            );
            kani::cover!(
                code == 4 && outcome == RecordOutcome::Failed,
                "failed outcome"
            );
            kani::cover!(
                code == 5 && outcome == RecordOutcome::Unobserved,
                "unobserved outcome"
            );
        }
    } else {
        assert_eq!(
            result,
            Err(AuthorityCodecError::Invalid("unknown record outcome"))
        );
        kani::cover!(code == 6, "first invalid outcome code");
        kani::cover!(code == u8::MAX, "maximum invalid outcome code");
    }
}

#[kani::proof]
fn production_index_predicates_reject_dangling_endpoints() {
    let count: u32 = kani::any();
    let parent: u32 = kani::any();
    let child: u32 = kani::any();
    let link = decision::scope_indices_valid(parent, child, count);
    let member = decision::resource_index_valid(child, count);
    assert_eq!(link, parent < count && child < count);
    assert_eq!(member, child < count);
    kani::cover!(count == 0 && !member && !link, "empty inventory");
    kani::cover!(
        count == 2 && parent == 0 && child == 1 && link,
        "adjacent child"
    );
    kani::cover!(
        count == 2 && parent == 2 && child == 1 && !link && member,
        "invalid parent only"
    );
    kani::cover!(
        count == 2 && parent == 0 && child == 2 && !link && !member,
        "invalid child and member"
    );
}
#[kani::proof]
#[kani::unwind(40)]
fn production_scope_decode_distinguishes_empty_outcomes_and_sizes() {
    let outcome: u8 = kani::any();
    let member_count = u8::from(kani::any::<bool>());
    let result = if member_count == 0 {
        let bytes = [0x88, 0x18, outcome, 0x80, 0x80, 9, 4, 0x80, 0x80, 1];
        decode_scope(&mut Decoder::new(&bytes))
    } else {
        let bytes = [0x88, 0x18, outcome, 0x81, 0, 0x80, 9, 4, 0x80, 0x80, 1];
        decode_scope(&mut Decoder::new(&bytes))
    };

    if outcome <= 5 {
        assert!(result.is_ok());
        if let Ok(scope) = result {
            assert_eq!(outcome_code(scope.outcome), outcome);
            assert_eq!(scope.members.len(), usize::from(member_count));
            assert!(scope.selected_prefixes.is_empty());
            assert_eq!(scope.generation, 9);
            assert_eq!(scope.authority_generation, 4);
            assert!(scope.observed_sweep_ids.is_empty());
            assert!(scope.completed_sweep_ids.is_empty());
            assert_eq!(scope.missing_complete, 1);
            kani::cover!(
                member_count == 0 && scope.outcome == RecordOutcome::Complete,
                "completed empty scope"
            );
            kani::cover!(
                member_count == 0 && scope.outcome == RecordOutcome::Failed,
                "failed empty scope"
            );
            kani::cover!(
                member_count == 1 && scope.outcome == RecordOutcome::Complete,
                "adjacent complete non-empty scope"
            );
            kani::cover!(
                member_count == 1 && scope.outcome == RecordOutcome::Failed,
                "adjacent failed non-empty scope"
            );
        }
    } else {
        assert!(matches!(
            result,
            Err(AuthorityCodecError::Invalid("unknown record outcome"))
        ));
        kani::cover!(outcome == 6, "first invalid scope outcome");
        kani::cover!(outcome == u8::MAX, "maximum invalid scope outcome");
    }
}
#[kani::proof]
#[kani::unwind(40)]
fn production_scope_member_count_enforces_bounded_edges() {
    let member_count: u16 = kani::any();
    if member_count > 257 {
        kani::cover!(member_count == 258, "above bounded member edge");
        return;
    }

    let [high, low] = member_count.to_be_bytes();
    let bytes = [0x99, high, low];
    let mut decoder = Decoder::new(&bytes);
    let result = super::read_count(&mut decoder, super::MAX_SCOPE_MEMBERS);
    if member_count <= 256 {
        assert_eq!(result, Ok(usize::from(member_count)));
        kani::cover!(member_count == 0, "empty member list size");
        kani::cover!(member_count == 1, "adjacent member list size");
        kani::cover!(member_count == 255, "just below maximum size");
        kani::cover!(member_count == 256, "maximum accepted member size");
    } else {
        assert_eq!(
            result,
            Err(AuthorityCodecError::Invalid("array count exceeds limit"))
        );
        kani::cover!(member_count == 257, "first rejected member size");
    }
}
