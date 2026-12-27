service_policy! { "amplifybackend";
    calls plans [
        ("ListS3Buckets", project!(
                read("Buckets", Identity::Template("arn:{partition}:s3:::{Name}".to_owned()), Scope::Account, Paginator::Token(crate::overlay::TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false }))?, ["Name"])),
    ]
    model [
        CloneBackend, CreateBackend, CreateBackendAPI, CreateBackendAuth, CreateBackendConfig,
        CreateBackendStorage, CreateToken, DeleteBackend, DeleteBackendAPI, DeleteBackendAuth,
        DeleteBackendStorage, DeleteToken, GenerateBackendAPIModels, GetBackend, GetBackendAPI,
        GetBackendAPIModels, GetBackendAuth, GetBackendJob, GetBackendStorage, GetToken,
        ImportBackendAuth, ImportBackendStorage, ListBackendJobs, RemoveAllBackends,
        RemoveBackendConfig, UpdateBackendAPI, UpdateBackendAuth, UpdateBackendConfig, UpdateBackendJob,
        UpdateBackendStorage,
    ]
}
