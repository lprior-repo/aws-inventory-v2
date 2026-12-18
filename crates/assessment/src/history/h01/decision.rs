#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum IdentityMismatch {
    Partition,
    IdentitySchema,
    ScopeSelection,
    Catalog,
    SnapshotCompleteness,
    DuplicateStableId,
    Limit,
    Record,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartitionIdentity {
    Aws,
    AwsCn,
    AwsUsGov,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComparisonIdentityFacts {
    pub base_partition: PartitionIdentity,
    pub head_partition: PartitionIdentity,
    pub schemas_match: bool,
    pub scopes_match: bool,
    pub catalogs_match: bool,
    pub base_admitted: bool,
    pub head_admitted: bool,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn scope_region_admitted_spec(global: bool, region_matches_partition: bool) -> bool {
        global || region_matches_partition
    }

    pub open spec fn partition_identities_match_spec(
        base: PartitionIdentity,
        head: PartitionIdentity,
    ) -> bool {
        match (base, head) {
            (PartitionIdentity::Aws, PartitionIdentity::Aws)
            | (PartitionIdentity::AwsCn, PartitionIdentity::AwsCn)
            | (PartitionIdentity::AwsUsGov, PartitionIdentity::AwsUsGov) => true,
            _ => false,
        }
    }

    pub open spec fn comparison_publication_admitted_spec(facts: ComparisonIdentityFacts) -> bool {
        partition_identities_match_spec(facts.base_partition, facts.head_partition)
            && facts.schemas_match
            && facts.scopes_match
            && facts.catalogs_match
            && facts.base_admitted
            && facts.head_admitted
    }

    pub open spec fn comparison_rejection_code_spec(facts: ComparisonIdentityFacts) -> Option<IdentityMismatch> {
        if !partition_identities_match_spec(facts.base_partition, facts.head_partition) {
            Some(IdentityMismatch::Partition)
        } else if !facts.schemas_match {
            Some(IdentityMismatch::IdentitySchema)
        } else if !facts.scopes_match {
            Some(IdentityMismatch::ScopeSelection)
        } else if !facts.catalogs_match {
            Some(IdentityMismatch::Catalog)
        } else if !facts.base_admitted || !facts.head_admitted {
            Some(IdentityMismatch::SnapshotCompleteness)
        } else {
            None
        }
    }

    pub open spec fn scope_field_projection_admitted_spec(
        gate_admitted: bool,
        projected_scope_complete: bool,
    ) -> bool {
        gate_admitted && projected_scope_complete
    }

    pub open spec fn resource_emission_admitted_spec(
        scope_emits_kind: bool,
        scope_matches_resource: bool,
    ) -> bool {
        scope_emits_kind && scope_matches_resource
    }

    pub open spec fn field_projection_admitted_spec(
        scope_emits_kind: bool,
        scope_matches_resource: bool,
        field_complete: bool,
    ) -> bool {
        scope_emits_kind && scope_matches_resource && field_complete
    }

    pub open spec fn field_value_addition_admitted_spec(
        comparable: bool,
        base_value_present: bool,
        head_value_present: bool,
    ) -> bool {
        comparable && !base_value_present && head_value_present
    }

    pub open spec fn field_is_comparable_spec(
        left: u32,
        right: u32,
        left_complete: bool,
        right_complete: bool,
    ) -> bool {
        left != 0 && right != 0 && left == right && left_complete && right_complete
    }

    pub open spec fn resource_addition_admitted_spec(
        base_present: bool,
        head_present: bool,
        base_complete: bool,
    ) -> bool {
        !base_present && head_present && base_complete
    }

    pub open spec fn resource_removal_admitted_spec(
        base_present: bool,
        head_present: bool,
        head_complete: bool,
    ) -> bool {
        base_present && !head_present && head_complete
    }

    pub open spec fn resource_removal_uncertain_spec(
        base_present: bool,
        head_present: bool,
        head_complete: bool,
    ) -> bool {
        base_present && !head_present && !head_complete
    }

    pub open spec fn edge_deltas_admitted_spec(
        base_complete: bool,
        head_complete: bool,
    ) -> bool {
        base_complete && head_complete
    }
}

#[cfg_attr(flux, flux::sig(fn(global: bool, region_matches_partition: bool) -> bool[global || region_matches_partition]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == scope_region_admitted_spec(global, region_matches_partition),
))]
pub(super) fn scope_region_admitted(global: bool, region_matches_partition: bool) -> bool {
    global || region_matches_partition
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == partition_identities_match_spec(base, head),
))]
pub(super) fn partition_identities_match(
    base: PartitionIdentity,
    head: PartitionIdentity,
) -> bool {
    matches!(
        (base, head),
        (PartitionIdentity::Aws, PartitionIdentity::Aws)
            | (PartitionIdentity::AwsCn, PartitionIdentity::AwsCn)
            | (PartitionIdentity::AwsUsGov, PartitionIdentity::AwsUsGov)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(rejection => ensures
    rejection == if !partition_identities_match_spec(facts.base_partition, facts.head_partition) {
        Some(IdentityMismatch::Partition)
    } else if !facts.schemas_match {
        Some(IdentityMismatch::IdentitySchema)
    } else if !facts.scopes_match {
        Some(IdentityMismatch::ScopeSelection)
    } else if !facts.catalogs_match {
        Some(IdentityMismatch::Catalog)
    } else if !facts.base_admitted || !facts.head_admitted {
        Some(IdentityMismatch::SnapshotCompleteness)
    } else {
        None
    },
    (rejection == None) == comparison_publication_admitted_spec(facts),
))]
pub(super) fn comparison_rejection_code(facts: ComparisonIdentityFacts) -> Option<IdentityMismatch> {
    if !partition_identities_match(facts.base_partition, facts.head_partition) {
        return Some(IdentityMismatch::Partition);
    }
    if !facts.schemas_match {
        return Some(IdentityMismatch::IdentitySchema);
    }
    if !facts.scopes_match {
        return Some(IdentityMismatch::ScopeSelection);
    }
    if !facts.catalogs_match {
        return Some(IdentityMismatch::Catalog);
    }
    if !facts.base_admitted || !facts.head_admitted {
        return Some(IdentityMismatch::SnapshotCompleteness);
    }
    None
}

