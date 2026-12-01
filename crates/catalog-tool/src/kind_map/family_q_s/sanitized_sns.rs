use crate::kind_map::source::operation;
use crate::kind_map::{ApiOnlyMapping, MappingSource};

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    api_only: &[ApiOnlyMapping {
        kind: "AWS::ApiOnly::SNSPlatformApplication",
        reason: "SNS platform application ARN metadata; complete Attributes map excluded before decoding",
    }],
    operations: &[operation(
        "sns",
        "ListPlatformApplications",
        "AWS::ApiOnly::SNSPlatformApplication",
    )],
    ..super::super::EMPTY
};
