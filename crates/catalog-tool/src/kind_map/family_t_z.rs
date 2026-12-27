use super::MappingSource;

#[path = "family_t_z/api_only.rs"]
mod api_only;
#[path = "family_t_z/cfn.rs"]
mod cfn;
#[path = "family_t_z/operations.rs"]
mod operations;

#[path = "family_t_z/completion.rs"]
mod completion;
#[path = "family_t_z/completion_relations.rs"]
mod completion_relations;
#[path = "family_t_z/relations_0.rs"]
mod relations_0;

pub(super) const SOURCES: &[MappingSource<'static>] = &[
    MappingSource::only_cfn(cfn::ENTRIES),
    MappingSource::only_api_only(api_only::ENTRIES),
    MappingSource::only_operations(operations::ENTRIES),
    MappingSource::only_relations(relations_0::ENTRIES),
    MappingSource {
        cfn: completion::CFN,
        api_only: completion::API,
        operations: completion::OPERATIONS,
        relations: completion_relations::OUTPUT,
        parent_relations: completion_relations::PARENTS,
        compound_relations: completion_relations::COMPOUND,
        ..super::EMPTY
    },
];
