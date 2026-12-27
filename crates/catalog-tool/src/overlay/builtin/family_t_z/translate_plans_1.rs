use super::rows::{BindingSpec, NEXT, Row};

pub(super) const ROWS: &[Row] = plans! {
    DescribeTextTranslationJob => "TextTranslationJobProperties", Key(&["JobId"]),
        TEXT_TRANSLATION_JOB_FIELDS, bindings: &[BindingSpec::same("JobId", "ListTextTranslationJobs")];
    ListParallelData => "ParallelDataPropertiesList", Arn("Arn"),
        &[
            "Name", "Arn", "Description", "Status", "SourceLanguageCode", "Message", "ImportedDataSize",
            "ImportedRecordCount", "FailedRecordCount", "SkippedRecordCount",
            "LatestUpdateAttemptStatus",
        ], tokens: NEXT, page_size: Some(100);
    ListTerminologies => "TerminologyPropertiesList", Arn("Arn"),
        &[
            "Name", "Description", "Arn", "SourceLanguageCode", "SizeBytes", "TermCount",
            "Directionality", "Message", "SkippedTermCount", "Format",
        ], tokens: NEXT, page_size: Some(100);
    ListTextTranslationJobs => "TextTranslationJobPropertiesList", Key(&["JobId"]),
        TEXT_TRANSLATION_JOB_FIELDS, tokens: NEXT, page_size: Some(100);
};

const TEXT_TRANSLATION_JOB_FIELDS: &[&str] = &[
    "JobId",
    "JobName",
    "JobStatus",
    "SourceLanguageCode",
    "Message",
    "DataAccessRoleArn",
];
