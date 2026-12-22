use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::ops::networking_cost::NetworkingEvidence;
use inventory_assessment::prices::p01::DecimalScaled;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p06::{
    ComponentRateSpec, NetworkingComponent, NetworkingResource,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s05::{
    EndpointEvidence, EndpointEvidenceSet, ReferenceSection,
};
use inventory_assessment::snapshot::s06::{
    AuthorityScope, AuthoritySnapshot, RecordOutcome, ResourceScope, SweepEvidence, SweepOutcome,
};
use inventory_assessment::snapshot::s18::CompleteInventory;
use inventory_assessment::waste::wnetwork01::{
    Association, CheckId, CurrencyCode, Decision, DependencyScope, DeployedNetwork, Evidence,
    Interval, NetworkConsumerError, NetworkKind, NetworkReportError, PriceEvidence,
    PriceObservation, Protection, Provenance, Signal, Source, Unit, UnknownReason, UnpricedReason,
    assess_batch, assess_batch_with_inventory, assess_deployed, assess_deployed_with_inventory,
    assess_report_batch, assess_report_batch_with_inventory, classify, interval_within_lookback,
    policy_for, stable_id, stable_resource_subject_id,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, Observation, OperationId, Region, ResourceId, ResourceKey,
    ScopeKey, ScopeOutcome, ServiceId,
};
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, TestRunner};
use sha2::{Digest, Sha256};
type FixtureResult<T> = Result<T, Box<dyn std::error::Error>>;

struct Fixtures {
    region: Region,
    instant: PriceInstant,
}

impl Fixtures {
    fn new() -> FixtureResult<Self> {
        Ok(Self {
            region: Region::parse("us-east-1")?,
            instant: PriceInstant::parse("2025-06-01T00:00:00Z")?,
        })
    }

    fn resource(&self, kind: &str) -> FixtureResult<ResourceKey> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: self.region.clone(),
            kind: Kind::parse(kind)?,
            id: ResourceId::parse("net-prod")?,
        })
    }

    fn instant(&self) -> PriceInstant {
        self.instant
    }

    fn index(&self) -> FixtureResult<PriceIndex> {
        let products = serde_json::json!({
            "NAT-SKU": {"sku": "NAT-SKU", "attributes": {"regionCode": "us-east-1", "servicecode": "AmazonNAT"}},
            "EIP-SKU": {"sku": "EIP-SKU", "attributes": {"regionCode": "us-east-1", "servicecode": "AmazonEC2"}},
            "EP-SKU": {"sku": "EP-SKU", "attributes": {"regionCode": "us-east-1", "servicecode": "AmazonVPC"}},
            "LB-SKU": {"sku": "LB-SKU", "attributes": {"regionCode": "us-east-1", "servicecode": "AWSAppELB"}}
        });
        let terms = serde_json::json!({
            "NAT-SKU": {"NAT-SKU.T1": {"sku": "NAT-SKU", "offerTermCode": "T1", "effectiveDate": "2025-01-01T00:00:00Z", "termAttributes": {}, "priceDimensions": {"NAT-SKU.T1.SharedRate": {"rateCode": "NAT-SKU.T1.SharedRate", "description": "fixed hourly component", "unit": "Hrs", "beginRange": "0", "endRange": "Inf", "appliesTo": [], "pricePerUnit": {"USD": "0.045"}}}}},
            "EIP-SKU": {"EIP-SKU.T1": {"sku": "EIP-SKU", "offerTermCode": "T1", "effectiveDate": "2025-01-01T00:00:00Z", "termAttributes": {}, "priceDimensions": {"EIP-SKU.T1.SharedRate": {"rateCode": "EIP-SKU.T1.SharedRate", "description": "fixed hourly component", "unit": "Hrs", "beginRange": "0", "endRange": "Inf", "appliesTo": [], "pricePerUnit": {"USD": "0.005"}}}}},
            "EP-SKU": {"EP-SKU.T1": {"sku": "EP-SKU", "offerTermCode": "T1", "effectiveDate": "2025-01-01T00:00:00Z", "termAttributes": {}, "priceDimensions": {"EP-SKU.T1.SharedRate": {"rateCode": "EP-SKU.T1.SharedRate", "description": "fixed hourly component", "unit": "Hrs", "beginRange": "0", "endRange": "Inf", "appliesTo": [], "pricePerUnit": {"USD": "0.010"}}}}},
            "LB-SKU": {"LB-SKU.T1": {"sku": "LB-SKU", "offerTermCode": "T1", "effectiveDate": "2025-01-01T00:00:00Z", "termAttributes": {}, "priceDimensions": {"LB-SKU.T1.SharedRate": {"rateCode": "LB-SKU.T1.SharedRate", "description": "fixed hourly component", "unit": "Hrs", "beginRange": "0", "endRange": "Inf", "appliesTo": [], "pricePerUnit": {"USD": "0.025"}}}}}
        });
        let offers = serde_json::to_vec(&serde_json::json!({
            "formatVersion": "v1.0",
            "publicationDate": "2026-03-01T00:00:00Z",
            "products": products,
            "terms": {"OnDemand": terms}
        }))?;
        Ok(ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            self.region.clone(),
            &offers,
        )?)
    }
}

fn ensure(condition: bool, message: &'static str) -> FixtureResult<()> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn ensure_eq<T: std::fmt::Debug + PartialEq>(
    left: T,
    right: T,
    message: &'static str,
) -> FixtureResult<()> {
    ensure(left == right, message)
}

fn hours(value: &str) -> FixtureResult<DecimalScaled> {
    Ok(DecimalScaled::parse(value)?)
}

const HOUR_SCALE: i128 = 10_000_000_000;
const REGION: &str = "us-east-1";
const EIP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonEC2")];
const NAT_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonNAT")];
const EP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonVPC")];
const LB_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AWSAppELB")];

fn spec<'a>(
    component: NetworkingComponent,
    sku: &'a str,
    service_code: &'a str,
    dimensions: &'a [(&'a str, &'a str)],
    rate_code: &'a str,
) -> ComponentRateSpec<'a> {
    ComponentRateSpec {
        component,
        sku,
        service_code,
        dimensions,
        dimension_code: rate_code,
        term_type: "OnDemand",
        term_attributes: &[],
        applicable_to: &[],
    }
}

fn all_specs<'a>() -> [ComponentRateSpec<'a>; 4] {
    [
        spec(
            NetworkingComponent::PublicIpv4,
            "EIP-SKU",
            "AmazonEC2",
            &EIP_DIMS,
            "EIP-SKU.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::NatGateway,
            "NAT-SKU",
            "AmazonNAT",
            &NAT_DIMS,
            "NAT-SKU.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::VpcEndpoint,
            "EP-SKU",
            "AmazonVPC",
            &EP_DIMS,
            "EP-SKU.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::LoadBalancer,
            "LB-SKU",
            "AWSAppELB",
            &LB_DIMS,
            "LB-SKU.T1.SharedRate",
        ),
    ]
}

fn networking_evidence<'a>(
    resource: &'a ResourceKey,
    resources: &'a [NetworkingResource<'a>],
    components: &'a [ComponentRateSpec<'a>; 4],
    at: PriceInstant,
) -> NetworkingEvidence<'a> {
    NetworkingEvidence {
        resource,
        resources,
        components,
        bytes_spec: None,
        variable_bytes: None,
        ownership: inventory_assessment::ops::networking_cost::AddressOwnership::Unattested,
        at,
    }
}

const INTERVAL: Interval = Interval {
    start_ms: 1_748_649_600_000,
    end_ms: 1_748_736_000_000,
};

