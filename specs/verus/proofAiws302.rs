#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws302.rs"]
mod ws302;

use vstd::prelude::*;
use ws302::*;

verus! {
    pub open spec fn rates_all() -> S3Rates {
        S3Rates {
            noncurrent_per_gib_month: Some(5),
            marker_per_1000_month: Some(30),
        }
    }

    pub open spec fn policy_stale() -> CheckPolicy {
        CheckPolicy {
            id: "ws302.stale_noncurrent_versions",
            check: CheckId::StaleNoncurrentVersions,
            eligible_kind: "s3.bucket.versioning_enabled",
            aws_source: "s3:ListObjectVersions",
            signal_units: "days",
            lookback_days: 90,
            threshold_cents: 400,
            exclusions: "object-lock/legal-hold buckets block cleanup guidance",
            remediation: "lifecycle transition or expire noncurrent versions past the lookback",
        }
    }

    pub open spec fn policy_marker() -> CheckPolicy {
        CheckPolicy {
            id: "ws302.expired_delete_markers",
            check: CheckId::ExpiredDeleteMarkers,
            eligible_kind: "s3.bucket.versioning_enabled",
            aws_source: "s3:ListObjectVersions+s3:GetLifecycleConfiguration",
            signal_units: "days",
            lookback_days: 30,
            threshold_cents: 50,
            exclusions: "buckets without a proven expire-delete-markers window are not assessed",
            remediation: "remove delete markers older than the lifecycle window",
        }
    }

    pub open spec fn ev(
        versioning: VersioningState,
        protection: BucketProtection,
        gib: Option<i128>,
        age: Option<i128>,
        count: Option<i128>,
        marker_age: Option<i128>,
        window: Option<i128>,
    ) -> BucketEvidence {
        BucketEvidence {
            versioning,
            protection,
            noncurrent_gib: gib,
            oldest_noncurrent_age_days: age,
            delete_marker_count: count,
            oldest_marker_age_days: marker_age,
            marker_expire_days: window,
        }
    }

    /// Unprotected stale bucket, 100 GiB at 95 days: 100 * 5 = 500 >= 400
    /// => Priced(500), and guidance names expiry because the bucket is unprotected.
    fn witness_stale_priced_and_guidance() {
        let e = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(100),
            Some(95),
            None,
            None,
            None,
        );
        let c = classify(CheckId::StaleNoncurrentVersions, e, rates_all(), policy_stale());
        assert(c == Classification::Priced { monthly_cents: 500 });
        assert(guidance(c, e, CheckId::StaleNoncurrentVersions)
            == Some(Remediation::ExpireNoncurrentVersions));
    }

    /// Boundary exactness on both sides: age 90 == lookback 90 => Priced(500);
    /// age 89 => BelowThreshold(0). No off-by-one on either side.
    fn witness_stale_boundary_both_sides() {
        let at = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(100),
            Some(90),
            None,
            None,
            None,
        );
        let below = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(100),
            Some(89),
            None,
            None,
            None,
        );
        assert(classify(CheckId::StaleNoncurrentVersions, at, rates_all(), policy_stale())
            == Classification::Priced { monthly_cents: 500 });
        assert(classify(CheckId::StaleNoncurrentVersions, below, rates_all(), policy_stale())
            == Classification::BelowThreshold { delta_cents: 0 });
    }

    /// Markers price whole thousands only: 2500 markers => 2 * 30 = 60 >= 50
    /// => Priced(60) with marker guidance; 999 markers => 0 whole thousands
    /// => BelowThreshold(0), never priced at a guess.
    fn witness_markers_whole_thousands_only() {
        let e = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(40),
            Some(30),
        );
        let c = classify(CheckId::ExpiredDeleteMarkers, e, rates_all(), policy_marker());
        assert(c == Classification::Priced { monthly_cents: 60 });
        assert(guidance(c, e, CheckId::ExpiredDeleteMarkers)
            == Some(Remediation::RemoveExpiredMarkers));
        let r = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(999),
            Some(40),
            Some(30),
        );
        assert(classify(CheckId::ExpiredDeleteMarkers, r, rates_all(), policy_marker())
            == Classification::BelowThreshold { delta_cents: 0 });
    }

    /// Marker window boundary: age 30 == window 30 => Priced(150);
    /// age 29 => BelowThreshold(0).
    fn witness_marker_window_boundary() {
        let at = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(5000),
            Some(30),
            Some(30),
        );
        let below = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(5000),
            Some(29),
            Some(30),
        );
        assert(classify(CheckId::ExpiredDeleteMarkers, at, rates_all(), policy_marker())
            == Classification::Priced { monthly_cents: 150 });
        assert(classify(CheckId::ExpiredDeleteMarkers, below, rates_all(), policy_marker())
            == Classification::BelowThreshold { delta_cents: 0 });
    }

    /// Removing the lifecycle window — the observation interval — makes the
    /// marker check NotAssessed(MissingMarkerWindow): no savings, no guidance.
    fn witness_missing_window_not_assessed() {
        let e = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(5000),
            Some(40),
            None,
        );
        let c = classify(CheckId::ExpiredDeleteMarkers, e, rates_all(), policy_marker());
        assert(c == Classification::NotAssessed(NotAssessedReason::MissingMarkerWindow));
        assert(guidance(c, e, CheckId::ExpiredDeleteMarkers) == None);
    }

    /// Adverse inputs never produce a savings claim: missing stale age,
    /// suspended versioning, and a negative rate each map to a non-priced
    /// classification with no guidance.
    fn witness_adverse_inputs_never_price() {
        let missing_age = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(100),
            None,
            None,
            None,
            None,
        );
        assert(classify(CheckId::StaleNoncurrentVersions, missing_age, rates_all(), policy_stale())
            == Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge));
        let suspended = ev(
            VersioningState::Suspended,
            BucketProtection::Unprotected,
            Some(100),
            Some(95),
            None,
            None,
            None,
        );
        assert(classify(CheckId::StaleNoncurrentVersions, suspended, rates_all(), policy_stale())
            == Classification::NotEligible);
        let neg_rate = S3Rates {
            noncurrent_per_gib_month: Some(-5),
            marker_per_1000_month: Some(30),
        };
        let priced_e = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(100),
            Some(95),
            None,
            None,
            None,
        );
        assert(classify(CheckId::StaleNoncurrentVersions, priced_e, neg_rate, policy_stale())
            == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    }

    /// Protection blocks stale cleanup guidance on a priced bucket (object
    /// lock / legal hold prevent expiry); marker guidance is never blocked.
    fn witness_protection_blocks_stale_guidance_only() {
        let locked = ev(
            VersioningState::Enabled,
            BucketProtection::ObjectLockEnabled,
            Some(100),
            Some(95),
            None,
            None,
            None,
        );
        let priced = Classification::Priced { monthly_cents: 500 };
        assert(guidance(priced, locked, CheckId::StaleNoncurrentVersions) == None);
        let hold = ev(
            VersioningState::Enabled,
            BucketProtection::LegalHoldActive,
            None,
            None,
            Some(5000),
            Some(40),
            Some(30),
        );
        assert(guidance(
            Classification::Priced { monthly_cents: 150 },
            hold,
            CheckId::ExpiredDeleteMarkers,
        ) == Some(Remediation::RemoveExpiredMarkers));
    }

    /// Symbolic either-side invariant: Priced iff amount > 0 and amount >=
    /// threshold, savings exactly amount; BelowThreshold exactly otherwise.
    fn witness_either_side_symbolic() {
        assert(forall|amount: int, threshold: int| either_side(amount, threshold));
    }

    /// Symbolic stale arithmetic: for any proven non-negative gib and rate,
    /// stale_cents == gib * rate — pricing is exact multiplication, never a
    /// guess.
    fn witness_stale_cents_symbolic() {
        assert(forall|gib: i128, rate: i128|
            gib >= 0 && rate >= 0 ==>
            stale_cents(
                ev(
                    VersioningState::Enabled,
                    BucketProtection::Unprotected,
                    Some(gib),
                    Some(95),
                    None,
                    None,
                    None,
                ),
                rate,
            ) == gib@ * rate@);
    }

    /// Symbolic marker arithmetic: pricing uses whole thousands only, so the
    /// amount for count < 1000 is zero and can never reach a positive threshold.
    fn witness_marker_remainder_unpriced() {
        assert(forall|rate: i128|
            rate >= 0 ==>
            marker_cents(
                ev(
                    VersioningState::Enabled,
                    BucketProtection::Unprotected,
                    None,
                    None,
                    Some(999),
                    Some(40),
                    Some(30),
                ),
                rate,
            ) == 0);
    }
}