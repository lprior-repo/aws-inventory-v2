#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn strings_equal_spec(left: &str, right: &str) -> bool {
        left@ == right@
    }

    pub open spec fn field_matches_spec(selected: bool, known: bool, equal: bool) -> bool {
        !selected || !known || equal
    }

    pub open spec fn scope_parent_compatible_spec(
        parent_resource_compatible: bool,
        scope_fields_compatible: bool,
    ) -> bool {
        parent_resource_compatible && scope_fields_compatible
    }

    pub open spec fn resource_compatible_spec(
        account_compatible: bool,
        region_compatible: bool,
        service_compatible: bool,
        lifecycle_compatible: bool,
    ) -> bool {
        account_compatible && region_compatible && service_compatible && lifecycle_compatible
    }

    pub open spec fn selectors_valid_spec(
        account_valid: bool,
        region_valid: bool,
        service_valid: bool,
        lifecycle_valid: bool,
    ) -> bool {
        account_valid && region_valid && service_valid && lifecycle_valid
    }

    pub open spec fn invalid_selector_dimension_spec(
        account_valid: bool,
        region_valid: bool,
        service_valid: bool,
    ) -> u8 {
        if !account_valid {
            0u8
        } else if !region_valid {
            1u8
        } else if !service_valid {
            2u8
        } else {
            3u8
        }
    }

    pub open spec fn metadata_valid_spec(unique: bool, all_bound: bool) -> bool {
        unique && all_bound
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left@ == right@),))]
pub(crate) fn strings_equal(left: &str, right: &str) -> bool {
    left == right
}

#[cfg_attr(flux, flux::sig(fn(selected: bool, known: bool, equal: bool) -> bool[!selected || !known || equal]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(compatible => ensures
    compatible == field_matches_spec(selected, known, equal),
))]
pub(crate) fn field_matches(selected: bool, known: bool, equal: bool) -> bool {
    !selected || !known || equal
}

#[cfg(inventory_verus)]
verus! {
    pub proof fn unknown_selected_field_is_compatible()
        ensures field_matches_spec(true, false, false)
    {
        assert(!false);
    }
}

#[cfg_attr(flux, flux::sig(fn(
    account_compatible: bool,
    region_compatible: bool,
    service_compatible: bool,
    lifecycle_compatible: bool,
) -> bool[account_compatible && region_compatible && service_compatible && lifecycle_compatible]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(retained => ensures
    retained == resource_compatible_spec(
        account_compatible, region_compatible, service_compatible, lifecycle_compatible,
    ),
))]
pub(crate) fn resource_compatible(
    account_compatible: bool,
    region_compatible: bool,
    service_compatible: bool,
    lifecycle_compatible: bool,
) -> bool {
    account_compatible && region_compatible && service_compatible && lifecycle_compatible
}

#[cfg_attr(flux, flux::sig(fn(parent_resource_compatible: bool, scope_fields_compatible: bool) -> bool[parent_resource_compatible && scope_fields_compatible]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(retained => ensures
    retained == scope_parent_compatible_spec(parent_resource_compatible, scope_fields_compatible),
))]
pub(crate) fn scope_parent_compatible(
    parent_resource_compatible: bool,
    scope_fields_compatible: bool,
) -> bool {
    parent_resource_compatible && scope_fields_compatible
}

#[cfg_attr(flux, flux::sig(fn(account_valid: bool, region_valid: bool, service_valid: bool, lifecycle_valid: bool) -> bool[account_valid && region_valid && service_valid && lifecycle_valid]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == selectors_valid_spec(account_valid, region_valid, service_valid, lifecycle_valid),
))]
pub(crate) fn selectors_valid(
    account_valid: bool,
    region_valid: bool,
    service_valid: bool,
    lifecycle_valid: bool,
) -> bool {
    account_valid && region_valid && service_valid && lifecycle_valid
}

#[cfg_attr(flux, flux::sig(fn(account_valid: bool, region_valid: bool, service_valid: bool) -> u8[if !account_valid { 0 } else if !region_valid { 1 } else if !service_valid { 2 } else { 3 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(dimension => ensures
    dimension == invalid_selector_dimension_spec(account_valid, region_valid, service_valid),
))]
pub(crate) fn invalid_selector_dimension(
    account_valid: bool,
    region_valid: bool,
    service_valid: bool,
) -> u8 {
    match (account_valid, region_valid, service_valid) {
        (false, ..) => 0u8,
        (_, false, ..) => 1u8,
        (_, _, false) => 2u8,
        _ => 3u8,
    }
}

#[cfg_attr(flux, flux::sig(fn(unique: bool, all_bound: bool) -> bool[unique && all_bound]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == metadata_valid_spec(unique, all_bound),
))]
pub(crate) fn metadata_valid(unique: bool, all_bound: bool) -> bool {
    unique && all_bound
}

