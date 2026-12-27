use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "transcribe-streaming",
        Vec::new(),
        &[
            ("GetMedicalScribeStream", Policy::Content),
            (
                "StartCallAnalyticsStreamTranscription StartMedicalScribeStream StartMedicalStreamTranscription StartStreamTranscription",
                Policy::Mutating,
            ),
        ],
    )
}
