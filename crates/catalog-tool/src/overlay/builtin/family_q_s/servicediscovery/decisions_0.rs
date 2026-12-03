use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListNamespaces",
            "Namespaces have Type HTTP, DNS_PUBLIC or DNS_PRIVATE, corresponding to distinct canonical CFN namespace kinds. A single static per-operation kind would misclassify at least two variants; selecting only one type would silently omit namespace inventory. Requires per-item kind dispatch or finite typed request union.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceARN. Pinned purpose: Lists tags for the specified resource.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CreateHttpNamespace",
                "CreatePrivateDnsNamespace",
                "CreatePublicDnsNamespace",
                "CreateService",
                "DeleteNamespace",
                "DeleteService",
                "DeleteServiceAttributes",
                "DeregisterInstance",
                "RegisterInstance",
                "TagResource",
                "UntagResource",
                "UpdateHttpNamespace",
                "UpdateInstanceCustomHealthStatus",
                "UpdatePrivateDnsNamespace",
                "UpdatePublicDnsNamespace",
                "UpdateService",
                "UpdateServiceAttributes",
            ],
        ),
        (
            DenyReason::Content,
            &["DiscoverInstances", "DiscoverInstancesRevision"],
        ),
    ],
};
