use super::support::*;
use crate::overlay::{TagEndpoint, TagEndpointParent, TagEndpointRequest, TagEndpointSelector};

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AddTagsToCertificate",
            deferred_missing_binding(
                &["CertificateArn", "Tags"],
                "Adds one or more tags to an ACM certificate. Tags are labels that you can use to identify and organize your Amazon Web Services resources. Each tag consists of a key and an optional value . You specify the certificate on input by…",
            ),
        ),
        (
            "DescribeCertificate",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("CertificateArn")?,
                    Binding::From {
                        operation: name("ListCertificates")?,
                        path: path("CertificateArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("CertificateArn")?],
                exclude_response_members: vec![
                    path("Certificate.DomainValidationOptions.ValidationEmails")?,
                    path("Certificate.RenewalSummary.DomainValidationOptions.ValidationEmails")?,
                ],
                ..read(
                    "Certificate",
                    Identity::Arn(path("CertificateArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetAccountConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ExpiryEvents; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the account configuration options associated with an Amazon Web Services account.",
            ),
        ),
        (
            "GetAcmeExternalAccountBindingCredentials",
            denied(DenyReason::Secret),
        ),
        (
            "GetInventoryConfiguration",
            deferred(
                "No reviewed inventory identity or safe configuration read binding is available.",
            ),
        ),
        (
            "GetInventoryInsights",
            deferred("No reviewed inventory root or endpoint contract is available."),
        ),
        (
            "ListAcmeDomainValidations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("AcmeEndpointArn")?,
                    Binding::From {
                        operation: name("ListAcmeEndpoints")?,
                        path: path("AcmeEndpointArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("AcmeDomainValidationArn")?],
                ..read(
                    "AcmeDomainValidations",
                    Identity::Arn(path("AcmeDomainValidationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListAcmeEndpoints",
            OperationOverlay {
                queryable: vec![path("AcmeEndpointArn")?],
                ..read(
                    "AcmeEndpoints",
                    Identity::Arn(path("AcmeEndpointArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListAcmeExternalAccountBindings",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("AcmeEndpointArn")?,
                    Binding::From {
                        operation: name("ListAcmeEndpoints")?,
                        path: path("AcmeEndpointArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("AcmeExternalAccountBindingArn")?],
                ..read(
                    "ExternalAccountBindings",
                    Identity::Arn(path("AcmeExternalAccountBindingArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListInventoryFindings",
            deferred(
                "Requires CertificateIdentifier, but no reviewed inventory-root producer or stable finding identity is available.",
            ),
        ),
        (
            "ListInventoryRelatedResources",
            deferred(
                "Requires CertificateIdentifier, but no reviewed inventory-root producer or stable related-resource identity is available.",
            ),
        ),
        (
            "ListInventoryUsages",
            deferred(
                "Requires CertificateIdentifier, but no reviewed inventory-root producer or stable usage identity is available.",
            ),
        ),
        (
            "ListCertificates",
            OperationOverlay {
                fixed: [
                    (
                        path("Includes.keyTypes")?,
                        FixedValue::Strings(vec![
                            "RSA_1024".to_owned(),
                            "RSA_2048".to_owned(),
                            "RSA_3072".to_owned(),
                            "RSA_4096".to_owned(),
                            "EC_prime256v1".to_owned(),
                            "EC_secp384r1".to_owned(),
                            "EC_secp521r1".to_owned(),
                        ]),
                    ),
                    (
                        path("CertificateKeyPairOrigins")?,
                        FixedValue::Strings(vec![
                            "AWS_MANAGED".to_owned(),
                            "CUSTOMER_PROVIDED".to_owned(),
                            "ACME".to_owned(),
                        ]),
                    ),
                ]
                .into_iter()
                .collect(),
                queryable: vec![path("CertificateArn")?],
                ..read(
                    "CertificateSummaryList",
                    Identity::Arn(path("CertificateArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTagsForCertificate",
            TagEndpoint {
                parents: vec![TagEndpointParent {
                    operation: name("ListCertificates")?,
                    request: TagEndpointRequest::Member {
                        input: path("CertificateArn")?,
                        parent: path("CertificateArn")?,
                    },
                }],
                selector: TagEndpointSelector::List {
                    path: path("Tags")?,
                    key: path("Key")?,
                    value: path("Value")?,
                },
            }
            .operation(Scope::Region, Paginator::None)?,
        ),
        (
            "PutAccountConfiguration",
            deferred_missing_binding(
                &["IdempotencyToken"],
                "Adds or modifies account-level configurations in ACM. The supported configuration option is DaysBeforeExpiry . This option specifies the number of days prior to certificate expiration when ACM starts generating EventBridge…",
            ),
        ),
        (
            "RenewCertificate",
            deferred_missing_binding(
                &["CertificateArn"],
                "Renews an eligible ACM certificate . In order to renew your Amazon Web Services Private CA certificates with ACM, you must first grant the ACM service principal permission to do so . For more information, see Testing Managed…",
            ),
        ),
        (
            "SearchCertificates",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Results; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves a list of certificates matching search criteria. You can filter certificates by X.509 attributes and ACM specific properties like certificate status, type and renewal eligibility. This operation provides more flexible…",
            ),
        ),
        (
            "SearchInventory",
            deferred("No reviewed inventory root or stable search-result identity is available."),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "Adds one or more tags to an ACM resource. Tags are labels that you can use to identify and organize your Amazon Web Services resources. Each tag consists of a key and an optional value . Use this action for all ACM resource types…",
            ),
        ),
    ])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateAcmeDomainValidation",
    "CreateAcmeEndpoint",
    "CreateAcmeExternalAccountBinding",
    "DeleteAcmeDomainValidation",
    "DeleteAcmeEndpoint",
    "DeleteAcmeExternalAccountBinding",
    "DeleteCertificate",
    "DescribeAcmeAccount",
    "DescribeAcmeDomainValidation",
    "DescribeAcmeEndpoint",
    "DescribeAcmeExternalAccountBinding",
    "ExportCertificate",
    "GetCertificate",
    "ImportCertificate",
    "ListAcmeAccounts",
    "ListCertificateDomainValidations",
    "ListTagsForResource",
    "RemoveTagsFromCertificate",
    "RequestCertificate",
    "ResendValidationEmail",
    "RevokeAcmeAccount",
    "RevokeAcmeExternalAccountBinding",
    "RevokeCertificate",
    "UntagResource",
    "UpdateAcmeDomainValidation",
    "UpdateAcmeEndpoint",
    "UpdateCertificateOptions",
];
