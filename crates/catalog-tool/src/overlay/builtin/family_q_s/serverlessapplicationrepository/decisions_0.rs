service_decisions! {
    defer {}
    deny {
        Mutating => [
            CreateApplication, CreateApplicationVersion, CreateCloudFormationChangeSet,
            CreateCloudFormationTemplate, DeleteApplication, PutApplicationPolicy,
            UpdateApplication,
        ],
    }
}
