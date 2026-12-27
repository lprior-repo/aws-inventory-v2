use super::super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::super::{empty, name, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, BindingTransform, ChildEligibility, ContextSource, Identity, IdentityField,
    ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator, ResourceEmission,
    RowOperand, RowPolicy, RowPredicate, RowValueType, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListHostedZones" => plan!(
            Enumerate Account "HostedZones", keys(&["Id"])?, Paginator::Tokens { pairs: vec![TokenPair { input: path("Marker")?, output: path("NextMarker")?, optional: false }], truncated: Some(path("IsTruncated")?) },
            page_size: Some(100),
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("Name")?, path("Config.PrivateZone")?, path("LinkedService.ServicePrincipal")?]),
        "GetHostedZone" => plan!(Expand Account "HostedZone", keys(&["Id"])?, Paginator::None,
            bind: [(path("Id")?, Binding::Transformed {
            binding: Box::new(Binding::From { operation: name("ListHostedZones")?, path: path("Id")? }),
            transform: BindingTransform::StripPrefix("/hostedzone/".to_owned()),
        })].into_iter().collect(),
            quota_group: Some("route53".to_owned())),
        "ListHealthChecks" => plan!(
            Enumerate Account "HealthChecks", keys(&["Id"])?, Paginator::Tokens { pairs: vec![TokenPair { input: path("Marker")?, output: path("NextMarker")?, optional: false }], truncated: Some(path("IsTruncated")?) },
            page_size: Some(50),
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("HealthCheckConfig.Type")?, path("HealthCheckConfig.IPAddress")?, path("HealthCheckConfig.FullyQualifiedDomainName")?, path("HealthCheckConfig.ChildHealthChecks")?, path("HealthCheckConfig.AlarmIdentifier.Name")?, path("HealthCheckConfig.AlarmIdentifier.Region")?, path("HealthCheckConfig.RoutingControlArn")?]),
        "GetHealthCheck" => plan!(Expand Account "HealthCheck", keys(&["Id"])?, Paginator::None,
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("HealthCheckConfig.Type")?, path("HealthCheckConfig.ChildHealthChecks")?, path("HealthCheckConfig.AlarmIdentifier.Name")?, path("HealthCheckConfig.AlarmIdentifier.Region")?, path("HealthCheckConfig.RoutingControlArn")?],
            bind: from_binding("HealthCheckId", "ListHealthChecks", "Id")?),
        "ListCidrCollections" => plan!(
            Enumerate Account "CidrCollections", arn("Arn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(5),
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Arn")?, path("Id")?, path("Name")?, path("Version")?]),
        "ListQueryLoggingConfigs" => plan!(
            Enumerate Account "QueryLoggingConfigs", keys(&["Id"])?, cursor("NextToken", "NextToken")?,
            page_size: Some(50),
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("HostedZoneId")?, path("CloudWatchLogsLogGroupArn")?]),
        "GetQueryLoggingConfig" => plan!(Expand Account "QueryLoggingConfig", keys(&["Id"])?, Paginator::None,
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("HostedZoneId")?, path("CloudWatchLogsLogGroupArn")?],
            bind: from_binding("Id", "ListQueryLoggingConfigs", "Id")?),
        "GetCheckerIpRanges" => OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    },
        "GetDNSSEC" => plan!(
            Expand Account "Status", Identity::CorrelatedKey(vec![IdentityField::Request(path("HostedZoneId")?)]), Paginator::None,
            bind: [(path("HostedZoneId")?, Binding::Transformed {
            binding: Box::new(Binding::From { operation: name("ListHostedZones")?, path: path("Id")? }),
            transform: BindingTransform::StripPrefix("/hostedzone/".to_owned()),
        })].into(),
            queryable: vec![path("ServeSignature")?],
            row_policy: RowPolicy {
            child: Some(ChildEligibility {
                operation: name("ListHostedZones")?,
                predicate: RowPredicate::BooleanEquals {
                    operand: RowOperand {
                        source: ContextSource::SelectedItem,
                        path: path("Config.PrivateZone")?,
                        value_type: RowValueType::Boolean,
                    },
                    value: false,
                },
            }),
            ..RowPolicy::default()
        },
            additional_resources: vec![ResourceEmission::new("key_signing_keys",
            ItemSelector::parse("KeySigningKeys")?, Identity::CorrelatedKey(vec![
                IdentityField::Request(path("HostedZoneId")?),
                IdentityField::Selected(path("Name")?),
            ]))]),
        "GetGeoLocation" => OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    },
        "GetReusableDelegationSet" => plan!(Expand Account "DelegationSet", keys(&["Id"])?, Paginator::None,
            bind: [(path("Id")?, Binding::Transformed {
            binding: Box::new(Binding::From { operation: name("ListReusableDelegationSets")?, path: path("Id")? }),
            transform: BindingTransform::StripPrefix("/delegationset/".to_owned()),
        })].into_iter().collect(),
            quota_group: Some("route53".to_owned())),
    })
}
