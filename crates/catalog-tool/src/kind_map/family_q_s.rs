use super::MappingSource;

#[path = "family_q_s/api_only.rs"]
mod api_only;
#[path = "family_q_s/cfn.rs"]
mod cfn;
#[path = "family_q_s/operations.rs"]
mod operations;

#[path = "family_q_s/coverage.rs"]
mod coverage;
#[path = "family_q_s/relations_0.rs"]
mod relations_0;
#[path = "family_q_s/sanitized_sns.rs"]
mod sanitized_sns;

pub(super) const SOURCES: &[MappingSource<'static>] = &[
    sanitized_sns::SOURCE,
    MappingSource::only_cfn(cfn::ENTRIES),
    MappingSource::only_api_only(api_only::ENTRIES),
    MappingSource::only_operations(operations::ENTRIES),
    MappingSource::only_relations(relations_0::ENTRIES),
    coverage::SOURCE,
];
