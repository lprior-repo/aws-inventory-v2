service_decisions! {
    defer {}
    deny {
        Mutating => [
            UpdateAppVersion, UpdateAppVersionAppComponent, UpdateAppVersionResource,
            UpdateResiliencyPolicy,
        ],
    }
}
