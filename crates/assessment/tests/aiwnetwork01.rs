#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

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

#[derive(Debug)]
struct FixtureStepError {
    step: &'static str,
    detail: String,
}

impl std::fmt::Display for FixtureStepError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.step, self.detail)
    }
}

impl std::error::Error for FixtureStepError {}

fn fixture_step<T, E>(result: Result<T, E>, step: &'static str) -> FixtureResult<T>
where
    E: std::fmt::Display + 'static,
{
    result.map_err(|source| -> Box<dyn std::error::Error> {
        Box::new(FixtureStepError {
            step,
            detail: source.to_string(),
        })
    })
}

struct Fixtures {
    region: Region,
    instant: PriceInstant,
}

impl Fixtures {
    fn new() -> FixtureResult<Self> {
        Ok(Self {
            region: fixture_step(Region::parse("us-east-1"), "parse fixture region")?,
            instant: fixture_step(
                PriceInstant::parse("2025-06-01T00:00:00Z"),
                "parse fixture price instant",
            )?,
        })
    }

    fn resource(&self, kind: &str) -> FixtureResult<ResourceKey> {
        Ok(ResourceKey {
            account: fixture_step(AccountId::parse("123456789012"), "parse fixture account ID")?,
            region: self.region.clone(),
            kind: fixture_step(Kind::parse(kind), "parse fixture resource kind")?,
            id: fixture_step(ResourceId::parse("net-prod"), "parse fixture resource ID")?,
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
        let offers = fixture_step(
            serde_json::to_vec(&serde_json::json!({
                "formatVersion": "v1.0",
                "publicationDate": "2026-03-01T00:00:00Z",
                "products": products,
                "terms": {"OnDemand": terms}
            })),
            "encode fixture price index",
        )?;
        fixture_step(
            ingest_offer_file(
                inventory_fleet_core::Partition::Aws,
                self.region.clone(),
                &offers,
            ),
            "ingest fixture price index",
        )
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
    fixture_step(DecimalScaled::parse(value), "parse fixture quantity")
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
    fixture_step(
        RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog")),
        "load fixture API catalog",
    )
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
    let mut route_table = fixture_step(
        fixtures.resource(ROUTE_TABLE_KIND),
        "build route-table fixture resource",
    )?;
    route_table.id = fixture_step(
        ResourceId::parse("rtb-network-fixture"),
        "parse route-table fixture ID",
    )?;
    let nat_observation = fixture_step(
        empty_observation(nat.clone()),
        "encode NAT fixture observation",
    )?;
    let route_observation = fixture_step(
        route_table_observation(&route_table, nat.id.as_str(), route_to_nat, catalog),
        "encode route-table fixture observation",
    )?;
    let observations = [nat_observation, route_observation];
    let mut entries = observations
        .iter()
        .map(|observation| EndpointEvidence::new(observation, &[]))
        .collect::<Vec<_>>();
    entries.sort_unstable_by_key(EndpointEvidence::endpoint);
    let nat_scope = fixture_step(scope_key("DescribeNatGateways"), "encode NAT scope key")?;
    let route_scope = fixture_step(
        scope_key("DescribeRouteTables"),
        "encode route-table scope key",
    )?;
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
            resource: fixture_step(u32::try_from(position), "index network inventory member")?,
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
        resource_count: fixture_step(
            u32::try_from(entries.len()),
            "count network inventory resources",
        )?,
        scopes: authority_scopes,
        parent_links: Vec::new(),
        retirement_members,
    };
    let operations = ["DescribeNatGateways", "DescribeRouteTables"];
    let identity = fixture_step(
        SweepIdentity::new(SweepIdentityInput {
            partition: Partition::Aws,
            accounts: vec![fixture_step(
                AccountId::parse("123456789012"),
                "parse inventory sweep account",
            )?],
            regions: vec![fixture_step(
                Region::parse(REGION),
                "parse inventory sweep region",
            )?],
            services: vec![fixture_step(
                ServiceId::parse("ec2"),
                "parse inventory sweep service",
            )?],
            operations: operations
                .iter()
                .map(|operation| {
                    fixture_step(
                        OperationId::parse(operation),
                        "parse inventory sweep operation",
                    )
                })
                .collect::<Result<Vec<_>, _>>()?,
            mode: SweepMode::Full,
            started_at: fixture_step(EpochMillis::new(0), "build sweep start time")?,
            finished_at: fixture_step(EpochMillis::new(1), "build sweep finish time")?,
            completion: if route_outcome == ScopeOutcome::Complete {
                SweepCompletion::Complete
            } else {
                SweepCompletion::Incomplete
            },
            sweep_id: fixture_step(
                ResourceId::parse("network-inventory"),
                "parse fixture sweep ID",
            )?,
        }),
        "build inventory sweep identity",
    )?;
    let coverage = fixture_step(
        operations
            .iter()
            .map(|operation| {
                Ok(ScopeCoverage::new(
                    fixture_step(
                        AccountId::parse("123456789012"),
                        "parse inventory coverage account",
                    )?,
                    fixture_step(Region::parse(REGION), "parse inventory coverage region")?,
                    fixture_step(ServiceId::parse("ec2"), "parse inventory coverage service")?,
                    fixture_step(
                        OperationId::parse(operation),
                        "parse inventory coverage operation",
                    )?,
                    if *operation == "DescribeRouteTables" {
                        route_outcome
                    } else {
                        ScopeOutcome::Complete
                    },
                ))
            })
            .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>(),
        "build inventory scope coverage",
    )?;
    let sweep = fixture_step(
        SweepSnapshot::new(identity, coverage),
        "build inventory sweep snapshot",
    )?;
    let snapshot = fixture_step(
        network_inventory_snapshot(&entries, &authority, &sweep, catalog.source_digest()),
        "encode network inventory snapshot",
    )?;
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, catalog);
    let inventory = fixture_step(
        CompleteInventory::open(&expected, catalog, &snapshot, &entries),
        "open complete network inventory",
    )?;
    fixture_step(
        assess(&inventory),
        "run network inventory assessment callback",
    )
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
            let direct = fixture_step(
                assess_deployed_with_inventory(index, catalog, inventory, input),
                "resolve inventory-backed NAT price lookup",
            )?;
            let decisions = fixture_step(
                assess_batch_with_inventory(index, catalog, inventory, &[input]),
                "price NAT in inventory batch lookup",
            )?;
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
    let mut builder = fixture_step(
        RecordBuilder::new(4096, 16, 4),
        "allocate empty observation record",
    )?;
    fixture_step(builder.begin_map(None), "begin empty observation record")?;
    fixture_step(builder.end(), "finish empty observation record")?;
    let record = fixture_step(builder.finish(), "encode empty observation record")?;
    fixture_step(
        Observation::new(resource, record, &Exclusions::none(), None),
        "build empty resource observation",
    )
}

fn route_table_observation(
    resource: &ResourceKey,
    nat_id: &str,
    route_to_nat: bool,
    catalog: &RuntimeCatalog<'_>,
) -> Result<Observation, Box<dyn std::error::Error>> {
    let field = |name: &str| -> Result<FieldId, Box<dyn std::error::Error>> {
        fixture_step(
            catalog.catalog().field_id(name),
            "resolve route-table fixture field",
        )?
        .ok_or_else(|| format!("catalog field absent: {name}").into())
    };
    let mut builder = fixture_step(
        RecordBuilder::new(16_384, 64, 8),
        "allocate route-table observation record",
    )?;
    fixture_step(
        builder.begin_map(None),
        "begin route-table observation record",
    )?;
    fixture_step(
        builder.scalar(
            Some(KeyRef::Field(field("RouteTableId")?)),
            ValueRef::Text(resource.id.as_str()),
        ),
        "encode route-table ID",
    )?;
    fixture_step(
        builder.scalar(
            Some(KeyRef::Field(field("VpcId")?)),
            ValueRef::Text("vpc-network-fixture"),
        ),
        "encode route-table VPC ID",
    )?;
    fixture_step(
        builder.begin_list(Some(KeyRef::Field(field("Routes")?))),
        "begin route-table routes",
    )?;
    if route_to_nat {
        fixture_step(builder.begin_map(None), "begin NAT route entry")?;
        fixture_step(
            builder.scalar(
                Some(KeyRef::Field(field("DestinationCidrBlock")?)),
                ValueRef::Text("0.0.0.0/0"),
            ),
            "encode NAT route destination",
        )?;
        fixture_step(
            builder.scalar(
                Some(KeyRef::Field(field("NatGatewayId")?)),
                ValueRef::Text(nat_id),
            ),
            "encode NAT route target",
        )?;
        fixture_step(builder.end(), "finish NAT route entry")?;
    }
    fixture_step(builder.end(), "finish route-table route list")?;
    fixture_step(builder.end(), "finish route-table record")?;
    let record = fixture_step(builder.finish(), "encode route-table record")?;
    fixture_step(
        Observation::new(resource.clone(), record, &Exclusions::none(), None),
        "build route-table resource observation",
    )
}

fn scope_key(operation: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let scope = fixture_step(
        ScopeKey::new(
            fixture_step(
                AccountId::parse("123456789012"),
                "parse fixture scope account",
            )?,
            fixture_step(Region::parse(REGION), "parse fixture scope region")?,
            fixture_step(ServiceId::parse("ec2"), "parse fixture scope service")?,
            fixture_step(
                OperationId::parse(operation),
                "parse fixture scope operation",
            )?,
            None,
        ),
        "build fixture scope key",
    )?;
    fixture_step(
        inventory_core::inventory::page_charge::encode_scope_key(&scope),
        "encode fixture scope key",
    )
}

fn network_inventory_snapshot(
    entries: &[EndpointEvidence<'_>],
    authority: &AuthoritySnapshot<'_>,
    sweep: &SweepSnapshot,
    digest: &[u8; 32],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut records = Vec::new();
    fixture_step(
        EndpointEvidenceSet::encode_records(
            entries,
            RecordOutcome::Complete,
            &mut minicbor::Encoder::new(&mut records),
        ),
        "encode network inventory endpoint records",
    )?;
    let authority_bytes = fixture_step(authority.encode(), "encode network inventory authority")?;
    let sweep_bytes = fixture_step(sweep.to_bytes(), "encode network inventory sweep")?;
    let edges = fixture_step(
        ReferenceSection::new(Vec::new()),
        "build network inventory reference section",
    )?;
    let inner_edges = fixture_step(
        edges.encode_to_vec(),
        "encode network inventory reference section",
    )?;
    let mut identity = Vec::new();
    fixture_step(
        minicbor::Encoder::new(&mut identity)
            .array(3)
            .and_then(|encoder| encoder.u8(1))
            .and_then(|encoder| encoder.u8(0))
            .and_then(|encoder| encoder.bytes(digest)),
        "encode network inventory identity",
    )?;
    let payloads = [
        identity,
        sweep_bytes,
        vec![0x80],
        vec![0x80],
        inner_edges,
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
        fixture_step(
            u32::try_from(authority.scopes.len()),
            "count inventory authority scopes",
        )?,
        fixture_step(
            u32::try_from(entries.len()),
            "count inventory endpoint records",
        )?,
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
                length: fixture_step(
                    u64::try_from(payload.len()),
                    "measure network snapshot section",
                )?,
                digest: Sha256::digest(payload).into(),
            });
            offset = fixture_step(
                offset
                    .checked_add(fixture_step(
                        u64::try_from(payload.len()),
                        "measure network snapshot section",
                    )?)
                    .ok_or("network snapshot section offset overflow"),
                "advance network snapshot section offset",
            )?;
        }
        let directory = fixture_step(
            SectionDirectory::build(0x7f, frames, offset),
            "build network snapshot directory",
        )?;
        let header = fixture_step(directory.encode(), "encode network snapshot directory")?;
        if fixture_step(
            u64::try_from(header.len()),
            "measure network snapshot directory",
        )? == directory_length
        {
            let mut file = header;
            for payload in payloads {
                file.extend_from_slice(&payload);
            }
            return Ok(file);
        }
        directory_length = fixture_step(
            u64::try_from(header.len()),
            "measure network snapshot directory",
        )?;
    }
    Err("network inventory directory did not converge".into())
}

