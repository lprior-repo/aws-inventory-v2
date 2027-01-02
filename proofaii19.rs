#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/iac/import_suggestions/decision.rs"]
mod import_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use import_decision::{
    ImportDecision,
    ImportEvidence,
    ImportEvidenceFreshness,
    ImportIdentityEvidence,
    ImportOwnership,
    ImportProviderEvidence,
    ImportRejection,
    decide_import_suggestion,
};

fn unique_exact_supported_identity_returns_stable_identity(stable_identity: u64) -> (result:
    ImportDecision<u64>)
    ensures
        result == ImportDecision::Suggested(stable_identity),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported: true,
            provider: ImportProviderEvidence::Supported,
            identity: ImportIdentityEvidence::UniqueExact,
            freshness: ImportEvidenceFreshness::Current,
            relationship_verified: true,
            ownership: ImportOwnership::Unmanaged,
        },
    )
}

fn ambiguous_identity_is_always_rejected(
    stable_identity: u64,
    format_supported: bool,
    provider: ImportProviderEvidence,
    freshness: ImportEvidenceFreshness,
    relationship_verified: bool,
    ownership: ImportOwnership,
) -> (result: ImportDecision<u64>)
    ensures
        result == ImportDecision::Rejected(ImportRejection::AmbiguousIdentity),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported,
            provider,
            identity: ImportIdentityEvidence::Ambiguous,
            freshness,
            relationship_verified,
            ownership,
        },
    )
}

fn unsupported_identity_is_always_rejected(
    stable_identity: u64,
    format_supported: bool,
    provider: ImportProviderEvidence,
    freshness: ImportEvidenceFreshness,
    relationship_verified: bool,
    ownership: ImportOwnership,
) -> (result: ImportDecision<u64>)
    ensures
        result == ImportDecision::Rejected(ImportRejection::UnsupportedIdentity),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported,
            provider,
            identity: ImportIdentityEvidence::Unsupported,
            freshness,
            relationship_verified,
            ownership,
        },
    )
}

fn unverified_identity_is_always_rejected(
    stable_identity: u64,
    format_supported: bool,
    provider: ImportProviderEvidence,
    freshness: ImportEvidenceFreshness,
    relationship_verified: bool,
    ownership: ImportOwnership,
) -> (result: ImportDecision<u64>)
    ensures
        result == ImportDecision::Rejected(ImportRejection::UnverifiedEvidence),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported,
            provider,
            identity: ImportIdentityEvidence::Unverified,
            freshness,
            relationship_verified,
            ownership,
        },
    )
}

fn missing_identity_is_always_rejected(
    stable_identity: u64,
    format_supported: bool,
    provider: ImportProviderEvidence,
    freshness: ImportEvidenceFreshness,
    relationship_verified: bool,
    ownership: ImportOwnership,
) -> (result: ImportDecision<u64>)
    ensures
        result == ImportDecision::Rejected(ImportRejection::NoExactIdentity),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported,
            provider,
            identity: ImportIdentityEvidence::Missing,
            freshness,
            relationship_verified,
            ownership,
        },
    )
}

fn stale_evidence_is_rejected(
    stable_identity: u64,
    format_supported: bool,
    provider: ImportProviderEvidence,
    relationship_verified: bool,
    ownership: ImportOwnership,
) -> (result: ImportDecision<u64>)
    ensures
        result == ImportDecision::Rejected(ImportRejection::StaleEvidence),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported,
            provider,
            identity: ImportIdentityEvidence::UniqueExact,
            freshness: ImportEvidenceFreshness::Stale,
            relationship_verified,
            ownership,
        },
    )
}

fn unverified_relationship_is_rejected(
    stable_identity: u64,
    format_supported: bool,
    provider: ImportProviderEvidence,
    ownership: ImportOwnership,
) -> (result: ImportDecision<u64>)
    ensures
        result == ImportDecision::Rejected(ImportRejection::UnverifiedEvidence),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported,
            provider,
            identity: ImportIdentityEvidence::UniqueExact,
            freshness: ImportEvidenceFreshness::Current,
            relationship_verified: false,
            ownership,
        },
    )
}

fn unsupported_format_is_rejected(stable_identity: u64, ownership: ImportOwnership) -> (result:
    ImportDecision<u64>)
    ensures
        result == ImportDecision::Rejected(ImportRejection::UnsupportedFormat),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported: false,
            provider: ImportProviderEvidence::Supported,
            identity: ImportIdentityEvidence::UniqueExact,
            freshness: ImportEvidenceFreshness::Current,
            relationship_verified: true,
            ownership,
        },
    )
}

fn unsupported_provider_is_rejected(
    stable_identity: u64,
    format_supported: bool,
    ownership: ImportOwnership,
) -> (result: ImportDecision<u64>)
    requires
        format_supported,
    ensures
        result == ImportDecision::Rejected(ImportRejection::UnsupportedProvider),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported,
            provider: ImportProviderEvidence::Unsupported,
            identity: ImportIdentityEvidence::UniqueExact,
            freshness: ImportEvidenceFreshness::Current,
            relationship_verified: true,
            ownership,
        },
    )
}

fn adopted_resource_is_rejected(stable_identity: u64) -> (result: ImportDecision<u64>)
    ensures
        result == ImportDecision::Rejected(ImportRejection::AlreadyAdopted),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported: true,
            provider: ImportProviderEvidence::Supported,
            identity: ImportIdentityEvidence::UniqueExact,
            freshness: ImportEvidenceFreshness::Current,
            relationship_verified: true,
            ownership: ImportOwnership::Adopted,
        },
    )
}

fn unknown_ownership_is_rejected(stable_identity: u64) -> (result: ImportDecision<u64>)
    ensures
        result == ImportDecision::Rejected(ImportRejection::UnknownOwnership),
{
    decide_import_suggestion(
        stable_identity,
        ImportEvidence {
            format_supported: true,
            provider: ImportProviderEvidence::Supported,
            identity: ImportIdentityEvidence::UniqueExact,
            freshness: ImportEvidenceFreshness::Current,
            relationship_verified: true,
            ownership: ImportOwnership::Unknown,
        },
    )
}

}
