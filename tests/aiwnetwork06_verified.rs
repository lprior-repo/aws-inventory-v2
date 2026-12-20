use inventory_assessment::evidence::e05::VerifiedTotal;
use inventory_assessment::evidence::edge::{
    EdgeIndex, NativeAuthorityEvidence, NeighborhoodAssessment, NeighborhoodDecision,
    NeighborhoodIdentity, ReferenceState, ScopeEvidence, ScopeState,
};
use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{
    ItemPricingError, ItemRateError, ItemRateQuery, RateCandidate,
};
use inventory_assessment::waste::wnetwork06::{
    Decision, LOOKBACK_MS, NoMatchReason, PolicyId, THRESHOLD_QUANTITY_SCALED, UnpricedReason,
    UnknownReason, VerifiedNetworkError, VerifiedNetworkObservation, VerifiedNetworkPrice,
    VerifiedRoute53Dependency, assess_verified,
};
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
};
use inventory_assessment::snapshot::s06::{AuthoritySnapshot, RecordOutcome};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation, ScopeOutcome};
use inventory_core::record::{Exclusions, FieldId, RecordBuilder, ValueRef};
use inventory_fleet_core::Partition;
use inventory_core::inventory::Region;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::error::Error;

#[path = "../crates/assessment/test_support/census.rs"]
mod census;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const SKU: &str = "AIWNETWORK06-SKU";
const RATE: &str = "AIWNETWORK06-HRS";
const END: i64 = 1_700_000_000_000;

struct Fixture {
    observation: Observation,
    price: VerifiedNetworkPrice,
    endpoint: Endpoint<'static>,
}

fn fixture(kind: &'static str, id: &'static str) -> Result<Fixture, Box<dyn Error>> {
    fixture_with_unit(kind, id, "Hrs", "2025-01-01T00:00:00Z", "2026-01-01T00:00:00Z")
}

fn fixture_with_unit(
    kind: &'static str,
    id: &'static str,
    unit: &str,
    effective_date: &str,
    at: &str,
) -> Result<Fixture, Box<dyn Error>> {
    let endpoint = Endpoint::new(ACCOUNT, REGION, kind, id)?;
    let mut record = RecordBuilder::new(4096, 32, 8)?;
    record.begin_map(None)?;
    record.scalar(
        Some(inventory_core::record::KeyRef::Field(FieldId::new(9_006)?)),
        ValueRef::Int(i64::try_from(THRESHOLD_QUANTITY_SCALED)?),
    )?;
    record.end()?;
    let observation = Observation::new(
        endpoint.resource_key()?,
        record.finish()?,
        &Exclusions::none(),
        None,
    )?;
    let rate = json!({
        "rateCode": RATE,
        "description": "verified Route53 hours",
        "unit": unit,
        "beginRange": "0",
        "endRange": "Inf",
        "appliesTo": [],
        "pricePerUnit": {"USD": "1"}
    });
    let bytes = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-01-01T00:00:00Z",
        "products": {(SKU): {"sku": SKU, "attributes": {
            "regionCode": REGION, "servicecode": "AmazonRoute53"
        }}},
        "terms": {"OnDemand": {(SKU): {(format!("{SKU}.HRS")): {
            "sku": SKU,
            "offerTermCode": "HRS",
            "effectiveDate": effective_date,
            "termAttributes": {"purchaseOption": "Standard"},
            "priceDimensions": {(RATE): rate}
        }}}}
    }))?;
    let region = Region::parse(REGION)?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), &bytes)?;
    let candidates = [RateCandidate { sku: SKU, dimension_code: RATE }];
    let dimensions = [("regionCode", REGION), ("servicecode", "AmazonRoute53")];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: "AmazonRoute53",
        dimensions: &dimensions,
        candidates: &candidates,
        term_attributes: &[("purchaseOption", "Standard")],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: PriceInstant::parse(at)?,
        tier: 0,
    };
    let quantity = UsageQuantity::new(
        Unit::Hours,
        DecimalScaled::from_scaled(i128::from(THRESHOLD_QUANTITY_SCALED)),
    )?;
    let price = VerifiedNetworkPrice::price(
        observation.subject(), &index, query, quantity, Unit::Hours,
    )?;
    Ok(Fixture { observation, price, endpoint })
}