const SUBJECT: u64 = 41;
const HEADER_ONLY_SAVINGS_CSV: &str = "account,amount,currency,period,coverage\r\n";
const ROUTE_TABLE_KIND: &str = "AWS::EC2::RouteTable";
const NETWORK_EVIDENCE_SOURCE: &[u8] = b"ec2://network-observation";

fn catalog() -> Result<RuntimeCatalog<'static>, Box<dyn std::error::Error>> {
    Ok(RuntimeCatalog::from_bytes(include_bytes!(
        "../../../catalog/aws-api.catalog"
    ))?)
}

fn with_nat_inventory<T>(
    fixtures: &Fixtures,
    catalog: &RuntimeCatalog<'_>,
    input: DeployedNetwork<'_>,
    route_to_nat: bool,
    route_outcome: ScopeOutcome,
    assess: impl FnOnce(&CompleteInventory<'_>) -> Result<T, Box<dyn std::error::Error>>,
) -> Result<T, Box<dyn std::error::Error>> {
    let nat = input.networking.resource;
    let mut route_table = fixtures.resource(ROUTE_TABLE_KIND)?;
    route_table.id = ResourceId::parse("rtb-network-fixture")?;
    let nat_observation = empty_observation(nat.clone())?;
    let route_observation =
        route_table_observation(&route_table, nat.id.as_str(), route_to_nat, catalog)?;
    let observations = [nat_observation, route_observation];
    let mut entries = observations
        .iter()
        .map(|observation| EndpointEvidence::new(observation, &[]))
        .collect::<Vec<_>>();
    entries.sort_unstable_by_key(EndpointEvidence::endpoint);
    let nat_scope = scope_key("DescribeNatGateways")?;
    let route_scope = scope_key("DescribeRouteTables")?;
    let scopes = [nat_scope.as_slice(), route_scope.as_slice()];
    let sweep_outcome = SweepOutcome {
        sweep_id: "network-inventory",
        sequence: 1,
        outcome: RecordOutcome::Complete,
        authority_complete: true,
        selected_prefixes: vec!["arn:aws:"],
        generation: 1,
        authority_generation: 1,
    };
    let mut authority_scopes = Vec::new();
    for key in scopes {
        authority_scopes.push(AuthorityScope {
            key,
            sweeps: vec![sweep_outcome.clone()],
            members: Vec::new(),
            retired_members: Vec::new(),
        });
    }
    let mut retirement_members = Vec::new();
    for (resource, scope) in [(nat, 0_u32), (&route_table, 1_u32)] {
        let position = entries
            .iter()
            .position(|entry| entry.endpoint().resource_key().ok().as_ref() == Some(resource))
            .ok_or("network inventory member missing from census")?;
        retirement_members.push(ResourceScope {
            scope,
            resource: u32::try_from(position)?,
            last_seen: 1,
            evidence: SweepEvidence {
                observed_sweep: "network-inventory",
                completed_sweeps: Vec::new(),
                missing_complete: 0,
            },
            edge_retirement: None,
            parent_identity: None,
        });
    }
    let authority = AuthoritySnapshot {
        resource_count: u32::try_from(entries.len())?,
        scopes: authority_scopes,
        parent_links: Vec::new(),
        retirement_members,
    };
    let operations = ["DescribeNatGateways", "DescribeRouteTables"];
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![AccountId::parse("123456789012")?],
        regions: vec![Region::parse(REGION)?],
        services: vec![ServiceId::parse("ec2")?],
        operations: operations
            .iter()
            .map(|operation| OperationId::parse(operation))
            .collect::<Result<Vec<_>, _>>()?,
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(1)?,
        completion: SweepCompletion::Complete,
        sweep_id: ResourceId::parse("network-inventory")?,
    })?;
    let coverage = operations
        .iter()
        .map(|operation| {
            Ok(ScopeCoverage::new(
                AccountId::parse("123456789012")?,
                Region::parse(REGION)?,
                ServiceId::parse("ec2")?,
                OperationId::parse(operation)?,
                if *operation == "DescribeRouteTables" {
                    route_outcome
                } else {
                    ScopeOutcome::Complete
                },
            ))
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    let sweep = SweepSnapshot::new(identity, coverage)?;
    let snapshot =
        network_inventory_snapshot(&entries, &authority, &sweep, catalog.source_digest())?;
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, catalog);
    let inventory = CompleteInventory::open(&expected, catalog, &snapshot, &entries)?;
    assess(&inventory)
}

fn inventory_nat_decision(
    fixtures: &Fixtures,
    index: &PriceIndex,
    catalog: &RuntimeCatalog<'_>,
    input: DeployedNetwork<'_>,
    route_to_nat: bool,
    route_outcome: ScopeOutcome,
) -> Result<Decision, Box<dyn std::error::Error>> {
    with_nat_inventory(
        fixtures,
        catalog,
        input,
        route_to_nat,
        route_outcome,
        |inventory| {
            let direct = assess_deployed_with_inventory(index, catalog, inventory, input)?;
            let decisions = assess_batch_with_inventory(index, catalog, inventory, &[input])?;
            if direct == Decision::NoMatch {
                ensure(
                    decisions.is_empty(),
                    "batch omits an explicit non-match decision",
                )?;
                return Ok(direct);
            }
            let decision = decisions
                .into_iter()
                .next()
                .ok_or_else(|| "inventory network assessment produced no decision".to_string())?;
            ensure_eq(
                direct,
                decision,
                "inventory direct and batch consumers agree",
            )?;
            Ok(decision)
        },
    )
}

fn empty_observation(resource: ResourceKey) -> Result<Observation, Box<dyn std::error::Error>> {
    let mut builder = RecordBuilder::new(4096, 16, 4)?;
    builder.begin_map(None)?;
    builder.end()?;
    Ok(Observation::new(
        resource,
        builder.finish()?,
        &Exclusions::none(),
        None,
    )?)
}

fn route_table_observation(
    resource: &ResourceKey,
    nat_id: &str,
    route_to_nat: bool,
    catalog: &RuntimeCatalog<'_>,
) -> Result<Observation, Box<dyn std::error::Error>> {
    let field = |name: &str| -> Result<FieldId, Box<dyn std::error::Error>> {
        catalog
            .catalog()
            .field_id(name)?
            .ok_or_else(|| format!("catalog field absent: {name}").into())
    };
    let mut builder = RecordBuilder::new(16_384, 64, 8)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(field("RouteTableId")?)),
        ValueRef::Text(resource.id.as_str()),
    )?;
    builder.scalar(
        Some(KeyRef::Field(field("VpcId")?)),
        ValueRef::Text("vpc-network-fixture"),
    )?;
    builder.begin_list(Some(KeyRef::Field(field("Routes")?)))?;
    if route_to_nat {
        builder.begin_map(None)?;
        builder.scalar(
            Some(KeyRef::Field(field("DestinationCidrBlock")?)),
            ValueRef::Text("0.0.0.0/0"),
        )?;
        builder.scalar(
            Some(KeyRef::Field(field("NatGatewayId")?)),
            ValueRef::Text(nat_id),
        )?;
        builder.end()?;
    }
    builder.end()?;
    builder.end()?;
    Ok(Observation::new(
        resource.clone(),
        builder.finish()?,
        &Exclusions::none(),
        None,
    )?)
}

fn scope_key(operation: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse(REGION)?,
        ServiceId::parse("ec2")?,
        OperationId::parse(operation)?,
        None,
    )?;
    Ok(inventory_core::inventory::page_charge::encode_scope_key(
        &scope,
    )?)
}

