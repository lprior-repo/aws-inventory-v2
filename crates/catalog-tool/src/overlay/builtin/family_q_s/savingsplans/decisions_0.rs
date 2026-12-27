service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for the specified resource.",
    }
    deny {
        Mutating => [CreateSavingsPlan, DeleteQueuedSavingsPlan, TagResource, UntagResource],
        ReferenceData => [DescribeSavingsPlansOfferingRates, DescribeSavingsPlansOfferings],
    }
}
