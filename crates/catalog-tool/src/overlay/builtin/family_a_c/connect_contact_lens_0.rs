service_policy! { "connect-contact-lens";
    calls plans [
        ("ListRealtimeContactAnalysisSegments", denied(DenyReason::Content)),
    ]
}
