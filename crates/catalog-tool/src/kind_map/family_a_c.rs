use super::MappingSource;
use crate::kind_map::relation_selectors::relation_rows;

#[path = "family_a_c/api_only.rs"]
mod api_only;
#[path = "family_a_c/cfn.rs"]
mod cfn;

#[path = "family_a_c/completion_additions.rs"]
mod completion_additions;

#[path = "family_a_c/operations_0.rs"]
mod operations_0;
#[path = "family_a_c/operations_1.rs"]
mod operations_1;
#[path = "family_a_c/operations_10.rs"]
mod operations_10;
#[path = "family_a_c/operations_11.rs"]
mod operations_11;
#[path = "family_a_c/operations_12.rs"]
mod operations_12;
#[path = "family_a_c/operations_13.rs"]
mod operations_13;
#[path = "family_a_c/operations_14.rs"]
mod operations_14;
#[path = "family_a_c/operations_15.rs"]
mod operations_15;
#[path = "family_a_c/operations_16.rs"]
mod operations_16;
#[path = "family_a_c/operations_17.rs"]
mod operations_17;
#[path = "family_a_c/operations_18.rs"]
mod operations_18;
#[path = "family_a_c/operations_19.rs"]
mod operations_19;
#[path = "family_a_c/operations_2.rs"]
mod operations_2;
#[path = "family_a_c/operations_3.rs"]
mod operations_3;
#[path = "family_a_c/operations_4.rs"]
mod operations_4;
#[path = "family_a_c/operations_5.rs"]
mod operations_5;
#[path = "family_a_c/operations_6.rs"]
mod operations_6;
#[path = "family_a_c/operations_7.rs"]
mod operations_7;
#[path = "family_a_c/operations_8.rs"]
mod operations_8;
#[path = "family_a_c/operations_9.rs"]
mod operations_9;

pub(super) const SOURCES: &[MappingSource<'static>] = &[
    completion_additions::SOURCE,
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
    MappingSource::only_operations(operations_15::ENTRIES),
    MappingSource::only_operations(operations_16::ENTRIES),
    MappingSource::only_operations(operations_17::ENTRIES),
    MappingSource::only_operations(operations_18::ENTRIES),
    MappingSource::only_operations(operations_19::ENTRIES),
    MappingSource {
        relations: relation_rows![request_account_region => "AWS::AccessAnalyzer::ArchiveRule" => "analyzerName" => "AWS::AccessAnalyzer::Analyzer" => "name" => "IN_ANALYZER",],
        ..super::EMPTY
    },
];
