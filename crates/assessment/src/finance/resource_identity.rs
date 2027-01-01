mod composition;
mod decision;
#[cfg(kani)]
mod proofs;

use super::cur_line::CurLine;
use composition::{
    ArnScope, BorrowedKey, Boundaries, ParsedFields, ScopeFacts, Typed, compose_key, inspect_arn,
};
#[cfg(inventory_verus)]
use composition::{boundaries_ready, exact_fields, projects_exactly, publication_matches};
use decision::{CanonicalService, ElbGeneration, KeyFields, scoped_elb_generation};
#[cfg(inventory_verus)]
use decision::{blank_identifier, has_identifier};
use inventory_core::inventory::{AccountId, InventoryError, Region, ResourceId, ServiceId};
#[cfg(inventory_verus)]
use vstd::prelude::*;

pub use decision::UnmatchedReason;

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_RESOURCE_ID_BYTES: usize = 4096;
#[cfg_attr(inventory_verus, verus_verify)]
const MAX_REGION_BYTES: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CurResourceKey(decision::KeyFields<AccountId, Region, ServiceId, ResourceId>);

impl CurResourceKey {
    #[must_use]
    pub fn account(&self) -> &AccountId {
        &self.0.account
    }

    #[must_use]
    pub fn region(&self) -> &Region {
        &self.0.region
    }

    #[must_use]
    pub fn service(&self) -> &ServiceId {
        &self.0.service
    }

