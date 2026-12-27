use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::key(
        "DescribeLanguageModel",
        "LanguageModel",
        &["ModelName"],
        None,
        &[
            "ModelName",
            "LanguageCode",
            "BaseModelName",
            "ModelStatus",
            "UpgradeAvailability",
            "FailureReason",
        ],
    )
    .bind(&[BindingSpec::From(
        "ModelName",
        "ListLanguageModels",
        "ModelName",
    )]),
    Row::key(
        "GetCallAnalyticsCategory",
        "CategoryProperties",
        &["CategoryName"],
        None,
        &["CategoryName", "InputType"],
    )
    .tags("Tags")
    .bind(&[BindingSpec::From(
        "CategoryName",
        "ListCallAnalyticsCategories",
        "CategoryName",
    )]),
    Row::key(
        "ListCallAnalyticsCategories",
        "Categories",
        &["CategoryName"],
        Some(("NextToken", "NextToken")),
        &["CategoryName", "InputType"],
    )
    .tags("Tags")
    .page(100),
    Row::key(
        "ListCallAnalyticsJobs",
        "CallAnalyticsJobSummaries",
        &["CallAnalyticsJobName"],
        Some(("NextToken", "NextToken")),
        &[
            "CallAnalyticsJobName",
            "LanguageCode",
            "CallAnalyticsJobStatus",
            "FailureReason",
        ],
    )
    .page(100),
    Row::key(
        "ListLanguageModels",
        "Models",
        &["ModelName"],
        Some(("NextToken", "NextToken")),
        &[
            "ModelName",
            "LanguageCode",
            "BaseModelName",
            "ModelStatus",
            "UpgradeAvailability",
            "FailureReason",
        ],
    )
    .page(100),
    Row::key(
        "ListMedicalScribeJobs",
        "MedicalScribeJobSummaries",
        &["MedicalScribeJobName"],
        Some(("NextToken", "NextToken")),
        &[
            "MedicalScribeJobName",
            "LanguageCode",
            "MedicalScribeJobStatus",
            "FailureReason",
        ],
    )
    .page(100),
    Row::key(
        "ListMedicalTranscriptionJobs",
        "MedicalTranscriptionJobSummaries",
        &["MedicalTranscriptionJobName"],
        Some(("NextToken", "NextToken")),
        &[
            "MedicalTranscriptionJobName",
            "LanguageCode",
            "TranscriptionJobStatus",
            "FailureReason",
            "OutputLocationType",
            "Specialty",
            "ContentIdentificationType",
            "Type",
        ],
    )
    .page(100),
    Row::key(
        "ListMedicalVocabularies",
        "Vocabularies",
        &["VocabularyName"],
        Some(("NextToken", "NextToken")),
        &["VocabularyName", "LanguageCode", "VocabularyState"],
    )
    .page(100),
    Row::key(
        "ListTranscriptionJobs",
        "TranscriptionJobSummaries",
        &["TranscriptionJobName"],
        Some(("NextToken", "NextToken")),
        &[
            "TranscriptionJobName",
            "LanguageCode",
            "TranscriptionJobStatus",
            "FailureReason",
            "OutputLocationType",
            "IdentifyLanguage",
            "IdentifyMultipleLanguages",
        ],
    )
    .page(100),
    Row::key(
        "ListVocabularies",
        "Vocabularies",
        &["VocabularyName"],
        Some(("NextToken", "NextToken")),
        &["VocabularyName", "LanguageCode", "VocabularyState"],
    )
    .page(100),
    Row::key(
        "ListVocabularyFilters",
        "VocabularyFilters",
        &["VocabularyFilterName"],
        Some(("NextToken", "NextToken")),
        &["VocabularyFilterName", "LanguageCode"],
    )
    .page(100),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
