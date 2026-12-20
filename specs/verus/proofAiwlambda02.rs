#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wlambda02.rs"]
mod wlambda02;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[cfg(inventory_verus)]
verus! {
    use wlambda02::*;
    pub exec fn fn_evidence(
        invocations: Option<i128>,
        lookback: Option<i128>,
    ) -> (result: LambdaEvidence)
        ensures
            result.resource_kind == ResourceKind::Function,
            result.invocations_over_lookback == invocations,
            result.lookback_days == lookback,
            result.alias_references == None,
            result.version_size_kib == None,
            result.storage_rate_per_gib_month == None,
            !result.protected,
            result.deployed_resource_digest == Some([7; 32]),
    {
        LambdaEvidence {
            resource_kind: ResourceKind::Function,
            invocations_over_lookback: invocations,
            lookback_days: lookback,
            alias_references: None,
            version_size_kib: None,
            storage_rate_per_gib_month: None,
            protected: false,
            deployed_resource_digest: Some([7; 32]),
        }
    }

    pub exec fn ver_evidence(
        references: Option<i128>,
        size_kib: Option<i128>,
        rate: Option<i128>,
    ) -> (result: LambdaEvidence)
        ensures
            result.resource_kind == ResourceKind::Version,
            result.invocations_over_lookback == None,
            result.lookback_days == None,
            result.alias_references == references,
            result.version_size_kib == size_kib,
            result.storage_rate_per_gib_month == rate,
            !result.protected,
            result.deployed_resource_digest == Some([9; 32]),
    {
        LambdaEvidence {
            resource_kind: ResourceKind::Version,
            invocations_over_lookback: None,
            lookback_days: None,
            alias_references: references,
            version_size_kib: size_kib,
            storage_rate_per_gib_month: rate,
            protected: false,
            deployed_resource_digest: Some([9; 32]),
        }
    }

    /// Executable linkage: the cargo body of `classify` (verified via its
    /// ensures `result == classify_spec(...)`) returns Flagged for the deployed
    /// unused-function witness. ONE executable body serves both compilers.
    fn proves_unused_function_flagged_executable() {
        let result = classify(
            CheckId::UnusedFunctionHygiene,
            fn_evidence(Some(0), Some(30)),
            30,
            100,
        );
        assert(result == Classification::Flagged);
    }

    /// Executable linkage for the priced version ID through the same single
    /// executable body.
    fn proves_unreferenced_version_priced_executable() {
        let result = classify(
            CheckId::UnreferencedPublishedVersion,
            ver_evidence(Some(0), Some(262_144), Some(400)),
            30,
            100,
        );
        assert(result == Classification::Priced { monthly_savings: 100 });
    }

    /// Deployed unused-function example: 0 invocations over a proven 30-day
    /// lookback (== the 30-day minimum) => Flagged, the hygiene ID only. The
    /// hygiene flag never prices.
    fn witness_unused_function_flagged() {
        assert(classify_spec(
            CheckId::UnusedFunctionHygiene,
            fn_evidence(Some(0), Some(30)),
            30,
            100,
        ) == Classification::Flagged);
    }

    /// Deployed unreferenced-version example: 0 alias references,
    /// 262_144 KiB (256 GiB) @ 400 micros/KiB-rate => delta exactly 100 >= 100
    /// threshold => Priced(100), the version ID only.
    fn witness_unreferenced_version_priced() {
        assert(classify_spec(
            CheckId::UnreferencedPublishedVersion,
            ver_evidence(Some(0), Some(262_144), Some(400)),
            30,
            100,
        ) == Classification::Priced { monthly_savings: 100 });
    }

    /// Removing a required field: no invocation observation makes the hygiene
    /// check NotAssessed(MissingInvocations) — unknown, no savings.
    fn witness_missing_invocations_not_assessed() {
        assert(classify_spec(
            CheckId::UnusedFunctionHygiene,
            fn_evidence(None, Some(30)),
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingInvocations));
    }

    /// Removing the observation interval: no lookback makes the hygiene check
    /// NotAssessed(MissingLookback) — unknown, no savings.
    fn witness_missing_lookback_not_assessed() {
        assert(classify_spec(
            CheckId::UnusedFunctionHygiene,
            fn_evidence(Some(0), None),
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingLookback));
    }

    /// Removing the dependency scope: no alias-reference observation makes the
    /// version check NotAssessed(MissingAliasReferences) — unknown, no savings.
    fn witness_missing_references_not_assessed() {
        assert(classify_spec(
            CheckId::UnreferencedPublishedVersion,
            ver_evidence(None, Some(262_144), Some(400)),
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingAliasReferences));
    }

    /// Unresolved storage rate: the version check is NotAssessed, never priced
    /// at a guess.
    fn witness_missing_storage_rate_not_assessed() {
        assert(classify_spec(
            CheckId::UnreferencedPublishedVersion,
            ver_evidence(Some(0), Some(262_144), None),
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingStorageRate));
    }

    /// Active counterexample: an invoked function is NotEligible — no match,
    /// no savings fabricated for the wrong subject.
    fn witness_invoked_function_not_eligible() {
        assert(classify_spec(
            CheckId::UnusedFunctionHygiene,
            fn_evidence(Some(1), Some(30)),
            30,
            100,
        ) == Classification::NotEligible);
    }

    /// Active counterexample: a referenced version is NotEligible.
    fn witness_referenced_version_not_eligible() {
        assert(classify_spec(
            CheckId::UnreferencedPublishedVersion,
            ver_evidence(Some(1), Some(262_144), Some(400)),
            30,
            100,
        ) == Classification::NotEligible);
    }

    /// Check isolation: one subject matches only its own ID; the version check
    /// is NotEligible for a function subject and vice versa.
    fn witness_check_isolation() {
        assert(classify_spec(
            CheckId::UnreferencedPublishedVersion,
            fn_evidence(Some(0), Some(30)),
            30,
            100,
        ) == Classification::NotEligible);
        assert(classify_spec(
            CheckId::UnusedFunctionHygiene,
            ver_evidence(Some(0), Some(262_144), Some(400)),
            30,
            100,
        ) == Classification::NotEligible);
    }

    /// Hygiene never prices, for every evidence combination: no threshold
    /// turns a hygiene flag into a billing claim.
    fn witness_hygiene_never_prices() {
        assert(forall|e: LambdaEvidence, min_lookback: int, threshold: int|
            match classify_spec(CheckId::UnusedFunctionHygiene, e, min_lookback, threshold) {
                Classification::Priced { .. } => false,
                Classification::BelowThreshold { .. } => false,
                _ => true,
            });
    }

    /// Core either-side invariant, proven symbolically for every delta/threshold
    /// pair: Priced iff delta >= threshold and savings == delta.
    fn witness_threshold_either_side_symbolic()
        ensures
            forall|delta: int, threshold: int| either_side(delta, threshold),
    {
        assert forall|delta: int, threshold: int| either_side(delta, threshold) by {
            reveal(threshold_classification_spec);
        }
        assert(forall|delta: int, threshold: int| either_side(delta, threshold));
    }

    /// Boundary exactness on concrete values: == flags, one below does not.
    fn witness_threshold_boundary() {
        assert(either_side(100, 100));
        assert(threshold_classification(99, 100) == Classification::BelowThreshold { delta: 99 });
    }

    /// Protection/retention blocks cleanup guidance for both IDs.
    fn witness_protected_blocked() {
        let protected_fn = LambdaEvidence {
            protected: true,
            ..fn_evidence(Some(0), Some(30))
        };
        assert(classify_spec(
            CheckId::UnusedFunctionHygiene,
            protected_fn,
            30,
            100,
        ) == Classification::NotEligible);
        let protected_ver = LambdaEvidence {
            protected: true,
            ..ver_evidence(Some(0), Some(262_144), Some(400))
        };
        assert(classify_spec(
            CheckId::UnreferencedPublishedVersion,
            protected_ver,
            30,
            100,
        ) == Classification::NotEligible);
    }

    /// A non-positive threshold never turns a zero-size version into a
    /// savings claim.
    fn witness_zero_delta_zero_threshold() {
        assert(classify_spec(
            CheckId::UnreferencedPublishedVersion,
            ver_evidence(Some(0), Some(0), Some(400)),
            30,
            0,
        ) == Classification::BelowThreshold { delta: 0 });
    }

    /// Executable linkage for the fail-closed adverse case: the single
    /// executable body returns NotAssessed when the alias-reference
    /// observation is removed — never a savings claim.
    fn proves_missing_references_fail_closed_executable() {
        let result = classify(
            CheckId::UnreferencedPublishedVersion,
            ver_evidence(None, Some(262_144), Some(400)),
            30,
            100,
        );
        assert(result == Classification::NotAssessed(
            NotAssessedReason::MissingAliasReferences,
        ));
    }

    /// Executable linkage for the active counterexample: an invoked function
    /// is NotEligible through the same single executable body.
    fn proves_invoked_function_not_eligible_executable() {
        let result = classify(
            CheckId::UnusedFunctionHygiene,
            fn_evidence(Some(1), Some(30)),
            30,
            100,
        );
        assert(result == Classification::NotEligible);
    }

    fn main() {}
}