    #[must_use]
    pub fn resource_id(&self) -> &ResourceId {
        &self.0.resource_id
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CurResourceIdentity {
    Matched(CurResourceKey),
    Unmatched(UnmatchedReason),
}

pub(crate) fn canonical_cur_service_aliases(service: &str) -> Option<&'static [&'static str]> {
    decision::canonical_service(service).map(decision::CanonicalService::cur_aliases)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[must_use]
pub fn normalize_cur_resource_identity(
    account: &str,
    region: &str,
    service: &str,
    resource_id: Option<&str>,
) -> CurResourceIdentity {
    match normalize_typed_key(account, region, service, resource_id) {
        Ok(key) => CurResourceIdentity::Matched(CurResourceKey(key)),
        Err(reason) => CurResourceIdentity::Unmatched(reason),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn normalize_typed_key<'a>(
    account: &'a str,
    region: &'a str,
    service: &str,
    resource_id: Option<&'a str>,
) -> Typed<AccountId, Region, ServiceId, ResourceId> {
    let boundaries = Boundaries {
        generation: generation_boundary,
        scope: scope_facts,
        resource_valid: resource_id_is_valid,
        parse: parse_key_fields,
        project: project_key,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(boundaries_ready);
        assert forall|id: &'a str| #[trigger] boundaries.generation.requires((account, region, id)) by {}
        assert forall|fields: &BorrowedKey<'a>, explicit: Option<CanonicalService>|
            #[trigger] boundaries.scope.requires((fields, explicit)) by {}
        assert forall|id: &'a str| #[trigger] boundaries.resource_valid.requires((id,)) by {}
        assert forall|fields: &BorrowedKey<'a>|
            #[trigger] boundaries.parse.requires((fields,)) by {}
        assert forall|key: &KeyFields<AccountId, Region, ServiceId, ResourceId>|
            #[trigger] boundaries.project.requires((key,)) by {}
        assert(boundaries_ready(&boundaries));
    }
    normalize_key(account, region, service, resource_id, &boundaries)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        forall|id: &'a str| #[trigger] boundaries.generation.requires((account, region, id)),
        boundaries_ready(boundaries),
    ensures
        resource_id.is_none() ==> result == Err(UnmatchedReason::MissingResourceId),
        resource_id.is_some() && blank_identifier(resource_id.unwrap(), MAX_RESOURCE_ID_BYTES)
            ==> result == Err(UnmatchedReason::BlankResourceId),
        resource_id.is_some() && resource_id.unwrap().len() > MAX_RESOURCE_ID_BYTES
            ==> result == Err(UnmatchedReason::ResourceIdTooLong),
        result.is_ok() ==> resource_id.is_some()
            && has_identifier(resource_id.unwrap(), MAX_RESOURCE_ID_BYTES)
            && region.len() <= MAX_REGION_BYTES
            && matches_published_fields(boundaries, account, region, service,
                resource_id.unwrap(), result->Ok_0),
        resource_id.is_some() && has_identifier(resource_id.unwrap(), MAX_RESOURCE_ID_BYTES)
            && region.len() <= MAX_REGION_BYTES && CanonicalService::explicit_service(service).is_some()
            ==> publication_matches(boundaries, &exact_fields(account, region,
                CanonicalService::explicit_service(service).unwrap(), resource_id.unwrap()),
                CanonicalService::explicit_service(service), result),
))]
fn normalize_key<'a, A, R, S, I, E, G, C, V, P, T>(
    account: &'a str,
    region: &'a str,
    service: &str,
    resource_id: Option<&'a str>,
    boundaries: &Boundaries<G, C, V, P, T>,
) -> Typed<A, R, S, I>
where
    G: Fn(&'a str, &'a str, &'a str) -> Option<ElbGeneration>,
    C: Fn(&BorrowedKey<'a>, Option<CanonicalService>) -> ScopeFacts<'a>,
    V: Fn(&'a str) -> bool,
    P: Fn(&BorrowedKey<'a>) -> Result<ParsedFields<A, R, S, I, E>, E>,
    T: Fn(&KeyFields<A, R, S, I>) -> BorrowedKey<'_>,
{
    let composed = compose_key(account, region, service, resource_id, boundaries);
    #[cfg(inventory_verus)]
    proof! {
        reveal(publication_matches);
        reveal(matches_published_fields);
    }
    composed
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn matches_published_fields<'a, A, R, S, I, G, C, V, P, T>(
        boundaries: &Boundaries<G, C, V, P, T>,
        account: &'a str,
        region: &'a str,
        service: &str,
        id: &'a str,
        key: KeyFields<A, R, S, I>,
    ) -> bool
    where
        G: Fn(&'a str, &'a str, &'a str) -> Option<ElbGeneration>,
        T: Fn(&KeyFields<A, R, S, I>) -> BorrowedKey<'_>,
    {
        match CanonicalService::explicit_service(service) {
            Some(tag) => projects_exactly(boundaries, &exact_fields(account, region, tag, id), key),
            None => CanonicalService::shared_elb_label(service)
                && exists|generation: Option<ElbGeneration>|
                    #[trigger] boundaries.generation.ensures((account, region, id), generation)
                    && match generation {
                        Some(ElbGeneration::Classic) => projects_exactly(boundaries, &exact_fields(
                            account, region, CanonicalService::ElasticLoadBalancing, id,
                        ), key),
                        Some(ElbGeneration::V2) => projects_exactly(boundaries, &exact_fields(
                            account, region, CanonicalService::ElasticLoadBalancingV2, id,
                        ), key),
                        None => false,
                    },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires ResourceId::is_valid.requires((id,)),
    ensures ResourceId::is_valid.ensures((id,), result),
))]
fn resource_id_is_valid(id: &str) -> bool {
    ResourceId::is_valid(id)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires scoped_elb_generation.requires((account, region, identifier)),
    ensures scoped_elb_generation.ensures((account, region, identifier), result),
))]
fn generation_boundary(account: &str, region: &str, identifier: &str) -> Option<ElbGeneration> {
    scoped_elb_generation(account, region, identifier)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        AccountId::is_valid.requires((fields.account,)),
        Region::is_valid.requires((fields.region,)),
        inspect_arn.requires((fields, explicit)),
    ensures
        AccountId::is_valid.ensures((fields.account,), result.account_valid),
        Region::is_valid.ensures((fields.region,), result.region_valid),
        if result.account_valid && result.region_valid {
            inspect_arn.ensures((fields, explicit), result.arn)
        } else { result.arn == ArnScope::Opaque },
))]
fn scope_facts<'a>(fields: &BorrowedKey<'a>, explicit: Option<CanonicalService>) -> ScopeFacts<'a> {
    gather_scope(
        fields,
        explicit,
        AccountId::is_valid,
        Region::is_valid,
        inspect_arn,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        validate_account.requires((fields.account,)),
        validate_region.requires((fields.region,)),
        inspect.requires((fields, explicit)),
    ensures
        validate_account.ensures((fields.account,), result.account_valid),
        validate_region.ensures((fields.region,), result.region_valid),
        if result.account_valid && result.region_valid {
            inspect.ensures((fields, explicit), result.arn)
        } else { result.arn == ArnScope::Opaque },
))]
fn gather_scope<'a, A, R, N>(
    fields: &BorrowedKey<'a>,
    explicit: Option<CanonicalService>,
    validate_account: A,
    validate_region: R,
    inspect: N,
) -> ScopeFacts<'a>
where
    A: Fn(&'a str) -> bool,
    R: Fn(&'a str) -> bool,
    N: Fn(&BorrowedKey<'a>, Option<CanonicalService>) -> ArnScope<'a>,
{
    let account_valid = validate_account(fields.account);
    let region_valid = validate_region(fields.region);
    let arn = if account_valid && region_valid {
        inspect(fields, explicit)
    } else {
        ArnScope::Opaque
    };
    ScopeFacts {
        account_valid,
        region_valid,
        arn,
    }
}

type ParsedResource = ParsedFields<AccountId, Region, ServiceId, ResourceId, InventoryError>;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        AccountId::parse.requires((fields.account,)),
        Region::parse.requires((fields.region,)),
        ServiceId::parse.requires((fields.service,)),
        ResourceId::parse.requires((fields.resource_id,)),
    ensures
        match result {
            Err(error) => ResourceId::parse.ensures((fields.resource_id,), Err(error)),
            Ok(parsed) => ResourceId::parse.ensures((fields.resource_id,), Ok(parsed.resource_id))
                && AccountId::parse.ensures((fields.account,), parsed.account)
                && Region::parse.ensures((fields.region,), parsed.region)
                && ServiceId::parse.ensures((fields.service,), parsed.service),
        },
))]
fn parse_key_fields(fields: &BorrowedKey<'_>) -> Result<ParsedResource, InventoryError> {
    parse_fields(
        fields,
        AccountId::parse,
        Region::parse,
        ServiceId::parse,
        ResourceId::parse,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        account.requires((fields.account,)), region.requires((fields.region,)),
        service.requires((fields.service,)), resource.requires((fields.resource_id,)),
    ensures
        match result {
            Err(error) => resource.ensures((fields.resource_id,), Err(error)),
            Ok(parsed) => resource.ensures((fields.resource_id,), Ok(parsed.resource_id))
                && account.ensures((fields.account,), parsed.account)
                && region.ensures((fields.region,), parsed.region)
                && service.ensures((fields.service,), parsed.service),
        },
))]
fn parse_fields<'a, A, R, S, I, E, PA, PR, PS, PI>(
    fields: &BorrowedKey<'a>,
    account: PA,
    region: PR,
    service: PS,
    resource: PI,
) -> Result<ParsedFields<A, R, S, I, E>, E>
where
    PA: Fn(&'a str) -> Result<A, E>,
    PR: Fn(&'a str) -> Result<R, E>,
    PS: Fn(&'a str) -> Result<S, E>,
    PI: Fn(&'a str) -> Result<I, E>,
{
    let resource_id = resource(fields.resource_id)?;
    Ok(KeyFields {
        account: account(fields.account),
        region: region(fields.region),
        service: service(fields.service),
        resource_id,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        AccountId::as_str.requires((&key.account,)),
        Region::as_str.requires((&key.region,)),
        ServiceId::as_str.requires((&key.service,)),
        ResourceId::as_str.requires((&key.resource_id,)),
    ensures
        AccountId::as_str.ensures((&key.account,), result.account)
            && Region::as_str.ensures((&key.region,), result.region)
            && ServiceId::as_str.ensures((&key.service,), result.service)
            && ResourceId::as_str.ensures((&key.resource_id,), result.resource_id),
))]
fn project_key(key: &KeyFields<AccountId, Region, ServiceId, ResourceId>) -> BorrowedKey<'_> {
    project_fields(
        key,
        AccountId::as_str,
        Region::as_str,
        ServiceId::as_str,
        ResourceId::as_str,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        account.requires((&key.account,)), region.requires((&key.region,)),
        service.requires((&key.service,)), resource.requires((&key.resource_id,)),
    ensures
        account.ensures((&key.account,), result.account),
        region.ensures((&key.region,), result.region),
        service.ensures((&key.service,), result.service),
        resource.ensures((&key.resource_id,), result.resource_id),
))]
fn project_fields<'a, A, R, S, I, PA, PR, PS, PI>(
    key: &'a KeyFields<A, R, S, I>,
    account: PA,
    region: PR,
    service: PS,
    resource: PI,
) -> BorrowedKey<'a>
where
    PA: Fn(&'a A) -> &'a str,
    PR: Fn(&'a R) -> &'a str,
    PS: Fn(&'a S) -> &'a str,
    PI: Fn(&'a I) -> &'a str,
{
    KeyFields {
        account: account(&key.account),
        region: region(&key.region),
        service: service(&key.service),
        resource_id: resource(&key.resource_id),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    line.usage_account().is_none()
        ==> result == CurResourceIdentity::Unmatched(UnmatchedReason::MissingAccount),
))]
#[must_use]
pub fn normalize_cur_line(line: &CurLine<'_>) -> CurResourceIdentity {
    let Some(account) = line.usage_account() else {
        return CurResourceIdentity::Unmatched(UnmatchedReason::MissingAccount);
    };
    normalize_cur_resource_identity(account, line.region(), line.service(), line.resource_id())
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(128)]
fn production_parsers_preserve_and_replay_explicit_and_scoped_fields() {
    let family = kani::any::<u8>() % 3;
    let (account, region, label, canonical, id) = match family {
        0 => (
            "123456789012",
            "global",
            "AmazonRoute53",
            "route-53",
            "/hostedzone/ZAbC",
        ),
        1 => (
            "210987654321",
            "us-west-2",
            "AWSELB",
            "elastic-load-balancing",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:loadbalancer/Example",
        ),
        _ => (
            "123456789012",
            "us-gov-west-1",
            "AWSELB",
            "elastic-load-balancing-v2",
            "arn:aws-us-gov:elasticloadbalancing:us-gov-west-1:123456789012:loadbalancer/net/Example/50dc6c495c0c9188",
        ),
    };
    let first = normalize_cur_resource_identity(account, region, label, Some(id));
    assert!(matches!(
        &first,
        CurResourceIdentity::Matched(key)
            if key.account().as_str() == account && key.region().as_str() == region
                && key.service().as_str() == canonical && key.resource_id().as_str() == id
    ));
    assert_eq!(
        normalize_cur_resource_identity(account, region, label, Some("\u{2003}")),
        CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId),
    );
    assert_eq!(
        normalize_cur_resource_identity(account, region, label, Some(id)),
        first
    );
    assert_eq!(
        normalize_cur_resource_identity(account, region, canonical, Some(id)),
        first
    );
    kani::cover!(family == 0, "explicit alias and global region");
    kani::cover!(family == 1, "shared Classic ELB label");
    kani::cover!(family == 2, "shared ELBv2 label");
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(128)]
fn scoped_listener_rule_requires_native_scope_and_keeps_exact_typed_key() {
    const REGION_START: usize = "arn:aws:elasticloadbalancing:".len();
    const REGION_DIGIT: usize = "us-west-".len();
    const ACCOUNT_START: usize = "arn:aws:elasticloadbalancing:us-west-0:".len();
    const ACCOUNT_DIGIT: usize = "12345678901".len();

    let mut account = *b"123456789010";
    let mut region = *b"us-west-0";
    let mut arn = *b"arn:aws:elasticloadbalancing:us-west-0:123456789010:listener-rule/net/Example/50dc6c495c0c9188/2aa3c4d5e6f78901/default";
    account[ACCOUNT_DIGIT] = b'0' + kani::any::<u8>() % 10;
    region[REGION_DIGIT] = b'0' + kani::any::<u8>() % 10;
    arn[ACCOUNT_START + ACCOUNT_DIGIT] = b'0' + kani::any::<u8>() % 10;
    arn[REGION_START + REGION_DIGIT] = b'0' + kani::any::<u8>() % 10;
    let wrong_partition = kani::any::<bool>();
    if wrong_partition {
        arn[4] = b'x';
    }
    let suffix_start = arn.len() - b"default".len();
    let suffix = kani::any::<u8>() % 3;
    match suffix {
        0 => (),
        1 => arn[suffix_start] = b'D',
        _ => arn[suffix_start.saturating_sub(1)] = b'a',
    }
    let account_matches = account[ACCOUNT_DIGIT] == arn[ACCOUNT_START + ACCOUNT_DIGIT];
    let region_matches = region[REGION_DIGIT] == arn[REGION_START + REGION_DIGIT];
    let family = kani::any::<u8>() % 3;
    let label = match family {
        0 => "AWSELB",
        1 => "elastic-load-balancing-v2",
        _ => "elastic-load-balancing",
    };
    let account = core::str::from_utf8(&account).unwrap();
    let region = core::str::from_utf8(&region).unwrap();
    let id = core::str::from_utf8(&arn).unwrap();
    let identity = normalize_cur_resource_identity(account, region, label, Some(id));
    let scope_matches = account_matches && region_matches && !wrong_partition;
    let valid_suffix = suffix == 0;
    if scope_matches && family != 2 && valid_suffix {
        assert!(matches!(
            identity,
            CurResourceIdentity::Matched(key)
                if key.account().as_str() == account && key.region().as_str() == region
                    && key.service().as_str() == "elastic-load-balancing-v2"
                    && key.resource_id().as_str() == id
        ));
    } else {
        assert_eq!(
            identity,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
        );
    }
    kani::cover!(
        scope_matches && family == 0 && valid_suffix,
        "shared label accepts scoped ELBv2"
    );
    kani::cover!(
        scope_matches && family == 1 && valid_suffix,
        "explicit ELBv2 accepts scoped ELBv2"
    );
    kani::cover!(
        scope_matches && family == 2 && valid_suffix,
        "explicit Classic rejects scoped ELBv2"
    );
    kani::cover!(
        family != 2 && valid_suffix && !account_matches && region_matches && !wrong_partition,
        "account mismatch"
    );
    kani::cover!(
        family != 2 && valid_suffix && account_matches && !region_matches && !wrong_partition,
        "region mismatch"
    );
    kani::cover!(
        family != 2 && valid_suffix && account_matches && region_matches && wrong_partition,
        "partition mismatch"
    );
    kani::cover!(
        scope_matches && family != 2 && suffix == 1,
        "capitalized default is rejected"
    );
    kani::cover!(
        scope_matches && family != 2 && suffix == 2,
        "missing rule separator is rejected"
    );
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(128)]
fn production_rds_scope_rejects_conflicts_and_replays_all_typed_fields() {
    const ACCOUNT: &str = "123456789012";
    const REGION: &str = "us-east-1";
    const ARN: &str = "arn:aws:rds:us-east-1:123456789012:db:ProdDB";
    let scope = kani::any::<u8>() % 9;
    let (account, region, label, id) = match scope {
        1 => (ACCOUNT, REGION, "AmazonES", ARN),
        2 => ("123456789013", REGION, "AmazonRDS", ARN),
        3 => (ACCOUNT, "us-east-2", "AmazonRDS", ARN),
        4 => (
            ACCOUNT,
            REGION,
            "AmazonRDS",
            "arn:aws-cn:rds:us-east-1:123456789012:db:ProdDB",
        ),
        5 => (
            ACCOUNT,
            REGION,
            "AmazonRDS",
            "arn:aws:rds:us-east-1::db:ProdDB",
        ),
        6 => (
            ACCOUNT,
            REGION,
            "AmazonRDS",
            "arn:aws:rds::123456789012:db:ProdDB",
        ),
        7 => (
            ACCOUNT,
            REGION,
            "AmazonRDS",
            "arn::rds:us-east-1:123456789012:db:ProdDB",
        ),
        8 => (
            ACCOUNT,
            REGION,
            "AmazonRDS",
            "arn:aws::us-east-1:123456789012:db:ProdDB",
        ),
        _ => (ACCOUNT, REGION, "AmazonRDS", ARN),
    };
    let actual = normalize_cur_resource_identity(account, region, label, Some(id));
    if scope == 0 {
        assert!(matches!(
            &actual,
            CurResourceIdentity::Matched(key)
                if key.account().as_str() == ACCOUNT && key.region().as_str() == REGION
                    && key.service().as_str() == "rds" && key.resource_id().as_str() == ARN
        ));
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, REGION, label, Some("\u{2003}")),
            CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId),
        );
        assert_eq!(
            normalize_cur_resource_identity(account, region, label, Some(id)),
            actual,
        );
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, REGION, "rds", Some(ARN)),
            actual,
        );
    } else {
        assert_eq!(
            actual,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
        );
    }
    kani::cover!(scope == 0, "RDS ARN matches and replays after blank");
    kani::cover!(scope == 1, "wrong service");
    kani::cover!(scope == 2, "wrong account");
    kani::cover!(scope == 3, "wrong region");
    kani::cover!(scope == 4, "wrong partition");
    kani::cover!(scope == 5, "missing account");
    kani::cover!(scope == 6, "missing region");
    kani::cover!(scope == 7, "missing partition");
    kani::cover!(scope == 8, "missing service");
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(128)]
fn qualified_rds_identifiers_reject_empty_components_and_replay() {
    const ACCOUNT: &str = "123456789012";
    const REGION: &str = "us-east-1";
    const LABEL: &str = "AmazonRDS";
    let family = kani::any::<u8>() % 4;
    let (id, invalid) = match family {
        0 => (
            "arn:aws:rds:us-east-1:123456789012:og:default:oracle-ee-19",
            "arn:aws:rds:us-east-1:123456789012:og:default::oracle-ee-19",
        ),
        1 => (
            "arn:aws:rds:us-east-1:123456789012:snapshot:rds:Orders",
            "arn:aws:rds:us-east-1:123456789012:snapshot:rds:",
        ),
        2 => (
            "arn:aws:rds:us-east-1:123456789012:snapshot:awsbackup:job-Orders",
            "arn:aws:rds:us-east-1:123456789012:snapshot:awsbackup::job-Orders",
        ),
        _ => (
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb-Example",
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:",
        ),
    };
    let first = normalize_cur_resource_identity(ACCOUNT, REGION, LABEL, Some(id));
    assert!(matches!(
        &first,
        CurResourceIdentity::Matched(key)
            if key.account().as_str() == ACCOUNT && key.region().as_str() == REGION
                && key.service().as_str() == "rds" && key.resource_id().as_str() == id
    ));
    assert_eq!(
        normalize_cur_resource_identity(ACCOUNT, REGION, LABEL, Some(invalid)),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );
    assert_eq!(
        normalize_cur_resource_identity(ACCOUNT, REGION, LABEL, Some(id)),
        first,
    );
    kani::cover!(family == 0, "default option group and empty component");
    kani::cover!(family == 1, "RDS snapshot and empty component");
    kani::cover!(family == 2, "AWS Backup snapshot and empty component");
    kani::cover!(family == 3, "tenant snapshot and empty component");
}

