use super::support::*;

plans! { part_0 {
    ("ListS3Buckets", OperationOverlay {
            queryable: vec![path("Name")?],
            ..read(
                "Buckets",
                Identity::Template("arn:{partition}:s3:::{Name}".to_owned()),
                Scope::Account,
                Paginator::Token(crate::overlay::TokenPair {
                    input: path("NextToken")?,
                    output: path("NextToken")?,
                    optional: false,
                }),
            )?
        }),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    CloneBackend, CreateBackend, CreateBackendAPI, CreateBackendAuth, CreateBackendConfig,
    CreateBackendStorage, CreateToken, DeleteBackend, DeleteBackendAPI, DeleteBackendAuth,
    DeleteBackendStorage, DeleteToken, GenerateBackendAPIModels, GetBackend, GetBackendAPI,
    GetBackendAPIModels, GetBackendAuth, GetBackendJob, GetBackendStorage, GetToken,
    ImportBackendAuth, ImportBackendStorage, ListBackendJobs, RemoveAllBackends,
    RemoveBackendConfig, UpdateBackendAPI, UpdateBackendAuth, UpdateBackendConfig, UpdateBackendJob,
    UpdateBackendStorage,
}
