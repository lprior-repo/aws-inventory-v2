//! Kani harnesses for backup snapshot classification boundaries.

use super::{
    CoreOutcome, Observed, ProtectionState, classify_old_manual, classify_unreferenced_ebs,
};

#[kani::proof]
#[kani::unwind(8)]
fn old_manual_snapshot_uses_exact_age_boundary() {
    let age: i64 = kani::any();
    kani::assume((0..=100).contains(&age));
    let result = classify_old_manual(
        Observed::Known(0),
        Observed::Known(age),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );

    if age >= 91 {
        assert_eq!(result, CoreOutcome::Waste { age_days: age });
    } else {
        assert_eq!(
            result,
            CoreOutcome::BelowAgeThreshold {
                observed_age_days: age
            }
        );
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn ebs_snapshot_requires_complete_unreferenced_scope() {
    let result = classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert_eq!(result, CoreOutcome::Waste { age_days: 91 });

    let incomplete = classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(91),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert_eq!(
        incomplete,
        CoreOutcome::IncompleteScopeCoverage {
            window_end_epoch_day: 91
        }
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn missing_creation_time_never_becomes_a_finding() {
    let result = classify_old_manual(
        Observed::Missing,
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert_eq!(result, CoreOutcome::MissingCreationTime);
}