fn evidence_frame(
    kind: SectionKind,
    count: u32,
    offset: usize,
    bytes: &[u8],
) -> Result<SectionFrame, Box<dyn Error>> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset: u64::try_from(offset)?,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn native_dependency<'a>(
    fixture: &'a Fixture,
    forward: &[&ReferenceOutcome<'_>],
    decision: NeighborhoodDecision,
    scope_state: ScopeState,
    reference_state: ReferenceState,
    expected_scope_count: Option<usize>,
    outcomes: Option<&[ScopeOutcome]>,
    missing_scope: bool,
) -> Result<VerifiedRoute53Dependency<'a>, Box<dyn Error>> {
    native_dependency_bound(
        fixture,
        fixture,
        forward,
        decision,
        scope_state,
        reference_state,
        expected_scope_count,
        outcomes,
        missing_scope,
    )
}

fn route53_key(kind: &str) -> Vec<u8> {
    let (service, operation) = match kind {
        "AWS::Route53Resolver::ResolverEndpoint" => {
            ("route53resolver", "ListResolverEndpoints")
        }
        "AWS::Route53::HostedZone" => ("route-53", "ListHostedZones"),
        _ => panic!("unsupported Route53 test kind"),
    };
    let mut key = Vec::new();
    for part in [ACCOUNT, REGION, service, operation] {
        key.extend_from_slice(&u32::try_from(part.len()).unwrap().to_be_bytes());
        key.extend_from_slice(part.as_bytes());
    }
    key.push(0);
    key
}

fn route53_authority<'a>(key: &'a [u8]) -> AuthoritySnapshot<'a> {
    let mut authority: AuthoritySnapshot<'a> = census::complete(1, 1);
    authority.scopes[0].key = key;
    authority
}

fn native_dependency_bound<'a>(
    census_fixture: &Fixture,
    fixture: &'a Fixture,
    forward: &[&ReferenceOutcome<'_>],
    decision: NeighborhoodDecision,
    scope_state: ScopeState,
    reference_state: ReferenceState,
    expected_scope_count: Option<usize>,
    outcomes: Option<&[ScopeOutcome]>,
    missing_scope: bool,
) -> Result<VerifiedRoute53Dependency<'a>, Box<dyn Error>> {
    let entries = [EndpointEvidence::new(&census_fixture.observation, &[])];
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        &entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let key = route53_key(census_fixture.endpoint.kind());
    let authority = route53_authority(&key);
    let authority_bytes = authority.encode()?;
    let mut file = vec![0; 256];
    let records_offset = file.len();
    file.extend_from_slice(&records);
    let records_frame = evidence_frame(
        SectionKind::Records,
        1,
        records_offset,
        &records,
    )?;
    let authority_offset = file.len();
    file.extend_from_slice(&authority_bytes);
    let authority_frame = evidence_frame(
        SectionKind::Authority,
        1,
        authority_offset,
        &authority_bytes,
    )?;
    let directory = SectionDirectory::build(
        (1_u8 << (SectionKind::Records as u8)) | (1_u8 << (SectionKind::Authority as u8)),
        vec![records_frame, authority_frame],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("snapshot header exceeds its reserved prefix")?
        .copy_from_slice(&header);
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let owned_forward = forward
        .iter()
        .map(|outcome| (*outcome).clone())
        .collect::<Vec<_>>();
    let scopes = match expected_scope_count {
        Some(expected) => vec![
            ScopeEvidence::for_target(
                fixture.endpoint,
                expected,
                outcomes.unwrap_or(&[]),
            )?
            .with_native_authority(&native, 0)?,
        ],
        None => Vec::new(),
    };
    let index = EdgeIndex::build_with_scope_evidence(&owned_forward, &scopes)?;
    let mut assessment = index.assess(fixture.endpoint);
    // Keep the trusted binding and references, but allow these tests to alter the public
    // decision fields. The adapter must detect every such alteration.
    assessment.decision = decision;
    assessment.scope_state = scope_state;
    assessment.reference_state = reference_state;
    assessment.missing_scope = missing_scope;
    Ok(VerifiedRoute53Dependency::from_assessment(
        fixture.observation.subject(),
        &assessment,
    )?)
}

