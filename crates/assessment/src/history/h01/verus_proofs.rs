#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn distinct_partitions_produce_partition_rejection(
        facts: super::decision::ComparisonIdentityFacts,
    )
        requires facts.base_partition != facts.head_partition,
        ensures super::decision::comparison_rejection_code_spec(facts)
            == Some(super::decision::IdentityMismatch::Partition),
    {
        assert(super::decision::comparison_rejection_code_spec(facts)
            == Some(super::decision::IdentityMismatch::Partition));
    }

    proof fn aws_and_gov_partitions_select_partition_rejection()
        ensures super::decision::comparison_rejection_code_spec(
            super::decision::ComparisonIdentityFacts {
                base_partition: super::decision::PartitionIdentity::Aws,
                head_partition: super::decision::PartitionIdentity::AwsUsGov,
                schemas_match: true,
                scopes_match: true,
                catalogs_match: true,
                base_admitted: true,
                head_admitted: true,
            },
        ) == Some(super::decision::IdentityMismatch::Partition),
    {
        assert(super::decision::comparison_rejection_code_spec(
            super::decision::ComparisonIdentityFacts {
                base_partition: super::decision::PartitionIdentity::Aws,
                head_partition: super::decision::PartitionIdentity::AwsUsGov,
                schemas_match: true,
                scopes_match: true,
                catalogs_match: true,
                base_admitted: true,
                head_admitted: true,
            },
        ) == Some(super::decision::IdentityMismatch::Partition));
    }

    proof fn scope_field_projection_requires_selected_scope_and_complete_evidence(
        gate_admitted: bool,
        projected_scope_complete: bool,
    )
        ensures
            super::decision::scope_field_projection_admitted_spec(
                gate_admitted,
                projected_scope_complete,
            ) == (gate_admitted && projected_scope_complete),
    {
    }

    proof fn resource_emission_requires_exact_scope_and_kind(
        scope_emits_kind: bool,
        scope_matches_resource: bool,
    )
        ensures
            super::decision::resource_emission_admitted_spec(
                scope_emits_kind,
                scope_matches_resource,
            ) == (scope_emits_kind && scope_matches_resource),
    {
    }

    proof fn field_projection_requires_actual_emitter_and_complete_coverage(
        scope_emits_kind: bool,
        scope_matches_resource: bool,
        field_complete: bool,
    )
        ensures
            super::decision::field_projection_admitted_spec(
                scope_emits_kind,
                scope_matches_resource,
                field_complete,
            ) == (scope_emits_kind && scope_matches_resource && field_complete),
    {
    }

    proof fn matching_partition_and_admitted_snapshots_are_comparable(
        partition: super::decision::PartitionIdentity,
        schemas_match: bool,
        scopes_match: bool,
        catalogs_match: bool,
        base_admitted: bool,
        head_admitted: bool,
    )
        ensures
            super::decision::comparison_publication_admitted_spec(
                super::decision::ComparisonIdentityFacts {
                    base_partition: partition,
                    head_partition: partition,
                    schemas_match,
                    scopes_match,
                    catalogs_match,
                    base_admitted,
                    head_admitted,
                },
            ) == (partition == partition && schemas_match && scopes_match
                && catalogs_match && base_admitted && head_admitted),
    {
        let facts = super::decision::ComparisonIdentityFacts {
            base_partition: partition,
            head_partition: partition,
            schemas_match,
            scopes_match,
            catalogs_match,
            base_admitted,
            head_admitted,
        };
        assert(super::decision::comparison_publication_admitted_spec(facts)
            == (facts.base_partition == facts.head_partition
                && facts.schemas_match && facts.scopes_match && facts.catalogs_match
                && facts.base_admitted && facts.head_admitted));
    }

    proof fn missing_comparable_field_value_is_published_as_added()
        ensures
            super::decision::field_value_addition_admitted_spec(true, false, true)
                && !super::decision::field_value_addition_admitted_spec(false, false, true),
    {
    }
}
