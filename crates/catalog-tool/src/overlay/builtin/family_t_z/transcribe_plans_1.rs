pub(super) use self::list_vocabularies as list_medical_vocabularies;
use super::{bind, inventory, path, paths, token};
use crate::overlay::{Identity, NameError, OperationOverlay, Paginator, Scope};

pub(super) fn describe_language_model() -> Result<OperationOverlay, NameError> {
    let mut operation = inventory(
        "LanguageModel",
        Identity::Key(paths(&["ModelName"])?),
        Paginator::None,
        Scope::Region,
    )?;
    operation.queryable = paths(&[
        "ModelName",
        "LanguageCode",
        "BaseModelName",
        "ModelStatus",
        "UpgradeAvailability",
        "FailureReason",
    ])?;
    bind(
        &mut operation,
        "ModelName",
        "ListLanguageModels",
        "ModelName",
    )?;
    Ok(operation)
}

pub(super) fn get_call_analytics_category() -> Result<OperationOverlay, NameError> {
    let mut operation = inventory(
        "CategoryProperties",
        Identity::Key(paths(&["CategoryName"])?),
        Paginator::None,
        Scope::Region,
    )?;
    operation.queryable = paths(&["CategoryName", "InputType"])?;
    operation.tags = Some(path("Tags")?);
    bind(
        &mut operation,
        "CategoryName",
        "ListCallAnalyticsCategories",
        "CategoryName",
    )?;
    Ok(operation)
}

pub(super) fn list_call_analytics_categories() -> Result<OperationOverlay, NameError> {
    let mut operation = inventory(
        "Categories",
        Identity::Key(paths(&["CategoryName"])?),
        token("NextToken", "NextToken")?,
        Scope::Region,
    )?;
    operation.queryable = paths(&["CategoryName", "InputType"])?;
    operation.tags = Some(path("Tags")?);
    operation.page_size = Some(100);
    Ok(operation)
}

pub(super) fn list_call_analytics_jobs() -> Result<OperationOverlay, NameError> {
    paged_list(
        "CallAnalyticsJobSummaries",
        "CallAnalyticsJobName",
        &[
            "CallAnalyticsJobName",
            "LanguageCode",
            "CallAnalyticsJobStatus",
            "FailureReason",
        ],
    )
}

pub(super) fn list_language_models() -> Result<OperationOverlay, NameError> {
    paged_list(
        "Models",
        "ModelName",
        &[
            "ModelName",
            "LanguageCode",
            "BaseModelName",
            "ModelStatus",
            "UpgradeAvailability",
            "FailureReason",
        ],
    )
}

pub(super) fn list_medical_scribe_jobs() -> Result<OperationOverlay, NameError> {
    paged_list(
        "MedicalScribeJobSummaries",
        "MedicalScribeJobName",
        &[
            "MedicalScribeJobName",
            "LanguageCode",
            "MedicalScribeJobStatus",
            "FailureReason",
        ],
    )
}

pub(super) fn list_medical_transcription_jobs() -> Result<OperationOverlay, NameError> {
    paged_list(
        "MedicalTranscriptionJobSummaries",
        "MedicalTranscriptionJobName",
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
}

pub(super) fn list_transcription_jobs() -> Result<OperationOverlay, NameError> {
    paged_list(
        "TranscriptionJobSummaries",
        "TranscriptionJobName",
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
}

pub(super) fn list_vocabularies() -> Result<OperationOverlay, NameError> {
    paged_list(
        "Vocabularies",
        "VocabularyName",
        &["VocabularyName", "LanguageCode", "VocabularyState"],
    )
}

pub(super) fn list_vocabulary_filters() -> Result<OperationOverlay, NameError> {
    paged_list(
        "VocabularyFilters",
        "VocabularyFilterName",
        &["VocabularyFilterName", "LanguageCode"],
    )
}

fn paged_list(items: &str, key: &str, queryable: &[&str]) -> Result<OperationOverlay, NameError> {
    let mut operation = inventory(
        items,
        Identity::Key(paths(&[key])?),
        token("NextToken", "NextToken")?,
        Scope::Region,
    )?;
    operation.queryable = paths(queryable)?;
    operation.page_size = Some(100);
    Ok(operation)
}