#[cfg(test)]
mod tests {
    use super::{
        CurResourceIdentity, UnmatchedReason, normalize_cur_line, normalize_cur_resource_identity,
    };
    use crate::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};

    const ACCOUNT: &str = "123456789012";
    const REGION: &str = "us-west-2";
    const TRUST_STORE: &str =
        "arn:aws:elasticloadbalancing:us-west-2:123456789012:truststore/Example/50dc6c495c0c9188";

    fn assert_key(service: &str, id: &str, expected: &str, region: &str) {
        let identity = normalize_cur_resource_identity(ACCOUNT, region, service, Some(id));
        assert!(matches!(
            identity,
            CurResourceIdentity::Matched(key)
                if key.account().as_str() == ACCOUNT
                    && key.region().as_str() == region
                    && key.service().as_str() == expected
                    && key.resource_id().as_str() == id
        ));
    }

    #[test]
    fn exact_cur_aliases_use_catalog_scopes_without_rewriting_id_or_region() {
        assert_key("EC2", "i-1", "ec2", REGION);
        assert_key(
            "Amazon CloudFront",
            "E1ABCD23EFGHIJ",
            "cloudfront",
            "global",
        );
        assert_key("AmazonCloudFront", "E1ABCD23EFGHIJ", "cloudfront", "global");
        assert_key("Amazon Route 53", "/hostedzone/Z123", "route-53", "global");
        assert_key("AmazonRoute53", "Z123", "route-53", REGION);
        assert_key("route53", "Z123", "route-53", "global");
        assert_key("route-53", "/hostedzone/Z123", "route-53", "global");
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, "", "AmazonRoute53", Some("Z123")),
            CurResourceIdentity::Unmatched(UnmatchedReason::MissingRegion),
        );
    }

    #[test]
    fn shared_elb_labels_require_a_scoped_arn_with_generation_evidence() {
        let classic = "arn:aws:elasticloadbalancing:us-west-2:123456789012:loadbalancer/Example";
        let v2 = "arn:aws:elasticloadbalancing:us-west-2:123456789012:\
                  loadbalancer/app/Example/50dc6c495c0c9188";
        assert_key(
            "Elastic Load Balancing",
            classic,
            "elastic-load-balancing",
            REGION,
        );
        assert_key("AWSELB", v2, "elastic-load-balancing-v2", REGION);
        assert_key(
            "elastic-load-balancing",
            classic,
            "elastic-load-balancing",
            REGION,
        );
        assert_key(
            "elastic-load-balancing",
            "Example",
            "elastic-load-balancing",
            REGION,
        );
        assert_key(
            "elastic-load-balancing-v2",
            v2,
            "elastic-load-balancing-v2",
            REGION,
        );
        for (service, id) in [
            ("elastic-load-balancing", v2),
            ("elastic-load-balancing-v2", classic),
            (
                "elastic-load-balancing-v2",
                "arn:aws:elasticloadbalancing:us-west-2:210987654321:\
                 loadbalancer/app/Example/50dc6c495c0c9188",
            ),
            (
                "elastic-load-balancing-v2",
                "arn:aws:elasticloadbalancing:us-east-1:123456789012:\
                 loadbalancer/app/Example/50dc6c495c0c9188",
            ),
        ] {
            assert_eq!(
                normalize_cur_resource_identity(ACCOUNT, REGION, service, Some(id)),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            );
        }
        assert_key(
            "elasticloadbalancing",
            "arn:aws:elasticloadbalancing:us-west-2:123456789012:targetgroup/Example/73e2d6bc24d8a067",
            "elastic-load-balancing-v2",
            REGION,
        );
        assert_key(
            "Amazon Elastic Load Balancing",
            "arn:aws-us-gov:elasticloadbalancing:us-gov-west-1:123456789012:\
             loadbalancer/net/Example/50dc6c495c0c9188",
            "elastic-load-balancing-v2",
            "us-gov-west-1",
        );
        for id in [
            "Example",
            "loadbalancer/app/Example/50dc6c495c0c9188",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:loadbalancer/Example",
            "arn:aws-cn:elasticloadbalancing:us-west-2:123456789012:loadbalancer/Example",
            "arn:aws:elasticloadbalancing:us-west-2:123456789012:loadbalancer/app/Example",
            "arn:aws:elasticloadbalancing:us-west-2:123456789012:loadbalancer/app/Example/1",
        ] {
            assert_eq!(
                normalize_cur_resource_identity(ACCOUNT, REGION, "AWSELB", Some(id)),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            );
        }
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, "us-east-1", "AWSELB", Some(v2)),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
        );
    }

    #[test]
    fn missing_usage_account_never_falls_back_to_the_payer_for_resource_identity() {
        let row = Cur2ExportRow {
            usage_account: None,
            ..priced_cur2_row()
        };
        let line = adapt_cur2_row(&row).expect("omitted usage account remains a valid CUR row");
        assert_eq!(line.normalized().usage_account(), None);
        assert_eq!(line.amount().scaled_units(), 12_500_000_000);
        assert_eq!(
            normalize_cur_line(line.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::MissingAccount),
        );
    }

    fn priced_cur2_row() -> Cur2ExportRow<'static> {
        Cur2ExportRow {
            row_number: 1,
            line_item_type: Some("Usage"),
            reservation_arn: None,
            bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
            payer_account: Some("210987654321"),
            usage_account: Some(ACCOUNT),
            region: Some(REGION),
            service: Some("AWSELB"),
            usage: Some("LoadBalancerUsage"),
            usage_start: Some("2026-01-05T12:30:00Z"),
            usage_end: Some("2026-01-05T13:30:00Z"),
            usage_amount: Some("1"),
            amount: Some("1.25"),
            currency: Some("USD"),
            resource_id: Some(TRUST_STORE),
            bedrock_model: None,
        }
    }

    #[test]
    fn priced_cur2_trust_store_uses_the_usage_scope_and_replays_after_rejection() {
        let row = priced_cur2_row();
        let first = adapt_cur2_row(&row).expect("priced trust store");
        let first_identity = normalize_cur_line(first.normalized());
        assert_eq!(first.amount().scaled_units(), 12_500_000_000);
        assert!(matches!(
            &first_identity,
            CurResourceIdentity::Matched(key)
                if key.account().as_str() == ACCOUNT
                    && key.region().as_str() == REGION
                    && key.service().as_str() == "elastic-load-balancing-v2"
                    && key.resource_id().as_str() == TRUST_STORE
        ));
        let wrong_scope = adapt_cur2_row(&Cur2ExportRow {
            usage_account: row.payer_account,
            ..row
        })
        .expect("priced trust store with a mismatched usage account");
        assert_eq!(wrong_scope.amount(), first.amount());
        assert_eq!(
            normalize_cur_line(wrong_scope.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
        );
        let replay = adapt_cur2_row(&row).expect("priced trust store replay");
        assert_eq!(replay.amount(), first.amount());
        assert_eq!(normalize_cur_line(replay.normalized()), first_identity);
    }

    #[test]
    fn priced_cur2_rds_arn_rejects_wrong_scope_without_changing_price_or_replay() {
        const ARN: &str = "arn:aws:rds:us-east-1:123456789012:db:ProdDB";
        let row = Cur2ExportRow {
            region: Some("us-east-1"),
            service: Some("AmazonRDS"),
            usage: Some("InstanceUsage"),
            resource_id: Some(ARN),
            ..priced_cur2_row()
        };
        let first = adapt_cur2_row(&row).expect("priced RDS usage");
        let matched = normalize_cur_line(first.normalized());
        assert!(matches!(
            &matched,
            CurResourceIdentity::Matched(key)
                if key.account().as_str() == ACCOUNT && key.region().as_str() == "us-east-1"
                    && key.service().as_str() == "rds" && key.resource_id().as_str() == ARN
        ));
        assert_eq!(first.amount().scaled_units(), 12_500_000_000);
        for rejected in [
            Cur2ExportRow {
                service: Some("AmazonES"),
                ..row
            },
            Cur2ExportRow {
                usage_account: row.payer_account,
                ..row
            },
            Cur2ExportRow {
                region: Some("us-east-2"),
                ..row
            },
            Cur2ExportRow {
                resource_id: Some("arn:aws-cn:rds:us-east-1:123456789012:db:ProdDB"),
                ..row
            },
        ] {
            let priced = adapt_cur2_row(&rejected).expect("scope conflict still prices");
            assert_eq!(priced.amount(), first.amount());
            assert_eq!(
                normalize_cur_line(priced.normalized()),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            );
        }
        let blank = adapt_cur2_row(&Cur2ExportRow {
            resource_id: Some(" \u{2003}"),
            ..row
        })
        .expect("blank RDS identifier still prices");
        assert_eq!(blank.amount(), first.amount());
        assert_eq!(
            normalize_cur_line(blank.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId),
        );
        let replay = adapt_cur2_row(&row).expect("priced RDS replay");
        assert_eq!(replay.amount(), first.amount());
        assert_eq!(normalize_cur_line(replay.normalized()), matched);
    }

    #[test]
    fn recognized_arns_allow_native_omissions_and_opaque_ids_keep_their_spelling() {
        for (service, id, canonical, region) in [
            ("AmazonRDS", "db:ProdDB", "rds", REGION),
            (
                "AmazonRDS",
                "arn:vendor:custom:elsewhere:someone:ProdDB",
                "rds",
                REGION,
            ),
            (
                "AmazonS3",
                "arn:aws:s3:::CostData/CurReport.csv",
                "s3",
                REGION,
            ),
            (
                "AmazonS3",
                "arn:aws:s3::123456789012:accesspoint/Example.mrap",
                "s3",
                REGION,
            ),
            (
                "AmazonS3",
                "arn:aws:s3::123456789012:accesspoint:mfzwi23gnjvgw.mrap",
                "s3",
                REGION,
            ),
            (
                "AmazonS3",
                "arn:aws:s3:us-west-2:123456789012:accesspoint/Example",
                "s3",
                REGION,
            ),
            (
                "AmazonEC2",
                "arn:aws:ec2:us-west-2::snapshot/snap-Example",
                "ec2",
                REGION,
            ),
            (
                "AmazonRoute53",
                "arn:aws:route53:::hostedzone/ZAbC",
                "route-53",
                "global",
            ),
            (
                "AmazonCloudFront",
                "arn:aws:cloudfront::123456789012:distribution/EAbC",
                "cloudfront",
                "global",
            ),
            (
                "AmazonES",
                "arn:aws-cn:es:cn-north-1:123456789012:domain/Orders",
                "opensearch",
                "cn-north-1",
            ),
            (
                "Amazon CloudWatch",
                "arn:aws:cloudwatch::123456789012:dashboard/Usage",
                "cloudwatch",
                "global",
            ),
            (
                "Amazon DynamoDB",
                "arn:aws:dynamodb::123456789012:global-table/Orders",
                "dynamodb",
                REGION,
            ),
        ] {
            assert_key(service, id, canonical, region);
        }
        for (service, id, region) in [
            ("AmazonS3", "arn:aws-cn:s3:::CostData/CurReport.csv", REGION),
            (
                "AmazonS3",
                "arn:aws:s3:us-west-2::accesspoint/Example",
                REGION,
            ),
            (
                "AmazonS3",
                "arn:aws:s3::123456789012:accesspoint/Example",
                REGION,
            ),
            (
                "AmazonS3",
                "arn:aws:s3::123456789012:accesspoint:Example",
                REGION,
            ),
            (
                "AmazonS3",
                "arn:aws:s3::123456789012:accesspoint:.mrap",
                REGION,
            ),
            (
                "AmazonEC2",
                "arn:aws:ec2:us-west-2::instance/i-Example",
                REGION,
            ),
            (
                "AmazonCloudFront",
                "arn:aws:cloudfront::210987654321:distribution/EAbC",
                "global",
            ),
            (
                "AmazonCloudFront",
                "arn:aws:cloudfront:::distribution/EAbC",
                "global",
            ),
            (
                "Amazon CloudWatch",
                "arn:aws:cloudwatch::123456789012:alarm:Usage",
                REGION,
            ),
            (
                "Amazon DynamoDB",
                "arn:aws:dynamodb::123456789012:table/Orders",
                REGION,
            ),
            (
                "AmazonRDS",
                "arn:aws:elasticloadbalancing:us-west-2:123456789012:loadbalancer/Example",
                REGION,
            ),
            ("AmazonRoute53", "arn::route53:::hostedzone/ZAbC", "global"),
            (
                "AmazonRoute53",
                "arn:aws:route53:::hostedzone/ZAbC",
                "cn-north-1",
            ),
        ] {
            assert_eq!(
                normalize_cur_resource_identity(ACCOUNT, region, service, Some(id)),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
                "{service} {id} {region}",
            );
        }
    }

    #[test]
    fn elb_trust_store_requires_exact_path_scope_and_generation() {
        assert_key(
            "elastic-load-balancing-v2",
            TRUST_STORE,
            "elastic-load-balancing-v2",
            REGION,
        );
        for (region, service, resource) in [
            (REGION, "elastic-load-balancing", TRUST_STORE),
            ("us-east-1", "AWSELB", TRUST_STORE),
            (
                REGION,
                "AWSELB",
                "arn:aws-cn:elasticloadbalancing:us-west-2:123456789012:\
                 truststore/Example/50dc6c495c0c9188",
            ),
            (
                REGION,
                "AWSELB",
                "arn:aws:elasticloadbalancing:us-west-2:123456789012:\
                 truststore/-Example/50dc6c495c0c9188",
            ),
            (
                REGION,
                "elastic-load-balancing-v2",
                "arn:aws:elasticloadbalancing:us-west-2:123456789012:\
                 truststore/Example/50dc6c495c0c918g",
            ),
            (
                REGION,
                "AWSELB",
                "arn:aws:elasticloadbalancing:us-west-2:123456789012:\
                 truststore/Example/50dc6c495c0c9188/extra",
            ),
        ] {
            assert_eq!(
                normalize_cur_resource_identity(ACCOUNT, region, service, Some(resource)),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
                "{region} {service} {resource}",
            );
        }
        assert_eq!(
            normalize_cur_resource_identity(
                ACCOUNT,
                REGION,
                "elastic-load-balancing-v2",
                Some("arn:invalid\0"),
            ),
            CurResourceIdentity::Unmatched(UnmatchedReason::InvalidResourceId),
        );
    }

    #[test]
    fn unicode_whitespace_is_rejected_without_rewriting_nearby_identifiers() {
        let whitespace = "\u{b}\u{85}\u{a0}\u{1680}\u{2000}\u{200a}\
                          \u{2028}\u{2029}\u{202f}\u{205f}\u{3000}";
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, REGION, "EC2", Some(whitespace)),
            CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId),
        );
        assert_key("EC2", "\u{2003}\u{200b}", "ec2", REGION);
    }

    #[test]
    fn invalid_borrowed_fields_are_rejected_with_exact_reasons() {
        let id = "A".repeat(super::MAX_RESOURCE_ID_BYTES);
        for (account, region, reason) in [
            ("", REGION, UnmatchedReason::MissingAccount),
            ("12345678901x", REGION, UnmatchedReason::InvalidAccount),
            (ACCOUNT, "", UnmatchedReason::MissingRegion),
            (ACCOUNT, "bad_region", UnmatchedReason::InvalidRegion),
        ] {
            assert_eq!(
                normalize_cur_resource_identity(account, region, "EC2", Some(&id)),
                CurResourceIdentity::Unmatched(reason),
            );
        }
        assert_eq!(
            normalize_cur_resource_identity("", "bad_region", "EC2", Some("i-\0")),
            CurResourceIdentity::Unmatched(UnmatchedReason::InvalidResourceId),
        );
        assert_eq!(
            normalize_cur_resource_identity("", &"x".repeat(65), "EC2", Some("i-\0")),
            CurResourceIdentity::Unmatched(UnmatchedReason::InvalidRegion),
        );
    }
}