fn report_view<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
    observed_at_ms: u64,
) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
    let mut coverage = Vec::new();
    fixture_step(
        coverage.try_reserve_exact(keys.len()),
        "reserve network report resource coverage",
    )?;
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
    fixture_step(
        bindings.try_reserve_exact(findings.len()),
        "reserve network report finding bindings",
    )?;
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
    fixture_step(
        builder.add_section_with_finding_resources(
            SectionInput {
                id: "network",
                status: SectionStatus::Complete,
                findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible: fixture_step(
                        u32::try_from(keys.len()),
                        "count eligible network report resources",
                    )?,
                    observed: fixture_step(
                        u32::try_from(keys.len()),
                        "count observed network report resources",
                    )?,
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
        ),
        "add network report section and findings",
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
    let envelope = fixture_step(
        Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: fixture_step(
                EvidenceContext::known(Eligibility::Eligible, scope.as_bytes()),
                "build network finding eligibility context",
            )?,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross {
                usd_micros: fixture_step(
                    u64::try_from(amount / 10_000),
                    "convert network finding amount",
                )?,
            },
        }),
        "build network finding envelope",
    )?;
    let rule = stable_id(check);
    fixture_step(
        Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: rule.as_bytes(),
            rule_version: b"1",
            subject_key: key.id.as_str().as_bytes(),
            evidence_source: NETWORK_EVIDENCE_SOURCE,
            evidence_reference: EvidenceReference::from_bytes(*key.digest().as_bytes()),
            period: observed_at_ms,
            envelope,
        }),
        "build network finding",
    )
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
    let fixtures = fixture_step(Fixtures::new(), "create real-caller fixtures")?;
    let index = fixture_step(fixtures.index(), "ingest real-caller price index")?;
    let specs = all_specs();

    let eip_resource = fixture_step(
        fixtures.resource("AWS::EC2::EIP"),
        "build real-caller EIP resource",
    )?;
    let eip_resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: fixture_step(hours("1"), "parse real-caller EIP hours")?,
        shared_address: None,
    }];
    let eip = fixture_step(
        assess_deployed(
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
        ),
        "price real-caller EIP decision",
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

    let mut nat_resource = fixture_step(
        fixtures.resource("AWS::EC2::NatGateway"),
        "build real-caller NAT resource",
    )?;
    nat_resource.id = fixture_step(
        ResourceId::parse("nat-prod"),
        "parse real-caller NAT resource ID",
    )?;
    let nat_resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: fixture_step(hours("1"), "parse real-caller NAT hours")?,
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
    let direct_nat = fixture_step(
        assess_deployed(&index, nat_input),
        "assess direct NAT real-caller decision",
    )?;
    ensure_eq(
        direct_nat,
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::MissingDependencyScope,
        },
        "caller-supplied zero route count is not inventory evidence",
    )?;
    ensure_eq(direct_nat.savings(), None, "unbound NAT has no savings")?;
    let nat = fixture_step(
        inventory_nat_decision(
            &fixtures,
            &index,
            &fixture_step(catalog(), "load real-caller NAT catalog")?,
            nat_input,
            false,
            ScopeOutcome::Complete,
        ),
        "assess real-caller NAT with complete route inventory",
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

    let mut other_resource = fixture_step(
        fixtures.resource("AWS::EC2::NatGateway"),
        "build mismatched NAT resource",
    )?;
    other_resource.id = fixture_step(
        ResourceId::parse("nat-other"),
        "parse mismatched NAT resource ID",
    )?;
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
    let mismatch_decision = fixture_step(
        assess_deployed(&index, mismatched_resource),
        "resolve mismatched NAT price input",
    )?;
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
    let missing_nat_decision = fixture_step(
        assess_deployed(&index, missing_nat_routes),
        "resolve missing-route NAT price input",
    )?;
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
        fixture_step(
            assess_deployed(&index, nat_input),
            "resolve unbound NAT price input",
        )?,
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
    let active_nat_decision = fixture_step(
        assess_deployed(&index, active_nat),
        "resolve active NAT price input",
    )?;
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
    let active_nat_missing_scope = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: None,
            dependency_scope: None,
            ..nat_input.evidence
        },
        ..nat_input
    };
    ensure_eq(
        fixture_step(
            assess_deployed(&index, active_nat_missing_scope),
            "resolve active NAT with missing dependency scope",
        )?,
        Decision::NoMatch,
        "active NAT counterexample precedes missing dependency scope",
    )?;
    ensure(
        matches!(
            assess_batch(&index, &[nat_input, active_nat]),
            Err(NetworkConsumerError::ConflictingEvidence { .. })
        ),
        "active NAT conflicting with the valid row rejects the whole batch",
    )?;
    let referenced_nat = fixture_step(
        inventory_nat_decision(
            &fixtures,
            &index,
            &fixture_step(catalog(), "load referenced-NAT inventory catalog")?,
            nat_input,
            true,
            ScopeOutcome::Complete,
        ),
        "resolve NAT with a route reference",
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
        fixture_step(
            inventory_nat_decision(
                &fixtures,
                &index,
                &fixture_step(catalog(), "load active-NAT inventory catalog")?,
                active_nat_with_inventory,
                false,
                ScopeOutcome::Complete,
            ),
            "resolve active NAT through complete inventory",
        )?,
        Decision::NoMatch,
        "inventory consumer rejects an active NAT counterexample",
    )?;
    let incomplete_nat = fixture_step(
        inventory_nat_decision(
            &fixtures,
            &index,
            &fixture_step(catalog(), "load incomplete-NAT inventory catalog")?,
            nat_input,
            false,
            ScopeOutcome::Partial,
        ),
        "resolve NAT through partial route inventory",
    )?;
    let active_incomplete_nat = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: None,
            dependency_scope: Some(DependencyScope::Partial),
            ..nat_input.evidence
        },
        ..nat_input
    };
    ensure_eq(
        fixture_step(
            inventory_nat_decision(
                &fixtures,
                &index,
                &fixture_step(catalog(), "load active incomplete-NAT inventory catalog")?,
                active_incomplete_nat,
                false,
                ScopeOutcome::Partial,
            ),
            "resolve active NAT through partial route inventory",
        )?,
        Decision::NoMatch,
        "active NAT counterexample remains decisive with incomplete route scope",
    )?;
    ensure_eq(
        incomplete_nat,
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::IncompleteDependencyScope,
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
    let fixtures = fixture_step(Fixtures::new(), "create explicit-unpriced fixtures")?;
    let index = fixture_step(fixtures.index(), "ingest explicit-unpriced price index")?;
    let resource = fixture_step(
        fixtures.resource("AWS::EC2::EIP"),
        "build explicit-unpriced EIP resource",
    )?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: fixture_step(hours("1"), "parse explicit-unpriced EIP hours")?,
        shared_address: None,
    }];
    let mut specs = all_specs();
    let eip_spec = specs.first_mut().ok_or("EIP rate fixture is absent")?;
    eip_spec.sku = "MISSING-EIP-SKU";
    eip_spec.dimension_code = "MISSING-EIP-RATE";
    let decision = fixture_step(
        assess_deployed(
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
        ),
        "resolve explicit-unpriced EIP price lookup",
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
    let active_partial_nat = Evidence {
        dependency_scope: Some(DependencyScope::Partial),
        active_counterexample: Some(true),
        ..hygiene(CheckId::NatWithoutRouteReferences)
    };
    ensure_eq(
        classify(
            CheckId::NatWithoutRouteReferences,
            active_partial_nat,
            priced(
                CheckId::NatWithoutRouteReferences,
                policy_for(CheckId::NatWithoutRouteReferences).threshold,
            ),
        ),
        Decision::NoMatch,
        "active NAT counterexample defeats incomplete route scope",
    )?;
    ensure_eq(
        classify(
            CheckId::NatWithoutRouteReferences,
            Evidence {
                dependency_scope: None,
                active_counterexample: Some(true),
                ..hygiene(CheckId::NatWithoutRouteReferences)
            },
            PriceEvidence::Missing,
        ),
        Decision::NoMatch,
        "active NAT counterexample precedes missing dependency scope",
    )?;
    ensure_eq(
        classify(
            CheckId::NatWithoutRouteReferences,
            Evidence {
                dependency_scope: None,
                active_counterexample: Some(false),
                ..hygiene(CheckId::NatWithoutRouteReferences)
            },
            PriceEvidence::Missing,
        ),
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::MissingDependencyScope,
        },
        "no active NAT counterexample leaves missing dependency scope unknown",
    )?;
    ensure_eq(
        classify(
            CheckId::NatWithoutRouteReferences,
            Evidence {
                dependency_scope: Some(DependencyScope::Partial),
                ..hygiene(CheckId::NatWithoutRouteReferences)
            },
            PriceEvidence::Missing,
        ),
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::IncompleteDependencyScope,
        },
        "missing active evidence leaves incomplete NAT scope unknown",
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
        let below_threshold = fixture_step(
            threshold.checked_sub(1).ok_or("threshold underflow"),
            "build below-threshold amount",
        )?;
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
        let above_threshold = fixture_step(
            threshold.checked_add(1).ok_or("threshold overflow"),
            "build above-threshold amount",
        )?;
        ensure_eq(
            classify(check, evidence, priced(check, above_threshold)).savings(),
            Some(above_threshold),
            "above threshold matches",
        )?;
    }

    let fixtures = fixture_step(Fixtures::new(), "create mismatch and duplicate fixtures")?;
    let index = fixture_step(
        fixtures.index(),
        "ingest mismatch and duplicate price index",
    )?;
    let resource = fixture_step(
        fixtures.resource("AWS::EC2::EIP"),
        "build primary mismatch EIP resource",
    )?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: fixture_step(hours("1"), "parse mismatch EIP hours")?,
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
    let mut other_resource = fixture_step(
        fixtures.resource("AWS::EC2::EIP"),
        "build conflicting EIP resource",
    )?;
    other_resource.id = fixture_step(ResourceId::parse("net-other"), "parse conflicting EIP ID")?;
    let mismatched_resource = DeployedNetwork {
        subject_resource: &other_resource,
        networking: networking_evidence(&other_resource, &resources, &specs, fixtures.instant()),
        ..input
    };
    let mismatch_decision = fixture_step(
        assess_deployed(&index, mismatched_resource),
        "resolve mismatched EIP price input",
    )?;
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
    let duplicate = fixture_step(
        assess_batch(&index, &[input, input]),
        "price duplicate EIP batch",
    )?;
    ensure_eq(duplicate.len(), 1, "exact duplicate deduplication")?;

    let conflicting_quantity = fixture_step(
        HOUR_SCALE
            .checked_mul(2)
            .ok_or("conflicting EIP quantity overflow"),
        "build conflicting EIP quantity",
    )?;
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

    let mut later_resource = fixture_step(
        fixtures.resource("AWS::EC2::EIP"),
        "build later EIP resource",
    )?;
    later_resource.id = fixture_step(ResourceId::parse("net-later"), "parse later EIP ID")?;
    let later_subject = stable_resource_subject_id(&later_resource);
    let mismatched_subject = DeployedNetwork {
        subject_id: stable_resource_subject_id(&resource) ^ 1,
        ..input
    };
    let subject_mismatch = fixture_step(
        assess_deployed(&index, mismatched_subject),
        "resolve mismatched EIP caller subject",
    )?;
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
    let mismatched_subject_decision = fixture_step(
        assess_deployed(&index, mismatched_subject_for_later_resource),
        "resolve cross-resource EIP caller subject",
    )?;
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
    let identity_mismatch = fixture_step(
        assess_deployed(&index, mismatched_resource_identity),
        "resolve mismatched resource identity price input",
    )?;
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
    let evidence_mismatch = fixture_step(
        assess_deployed(&index, mismatched_evidence),
        "resolve missing resource identity price input",
    )?;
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
    let forward = fixture_step(
        assess_batch(&index, &[input, later]),
        "price forward EIP batch order",
    )?;
    let reverse = fixture_step(
        assess_batch(&index, &[later, input]),
        "price reverse EIP batch order",
    )?;
    ensure_eq(&forward, &reverse, "batch reordering")?;
    ensure_eq(forward.len(), 2, "exactly two batch results were expected")?;
    let (first, second) = forward
        .as_slice()
        .split_first()
        .ok_or("two batch results were expected")?;
    let resolved_second = second.first().ok_or("two batch results were expected")?;
    let first_subject = subject_of(first).ok_or("first batch decision has no subject")?;
    let second_subject =
        subject_of(resolved_second).ok_or("second batch decision has no subject")?;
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
    let fixtures = fixture_step(Fixtures::new(), "create EIP report publication fixtures")?;
    let index = fixture_step(fixtures.index(), "ingest EIP report price index")?;
    let specs = all_specs();
    let resource = fixture_step(
        fixtures.resource("AWS::EC2::EIP"),
        "build EIP report resource",
    )?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: fixture_step(hours("1"), "parse EIP report hours")?,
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
    let observed_at = fixture_step(
        u64::try_from(INTERVAL.end_ms),
        "convert EIP report observation time",
    )?;
    let finding = fixture_step(
        network_finding(
            &resource,
            CheckId::UnassociatedElasticIp,
            observed_at,
            50_000_000,
        ),
        "build EIP report finding",
    )?;
    let findings = [&finding];
    let keys = [resource.to_owned()];
    let view = fixture_step(
        report_view(&findings, &keys, observed_at),
        "build EIP report view",
    )?;
    let safe = fixture_step(
        share_view(
            &view,
            &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
        ),
        "build EIP safe report",
    )?;
    let valid_report = fixture_step(
        assess_report_batch(&index, &[input], &view, &safe),
        "price and publish valid EIP report",
    )?;
    ensure(
        valid_report
            .savings_csv()
            .contains(",3.65,USD,monthly,known\r\n"),
        "valid EIP first publishes its priced result",
    )?;
    ensure(
        valid_report
            .decisions()
            .first()
            .is_some_and(Decision::cleanup_guidance_allowed),
        "valid EIP cleanup guidance is available for review",
    )?;
    ensure(
        valid_report.decisions().iter().any(|decision| {
            decision.check() == Some(CheckId::UnassociatedElasticIp)
                && subject_of(decision) == Some(stable_resource_subject_id(&resource))
                && decision.savings() == Some(50_000_000)
        }),
        "typed EIP report binds priced savings to its resource identity",
    )?;
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            ..input.evidence
        },
        ..input
    };
    let rejected = fixture_step(
        assess_report_batch(&index, &[active], &view, &safe),
        "reject active EIP report savings",
    )?;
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
        let report = fixture_step(
            assess_report_batch(&index, &[protected], &view, &safe),
            "publish protected EIP report decision",
        )?;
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
    let next_active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            ..input.evidence
        },
        ..input
    };
    let next_rejected = fixture_step(
        assess_report_batch(&index, &[next_active], &view, &safe),
        "reject active EIP after-success report savings",
    )?;
    ensure(
        next_rejected.decisions().is_empty(),
        "active EIP after success publishes no stale result",
    )?;
    ensure(
        next_rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "active EIP after success publishes no savings",
    )?;
    ensure(
        matches!(
            assess_report_batch(&index, &[input, next_active], &view, &safe),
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
    let fixtures = fixture_step(Fixtures::new(), "create NAT report fixtures")?;
    let index = fixture_step(fixtures.index(), "ingest NAT report price index")?;
    let specs = all_specs();
    let resource = fixture_step(
        fixtures.resource("AWS::EC2::NatGateway"),
        "build NAT report resource",
    )?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: fixture_step(hours("1"), "parse NAT report hours")?,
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
    let observed_at = fixture_step(
        u64::try_from(INTERVAL.end_ms),
        "convert NAT report observation time",
    )?;
    let finding = fixture_step(
        network_finding(
            &resource,
            CheckId::NatWithoutRouteReferences,
            observed_at,
            450_000_000,
        ),
        "build NAT report finding",
    )?;
    let findings = [&finding];
    let keys = [resource.to_owned()];
    let view = fixture_step(
        report_view(&findings, &keys, observed_at),
        "build NAT report view",
    )?;
    let safe = fixture_step(
        share_view(
            &view,
            &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
        ),
        "redact NAT report view",
    )?;
    let valid_report = fixture_step(
        with_nat_inventory(
            &fixtures,
            &fixture_step(catalog(), "load catalog for complete NAT report")?,
            input,
            false,
            ScopeOutcome::Complete,
            |inventory| {
                let catalog = fixture_step(
                    catalog(),
                    "load catalog for complete NAT report price lookup",
                )?;
                fixture_step(
                    assess_report_batch_with_inventory(
                        &index,
                        &catalog,
                        inventory,
                        &[input],
                        &view,
                        &safe,
                    ),
                    "resolve complete NAT report price and findings",
                )
            },
        ),
        "assess complete route-free NAT report",
    )?;
    ensure(
        valid_report
            .savings_csv()
            .contains(",32.85,USD,monthly,known\r\n"),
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
    let unbound_report = fixture_step(
        assess_report_batch(&index, &[input], &view, &safe),
        "assess unbound NAT report price lookup",
    )?;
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
    let scope_rejected = fixture_step(
        assess_report_batch(&index, &[missing_scope], &view, &safe),
        "assess missing-scope NAT report price lookup",
    )?;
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
    let rejected = fixture_step(
        with_nat_inventory(
            &fixtures,
            &fixture_step(catalog(), "load catalog for active NAT report")?,
            active,
            false,
            ScopeOutcome::Complete,
            |inventory| {
                let catalog =
                    fixture_step(catalog(), "load catalog for active NAT report price lookup")?;
                fixture_step(
                    assess_report_batch_with_inventory(
                        &index,
                        &catalog,
                        inventory,
                        &[active],
                        &view,
                        &safe,
                    ),
                    "resolve active NAT report pricing",
                )
            },
        ),
        "assess active NAT report",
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
        let report = fixture_step(
            with_nat_inventory(
                &fixtures,
                &fixture_step(catalog(), "load catalog for protected NAT report")?,
                protected,
                false,
                ScopeOutcome::Complete,
                |inventory| {
                    let catalog = fixture_step(
                        catalog(),
                        "load catalog for protected NAT report price lookup",
                    )?;
                    fixture_step(
                        assess_report_batch_with_inventory(
                            &index,
                            &catalog,
                            inventory,
                            &[protected],
                            &view,
                            &safe,
                        ),
                        "resolve protected NAT report pricing",
                    )
                },
            ),
            "assess protected NAT report",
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
    let next_active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: Some(0),
            ..input.evidence
        },
        ..input
    };
    let next_rejected = fixture_step(
        with_nat_inventory(
            &fixtures,
            &fixture_step(catalog(), "load catalog for active NAT after success")?,
            next_active,
            false,
            ScopeOutcome::Complete,
            |inventory| {
                let catalog = fixture_step(
                    catalog(),
                    "load catalog for active NAT after-success price lookup",
                )?;
                fixture_step(
                    assess_report_batch_with_inventory(
                        &index,
                        &catalog,
                        inventory,
                        &[next_active],
                        &view,
                        &safe,
                    ),
                    "resolve active NAT after-success report pricing",
                )
            },
        ),
        "assess active NAT after prior success",
    )?;
    ensure(
        next_rejected.decisions().is_empty(),
        "active NAT after success publishes no stale result",
    )?;
    ensure(
        next_rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "active NAT after success publishes no savings",
    )?;
    let conflicting_catalog = fixture_step(catalog(), "load catalog for conflicting NAT report")?;
    let conflicting_result = with_nat_inventory(
        &fixtures,
        &conflicting_catalog,
        input,
        false,
        ScopeOutcome::Complete,
        |inventory| {
            Ok(assess_report_batch_with_inventory(
                &index,
                &conflicting_catalog,
                inventory,
                &[input, next_active],
                &view,
                &safe,
            ))
        },
    );
    ensure(
        matches!(
            fixture_step(
                conflicting_result,
                "build inventory for conflicting NAT report"
            )?,
            Err(NetworkReportError::Assessment(
                NetworkConsumerError::ConflictingEvidence { .. }
            ))
        ),
        "active NAT conflicting with a valid report row blocks publication",
    )?;
    Ok(())
}

#[test]
fn batch_keeps_the_two_ids_independent_without_double_counting() -> FixtureResult<()> {
    let fixtures = fixture_step(Fixtures::new(), "create independent-ID report fixtures")?;
    let index = fixture_step(fixtures.index(), "ingest independent-ID report price index")?;
    let specs = all_specs();
    let eip_resource = fixture_step(
        fixtures.resource("AWS::EC2::EIP"),
        "build independent-ID EIP resource",
    )?;
    let eip_resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: fixture_step(hours("1"), "parse independent-ID EIP hours")?,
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
    let mut nat_resource = fixture_step(
        fixtures.resource("AWS::EC2::NatGateway"),
        "build independent-ID NAT resource",
    )?;
    nat_resource.id = fixture_step(
        ResourceId::parse("nat-prod"),
        "parse independent-ID NAT resource ID",
    )?;
    let nat_resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: fixture_step(hours("1"), "parse independent-ID NAT hours")?,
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
    let decisions = fixture_step(
        assess_batch(&index, &[eip, nat, eip, nat]),
        "price independent-ID batch inputs",
    )?;
    ensure_eq(decisions.len(), 2, "one item per subject and ID")?;
    let eip_decision = decisions
        .iter()
        .find(|decision| decision.check() == Some(CheckId::UnassociatedElasticIp))
        .ok_or("EIP decision was expected")?;
    let nat_decision = decisions
        .iter()
        .find(|decision| decision.check() == Some(CheckId::NatWithoutRouteReferences))
        .ok_or("NAT decision was expected")?;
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
    let observed_at = fixture_step(
        u64::try_from(INTERVAL.end_ms),
        "convert independent-ID report observation time",
    )?;
    let eip_finding = fixture_step(
        network_finding(
            &eip_resource,
            CheckId::UnassociatedElasticIp,
            observed_at,
            50_000_000,
        ),
        "build independent-ID EIP report finding",
    )?;
    let nat_finding = fixture_step(
        network_finding(
            &nat_resource,
            CheckId::NatWithoutRouteReferences,
            observed_at,
            450_000_000,
        ),
        "build independent-ID NAT report finding",
    )?;
    let findings = [&eip_finding, &nat_finding];
    let keys = [eip_resource.to_owned(), nat_resource.to_owned()];
    let view = fixture_step(
        report_view(&findings, &keys, observed_at),
        "build independent-ID report view",
    )?;
    let safe = fixture_step(
        share_view(
            &view,
            &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
        ),
        "redact independent-ID report view",
    )?;
    let report = fixture_step(
        with_nat_inventory(
            &fixtures,
            &fixture_step(catalog(), "load independent-ID report catalog")?,
            nat,
            false,
            ScopeOutcome::Complete,
            |inventory| {
                let catalog = fixture_step(
                    catalog(),
                    "load catalog for independent-ID report price lookup",
                )?;
                fixture_step(
                    assess_report_batch_with_inventory(
                        &index,
                        &catalog,
                        inventory,
                        &[eip, nat],
                        &view,
                        &safe,
                    ),
                    "resolve prices and bind independent-ID report findings",
                )
            },
        ),
        "assess independent-ID report with complete route inventory",
    )?;
    ensure_eq(report.decisions().len(), 2, "report caller keeps both IDs")?;
    let next_eip_subject = stable_resource_subject_id(&eip_resource);
    let nat_subject = stable_resource_subject_id(&nat_resource);
    ensure(
        report.decisions().iter().any(|decision| {
            decision.check() == Some(CheckId::UnassociatedElasticIp)
                && subject_of(decision) == Some(next_eip_subject)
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
        report.savings_csv().contains(",3.65,USD,monthly,known\r\n")
            && report
                .savings_csv()
                .contains(",32.85,USD,monthly,known\r\n"),
        "inventory-backed report publishes independently priced EIP and NAT savings",
    )?;
    let referenced_nat_report = fixture_step(
        with_nat_inventory(
            &fixtures,
            &fixture_step(catalog(), "load referenced-NAT report catalog")?,
            nat,
            true,
            ScopeOutcome::Complete,
            |inventory| {
                let catalog =
                    fixture_step(catalog(), "load catalog for referenced-NAT report lookup")?;
                fixture_step(
                    assess_report_batch_with_inventory(
                        &index,
                        &catalog,
                        inventory,
                        &[nat],
                        &view,
                        &safe,
                    ),
                    "price and bind referenced-NAT report finding",
                )
            },
        ),
        "assess referenced NAT report",
    )?;
    ensure(
        referenced_nat_report.decisions().is_empty()
            && referenced_nat_report.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "route-table reference rejects NAT without publishing savings",
    )?;
    let incomplete_nat_report = fixture_step(
        with_nat_inventory(
            &fixtures,
            &fixture_step(catalog(), "load incomplete-NAT report catalog")?,
            nat,
            false,
            ScopeOutcome::Partial,
            |inventory| {
                let catalog =
                    fixture_step(catalog(), "load catalog for incomplete-NAT report lookup")?;
                fixture_step(
                    assess_report_batch_with_inventory(
                        &index,
                        &catalog,
                        inventory,
                        &[nat],
                        &view,
                        &safe,
                    ),
                    "price and bind incomplete-NAT report finding",
                )
            },
        ),
        "assess incomplete NAT report",
    )?;
    let active_incomplete_nat = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: None,
            dependency_scope: Some(DependencyScope::Partial),
            ..nat.evidence
        },
        ..nat
    };
    ensure(
        incomplete_nat_report.decisions().iter().any(|decision| {
            matches!(
                decision,
                Decision::Unknown {
                    check: CheckId::NatWithoutRouteReferences,
                    reason: UnknownReason::IncompleteDependencyScope,
                }
            )
        }) && incomplete_nat_report.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "incomplete route-table enumeration rejects NAT without savings",
    )?;
    let active_incomplete_report = fixture_step(
        with_nat_inventory(
            &fixtures,
            &fixture_step(catalog(), "load active incomplete-NAT report catalog")?,
            active_incomplete_nat,
            false,
            ScopeOutcome::Partial,
            |inventory| {
                let catalog = fixture_step(
                    catalog(),
                    "load catalog for active incomplete-NAT report lookup",
                )?;
                fixture_step(
                    assess_report_batch_with_inventory(
                        &index,
                        &catalog,
                        inventory,
                        &[active_incomplete_nat],
                        &view,
                        &safe,
                    ),
                    "resolve active incomplete-NAT report",
                )
            },
        ),
        "assess active NAT with incomplete route inventory",
    )?;
    ensure_eq(
        active_incomplete_report.decisions(),
        &[],
        "active NAT remains a typed non-match under incomplete route scope",
    )?;
    ensure(
        active_incomplete_report.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "incomplete route enumeration cannot price explicitly active NAT",
    )?;
    let adverse_nat = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: Some(0),
            ..nat.evidence
        },
        ..nat
    };
    let rejected_report = fixture_step(
        with_nat_inventory(
            &fixtures,
            &fixture_step(catalog(), "load adverse-NAT report catalog")?,
            adverse_nat,
            false,
            ScopeOutcome::Complete,
            |inventory| {
                let catalog =
                    fixture_step(catalog(), "load catalog for adverse-NAT report lookup")?;
                fixture_step(
                    assess_report_batch_with_inventory(
                        &index,
                        &catalog,
                        inventory,
                        &[eip, adverse_nat],
                        &view,
                        &safe,
                    ),
                    "price and bind adverse-NAT report findings",
                )
            },
        ),
        "assess adverse NAT report",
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
                && subject_of(decision) == Some(next_eip_subject)
                && decision.savings() == Some(50_000_000)
        }),
        "active NAT does not displace the independent EIP result",
    )?;
    ensure(
        rejected_report
            .savings_csv()
            .contains(",3.65,USD,monthly,known\r\n")
            && !rejected_report
                .savings_csv()
                .contains(",32.85,USD,monthly,known\r\n"),
        "adverse NAT emits no priced row and does not retain prior savings",
    )?;
    Ok(())
}