fn assess(
    fixture: &Fixture,
    policy: PolicyId,
    decision: NeighborhoodDecision,
    scope_state: ScopeState,
    expected_scope_count: Option<usize>,
    outcomes: &[ScopeOutcome],
) -> Result<inventory_assessment::waste::wnetwork06::VerifiedNetworkSavings, Box<dyn Error>> {
    let target = Reference::new(
        ACCOUNT,
        REGION,
        fixture.endpoint.kind(),
        RelationTargetMode::CanonicalId,
        &[],
        "target",
        &[fixture.endpoint.kind()],
    )?;
    let active = ReferenceOutcome::unresolved(
        fixture.endpoint,
        "links",
        EdgeSource::Model,
        target,
        &["opaque-a", "opaque-b"],
    )?;
    let forward = [&active];
    let dependency = native_dependency(
        fixture,
        if decision == NeighborhoodDecision::ReferenceClaimsObserved {
            &forward
        } else {
            &[]
        },
        decision,
        scope_state,
        if decision == NeighborhoodDecision::ReferenceClaimsObserved {
            ReferenceState::Unresolved
        } else if scope_state == ScopeState::Complete {
            ReferenceState::Complete
        } else {
            ReferenceState::UnverifiedClaim
        },
        expected_scope_count,
        expected_scope_count.map(|_| outcomes),
        expected_scope_count.is_none(),
    )?;
    let input = VerifiedNetworkObservation::from_record(
        policy,
        &fixture.observation,
        dependency,
        Some(&fixture.price),
        END - i64::try_from(LOOKBACK_MS)?,
        END,
        "verified-edge",
    )?;
    Ok(assess_verified(&input)?)
}

#[test]
fn real_consumer_rejects_adverse_then_recovers_for_each_id() -> Result<(), Box<dyn Error>> {
    for (policy, kind, id) in [
        (
            PolicyId::UnreferencedResolverEndpoint,
            "AWS::Route53Resolver::ResolverEndpoint",
            "rslvr-endpoint-0123",
        ),
        (
            PolicyId::UnusedPrivateHostedZone,
            "AWS::Route53::HostedZone",
            "Z0123456789ABCDEFGHIJ",
        ),
    ] {
        let fixture = fixture(kind, id)?;
        assert!(fixture.price.evidence_source().starts_with("AwsPriceList:"));
        assert!(fixture.price.evidence_source().contains("service=AmazonRoute53"));
        assert!(fixture.price.evidence_source().contains("unit=Hrs"));
        assert!(fixture.price.evidence_source().contains("region=us-east-1"));

        let active = assess(
            &fixture,
            policy,
            NeighborhoodDecision::ReferenceClaimsObserved,
            ScopeState::Incomplete,
            Some(1),
            &[ScopeOutcome::Complete],
        )?;
        assert_eq!(active.assessment.decision, Decision::Unknown);
        assert_eq!(
            active.assessment.unknown_reason,
            Some(UnknownReason::MissingDependencyScope)
        );
        assert_eq!(active.assessment.no_match_reason, None);
        assert!(active.savings.amounts().is_empty());
        assert_eq!(active.savings.checked_total()?, None);

        let missing = assess(
            &fixture,
            policy,
            NeighborhoodDecision::Indeterminate,
            ScopeState::Missing,
            None,
            &[],
        )?;
        assert_eq!(missing.assessment.decision, Decision::Unknown);
        assert_eq!(
            missing.assessment.unknown_reason,
            Some(UnknownReason::MissingDependencyScope)
        );
        assert!(missing.savings.amounts().is_empty());
        assert_eq!(missing.savings.checked_total()?, None);

        for outcomes in [&[][..], &[ScopeOutcome::Complete, ScopeOutcome::Complete][..]] {
            assert!(assess(
                &fixture,
                policy,
                NeighborhoodDecision::Isolated,
                ScopeState::Complete,
                Some(1),
                outcomes,
            )
            .is_err());
        }

        let recovered = assess(
            &fixture,
            policy,
            NeighborhoodDecision::Isolated,
            ScopeState::Complete,
            Some(0),
            &[],
        )?;
        assert_eq!(recovered.assessment.decision, Decision::Match);
        assert_eq!(recovered.savings.checked_total()?, Some(fixture.price.amount()));
        assert_eq!(recovered.savings.amounts().len(), 1);
        assert_eq!(
            recovered.savings.amounts()[0].verified,
            VerifiedTotal::Complete(fixture.price.amount())
        );
        assert_eq!(
            recovered.savings.amounts()[0].source_evidence.first().map(String::as_str),
            Some(fixture.price.evidence_source())
        );
    }
    Ok(())
}

