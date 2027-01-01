use super::{
    AdditionalEmissionMapping, BootstrapPurpose, CompoundRelationMapping, KindMap, KindMapError,
    ParentRelationMapping, RelationMapping, RelationTargetsMapping,
};
use crate::names::Exceptions;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CfnMapping<'a> {
    Mapped {
        cfn_type: &'a str,
        kind: &'a str,
        display_name_path: Option<&'a str>,
    },
    Unmapped {
        cfn_type: &'a str,
        reason: &'a str,
    },
}

impl<'a> CfnMapping<'a> {
    #[must_use]
    pub const fn canonical(kind: &'a str) -> Self {
        Self::Mapped {
            cfn_type: kind,
            kind,
            display_name_path: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiOnlyMapping<'a> {
    pub kind: &'a str,
    pub reason: &'a str,
}

macro_rules! canonical_rows {
    (..$base:expr;
        $($service:literal $namespace:ident => [$($kind:ident($($op:ident),+)),+],)+
        $($other:ident => [$($extra:ident),+],)*
    ) => {
        $crate::kind_map::MappingSource {
            cfn: $crate::kind_map::source::canonical_rows![
                $($namespace => [$($kind),+],)+
                $($other => [$($extra),+],)*
            ],
            operations: $crate::kind_map::operation_rows::operation_rows![
                $($service => { $($namespace::$kind => [$($op),+]),+ },)+
            ],
            ..$base
        }
    };
    ($($namespace:ident => [$($resource:ident),+],)+) => {
        &[$($(
            $crate::kind_map::CfnMapping::canonical(concat!(
                "AWS::", stringify!($namespace), "::", stringify!($resource)
            )),
        )+)+]
    };
}

pub(super) use canonical_rows;

macro_rules! api_only_rows {
    (..$base:expr; $($kind:ident $($service:literal [$($operation:ident),+])* => $reason:tt,)+) => {
        $crate::kind_map::MappingSource {
            api_only: api_only_rows![$($kind => $reason,)+],
            operations: &[$($($(
                $crate::kind_map::source::operation(
                    $service, stringify!($operation), concat!("AWS::ApiOnly::", stringify!($kind)),
                ),
            )+)*)+],
            ..$base
        }
    };
    ($($kind:ident => $reason:tt,)+) => {
        &[$($crate::kind_map::ApiOnlyMapping {
            kind: concat!("AWS::ApiOnly::", stringify!($kind)),
            reason: api_only_rows!(@reason $kind, $reason),
        },)+]
    };
    (@reason $kind:ident, native) => { concat!(stringify!($kind), " is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.") };
    (@reason $kind:ident, no_equivalent) => { "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind." };
    (@reason $kind:ident, (distinct, $identity:literal)) => {
        concat!("Distinct API-managed ", stringify!($kind), " resource ", $identity, ". It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.")
    };
    (@reason $kind:ident, (ec2, $identity:literal)) => {
        concat!("EC2 ", $identity, " inventory metadata or configuration with no exact pinned CFN resource type; kept separate from its referenced resources")
    };
    (@reason $kind:ident, (job, $identity:literal)) => {
        concat!($identity, " metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.")
    };
    (@reason $kind:ident, $reason:literal) => { $reason };
}

pub(super) use api_only_rows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationMapping<'a> {
    pub service: &'a str,
    pub operation: &'a str,
    pub kind: &'a str,
}

pub(super) const fn operation<'a>(
    service: &'a str,
    operation: &'a str,
    kind: &'a str,
) -> OperationMapping<'a> {
    OperationMapping {
        service,
        operation,
        kind,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootstrapMapping<'a> {
    AccountIdentity {
        service: &'a str,
        operation: &'a str,
        account_path: &'a str,
    },
    RegionDiscovery {
        service: &'a str,
        operation: &'a str,
        regions_path: &'a str,
        region_name_path: &'a str,
        opt_in_status_path: Option<&'a str>,
    },
}

impl BootstrapMapping<'_> {
    pub(super) fn owned(self) -> super::bootstrap::BootstrapEntry {
        match self {
            Self::AccountIdentity {
                service,
                operation,
                account_path,
            } => super::bootstrap::BootstrapEntry {
                service: service.to_owned(),
                operation: operation.to_owned(),
                purpose: BootstrapPurpose::AccountIdentity {
                    account_path: account_path.to_owned(),
                },
            },
            Self::RegionDiscovery {
                service,
                operation,
                regions_path,
                region_name_path,
                opt_in_status_path,
            } => super::bootstrap::BootstrapEntry {
                service: service.to_owned(),
                operation: operation.to_owned(),
                purpose: BootstrapPurpose::RegionDiscovery {
                    regions_path: regions_path.to_owned(),
                    region_name_path: region_name_path.to_owned(),
                    opt_in_status_path: opt_in_status_path.map(str::to_owned),
                },
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MappingSource<'a> {
    pub version: u16,
    pub reviewer: &'a str,
    pub reviewed: &'a str,
    pub default_unmapped_reason: Option<&'a str>,
    pub cfn: &'a [CfnMapping<'a>],
    pub api_only: &'a [ApiOnlyMapping<'a>],
    pub operations: &'a [OperationMapping<'a>],
    pub relations: &'a [RelationMapping<'a>],
    pub parent_relations: &'a [ParentRelationMapping<'a>],
    pub compound_relations: &'a [CompoundRelationMapping<'a>],
    pub additional_emissions: &'a [AdditionalEmissionMapping<'a>],
    pub relation_targets: &'a [RelationTargetsMapping<'a>],
    pub bootstraps: &'a [BootstrapMapping<'a>],
}

impl Default for MappingSource<'_> {
    fn default() -> Self {
        Self {
            version: 1,
            reviewer: "Typed fixture",
            reviewed: "2026-11-15",
            default_unmapped_reason: None,
            cfn: &[],
            api_only: &[],
            operations: &[],
            relations: &[],
            parent_relations: &[],
            compound_relations: &[],
            additional_emissions: &[],
            relation_targets: &[],
            bootstraps: &[],
        }
    }
}

impl MappingSource<'_> {
    pub fn compile(&self, exceptions: &Exceptions) -> Result<KindMap, KindMapError> {
        super::construct::compile(self, exceptions)
    }

    pub fn compile_with_cfn(
        &self,
        cfn: &[u8],
        exceptions: &Exceptions,
    ) -> Result<KindMap, KindMapError> {
        let mut map = self.compile(exceptions)?;
        super::complete_cfn(&mut map, cfn)?;
        map.source_sha256 = super::fingerprint::digest(&map);
        Ok(map)
    }
}
