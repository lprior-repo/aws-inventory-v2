use super::{
    BucketEvidence, CheckId, CheckPolicy, Classification, NotAssessedReason, VersioningState,
};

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
                CheckId::StaleNoncurrentVersions => match $ev.oldest_noncurrent_age_days {
                    None => Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
                    Some(age) => {
                        let invalid = age < 0
                            || matches!($ev.noncurrent_gib, Some(gib) if gib < 0)
                            || matches!($ev.age_qualified_noncurrent_gib, Some(gib) if gib < 0)
                            || matches!(
                                ($ev.noncurrent_gib, $ev.age_qualified_noncurrent_gib),
                                (Some(total), Some(qualified)) if qualified > total
                            );
                        if invalid {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else {
                            match $ev.noncurrent_gib {
                                None => Classification::NotAssessed(
                                    NotAssessedReason::MissingNoncurrentGib,
                                ),
                                Some(gib)
                                    if age < $policy.lookback_days
                                        || gib < $policy.minimum_billable_quantity =>
                                {
                                    Classification::NotEligible
                                }
                                Some(_) => match $ev.age_qualified_noncurrent_gib {
                                    None => Classification::NotAssessed(
                                        NotAssessedReason::MissingAgeQualifiedNoncurrentGib,
                                    ),
                                    Some(qualified)
                                        if qualified >= $policy.minimum_billable_quantity =>
                                    {
                                        Classification::NotAssessed(
                                            NotAssessedReason::MissingStaleRate,
                                        )
                                    }
                                    Some(_) => Classification::NotEligible,
                                },
                            }
                        }
                    }
                },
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
                            (Some(_), Some(qualified)) => {
                                match $ev.expired_delete_marker_lifecycle_enabled {
                                    None => Classification::NotAssessed(
                                        NotAssessedReason::MissingMarkerLifecycle,
                                    ),
                                    Some(false) => Classification::NotEligible,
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
                                            Some(true)
                                                if qualified
                                                    < $policy.minimum_billable_quantity =>
                                            {
                                                Classification::NotEligible
                                            }
                                            Some(true) => Classification::NotAssessed(
                                                NotAssessedReason::MissingMarkerRate,
                                            ),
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