#[test]
fn hourly_aliases_respect_effective_cutover_and_unit_scope() -> Result<(), Box<dyn Error>> {
    for unit in ["Hrs", "Hours", "hours"] {
        assert!(fixture_with_unit(
            "AWS::Route53Resolver::ResolverEndpoint",
            "rslvr-endpoint-0123",
            unit,
            "2026-01-01T00:00:00Z",
            "2025-12-31T23:59:59Z",
        )
        .is_err());

        let hourly = fixture_with_unit(
            "AWS::Route53Resolver::ResolverEndpoint",
            "rslvr-endpoint-0123",
            unit,
            "2026-01-01T00:00:00Z",
            "2026-01-01T00:00:00Z",
        )?;
        assert!(hourly.price.evidence_source().contains(&format!("unit={unit}")));
        assert!(hourly.price.evidence_source().contains("service=AmazonRoute53"));
        assert!(hourly.price.evidence_source().contains("region=us-east-1"));
        let recovered = assess_verified(&VerifiedNetworkObservation::from_record(
            PolicyId::UnreferencedResolverEndpoint,
            &hourly.observation,
            native_dependency(
                &hourly,
                &[],
                NeighborhoodDecision::Isolated,
                ScopeState::Complete,
                ReferenceState::Complete,
                Some(0),
                Some(&[]),
                false,
            )?,
            Some(&hourly.price),
            END - i64::try_from(LOOKBACK_MS)?,
            END,
            "verified-edge",
        )?)?;
        assert_eq!(recovered.assessment.decision, Decision::Match);
        assert_eq!(recovered.assessment.priced, Some(hourly.price.amount()));
        assert_eq!(recovered.savings.checked_total()?, Some(hourly.price.amount()));
        assert!(hourly.price.evidence_source().contains("service=AmazonRoute53"));
        assert!(hourly.price.evidence_source().contains("region=us-east-1"));
    }

    assert!(fixture_with_unit(
        "AWS::Route53Resolver::ResolverEndpoint",
        "rslvr-endpoint-0123",
        "fortnights",
        "2025-01-01T00:00:00Z",
        "2026-01-01T00:00:00Z",
    )
    .is_err_and(|error| matches!(
        error.downcast_ref::<VerifiedNetworkError>(),
        Some(VerifiedNetworkError::Pricing(ItemPricingError::Selection(ItemRateError::UnitMismatch)))
    )));
    Ok(())
}