#[cfg_attr(flux, flux::sig(fn(gate_admitted: bool, projected_scope_complete: bool) -> bool[gate_admitted && projected_scope_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == scope_field_projection_admitted_spec(gate_admitted, projected_scope_complete),
))]
pub(super) fn scope_field_projection_admitted(
    gate_admitted: bool,
    projected_scope_complete: bool,
) -> bool {
    gate_admitted && projected_scope_complete
}

#[cfg_attr(flux, flux::sig(fn(scope_emits_kind: bool, scope_matches_resource: bool) -> bool[scope_emits_kind && scope_matches_resource]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == resource_emission_admitted_spec(scope_emits_kind, scope_matches_resource),
))]
pub(super) fn resource_emission_admitted(
    scope_emits_kind: bool,
    scope_matches_resource: bool,
) -> bool {
    scope_emits_kind && scope_matches_resource
}

#[cfg_attr(flux, flux::sig(fn(scope_emits_kind: bool, scope_matches_resource: bool, field_complete: bool) -> bool[scope_emits_kind && scope_matches_resource && field_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == field_projection_admitted_spec(
        scope_emits_kind, scope_matches_resource, field_complete,
    ),
))]
pub(super) fn field_projection_admitted(
    scope_emits_kind: bool,
    scope_matches_resource: bool,
    field_complete: bool,
) -> bool {
    scope_emits_kind && scope_matches_resource && field_complete
}

#[cfg_attr(flux, flux::sig(fn(comparable: bool, base_value_present: bool, head_value_present: bool) -> bool[comparable && !base_value_present && head_value_present]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == field_value_addition_admitted_spec(
        comparable, base_value_present, head_value_present,
    ),
))]
pub(super) fn field_value_addition_admitted(
    comparable: bool,
    base_value_present: bool,
    head_value_present: bool,
) -> bool {
    comparable && !base_value_present && head_value_present
}

#[cfg_attr(flux, flux::sig(fn(left: u32, right: u32, left_complete: bool, right_complete: bool) -> bool[left != 0 && right != 0 && left == right && left_complete && right_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(comparable => ensures
    comparable == field_is_comparable_spec(left, right, left_complete, right_complete),
))]
pub(super) fn field_is_comparable(
    left: u32,
    right: u32,
    left_complete: bool,
    right_complete: bool,
) -> bool {
    left != 0 && right != 0 && left == right && left_complete && right_complete
}

#[cfg_attr(flux, flux::sig(fn(base_present: bool, head_present: bool, base_complete: bool) -> bool[!base_present && head_present && base_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == resource_addition_admitted_spec(base_present, head_present, base_complete),
))]
pub(super) fn resource_addition_admitted(
    base_present: bool,
    head_present: bool,
    base_complete: bool,
) -> bool {
    !base_present && head_present && base_complete
}

#[cfg_attr(flux, flux::sig(fn(base_present: bool, head_present: bool, head_complete: bool) -> bool[base_present && !head_present && head_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == resource_removal_admitted_spec(base_present, head_present, head_complete),
))]
pub(super) fn resource_removal_admitted(
    base_present: bool,
    head_present: bool,
    head_complete: bool,
) -> bool {
    base_present && !head_present && head_complete
}

#[cfg_attr(flux, flux::sig(fn(base_present: bool, head_present: bool, head_complete: bool) -> bool[base_present && !head_present && !head_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(uncertain => ensures
    uncertain == resource_removal_uncertain_spec(base_present, head_present, head_complete),
))]
pub(super) fn resource_removal_uncertain(
    base_present: bool,
    head_present: bool,
    head_complete: bool,
) -> bool {
    base_present && !head_present && !head_complete
}

#[cfg_attr(flux, flux::sig(fn(base_complete: bool, head_complete: bool) -> bool[base_complete && head_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == edge_deltas_admitted_spec(base_complete, head_complete),
))]
pub(super) fn edge_deltas_admitted(base_complete: bool, head_complete: bool) -> bool {
    base_complete && head_complete
}
