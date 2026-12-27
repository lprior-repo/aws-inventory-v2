service_decisions! {
    defer {}
    deny {
        Mutating => [
            UpdateConfigurationSetReputationMetricsEnabled, UpdateConfigurationSetSendingEnabled,
            UpdateConfigurationSetTrackingOptions, UpdateCustomVerificationEmailTemplate,
            UpdateReceiptRule, UpdateTemplate, VerifyDomainIdentity, VerifyEmailIdentity,
        ],
    }
}
