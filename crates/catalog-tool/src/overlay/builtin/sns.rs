use super::lowering::{arn, cursor, keys, operations, plan};
use super::{empty, name, path};
use crate::overlay::{
    ArnResourceKind, Binding, Identity, IdentityBranch, IdentityChoice, IdentityField,
    IdentityLeaf, IdentityPredicate, ItemSelector, MapKeyExclusion, NameError, OperationOverlay,
    OverlayClass, Paginator, ResourceProjection, Scope, TagEndpoint, TagEndpointParent,
    TagEndpointRequest, TagEndpointSelector, TokenPair,
};

super::lowering::reviewed_service! {
    "sns", "2026-11-15", "Automated Sol model review; no human approval";
    plans operations! {
        "ListTopics" => plan!(
            Enumerate Region "Topics", arn("TopicArn")?, cursor("NextToken", "NextToken")?),
        "ListOriginationNumbers" => plan!(
            Enumerate Region "PhoneNumbers", keys(&["Iso2CountryCode", "PhoneNumber"])?, cursor("NextToken", "NextToken")?,
            page_size: Some(30)),
        "GetTopicAttributes" => OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::Root),
        identity: Some(Identity::MapArn { path: path("Attributes")?, key: "TopicArn".to_owned(), resource_kind: ArnResourceKind::SnsTopic, request_url: None }),
        bind: std::collections::BTreeMap::from([(path("TopicArn")?, Binding::From { operation: name("ListTopics")?, path: path("TopicArn")? })]),
        exclude_map_keys: ["SubscriptionsConfirmed", "SubscriptionsPending", "SubscriptionsDeleted"]
            .into_iter().map(|key| Ok(MapKeyExclusion { path: path("Attributes")?, key: key.to_owned() }))
            .collect::<Result<Vec<_>, NameError>>()?,
        paginator: Some(Paginator::None),
        ..empty()
    },
        "GetDataProtectionPolicy" => OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::Root),
        identity: Some(Identity::CorrelatedKey(vec![IdentityField::RequestArn(path("ResourceArn")?)])),
        bind: std::collections::BTreeMap::from([(path("ResourceArn")?, Binding::From { operation: name("ListTopics")?, path: path("TopicArn")? })]),
        paginator: Some(Paginator::None),
        ..empty()
    },
        "ListTagsForResource" => TagEndpoint {
        parents: vec![TagEndpointParent { operation: name("ListTopics")?, request: TagEndpointRequest::Member { input: path("ResourceArn")?, parent: path("TopicArn")? } }],
        selector: TagEndpointSelector::List { path: path("Tags")?, key: path("Key")?, value: path("Value")? },
    }.operation(Scope::Region, Paginator::None)?,
        "ListSubscriptions" => subscriptions(None)?,
        "ListSubscriptionsByTopic" => subscriptions(Some("ListTopics"))?,
        "GetSubscriptionAttributes" => OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::Root),
        identity: Some(Identity::MapArn { path: path("Attributes")?, key: "SubscriptionArn".to_owned(), resource_kind: ArnResourceKind::SnsSubscription, request_url: None }),
        projection: Some(ResourceProjection::SensitiveMapDigest { path: path("Attributes")?, key: "Endpoint".to_owned() }),
        bind: std::collections::BTreeMap::from([(path("SubscriptionArn")?, Binding::FromArn { operation: name("ListSubscriptions")?, path: path("SubscriptionArn")?, arn_service: "sns".to_owned(), resource_kind: ArnResourceKind::SnsSubscription })]),
        paginator: Some(Paginator::None),
        ..empty()
    },
        "ListPlatformApplications" => plan!(
            Enumerate Region "PlatformApplications", arn("PlatformApplicationArn")?, cursor("NextToken", "NextToken")?,
            exclude_response_members: vec![path("PlatformApplications.Attributes")?]),
    }?;
    deny {
        Content => [
            CheckIfPhoneNumberIsOptedOut, GetEndpointAttributes, ListEndpointsByPlatformApplication,
            ListPhoneNumbersOptedOut, ListSMSSandboxPhoneNumbers,
        ],
        Mutating => [
            AddPermission, ConfirmSubscription, CreatePlatformApplication, CreatePlatformEndpoint,
            CreateSMSSandboxPhoneNumber, CreateTopic, DeleteEndpoint, DeletePlatformApplication,
            DeleteSMSSandboxPhoneNumber, DeleteTopic, OptInPhoneNumber, Publish, PublishBatch,
            PutDataProtectionPolicy, RemovePermission, SetEndpointAttributes,
            SetPlatformApplicationAttributes, SetSMSAttributes, SetSubscriptionAttributes,
            SetTopicAttributes, Subscribe, TagResource, Unsubscribe, UntagResource,
            VerifySMSSandboxPhoneNumber,
        ],
    }
    defer {
        "GetPlatformApplicationAttributes" => "ListPlatformApplications now safely discovers parent ARNs by omitting Attributes. This detail output contains only the open Attributes map: whole-member omission would leave no metadata, while selective map-key allowlisting and request-bound identity/parent enrichment remain unsupported. Arbitrary attribute values are not proven safe.",
        "GetSMSAttributes" => "Safe SMS settings return an attributes map with no stable identity. Needs account-region singleton identity and regional settings kind; runtime compiler rejects Identity::Template. Future request can explicitly select MonthlySpendLimit, DeliveryStatusIAMRole, DeliveryStatusSuccessSamplingRate, DefaultSenderID, DefaultSMSType and UsageReportS3Bucket; bucket names do not authorize reading usage-report content.",
        "GetSMSSandboxAccountStatus" => "Read-only regional account status returns only IsInSandbox. Needs account-region singleton identity and settings kind; IsInSandbox is mutable status, not identity, and runtime compiler rejects Identity::Template.",
    }
}

fn subscriptions(parent: Option<&str>) -> Result<OperationOverlay, NameError> {
    let pending = IdentityLeaf::Key(vec![
        path("TopicArn")?,
        path("Protocol")?,
        path("Endpoint")?,
    ]);
    let identity = Identity::Choice(IdentityChoice::Discriminated(vec![
        IdentityBranch::new(
            IdentityPredicate::TextEquals {
                path: path("SubscriptionArn")?,
                value: "PendingConfirmation".to_owned(),
            },
            pending.clone(),
        )?,
        IdentityBranch::new(
            IdentityPredicate::TextEquals {
                path: path("SubscriptionArn")?,
                value: "Deleted".to_owned(),
            },
            pending,
        )?,
        IdentityBranch::new(
            IdentityPredicate::Present(path("SubscriptionArn")?),
            IdentityLeaf::OwnedArn {
                path: path("SubscriptionArn")?,
                owner: path("Owner")?,
                resource_kind: ArnResourceKind::SnsSubscription,
            },
        )?,
    ]));
    let mut operation = OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("Subscriptions")?),
        identity: Some(identity),
        projection: Some(ResourceProjection::SensitiveDigest(path("Endpoint")?)),
        paginator: Some(Paginator::Token(TokenPair {
            input: path("NextToken")?,
            output: path("NextToken")?,
            optional: false,
        })),
        ..empty()
    };
    if let Some(present_parent) = parent {
        operation.class = Some(OverlayClass::Expand);
        operation.bind.insert(
            path("TopicArn")?,
            Binding::From {
                operation: name(present_parent)?,
                path: path("TopicArn")?,
            },
        );
    }
    Ok(operation)
}
