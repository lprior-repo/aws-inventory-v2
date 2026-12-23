#[path = "../../crates/assessment/src/waste/ws302/flux_core.rs"]
mod production;

#[cfg_attr(flux, flux::sig(fn(input: production::StaleEvidenceInput[@listing_complete, @age_present, @age, @gib_present, @gib, @qualified_gib_present, @qualified_gib, @lookback, @minimum]) -> bool{v: v == (listing_complete && age_present && gib_present && age >= 0 && gib >= 0 && age >= lookback && qualified_gib_present && qualified_gib >= 0 && qualified_gib <= gib && qualified_gib >= minimum)}))]
fn stale_threshold_matches_production(input: production::StaleEvidenceInput) -> bool {
    production::stale_evidence_eligible(input)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn stale_ages_above_lookback_are_included() -> bool {
    stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: 92,
        gib_present: true,
        noncurrent_gib: 1,
        qualified_gib_present: true,
        age_qualified_gib: 1,
        lookback_days: 91,
        minimum_gib: 1,
    }) && stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: 96,
        gib_present: true,
        noncurrent_gib: 1,
        qualified_gib_present: true,
        age_qualified_gib: 1,
        lookback_days: 91,
        minimum_gib: 1,
    })
}

#[cfg_attr(flux, flux::sig(fn(input: production::MarkerEvidenceInput[@listing_complete, @lifecycle_present, @lifecycle_enabled, @cleanup_present, @cleanup_enabled, @count_present, @count, @qualified_count_present, @qualified_count, @minimum, @current_present, @current, @no_remaining_present, @no_remaining]) -> bool{v: v == (listing_complete && lifecycle_present && lifecycle_enabled && cleanup_present && cleanup_enabled && count_present && qualified_count_present && count >= 0 && qualified_count >= 0 && qualified_count <= count && qualified_count >= minimum && current_present && current && no_remaining_present && no_remaining)}))]
fn marker_threshold_matches_production(input: production::MarkerEvidenceInput) -> bool {
    production::marker_evidence_eligible(input)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn stale_exact_lookback_and_gib_minimum_are_included() -> bool {
    stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: 91,
        gib_present: true,
        noncurrent_gib: 1,
        qualified_gib_present: true,
        age_qualified_gib: 1,
        lookback_days: 91,
        minimum_gib: 1,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn stale_one_day_and_gib_above_minimum_are_included() -> bool {
    stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: 92,
        gib_present: true,
        noncurrent_gib: 2,
        qualified_gib_present: true,
        age_qualified_gib: 2,
        lookback_days: 91,
        minimum_gib: 1,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn incomplete_stale_version_listing_is_rejected() -> bool {
    stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: false,
        age_present: true,
        age_days: 91,
        gib_present: true,
        noncurrent_gib: 1,
        qualified_gib_present: true,
        age_qualified_gib: 1,
        lookback_days: 91,
        minimum_gib: 1,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn stale_one_day_below_lookback_is_rejected() -> bool {
    stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: 90,
        gib_present: true,
        noncurrent_gib: 1,
        qualified_gib_present: true,
        age_qualified_gib: 1,
        lookback_days: 91,
        minimum_gib: 1,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn stale_one_gib_below_minimum_is_rejected() -> bool {
    stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: 91,
        gib_present: true,
        noncurrent_gib: 0,
        qualified_gib_present: true,
        age_qualified_gib: 0,
        lookback_days: 91,
        minimum_gib: 1,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn stale_total_without_age_qualified_minimum_is_rejected() -> bool {
    stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: 91,
        gib_present: true,
        noncurrent_gib: 100,
        qualified_gib_present: true,
        age_qualified_gib: 0,
        lookback_days: 91,
        minimum_gib: 1,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn only_half_gib_qualifies_even_if_aggregate_is_large() -> bool {
    stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: 96,
        gib_present: true,
        noncurrent_gib: 100,
        qualified_gib_present: true,
        age_qualified_gib: 0,
        lookback_days: 91,
        minimum_gib: 1,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn stale_missing_or_negative_evidence_is_rejected() -> bool {
    !stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: false,
        age_days: 91,
        gib_present: true,
        noncurrent_gib: 1,
        qualified_gib_present: true,
        age_qualified_gib: 1,
        lookback_days: 91,
        minimum_gib: 1,
    }) && !stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: -1,
        gib_present: true,
        noncurrent_gib: 1,
        qualified_gib_present: true,
        age_qualified_gib: 1,
        lookback_days: 90,
        minimum_gib: 1,
    }) && !stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: 90,
        gib_present: true,
        noncurrent_gib: -1,
        qualified_gib_present: true,
        age_qualified_gib: 1,
        lookback_days: 90,
        minimum_gib: 1,
    }) && !stale_threshold_matches_production(production::StaleEvidenceInput {
        version_listing_complete: true,
        age_present: true,
        age_days: 91,
        gib_present: true,
        noncurrent_gib: 1,
        qualified_gib_present: false,
        age_qualified_gib: 1,
        lookback_days: 91,
        minimum_gib: 1,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn marker_exact_count_minimum_with_lifecycle_and_expiry_facts_is_included() -> bool {
    marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn marker_expiry_action_is_required() -> bool {
    marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: false,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn marker_one_above_minimum_with_lifecycle_is_included() -> bool {
    marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 2,
        qualified_count_present: true,
        qualified_count: 2,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn incomplete_marker_version_listing_is_rejected() -> bool {
    marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: false,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn marker_one_below_minimum_is_rejected() -> bool {
    marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: 0,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn marker_missing_disabled_or_negative_evidence_is_rejected() -> bool {
    !marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: false,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    }) && !marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: false,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    }) && !marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: -1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    }) && !marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: false,
        count: 1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    }) && !marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: -1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    }) && !marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: false,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    }) && !marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: false,
        no_remaining_present: true,
        no_remaining: true,
    }) && !marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: false,
        no_remaining: true,
    }) && !marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 1,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: false,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn total_markers_do_not_substitute_for_individually_qualified_count() -> bool {
    marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 2500,
        qualified_count_present: true,
        qualified_count: 0,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    })
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn individually_qualified_subset_meets_minimum_when_every_expired_marker_has_source_facts() -> bool
{
    marker_threshold_matches_production(production::MarkerEvidenceInput {
        version_listing_complete: true,
        lifecycle_present: true,
        lifecycle_enabled: true,
        cleanup_present: true,
        cleanup_enabled: true,
        count_present: true,
        count: 2500,
        qualified_count_present: true,
        qualified_count: 1,
        minimum_count: 1,
        current_present: true,
        current: true,
        no_remaining_present: true,
        no_remaining: true,
    })
}
