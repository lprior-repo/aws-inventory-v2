macro_rules! stale_evidence_is_eligible {
    ($flux_core:ident; $versioning:expr, $age:expr, $gib:expr, $qualified:expr, $policy:expr) => {{
        $flux_core::stale_evidence_eligible($flux_core::StaleEvidenceInput {
            version_listing_complete: $versioning == Some(true),
            age_present: $age.is_some(),
            age_days: $age.unwrap_or_default(),
            gib_present: $gib.is_some(),
            noncurrent_gib: $gib.unwrap_or_default(),
            qualified_gib_present: $qualified.is_some(),
            age_qualified_gib: $qualified.unwrap_or_default(),
            lookback_days: $policy.lookback_days,
            minimum_gib: $policy.minimum_billable_quantity,
        })
    }};
}

macro_rules! marker_evidence_is_eligible {
    ($flux_core:ident; $versioning:expr, $lifecycle:expr, $cleanup:expr, $total:expr, $qualified:expr, $current:expr, $remaining:expr, $policy:expr) => {{
        $flux_core::marker_evidence_eligible($flux_core::MarkerEvidenceInput {
            version_listing_complete: $versioning == Some(true),
            lifecycle_present: $lifecycle.is_some(),
            lifecycle_enabled: $lifecycle == Some(true),
            cleanup_present: $cleanup.is_some(),
            cleanup_enabled: $cleanup == Some(true),
            count_present: $total.is_some(),
            count: $total.unwrap_or_default(),
            qualified_count_present: $qualified.is_some(),
            qualified_count: $qualified.unwrap_or_default(),
            minimum_count: $policy.minimum_billable_quantity,
            current_present: $current.is_some(),
            current: $current == Some(true),
            no_remaining_present: $remaining.is_some(),
            no_remaining: $remaining == Some(true),
        })
    }};
}

macro_rules! classify_entry_points {
    ($policy_for:ident, $flux_core:ident) => {
        #[cfg_attr(inventory_verus, verus_verify)]
        #[cfg_attr(inventory_verus, verus_spec(result => ensures
            result == policy_matches_spec(policy, check),
        ))]
        fn policy_matches_exec(policy: CheckPolicy, check: CheckId) -> bool {
            let expected = $policy_for(check);
            let result = policy.id == expected.id
                && policy.check == expected.check
                && policy.eligible_kind == expected.eligible_kind
                && policy.aws_source == expected.aws_source
                && policy.evidenced_signal == expected.evidenced_signal
                && policy.priced_quantity_units == expected.priced_quantity_units
                && policy.pricing_unit_authority == expected.pricing_unit_authority
                && policy.pricing_authority == expected.pricing_authority
                && policy.pricing_source == expected.pricing_source
                && policy.pricing_effective_date == expected.pricing_effective_date
                && policy.pricing_scope == expected.pricing_scope
                && policy.pricing_currency == expected.pricing_currency
                && policy.minimum_billable_quantity == expected.minimum_billable_quantity
                && policy.lookback_days == expected.lookback_days
                && policy.threshold == expected.threshold
                && policy.exclusions == expected.exclusions
                && policy.remediation == expected.remediation;
            #[cfg(inventory_verus)]
            proof! {
                reveal(policy_matches_spec);
                reveal(policy_for_spec);
                assert(expected.id@ == policy_for_spec(check).id@);
                assert(expected.check == policy_for_spec(check).check);
                assert(expected.eligible_kind@ == policy_for_spec(check).eligible_kind@);
                assert(expected.aws_source@ == policy_for_spec(check).aws_source@);
                assert(expected.evidenced_signal@ == policy_for_spec(check).evidenced_signal@);
                assert(expected.priced_quantity_units@ == policy_for_spec(check).priced_quantity_units@);
                assert(expected.pricing_unit_authority@ == policy_for_spec(check).pricing_unit_authority@);
                assert(expected.pricing_authority@ == policy_for_spec(check).pricing_authority@);
                assert(expected.pricing_source@ == policy_for_spec(check).pricing_source@);
                assert(expected.pricing_effective_date@ == policy_for_spec(check).pricing_effective_date@);
                assert(expected.pricing_scope@ == policy_for_spec(check).pricing_scope@);
                assert(expected.pricing_currency@ == policy_for_spec(check).pricing_currency@);
                assert(expected.minimum_billable_quantity == policy_for_spec(check).minimum_billable_quantity);
                assert(expected.lookback_days == policy_for_spec(check).lookback_days);
                assert(expected.threshold@ == policy_for_spec(check).threshold@);
                assert(expected.exclusions@ == policy_for_spec(check).exclusions@);
                assert(expected.remediation@ == policy_for_spec(check).remediation@);
                assert(result == policy_matches_spec(policy, check));
            }
            result
        }
        #[cfg_attr(inventory_verus, verus_verify)]
        #[cfg_attr(inventory_verus, verus_spec(result => ensures
            result == classify_spec(check, ev, rates),
        ))]
        #[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
        pub fn classify(check: CheckId, ev: BucketEvidence, rates: S3Rates) -> Classification {
            classify_with_policy(check, ev, rates, $policy_for(check))
        }

        #[cfg_attr(inventory_verus, verus_verify)]
        #[cfg_attr(inventory_verus, verus_spec(result => ensures
            result == if !policy_matches_spec(policy, check) {
                Classification::NotEligible
            } else {
                classify_with_policy_spec(check, ev, policy)
            },
        ))]
        pub fn classify_with_policy(
            check: CheckId,
            ev: BucketEvidence,
            _rates: S3Rates,
            policy: CheckPolicy,
        ) -> Classification {
            let policy_matches = policy_matches_exec(policy, check);
            let result = classify_body!(
                policy_matches,
                ev.protection == BucketProtection::Unprotected,
                check,
                ev,
                policy,
                $flux_core
            );
            #[cfg(inventory_verus)]
            proof! {
                assert(policy_matches == policy_matches_spec(policy, check));
                assert(result == if !policy_matches_spec(policy, check) {
                    Classification::NotEligible
                } else {
                    classify_with_policy_spec(check, ev, policy)
                });
            }
            result
        }
    };
}

