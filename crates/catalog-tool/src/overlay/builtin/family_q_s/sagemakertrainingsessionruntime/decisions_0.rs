service_decisions! {
    defer {}
    deny {
        Mutating => [ExecuteSamplingOperation, ExecuteTrainingOperation, SampleTrainingSession],
    }
}
