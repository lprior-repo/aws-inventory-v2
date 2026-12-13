use super::{
    AdditionalEmissionMapping, BootstrapMapping, KindMap, KindMapError, MappingSource,
    ParentRelationMapping,
};

#[path = "builtin_api.rs"]
mod api;
#[path = "builtin_cfn.rs"]
mod cfn;
#[path = "ec2_new_operations.rs"]
mod ec2_new_operations;
#[path = "family_a_c.rs"]
mod family_a_c;
#[path = "family_d_f.rs"]
mod family_d_f;
#[path = "family_g_k.rs"]
mod family_g_k;
#[path = "family_l_p.rs"]
mod family_l_p;
#[path = "family_q_s.rs"]
mod family_q_s;
#[path = "family_t_z.rs"]
mod family_t_z;
#[path = "builtin_operation.rs"]
mod operation;
#[path = "builtin_operation_part2.rs"]
mod operation_remainder;
#[path = "builtin_relation.rs"]
mod relation;

const EMPTY: MappingSource<'static> = MappingSource {
    version: 1,
    reviewed: "2026-11-15",
    reviewer: "Automated pinned-model review; no human approval",
    default_unmapped_reason: None,
    cfn: &[],
    api_only: &[],
    operations: &[],
    relations: &[],
    bootstraps: &[],
    relation_targets: &[],
    parent_relations: &[],
    compound_relations: &[],
    additional_emissions: &[],
};

impl MappingSource<'static> {
    const fn only_cfn(cfn: &'static [super::CfnMapping<'static>]) -> Self {
        Self { cfn, ..EMPTY }
    }

    const fn only_api_only(api_only: &'static [super::ApiOnlyMapping<'static>]) -> Self {
        Self { api_only, ..EMPTY }
    }

    const fn only_operations(operations: &'static [super::OperationMapping<'static>]) -> Self {
        Self {
            operations,
            ..EMPTY
        }
    }

    const fn only_relations(relations: &'static [super::RelationMapping<'static>]) -> Self {
        Self { relations, ..EMPTY }
    }
}

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    version: 1,
    reviewer: "Automated model review; no human approval; limited explicit scope",
    reviewed: "2026-11-15",
    default_unmapped_reason: Some(
        "No individually reviewed canonical mapping; deliberately excluded from collection until a validated mapping and model schema review exists",
    ),
    cfn: cfn::ENTRIES,
    api_only: api::ENTRIES,
    operations: operation::ENTRIES,
    relations: relation::ENTRIES,
    relation_targets: &[],
    parent_relations: &[
        ParentRelationMapping {
            source_kind: "AWS::Route53::DNSSEC",
            target_kinds: &["AWS::Route53::HostedZone"],
            relation: "FOR_HOSTED_ZONE",
            scope: "account",
        },
        ParentRelationMapping {
            source_kind: "AWS::Route53::KeySigningKey",
            target_kinds: &["AWS::Route53::HostedZone"],
            relation: "FOR_HOSTED_ZONE",
            scope: "account",
        },
    ],
    compound_relations: &[],
    additional_emissions: &[AdditionalEmissionMapping {
        service: "route-53",
        operation: "GetDNSSEC",
        emitter_key: "key_signing_keys",
        kind: "AWS::Route53::KeySigningKey",
    }],
    bootstraps: &[
        BootstrapMapping::AccountIdentity {
            service: "sts",
            operation: "GetCallerIdentity",
            account_path: "Account",
        },
        BootstrapMapping::RegionDiscovery {
            service: "ec2",
            operation: "DescribeRegions",
            regions_path: "Regions",
            region_name_path: "RegionName",
            opt_in_status_path: Some("OptInStatus"),
        },
    ],
};
const EC2_NEW_OPERATIONS: MappingSource<'static> = MappingSource {
    version: 1,
    reviewer: "Automated new-model resource review; no human approval",
    reviewed: "2026-11-30",
    default_unmapped_reason: None,
    cfn: &[],
    api_only: &[],
    operations: ec2_new_operations::ENTRIES,
    relations: &[],
    parent_relations: &[],
    compound_relations: &[],
    additional_emissions: &[],
    relation_targets: &[],
    bootstraps: &[],
};

pub fn embedded(cfn_source: &[u8]) -> Result<KindMap, KindMapError> {
    super::merge::compile(sources(), cfn_source)
}

pub(super) fn reviewed() -> Result<KindMap, KindMapError> {
    super::merge::reviewed(sources())
}

fn sources() -> impl Iterator<Item = super::MappingSource<'static>> + Clone {
    std::iter::once(SOURCE)
        .chain(std::iter::once(MappingSource::only_operations(
            operation_remainder::ENTRIES,
        )))
        .chain(std::iter::once(EC2_NEW_OPERATIONS))
        .chain(family_a_c::SOURCES.iter().copied())
        .chain(family_d_f::SOURCES.iter().copied())
        .chain(family_g_k::SOURCES.iter().copied())
        .chain(family_l_p::SOURCES.iter().copied())
        .chain(family_q_s::SOURCES.iter().copied())
        .chain(family_t_z::SOURCES.iter().copied())
}

#[cfg(test)]
mod tests;
