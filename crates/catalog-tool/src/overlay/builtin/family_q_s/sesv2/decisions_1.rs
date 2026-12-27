service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Retrieve a list of the tags (keys and values) that are associated with a specified resource. A tag is a label that you optionally define and associate with a resource. Each tag consists of a required tag key and an optional associated tag value . A tag key is a general label that acts as a category ",
    }
    deny {
        Content => [ListContacts, ListSuppressedDestinations],
        Mutating => [
            PutAccountDedicatedIpWarmupAttributes, PutAccountDetails, PutAccountPricingAttributes,
            PutAccountSendingAttributes, PutAccountSuppressionAttributes, PutAccountVdmAttributes,
            PutConfigurationSetArchivingOptions, PutConfigurationSetDeliveryOptions,
            PutConfigurationSetReputationOptions, PutConfigurationSetSendingOptions,
            PutConfigurationSetSuppressionOptions, PutConfigurationSetTrackingOptions,
            PutConfigurationSetVdmOptions, PutDedicatedIpInPool,
            PutDedicatedIpPoolScalingAttributes, PutDedicatedIpWarmupAttributes,
            PutDeliverabilityDashboardOption, PutEmailIdentityConfigurationSetAttributes,
            PutEmailIdentityDkimAttributes, PutEmailIdentityDkimSigningAttributes,
            PutEmailIdentityFeedbackAttributes, PutEmailIdentityMailFromAttributes,
            PutSuppressedDestination, PutTenantSuppressionAttributes, SendBulkEmail,
            SendCustomVerificationEmail, SendEmail, TagResource, TestRenderEmailTemplate,
            UntagResource, UpdateConfigurationSet, UpdateConfigurationSetEventDestination,
            UpdateContact, UpdateContactList, UpdateCustomVerificationEmailTemplate,
            UpdateEmailIdentityPolicy, UpdateEmailTemplate,
            UpdateReputationEntityCustomerManagedStatus, UpdateReputationEntityPolicy,
            PutAccountDeliveryAttributes,
        ],
    }
}
