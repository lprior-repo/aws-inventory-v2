service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags attached to the resource.",
    }
    deny {
        Mutating => [
            DeleteEarthObservationJob, DeleteVectorEnrichmentJob, ExportEarthObservationJob,
            ExportVectorEnrichmentJob, StopEarthObservationJob, StopVectorEnrichmentJob,
            TagResource, UntagResource,
        ],
        ReferenceData => [ListRasterDataCollections],
        Paid => [StartEarthObservationJob, StartVectorEnrichmentJob],
    }
}