#[test]
fn valid_then_removed_then_recovered_never_leaves_a_stale_result() -> FixtureResult<()> {
    let fixtures = fixture_step(Fixtures::new(), "create stale-result recovery fixtures")?;
    let index = fixture_step(fixtures.index(), "ingest stale-result recovery price index")?;
    let resource = fixture_step(
        fixtures.resource("AWS::EC2::EIP"),
        "build stale-result recovery EIP resource",
    )?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: fixture_step(hours("1"), "parse stale-result recovery EIP hours")?,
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
        matches!(
            fixture_step(assess_deployed(&index, valid), "price initial valid EIP")?,
            Decision::Priced { .. }
        ),
        "initial valid case",
    )?;
    let forged = DeployedNetwork {
        networking: NetworkingEvidence {
            at: fixture_step(
                PriceInstant::parse("2025-06-02T00:00:00Z"),
                "parse forged EIP price instant",
            )?,
            ..valid.networking
        },
        ..valid
    };
    let forged_decision = fixture_step(
        assess_deployed(&index, forged),
        "reject forged EIP price instant",
    )?;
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
        fixture_step(
            assess_deployed(&index, mismatched_interval),
            "reject mismatched EIP evidence interval",
        )?,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::PriceInstantMismatch,
        },
        "1970 evidence interval with a 2025 price instant",
    )?;
    ensure(
        matches!(
            fixture_step(
                assess_deployed(&index, valid),
                "recover valid EIP after forged instant"
            )?,
            Decision::Priced { .. }
        ),
        "valid recovery after forged instant",
    )?;
    let removed = DeployedNetwork {
        evidence: Evidence {
            interval: None,
            ..valid.evidence
        },
        ..valid
    };
    let rejected = fixture_step(
        assess_deployed(&index, removed),
        "reject EIP after interval removal",
    )?;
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
    let active_decision = fixture_step(
        assess_deployed(&index, active),
        "reject active EIP after success",
    )?;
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
        fixture_step(
            assess_deployed(&index, missing_scope),
            "reject EIP after dependency-scope removal",
        )?,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::MissingDependencyScope,
        },
        "dependency scope removed after success",
    )?;
    ensure(
        matches!(
            fixture_step(
                assess_deployed(&index, valid),
                "recover EIP after adverse evidence"
            )?,
            Decision::Priced { .. }
        ),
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
        let decision = fixture_step(
            assess_deployed(&index, protected),
            "resolve protected EIP after recovery",
        )?;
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
    let fixtures = fixture_step(Fixtures::new(), "create generated consumer fixtures")?;
    let index = fixture_step(fixtures.index(), "ingest generated consumer price index")?;
    let catalog = fixture_step(catalog(), "load generated consumer catalog")?;
    let specs = all_specs();
    let eip_resource = fixture_step(
        fixtures.resource("AWS::EC2::EIP"),
        "build generated EIP resource",
    )?;
    let nat_resource = fixture_step(
        fixtures.resource("AWS::EC2::NatGateway"),
        "build generated NAT resource",
    )?;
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
