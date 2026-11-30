use super::super::{empty, name, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, ContextSource, FixedValue, Identity, IdentityField, ItemSelector, NameError,
    OperationOverlay, OverlayClass, Paginator, Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
("DisassociateAccessPolicy", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("DisassociateIdentityProviderConfig", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("ListAccessEntries", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("accessEntries")?),
        page_size: Some(100),
        bind: [(path("clusterName")?, Binding::From { operation: name("ListClusters")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Key(vec![path("$")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListAccessPolicies", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    }),
("ListAddons", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("addons")?),
        page_size: Some(100),
        bind: [(path("clusterName")?, Binding::From { operation: name("ListClusters")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Key(vec![path("$")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListAssociatedAccessPolicies", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("associatedAccessPolicies")?),
        bind: [(path("clusterName")?, Binding::Context { operation: name("ListAccessEntries")?, source: ContextSource::Request, path: path("clusterName")? }), (path("principalArn")?, Binding::From { operation: name("ListAccessEntries")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::CorrelatedKey(vec![IdentityField::Request(path("clusterName")?), IdentityField::Request(path("principalArn")?), IdentityField::Selected(path("policyArn")?)])),
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListCapabilities", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("capabilities")?),
        page_size: Some(5),
        bind: [(path("clusterName")?, Binding::From { operation: name("ListClusters")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Arn(path("arn")?)),
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListCertificateAuthorities", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("certificateAuthorities")?),
        bind: [(path("clusterName")?, Binding::From { operation: name("ListClusters")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::CorrelatedKey(vec![IdentityField::Request(path("clusterName")?), IdentityField::Selected(path("id")?)])),
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListClusters", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("clusters")?),
        page_size: Some(5),
        fixed: [(path("include")?, FixedValue::Strings(vec!["all".to_owned()]))].into_iter().collect(),
        identity: Some(Identity::Template("arn:{partition}:eks:{region}:{account}:cluster/{$}".to_owned())),
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListEksAnywhereSubscriptions", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("subscriptions")?),
        identity: Some(Identity::Arn(path("arn")?)),
        exclude_response_members: vec![path("subscriptions.licenses.token")?],
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListFargateProfiles", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("fargateProfileNames")?),
        page_size: Some(100),
        bind: [(path("clusterName")?, Binding::From { operation: name("ListClusters")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Key(vec![path("$")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListIdentityProviderConfigs", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("identityProviderConfigs")?),
        page_size: Some(100),
        bind: [(path("clusterName")?, Binding::From { operation: name("ListClusters")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Key(vec![path("type")?, path("name")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListInsights", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("Read-only modeled POST /clusters/{clusterName}/insights lists configuration/upgrade findings in insights[]; default filter covers every category/status. Token nextToken -> nextToken, maxResults (1..100). Required clusterName can bind from ListClusters scalar item $; selected id lacks owning cluster context. Need cluster-qualified identity/correlated DescribeInsight expansion and a reviewed API-only kind. No StartInsightsRefresh call is authorized.".to_owned()),
        ..empty()
    }),
("ListNodegroups", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("nodegroups")?),
        page_size: Some(100),
        bind: [(path("clusterName")?, Binding::From { operation: name("ListClusters")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Key(vec![path("$")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListPodIdentityAssociations", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("associations")?),
        page_size: Some(5),
        bind: [(path("clusterName")?, Binding::From { operation: name("ListClusters")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Arn(path("associationArn")?)),
        paginator: Some(Paginator::Token(TokenPair { input: path("nextToken")?, output: path("nextToken")?, optional: false })),
        ..empty()
    }),
("ListTagsForResource", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("GET resource tags; required resourceArn, output root has only tags map, no response ARN or stable per-resource identity, no paginator. Tags are inline on modeled resource descriptions, so do not create standalone tag-value identities. Need explicit multi-resource ARN source selection and request-context enrichment/deduplication; current overlay represents neither a polymorphic tag enrichment nor inherited identity.".to_owned()),
        ..empty()
    }),
("ListUpdates", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("GET update IDs in updateIds[], token nextToken -> nextToken, maxResults (1..100). Required name and optional nodegroupName/addonName/capabilityName select distinct resource histories. Scalar ID can be selected with $, but selected items omit all resource context. Need request-qualified identity and correlated multi-variant parent request provenance; a single cluster-only plan would omit node-group/add-on/capability histories.".to_owned()),
        ..empty()
    }),
("RegisterCluster", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("StartInsightsRefresh", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("TagResource", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    })
    ])
}
