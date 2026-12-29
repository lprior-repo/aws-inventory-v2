use super::{AccountId, RunStart, SweepId, decide_start, last_completed};
use proptest::prelude::*;

#[test]
fn missing_completed_row_stays_absent() {
    assert!(last_completed(None).is_none());
}

proptest! {
    #[test]
    fn only_exact_ownership_resumes(
        id in any::<u64>(),
        account_number in "[0-9]{12}",
        owner in proptest::option::of("[0-9]{12}"),
    ) {
        let account = AccountId::parse(&account_number)
            .map_err(|_| TestCaseError::fail("invalid account"))?;
        let sweep = SweepId::new(format!("sweep-{id}"))
            .map_err(|_| TestCaseError::fail("invalid sweep"))?;
        prop_assert_eq!(decide_start(None, &account), RunStart::Fresh);
        let owned = decide_start(Some((sweep.clone(), Some(&account_number))), &account);
        prop_assert_eq!(owned, RunStart::Resume(sweep.clone()));
        let start = decide_start(Some((sweep.clone(), owner.as_deref())), &account);
        if owner.as_ref() == Some(&account_number) {
            prop_assert_eq!(start, RunStart::Resume(sweep));
        } else {
            prop_assert_eq!(start, RunStart::Blocked(sweep));
        }
    }

    #[test]
    fn completed_row_preserves_both_fields(id in any::<String>(), ended in any::<i64>()) {
        let mapped = last_completed(Some((id.clone(), ended)));
        prop_assert_eq!(mapped.map(|s| (s.sweep_id, s.ended_at_ms)), Some((id, ended)));
    }
}
