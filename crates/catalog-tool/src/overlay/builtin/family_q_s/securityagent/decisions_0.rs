service_decisions! {
    defer {}
    deny {
        Mutating => [
            AddArtifact, BatchCreateSecurityRequirements, BatchDeleteCodeReviews,
            BatchDeletePentests, BatchDeleteSecurityRequirements, BatchDeleteThreatModels,
            BatchDisassociateFindingIssue, BatchExportFindings, BatchUpdateSecurityRequirements,
            CreateAgentSpace, CreateApplication, CreateCodeReview, CreateIntegration,
            CreateMembership, CreatePentest, CreatePrivateConnection, CreateSecurityRequirementPack,
            CreateTargetDomain, CreateThreat, CreateThreatModel, DeleteAgentSpace,
            DeleteApplication, DeleteArtifact, DeleteIntegration, DeleteMembership,
            DeletePrivateConnection, DeleteSecurityRequirementPack, DeleteTargetDomain,
            ImportSecurityRequirements,
        ],
    }
}
