use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateCertificateAuthority",
            deferred_missing_binding(
                &[
                    "CertificateAuthorityConfiguration",
                    "CertificateAuthorityType",
                ],
                "Creates a root or subordinate private certificate authority (CA). You must specify the CA configuration, an optional configuration for Online Certificate Status Protocol (OCSP) and/or a certificate revocation list (CRL), the CA…",
            ),
        ),
        (
            "CreateCertificateAuthorityAuditReport",
            deferred_missing_binding(
                &[
                    "CertificateAuthorityArn",
                    "S3BucketName",
                    "AuditReportResponseFormat",
                ],
                "Creates an audit report that lists every time that your CA private key is used to issue a certificate. The IssueCertificate and RevokeCertificate actions use the private key. To save the audit report to your designated Amazon S3…",
            ),
        ),
        (
            "CreatePermission",
            deferred_missing_binding(
                &["CertificateAuthorityArn", "Principal", "Actions"],
                "Grants one or more permissions on a private CA to the Certificate Manager (ACM) service principal ( acm.amazonaws.com ). These permissions allow ACM to issue and renew ACM certificates that reside in the same Amazon Web Services…",
            ),
        ),
        (
            "DeleteCertificateAuthority",
            deferred_missing_binding(
                &["CertificateAuthorityArn"],
                "Deletes a private certificate authority (CA). You must provide the Amazon Resource Name (ARN) of the private CA that you want to delete. You can find the ARN by calling the ListCertificateAuthorities action. Deleting a CA will…",
            ),
        ),
        (
            "DeletePermission",
            deferred_missing_binding(
                &["CertificateAuthorityArn", "Principal"],
                "Revokes permissions on a private CA granted to the Certificate Manager (ACM) service principal (acm.amazonaws.com). These permissions allow ACM to issue and renew ACM certificates that reside in the same Amazon Web Services…",
            ),
        ),
        (
            "DeletePolicy",
            deferred_missing_binding(
                &["ResourceArn"],
                "Deletes the resource-based policy attached to a private CA. Deletion will remove any access that the policy has granted. If there is no policy attached to the private CA, this action will return successful. If you delete a policy…",
            ),
        ),
        (
            "DescribeCertificateAuthority",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("CertificateAuthorityArn")?,
                    Binding::From {
                        operation: name("ListCertificateAuthorities")?,
                        path: path("Arn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                exclude_response_members: vec![path(
                    "CertificateAuthority.CertificateAuthorityConfiguration.CsrExtensions.SubjectInformationAccess.AccessLocation.Rfc822Name",
                )?],
                ..read(
                    "CertificateAuthority",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeCertificateAuthorityAuditReport",
            deferred_missing_binding(
                &["CertificateAuthorityArn", "AuditReportId"],
                "Lists information about a specific audit report created by calling the CreateCertificateAuthorityAuditReport action. Audit information is created every time the certificate authority (CA) private key is used. The private key is…",
            ),
        ),
        (
            "GetCertificate",
            deferred_missing_binding(
                &["CertificateAuthorityArn", "CertificateArn"],
                "Retrieves a certificate from your private CA or one that has been shared with you. The ARN of the certificate is returned when you call the IssueCertificate action. You must specify both the ARN of your private CA and the ARN of…",
            ),
        ),
        (
            "GetCertificateAuthorityCertificate",
            deferred_missing_binding(
                &["CertificateAuthorityArn"],
                "Retrieves the certificate and certificate chain for your private certificate authority (CA) or one that has been shared with you. Both the certificate and the chain are base64 PEM-encoded. The chain does not include the CA…",
            ),
        ),
        (
            "GetCertificateAuthorityCsr",
            deferred_missing_binding(
                &["CertificateAuthorityArn"],
                "Retrieves the certificate signing request (CSR) for your private certificate authority (CA). The CSR is created when you call the CreateCertificateAuthority action. Sign the CSR with your Amazon Web Services Private CA-hosted or…",
            ),
        ),
        (
            "GetPolicy",
            deferred_missing_binding(
                &["ResourceArn"],
                "Retrieves the resource-based policy attached to a private CA. If either the private CA resource or the policy cannot be found, this action returns a ResourceNotFoundException . The policy can be attached or updated with PutPolicy…",
            ),
        ),
        (
            "ImportCertificateAuthorityCertificate",
            deferred_missing_binding(
                &["CertificateAuthorityArn", "Certificate"],
                "Imports a signed private CA certificate into Amazon Web Services Private CA. This action is used when you are using a chain of trust whose root is located outside Amazon Web Services Private CA. Before you can call this action,…",
            ),
        ),
        (
            "IssueCertificate",
            deferred_missing_binding(
                &[
                    "CertificateAuthorityArn",
                    "Csr",
                    "SigningAlgorithm",
                    "Validity",
                ],
                "Uses your private certificate authority (CA), or one that has been shared with you, to issue a client certificate. This action returns the Amazon Resource Name (ARN) of the certificate. You can retrieve the certificate by calling…",
            ),
        ),
        (
            "ListCertificateAuthorities",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                exclude_response_members: vec![path(
                    "CertificateAuthorities.CertificateAuthorityConfiguration.CsrExtensions.SubjectInformationAccess.AccessLocation.Rfc822Name",
                )?],
                ..read(
                    "CertificateAuthorities",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPermissions",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("CertificateAuthorityArn")?,
                    Binding::From {
                        operation: name("ListCertificateAuthorities")?,
                        path: path("Arn")?,
                    },
                )]
                .into_iter()
                .collect(),
                ..read(
                    "Permissions",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("CertificateAuthorityArn")?),
                        IdentityField::Selected(path("Principal")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTags",
            deferred_missing_binding(
                &["CertificateAuthorityArn"],
                "Lists the tags, if any, that are associated with your private CA or one that has been shared with you. Tags are labels that you can use to identify and organize your CAs. Each tag consists of a key and an optional value. Call the…",
            ),
        ),
        (
            "PutPolicy",
            deferred_missing_binding(
                &["ResourceArn", "Policy"],
                "Attaches a resource-based policy to a private CA. A policy can also be applied by sharing a private CA through Amazon Web Services Resource Access Manager (RAM). For more information, see Attach a Policy for Cross-Account Access…",
            ),
        ),
        (
            "RestoreCertificateAuthority",
            deferred_missing_binding(
                &["CertificateAuthorityArn"],
                "Restores a certificate authority (CA) that is in the DELETED state. You can restore a CA during the period that you defined in the PermanentDeletionTimeInDays parameter of the DeleteCertificateAuthority action. Currently, you can…",
            ),
        ),
        (
            "RevokeCertificate",
            deferred_missing_binding(
                &[
                    "CertificateAuthorityArn",
                    "CertificateSerial",
                    "RevocationReason",
                ],
                "Revokes a certificate that was issued inside Amazon Web Services Private CA. If you enable a certificate revocation list (CRL) when you create or update your private CA, information about the revoked certificates will be included…",
            ),
        ),
        (
            "TagCertificateAuthority",
            deferred_missing_binding(
                &["CertificateAuthorityArn", "Tags"],
                "Adds one or more tags to your private CA. Tags are labels that you can use to identify and organize your Amazon Web Services resources. Each tag consists of a key and an optional value. You specify the private CA on input by its…",
            ),
        ),
        (
            "UntagCertificateAuthority",
            deferred_missing_binding(
                &["CertificateAuthorityArn", "Tags"],
                "Remove one or more tags from your private CA. A tag consists of a key-value pair. If you do not specify the value portion of the tag when calling this action, the tag will be removed regardless of value. If you specify a value,…",
            ),
        ),
        (
            "UpdateCertificateAuthority",
            deferred_missing_binding(
                &["CertificateAuthorityArn"],
                "Updates the status or configuration of a private certificate authority (CA). Your private CA must be in the ACTIVE or DISABLED state before you can update it. You can disable a private CA that is in the ACTIVE state or make a CA…",
            ),
        ),
    ])
}
