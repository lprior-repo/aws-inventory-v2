use super::rows::{BindingSpec, NEXT, Row};

const ROWS: &[Row] = plans! {
    DescribeLanguageModel => "LanguageModel", Key(&["ModelName"]), LANGUAGE_MODEL_FIELDS,
        bindings: &[BindingSpec::same("ModelName", "ListLanguageModels")];
    GetCallAnalyticsCategory => "CategoryProperties", Key(&["CategoryName"]),
        &["CategoryName", "InputType"], tags: Some("Tags"),
        bindings: &[BindingSpec::same("CategoryName", "ListCallAnalyticsCategories")];
    ListCallAnalyticsCategories => "Categories", Key(&["CategoryName"]), &["CategoryName", "InputType"],
        tokens: NEXT, page_size: Some(100), tags: Some("Tags");
    ListCallAnalyticsJobs => "CallAnalyticsJobSummaries", Key(&["CallAnalyticsJobName"]),
        &["CallAnalyticsJobName", "LanguageCode", "CallAnalyticsJobStatus", "FailureReason"],
        tokens: NEXT, page_size: Some(100);
    ListLanguageModels => "Models", Key(&["ModelName"]), LANGUAGE_MODEL_FIELDS, tokens: NEXT,
        page_size: Some(100);
    ListMedicalScribeJobs => "MedicalScribeJobSummaries", Key(&["MedicalScribeJobName"]),
        &["MedicalScribeJobName", "LanguageCode", "MedicalScribeJobStatus", "FailureReason"],
        tokens: NEXT, page_size: Some(100);
    ListMedicalTranscriptionJobs => "MedicalTranscriptionJobSummaries", Key(&["MedicalTranscriptionJobName"]),
        &[
            "MedicalTranscriptionJobName", "LanguageCode", "TranscriptionJobStatus", "FailureReason",
            "OutputLocationType", "Specialty", "ContentIdentificationType", "Type",
        ], tokens: NEXT, page_size: Some(100);
    ListMedicalVocabularies => "Vocabularies", Key(&["VocabularyName"]), VOCABULARY_FIELDS, tokens: NEXT,
        page_size: Some(100);
    ListTranscriptionJobs => "TranscriptionJobSummaries", Key(&["TranscriptionJobName"]),
        &[
            "TranscriptionJobName", "LanguageCode", "TranscriptionJobStatus", "FailureReason",
            "OutputLocationType", "IdentifyLanguage", "IdentifyMultipleLanguages",
        ], tokens: NEXT, page_size: Some(100);
    ListVocabularies => "Vocabularies", Key(&["VocabularyName"]), VOCABULARY_FIELDS, tokens: NEXT,
        page_size: Some(100);
    ListVocabularyFilters => "VocabularyFilters", Key(&["VocabularyFilterName"]),
        &["VocabularyFilterName", "LanguageCode"], tokens: NEXT, page_size: Some(100);
};

reviewed_service! {
    "transcribe", ROWS;
    Mutating => "CreateCallAnalyticsCategory CreateLanguageModel CreateMedicalVocabulary CreateVocabulary CreateVocabularyFilter DeleteCallAnalyticsCategory DeleteCallAnalyticsJob DeleteLanguageModel DeleteMedicalScribeJob DeleteMedicalTranscriptionJob DeleteMedicalVocabulary DeleteTranscriptionJob DeleteVocabulary DeleteVocabularyFilter StartCallAnalyticsJob StartMedicalScribeJob StartMedicalTranscriptionJob StartTranscriptionJob TagResource UntagResource UpdateCallAnalyticsCategory UpdateLanguageModel UpdateMedicalVocabulary UpdateVocabulary UpdateVocabularyFilter";
    Content => "GetCallAnalyticsJob GetMedicalScribeJob GetMedicalTranscriptionJob GetMedicalVocabulary GetTranscriptionJob GetVocabulary GetVocabularyFilter TranscribeAudio";
    TagOnly => "ListTagsForResource";
}

const LANGUAGE_MODEL_FIELDS: &[&str] = &[
    "ModelName",
    "LanguageCode",
    "BaseModelName",
    "ModelStatus",
    "UpgradeAvailability",
    "FailureReason",
];
const VOCABULARY_FIELDS: &[&str] = &["VocabularyName", "LanguageCode", "VocabularyState"];
