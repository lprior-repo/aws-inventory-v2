#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportIdentityEvidence {
    UniqueExact,
    Ambiguous,
    Unsupported,
    Unverified,
    Missing,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportProviderEvidence {
    Supported,
    Unsupported,
    Unverified,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportEvidenceFreshness {
    Current,
    Stale,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportOwnership {
    Unmanaged,
    Adopted,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ImportEvidence {
    pub(crate) identity: ImportIdentityEvidence,
    pub(crate) freshness: ImportEvidenceFreshness,
    pub(crate) relationship_verified: bool,
    pub(crate) provider: ImportProviderEvidence,
    pub(crate) format_supported: bool,
    pub(crate) ownership: ImportOwnership,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportRejection {
    AmbiguousIdentity,
    UnsupportedIdentity,
    NoExactIdentity,
    StaleEvidence,
    UnverifiedEvidence,
    UnsupportedFormat,
    UnsupportedProvider,
    AlreadyAdopted,
    UnknownOwnership,
    InvalidStableIdentity,
    InvalidTarget,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportDecision<I> {
    Suggested(I),
    Rejected(ImportRejection),
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn identity_rejection_spec(
        identity: ImportIdentityEvidence,
    ) -> Option<ImportRejection> {
        match identity {
            ImportIdentityEvidence::UniqueExact => None,
            ImportIdentityEvidence::Ambiguous => Some(ImportRejection::AmbiguousIdentity),
            ImportIdentityEvidence::Unsupported => Some(ImportRejection::UnsupportedIdentity),
            ImportIdentityEvidence::Unverified => Some(ImportRejection::UnverifiedEvidence),
            ImportIdentityEvidence::Missing => Some(ImportRejection::NoExactIdentity),
        }
    }

    pub(crate) open spec fn admission_rejection_spec(
        evidence: &ImportEvidence,
    ) -> Option<ImportRejection> {
        if evidence.freshness == ImportEvidenceFreshness::Stale {
            Some(ImportRejection::StaleEvidence)
        } else if !evidence.relationship_verified
            || evidence.provider == ImportProviderEvidence::Unverified
        {
            Some(ImportRejection::UnverifiedEvidence)
        } else if !evidence.format_supported {
            Some(ImportRejection::UnsupportedFormat)
        } else if evidence.provider == ImportProviderEvidence::Unsupported {
            Some(ImportRejection::UnsupportedProvider)
        } else {
            match evidence.ownership {
                ImportOwnership::Unmanaged => None,
                ImportOwnership::Adopted => Some(ImportRejection::AlreadyAdopted),
                ImportOwnership::Unknown => Some(ImportRejection::UnknownOwnership),
            }
        }
    }

    pub(crate) open spec fn decide_import_suggestion_spec<I>(
        stable_identity: I,
        evidence: ImportEvidence,
    ) -> ImportDecision<I> {
        match identity_rejection_spec(evidence.identity) {
            Some(rejection) => ImportDecision::Rejected(rejection),
            None => match admission_rejection_spec(&evidence) {
                Some(rejection) => ImportDecision::Rejected(rejection),
                None => ImportDecision::Suggested(stable_identity),
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == identity_rejection_spec(identity),
))]
fn identity_rejection(identity: ImportIdentityEvidence) -> Option<ImportRejection> {
    match identity {
        ImportIdentityEvidence::UniqueExact => None,
        ImportIdentityEvidence::Ambiguous => Some(ImportRejection::AmbiguousIdentity),
        ImportIdentityEvidence::Unsupported => Some(ImportRejection::UnsupportedIdentity),
        ImportIdentityEvidence::Unverified => Some(ImportRejection::UnverifiedEvidence),
        ImportIdentityEvidence::Missing => Some(ImportRejection::NoExactIdentity),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == admission_rejection_spec(evidence),
))]
fn admission_rejection(evidence: &ImportEvidence) -> Option<ImportRejection> {
    if matches!(evidence.freshness, ImportEvidenceFreshness::Stale) {
        return Some(ImportRejection::StaleEvidence);
    }
    if !evidence.relationship_verified
        || matches!(evidence.provider, ImportProviderEvidence::Unverified)
    {
        return Some(ImportRejection::UnverifiedEvidence);
    }
    if !evidence.format_supported {
        return Some(ImportRejection::UnsupportedFormat);
    }
    if matches!(evidence.provider, ImportProviderEvidence::Unsupported) {
        return Some(ImportRejection::UnsupportedProvider);
    }
    match evidence.ownership {
        ImportOwnership::Unmanaged => None,
        ImportOwnership::Adopted => Some(ImportRejection::AlreadyAdopted),
        ImportOwnership::Unknown => Some(ImportRejection::UnknownOwnership),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decide_import_suggestion_spec(stable_identity, evidence),
))]
pub(crate) fn decide_import_suggestion<I>(
    stable_identity: I,
    evidence: ImportEvidence,
) -> ImportDecision<I> {
    if let Some(rejection) = identity_rejection(evidence.identity) {
        return ImportDecision::Rejected(rejection);
    }
    match admission_rejection(&evidence) {
        Some(rejection) => ImportDecision::Rejected(rejection),
        None => ImportDecision::Suggested(stable_identity),
    }
}

#[cfg(all(test, not(inventory_verus)))]
mod tests {
    use super::*;

    fn decide(evidence: ImportEvidence) -> ImportDecision<u64> {
        decide_import_suggestion(7, evidence)
    }

    #[test]
    fn unverified_identity_precedes_stale_evidence() {
        assert_eq!(
            decide(ImportEvidence {
                identity: ImportIdentityEvidence::Unverified,
                freshness: ImportEvidenceFreshness::Stale,
                relationship_verified: false,
                provider: ImportProviderEvidence::Unverified,
                format_supported: false,
                ownership: ImportOwnership::Unknown,
            }),
            ImportDecision::Rejected(ImportRejection::UnverifiedEvidence)
        );
    }

    #[test]
    fn stale_evidence_precedes_all_later_adverse_conditions() {
        assert_eq!(
            decide(ImportEvidence {
                identity: ImportIdentityEvidence::UniqueExact,
                freshness: ImportEvidenceFreshness::Stale,
                relationship_verified: false,
                provider: ImportProviderEvidence::Unsupported,
                format_supported: false,
                ownership: ImportOwnership::Adopted,
            }),
            ImportDecision::Rejected(ImportRejection::StaleEvidence)
        );
    }

    #[test]
    fn unverified_relationship_precedes_format_provider_and_ownership() {
        assert_eq!(
            decide(ImportEvidence {
                identity: ImportIdentityEvidence::UniqueExact,
                freshness: ImportEvidenceFreshness::Current,
                relationship_verified: false,
                provider: ImportProviderEvidence::Unsupported,
                format_supported: false,
                ownership: ImportOwnership::Adopted,
            }),
            ImportDecision::Rejected(ImportRejection::UnverifiedEvidence)
        );
    }

    #[test]
    fn unsupported_format_precedes_provider_and_ownership() {
        assert_eq!(
            decide(ImportEvidence {
                identity: ImportIdentityEvidence::UniqueExact,
                freshness: ImportEvidenceFreshness::Current,
                relationship_verified: true,
                provider: ImportProviderEvidence::Unsupported,
                format_supported: false,
                ownership: ImportOwnership::Adopted,
            }),
            ImportDecision::Rejected(ImportRejection::UnsupportedFormat)
        );
    }

    #[test]
    fn unsupported_provider_precedes_ownership() {
        assert_eq!(
            decide(ImportEvidence {
                identity: ImportIdentityEvidence::UniqueExact,
                freshness: ImportEvidenceFreshness::Current,
                relationship_verified: true,
                provider: ImportProviderEvidence::Unsupported,
                format_supported: true,
                ownership: ImportOwnership::Adopted,
            }),
            ImportDecision::Rejected(ImportRejection::UnsupportedProvider)
        );
    }
}
