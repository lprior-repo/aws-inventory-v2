const VOICE_ID_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Amazon Connect Voice ID reached full shutdown on May 20, 2026; ListDomains and DescribeDomain are retired.";

reviewed_service! {
    "voice-id", &[];
    Mutating => "AssociateFraudster CreateDomain CreateWatchlist DeleteDomain DeleteFraudster DeleteSpeaker DeleteWatchlist DisassociateFraudster StartFraudsterRegistrationJob StartSpeakerEnrollmentJob TagResource UntagResource UpdateDomain UpdateWatchlist";
    Custom(VOICE_ID_RETIRED) => "DescribeDomain ListDomains";
    Content => "DescribeFraudster DescribeFraudsterRegistrationJob DescribeSpeaker DescribeSpeakerEnrollmentJob DescribeWatchlist EvaluateSession ListFraudsterRegistrationJobs ListFraudsters ListSpeakerEnrollmentJobs ListSpeakers ListWatchlists";
    TagOnly => "ListTagsForResource";
    Missing("DomainId, SpeakerId") => "OptOutSpeaker";
}