fn network_inventory_snapshot(
    entries: &[EndpointEvidence<'_>],
    authority: &AuthoritySnapshot<'_>,
    sweep: &SweepSnapshot,
    digest: &[u8; 32],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let authority_bytes = authority.encode()?;
    let sweep_bytes = sweep.to_bytes()?;
    let edges = ReferenceSection::new(Vec::new())?.encode_to_vec()?;
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(digest)?;
    let payloads = [
        identity,
        sweep_bytes,
        vec![0x80],
        vec![0x80],
        edges,
        authority_bytes,
        records,
    ];
    let kinds = [
        SectionKind::Identity,
        SectionKind::Sweep,
        SectionKind::History,
        SectionKind::Tags,
        SectionKind::Edges,
        SectionKind::Authority,
        SectionKind::Records,
    ];
    let counts = [
        1,
        2,
        0,
        0,
        0,
        u32::try_from(authority.scopes.len())?,
        u32::try_from(entries.len())?,
    ];
    let mut directory_length = 4096_u64;
    for _ in 0..8 {
        let mut offset = directory_length;
        let mut frames = Vec::new();
        for ((kind, payload), count) in kinds.iter().zip(&payloads).zip(counts) {
            frames.push(SectionFrame {
                kind: *kind,
                version: 1,
                codec: SectionCodec::Cbor,
                count,
                offset,
                length: u64::try_from(payload.len())?,
                digest: Sha256::digest(payload).into(),
            });
            offset = offset
                .checked_add(u64::try_from(payload.len())?)
                .ok_or("snapshot size overflow")?;
        }
        let directory = SectionDirectory::build(0x7f, frames, offset)?;
        let header = directory.encode()?;
        if u64::try_from(header.len())? == directory_length {
            let mut file = header;
            for payload in payloads {
                file.extend_from_slice(&payload);
            }
            return Ok(file);
        }
        directory_length = u64::try_from(header.len())?;
    }
    Err("network inventory directory did not converge".into())
}

fn report_view<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
    observed_at_ms: u64,
) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
    let mut coverage = Vec::new();
    coverage.try_reserve_exact(keys.len())?;
    for key in keys {
        coverage.push(ResourceCoverageEvidence::new(
            key,
            Eligibility::Eligible,
            true,
            NETWORK_EVIDENCE_SOURCE,
        ));
    }
    let source_links: Vec<_> = keys
        .iter()
        .map(|key| (key, NETWORK_EVIDENCE_SOURCE))
        .collect();
    let mut bindings = Vec::new();
    bindings.try_reserve_exact(findings.len())?;
    for finding in findings {
        let resource_kind = if finding.rule_id()
            == stable_id(CheckId::UnassociatedElasticIp).as_bytes()
        {
            "AWS::EC2::EIP"
        } else if finding.rule_id() == stable_id(CheckId::NatWithoutRouteReferences).as_bytes() {
            "AWS::EC2::NatGateway"
        } else {
            return Err("finding rule has no network resource mapping".into());
        };
        let resource = keys
            .iter()
            .find(|key| {
                key.kind.as_str() == resource_kind
                    && key.id.as_str().as_bytes() == finding.subject_key()
            })
            .ok_or("finding subject has no resource coverage")?;
        bindings.push(FindingResourceBinding::new(finding, resource));
    }
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "network",
            status: SectionStatus::Complete,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: u32::try_from(keys.len())?,
                observed: u32::try_from(keys.len())?,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms,
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn network_finding(
    key: &ResourceKey,
    check: CheckId,
    observed_at_ms: u64,
    amount: i128,
) -> Result<Finding, Box<dyn std::error::Error>> {
    let scope = format!("aws/{}", key.account.as_str());
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        CoverageClass::Fresh,
        ReasonCode::None,
        observed_at_ms,
        1000,
        AmountBasis::Gross {
            usd_micros: u64::try_from(amount / 10_000)?,
        },
    )?;
    let rule = stable_id(check);
    Ok(Finding::new(
        rule.as_bytes(),
        b"1",
        key.id.as_str().as_bytes(),
        NETWORK_EVIDENCE_SOURCE,
        EvidenceReference::from_bytes(*key.digest().as_bytes()),
        observed_at_ms,
        envelope,
    )?)
}

fn hygiene(check: CheckId) -> Evidence {
    let (kind, association, routes, source) = match check {
        CheckId::UnassociatedElasticIp => (
            NetworkKind::ElasticIp,
            Some(Association::Unassociated),
            None,
            Source::Ec2Addresses,
        ),
        CheckId::NatWithoutRouteReferences => (
            NetworkKind::NatGateway,
            None,
            Some(0),
            Source::Ec2NatGateways,
        ),
    };
    Evidence {
        subject: Some(SUBJECT),
        resource_identity: None,
        kind: Some(kind),
        association,
        route_references: routes,
        interval: Some(INTERVAL),
        observed_at_ms: Some(INTERVAL.end_ms),
        dependency_scope: Some(DependencyScope::Complete),
        source: Some(source),
        provenance: Some(Provenance::Observed),
        unit: Some(Unit::Hours),
        quantity: Some(HOUR_SCALE),
        protection: Some(Protection::Unprotected),
        active_counterexample: Some(false),
    }
}

fn priced(check: CheckId, amount: i128) -> PriceEvidence {
    PriceEvidence::Priced(PriceObservation {
        check,
        subject: Some(SUBJECT),
        interval: Some(INTERVAL),
        quantity: Some(HOUR_SCALE),
        unit: Some(Unit::Hours),
        source: Some(Source::AwsPriceIndex),
        provenance: Some(Provenance::Observed),
        currency: CurrencyCode::Usd,
        amount,
    })
}

fn identity(mut evidence: Evidence, resource: &ResourceKey) -> Evidence {
    evidence.resource_identity = Some(*resource.digest().as_bytes());
    evidence
}

fn deployed<'a>(
    check: CheckId,
    _subject: u64,
    mut evidence: Evidence,
    resource: &'a ResourceKey,
    resources: &'a [NetworkingResource<'a>],
    specs: &'a [ComponentRateSpec<'a>; 4],
    at: PriceInstant,
) -> DeployedNetwork<'a> {
    let subject_id = stable_resource_subject_id(resource);
    evidence.subject = Some(subject_id);
    DeployedNetwork {
        check,
        subject_id,
        subject_resource: resource,
        evidence: identity(evidence, resource),
        networking: networking_evidence(resource, resources, specs, at),
        price_source: Some(Source::AwsPriceIndex),
        price_provenance: Some(Provenance::Observed),
    }
}

fn subject_of(decision: &Decision) -> Option<u64> {
    match decision {
        Decision::Protected { evidence }
        | Decision::NotAssessed { evidence, .. }
        | Decision::BelowThreshold { evidence, .. }
        | Decision::Priced { evidence, .. } => Some(evidence.subject),
        Decision::NoMatch | Decision::Unknown { .. } => None,
    }
}

