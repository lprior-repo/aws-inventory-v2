#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn exact_id_matches_spec(expected_id: &str, candidate_id: &str) -> bool {
        expected_id@ == candidate_id@
    }

    pub open spec fn aws_type_facts_match_spec(
        provider_service: &str,
        provider_name: &str,
        inventory_namespace: &str,
        inventory_service: &str,
        inventory_name: &str,
    ) -> bool {
        inventory_namespace@ == "aws"@ && provider_service@ == inventory_service@
            && provider_name@ == inventory_name@
    }

    pub open spec fn exact_scoped_identity_spec(
        expected_id: &str,
        candidate_id: &str,
        expected_account: &str,
        candidate_account: &str,
        expected_region: &str,
        candidate_region: &str,
    ) -> bool {
        expected_id@ == candidate_id@ && expected_account@ == candidate_account@
            && expected_region@ == candidate_region@
    }

    pub(super) open spec fn observe_identity_spec(prior: IdentityObservation) -> IdentityObservation {
        match prior {
            IdentityObservation::Unique | IdentityObservation::Ambiguous => {
                IdentityObservation::Ambiguous
            }
        }
    }

    pub open spec fn publish_verified_candidate_spec(
        has_exact_candidate: bool,
        has_verified_edge: bool,
    ) -> bool {
        has_exact_candidate && has_verified_edge
    }

    pub(super) open spec fn resolve_candidate_spec(
        id_in_scope: bool,
        exact_identity_matches: bool,
        kind_matches: bool,
        identity_ambiguous: bool,
        has_verified_edge: bool,
        inventory_partial: bool,
    ) -> CandidateDecision {
        if identity_ambiguous {
            CandidateDecision::AmbiguousInventoryIdentity
        } else if exact_identity_matches && kind_matches && has_verified_edge {
            CandidateDecision::Linked
        } else if exact_identity_matches && kind_matches {
            CandidateDecision::UnverifiedEvidence
        } else if inventory_partial {
            CandidateDecision::IncompleteInventory
        } else if id_in_scope {
            CandidateDecision::TypeMismatch
        } else {
            CandidateDecision::UnknownId
        }
    }
}

#[cfg(not(inventory_verus))]
pub(super) fn is_aws_resource(resource_type: &str) -> bool {
    !resource_type.starts_with("pulumi:providers:") && is_aws_custom_resource_type(resource_type)
}

#[cfg(not(inventory_verus))]
pub(super) fn is_aws_custom_resource_type(resource_type: &str) -> bool {
    let Some(rest) = resource_type.strip_prefix("aws:") else {
        return false;
    };
    let Some((service, qualified_name)) = rest.split_once('/') else {
        return false;
    };
    let Some((module, name)) = qualified_name.split_once(':') else {
        return false;
    };
    !service.is_empty() && !module.is_empty() && !name.is_empty() && !name.contains(':')
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == exact_id_matches_spec(expected_id, candidate_id),))]
pub(super) fn exact_id_matches(expected_id: &str, candidate_id: &str) -> bool {
    expected_id == candidate_id
}

#[cfg(not(inventory_verus))]
pub(super) fn aws_resource_type_matches_kind(resource_type: &str, inventory_kind: &str) -> bool {
    let Some((service, name)) = aws_resource_type_components(resource_type) else {
        return false;
    };
    let Some((namespace, kind)) = inventory_kind.split_once("::") else {
        return false;
    };
    let Some((kind_service, kind_name)) = kind.split_once("::") else {
        return false;
    };
    let inner_namespace = if namespace.eq_ignore_ascii_case("aws") {
        "aws"
    } else {
        namespace
    };
    let inner_kind_service = if kind_service.eq_ignore_ascii_case(service) {
        service
    } else {
        kind_service
    };
    let inner_kind_name = if kind_name.eq_ignore_ascii_case(name) {
        name
    } else {
        kind_name
    };
    aws_type_facts_match(
        service,
        name,
        inner_namespace,
        inner_kind_service,
        inner_kind_name,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == aws_type_facts_match_spec(
        provider_service, provider_name, inventory_namespace, inventory_service, inventory_name,
    ),
))]
pub(super) fn aws_type_facts_match(
    provider_service: &str,
    provider_name: &str,
    inventory_namespace: &str,
    inventory_service: &str,
    inventory_name: &str,
) -> bool {
    inventory_namespace == "aws"
        && provider_service == inventory_service
        && provider_name == inventory_name
}

