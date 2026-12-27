service_policy! {
    "ebs", Vec::new();
    deny {
        GetSnapshotBlock => Content,
        ListSnapshotBlocks => Content,
        ListChangedBlocks => Content,
        StartSnapshot => Mutating,
        PutSnapshotBlock => Mutating,
        CompleteSnapshot => Mutating,
    }
}