#[test]
fn real_caller_isolates_each_deployed_network_id() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();

    let eip_resource = fixtures.resource("AWS::EC2::EIP")?;
    let eip_resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let eip = assess_deployed(
        &index,
        deployed(
            CheckId::UnassociatedElasticIp,
            stable_resource_subject_id(&eip_resource),
            hygiene(CheckId::UnassociatedElasticIp),
            &eip_resource,
            &eip_resources,
            &specs,
            fixtures.instant(),
        ),
    )?;
    ensure_eq(eip.savings(), Some(50_000_000), "EIP savings")?;
    let Decision::Priced {
        evidence: eip_evidence,
        component: eip_component,
    } = eip
    else {
        return Err("unassociated EIP must be priced through the real caller".into());
    };
    ensure_eq(eip_evidence.check, CheckId::UnassociatedElasticIp, "EIP ID")?;
    ensure_eq(eip_component.amount, 50_000_000, "EIP amount")?;
    ensure_eq(eip_component.quantity, HOUR_SCALE, "EIP quantity")?;
    ensure_eq(eip_component.interval, INTERVAL, "EIP interval")?;
    ensure_eq(
        eip_component.source,
        Source::Ec2Addresses,
        "EIP usage source",
    )?;
    ensure_eq(
        eip_component.price_source,
        Source::AwsPriceIndex,
        "EIP price source",
    )?;
    ensure_eq(
        eip_component.price_provenance,
        Provenance::Observed,
        "EIP price provenance",
    )?;

    let nat_resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let nat_resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1")?,
        shared_address: None,
    }];
    let nat_subject = stable_resource_subject_id(&nat_resource);
    let nat_input = deployed(
        CheckId::NatWithoutRouteReferences,
        nat_subject,
        hygiene(CheckId::NatWithoutRouteReferences),
        &nat_resource,
        &nat_resources,
        &specs,
        fixtures.instant(),
    );
    let direct_nat = assess_deployed(&index, nat_input)?;
    ensure_eq(
        direct_nat,
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::MissingDependencyScope,
        },
        "caller-supplied zero route count is not inventory evidence",
    )?;
    ensure_eq(direct_nat.savings(), None, "unbound NAT has no savings")?;
    let nat = inventory_nat_decision(
        &fixtures,
        &index,
        &catalog()?,
        nat_input,
        false,
        ScopeOutcome::Complete,
    )?;
    ensure_eq(
        nat.savings(),
        Some(450_000_000),
        "complete route-free NAT savings through inventory consumer",
    )?;
    ensure_eq(
        matches!(nat, Decision::Priced { evidence, component }
            if evidence.check == CheckId::NatWithoutRouteReferences
                && evidence.subject == nat_subject
                && evidence.signal == Signal::NatWithoutRouteReferences
                && component.amount == 450_000_000
                && component.source == Source::Ec2NatGateways),
        true,
        "valid route-free NAT joins its deployed price evidence",
    )?;

    let mut other_resource = fixtures.resource("AWS::EC2::NatGateway")?;
    other_resource.id = ResourceId::parse("nat-other")?;
    let mismatched_networking = DeployedNetwork {
        subject_resource: &other_resource,
        evidence: identity(nat_input.evidence, &other_resource),
        networking: networking_evidence(
            &other_resource,
            &nat_resources,
            &specs,
            fixtures.instant(),
        ),
        ..nat_input
    };
    let mismatched_resource = mismatched_networking;
    let mismatch_decision = assess_deployed(&index, mismatched_resource)?;
    ensure_eq(
        mismatch_decision,
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::SubjectMismatch,
        },
        "same-kind evidence cannot price a different resource key",
    )?;
    ensure_eq(
        mismatch_decision.savings(),
        None,
        "resource mismatch has no savings",
    )?;
    let missing_nat_routes = DeployedNetwork {
        evidence: Evidence {
            route_references: None,
            ..nat_input.evidence
        },
        ..nat_input
    };
    let missing_nat_decision = assess_deployed(&index, missing_nat_routes)?;
    ensure_eq(
        missing_nat_decision.savings(),
        None,
        "missing NAT route evidence has no savings",
    )?;
    ensure_eq(
        missing_nat_decision,
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::MissingSignal,
        },
        "missing NAT route evidence is not zero routes",
    )?;
    ensure_eq(
        assess_deployed(&index, nat_input)?,
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::MissingDependencyScope,
        },
        "caller route count cannot stand in for inventory",
    )?;
    let active_nat = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: Some(0),
            ..nat_input.evidence
        },
        ..nat_input
    };
    let active_nat_decision = assess_deployed(&index, active_nat)?;
    ensure_eq(
        active_nat_decision,
        Decision::NoMatch,
        "active NAT counterexample",
    )?;
    ensure_eq(
        active_nat_decision.savings(),
        None,
        "active NAT has no savings",
    )?;
    ensure(
        matches!(
            assess_batch(&index, &[nat_input, active_nat]),
            Err(NetworkConsumerError::ConflictingEvidence { .. })
        ),
        "active NAT conflicting with the valid row rejects the whole batch",
    )?;

    let referenced_nat = inventory_nat_decision(
        &fixtures,
        &index,
        &catalog()?,
        nat_input,
        true,
        ScopeOutcome::Complete,
    )?;
    ensure_eq(
        referenced_nat,
        Decision::NoMatch,
        "route reference blocks NAT cleanup",
    )?;
    ensure_eq(
        referenced_nat.savings(),
        None,
        "referenced NAT has no savings",
    )?;
    let active_nat_with_inventory = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            ..nat_input.evidence
        },
        ..nat_input
    };
    ensure_eq(
        inventory_nat_decision(
            &fixtures,
            &index,
            &catalog()?,
            active_nat_with_inventory,
            false,
            ScopeOutcome::Complete,
        )?,
        Decision::NoMatch,
        "inventory consumer rejects an active NAT counterexample",
    )?;
    let incomplete_nat = inventory_nat_decision(
        &fixtures,
        &index,
        &catalog()?,
        nat_input,
        false,
        ScopeOutcome::Partial,
    )?;
    ensure_eq(
        incomplete_nat,
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::MissingDependencyScope,
        },
        "partial route-table enumeration cannot assert zero routes",
    )?;
    ensure_eq(
        incomplete_nat.savings(),
        None,
        "partial route scope has no savings",
    )?;
    ensure_eq(
        classify(
            CheckId::NatWithoutRouteReferences,
            hygiene(CheckId::UnassociatedElasticIp),
            priced(CheckId::NatWithoutRouteReferences, 450_000_000),
        ),
        Decision::NoMatch,
        "EIP evidence cannot satisfy the NAT ID",
    )?;
    ensure_eq(
        classify(
            CheckId::UnassociatedElasticIp,
            hygiene(CheckId::NatWithoutRouteReferences),
            priced(CheckId::UnassociatedElasticIp, 50_000_000),
        ),
        Decision::NoMatch,
        "NAT evidence cannot satisfy the EIP ID",
    )?;
    Ok(())
}

#[test]
fn real_caller_preserves_an_explicit_unpriced_reason() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::EIP")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let mut specs = all_specs();
    let eip_spec = specs.first_mut().ok_or("EIP rate fixture is absent")?;
    eip_spec.sku = "MISSING-EIP-SKU";
    eip_spec.dimension_code = "MISSING-EIP-RATE";
    let decision = assess_deployed(
        &index,
        deployed(
            CheckId::UnassociatedElasticIp,
            SUBJECT,
            hygiene(CheckId::UnassociatedElasticIp),
            &resource,
            &resources,
            &specs,
            fixtures.instant(),
        ),
    )?;
    ensure_eq(decision.savings(), None, "unpriced savings")?;
    ensure(!decision.cleanup_guidance_allowed(), "unpriced guidance")?;
    let Decision::NotAssessed { evidence, reason } = decision else {
        return Err("an unresolved real rate must be explicitly unpriced".into());
    };
    ensure_eq(
        evidence.check,
        CheckId::UnassociatedElasticIp,
        "unpriced ID",
    )?;
    ensure_eq(reason, UnpricedReason::SkuAbsent, "unpriced reason")?;
    Ok(())
}