#[cfg(not(inventory_verus))]
pub(super) fn aws_resource_type_components(resource_type: &str) -> Option<(&str, &str)> {
    let rest = resource_type.strip_prefix("aws:")?;
    let (service, qualified_name) = rest.split_once('/')?;
    let (module, name) = qualified_name.split_once(':')?;
    (!service.is_empty() && !module.is_empty() && !name.is_empty() && !name.contains(':'))
        .then_some((service, name))
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct ScopedIdentity<'a> {
    pub(super) expected_id: &'a str,
    pub(super) candidate_id: &'a str,
    pub(super) expected_account: &'a str,
    pub(super) candidate_account: &'a str,
    pub(super) expected_region: &'a str,
    pub(super) candidate_region: &'a str,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == exact_scoped_identity_spec(
        identity.expected_id, identity.candidate_id, identity.expected_account,
        identity.candidate_account, identity.expected_region, identity.candidate_region,
    ),
))]
pub(super) fn exact_scoped_identity(identity: &ScopedIdentity<'_>) -> bool {
    exact_id_matches(identity.expected_id, identity.candidate_id)
        && identity.expected_account == identity.candidate_account
        && identity.expected_region == identity.candidate_region
}

#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CandidateDecision {
    #[cfg_attr(flux, flux::variant(CandidateDecision[0]))]
    Linked,
    #[cfg_attr(flux, flux::variant(CandidateDecision[1]))]
    UnknownId,
    #[cfg_attr(flux, flux::variant(CandidateDecision[2]))]
    TypeMismatch,
    #[cfg_attr(flux, flux::variant(CandidateDecision[3]))]
    UnverifiedEvidence,
    #[cfg_attr(flux, flux::variant(CandidateDecision[4]))]
    IncompleteInventory,
    #[cfg_attr(flux, flux::variant(CandidateDecision[5]))]
    AmbiguousInventoryIdentity,
}

#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IdentityObservation {
    #[cfg_attr(flux, flux::variant(IdentityObservation[0]))]
    Unique,
    #[cfg_attr(flux, flux::variant(IdentityObservation[1]))]
    Ambiguous,
}