#[test]
fn missing_price_stays_unpriced_then_recovers_through_real_consumer() -> Result<(), Box<dyn Error>> {
    let fixture = fixture(
        "AWS::Route53Resolver::ResolverEndpoint",
        "rslvr-endpoint-0123",
    )?;
    let dependency = native_dependency(
        &fixture,
        &[],
        NeighborhoodDecision::Isolated,
        ScopeState::Complete,
        ReferenceState::Complete,
        Some(0),
        Some(&[]),
        false,
    )?;
    let start = END - i64::try_from(LOOKBACK_MS)?;
    let unpriced = VerifiedNetworkObservation::from_record(
        PolicyId::UnreferencedResolverEndpoint,
        &fixture.observation,
        dependency,
        None,
        start,
        END,
        "verified-edge",
    )?;
    let missing = assess_verified(&unpriced)?;
    assert_eq!(missing.assessment.decision, Decision::Match);
    assert_eq!(missing.assessment.unpriced_reason, Some(UnpricedReason::MissingPrice));
    assert!(missing.assessment.priced.is_none());
    assert!(missing.savings.amounts().is_empty());
    assert_eq!(missing.savings.checked_total()?, None);

    let recovered = VerifiedNetworkObservation::from_record(
        PolicyId::UnreferencedResolverEndpoint,
        &fixture.observation,
        dependency,
        Some(&fixture.price),
        start,
        END,
        "verified-edge",
    )?;
    let priced = assess_verified(&recovered)?;
    assert_eq!(priced.assessment.decision, Decision::Match);
    assert_eq!(priced.assessment.unpriced_reason, None);
    assert_eq!(priced.savings.checked_total()?, Some(fixture.price.amount()));
    assert_eq!(priced.savings.amounts().len(), 1);
    Ok(())
}