#[test]
fn missing_evidence_and_active_counterexamples_fail_closed() -> FixtureResult<()> {
    let check = CheckId::UnassociatedElasticIp;
    let valid = hygiene(check);
    let price = priced(check, policy_for(check).threshold);
    let missing_signal = Evidence {
        association: None,
        ..valid
    };
    ensure_eq(
        classify(check, missing_signal, price),
        Decision::Unknown {
            check,
            reason: UnknownReason::MissingSignal,
        },
        "missing required signal",
    )?;
    let missing_interval = Evidence {
        interval: None,
        ..valid
    };
    ensure_eq(
        classify(check, missing_interval, price),
        Decision::Unknown {
            check,
            reason: UnknownReason::MissingInterval,
        },
        "missing interval",
    )?;
    let missing_scope = Evidence {
        dependency_scope: None,
        ..valid
    };
    ensure_eq(
        classify(check, missing_scope, price),
        Decision::Unknown {
            check,
            reason: UnknownReason::MissingDependencyScope,
        },
        "missing dependency scope",
    )?;
    let partial_scope = Evidence {
        dependency_scope: Some(DependencyScope::Partial),
        ..valid
    };
    ensure_eq(
        classify(check, partial_scope, price).savings(),
        None,
        "partial scope has no savings",
    )?;
    let missing_active = Evidence {
        active_counterexample: None,
        ..valid
    };
    ensure_eq(
        classify(check, missing_active, price),
        Decision::Unknown {
            check,
            reason: UnknownReason::MissingActiveCounterexample,
        },
        "missing counterexample observation",
    )?;
    let Decision::NotAssessed { reason, .. } = classify(check, valid, PriceEvidence::Missing)
    else {
        return Err("missing price evidence must be not-assessed".into());
    };
    ensure_eq(
        reason,
        UnpricedReason::EvidenceUnavailable,
        "missing price reason",
    )?;
    ensure_eq(
        classify(check, valid, PriceEvidence::Missing).savings(),
        None,
        "missing price has no savings",
    )?;
    let active = Evidence {
        active_counterexample: Some(true),
        ..valid
    };
    ensure_eq(
        classify(check, active, price),
        Decision::NoMatch,
        "active counterexample",
    )?;
    let associated = Evidence {
        association: Some(Association::Associated),
        ..valid
    };
    ensure_eq(
        classify(check, associated, price),
        Decision::NoMatch,
        "associated EIP",
    )?;
    let nat_check = CheckId::NatWithoutRouteReferences;
    let nat_routes = Evidence {
        route_references: Some(1),
        ..hygiene(nat_check)
    };
    ensure_eq(
        classify(
            nat_check,
            nat_routes,
            priced(nat_check, policy_for(nat_check).threshold),
        ),
        Decision::NoMatch,
        "referenced NAT",
    )?;
    Ok(())
}

#[test]
fn threshold_duplicates_conflicts_and_reordering_are_deterministic() -> FixtureResult<()> {
    for check in [
        CheckId::UnassociatedElasticIp,
        CheckId::NatWithoutRouteReferences,
    ] {
        let threshold = policy_for(check).threshold;
        let evidence = hygiene(check);
        let below_threshold = threshold
            .checked_sub(1)
            .ok_or("policy threshold cannot be decremented")?;
        ensure_eq(
            classify(check, evidence, priced(check, below_threshold)).savings(),
            Some(0),
            "below threshold is an evidenced zero",
        )?;
        ensure_eq(
            classify(check, evidence, priced(check, threshold)).savings(),
            Some(threshold),
            "exact threshold matches",
        )?;
        let above_threshold = threshold
            .checked_add(1)
            .ok_or("policy threshold cannot be incremented")?;
        ensure_eq(
            classify(check, evidence, priced(check, above_threshold)).savings(),
            Some(above_threshold),
            "above threshold matches",
        )?;
    }

    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::EIP")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let specs = all_specs();
    let input = deployed(
        CheckId::UnassociatedElasticIp,
        SUBJECT,
        hygiene(CheckId::UnassociatedElasticIp),
        &resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    let mut other_resource = fixtures.resource("AWS::EC2::EIP")?;
    other_resource.id = ResourceId::parse("net-other")?;
    let mismatched_resource = DeployedNetwork {
        subject_resource: &other_resource,
        networking: networking_evidence(&other_resource, &resources, &specs, fixtures.instant()),
        ..input
    };
    let mismatch_decision = assess_deployed(&index, mismatched_resource)?;
    ensure_eq(
        mismatch_decision,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::SubjectMismatch,
        },
        "same-kind evidence cannot price a different resource key",
    )?;
    ensure_eq(
        mismatch_decision.savings(),
        None,
        "resource mismatch has no savings",
    )?;
    let duplicate = assess_batch(&index, &[input, input])?;
    ensure_eq(duplicate.len(), 1, "exact duplicate deduplication")?;

    let conflicting_quantity = HOUR_SCALE
        .checked_mul(2)
        .ok_or("fixture quantity overflow")?;
    let conflicting_evidence = Evidence {
        quantity: Some(conflicting_quantity),
        ..hygiene(CheckId::UnassociatedElasticIp)
    };
    let conflicting = deployed(
        CheckId::UnassociatedElasticIp,
        stable_resource_subject_id(&resource),
        conflicting_evidence,
        &resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    ensure(
        matches!(
            assess_batch(&index, &[input, conflicting]),
            Err(NetworkConsumerError::ConflictingEvidence { .. })
        ),
        "conflicting duplicate evidence fails the whole batch",
    )?;

    let mut later_resource = fixtures.resource("AWS::EC2::EIP")?;
    later_resource.id = ResourceId::parse("net-later")?;
    let later_subject = stable_resource_subject_id(&later_resource);
    let mismatched_subject = DeployedNetwork {
        subject_id: stable_resource_subject_id(&resource) ^ 1,
        ..input
    };
    let subject_mismatch = assess_deployed(&index, mismatched_subject)?;
    ensure_eq(
        subject_mismatch.savings(),
        None,
        "caller subject mismatch has no savings",
    )?;
    let mismatched_subject_for_later_resource = DeployedNetwork {
        subject_id: stable_resource_subject_id(&resource),
        subject_resource: &resource,
        networking: networking_evidence(&later_resource, &resources, &specs, fixtures.instant()),
        ..deployed(
            CheckId::UnassociatedElasticIp,
            stable_resource_subject_id(&resource),
            identity(input.evidence, &resource),
            &resource,
            &resources,
            &specs,
            fixtures.instant(),
        )
    };
    let mismatched_subject_decision =
        assess_deployed(&index, mismatched_subject_for_later_resource)?;
    ensure_eq(
        mismatched_subject_decision,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::SubjectMismatch,
        },
        "subject resource A cannot bind pricing resource B",
    )?;
    ensure_eq(
        mismatched_subject_decision.savings(),
        None,
        "cross-resource price evidence has no savings",
    )?;
    let mismatched_resource_identity = DeployedNetwork {
        evidence: identity(input.evidence, &later_resource),
        ..input
    };
    let identity_mismatch = assess_deployed(&index, mismatched_resource_identity)?;
    ensure_eq(
        identity_mismatch,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::SubjectMismatch,
        },
        "evidence for a different resource cannot price this resource",
    )?;
    let mismatched_evidence = DeployedNetwork {
        evidence: Evidence {
            resource_identity: None,
            ..input.evidence
        },
        ..input
    };
    let evidence_mismatch = assess_deployed(&index, mismatched_evidence)?;
    ensure_eq(
        evidence_mismatch,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::SubjectMismatch,
        },
        "resource evidence must bind the pricing resource",
    )?;
    ensure_eq(
        subject_mismatch,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::SubjectMismatch,
        },
        "caller subject cannot price a different resource",
    )?;
    ensure_eq(
        subject_mismatch.savings(),
        None,
        "subject mismatch has no savings",
    )?;
    let later = deployed(
        CheckId::UnassociatedElasticIp,
        later_subject,
        hygiene(CheckId::UnassociatedElasticIp),
        &later_resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    let forward = assess_batch(&index, &[input, later])?;
    let reverse = assess_batch(&index, &[later, input])?;
    ensure_eq(&forward, &reverse, "batch reordering")?;
    ensure_eq(forward.len(), 2, "exactly two batch results were expected")?;
    let (first, second) = forward
        .as_slice()
        .split_first()
        .ok_or("two batch results were expected")?;
    let second = second.first().ok_or("two batch results were expected")?;
    let first_subject = subject_of(first).ok_or("first batch decision has no subject")?;
    let second_subject = subject_of(second).ok_or("second batch decision has no subject")?;
    ensure_eq(
        first_subject < second_subject,
        true,
        "subjects are sorted numerically",
    )?;
    ensure_eq(
        [first_subject, second_subject].contains(&stable_resource_subject_id(&resource)),
        true,
        "batch preserves the first resource subject",
    )?;
    ensure_eq(
        [first_subject, second_subject].contains(&later_subject),
        true,
        "batch preserves the later resource subject",
    )?;
    Ok(())
}

