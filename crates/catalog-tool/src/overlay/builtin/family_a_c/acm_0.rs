use super::support::*;
use crate::overlay::{
    ExecutionBranch, TagEndpoint, TagEndpointParent, TagEndpointRequest, TagEndpointSelector,
};

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeCertificate",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("CertificateArn", "ListCertificates", "CertificateArn")?,
                queryable: vec![path("CertificateArn")?],
                exclude_response_members: vec![
                    path("Certificate.DomainValidationOptions.ValidationEmails")?,
                    path("Certificate.RenewalSummary.DomainValidationOptions.ValidationEmails")?,
                ],
                ..super::regional_arn("Certificate", "CertificateArn", None)?
            },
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
                bind: from_binding("AcmeEndpointArn", "ListAcmeEndpoints", "AcmeEndpointArn")?,
                queryable: vec![path("AcmeDomainValidationArn")?],
                ..super::regional_arn(
                    "AcmeDomainValidations",
                    "AcmeDomainValidationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        arn_listing(
            "ListAcmeEndpoints",
            "AcmeEndpoints",
            "AcmeEndpointArn",
            "NextToken",
        )?,
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListAcmeExternalAccountBindings",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("AcmeEndpointArn", "ListAcmeEndpoints", "AcmeEndpointArn")?,
                queryable: vec![path("AcmeExternalAccountBindingArn")?],
                ..super::regional_arn(
                    "ExternalAccountBindings",
                    "AcmeExternalAccountBindingArn",
                    Some(("NextToken", "NextToken")),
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
                branches: vec![
                    ExecutionBranch {
                        discriminator: "default_hierarchy".to_owned(),
                        fixed: Default::default(),
                        bind: Default::default(),
                        emission: None,
                        row_policy: None,
                        scope: Scope::Region,
                        request_region: None,
                    },
                    ExecutionBranch {
                        discriminator: "amazon_n2".to_owned(),
                        fixed: [(
                            path("RootHierarchyTypes")?,
                            FixedValue::Strings(vec![
                                "N2_AMAZON_MANAGED".to_owned(),
                                "N2_SFG2_AMAZON_MANAGED".to_owned(),
                            ]),
                        )]
                        .into_iter()
                        .collect(),
                        bind: Default::default(),
                        emission: None,
                        row_policy: None,
                        scope: Scope::Region,
                        request_region: None,
                    },
                ],
                ..super::regional_arn(
                    "CertificateSummaryList",
                    "CertificateArn",
                    Some(("NextToken", "NextToken")),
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
            "SearchInventory",
            deferred("No reviewed inventory root or stable search-result identity is available."),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::MemberPath;
    use std::collections::BTreeSet;

    fn list_certificates() -> Result<OperationOverlay, NameError> {
        super::part_1()?
            .into_iter()
            .find(|(name, _)| *name == "ListCertificates")
            .map(|(_, overlay)| overlay)
            .ok_or_else(|| NameError {
                value: "ListCertificates absent from acm part_1".to_owned(),
            })
    }

    #[test]
    fn list_certificates_covers_default_and_n2_hierarchy_streams() -> Result<(), NameError> {
        let certificates = list_certificates()?;
        assert_eq!(certificates.class, Some(OverlayClass::Enumerate));
        assert_eq!(
            certificates
                .branches
                .iter()
                .map(|branch| branch.discriminator.as_str())
                .collect::<BTreeSet<_>>(),
            BTreeSet::from(["default_hierarchy", "amazon_n2"])
        );
        assert_eq!(
            certificates
                .fixed
                .get(&MemberPath::selected("Includes.keyTypes")?),
            Some(&FixedValue::Strings(vec![
                "RSA_1024".to_owned(),
                "RSA_2048".to_owned(),
                "RSA_3072".to_owned(),
                "RSA_4096".to_owned(),
                "EC_prime256v1".to_owned(),
                "EC_secp384r1".to_owned(),
                "EC_secp521r1".to_owned(),
            ]))
        );
        assert_eq!(
            certificates
                .fixed
                .get(&MemberPath::selected("CertificateKeyPairOrigins")?),
            Some(&FixedValue::Strings(vec![
                "AWS_MANAGED".to_owned(),
                "CUSTOMER_PROVIDED".to_owned(),
                "ACME".to_owned(),
            ]))
        );
        Ok(())
    }

    #[test]
    fn list_certificates_n2_stream_pins_both_n2_root_hierarchy_types() -> Result<(), NameError> {
        let certificates = list_certificates()?;
        let n2 = certificates
            .branches
            .iter()
            .find(|branch| branch.discriminator == "amazon_n2")
            .ok_or_else(|| NameError {
                value: "amazon_n2 branch absent".to_owned(),
            })?;
        assert_eq!(
            n2.fixed.get(&MemberPath::selected("RootHierarchyTypes")?),
            Some(&FixedValue::Strings(vec![
                "N2_AMAZON_MANAGED".to_owned(),
                "N2_SFG2_AMAZON_MANAGED".to_owned(),
            ]))
        );
        assert_eq!(n2.scope, Scope::Region);
        let default = certificates
            .branches
            .iter()
            .find(|branch| branch.discriminator == "default_hierarchy")
            .ok_or_else(|| NameError {
                value: "default_hierarchy branch absent".to_owned(),
            })?;
        assert!(default.fixed.is_empty());
        assert_eq!(default.scope, Scope::Region);
        Ok(())
    }
}

reviewed_deferrals! {
    "AddTagsToCertificate" => Requires(&["CertificateArn", "Tags"], "Adds one or more tags to an ACM certificate. Tags are labels that you can use to identify and organize your Amazon Web Services resources. Each tag consists of a key and an optional value . You specify the certificate on input by…"),
    "GetAccountConfiguration" => Output("ExpiryEvents", "Returns the account configuration options associated with an Amazon Web Services account."),
    "PutAccountConfiguration" => Requires(&["IdempotencyToken"], "Adds or modifies account-level configurations in ACM. The supported configuration option is DaysBeforeExpiry . This option specifies the number of days prior to certificate expiration when ACM starts generating EventBridge…"),
    "RenewCertificate" => Requires(&["CertificateArn"], "Renews an eligible ACM certificate . In order to renew your Amazon Web Services Private CA certificates with ACM, you must first grant the ACM service principal permission to do so . For more information, see Testing Managed…"),
    "SearchCertificates" => Output("Results", "Retrieves a list of certificates matching search criteria. You can filter certificates by X.509 attributes and ACM specific properties like certificate status, type and renewal eligibility. This operation provides more flexible…"),
    "TagResource" => Requires(&["ResourceArn", "Tags"], "Adds one or more tags to an ACM resource. Tags are labels that you can use to identify and organize your Amazon Web Services resources. Each tag consists of a key and an optional value . Use this action for all ACM resource types…"),
}