#[test]
fn forged_scope_and_missing_scope_flags_are_rejected() -> Result<(), Box<dyn Error>> {
    let fixture = fixture(
        "AWS::Route53Resolver::ResolverEndpoint",
        "rslvr-endpoint-1234",
    )?;
    let key = route53_key(fixture.endpoint.kind());
    let authority = route53_authority(&key);
    let forged_scope = authority.scopes.first().ok_or("missing forged scope")?;
    let forged = NeighborhoodAssessment {
        identity: NeighborhoodIdentity::from_endpoint(fixture.endpoint),
        forward: &[],
        reverse: &[],
        reference_state: ReferenceState::Complete,
        scope_state: ScopeState::Complete,
        expected_scope_count: Some(0),
        scope_outcomes: Some(&[]),
        scope_source: None,
        authority_scope: Some(forged_scope),
        authority_binding: None,
        decision: NeighborhoodDecision::Isolated,
        ambiguous_claims: 0,
        missing_scope: false,
    };
    assert!(
        VerifiedRoute53Dependency::from_assessment(fixture.observation.subject(), &forged).is_err()
    );

    assert!(
        native_dependency(
            &fixture,
            &[],
            NeighborhoodDecision::Isolated,
            ScopeState::Complete,
            ReferenceState::Complete,
            Some(0),
            Some(&[]),
            true,
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn nonmember_authority_binding_cannot_publish() -> Result<(), Box<dyn Error>> {
    let member = fixture(
        "AWS::Route53Resolver::ResolverEndpoint",
        "rslvr-endpoint-0123",
    )?;
    let nonmember = fixture(
        "AWS::Route53Resolver::ResolverEndpoint",
        "rslvr-endpoint-4567",
    )?;
    assert!(
        native_dependency_bound(
            &member,
            &nonmember,
            &[],
            NeighborhoodDecision::Isolated,
            ScopeState::Complete,
            ReferenceState::Complete,
            Some(0),
            Some(&[]),
            false,
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn real_consumer_rejects_cross_identity_price_and_bad_quantity() -> Result<(), Box<dyn Error>> {
    let first = fixture(
        "AWS::Route53Resolver::ResolverEndpoint",
        "rslvr-endpoint-0123",
    )?;
    let second = fixture(
        "AWS::Route53Resolver::ResolverEndpoint",
        "rslvr-endpoint-4567",
    )?;
    let dependency = native_dependency(
        &second,
        &[],
        NeighborhoodDecision::Isolated,
        ScopeState::Complete,
        ReferenceState::Complete,
        Some(0),
        Some(&[]),
        false,
    )?;
    let usage = inventory_assessment::waste::wnetwork06::VerifiedRoute53Usage::from_record(
        &second.observation,
    )?;
    assert_eq!(
        VerifiedNetworkObservation::new(
            PolicyId::UnreferencedResolverEndpoint,
            dependency,
            usage,
            Some(&first.price),
            END - i64::try_from(LOOKBACK_MS)?,
            END,
            "verified-edge",
        )
        .map(|_| ()),
        Err(VerifiedNetworkError::IdentityMismatch)
    );

    let mut record = RecordBuilder::new(4096, 32, 8)?;
    record.begin_map(None)?;
    record.end()?;
    let missing = Observation::new(
        second.endpoint.resource_key()?,
        record.finish()?,
        &Exclusions::none(),
        None,
    )?;
    assert_eq!(
        VerifiedNetworkObservation::from_record(
            PolicyId::UnreferencedResolverEndpoint,
            &missing,
            dependency,
            Some(&second.price),
            END - i64::try_from(LOOKBACK_MS)?,
            END,
            "verified-edge",
        )
        .map(|_| ()),
        Err(VerifiedNetworkError::MissingQuantity)
    );

    let mut low_record = RecordBuilder::new(4096, 32, 8)?;
    low_record.begin_map(None)?;
    low_record.scalar(
        Some(inventory_core::record::KeyRef::Field(FieldId::new(9_006)?)),
        ValueRef::Int(0),
    )?;
    low_record.end()?;
    let low = Observation::new(
        second.endpoint.resource_key()?,
        low_record.finish()?,
        &Exclusions::none(),
        None,
    )?;
    assert_eq!(
        VerifiedNetworkObservation::from_record(
            PolicyId::UnreferencedResolverEndpoint,
            &low,
            dependency,
            Some(&second.price),
            END - i64::try_from(LOOKBACK_MS)?,
            END,
            "verified-edge",
        )
        .map(|_| ()),
        Err(VerifiedNetworkError::IdentityMismatch)
    );
    Ok(())
}

#[test]
fn real_consumer_rejects_forged_isolated_decision_with_active_reference() -> Result<(), Box<dyn Error>> {
    for (kind, id) in [
        (
            "AWS::Route53Resolver::ResolverEndpoint",
            "rslvr-endpoint-0123",
        ),
        (
            "AWS::Route53::HostedZone",
            "Z0123456789ABCDEFGHIJ",
        ),
    ] {
        let fixture = fixture(kind, id)?;
        let target = Reference::new(
            ACCOUNT,
            REGION,
            kind,
            RelationTargetMode::CanonicalId,
            &[],
            "target",
            &[kind],
        )?;
        let active = ReferenceOutcome::unresolved(
            fixture.endpoint,
            "links",
            EdgeSource::Model,
            target,
            &["opaque-a", "opaque-b"],
        )?;
        let forward = [&active];
        let outcomes = [ScopeOutcome::Complete];
        let forged = NeighborhoodAssessment {
            identity: NeighborhoodIdentity::from_endpoint(fixture.endpoint),
            forward: &forward,
            reverse: &[],
            reference_state: ReferenceState::Complete,
            scope_state: ScopeState::Complete,
            expected_scope_count: Some(1),
            scope_outcomes: Some(&outcomes),
            scope_source: None,
            authority_scope: None,
            authority_binding: None,
            decision: NeighborhoodDecision::Isolated,
            ambiguous_claims: 0,
            missing_scope: false,
        };
        assert_eq!(
            VerifiedRoute53Dependency::from_assessment(
                fixture.observation.subject(),
                &forged,
            )
            .map(|_| ()),
            Err(VerifiedNetworkError::IdentityMismatch)
        );
    }
    Ok(())
}
