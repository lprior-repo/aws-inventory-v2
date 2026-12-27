use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

const VOICE_ID_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Amazon Connect Voice ID reached full shutdown on May 20, 2026; ListDomains and DescribeDomain are retired.";

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "voice-id",
        Vec::new(),
        &[
            (
                "AssociateFraudster CreateDomain CreateWatchlist DeleteDomain DeleteFraudster DeleteSpeaker DeleteWatchlist DisassociateFraudster StartFraudsterRegistrationJob StartSpeakerEnrollmentJob TagResource UntagResource UpdateDomain UpdateWatchlist",
                Policy::Mutating,
            ),
            (
                "DescribeDomain ListDomains",
                Policy::Custom(VOICE_ID_RETIRED),
            ),
            (
                "DescribeFraudster DescribeFraudsterRegistrationJob DescribeSpeaker DescribeSpeakerEnrollmentJob DescribeWatchlist EvaluateSession ListFraudsterRegistrationJobs ListFraudsters ListSpeakerEnrollmentJobs ListSpeakers ListWatchlists",
                Policy::Content,
            ),
            ("ListTagsForResource", Policy::TagOnly),
            ("OptOutSpeaker", Policy::Missing("DomainId, SpeakerId")),
        ],
    )
}
