use super::MappingSource;

#[path = "family_l_p/api_only.rs"]
mod api_only;
#[path = "family_l_p/cfn.rs"]
mod cfn;
#[path = "family_l_p/operations.rs"]
mod operations;

#[path = "family_l_p/completion_additions.rs"]
mod completion_additions;
#[path = "family_l_p/final_additions.rs"]
mod final_additions;
#[path = "family_l_p/relations_0.rs"]
mod relations_0;
#[path = "family_l_p/sanitized_functions.rs"]
mod sanitized_functions;

pub(super) const SOURCES: &[MappingSource<'static>] = &[
    completion_additions::SOURCE,
    final_additions::SOURCE,
    sanitized_functions::SOURCE,
    MappingSource::only_cfn(cfn::ENTRIES),
    MappingSource::only_api_only(api_only::ENTRIES),
    MappingSource::only_operations(operations::ENTRIES),
    MappingSource::only_relations(relations_0::ENTRIES),
];
