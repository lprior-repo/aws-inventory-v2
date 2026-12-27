service_decisions! {
    defer {
        GetServiceSettings => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ServiceSettings. Pinned request/ownership contract: Returns settings configured for Quick Setup in the requesting Amazon Web Services account and Amazon Web Services Region.",
    }
    deny {
        Mutating => [
            CreateConfigurationManager, DeleteConfigurationManager, TagResource, UntagResource,
            UpdateConfigurationDefinition, UpdateConfigurationManager, UpdateServiceSettings,
        ],
        Secret => [ListConfigurationManagers, ListConfigurations],
        ReferenceData => [ListQuickSetupTypes],
    }
}
