service_decisions! {
    defer {}
    deny {
        Mutating => [
            StartFailureModeAssessment, StartTestRun, StopTestRun, TagResource, UntagResource,
            UpdateAssertion, UpdateDependency, UpdateFailureModeFinding, UpdatePolicy,
            UpdateService, UpdateServiceFunction, UpdateSystem, UpdateTest, UpdateUserJourney,
        ],
    }
}
