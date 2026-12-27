use super::{Policy, reviewed, translate_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "translate",
        translate_plans_1::plans()?,
        &[
            (
                "CreateParallelData DeleteParallelData DeleteTerminology ImportTerminology StartTextTranslationJob StopTextTranslationJob TagResource UntagResource UpdateParallelData",
                Policy::Mutating,
            ),
            ("GetParallelData GetTerminology", Policy::Content),
            ("ListLanguages", Policy::ReferenceData),
            ("ListTagsForResource", Policy::TagOnly),
            (
                "TranslateDocument",
                Policy::Missing("Document, SourceLanguageCode, TargetLanguageCode"),
            ),
            (
                "TranslateText",
                Policy::Missing("Text, SourceLanguageCode, TargetLanguageCode"),
            ),
        ],
    )
}