#[test]
fn eip_adverse_and_protected_results_do_not_publish_cleanup_savings() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();
    let resource = fixtures.resource("AWS::EC2::EIP")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let input = deployed(
        CheckId::UnassociatedElasticIp,
        stable_resource_subject_id(&resource),
        hygiene(CheckId::UnassociatedElasticIp),
        &resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    let observed_at = u64::try_from(INTERVAL.end_ms)?;
    let finding = network_finding(
        &resource,
        CheckId::UnassociatedElasticIp,
        observed_at,
        50_000_000,
    )?;
    let findings = [&finding];
    let keys = [resource.to_owned()];
    let view = report_view(&findings, &keys, observed_at)?;
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    let valid_report = assess_report_batch(&index, &[input], &view, &safe)?;
    ensure(
        valid_report
            .savings_csv()
            .contains(",0.005,USD,hourly,known\r\n"),
        "valid EIP first publishes its priced result",
    )?;
    ensure(
        valid_report
            .decisions()
            .first()
            .is_some_and(Decision::cleanup_guidance_allowed),
        "valid EIP cleanup guidance is available for review",
    )?;
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            ..input.evidence
        },
        ..input
    };
    let rejected = assess_report_batch(&index, &[active], &view, &safe)?;
    ensure(
        rejected.decisions().is_empty(),
        "active EIP is omitted rather than retaining a stale decision",
    )?;
    ensure(
        rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "active EIP immediately clears savings",
    )?;
    for protection in [Protection::Protected, Protection::RetentionBlocked] {
        let protected = DeployedNetwork {
            evidence: Evidence {
                protection: Some(protection),
                ..input.evidence
            },
            ..input
        };
        let report = assess_report_batch(&index, &[protected], &view, &safe)?;
        ensure_eq(
            report.decisions().len(),
            1,
            "EIP protection remains the current result",
        )?;
        ensure(
            report.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
            "protected EIP emits no cleanup savings",
        )?;
        let decision = report
            .decisions()
            .first()
            .ok_or("protected EIP decision is absent")?;
        ensure(
            matches!(decision, Decision::Protected { evidence } if evidence.protection == protection),
            "protection reason remains explicit",
        )?;
        ensure(
            !decision.cleanup_guidance_allowed(),
            "protected EIP blocks cleanup guidance",
        )?;
    }
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            ..input.evidence
        },
        ..input
    };
    let rejected = assess_report_batch(&index, &[active], &view, &safe)?;
    ensure(
        rejected.decisions().is_empty(),
        "active EIP after success publishes no stale result",
    )?;
    ensure(
        rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "active EIP after success publishes no savings",
    )?;
    ensure(
        matches!(
            assess_report_batch(&index, &[input, active], &view, &safe),
            Err(NetworkReportError::Assessment(
                NetworkConsumerError::ConflictingEvidence { .. }
            ))
        ),
        "active EIP conflicting with a valid report row blocks publication",
    )?;
    Ok(())
}

#[test]
fn nat_adverse_and_protected_results_do_not_publish_cleanup_savings() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();
    let resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1")?,
        shared_address: None,
    }];
    let input = deployed(
        CheckId::NatWithoutRouteReferences,
        stable_resource_subject_id(&resource),
        hygiene(CheckId::NatWithoutRouteReferences),
        &resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    let observed_at = u64::try_from(INTERVAL.end_ms)?;
    let finding = network_finding(
        &resource,
        CheckId::NatWithoutRouteReferences,
        observed_at,
        450_000_000,
    )?;
    let findings = [&finding];
    let keys = [resource.to_owned()];
    let view = report_view(&findings, &keys, observed_at)?;
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    let valid_report = with_nat_inventory(
        &fixtures,
        &catalog()?,
        input,
        false,
        ScopeOutcome::Complete,
        |inventory| {
            Ok(assess_report_batch_with_inventory(
                &index,
                &catalog()?,
                inventory,
                &[input],
                &view,
                &safe,
            )?)
        },
    )?;
    ensure(
        valid_report
            .savings_csv()
            .contains(",0.045,USD,hourly,known\r\n"),
        "complete route-free NAT evidence publishes savings",
    )?;
    ensure(
        valid_report.decisions().iter().any(|decision| {
            decision.check() == Some(CheckId::NatWithoutRouteReferences)
                && subject_of(decision) == Some(stable_resource_subject_id(&resource))
                && decision.savings() == Some(450_000_000)
        }),
        "inventory report binds priced NAT to its resource identity",
    )?;
    let unbound_report = assess_report_batch(&index, &[input], &view, &safe)?;
    ensure(
        unbound_report.savings_csv() == HEADER_ONLY_SAVINGS_CSV
            && unbound_report.decisions().iter().any(|decision| {
                matches!(
                    decision,
                    Decision::Unknown {
                        check: CheckId::NatWithoutRouteReferences,
                        reason: UnknownReason::MissingDependencyScope,
                    }
                )
            }),
        "unbound report caller cannot claim priced NAT route absence",
    )?;
    let missing_scope = DeployedNetwork {
        evidence: Evidence {
            dependency_scope: None,
            ..input.evidence
        },
        ..input
    };
    let scope_rejected = assess_report_batch(&index, &[missing_scope], &view, &safe)?;
    ensure_eq(
        scope_rejected.decisions().len(),
        1,
        "missing-scope NAT remains an explicit current decision",
    )?;
    ensure_eq(
        scope_rejected.decisions().first(),
        Some(&Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::MissingDependencyScope,
        }),
        "missing dependency scope rejects NAT without pricing",
    )?;
    ensure(
        scope_rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "missing-scope NAT emits no savings row",
    )?;
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: Some(0),
            ..input.evidence
        },
        ..input
    };
    let rejected = with_nat_inventory(
        &fixtures,
        &catalog()?,
        active,
        false,
        ScopeOutcome::Complete,
        |inventory| {
            Ok(assess_report_batch_with_inventory(
                &index,
                &catalog()?,
                inventory,
                &[active],
                &view,
                &safe,
            )?)
        },
    )?;
    ensure(
        rejected.decisions().is_empty(),
        "active NAT is omitted rather than retaining a stale decision",
    )?;
    ensure(
        rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "active NAT immediately clears savings",
    )?;
    for protection in [Protection::Protected, Protection::RetentionBlocked] {
        let protected = DeployedNetwork {
            evidence: Evidence {
                protection: Some(protection),
                ..input.evidence
            },
            ..input
        };
        let report = with_nat_inventory(
            &fixtures,
            &catalog()?,
            protected,
            false,
            ScopeOutcome::Complete,
            |inventory| {
                Ok(assess_report_batch_with_inventory(
                    &index,
                    &catalog()?,
                    inventory,
                    &[protected],
                    &view,
                    &safe,
                )?)
            },
        )?;
        ensure_eq(
            report.decisions().len(),
            1,
            "NAT protection remains the current result",
        )?;
        ensure(
            report.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
            "protected NAT emits no cleanup savings",
        )?;
        let decision = report
            .decisions()
            .first()
            .ok_or("protected NAT decision is absent")?;
        ensure(
            matches!(decision, Decision::Protected { evidence } if evidence.protection == protection),
            "protection reason remains explicit",
        )?;
        ensure(
            !decision.cleanup_guidance_allowed(),
            "protected NAT blocks cleanup guidance",
        )?;
    }
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: Some(0),
            ..input.evidence
        },
        ..input
    };
    let rejected = with_nat_inventory(
        &fixtures,
        &catalog()?,
        active,
        false,
        ScopeOutcome::Complete,
        |inventory| {
            Ok(assess_report_batch_with_inventory(
                &index,
                &catalog()?,
                inventory,
                &[active],
                &view,
                &safe,
            )?)
        },
    )?;
    ensure(
        rejected.decisions().is_empty(),
        "active NAT after success publishes no stale result",
    )?;
    ensure(
        rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "active NAT after success publishes no savings",
    )?;
    ensure(
        matches!(
            with_nat_inventory(
                &fixtures,
                &catalog()?,
                input,
                false,
                ScopeOutcome::Complete,
                |inventory| {
                    Ok(assess_report_batch_with_inventory(
                        &index,
                        &catalog()?,
                        inventory,
                        &[input, active],
                        &view,
                        &safe,
                    ))
                },
            ),
            Ok(Err(NetworkReportError::Assessment(
                NetworkConsumerError::ConflictingEvidence { .. }
            )))
        ),
        "active NAT conflicting with a valid report row blocks publication",
    )?;
    Ok(())
}

