service_decisions! {
    defer {}
    deny {
        Mutating => [
            CreateSupportPermit, DeleteSupportPermit, RejectSupportPermitRequest, TagResource,
            UntagResource,
        ],
        Secret => [ListSupportPermitRequests, ListSupportPermits],
    }
}