#[cfg(inventory_verus)]
verus! {
    pub exec fn equality_executes_the_production_comparison() {
        let matching = strings_equal("ec2", "ec2");
        let mismatching = strings_equal("ec2", "s3");
        assert(matching);
        assert(!mismatching);
    }

    pub exec fn field_comparison_executes_string_equality() {
        let equal = field_matches(true, true, strings_equal("ec2", "ec2"));
        let mismatch = field_matches(true, true, strings_equal("ec2", "s3"));
        let unknown = field_matches(true, false, false);
        assert(equal);
        assert(!mismatch);
        assert(unknown);
    }

    pub exec fn matching_row_executes_the_production_selector() {
        let account = field_matches(true, true, strings_equal("123456789012", "123456789012"));
        let region = field_matches(true, true, strings_equal("us-east-1", "us-east-1"));
        let service = field_matches(true, true, strings_equal("ec2", "ec2"));
        let lifecycle = field_matches(true, true, strings_equal("active", "active"));
        let retained = resource_compatible(account, region, service, lifecycle);
        assert(retained);
    }

    pub exec fn mismatching_row_executes_the_production_selector() {
        let account = field_matches(false, true, true);
        let region = field_matches(false, true, true);
        let service = field_matches(true, true, strings_equal("ec2", "s3"));
        let lifecycle = field_matches(false, true, true);
        let retained = resource_compatible(account, region, service, lifecycle);
        assert(!retained);
    }

    pub exec fn missing_metadata_executes_the_production_selector() {
        let account = field_matches(false, true, true);
        let region = field_matches(false, true, true);
        let service = field_matches(true, false, false);
        let lifecycle = field_matches(true, false, false);
        let retained = resource_compatible(account, region, service, lifecycle);
        assert(retained);
    }

    pub exec fn invalid_selector_executes_the_production_validation() {
        let valid = selectors_valid(true, true, false, true);
        let dimension = invalid_selector_dimension(true, true, false);
        assert(!valid);
        assert(dimension == 2u8);
    }
    pub exec fn selector_input_passes_through() {
        let valid = selectors_valid(true, true, true, true);
        assert(valid);
    }

    pub exec fn scope_validates_parent_and_scope_service() {
        let retained = scope_parent_compatible(true, true);
        let wrong_parent = scope_parent_compatible(false, true);
        let wrong_scope = scope_parent_compatible(true, false);
        assert(retained);
        assert(!wrong_parent);
        assert(!wrong_scope);
    }

    pub exec fn matching_parent_mismatch_excludes_the_production_scope() {
        let retained = scope_parent_compatible(false, true);
        assert(!retained);
    }

    pub exec fn invalid_metadata_executes_the_production_validation() {
        let duplicate = metadata_valid(false, true);
        let unbound = metadata_valid(true, false);
        let valid = metadata_valid(true, true);
        assert(!duplicate);
        assert(!unbound);
        assert(valid);
    }

    pub exec fn all_selected_values_matching_the_row_are_retained() {
        let account = field_matches(true, true, strings_equal("123456789012", "123456789012"));
        let region = field_matches(true, true, strings_equal("us-east-1", "us-east-1"));
        let service = field_matches(true, true, strings_equal("ec2", "ec2"));
        let lifecycle = field_matches(true, true, strings_equal("active", "active"));
        let retained = resource_compatible(account, region, service, lifecycle);
        assert(retained);
    }

    pub exec fn known_service_mismatch_excludes_the_row() {
        let service = field_matches(true, true, strings_equal("ec2", "s3"));
        let retained = resource_compatible(true, true, service, true);
        assert(!retained);
    }

    pub exec fn mismatching_parent_service_rejects_matching_scope_service() {
        let parent_equal = strings_equal("ec2", "s3");
        let scope_equal = strings_equal("ec2", "ec2");
        let parent_service = field_matches(true, true, parent_equal);
        let scope_service = field_matches(true, true, scope_equal);
        let retained = scope_parent_compatible(parent_service, scope_service);
        assert(!parent_equal);
        assert(scope_equal);
        assert(!parent_service);
        assert(scope_service);
        assert(!retained);
    }

    pub exec fn missing_service_is_unknown_not_a_mismatch() {
        let service = field_matches(true, false, false);
        let retained = resource_compatible(true, true, service, true);
        assert(retained);
    }

    pub exec fn invalid_selector_set_is_rejected() {
        let valid = selectors_valid(true, true, false, true);
        let dimension = invalid_selector_dimension(true, true, false);
        assert(!valid);
        assert(dimension == 2u8);
    }

    pub exec fn duplicate_and_unbound_metadata_are_rejected() {
        let duplicate = metadata_valid(false, true);
        let unbound = metadata_valid(true, false);
        assert(!duplicate);
        assert(!unbound);
    }

}
