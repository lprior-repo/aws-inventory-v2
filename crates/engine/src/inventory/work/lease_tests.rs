use super::*;
use inventory_core::inventory::{AccountId, OperationId, Region, ServiceId};
use proptest::prelude::*;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn lease(bindings: usize, context: usize, token: Option<usize>) -> TestResult<WorkLease> {
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::Global,
        ServiceId::parse("fixture")?,
        OperationId::parse("DescribeItems")?,
        None,
    )?
    .with_branch("branch".to_owned())?;
    Ok(WorkLease {
        sweep: SweepId::new("fixture".to_owned())?,
        payload: LeasePayload::shared(scope, vec![1; bindings], vec![2; context]),
        generation: 7,
        token: token.map(|len| Arc::from(vec![3; len])),
        lease_until_ms: 100,
        pending_work: Some(42),
        coordinator: None,
    })
}

#[test]
fn immutable_storage_is_shared_and_released_at_the_last_owner() -> TestResult {
    for (bindings, context, token) in [
        (0, 0, None),
        (1, 1, Some(1)),
        (64, 0, Some(32)),
        (MAX_BINDING_BYTES, 1_048_576, Some(MAX_TOKEN_BYTES)),
    ] {
        let initial = lease(bindings, context, token)?;
        let payload = Arc::downgrade(&initial.payload);
        let token_ref = initial.token.as_ref().map(Arc::downgrade);
        let copied = initial.clone();
        assert!(Arc::ptr_eq(&initial.payload, &copied.payload));
        assert!(std::ptr::eq(initial.scope(), copied.scope()));
        if let (Some(left), Some(right)) = (&initial.token, &copied.token) {
            assert!(Arc::ptr_eq(left, right));
        }
        let provisional = copied.provisional_continuation(vec![4]);
        assert_eq!(provisional.pending_work(), None);
        assert_eq!(provisional.lease_until_ms, 100);
        let kept = copied.continued(Some(vec![5]), 200);
        assert!(Arc::ptr_eq(&kept.payload, &provisional.payload));
        assert_eq!(kept.token(), Some([5].as_slice()));
        assert_eq!(provisional.token(), Some([4].as_slice()));
        assert_eq!(initial.pending_work(), Some(42));
        assert_eq!(initial.lease_until_ms, 100);
        assert_eq!(kept.lease_until_ms, 200);
        drop(initial);
        assert!(token_ref.is_none_or(|weak| weak.upgrade().is_none()));
        drop(provisional);
        assert!(payload.upgrade().is_some());
        drop(kept);
        assert!(payload.upgrade().is_none());
    }
    Ok(())
}

#[test]
fn cold_queue_clones_only_share_immutable_storage() -> TestResult {
    let leases = (0..23_893_usize)
        .map(|index| lease(index % 128, index % 32, Some(index % 16)))
        .collect::<TestResult<Vec<_>>>()?;
    let copies = leases.clone();
    for (original, copy) in leases.iter().zip(&copies) {
        assert!(Arc::ptr_eq(&original.payload, &copy.payload));
        assert_eq!(
            original.token().map(<[u8]>::as_ptr),
            copy.token().map(<[u8]>::as_ptr)
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]
    #[test]
    fn repeated_cursor_changes_preserve_payload_and_fence(
        bindings in 0..4096_usize, context in 0..4096_usize,
        tokens in prop::collection::vec(prop::collection::vec(any::<u8>(),1..64),1..16)
    ) {
        let initial = lease(bindings,context,None).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let mut current = initial.clone();
        for token in tokens {
            current = current.continued(Some(token.clone()),200);
            prop_assert!(Arc::ptr_eq(&initial.payload,&current.payload));
            prop_assert_eq!(current.generation(),initial.generation());
            prop_assert_eq!(current.token(),Some(token.as_slice()));
            prop_assert_eq!(current.pending_work(),None);
            prop_assert!(initial.token().is_none());
        }
    }
}

#[test]
fn fanout_shares_encoded_context_and_enforces_each_child_limit() -> TestResult {
    let parent = lease(0, 0, None)?;
    let child = WorkSpec::new(parent.sweep().clone(), parent.scope().clone(), None, vec![])?;
    let encoded = bytes::Bytes::from(vec![7; 1_048_576]);
    let siblings = (0..64)
        .map(|_| child.clone().with_shared_context(encoded.clone()))
        .collect::<Result<Vec<_>, _>>()?;
    assert!(
        siblings
            .iter()
            .all(|work| work.context.as_ptr() == encoded.as_ptr())
    );
    assert_eq!(
        siblings
            .iter()
            .map(|work| work.context.len())
            .sum::<usize>(),
        67_108_864
    );
    assert!(child.with_context(vec![0; 1_048_577]).is_err());
    Ok(())
}
