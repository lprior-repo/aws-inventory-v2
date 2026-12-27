use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::key(
        "DescribeTextTranslationJob",
        "TextTranslationJobProperties",
        &["JobId"],
        None,
        &[
            "JobId",
            "JobName",
            "JobStatus",
            "SourceLanguageCode",
            "Message",
            "DataAccessRoleArn",
        ],
    )
    .bind(&[BindingSpec::From(
        "JobId",
        "ListTextTranslationJobs",
        "JobId",
    )]),
    Row::arn(
        "ListParallelData",
        "ParallelDataPropertiesList",
        "Arn",
        Some(("NextToken", "NextToken")),
        &[
            "Name",
            "Arn",
            "Description",
            "Status",
            "SourceLanguageCode",
            "Message",
            "ImportedDataSize",
            "ImportedRecordCount",
            "FailedRecordCount",
            "SkippedRecordCount",
            "LatestUpdateAttemptStatus",
        ],
    )
    .page(100),
    Row::arn(
        "ListTerminologies",
        "TerminologyPropertiesList",
        "Arn",
        Some(("NextToken", "NextToken")),
        &[
            "Name",
            "Description",
            "Arn",
            "SourceLanguageCode",
            "SizeBytes",
            "TermCount",
            "Directionality",
            "Message",
            "SkippedTermCount",
            "Format",
        ],
    )
    .page(100),
    Row::key(
        "ListTextTranslationJobs",
        "TextTranslationJobPropertiesList",
        &["JobId"],
        Some(("NextToken", "NextToken")),
        &[
            "JobId",
            "JobName",
            "JobStatus",
            "SourceLanguageCode",
            "Message",
            "DataAccessRoleArn",
        ],
    )
    .page(100),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
