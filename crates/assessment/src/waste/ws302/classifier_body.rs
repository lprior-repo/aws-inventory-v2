use super::{CheckId, Classification, NotAssessedReason, VersioningState};

#[cfg(not(inventory_verus))]
macro_rules! stale_evidence_is_eligible {
    ($versioning:expr, $age:expr, $gib:expr, $qualified:expr, $policy:expr) => {{
        crate::waste::ws302::flux_core::stale_evidence_eligible(
            crate::waste::ws302::flux_core::StaleEvidenceInput {
                version_listing_complete: $versioning == Some(true),
                age_present: $age.is_some(),
                age_days: $age.unwrap_or_default(),
                gib_present: $gib.is_some(),
                noncurrent_gib: $gib.unwrap_or_default(),
                qualified_gib_present: $qualified.is_some(),
                age_qualified_gib: $qualified.unwrap_or_default(),
                lookback_days: $policy.lookback_days,
                minimum_gib: $policy.minimum_billable_quantity,
            },
        )
    }};
}

#[cfg(inventory_verus)]
macro_rules! stale_evidence_is_eligible {
    ($versioning:expr, $age:expr, $gib:expr, $qualified:expr, $policy:expr) => {
        $versioning == Some(true)
            && $age.is_some()
            && $age.unwrap_or_default() >= $policy.lookback_days
            && $gib.is_some()
            && $gib.unwrap_or_default() > 0
            && $qualified.is_some()
            && $qualified.unwrap_or_default() > 0
            && $qualified.unwrap_or_default() >= $policy.minimum_billable_quantity
            && $qualified.unwrap_or_default() <= $gib.unwrap_or_default()
    };
}

#[cfg(not(inventory_verus))]
macro_rules! marker_evidence_is_eligible {
    ($versioning:expr, $lifecycle:expr, $cleanup:expr, $total:expr, $qualified:expr, $current:expr, $remaining:expr, $policy:expr) => {{
        crate::waste::ws302::flux_core::marker_evidence_eligible(
            crate::waste::ws302::flux_core::MarkerEvidenceInput {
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
            },
        )
    }};
}

#[cfg(inventory_verus)]
macro_rules! marker_evidence_is_eligible {
    ($versioning:expr, $lifecycle:expr, $cleanup:expr, $total:expr, $qualified:expr, $current:expr, $remaining:expr, $policy:expr) => {
        $versioning == Some(true)
            && $lifecycle == Some(true)
            && $cleanup == Some(true)
            && $total.is_some()
            && $total.unwrap_or_default() > 0
            && $qualified.is_some()
            && $qualified.unwrap_or_default() > 0
            && $qualified.unwrap_or_default() >= $policy.minimum_billable_quantity
            && $current == Some(true)
            && $remaining == Some(true)
    };
}

macro_rules! classify_body {
    ($valid_policy:expr, $eligible_protection:expr, $check:expr, $ev:expr, $policy:expr) => {{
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
                                        if stale_evidence_is_eligible!(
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
                                    Some(false) => Classification::NotEligible,
                                    Some(true) => match $ev.expired_marker_cleanup_action_enabled {
                                        None => Classification::NotAssessed(
                                            NotAssessedReason::MissingMarkerCleanupAction,
                                        ),
                                        Some(false) => Classification::NotEligible,
                                        Some(true) if total == 0 || qualified < $policy.minimum_billable_quantity => {
                                            Classification::NotEligible
                                        }
                                        Some(true) => match $ev.expired_markers_are_current {
                                            None => Classification::NotAssessed(
                                                NotAssessedReason::MissingMarkerCurrentStatus,
                                            ),
                                            Some(false) => Classification::NotEligible,
                                            Some(true) => match $ev.no_remaining_object_versions {
                                                None => Classification::NotAssessed(
                                                    NotAssessedReason::MissingRemainingObjectVersions,
                                                ),
                                                Some(false) => Classification::NotEligible,
                                                Some(true) => {
                                                    let eligible = marker_evidence_is_eligible!(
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
