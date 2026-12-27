service_decisions! {
    defer {}
    deny {
        Mutating => [
            AssociateCrossAccountReplica, CancelRotateSecret, CreateSecret, DeleteResourcePolicy,
            DeleteSecret, DisassociateCrossAccountReplica, PutResourcePolicy, PutSecretValue,
            RemoveRegionsFromReplication, RestoreSecret, RotateSecret, StopReplicationToReplica,
            TagResource, UntagResource, UpdateSecret, UpdateSecretVersionStage,
        ],
        Secret => [BatchGetSecretValue, GetSecretValue],
        Content => [GetRandomPassword],
    }
}
