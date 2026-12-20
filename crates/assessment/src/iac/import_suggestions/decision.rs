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
    pub(crate) open spec fn decide_import_suggestion_spec<I>(
        stable_identity: I,
        format_supported: bool,
        provider: ImportProviderEvidence,
        identity: ImportIdentityEvidence,
        freshness: ImportEvidenceFreshness,
        relationship_verified: bool,
        ownership: ImportOwnership,
    ) -> ImportDecision<I> {
        if identity == ImportIdentityEvidence::Ambiguous {
            ImportDecision::Rejected(ImportRejection::AmbiguousIdentity)
        } else if identity == ImportIdentityEvidence::Unsupported {
            ImportDecision::Rejected(ImportRejection::UnsupportedIdentity)
        } else if identity == ImportIdentityEvidence::Unverified {
            ImportDecision::Rejected(ImportRejection::UnverifiedEvidence)
        } else if identity == ImportIdentityEvidence::Missing {
            ImportDecision::Rejected(ImportRejection::NoExactIdentity)
        } else if freshness == ImportEvidenceFreshness::Stale {
            ImportDecision::Rejected(ImportRejection::StaleEvidence)
        } else if !relationship_verified || provider == ImportProviderEvidence::Unverified {
            ImportDecision::Rejected(ImportRejection::UnverifiedEvidence)
        } else if !format_supported {
            ImportDecision::Rejected(ImportRejection::UnsupportedFormat)
        } else if provider == ImportProviderEvidence::Unsupported {
            ImportDecision::Rejected(ImportRejection::UnsupportedProvider)
        } else if ownership == ImportOwnership::Adopted {
            ImportDecision::Rejected(ImportRejection::AlreadyAdopted)
        } else if ownership == ImportOwnership::Unknown {
            ImportDecision::Rejected(ImportRejection::UnknownOwnership)
        } else {
            ImportDecision::Suggested(stable_identity)
        }
    }
}

/// Decide whether verified evidence admits an inert import suggestion.
///
/// The stable identity is returned unchanged only on the accepted path. The
/// public boundary validates its text and target before publishing owned data.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result == decide_import_suggestion_spec(
            stable_identity,
            format_supported,
            provider,
            identity,
            freshness,
            relationship_verified,
            ownership,
        ),
    )
)]
pub(crate) fn decide_import_suggestion<I>(
    stable_identity: I,
    format_supported: bool,
    provider: ImportProviderEvidence,
    identity: ImportIdentityEvidence,
    freshness: ImportEvidenceFreshness,
    relationship_verified: bool,
    ownership: ImportOwnership,
) -> ImportDecision<I> {
    if matches!(identity, ImportIdentityEvidence::Ambiguous) {
        ImportDecision::Rejected(ImportRejection::AmbiguousIdentity)
    } else if matches!(identity, ImportIdentityEvidence::Unsupported) {
        ImportDecision::Rejected(ImportRejection::UnsupportedIdentity)
    } else if matches!(identity, ImportIdentityEvidence::Unverified) {
        ImportDecision::Rejected(ImportRejection::UnverifiedEvidence)
    } else if matches!(identity, ImportIdentityEvidence::Missing) {
        ImportDecision::Rejected(ImportRejection::NoExactIdentity)
    } else if matches!(freshness, ImportEvidenceFreshness::Stale) {
        ImportDecision::Rejected(ImportRejection::StaleEvidence)
    } else if !relationship_verified || matches!(provider, ImportProviderEvidence::Unverified) {
        ImportDecision::Rejected(ImportRejection::UnverifiedEvidence)
    } else if !format_supported {
        ImportDecision::Rejected(ImportRejection::UnsupportedFormat)
    } else if matches!(provider, ImportProviderEvidence::Unsupported) {
        ImportDecision::Rejected(ImportRejection::UnsupportedProvider)
    } else if matches!(ownership, ImportOwnership::Adopted) {
        ImportDecision::Rejected(ImportRejection::AlreadyAdopted)
    } else if matches!(ownership, ImportOwnership::Unknown) {
        ImportDecision::Rejected(ImportRejection::UnknownOwnership)
    } else {
        ImportDecision::Suggested(stable_identity)
    }
}

#[cfg(all(test, not(inventory_verus)))]
mod tests {
    use super::*;

    fn decide(
        identity: ImportIdentityEvidence,
        freshness: ImportEvidenceFreshness,
        relationship_verified: bool,
        provider: ImportProviderEvidence,
        format_supported: bool,
        ownership: ImportOwnership,
    ) -> ImportDecision<u64> {
        decide_import_suggestion(
            7,
            format_supported,
            provider,
            identity,
            freshness,
            relationship_verified,
            ownership,
        )
    }

    #[test]
    fn unverified_identity_precedes_stale_evidence() {
        assert_eq!(
            decide(
                ImportIdentityEvidence::Unverified,
                ImportEvidenceFreshness::Stale,
                false,
                ImportProviderEvidence::Unverified,
                false,
                ImportOwnership::Unknown,
            ),
            ImportDecision::Rejected(ImportRejection::UnverifiedEvidence)
        );
    }

    #[test]
    fn stale_evidence_precedes_all_later_adverse_conditions() {
        assert_eq!(
            decide(
                ImportIdentityEvidence::UniqueExact,
                ImportEvidenceFreshness::Stale,
                false,
                ImportProviderEvidence::Unsupported,
                false,
                ImportOwnership::Adopted,
            ),
            ImportDecision::Rejected(ImportRejection::StaleEvidence)
        );
    }

    #[test]
    fn unverified_relationship_precedes_format_provider_and_ownership() {
        assert_eq!(
            decide(
                ImportIdentityEvidence::UniqueExact,
                ImportEvidenceFreshness::Current,
                false,
                ImportProviderEvidence::Unsupported,
                false,
                ImportOwnership::Adopted,
            ),
            ImportDecision::Rejected(ImportRejection::UnverifiedEvidence)
        );
    }

    #[test]
    fn unsupported_format_precedes_provider_and_ownership() {
        assert_eq!(
            decide(
                ImportIdentityEvidence::UniqueExact,
                ImportEvidenceFreshness::Current,
                true,
                ImportProviderEvidence::Unsupported,
                false,
                ImportOwnership::Adopted,
            ),
            ImportDecision::Rejected(ImportRejection::UnsupportedFormat)
        );
    }

    #[test]
    fn unsupported_provider_precedes_ownership() {
        assert_eq!(
            decide(
                ImportIdentityEvidence::UniqueExact,
                ImportEvidenceFreshness::Current,
                true,
                ImportProviderEvidence::Unsupported,
                true,
                ImportOwnership::Adopted,
            ),
            ImportDecision::Rejected(ImportRejection::UnsupportedProvider)
        );
    }
}
