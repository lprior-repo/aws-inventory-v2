use super::MappingSource;

#[path = "family_q_s/api_only.rs"]
mod api_only;
#[path = "family_q_s/cfn.rs"]
mod cfn;

#[path = "family_q_s/coverage.rs"]
mod coverage;
#[path = "family_q_s/operations_0.rs"]
mod operations_0;
#[path = "family_q_s/operations_1.rs"]
mod operations_1;
#[path = "family_q_s/operations_10.rs"]
mod operations_10;
#[path = "family_q_s/operations_11.rs"]
mod operations_11;
#[path = "family_q_s/operations_12.rs"]
mod operations_12;
#[path = "family_q_s/operations_13.rs"]
mod operations_13;
#[path = "family_q_s/operations_14.rs"]
mod operations_14;
#[path = "family_q_s/operations_2.rs"]
mod operations_2;
#[path = "family_q_s/operations_3.rs"]
mod operations_3;
#[path = "family_q_s/operations_4.rs"]
mod operations_4;
#[path = "family_q_s/operations_5.rs"]
mod operations_5;
#[path = "family_q_s/operations_6.rs"]
mod operations_6;
#[path = "family_q_s/operations_7.rs"]
mod operations_7;
#[path = "family_q_s/operations_8.rs"]
mod operations_8;
#[path = "family_q_s/operations_9.rs"]
mod operations_9;
#[path = "family_q_s/relations_0.rs"]
mod relations_0;
#[path = "family_q_s/sanitized_sns.rs"]
mod sanitized_sns;

pub(super) const SOURCES: &[MappingSource<'static>] = &[
    sanitized_sns::SOURCE,
    MappingSource::only_cfn(cfn::ENTRIES),
    MappingSource::only_api_only(api_only::ENTRIES),
    MappingSource::only_operations(operations_0::ENTRIES),
    MappingSource::only_operations(operations_1::ENTRIES),
    MappingSource::only_operations(operations_2::ENTRIES),
    MappingSource::only_operations(operations_3::ENTRIES),
    MappingSource::only_operations(operations_4::ENTRIES),
    MappingSource::only_operations(operations_5::ENTRIES),
    MappingSource::only_operations(operations_6::ENTRIES),
    MappingSource::only_operations(operations_7::ENTRIES),
    MappingSource::only_operations(operations_8::ENTRIES),
    MappingSource::only_operations(operations_9::ENTRIES),
    MappingSource::only_operations(operations_10::ENTRIES),
    MappingSource::only_operations(operations_11::ENTRIES),
    MappingSource::only_operations(operations_12::ENTRIES),
    MappingSource::only_operations(operations_13::ENTRIES),
    MappingSource::only_operations(operations_14::ENTRIES),
    MappingSource::only_relations(relations_0::ENTRIES),
    coverage::SOURCE,
];