#[cfg_attr(flux, flux::sig(fn(
    IdentityObservation[@prior]
) -> IdentityObservation[1]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == observe_identity_spec(prior),
))]
pub(super) fn observe_identity(prior: IdentityObservation) -> IdentityObservation {
    match prior {
        IdentityObservation::Unique | IdentityObservation::Ambiguous => {
            IdentityObservation::Ambiguous
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(
    has_exact_candidate: bool,
    has_verified_edge: bool,
) -> bool[has_exact_candidate && has_verified_edge]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(publish => ensures
    publish == publish_verified_candidate_spec(has_exact_candidate, has_verified_edge),
))]
pub(super) fn publish_verified_candidate(
    has_exact_candidate: bool,
    has_verified_edge: bool,
) -> bool {
    has_exact_candidate && has_verified_edge
}

#[cfg_attr(
    flux,
    flux::refined_by(id_in_scope: bool, exact_identity_matches: bool, kind_matches: bool, identity_ambiguous: bool, has_verified_edge: bool, inventory_partial: bool)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub(super) struct CandidateFacts {
    #[cfg_attr(flux, flux::field(bool[id_in_scope]))]
    pub(super) id_in_scope: bool,
    #[cfg_attr(flux, flux::field(bool[exact_identity_matches]))]
    pub(super) exact_identity_matches: bool,
    #[cfg_attr(flux, flux::field(bool[kind_matches]))]
    pub(super) kind_matches: bool,
    #[cfg_attr(flux, flux::field(bool[identity_ambiguous]))]
    pub(super) identity_ambiguous: bool,
    #[cfg_attr(flux, flux::field(bool[has_verified_edge]))]
    pub(super) has_verified_edge: bool,
    #[cfg_attr(flux, flux::field(bool[inventory_partial]))]
    pub(super) inventory_partial: bool,
}

#[cfg_attr(flux, flux::sig(fn(
    facts: CandidateFacts[@id_in_scope, @exact_identity_matches, @kind_matches, @identity_ambiguous, @has_verified_edge, @inventory_partial]
) -> CandidateDecision[if identity_ambiguous {
    5
} else if exact_identity_matches && kind_matches && has_verified_edge {
    0
} else if exact_identity_matches && kind_matches {
    3
} else if inventory_partial {
    4
} else if id_in_scope {
    2
} else {
    1
}]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decision => ensures
    decision == resolve_candidate_spec(
        facts.id_in_scope, facts.exact_identity_matches, facts.kind_matches, facts.identity_ambiguous,
        facts.has_verified_edge, facts.inventory_partial,
    ),
))]
pub(super) fn resolve_candidate(facts: CandidateFacts) -> CandidateDecision {
    if facts.identity_ambiguous {
        CandidateDecision::AmbiguousInventoryIdentity
    } else {
        let has_exact_candidate = facts.exact_identity_matches && facts.kind_matches;
        if publish_verified_candidate(has_exact_candidate, facts.has_verified_edge) {
            CandidateDecision::Linked
        } else if has_exact_candidate {
            CandidateDecision::UnverifiedEvidence
        } else if facts.inventory_partial {
            CandidateDecision::IncompleteInventory
        } else if facts.id_in_scope {
            CandidateDecision::TypeMismatch
        } else {
            CandidateDecision::UnknownId
        }
    }
}

#[cfg(kani)]
mod proofs {
    use super::{aws_resource_type_matches_kind, exact_id_matches, is_aws_resource};

    #[kani::proof]
    #[kani::unwind(8)]
    fn exact_identity_requires_exact_physical_id() {
        let left: u8 = kani::any();
        let right: u8 = kani::any();
        let left_id = [b'a', left];
        let right_id = [b'a', right];
        assert_eq!(exact_id_matches("bucket-1", "bucket-1"), true);
        assert_eq!(exact_id_matches("bucket-1", "bucket-10"), false);
        assert_eq!(left == right, left_id == right_id);
        kani::cover!(left == right);
        kani::cover!(left != right);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn typed_provider_name_must_match_inventory_kind() {
        assert!(is_aws_resource("aws:s3/bucket:Bucket"));
        assert!(aws_resource_type_matches_kind(
            "aws:s3/bucket:Bucket",
            "aws::s3::Bucket"
        ));
        assert!(!aws_resource_type_matches_kind(
            "aws:s3/bucket:Bucket",
            "aws::ec2::Instance"
        ));
        assert!(!is_aws_resource("Group"));
        kani::cover!(aws_resource_type_matches_kind(
            "aws:s3/bucket:Bucket",
            "aws::s3::Bucket"
        ));
        kani::cover!(!is_aws_resource("Group"));
    }
}

#[cfg(all(test, not(inventory_verus)))]
mod tests {
    use super::aws_resource_type_matches_kind;

    #[test]
    fn provider_type_matches_cloudformation_kind_case_insensitively() {
        assert!(aws_resource_type_matches_kind(
            "aws:s3/bucket:Bucket",
            "AWS::S3::Bucket"
        ));
        assert!(aws_resource_type_matches_kind(
            "aws:ec2/instance:Instance",
            "AWS::EC2::Instance"
        ));
        assert!(aws_resource_type_matches_kind(
            "aws:s3/bucket:Bucket",
            "aws::s3::Bucket"
        ));
        assert!(!aws_resource_type_matches_kind(
            "aws:s3/bucket:Bucket",
            "AWS::EC2::Instance"
        ));
        assert!(!aws_resource_type_matches_kind(
            "aws:s3/bucket:Bucket",
            "Azure::S3::Bucket"
        ));
    }
}
