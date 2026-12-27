use super::MappingSource;
use crate::kind_map::relation_selectors::relation_rows;

#[path = "family_a_c/api_only.rs"]
mod api_only;
#[path = "family_a_c/cfn.rs"]
mod cfn;
#[path = "family_a_c/operations.rs"]
mod operations;

#[path = "family_a_c/completion_additions.rs"]
mod completion_additions;

pub(super) const SOURCES: &[MappingSource<'static>] = &[
    completion_additions::SOURCE,
    MappingSource::only_cfn(cfn::ENTRIES),
    MappingSource::only_api_only(api_only::ENTRIES),
    MappingSource::only_operations(operations::ENTRIES),
    MappingSource {
        relations: relation_rows![request_account_region => "AWS::AccessAnalyzer::ArchiveRule" => "analyzerName" => "AWS::AccessAnalyzer::Analyzer" => "name" => "IN_ANALYZER",],
        ..super::EMPTY
    },
];