#[test]
fn batch_keeps_the_two_ids_independent_without_double_counting() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();
    let eip_resource = fixtures.resource("AWS::EC2::EIP")?;
    let eip_resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let eip_subject = stable_resource_subject_id(&eip_resource);
    let eip = deployed(
        CheckId::UnassociatedElasticIp,
        eip_subject,
        hygiene(CheckId::UnassociatedElasticIp),
        &eip_resource,
        &eip_resources,
        &specs,
        fixtures.instant(),
    );
    let nat_resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let nat_resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1")?,
        shared_address: None,
    }];
    let nat = deployed(
        CheckId::NatWithoutRouteReferences,
        stable_resource_subject_id(&nat_resource),
        hygiene(CheckId::NatWithoutRouteReferences),
        &nat_resource,
        &nat_resources,
        &specs,
        fixtures.instant(),
    );
    let decisions = assess_batch(&index, &[eip, nat, eip, nat])?;
    ensure_eq(decisions.len(), 2, "one item per subject and ID")?;
    let (eip_decision, remaining) = decisions
        .as_slice()
        .split_first()
        .ok_or("EIP and NAT decisions were expected")?;
    let nat_decision = remaining.first().ok_or("NAT decision was expected")?;
    ensure_eq(
        eip_decision.check(),
        Some(CheckId::UnassociatedElasticIp),
        "EIP remains a separate ID",
    )?;
    ensure_eq(
        nat_decision.check(),
        Some(CheckId::NatWithoutRouteReferences),
        "NAT remains a separate ID",
    )?;
    let observed_at = u64::try_from(INTERVAL.end_ms)?;
    let eip_finding = network_finding(
        &eip_resource,
        CheckId::UnassociatedElasticIp,
        observed_at,
        50_000_000,
    )?;
    let nat_finding = network_finding(
        &nat_resource,
        CheckId::NatWithoutRouteReferences,
        observed_at,
        450_000_000,
    )?;
    let findings = [&eip_finding, &nat_finding];
    let keys = [eip_resource.to_owned(), nat_resource.to_owned()];
    let view = report_view(&findings, &keys, observed_at)?;
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    let report = with_nat_inventory(
        &fixtures,
        &catalog()?,
        nat,
        false,
        ScopeOutcome::Complete,
        |inventory| {
            Ok(assess_report_batch_with_inventory(
                &index,
                &catalog()?,
                inventory,
                &[eip, nat],
                &view,
                &safe,
            )?)
        },
    )?;
    ensure_eq(report.decisions().len(), 2, "report caller keeps both IDs")?;
    let eip_subject = stable_resource_subject_id(&eip_resource);
    let nat_subject = stable_resource_subject_id(&nat_resource);
    ensure(
        report.decisions().iter().any(|decision| {
            decision.check() == Some(CheckId::UnassociatedElasticIp)
                && subject_of(decision) == Some(eip_subject)
                && decision.savings() == Some(50_000_000)
        }),
        "report caller binds the EIP finding and component to its ID",
    )?;
    ensure(
        report.decisions().iter().any(|decision| {
            decision.check() == Some(CheckId::NatWithoutRouteReferences)
                && subject_of(decision) == Some(nat_subject)
                && decision.savings() == Some(450_000_000)
        }),
        "inventory report binds NAT pricing to its route-table evidence",
    )?;
    ensure(
        report.savings_csv().contains(",0.005,USD,hourly,known\r\n")
            && report.savings_csv().contains(",0.045,USD,hourly,known\r\n"),
        "inventory-backed report publishes independently priced EIP and NAT savings",
    )?;
    let referenced_nat_report = with_nat_inventory(
        &fixtures,
        &catalog()?,
        nat,
        true,
        ScopeOutcome::Complete,
        |inventory| {
            Ok(assess_report_batch_with_inventory(
                &index,
                &catalog()?,
                inventory,
                &[nat],
                &view,
                &safe,
            )?)
        },
    )?;
    ensure(
        referenced_nat_report.decisions().is_empty()
            && referenced_nat_report.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "route-table reference rejects NAT without publishing savings",
    )?;
    let incomplete_nat_report = with_nat_inventory(
        &fixtures,
        &catalog()?,
        nat,
        false,
        ScopeOutcome::Partial,
        |inventory| {
            Ok(assess_report_batch_with_inventory(
                &index,
                &catalog()?,
                inventory,
                &[nat],
                &view,
                &safe,
            )?)
        },
    )?;
    ensure(
        incomplete_nat_report.decisions().iter().any(|decision| {
            matches!(
                decision,
                Decision::Unknown {
                    check: CheckId::NatWithoutRouteReferences,
                    reason: UnknownReason::MissingDependencyScope,
                }
            )
        }) && incomplete_nat_report.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "incomplete route-table enumeration rejects NAT without savings",
    )?;
    let adverse_nat = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: Some(0),
            ..nat.evidence
        },
        ..nat
    };
    let rejected_report = with_nat_inventory(
        &fixtures,
        &catalog()?,
        adverse_nat,
        false,
        ScopeOutcome::Complete,
        |inventory| {
            Ok(assess_report_batch_with_inventory(
                &index,
                &catalog()?,
                inventory,
                &[eip, adverse_nat],
                &view,
                &safe,
            )?)
        },
    )?;
    ensure_eq(
        rejected_report.decisions().len(),
        1,
        "report retains only the unaffected EIP decision",
    )?;
    let remaining_decisions = rejected_report.decisions();
    let only_decision = remaining_decisions
        .first()
        .ok_or("the unaffected EIP decision is absent")?;
    ensure_eq(
        only_decision.check(),
        Some(CheckId::UnassociatedElasticIp),
        "the only report decision belongs to the EIP ID",
    )?;
    ensure(
        remaining_decisions.iter().any(|decision| {
            decision.check() == Some(CheckId::UnassociatedElasticIp)
                && subject_of(decision) == Some(eip_subject)
                && decision.savings() == Some(50_000_000)
        }),
        "active NAT does not displace the independent EIP result",
    )?;
    ensure(
        rejected_report
            .savings_csv()
            .contains(",0.005,USD,hourly,known\r\n")
            && !rejected_report
                .savings_csv()
                .contains(",0.045,USD,hourly,known\r\n"),
        "adverse NAT emits no priced row and does not retain prior savings",
    )?;
    Ok(())
}

