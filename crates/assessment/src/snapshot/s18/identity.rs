#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct IdentityKey<'a> {
    pub(super) account: &'a str,
    pub(super) region: &'a str,
    pub(super) kind: &'a str,
    pub(super) name: &'a str,
    pub(super) qualifier: Option<&'a str>,
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn same_identity_spec(left: IdentityKey, right: IdentityKey) -> bool {
        left.account@ == right.account@
            && left.region@ == right.region@
            && left.kind@ == right.kind@
            && left.name@ == right.name@
            && match (left.qualifier, right.qualifier) {
                (Some(left), Some(right)) => left@ == right@,
                (None, None) => true,
                _ => false,
            }
    }

    pub(super) open spec fn matching_count_spec(
        target: IdentityKey,
        candidate: IdentityKey,
        count: usize,
    ) -> Option<usize> {
        if same_identity_spec(target, candidate) {
            if count < usize::MAX { Some((count + 1) as usize) } else { None }
        } else {
            Some(count)
        }
    }

    pub(super) open spec fn candidate_identity_from_parts_spec<'a>(
        account: &'a str,
        region: &'a str,
        kind: &'a str,
        id: &'a str,
        lambda_identity: Option<(&'a str, Option<&'a str>)>,
    ) -> IdentityKey<'a> {
        match lambda_identity {
            Some((name, qualifier))
                if (kind@ == "AWS::Lambda::Function"@ || kind@ == "aws:lambda:function"@)
                    && region@ != "global"@ => IdentityKey {
                        account,
                        region,
                        kind,
                        name,
                        qualifier,
                    },
            _ => IdentityKey {
                account,
                region,
                kind,
                name: id,
                qualifier: None,
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == same_identity_spec(*left, *right),
))]
pub(super) fn same_identity(left: &IdentityKey<'_>, right: &IdentityKey<'_>) -> bool {
    left.account == right.account
        && left.region == right.region
        && left.kind == right.kind
        && left.name == right.name
        && match (left.qualifier, right.qualifier) {
            (Some(present_left), Some(present_right)) => present_left == present_right,
            (None, None) => true,
            _ => false,
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == matching_count_spec(*target, *candidate, count),
))]
pub(super) fn matching_count(
    target: &IdentityKey<'_>,
    candidate: &IdentityKey<'_>,
    count: usize,
) -> Option<usize> {
    if same_identity(target, candidate) {
        count.checked_add(1)
    } else {
        Some(count)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.account@ == account@
        && result.region@ == region@
        && result.kind@ == kind@
        && match *lambda_identity {
            Some((name, qualifier))
                if (kind@ == "AWS::Lambda::Function"@ || kind@ == "aws:lambda:function"@)
                    && region@ != "global"@ =>
                        result.name@ == name@
                            && match (result.qualifier, qualifier) {
                                (Some(actual), Some(expected)) => actual@ == expected@,
                                (None, None) => true,
                                _ => false,
                            },
            _ => result.name@ == id@ && result.qualifier.is_none(),
        },
))]
pub(super) fn candidate_identity_from_parts<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
    lambda_identity: &Option<(&'a str, Option<&'a str>)>,
) -> IdentityKey<'a> {
    match *lambda_identity {
        Some((name, qualifier))
            if (kind == "AWS::Lambda::Function" || kind == "aws:lambda:function")
                && region != "global" =>
        {
            IdentityKey {
                account,
                region,
                kind,
                name,
                qualifier,
            }
        }
        _ => IdentityKey {
            account,
            region,
            kind,
            name: id,
            qualifier: None,
        },
    }
}
