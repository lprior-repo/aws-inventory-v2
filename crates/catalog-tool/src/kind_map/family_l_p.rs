use super::MappingSource;

#[path = "family_l_p/api_only.rs"]
mod api_only;
#[path = "family_l_p/cfn.rs"]
mod cfn;

#[path = "family_l_p/completion_additions.rs"]
mod completion_additions;
#[path = "family_l_p/final_additions.rs"]
mod final_additions;
#[path = "family_l_p/operations_0.rs"]
mod operations_0;
#[path = "family_l_p/operations_1.rs"]
mod operations_1;
#[path = "family_l_p/operations_10.rs"]
mod operations_10;
#[path = "family_l_p/operations_11.rs"]
mod operations_11;
#[path = "family_l_p/operations_2.rs"]
mod operations_2;
#[path = "family_l_p/operations_3.rs"]
mod operations_3;
#[path = "family_l_p/operations_4.rs"]
mod operations_4;
#[path = "family_l_p/operations_5.rs"]
mod operations_5;
#[path = "family_l_p/operations_6.rs"]
mod operations_6;
#[path = "family_l_p/operations_7.rs"]
mod operations_7;
#[path = "family_l_p/operations_8.rs"]
mod operations_8;
#[path = "family_l_p/operations_9.rs"]
mod operations_9;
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
    MappingSource::only_relations(relations_0::ENTRIES),
];