macro_rules! classify_body {
    ($valid_policy:expr, $eligible_protection:expr, $check:expr, $ev:expr, $policy:expr, $flux_core:ident) => {{
        if !$valid_policy {
            Classification::NotEligible
        } else if $ev.versioning != VersioningState::Enabled || !($eligible_protection) {
            Classification::NotEligible
        } else if $ev.version_listing_complete != Some(true) {
            Classification::NotAssessed(NotAssessedReason::IncompleteVersionListing)
        } else {
            match $check {
                CheckId::StaleNoncurrentVersions => {
                    let invalid = matches!($ev.oldest_noncurrent_age_days, Some(age) if age < 0)
                        || matches!($ev.noncurrent_gib, Some(gib) if gib < 0)
                        || matches!($ev.age_qualified_noncurrent_gib, Some(gib) if gib < 0)
                        || matches!(
                            ($ev.noncurrent_gib, $ev.age_qualified_noncurrent_gib),
                            (Some(total), Some(qualified)) if qualified > total
                        );
                    if invalid {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else {
                        match $ev.oldest_noncurrent_age_days {
                            None => Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
                            Some(age) => match $ev.noncurrent_gib {
                                None => Classification::NotAssessed(
                                    NotAssessedReason::MissingNoncurrentGib,
                                ),
                                Some(gib) => match $ev.age_qualified_noncurrent_gib {
                                    None => Classification::NotAssessed(
                                        NotAssessedReason::MissingAgeQualifiedNoncurrentGib,
                                    ),
                                    Some(_) if age < $policy.lookback_days => {
                                        Classification::NotEligible
                                    }
                                    Some(qualified)
                                        if qualified < $policy.minimum_billable_quantity =>
                                    {
                                        Classification::NotEligible
                                    }
                                    Some(qualified)
                                        if         stale_evidence_is_eligible!(
            $flux_core;
                                            $ev.version_listing_complete,
                                            Some(age),
                                            Some(gib),
                                            Some(qualified),
                                            $policy
                                        ) =>
                                    {
                                        Classification::NotAssessed(
                                            NotAssessedReason::MissingStaleRate,
                                        )
                                    }
                                    Some(_) => Classification::NotEligible,
                                },
                            },
                        }
                    }
                }
                CheckId::ExpiredDeleteMarkers => {
                    let invalid = matches!($ev.expired_delete_marker_count, Some(count) if count < 0)
                        || matches!(
                            $ev.individually_qualified_expired_delete_marker_count,
                            Some(count) if count < 0
                        )
                        || matches!(
                            (
                                $ev.expired_delete_marker_count,
                                $ev.individually_qualified_expired_delete_marker_count
                            ),
                            (Some(total), Some(qualified)) if qualified > total
                        );
                    if invalid {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else {
                        match (
                            $ev.expired_delete_marker_count,
                            $ev.individually_qualified_expired_delete_marker_count,
                        ) {
                            (None, _) | (_, None) => Classification::NotAssessed(
                                NotAssessedReason::MissingMarkerCount,
                            ),
                            (Some(total), Some(qualified)) => {
                                match $ev.expired_marker_lifecycle_enabled {
                                    None => Classification::NotAssessed(
                                        NotAssessedReason::MissingMarkerLifecycle,
                                    ),
                                    Some(false) => super::Classification::NotEligible,
                                    Some(true) => match $ev.expired_marker_cleanup_action_enabled {
                                        None => Classification::NotAssessed(
                                            NotAssessedReason::MissingMarkerCleanupAction,
                                        ),
                                        Some(false) => super::Classification::NotEligible,
                                        Some(true) if total == 0 || qualified < $policy.minimum_billable_quantity => {
                                            Classification::NotEligible
                                        }
                                        Some(true) => match $ev.expired_markers_are_current {
                                            None => Classification::NotAssessed(
                                                NotAssessedReason::MissingMarkerCurrentStatus,
                                            ),
                                            Some(false) => super::Classification::NotEligible,
                                            Some(true) => match $ev.no_remaining_object_versions {
                                                None => Classification::NotAssessed(
                                                    NotAssessedReason::MissingRemainingObjectVersions,
                                                ),
                                                Some(false) => super::Classification::NotEligible,
                                                Some(true) => {
                                                    let eligible = marker_evidence_is_eligible!(
                                                        $flux_core;
                                                        $ev.version_listing_complete,
                                                        $ev.expired_marker_lifecycle_enabled,
                                                        $ev.expired_marker_cleanup_action_enabled,
                                                        Some(total),
                                                        Some(qualified),
                                                        $ev.expired_markers_are_current,
                                                        $ev.no_remaining_object_versions,
                                                        $policy
                                                    );
                                                    if eligible {
                                                        Classification::NotAssessed(
                                                            NotAssessedReason::MissingMarkerRate,
                                                        )
                                                    } else {
                                                        Classification::NotEligible
                                                    }
                                                }
                                            },
                                        },
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
    }};
}
