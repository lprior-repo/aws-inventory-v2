use super::super::lowering::{cursor, keys, operations};
use super::super::{empty, name, path};
use crate::overlay::{
    ArnResourceKind, Binding, Emission, FixedValue, Identity, ItemSelector, MapKeyExclusion,
    NameError, OperationOverlay, OverlayClass, Paginator, Scope, SelectionKind, TagEndpoint,
    TagEndpointParent, TagEndpointRequest, TagEndpointSelector, UrlResourceKind,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "GetQueueAttributes" => OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::Root),
        identity: Some(Identity::MapArn { path: path("Attributes")?, key: "QueueArn".to_owned(), resource_kind: ArnResourceKind::SqsQueue, request_url: Some(path("QueueUrl")?) }),
        paginator: Some(Paginator::None),
        bind: std::collections::BTreeMap::from([(path("QueueUrl")?, Binding::FromUrl { operation: name("ListQueues")?, path: path("$")?, resource_kind: UrlResourceKind::SqsQueue })]),
        // SQS rejects explicit FIFO-only attributes on standard queues. All
        // returns the attributes applicable to that queue; filter volatile
        // response fields before persisting or hashing them.
        fixed: std::collections::BTreeMap::from([(path("AttributeNames")?, FixedValue::Strings(vec!["All".to_owned()]))]),
        exclude_map_keys: ["ApproximateNumberOfMessages", "ApproximateNumberOfMessagesNotVisible", "ApproximateNumberOfMessagesDelayed", "LastModifiedTimestamp"]
            .into_iter().map(|key| Ok(MapKeyExclusion { path: path("Attributes")?, key: key.to_owned() }))
            .collect::<Result<Vec<_>, NameError>>()?,
        ..empty()
    },
        "ListQueueTags" => TagEndpoint {
        parents: vec![TagEndpointParent { operation: name("GetQueueAttributes")?,
            request: TagEndpointRequest::Context { input: path("QueueUrl")?, parent: path("QueueUrl")? } }],
        selector: TagEndpointSelector::Map { path: path("Tags")? },
    }.operation(Scope::Region, Paginator::None)?,
        "ListQueues" => OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        emission: Emission::DiscoveryOnly,
        items: Some(ItemSelector::Explicit { path: path("QueueUrls")?, kind: SelectionKind::List }),
        identity: Some(keys(&["$"])?),
        page_size: Some(1000),
        paginator: Some(cursor("NextToken", "NextToken")?),
        ..empty()
    },
    })
}
