service_decisions! {
    defer {}
    deny {
        Mutating => [
            StartCodeRemediation, StartCodeReviewJob, StartPentestJob, StartThreatModelJob,
            StopCodeReviewJob, StopPentestJob, StopThreatModelJob, TagResource, UntagResource,
            UpdateAgentSpace, UpdateApplication, UpdateCodeReview, UpdateFinding,
            UpdateIntegratedResources, UpdateIntegration, UpdatePentest,
            UpdatePrivateConnectionCertificate, UpdateSecurityRequirementPack, UpdateTargetDomain,
            UpdateThreat, UpdateThreatModel, ResumePentestJob,
        ],
    }
}