#[test]
fn valid_then_removed_then_recovered_never_leaves_a_stale_result() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::EIP")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let specs = all_specs();
    let valid = deployed(
        CheckId::UnassociatedElasticIp,
        SUBJECT,
        hygiene(CheckId::UnassociatedElasticIp),
        &resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    ensure(
        matches!(assess_deployed(&index, valid)?, Decision::Priced { .. }),
        "initial valid case",
    )?;
    let forged = DeployedNetwork {
        networking: NetworkingEvidence {
            at: PriceInstant::parse("2025-06-02T00:00:00Z")?,
            ..valid.networking
        },
        ..valid
    };
    let forged_decision = assess_deployed(&index, forged)?;
    ensure_eq(forged_decision.savings(), None, "forged instant savings")?;
    ensure_eq(
        forged_decision,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::PriceInstantMismatch,
        },
        "forged price instant after valid success",
    )?;
    let mismatched_interval = DeployedNetwork {
        evidence: Evidence {
            interval: Some(Interval {
                start_ms: 0,
                end_ms: 86_400_000,
            }),
            observed_at_ms: Some(86_400_000),
            ..valid.evidence
        },
        ..valid
    };
    ensure_eq(
        assess_deployed(&index, mismatched_interval)?,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::PriceInstantMismatch,
        },
        "1970 evidence interval with a 2025 price instant",
    )?;
    ensure(
        matches!(assess_deployed(&index, valid)?, Decision::Priced { .. }),
        "valid recovery after forged instant",
    )?;
    let removed = DeployedNetwork {
        evidence: Evidence {
            interval: None,
            ..valid.evidence
        },
        ..valid
    };
    let rejected = assess_deployed(&index, removed)?;
    ensure_eq(rejected.savings(), None, "removed evidence savings")?;
    ensure_eq(
        rejected,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::MissingInterval,
        },
        "evidence removed immediately after success",
    )?;
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            ..valid.evidence
        },
        ..valid
    };
    let active_decision = assess_deployed(&index, active)?;
    ensure_eq(active_decision.savings(), None, "active case savings")?;
    ensure_eq(
        active_decision,
        Decision::NoMatch,
        "active case after success",
    )?;
    let missing_scope = DeployedNetwork {
        evidence: Evidence {
            dependency_scope: None,
            ..valid.evidence
        },
        ..valid
    };
    ensure_eq(
        assess_deployed(&index, missing_scope)?,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::MissingDependencyScope,
        },
        "dependency scope removed after success",
    )?;
    ensure(
        matches!(assess_deployed(&index, valid)?, Decision::Priced { .. }),
        "recovery case",
    )?;

    for protection in [Protection::Protected, Protection::RetentionBlocked] {
        let protected = DeployedNetwork {
            evidence: Evidence {
                protection: Some(protection),
                ..valid.evidence
            },
            ..valid
        };
        let decision = assess_deployed(&index, protected)?;
        ensure(
            matches!(decision, Decision::Protected { .. }),
            "protection blocks match guidance",
        )?;
        ensure_eq(decision.savings(), None, "protected savings")?;
        ensure(
            !decision.cleanup_guidance_allowed(),
            "protected cleanup guidance",
        )?;
    }
    Ok(())
}

#[test]
fn lookback_interval_overflow_fails_closed() -> FixtureResult<()> {
    ensure(
        !interval_within_lookback(i64::MIN, i64::MAX, i64::MAX, 86_400_000),
        "overflowing interval fails closed",
    )?;
    Ok(())
}

#[test]
fn deployed_active_counterexample_never_prices_eip_or_nat() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let catalog = catalog()?;
    let specs = all_specs();
    let eip_resource = fixtures.resource("AWS::EC2::EIP")?;
    let nat_resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let mut runner = TestRunner::new(ProptestConfig {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0001),
        ..ProptestConfig::default()
    });
    runner
        .run(&(any::<bool>(), 1_u8..=4_u8), |(active, usage_hours)| {
            let billed_hours = i128::from(usage_hours)
                .checked_mul(HOUR_SCALE)
                .ok_or_else(|| TestCaseError::fail("generated billed hours overflow"))?;
            let hours_value = hours(&format!("{usage_hours}.0"))
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let eip_resources = [NetworkingResource {
                component: NetworkingComponent::PublicIpv4,
                hours: hours_value,
                shared_address: None,
            }];
            let nat_resources = [NetworkingResource {
                component: NetworkingComponent::NatGateway,
                hours: hours_value,
                shared_address: None,
            }];

            for (check, resource, resources, unit_rate) in [
                (
                    CheckId::UnassociatedElasticIp,
                    &eip_resource,
                    &eip_resources,
                    50_000_000_i128,
                ),
                (
                    CheckId::NatWithoutRouteReferences,
                    &nat_resource,
                    &nat_resources,
                    450_000_000_i128,
                ),
            ] {
                let mut evidence = hygiene(check);
                evidence.quantity = Some(billed_hours);
                evidence.active_counterexample = Some(active);
                let input = deployed(
                    check,
                    stable_resource_subject_id(resource),
                    evidence,
                    resource,
                    resources,
                    &specs,
                    fixtures.instant(),
                );
                let decision = if check == CheckId::NatWithoutRouteReferences && !active {
                    inventory_nat_decision(
                        &fixtures,
                        &index,
                        &catalog,
                        input,
                        false,
                        ScopeOutcome::Complete,
                    )
                    .map_err(|error| TestCaseError::fail(error.to_string()))?
                } else {
                    assess_deployed(&index, input)
                        .map_err(|error| TestCaseError::fail(error.to_string()))?
                };
                if active {
                    prop_assert_eq!(decision, Decision::NoMatch);
                    prop_assert_eq!(decision.savings(), None);
                    prop_assert!(!decision.cleanup_guidance_allowed());
                } else {
                    let expected =
                        unit_rate
                            .checked_mul(i128::from(usage_hours))
                            .ok_or_else(|| {
                                TestCaseError::fail("generated expected savings overflow")
                            })?;
                    prop_assert_eq!(decision.check(), Some(check));
                    prop_assert_eq!(decision.savings(), Some(expected));
                    prop_assert!(decision.cleanup_guidance_allowed());
                }
            }
            Ok(())
        })
        .map_err(|error| format!("generated deployed network case failed: {error}"))?;
    Ok(())
}

#[test]
fn price_binding_mismatch_is_unknown_not_a_negative_or_zero() -> FixtureResult<()> {
    let check = CheckId::UnassociatedElasticIp;
    let evidence = hygiene(check);
    let wrong_subject = PriceEvidence::Priced(PriceObservation {
        subject: Some(SUBJECT.checked_add(1).ok_or("subject fixture overflow")?),
        ..match priced(check, policy_for(check).threshold) {
            PriceEvidence::Priced(observation) => observation,
            PriceEvidence::Unpriced(_) | PriceEvidence::Missing => {
                return Err("fixture must be priced".into());
            }
        }
    });
    let decision = classify(check, evidence, wrong_subject);
    ensure_eq(decision.savings(), None, "mismatched price savings")?;
    ensure_eq(
        decision,
        Decision::Unknown {
            check,
            reason: UnknownReason::PriceEvidenceMismatch,
        },
        "price subject binding",
    )?;
    Ok(())
}
