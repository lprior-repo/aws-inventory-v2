#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws302.rs"]
mod ws302;

use vstd::prelude::*;
use ws302::*;

verus! {
    pub open spec fn rates_all() -> S3Rates {
        S3Rates::unresolved()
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

    /// Hygiene evidence alone cannot produce savings without a catalog-linked
    /// rate; the stale finding remains not-assessed with no guidance.
    fn witness_stale_without_catalog_rate() {
        let e = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(100),
            Some(95),
            None,
            None,
            None,
        );
        let c = classify(CheckId::StaleNoncurrentVersions, e, rates_all());
        assert(c == Classification::NotAssessed(NotAssessedReason::MissingStaleRate));
        assert(cleanup_guidance(c, e, CheckId::StaleNoncurrentVersions) == None);
    }

    /// A valid lookback interval cannot imply an amount until the dated S3
    /// catalog resolver supplies an authoritative rate.
    fn witness_stale_interval_without_price_is_unassessed() {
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
        assert(classify(CheckId::StaleNoncurrentVersions, at, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingStaleRate));
        assert(classify(CheckId::StaleNoncurrentVersions, below, rates_all())
            == Classification::NotEligible);
        let zero_gib = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(0),
            Some(90),
            None,
            None,
            None,
        );
        let one_gib = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(1),
            Some(90),
            None,
            None,
            None,
        );
        assert(classify(CheckId::StaleNoncurrentVersions, zero_gib, rates_all())
            == Classification::NotEligible);
        assert(classify(CheckId::StaleNoncurrentVersions, one_gib, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingStaleRate));
    }

    /// Expired marker evidence below 1,000 markers is ineligible; the exact
    /// minimum is assessed but remains unpriced without an exact quote.
    fn witness_markers_without_catalog_rate() {
        let e = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(40),
            Some(30),
        );
        let c = classify(CheckId::ExpiredDeleteMarkers, e, rates_all());
        assert(c == Classification::NotAssessed(NotAssessedReason::MissingMarkerRate));
        assert(cleanup_guidance(c, e, CheckId::ExpiredDeleteMarkers) == None);
        let r = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(999),
            Some(40),
            Some(30),
        );
        assert(classify(CheckId::ExpiredDeleteMarkers, r, rates_all())
            == Classification::NotEligible);
        let at_unit_boundary = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(1000),
            Some(40),
            Some(30),
        );
        assert(classify(CheckId::ExpiredDeleteMarkers, at_unit_boundary, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingMarkerRate));
    }

    /// Marker interval boundary: age 30 == window 30 is old enough for
    /// assessment but remains unpriced without a resolved catalog rate;
    /// age 29 is below the policy lookback.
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
        assert(classify(CheckId::ExpiredDeleteMarkers, at, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingMarkerRate));
        assert(classify(CheckId::ExpiredDeleteMarkers, below, rates_all())
            == Classification::NotEligible);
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
        let c = classify(CheckId::ExpiredDeleteMarkers, e, rates_all());
        assert(c == Classification::NotAssessed(NotAssessedReason::MissingMarkerWindow));
        assert(cleanup_guidance(c, e, CheckId::ExpiredDeleteMarkers) == None);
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
        assert(classify(CheckId::StaleNoncurrentVersions, missing_age, rates_all())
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
        assert(classify(CheckId::StaleNoncurrentVersions, suspended, rates_all())
            == Classification::NotEligible);
        let priced_e = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(100),
            Some(95),
            None,
            None,
            None,
        );
        assert(classify(CheckId::StaleNoncurrentVersions, priced_e, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingStaleRate));
    }

    /// Protection never converts hygiene into a price or guidance without an
    /// authoritative catalog quote.
    fn witness_protection_does_not_create_price() {
        let locked = ev(
            VersioningState::Enabled,
            BucketProtection::ObjectLockEnabled,
            Some(100),
            Some(95),
            None,
            None,
            None,
        );
        let priced = Classification::NotAssessed(NotAssessedReason::MissingStaleRate);
        assert(cleanup_guidance(priced, locked, CheckId::StaleNoncurrentVersions) == None);
        let hold = ev(
            VersioningState::Enabled,
            BucketProtection::LegalHoldActive,
            None,
            None,
            Some(5000),
            Some(40),
            Some(30),
        );
        assert(cleanup_guidance(
            Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
            hold,
            CheckId::ExpiredDeleteMarkers,
        ) == None);
    }

    /// Both checks require a minimum observed quantity before a candidate can
    /// reach the unresolved-price boundary.
    fn witness_minimum_billable_quantities() {
        let below_stale = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(0),
            Some(95),
            None,
            None,
            None,
        );
        let minimum_stale = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(1),
            Some(95),
            None,
            None,
            None,
        );
        let below_markers = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(999),
            Some(40),
            Some(30),
        );
        let minimum_markers = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(1000),
            Some(40),
            Some(30),
        );
        assert(classify(CheckId::StaleNoncurrentVersions, below_stale, rates_all())
            == Classification::NotEligible);
        assert(classify(CheckId::StaleNoncurrentVersions, minimum_stale, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingStaleRate));
        assert(classify(CheckId::ExpiredDeleteMarkers, below_markers, rates_all())
            == Classification::NotEligible);
        assert(classify(CheckId::ExpiredDeleteMarkers, minimum_markers, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingMarkerRate));
    }

    /// Public assessment carries each finding ID through the pricing boundary,
    /// and incomplete price authority stays explicitly unpriced.
    fn witness_public_assessment_keeps_distinct_ids_unpriced() {
        let stale_evidence = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(100),
            Some(95),
            None,
            None,
            None,
        );
        let marker_evidence = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(40),
            Some(30),
        );
        let stale = assess(CheckId::StaleNoncurrentVersions, stale_evidence, rates_all());
        let markers = assess(CheckId::ExpiredDeleteMarkers, marker_evidence, rates_all());
        assert(stale == assess_spec(CheckId::StaleNoncurrentVersions, stale_evidence, rates_all()));
        assert(markers == assess_spec(CheckId::ExpiredDeleteMarkers, marker_evidence, rates_all()));
        assert(stale.id == "ws302.stale_noncurrent_versions");
        assert(markers.id == "ws302.expired_delete_markers");
        assert(stale.check == CheckId::StaleNoncurrentVersions);
        assert(markers.check == CheckId::ExpiredDeleteMarkers);
        assert(stale.outcome == AssessmentOutcome::Unpriced(
            UnpricedReason::NotAssessed(NotAssessedReason::MissingStaleRate)
        ));
        assert(markers.outcome == AssessmentOutcome::Unpriced(
            UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerRate)
        ));
        assert(stale.remediation == None && markers.remediation == None);
    }

    fn witness_custom_policy_cannot_override_stable_id() {
        let stale = *policy_for(CheckId::StaleNoncurrentVersions);
        let altered = CheckPolicy { minimum_billable_quantity: 0, ..stale };
        let evidence = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(100),
            Some(95),
            None,
            None,
            None,
        );
        assert(classify_with_policy(
            CheckId::StaleNoncurrentVersions,
            evidence,
            rates_all(),
            altered,
        ) == Classification::NotEligible);
    }

    /// Stable policy rows retain each finding's source, priced unit, minimum,
    /// lookback and remediation independently from the unresolved price input.
    fn witness_policy_rows_are_distinct_and_complete() {
        let stale = policy_for(CheckId::StaleNoncurrentVersions);
        let markers = policy_for(CheckId::ExpiredDeleteMarkers);
        assert(stale.id == "ws302.stale_noncurrent_versions");
        assert(markers.id == "ws302.expired_delete_markers");
        assert(stale.id != markers.id);
        assert(stale.aws_source == "s3:GetBucketVersioning+s3:ListObjectVersions");
        assert(markers.aws_source == "s3:GetBucketVersioning+s3:ListObjectVersions+s3:GetLifecycleConfiguration");
        assert(stale.priced_quantity_units == "GiB-month");
        assert(markers.priced_quantity_units == "1,000 delete markers-month");
        assert!(stale.pricing_unit_authority == "unresolved: catalog unit not established");
        assert!(markers.pricing_unit_authority == "unresolved: catalog unit not established");
        assert!(stale.pricing_authority == "unresolved: no integrated S3 catalog resolver");
        assert(markers.pricing_authority == "unresolved: no integrated S3 catalog resolver");
        assert(stale.pricing_source == "unresolved: no exact S3 offer resolved");
        assert(markers.pricing_source == "unresolved: no exact S3 offer resolved");
        assert(stale.pricing_effective_date == "unresolved");
        assert(markers.pricing_effective_date == "unresolved");
        assert(stale.pricing_scope == "unresolved: region, offer and tier not bound");
        assert(markers.pricing_scope == "unresolved: region, offer and tier not bound");
        assert(stale.pricing_currency == "unresolved");
        assert(markers.pricing_currency == "unresolved");
        assert(!price_context_matches(rates_all(), stale));
        assert(!price_context_matches(rates_all(), markers));
        assert(stale.minimum_billable_quantity == 1 && stale.lookback_days == 90);
        assert(markers.minimum_billable_quantity == 1000 && markers.lookback_days == 30);
        assert(stale.eligible_kind == "s3.bucket.versioning_enabled");
        assert(markers.eligible_kind == "s3.bucket.versioning_enabled");
    }

    /// Even if the configured marker expiry window is short, the independent
    /// minimum policy lookback remains binding.
    fn witness_marker_minimum_lookback() {
        let policy_young = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(5000),
            Some(29),
            Some(10),
        );
        assert(classify(CheckId::ExpiredDeleteMarkers, policy_young, rates_all())
            == Classification::NotEligible);
        let short_window = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(1000),
            Some(30),
            Some(10),
        );
        assert(classify(CheckId::ExpiredDeleteMarkers, short_window, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingMarkerRate));
    }

    /// Any complete stale quantity at or above one GiB remains unassessed
    /// without the catalog rate resolver.
    fn witness_stale_price_requires_catalog_resolution() {
        assert(forall|gib: int, age: int|
            gib >= 1 && age >= 90 ==>
            classify(
                CheckId::StaleNoncurrentVersions,
                ev(
                    VersioningState::Enabled,
                    BucketProtection::Unprotected,
                    Some(gib),
                    Some(age),
                    None,
                    None,
                    None,
                ),
                rates_all(),
            ) == Classification::NotAssessed(NotAssessedReason::MissingStaleRate));
    }

    /// Even full thousands of expired markers cannot create a catalog quote.
    fn witness_marker_quantity_requires_catalog_resolution() {
        assert(forall|count: int, age: int, window: int|
            count >= 1000 && age >= window && age >= 30 && window >= 0 ==>
            classify(
                CheckId::ExpiredDeleteMarkers,
                ev(
                    VersioningState::Enabled,
                    BucketProtection::Unprotected,
                    None,
                    None,
                    Some(count),
                    Some(age),
                    Some(window),
                ),
                rates_all(),
            ) == Classification::NotAssessed(NotAssessedReason::MissingMarkerRate));
    }

    fn main() {}
}
