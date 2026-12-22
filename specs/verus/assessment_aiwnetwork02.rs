#![forbid(unsafe_code)]
#![cfg(inventory_verus)]
#![feature(proc_macro_hygiene)]

use vstd::prelude::*;

#[path = "../../crates/assessment/src/waste/wnetwork02/mod.rs"]
mod wnetwork02;

use wnetwork02::{
    AssessmentInput, AwsSource, BatchError, CheckId, Currency, DependencyScope, Evaluation,
    Interval, Match, MetricEvidence, MetricName, MetricNamespace, MetricSample, NetworkKind,
    NoMatchReason, Observation, Policy, PriceComponent, PriceComponentId, PriceDecision,
    PriceProvenance, PriceSource, Protection, Retention, Statistic, Subject, Unit, UnknownReason,
    UnpricedReason, assess, assess_batch, continuous_coverage, continuous_coverage_spec,
    evaluate as evaluate_subject, evaluate_spec as evaluate_subject_spec,
};

verus! {

pub const NAT_TIMESTAMPS: [i64; 336] = [
    360000,
    363600,
    367200,
    370800,
    374400,
    378000,
    381600,
    385200,
    388800,
    392400,
    396000,
    399600,
    403200,
    406800,
    410400,
    414000,
    417600,
    421200,
    424800,
    428400,
    432000,
    435600,
    439200,
    442800,
    446400,
    450000,
    453600,
    457200,
    460800,
    464400,
    468000,
    471600,
    475200,
    478800,
    482400,
    486000,
    489600,
    493200,
    496800,
    500400,
    504000,
    507600,
    511200,
    514800,
    518400,
    522000,
    525600,
    529200,
    532800,
    536400,
    540000,
    543600,
    547200,
    550800,
    554400,
    558000,
    561600,
    565200,
    568800,
    572400,
    576000,
    579600,
    583200,
    586800,
    590400,
    594000,
    597600,
    601200,
    604800,
    608400,
    612000,
    615600,
    619200,
    622800,
    626400,
    630000,
    633600,
    637200,
    640800,
    644400,
    648000,
    651600,
    655200,
    658800,
    662400,
    666000,
    669600,
    673200,
    676800,
    680400,
    684000,
    687600,
    691200,
    694800,
    698400,
    702000,
    705600,
    709200,
    712800,
    716400,
    720000,
    723600,
    727200,
    730800,
    734400,
    738000,
    741600,
    745200,
    748800,
    752400,
    756000,
    759600,
    763200,
    766800,
    770400,
    774000,
    777600,
    781200,
    784800,
    788400,
    792000,
    795600,
    799200,
    802800,
    806400,
    810000,
    813600,
    817200,
    820800,
    824400,
    828000,
    831600,
    835200,
    838800,
    842400,
    846000,
    849600,
    853200,
    856800,
    860400,
    864000,
    867600,
    871200,
    874800,
    878400,
    882000,
    885600,
    889200,
    892800,
    896400,
    900000,
    903600,
    907200,
    910800,
    914400,
    918000,
    921600,
    925200,
    928800,
    932400,
    936000,
    939600,
    943200,
    946800,
    950400,
    954000,
    957600,
    961200,
    964800,
    968400,
    972000,
    975600,
    979200,
    982800,
    986400,
    990000,
    993600,
    997200,
    1000800,
    1004400,
    1008000,
    1011600,
    1015200,
    1018800,
    1022400,
    1026000,
    1029600,
    1033200,
    1036800,
    1040400,
    1044000,
    1047600,
    1051200,
    1054800,
    1058400,
    1062000,
    1065600,
    1069200,
    1072800,
    1076400,
    1080000,
    1083600,
    1087200,
    1090800,
    1094400,
    1098000,
    1101600,
    1105200,
    1108800,
    1112400,
    1116000,
    1119600,
    1123200,
    1126800,
    1130400,
    1134000,
    1137600,
    1141200,
    1144800,
    1148400,
    1152000,
    1155600,
    1159200,
    1162800,
    1166400,
    1170000,
    1173600,
    1177200,
    1180800,
    1184400,
    1188000,
    1191600,
    1195200,
    1198800,
    1202400,
    1206000,
    1209600,
    1213200,
    1216800,
    1220400,
    1224000,
    1227600,
    1231200,
    1234800,
    1238400,
    1242000,
    1245600,
    1249200,
    1252800,
    1256400,
    1260000,
    1263600,
    1267200,
    1270800,
    1274400,
    1278000,
    1281600,
    1285200,
    1288800,
    1292400,
    1296000,
    1299600,
    1303200,
    1306800,
    1310400,
    1314000,
    1317600,
    1321200,
    1324800,
    1328400,
    1332000,
    1335600,
    1339200,
    1342800,
    1346400,
    1350000,
    1353600,
    1357200,
    1360800,
    1364400,
    1368000,
    1371600,
    1375200,
    1378800,
    1382400,
    1386000,
    1389600,
    1393200,
    1396800,
    1400400,
    1404000,
    1407600,
    1411200,
    1414800,
    1418400,
    1422000,
    1425600,
    1429200,
    1432800,
    1436400,
    1440000,
    1443600,
    1447200,
    1450800,
    1454400,
    1458000,
    1461600,
    1465200,
    1468800,
    1472400,
    1476000,
    1479600,
    1483200,
    1486800,
    1490400,
    1494000,
    1497600,
    1501200,
    1504800,
    1508400,
    1512000,
    1515600,
    1519200,
    1522800,
    1526400,
    1530000,
    1533600,
    1537200,
    1540800,
    1544400,
    1548000,
    1551600,
    1555200,
    1558800,
    1562400,
    1566000,
];

pub const ENDPOINT_TIMESTAMPS: [i64; 168] = [
    360000,
    363600,
    367200,
    370800,
    374400,
    378000,
    381600,
    385200,
    388800,
    392400,
    396000,
    399600,
    403200,
    406800,
    410400,
    414000,
    417600,
    421200,
    424800,
    428400,
    432000,
    435600,
    439200,
    442800,
    446400,
    450000,
    453600,
    457200,
    460800,
    464400,
    468000,
    471600,
    475200,
    478800,
    482400,
    486000,
    489600,
    493200,
    496800,
    500400,
    504000,
    507600,
    511200,
    514800,
    518400,
    522000,
    525600,
    529200,
    532800,
    536400,
    540000,
    543600,
    547200,
    550800,
    554400,
    558000,
    561600,
    565200,
    568800,
    572400,
    576000,
    579600,
    583200,
    586800,
    590400,
    594000,
    597600,
    601200,
    604800,
    608400,
    612000,
    615600,
    619200,
    622800,
    626400,
    630000,
    633600,
    637200,
    640800,
    644400,
    648000,
    651600,
    655200,
    658800,
    662400,
    666000,
    669600,
    673200,
    676800,
    680400,
    684000,
    687600,
    691200,
    694800,
    698400,
    702000,
    705600,
    709200,
    712800,
    716400,
    720000,
    723600,
    727200,
    730800,
    734400,
    738000,
    741600,
    745200,
    748800,
    752400,
    756000,
    759600,
    763200,
    766800,
    770400,
    774000,
    777600,
    781200,
    784800,
    788400,
    792000,
    795600,
    799200,
    802800,
    806400,
    810000,
    813600,
    817200,
    820800,
    824400,
    828000,
    831600,
    835200,
    838800,
    842400,
    846000,
    849600,
    853200,
    856800,
    860400,
    864000,
    867600,
    871200,
    874800,
    878400,
    882000,
    885600,
    889200,
    892800,
    896400,
    900000,
    903600,
    907200,
    910800,
    914400,
    918000,
    921600,
    925200,
    928800,
    932400,
    936000,
    939600,
    943200,
    946800,
    950400,
    954000,
    957600,
    961200,
];

pub open spec fn subject_spec() -> Subject<'static> {
    Subject { account: "123456789012", region: "us-east-1", resource_id: "network-resource" }
}

fn subject_for() -> (result: Subject<'static>)
    ensures
        result == subject_spec(),
{
    Subject { account: "123456789012", region: "us-east-1", resource_id: "network-resource" }
}

pub open spec fn evaluate_spec(
    id: CheckId,
    observation: Observation<'static>,
    price: Option<PriceComponent>,
) -> Evaluation<'static> {
    evaluate_subject_spec(id, subject_spec(), observation, price)
}

fn evaluate(
    id: CheckId,
    observation: Observation<'static>,
    price: Option<PriceComponent>,
) -> (result: Evaluation<'static>)
    ensures
        result == evaluate_spec(id, observation, price),
{
    evaluate_subject(id, subject_for(), observation, price)
}

pub open spec fn interval_spec(id: CheckId) -> Interval {
    Interval {
        start_hour: 100,
        end_hour: (100 + match id {
            CheckId::NatSustainedZeroTraffic => 14 * 24,
            CheckId::EndpointSustainedZeroTraffic => 7 * 24,
        }) as i64,
    }
}

pub open spec fn sample_spec(id: CheckId, name: MetricName, bytes: i128) -> MetricSample<'static> {
    MetricSample {
        namespace: Some(
            match id {
                CheckId::NatSustainedZeroTraffic => MetricNamespace::NatGateway,
                CheckId::EndpointSustainedZeroTraffic => MetricNamespace::PrivateLinkEndpoints,
            },
        ),
        name: Some(name),
        resource_id: Some(subject_spec().resource_id),
        datapoint_count: Some(
            match id {
                CheckId::NatSustainedZeroTraffic => 336,
                CheckId::EndpointSustainedZeroTraffic => 168,
            },
        ),
        period_seconds: Some(3600),
        observed_timestamps: Some(
            match id {
                CheckId::NatSustainedZeroTraffic => &NAT_TIMESTAMPS,
                CheckId::EndpointSustainedZeroTraffic => &ENDPOINT_TIMESTAMPS,
            },
        ),
        source: Some(AwsSource::CloudWatch),
        unit: Some(Unit::Bytes),
        statistic: Some(Statistic::Sum),
        interval: Some(interval_spec(id)),
        observed_bytes: Some(bytes),
    }
}

pub open spec fn metrics_spec(id: CheckId, bytes: i128) -> MetricEvidence<'static> {
    match id {
        CheckId::NatSustainedZeroTraffic => MetricEvidence::Nat {
            bytes_in_from_source: Some(sample_spec(id, MetricName::BytesInFromSource, bytes)),
            bytes_in_from_destination: Some(
                sample_spec(id, MetricName::BytesInFromDestination, bytes),
            ),
            bytes_out_to_source: Some(sample_spec(id, MetricName::BytesOutToSource, bytes)),
            bytes_out_to_destination: Some(
                sample_spec(id, MetricName::BytesOutToDestination, bytes),
            ),
        },
        CheckId::EndpointSustainedZeroTraffic => MetricEvidence::Endpoint {
            bytes_processed: Some(sample_spec(id, MetricName::BytesProcessed, bytes)),
        },
    }
}

pub open spec fn observation_spec(id: CheckId) -> Observation<'static> {
    Observation {
        endpoint_zones: if id == CheckId::EndpointSustainedZeroTraffic {
            Some(wnetwork02::endpoint_zone_evidence_spec(subject_spec(), 2))
        } else {
            None
        },
        kind: Some(
            match id {
                CheckId::NatSustainedZeroTraffic => NetworkKind::NatGateway,
                CheckId::EndpointSustainedZeroTraffic => NetworkKind::VpcEndpoint,
            },
        ),
        deployed: Some(true),
        interval: Some(interval_spec(id)),
        metrics: Some(metrics_spec(id, 0)),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Some(Protection::None),
        retention: Some(Retention::None),
    }
}

pub open spec fn price_spec(id: CheckId) -> PriceComponent {
    PriceComponent {
        component: match id {
            CheckId::NatSustainedZeroTraffic => PriceComponentId::NatGatewayHours,
            CheckId::EndpointSustainedZeroTraffic => PriceComponentId::VpcEndpointHours,
        },
        quantity: match id {
            CheckId::NatSustainedZeroTraffic => (336 * wnetwork02::MONEY_SCALE) as i128,
            CheckId::EndpointSustainedZeroTraffic => (336 * wnetwork02::MONEY_SCALE) as i128,
        },
        rate_minor_per_hour: match id {
            CheckId::NatSustainedZeroTraffic => 450_000_000,
            CheckId::EndpointSustainedZeroTraffic => 100_000_000,
        },
        currency: Currency::Usd,
        unit: Unit::Hours,
        interval: interval_spec(id),
        source: PriceSource::AwsPriceList,
        provenance: Some(PriceProvenance::IndexedAwsRate),
    }
}

pub open spec fn expected_match_spec(id: CheckId) -> Evaluation<'static> {
    Evaluation::Match(
        Match {
            id,
            evidence: wnetwork02::Evidence {
                kind: match id {
                    CheckId::NatSustainedZeroTraffic => NetworkKind::NatGateway,
                    CheckId::EndpointSustainedZeroTraffic => NetworkKind::VpcEndpoint,
                },
                deployed: true,
                source: AwsSource::CloudWatch,
                unit: Unit::Bytes,
                interval: interval_spec(id),
                subject: subject_spec(),
                resource_id: subject_spec().resource_id,
                metrics: metrics_spec(id, 0),
                observed_bytes: 0,
                dependency_scope: DependencyScope::Complete,
            },
            decision: PriceDecision::Priced(price_spec(id)),
        },
    )
}

fn sample_for(id: CheckId, name: MetricName, bytes: i128) -> (result: MetricSample<'static>)
    ensures
        result == sample_spec(id, name, bytes),
{
    MetricSample {
        namespace: Some(
            match id {
                CheckId::NatSustainedZeroTraffic => MetricNamespace::NatGateway,
                CheckId::EndpointSustainedZeroTraffic => MetricNamespace::PrivateLinkEndpoints,
            },
        ),
        name: Some(name),
        resource_id: Some(subject_for().resource_id),
        datapoint_count: Some(
            match id {
                CheckId::NatSustainedZeroTraffic => 336,
                CheckId::EndpointSustainedZeroTraffic => 168,
            },
        ),
        period_seconds: Some(3600),
        observed_timestamps: Some(
            match id {
                CheckId::NatSustainedZeroTraffic => &NAT_TIMESTAMPS,
                CheckId::EndpointSustainedZeroTraffic => &ENDPOINT_TIMESTAMPS,
            },
        ),
        source: Some(AwsSource::CloudWatch),
        unit: Some(Unit::Bytes),
        statistic: Some(Statistic::Sum),
        interval: Some(
            match id {
                CheckId::NatSustainedZeroTraffic => Interval { start_hour: 100, end_hour: 436 },
                CheckId::EndpointSustainedZeroTraffic => Interval {
                    start_hour: 100,
                    end_hour: 268,
                },
            },
        ),
        observed_bytes: Some(bytes),
    }
}

fn metrics_for(id: CheckId, bytes: i128) -> (result: MetricEvidence<'static>)
    ensures
        result == metrics_spec(id, bytes),
{
    match id {
        CheckId::NatSustainedZeroTraffic => MetricEvidence::Nat {
            bytes_in_from_source: Some(sample_for(id, MetricName::BytesInFromSource, bytes)),
            bytes_in_from_destination: Some(
                sample_for(id, MetricName::BytesInFromDestination, bytes),
            ),
            bytes_out_to_source: Some(sample_for(id, MetricName::BytesOutToSource, bytes)),
            bytes_out_to_destination: Some(
                sample_for(id, MetricName::BytesOutToDestination, bytes),
            ),
        },
        CheckId::EndpointSustainedZeroTraffic => MetricEvidence::Endpoint {
            bytes_processed: Some(sample_for(id, MetricName::BytesProcessed, bytes)),
        },
    }
}

fn endpoint_zone_evidence_from_subject_helper() -> (result: wnetwork02::EndpointZoneEvidence<
    'static,
>)
    ensures
        result == wnetwork02::endpoint_zone_evidence_spec(subject_spec(), 2),
{
    reveal(wnetwork02::endpoint_zone_evidence_spec);
    let subject = subject_for();
    let declared = ["subnet-0123456789abcdef0", "subnet-1123456789abcdef0"];
    let subnet_zones = [
        wnetwork02::SubnetZone {
            subject,
            subnet_id: "subnet-0123456789abcdef0",
            availability_zone_id: "use1-az1",
        },
        wnetwork02::SubnetZone {
            subject,
            subnet_id: "subnet-1123456789abcdef0",
            availability_zone_id: "use1-az2",
        },
    ];
    let evidence = wnetwork02::endpoint_zone_evidence_from_subject(
        subject,
        &declared,
        &subnet_zones,
    );
    assert(evidence.is_ok());
    let evidence = evidence.unwrap();
    assert(evidence.subject == subject);
    assert(evidence.availability_zone_count == 2);
    assert(evidence == wnetwork02::endpoint_zone_evidence_spec(subject, 2));
    evidence
}

fn endpoint_two_zone_evidence_from_subject_helper() -> (result: wnetwork02::EndpointZoneEvidence<
    'static,
>)
    ensures
        result == wnetwork02::endpoint_zone_evidence_spec(subject_spec(), 2),
{
    reveal(wnetwork02::endpoint_zone_evidence_spec);
    let subject = subject_for();
    let declared = ["subnet-0123456789abcdef0", "subnet-1123456789abcdef0"];
    let subnet_zones = [
        wnetwork02::SubnetZone {
            subject,
            subnet_id: "subnet-0123456789abcdef0",
            availability_zone_id: "use1-az1",
        },
        wnetwork02::SubnetZone {
            subject,
            subnet_id: "subnet-1123456789abcdef0",
            availability_zone_id: "use1-az2",
        },
    ];
    let evidence = wnetwork02::endpoint_zone_evidence_from_subject(
        subject,
        &declared,
        &subnet_zones,
    );
    assert(evidence.is_ok());
    let evidence = evidence.unwrap();
    assert(evidence.subject == subject);
    assert(evidence.availability_zone_count == 2);
    assert(evidence == wnetwork02::endpoint_zone_evidence_spec(subject, 2));
    evidence
}

fn observation_for(id: CheckId) -> (result: Observation<'static>)
    ensures
        result == observation_spec(id),
{
    reveal(observation_spec);
    reveal(interval_spec);
    reveal(metrics_spec);
    reveal(sample_spec);
    reveal(wnetwork02::endpoint_zone_evidence_spec);
    let endpoint_zones = match id {
        CheckId::EndpointSustainedZeroTraffic => {
            let evidence = endpoint_two_zone_evidence_from_subject_helper();
            assert(evidence.subject == subject_spec());
            assert(evidence.availability_zone_count == 2);
            assert(evidence == wnetwork02::endpoint_zone_evidence_spec(subject_spec(), 2));
            Some(evidence)
        },
        CheckId::NatSustainedZeroTraffic => None,
    };
    let result = Observation {
        endpoint_zones,
        kind: Some(
            match id {
                CheckId::NatSustainedZeroTraffic => NetworkKind::NatGateway,
                CheckId::EndpointSustainedZeroTraffic => NetworkKind::VpcEndpoint,
            },
        ),
        deployed: Some(true),
        interval: Some(
            match id {
                CheckId::NatSustainedZeroTraffic => Interval { start_hour: 100, end_hour: 436 },
                CheckId::EndpointSustainedZeroTraffic => Interval {
                    start_hour: 100,
                    end_hour: 268,
                },
            },
        ),
        metrics: Some(metrics_for(id, 0)),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Some(Protection::None),
        retention: Some(Retention::None),
    };
    result
}

fn price_for(id: CheckId) -> (result: PriceComponent)
    ensures
        result == price_spec(id),
{
    PriceComponent {
        component: match id {
            CheckId::NatSustainedZeroTraffic => PriceComponentId::NatGatewayHours,
            CheckId::EndpointSustainedZeroTraffic => PriceComponentId::VpcEndpointHours,
        },
        quantity: match id {
            CheckId::NatSustainedZeroTraffic => (336 * wnetwork02::MONEY_SCALE) as i128,
            CheckId::EndpointSustainedZeroTraffic => (336 * wnetwork02::MONEY_SCALE) as i128,
        },
        rate_minor_per_hour: match id {
            CheckId::NatSustainedZeroTraffic => 450_000_000,
            CheckId::EndpointSustainedZeroTraffic => 100_000_000,
        },
        currency: Currency::Usd,
        unit: Unit::Hours,
        interval: match id {
            CheckId::NatSustainedZeroTraffic => Interval { start_hour: 100, end_hour: 436 },
            CheckId::EndpointSustainedZeroTraffic => Interval { start_hour: 100, end_hour: 268 },
        },
        source: PriceSource::AwsPriceList,
        provenance: Some(PriceProvenance::IndexedAwsRate),
    }
}

fn production_nat_witness()
    ensures
        evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            observation_spec(CheckId::NatSustainedZeroTraffic),
            Some(price_spec(CheckId::NatSustainedZeroTraffic)),
        ) == expected_match_spec(CheckId::NatSustainedZeroTraffic),
{
    let id = CheckId::NatSustainedZeroTraffic;
    let observation = observation_for(id);
    let price = price_for(id);
    let result = evaluate(id, observation, Some(price));
    assert(result == evaluate_spec(id, observation, Some(price)));
    reveal(wnetwork02::spec::policy_spec);
    assert(result == evaluate_spec(id, observation, Some(price)));
    assert(result == expected_match_spec(id));
    reveal(wnetwork02::spec::interval_quantity_spec);
    reveal(wnetwork02::spec::expected_billable_quantity_spec);
    reveal(wnetwork02::spec::price_decision_spec);
    assert(result == expected_match_spec(id));
    assert(wnetwork02::spec::savings_spec(result) == Some(151_200_000_000));
    let actual = evaluate(id, observation, Some(price));
    match actual {
        Evaluation::Match(matched) => assert(matched.id == id),
        _ => assert(false),
    }
}

fn production_endpoint_witness()
    ensures
        evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            observation_spec(CheckId::EndpointSustainedZeroTraffic),
            Some(price_spec(CheckId::EndpointSustainedZeroTraffic)),
        ) == expected_match_spec(CheckId::EndpointSustainedZeroTraffic),
{
    let id = CheckId::EndpointSustainedZeroTraffic;
    let observation = observation_for(id);
    let price = price_for(id);
    assert(price == price_spec(id));
    assert(price.quantity == 3_360_000_000_000i128);
    let result = evaluate(id, observation, Some(price));
    assert(result == evaluate_spec(id, observation, Some(price)));
    reveal(wnetwork02::spec::evaluate_spec);
    reveal(wnetwork02::spec::policy_spec);
    reveal(wnetwork02::spec::interval_quantity_spec);
    reveal(wnetwork02::spec::expected_billable_quantity_spec);
    reveal(wnetwork02::spec::price_decision_spec);
    reveal(wnetwork02::spec::bind_metrics_spec);
    reveal(wnetwork02::spec::sample_bytes_spec);
    reveal(wnetwork02::spec::continuous_coverage_spec);
    reveal(wnetwork02::spec::amount_spec);
    match result {
        Evaluation::Match(matched) => {
            assert(matched.id == id);
            assert(matched.evidence.subject == subject_spec());
            assert(matched.evidence.kind == NetworkKind::VpcEndpoint);
            assert(matched.evidence.deployed);
            assert(matched.evidence.source == AwsSource::CloudWatch);
            assert(matched.evidence.unit == Unit::Bytes);
            assert(matched.evidence.interval == interval_spec(id));
            assert(matched.evidence.resource_id == subject_spec().resource_id);
            assert(matched.evidence.metrics == metrics_spec(id, 0));
            assert(matched.evidence.dependency_scope == DependencyScope::Complete);
            assert(matched.evidence.observed_bytes == 0);
            match matched.decision {
                PriceDecision::Priced(actual) => assert(actual == price),
                PriceDecision::Unpriced(reason) => assert(reason
                    == UnpricedReason::UnprovenQuantity),
                PriceDecision::CleanupBlocked(_) => assert(false),
            }
        },
        _ => assert(false),
    }
    reveal(expected_match_spec);
    reveal(observation_spec);
    reveal(interval_spec);
    reveal(subject_spec);
    reveal(metrics_spec);
    reveal(sample_spec);
    reveal(wnetwork02::spec::policy_spec);
    reveal(wnetwork02::money_scale);
    reveal(wnetwork02::spec::interval_quantity_spec);
    reveal(wnetwork02::spec::expected_billable_quantity_spec);
    reveal(wnetwork02::spec::price_decision_spec);
    reveal(wnetwork02::spec::evaluate_spec);
    reveal(wnetwork02::spec::bind_metrics_spec);
    reveal(wnetwork02::spec::sample_bytes_spec);
    reveal(wnetwork02::spec::continuous_coverage_spec);
    reveal(wnetwork02::spec::amount_spec);
    let endpoint_evidence = match observation.endpoint_zones {
        Some(evidence) => evidence,
        None => {
            assert(false);
            return;
        },
    };
    assert(endpoint_evidence.subject == subject_spec());
    assert(endpoint_evidence.availability_zone_count == 2);
    assert(endpoint_evidence == wnetwork02::endpoint_zone_evidence_spec(subject_spec(), 2));
    let interval = match observation.interval {
        Some(interval) => interval,
        None => {
            assert(false);
            return;
        },
    };
    assert(interval.start_hour == 100);
    assert(interval.end_hour == 268);
    assert((interval.end_hour as int - interval.start_hour as int) == 168);
    let hours = wnetwork02::interval_quantity(interval);
    match hours {
        Some(actual_hours) => assert(actual_hours == 168 * wnetwork02::MONEY_SCALE),
        None => assert(false),
    }
    reveal(wnetwork02::spec::expected_billable_quantity_spec);
    reveal(wnetwork02::spec::interval_quantity_spec);
    reveal(wnetwork02::spec::policy_spec);
    reveal(subject_spec);
    reveal(observation_spec);
    let quantity_subject = subject_for();
    let quantity = wnetwork02::expected_billable_quantity(
        id,
        observation,
        interval,
        quantity_subject,
    );
    assert(quantity == wnetwork02::spec::expected_billable_quantity_spec(
        id,
        observation,
        interval,
        quantity_subject,
    ));
    match quantity {
        Some(actual_quantity) => assert(actual_quantity == 336 * wnetwork02::MONEY_SCALE),
        None => assert(false),
    }
    match result {
        Evaluation::Match(matched) => {
            assert(matched.id == id);
            assert(matched.evidence.subject == subject_spec());
            assert(matched.evidence.observed_bytes == 0);
            match matched.decision {
                PriceDecision::Priced(actual) => assert(actual == price),
                PriceDecision::Unpriced(reason) => assert(reason
                    == UnpricedReason::UnprovenQuantity),
                PriceDecision::CleanupBlocked(_) => assert(false),
            }
        },
        _ => assert(false),
    }
    match result {
        Evaluation::Match(matched) => match matched.decision {
            PriceDecision::Priced(actual) => {
                assert(actual.quantity == price.quantity);
                assert(actual.rate_minor_per_hour == 100_000_000);
            },
            _ => assert(false),
        },
        _ => assert(false),
    }
}

fn production_missing_interval_is_unknown()
    ensures
        evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            Observation { interval: None, ..observation_spec(CheckId::NatSustainedZeroTraffic) },
            Some(price_spec(CheckId::NatSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MissingInterval),
{
    let observation = Observation {
        interval: None,
        ..observation_for(CheckId::NatSustainedZeroTraffic)
    };
    let price = price_for(CheckId::NatSustainedZeroTraffic);
    let result = evaluate(CheckId::NatSustainedZeroTraffic, observation, Some(price));
    assert(result == Evaluation::Unknown(UnknownReason::MissingInterval));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_missing_scope_is_unknown()
    ensures
        evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            Observation {
                dependency_scope: None,
                ..observation_spec(CheckId::EndpointSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::EndpointSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MissingDependencyScope),
{
    let observation = Observation {
        dependency_scope: None,
        ..observation_for(CheckId::EndpointSustainedZeroTraffic)
    };
    let price = price_for(CheckId::EndpointSustainedZeroTraffic);
    let result = evaluate(CheckId::EndpointSustainedZeroTraffic, observation, Some(price));
    assert(result == Evaluation::Unknown(UnknownReason::MissingDependencyScope));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_active_counterexample_is_no_match()
    ensures
        evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            Observation {
                metrics: Some(metrics_spec(CheckId::NatSustainedZeroTraffic, 1)),
                ..observation_spec(CheckId::NatSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::NatSustainedZeroTraffic)),
        ) == Evaluation::NoMatch(NoMatchReason::ActiveTraffic),
{
    let observation = Observation {
        metrics: Some(metrics_for(CheckId::NatSustainedZeroTraffic, 1)),
        ..observation_for(CheckId::NatSustainedZeroTraffic)
    };
    let price = price_for(CheckId::NatSustainedZeroTraffic);
    let result = evaluate(CheckId::NatSustainedZeroTraffic, observation, Some(price));
    assert(result == Evaluation::NoMatch(NoMatchReason::ActiveTraffic));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
    let actual = evaluate(CheckId::NatSustainedZeroTraffic, observation, Some(price));
    assert(actual == Evaluation::NoMatch(NoMatchReason::ActiveTraffic));
}

fn public_assessment_boundary_projects_both_ids_and_deduplicates() {
    reveal(wnetwork02::money_scale);
    reveal(wnetwork02::spec::amount_spec);
    let nat_price = price_for(CheckId::NatSustainedZeroTraffic);
    let nat_input = AssessmentInput {
        id: CheckId::NatSustainedZeroTraffic,
        subject: subject_for(),
        observation: observation_for(CheckId::NatSustainedZeroTraffic),
        price: Some(nat_price),
    };
    let nat_result = wnetwork02::assess(nat_input);
    let nat_core_result = evaluate_subject(
        nat_input.id,
        nat_input.subject,
        nat_input.observation,
        nat_input.price,
    );
    assert(nat_result == wnetwork02::spec::assessment_spec(nat_input));
    reveal(wnetwork02::spec::evaluate_spec);
    reveal(wnetwork02::spec::policy_spec);
    reveal(wnetwork02::spec::sample_bytes_spec);
    reveal(wnetwork02::spec::combine_bytes_spec);
    reveal(wnetwork02::spec::bind_metrics_spec);
    reveal(wnetwork02::spec::interval_quantity_spec);
    reveal(wnetwork02::spec::expected_billable_quantity_spec);
    reveal(wnetwork02::spec::price_decision_spec);
    match nat_result {
        wnetwork02::Assessment::Match { matched, .. } => {
            assert(matched.id == CheckId::NatSustainedZeroTraffic);
            assert(matched.evidence.interval == interval_spec(CheckId::NatSustainedZeroTraffic));
            assert(matched.evidence.observed_bytes == 0);
            assert(matched.decision == PriceDecision::Priced(nat_price));
        },
        _ => assert(false),
    }
    assert(wnetwork02::spec::amount_spec(nat_price.rate_minor_per_hour, nat_price.quantity) == Some(
        151_200_000_000,
    ));
    let endpoint_price = price_for(CheckId::EndpointSustainedZeroTraffic);
    let endpoint_observation = observation_for(CheckId::EndpointSustainedZeroTraffic);
    let endpoint_zones = endpoint_observation.endpoint_zones.unwrap();
    let endpoint_input = AssessmentInput {
        id: CheckId::EndpointSustainedZeroTraffic,
        subject: subject_for(),
        observation: Observation { endpoint_zones: Some(endpoint_zones), ..endpoint_observation },
        price: Some(endpoint_price),
    };
    let endpoint_result = wnetwork02::assess(endpoint_input);
    reveal(wnetwork02::endpoint_zone_evidence_spec);
    reveal(wnetwork02::spec::expected_billable_quantity_spec);
    assert(endpoint_zones == wnetwork02::endpoint_zone_evidence_spec(subject_spec(), 2));
    assert(wnetwork02::spec::expected_billable_quantity_spec(
        CheckId::EndpointSustainedZeroTraffic,
        endpoint_input.observation,
        interval_spec(CheckId::EndpointSustainedZeroTraffic),
        endpoint_input.subject,
    ) == Some((336 * wnetwork02::MONEY_SCALE) as i128));
    assert(endpoint_price == price_spec(CheckId::EndpointSustainedZeroTraffic));
    assert(endpoint_result == wnetwork02::spec::assessment_spec(endpoint_input));
    match endpoint_result {
        wnetwork02::Assessment::Match { matched, .. } => {
            assert(matched.id == CheckId::EndpointSustainedZeroTraffic);
            assert(matched.evidence.interval == interval_spec(
                CheckId::EndpointSustainedZeroTraffic,
            ));
            assert(matched.evidence.observed_bytes == 0);
            assert(matched.evidence.subject == endpoint_input.subject);
            assert(matched.decision == PriceDecision::Priced(endpoint_price));
        },
        _ => assert(false),
    }
    let endpoint_savings = endpoint_result.savings_minor();
    assert(endpoint_savings == Some(33_600_000_000));
    assert(wnetwork02::spec::amount_spec(
        endpoint_price.rate_minor_per_hour,
        endpoint_price.quantity,
    ) == Some(33_600_000_000));
    let two_zone_evidence = endpoint_two_zone_evidence_from_subject_helper();
    assert(two_zone_evidence.subject == endpoint_input.subject);
    assert(two_zone_evidence.availability_zone_count == 2);
    let two_zone_input = AssessmentInput {
        observation: Observation {
            endpoint_zones: Some(two_zone_evidence),
            ..endpoint_input.observation
        },
        price: Some(PriceComponent { quantity: 3_360_000_000_000i128, ..endpoint_price }),
        ..endpoint_input
    };
    let two_zone_result = wnetwork02::assess(two_zone_input);
    let wnetwork02::Assessment::Match { matched: two_zone_match, .. } = two_zone_result else {
        assert(false);
        return;
    };
    assert(two_zone_match.id == CheckId::EndpointSustainedZeroTraffic);
    assert(two_zone_match.decision == PriceDecision::Priced(endpoint_price));
    assert(two_zone_match.evidence.observed_bytes == 0);
    assert(wnetwork02::spec::savings_assessment_spec(two_zone_result) == Some(33_600_000_000));
    let batch_inputs = [nat_input, endpoint_input, nat_input];
    assert(batch_inputs[0] == batch_inputs[2]);
    assert(batch_inputs[0].subject == batch_inputs[1].subject);
    assert(batch_inputs[0].id == CheckId::NatSustainedZeroTraffic);
    assert(batch_inputs[1].id == CheckId::EndpointSustainedZeroTraffic);
    let results = assess_batch(&batch_inputs);
    assert(results.is_ok());
    let Ok(results) = results else {
        assert(false);
        return;
    };
    assert(results@.len() == 2);
    let first = results[0];
    let second = results[1];
    assert(first.id() == CheckId::NatSustainedZeroTraffic);
    assert(second.id() == CheckId::EndpointSustainedZeroTraffic);
    assert(first == nat_result);
    assert(second == endpoint_result);
    match first {
        wnetwork02::Assessment::Match { subject, matched } => {
            assert(subject == subject_spec());
            assert(matched.id == CheckId::NatSustainedZeroTraffic);
            assert(matched.decision == PriceDecision::Priced(nat_price));
        },
        _ => assert(false),
    }
    match second {
        wnetwork02::Assessment::Match { subject, matched } => {
            assert(subject == subject_spec());
            assert(matched.id == CheckId::EndpointSustainedZeroTraffic);
            assert(matched.decision == PriceDecision::Priced(endpoint_price));
        },
        _ => assert(false),
    }
    let first_savings = first.savings_minor();
    let second_savings = second.savings_minor();
    assert(first_savings == Some(151_200_000_000i128));
    assert(second_savings == Some(33_600_000_000i128));
    let active = Observation {
        metrics: Some(metrics_for(CheckId::NatSustainedZeroTraffic, 1)),
        ..observation_for(CheckId::NatSustainedZeroTraffic)
    };
    let rejected_item = AssessmentInput {
        id: CheckId::NatSustainedZeroTraffic,
        subject: nat_input.subject,
        observation: active,
        price: Some(price_for(CheckId::NatSustainedZeroTraffic)),
    };
    let rejected_single = wnetwork02::assess(rejected_item);
    match rejected_single {
        wnetwork02::Assessment::NoMatch { reason, .. } => assert(reason
            == NoMatchReason::ActiveTraffic),
        _ => assert(false),
    }
    let rejected = assess_batch(
        &[
            AssessmentInput {
                id: CheckId::NatSustainedZeroTraffic,
                subject: nat_input.subject,
                observation: active,
                price: Some(price_for(CheckId::NatSustainedZeroTraffic)),
            },
            AssessmentInput {
                id: CheckId::NatSustainedZeroTraffic,
                subject: nat_input.subject,
                observation: nat_input.observation,
                price: Some(price_for(CheckId::NatSustainedZeroTraffic)),
            },
        ],
    );
    assert(rejected == Err(BatchError::ConflictingEvidence));
    let recovered_input = AssessmentInput {
        id: CheckId::NatSustainedZeroTraffic,
        subject: nat_input.subject,
        observation: nat_input.observation,
        price: Some(price_for(CheckId::NatSustainedZeroTraffic)),
    };
    let recovered = wnetwork02::assess(recovered_input);
    assert(recovered == nat_result);
    let batch_recovered = assess_batch(&[recovered_input, endpoint_input, recovered_input]);
    match batch_recovered {
        Ok(recovered) => {
            assert(recovered.len() == 2);
            match recovered[0] {
                wnetwork02::Assessment::Match { matched, .. } => assert(matched.id
                    == CheckId::NatSustainedZeroTraffic),
                _ => assert(false),
            }
            match recovered[1] {
                wnetwork02::Assessment::Match { matched, .. } => assert(matched.id
                    == CheckId::EndpointSustainedZeroTraffic),
                _ => assert(false),
            }
        },
        Err(_) => assert(false),
    }
}

fn production_endpoint_active_counterexample_is_no_match()
    ensures
        evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            Observation {
                metrics: Some(metrics_spec(CheckId::EndpointSustainedZeroTraffic, 1)),
                ..observation_spec(CheckId::EndpointSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::EndpointSustainedZeroTraffic)),
        ) == Evaluation::NoMatch(NoMatchReason::ActiveTraffic),
{
    let observation = Observation {
        metrics: Some(metrics_for(CheckId::EndpointSustainedZeroTraffic, 1)),
        ..observation_for(CheckId::EndpointSustainedZeroTraffic)
    };
    let price = price_for(CheckId::EndpointSustainedZeroTraffic);
    let result = evaluate(CheckId::EndpointSustainedZeroTraffic, observation, Some(price));
    assert(result == Evaluation::NoMatch(NoMatchReason::ActiveTraffic));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_metric_identity_counterexample_is_unknown()
    ensures
        evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            Observation {
                metrics: Some(
                    MetricEvidence::Endpoint {
                        bytes_processed: Some(
                            MetricSample {
                                name: Some(MetricName::BytesInFromSource),
                                ..sample_spec(
                                    CheckId::EndpointSustainedZeroTraffic,
                                    MetricName::BytesProcessed,
                                    0,
                                )
                            },
                        ),
                    },
                ),
                ..observation_spec(CheckId::EndpointSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::EndpointSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MetricIdentityMismatch),
{
    let sample = MetricSample {
        name: Some(MetricName::BytesInFromSource),
        ..sample_for(CheckId::EndpointSustainedZeroTraffic, MetricName::BytesProcessed, 0)
    };
    let observation = Observation {
        metrics: Some(MetricEvidence::Endpoint { bytes_processed: Some(sample) }),
        ..observation_for(CheckId::EndpointSustainedZeroTraffic)
    };
    let price = price_for(CheckId::EndpointSustainedZeroTraffic);
    let result = evaluate(CheckId::EndpointSustainedZeroTraffic, observation, Some(price));
    assert(result == Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_short_metric_lookback_is_unknown()
    ensures
        evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            Observation {
                metrics: Some(
                    MetricEvidence::Endpoint {
                        bytes_processed: Some(
                            MetricSample {
                                interval: Some(Interval { start_hour: 100, end_hour: 267 }),
                                ..sample_spec(
                                    CheckId::EndpointSustainedZeroTraffic,
                                    MetricName::BytesProcessed,
                                    0,
                                )
                            },
                        ),
                    },
                ),
                ..observation_spec(CheckId::EndpointSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::EndpointSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch),
{
    let sample = MetricSample {
        interval: Some(Interval { start_hour: 100, end_hour: 267 }),
        ..sample_for(CheckId::EndpointSustainedZeroTraffic, MetricName::BytesProcessed, 0)
    };
    let observation = Observation {
        metrics: Some(MetricEvidence::Endpoint { bytes_processed: Some(sample) }),
        ..observation_for(CheckId::EndpointSustainedZeroTraffic)
    };
    let price = price_for(CheckId::EndpointSustainedZeroTraffic);
    let result = evaluate(CheckId::EndpointSustainedZeroTraffic, observation, Some(price));
    assert(result == Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_short_price_quantity_is_unpriced()
    ensures
        match evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            observation_spec(CheckId::NatSustainedZeroTraffic),
            Some(
                PriceComponent {
                    quantity: 3_359_999_999_999,
                    ..price_spec(CheckId::NatSustainedZeroTraffic)
                },
            ),
        ) {
            Evaluation::Match(matched) => matched.decision == PriceDecision::Unpriced(
                UnpricedReason::UnprovenQuantity,
            ),
            _ => false,
        } && wnetwork02::spec::savings_spec(
            evaluate_spec(
                CheckId::NatSustainedZeroTraffic,
                observation_spec(CheckId::NatSustainedZeroTraffic),
                Some(
                    PriceComponent {
                        quantity: 3_359_999_999_999,
                        ..price_spec(CheckId::NatSustainedZeroTraffic)
                    },
                ),
            ),
        ) == None,
{
    let id = CheckId::NatSustainedZeroTraffic;
    let observation = observation_for(id);
    let price = PriceComponent { quantity: 3_359_999_999_999, ..price_for(id) };
    let result = evaluate(id, observation, Some(price));
    assert(result == evaluate_spec(
        CheckId::NatSustainedZeroTraffic,
        observation_spec(CheckId::NatSustainedZeroTraffic),
        Some(
            PriceComponent {
                quantity: 3_359_999_999_999,
                ..price_spec(CheckId::NatSustainedZeroTraffic)
            },
        ),
    ));
    assert(match result {
        Evaluation::Match(matched) => matched.decision == PriceDecision::Unpriced(
            UnpricedReason::UnprovenQuantity,
        ),
        _ => false,
    });
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
    match result {
        Evaluation::Match(matched) => assert(matched.decision == PriceDecision::Unpriced(
            UnpricedReason::UnprovenQuantity,
        )),
        _ => assert(false),
    }
}

fn production_rate_change_derives_savings()
    ensures
        wnetwork02::spec::savings_spec(
            evaluate_spec(
                CheckId::NatSustainedZeroTraffic,
                observation_spec(CheckId::NatSustainedZeroTraffic),
                Some(
                    PriceComponent {
                        rate_minor_per_hour: 200,
                        ..price_spec(CheckId::NatSustainedZeroTraffic)
                    },
                ),
            ),
        ) == Some(67200),
{
    let price = PriceComponent {
        rate_minor_per_hour: 200,
        ..price_for(CheckId::NatSustainedZeroTraffic)
    };
    let result = evaluate(
        CheckId::NatSustainedZeroTraffic,
        observation_for(CheckId::NatSustainedZeroTraffic),
        Some(price),
    );
    assert(wnetwork02::spec::savings_spec(result) == Some(67_200));
}

fn production_endpoint_missing_interval_is_unknown()
    ensures
        evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            Observation {
                interval: None,
                ..observation_spec(CheckId::EndpointSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::EndpointSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MissingInterval),
{
    let id = CheckId::EndpointSustainedZeroTraffic;
    let observation = Observation { interval: None, ..observation_for(id) };
    let result = evaluate(id, observation, Some(price_for(id)));
    assert(result == Evaluation::Unknown(UnknownReason::MissingInterval));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_nat_missing_scope_is_unknown()
    ensures
        evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            Observation {
                dependency_scope: None,
                ..observation_spec(CheckId::NatSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::NatSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MissingDependencyScope),
{
    let id = CheckId::NatSustainedZeroTraffic;
    let observation = Observation { dependency_scope: None, ..observation_for(id) };
    let result = evaluate(id, observation, Some(price_for(id)));
    assert(result == Evaluation::Unknown(UnknownReason::MissingDependencyScope));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_nat_missing_protection_is_unknown()
    ensures
        evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            Observation { protection: None, ..observation_spec(CheckId::NatSustainedZeroTraffic) },
            Some(price_spec(CheckId::NatSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MissingProtection),
{
    let id = CheckId::NatSustainedZeroTraffic;
    let observation = Observation { protection: None, ..observation_for(id) };
    let result = evaluate(id, observation, Some(price_for(id)));
    assert(result == Evaluation::Unknown(UnknownReason::MissingProtection));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_endpoint_missing_protection_is_unknown()
    ensures
        evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            Observation {
                protection: None,
                ..observation_spec(CheckId::EndpointSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::EndpointSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MissingProtection),
{
    let id = CheckId::EndpointSustainedZeroTraffic;
    let observation = Observation { protection: None, ..observation_for(id) };
    let result = evaluate(id, observation, Some(price_for(id)));
    assert(result == Evaluation::Unknown(UnknownReason::MissingProtection));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_nat_missing_retention_is_unknown()
    ensures
        evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            Observation { retention: None, ..observation_spec(CheckId::NatSustainedZeroTraffic) },
            Some(price_spec(CheckId::NatSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MissingRetention),
{
    let id = CheckId::NatSustainedZeroTraffic;
    let observation = Observation { retention: None, ..observation_for(id) };
    let result = evaluate(id, observation, Some(price_for(id)));
    assert(result == Evaluation::Unknown(UnknownReason::MissingRetention));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_endpoint_missing_retention_is_unknown()
    ensures
        evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            Observation {
                retention: None,
                ..observation_spec(CheckId::EndpointSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::EndpointSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MissingRetention),
{
    let id = CheckId::EndpointSustainedZeroTraffic;
    let observation = Observation { retention: None, ..observation_for(id) };
    let result = evaluate(id, observation, Some(price_for(id)));
    assert(result == Evaluation::Unknown(UnknownReason::MissingRetention));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_nat_metric_identity_counterexample_is_unknown()
    ensures
        evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            Observation {
                metrics: Some(
                    MetricEvidence::Nat {
                        bytes_in_from_source: Some(
                            MetricSample {
                                name: Some(MetricName::BytesProcessed),
                                ..sample_spec(
                                    CheckId::NatSustainedZeroTraffic,
                                    MetricName::BytesInFromSource,
                                    0,
                                )
                            },
                        ),
                        bytes_in_from_destination: Some(
                            sample_spec(
                                CheckId::NatSustainedZeroTraffic,
                                MetricName::BytesInFromDestination,
                                0,
                            ),
                        ),
                        bytes_out_to_source: Some(
                            sample_spec(
                                CheckId::NatSustainedZeroTraffic,
                                MetricName::BytesOutToSource,
                                0,
                            ),
                        ),
                        bytes_out_to_destination: Some(
                            sample_spec(
                                CheckId::NatSustainedZeroTraffic,
                                MetricName::BytesOutToDestination,
                                0,
                            ),
                        ),
                    },
                ),
                ..observation_spec(CheckId::NatSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::NatSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MetricIdentityMismatch),
{
    let id = CheckId::NatSustainedZeroTraffic;
    let observation = Observation {
        metrics: Some(
            MetricEvidence::Nat {
                bytes_in_from_source: Some(
                    MetricSample {
                        name: Some(MetricName::BytesProcessed),
                        ..sample_for(id, MetricName::BytesInFromSource, 0)
                    },
                ),
                bytes_in_from_destination: Some(
                    sample_for(id, MetricName::BytesInFromDestination, 0),
                ),
                bytes_out_to_source: Some(sample_for(id, MetricName::BytesOutToSource, 0)),
                bytes_out_to_destination: Some(
                    sample_for(id, MetricName::BytesOutToDestination, 0),
                ),
            },
        ),
        ..observation_for(id)
    };
    let result = evaluate(id, observation, Some(price_for(id)));
    assert(result == Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_nat_short_metric_lookback_is_unknown()
    ensures
        evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            Observation {
                metrics: Some(
                    MetricEvidence::Nat {
                        bytes_in_from_source: Some(
                            MetricSample {
                                interval: Some(Interval { start_hour: 100, end_hour: 435 }),
                                ..sample_spec(
                                    CheckId::NatSustainedZeroTraffic,
                                    MetricName::BytesInFromSource,
                                    0,
                                )
                            },
                        ),
                        bytes_in_from_destination: Some(
                            sample_spec(
                                CheckId::NatSustainedZeroTraffic,
                                MetricName::BytesInFromDestination,
                                0,
                            ),
                        ),
                        bytes_out_to_source: Some(
                            sample_spec(
                                CheckId::NatSustainedZeroTraffic,
                                MetricName::BytesOutToSource,
                                0,
                            ),
                        ),
                        bytes_out_to_destination: Some(
                            sample_spec(
                                CheckId::NatSustainedZeroTraffic,
                                MetricName::BytesOutToDestination,
                                0,
                            ),
                        ),
                    },
                ),
                ..observation_spec(CheckId::NatSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::NatSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch),
{
    let id = CheckId::NatSustainedZeroTraffic;
    let observation = Observation {
        metrics: Some(
            MetricEvidence::Nat {
                bytes_in_from_source: Some(
                    MetricSample {
                        interval: Some(Interval { start_hour: 100, end_hour: 435 }),
                        ..sample_for(id, MetricName::BytesInFromSource, 0)
                    },
                ),
                bytes_in_from_destination: Some(
                    sample_for(id, MetricName::BytesInFromDestination, 0),
                ),
                bytes_out_to_source: Some(sample_for(id, MetricName::BytesOutToSource, 0)),
                bytes_out_to_destination: Some(
                    sample_for(id, MetricName::BytesOutToDestination, 0),
                ),
            },
        ),
        ..observation_for(id)
    };
    let result = evaluate(id, observation, Some(price_for(id)));
    assert(result == Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_endpoint_short_price_quantity_is_unpriced()
    ensures
        match evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            observation_spec(CheckId::EndpointSustainedZeroTraffic),
            Some(
                PriceComponent {
                    quantity: 3_359_999_999_999i128,
                    ..price_spec(CheckId::EndpointSustainedZeroTraffic)
                },
            ),
        ) {
            Evaluation::Match(matched) => matched.decision == PriceDecision::Unpriced(
                UnpricedReason::UnprovenQuantity,
            ),
            _ => false,
        } && wnetwork02::spec::savings_spec(
            evaluate_spec(
                CheckId::EndpointSustainedZeroTraffic,
                observation_spec(CheckId::EndpointSustainedZeroTraffic),
                Some(
                    PriceComponent {
                        quantity: 3_359_999_999_999i128,
                        ..price_spec(CheckId::EndpointSustainedZeroTraffic)
                    },
                ),
            ),
        ) == None,
{
    let id = CheckId::EndpointSustainedZeroTraffic;
    let observation = observation_for(id);
    let price = PriceComponent { quantity: 3_359_999_999_999i128, ..price_for(id) };
    let result = evaluate(id, observation, Some(price));
    assert(result == evaluate_spec(
        id,
        observation_spec(id),
        Some(PriceComponent { quantity: 3_359_999_999_999i128, ..price_spec(id) }),
    ));
    reveal(wnetwork02::spec::evaluate_spec);
    reveal(wnetwork02::spec::policy_spec);
    reveal(wnetwork02::spec::interval_quantity_spec);
    reveal(wnetwork02::spec::expected_billable_quantity_spec);
    reveal(wnetwork02::spec::price_decision_spec);
    reveal(wnetwork02::spec::bind_metrics_spec);
    reveal(wnetwork02::spec::sample_bytes_spec);
    reveal(wnetwork02::spec::continuous_coverage_spec);
    reveal(wnetwork02::spec::amount_spec);
    assert(price.quantity == 3_359_999_999_999i128);
    assert(observation.endpoint_zones == Some(
        wnetwork02::endpoint_zone_evidence_spec(subject_spec(), 2),
    ));
    let quantity = wnetwork02::expected_billable_quantity(
        id,
        observation,
        Interval { start_hour: 100, end_hour: 268 },
        subject_for(),
    );
    match quantity {
        Some(actual_quantity) => assert(actual_quantity == 336 * wnetwork02::MONEY_SCALE),
        None => assert(false),
    }
    assert(interval_spec(id).end_hour == 268);
    assert(interval_spec(id).start_hour == 100);
    match result {
        Evaluation::Match(matched) => {
            assert(matched.evidence.interval == interval_spec(id));
            assert(matched.decision == PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity));
        },
        _ => assert(false),
    }
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
    assert(price.quantity == 3_359_999_999_999i128);
    assert(price.rate_minor_per_hour == 100_000_000);
    let actual = evaluate(id, observation, Some(price));
    assert(actual == evaluate_spec(
        id,
        observation,
        Some(PriceComponent { quantity: 3_359_999_999_999i128, ..price_spec(id) }),
    ));
    match actual {
        Evaluation::Match(matched) => assert(matched.decision == PriceDecision::Unpriced(
            UnpricedReason::UnprovenQuantity,
        )),
        _ => assert(false),
    }
}

fn production_endpoint_rate_change_derives_savings()
    ensures
        wnetwork02::spec::savings_spec(
            evaluate_spec(
                CheckId::EndpointSustainedZeroTraffic,
                observation_spec(CheckId::EndpointSustainedZeroTraffic),
                Some(
                    PriceComponent {
                        rate_minor_per_hour: 200,
                        ..price_spec(CheckId::EndpointSustainedZeroTraffic)
                    },
                ),
            ),
        ) == Some(67_200),
{
    let id = CheckId::EndpointSustainedZeroTraffic;
    reveal(wnetwork02::money_scale);
    reveal(wnetwork02::spec::evaluate_spec);
    reveal(wnetwork02::spec::price_decision_spec);
    reveal(wnetwork02::spec::expected_billable_quantity_spec);
    reveal(wnetwork02::spec::interval_quantity_spec);
    reveal(wnetwork02::spec::amount_spec);
    reveal(wnetwork02::spec::savings_spec);
    let price = PriceComponent { rate_minor_per_hour: 200, ..price_for(id) };
    let observation = observation_for(id);
    let quantity = wnetwork02::expected_billable_quantity(
        id,
        observation,
        Interval { start_hour: 100, end_hour: 268 },
        subject_for(),
    );
    match quantity {
        Some(actual_quantity) => assert(actual_quantity == price.quantity),
        None => assert(false),
    }
    let result = evaluate(id, observation, Some(price));
    assert(price.quantity == 3_360_000_000_000i128);
    assert(wnetwork02::spec::amount_spec(price.rate_minor_per_hour, price.quantity) == Some(
        67_200,
    ));
    let savings = result.savings_minor();
    assert(savings == Some(67_200i128));
    assert(wnetwork02::spec::savings_spec(result) == Some(67_200i128));
}

fn production_nat_missing_price_is_explicitly_unpriced()
    ensures
        match evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            observation_spec(CheckId::NatSustainedZeroTraffic),
            None,
        ) {
            Evaluation::Match(matched) => matched.decision == PriceDecision::Unpriced(
                UnpricedReason::MissingPriceEvidence,
            ),
            _ => false,
        },
{
    let id = CheckId::NatSustainedZeroTraffic;
    let result = evaluate(id, observation_for(id), None);
    assert(match result {
        Evaluation::Match(matched) => matched.decision == PriceDecision::Unpriced(
            UnpricedReason::MissingPriceEvidence,
        ),
        _ => false,
    });
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_endpoint_missing_price_is_explicitly_unpriced()
    ensures
        match evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            observation_spec(CheckId::EndpointSustainedZeroTraffic),
            None,
        ) {
            Evaluation::Match(matched) => matched.decision == PriceDecision::Unpriced(
                UnpricedReason::MissingPriceEvidence,
            ),
            _ => false,
        },
{
    let id = CheckId::EndpointSustainedZeroTraffic;
    let result = evaluate(id, observation_for(id), None);
    assert(match result {
        Evaluation::Match(matched) => matched.decision == PriceDecision::Unpriced(
            UnpricedReason::MissingPriceEvidence,
        ),
        _ => false,
    });
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_metric_resource_mismatch_is_unknown()
    ensures
        evaluate_spec(
            CheckId::EndpointSustainedZeroTraffic,
            Observation {
                metrics: Some(
                    MetricEvidence::Endpoint {
                        bytes_processed: Some(
                            MetricSample {
                                resource_id: Some("another-gateway"),
                                ..sample_spec(
                                    CheckId::EndpointSustainedZeroTraffic,
                                    MetricName::BytesProcessed,
                                    0,
                                )
                            },
                        ),
                    },
                ),
                ..observation_spec(CheckId::EndpointSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::EndpointSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::MetricResourceMismatch),
{
    let id = CheckId::EndpointSustainedZeroTraffic;
    let sample = MetricSample {
        resource_id: Some("another-gateway"),
        ..sample_for(id, MetricName::BytesProcessed, 0)
    };
    let observation = Observation {
        metrics: Some(MetricEvidence::Endpoint { bytes_processed: Some(sample) }),
        ..observation_for(id)
    };
    let result = evaluate(id, observation, Some(price_for(id)));
    proof {
        reveal_strlit("network-resource");
        reveal_strlit("another-gateway");
    }
    assert(result == Evaluation::Unknown(UnknownReason::MetricResourceMismatch));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_incomplete_datapoint_coverage_is_unknown()
    ensures
        evaluate_spec(
            CheckId::NatSustainedZeroTraffic,
            Observation {
                metrics: Some(
                    MetricEvidence::Nat {
                        bytes_in_from_source: Some(
                            MetricSample {
                                datapoint_count: Some(335),
                                ..sample_spec(
                                    CheckId::NatSustainedZeroTraffic,
                                    MetricName::BytesInFromSource,
                                    0,
                                )
                            },
                        ),
                        bytes_in_from_destination: Some(
                            sample_spec(
                                CheckId::NatSustainedZeroTraffic,
                                MetricName::BytesInFromDestination,
                                0,
                            ),
                        ),
                        bytes_out_to_source: Some(
                            sample_spec(
                                CheckId::NatSustainedZeroTraffic,
                                MetricName::BytesOutToSource,
                                0,
                            ),
                        ),
                        bytes_out_to_destination: Some(
                            sample_spec(
                                CheckId::NatSustainedZeroTraffic,
                                MetricName::BytesOutToDestination,
                                0,
                            ),
                        ),
                    },
                ),
                ..observation_spec(CheckId::NatSustainedZeroTraffic)
            },
            Some(price_spec(CheckId::NatSustainedZeroTraffic)),
        ) == Evaluation::Unknown(UnknownReason::IncompleteDatapointCoverage),
{
    let id = CheckId::NatSustainedZeroTraffic;
    let observation = Observation {
        metrics: Some(
            MetricEvidence::Nat {
                bytes_in_from_source: Some(
                    MetricSample {
                        datapoint_count: Some(335),
                        ..sample_for(id, MetricName::BytesInFromSource, 0)
                    },
                ),
                bytes_in_from_destination: Some(
                    sample_for(id, MetricName::BytesInFromDestination, 0),
                ),
                bytes_out_to_source: Some(sample_for(id, MetricName::BytesOutToSource, 0)),
                bytes_out_to_destination: Some(
                    sample_for(id, MetricName::BytesOutToDestination, 0),
                ),
            },
        ),
        ..observation_for(id)
    };
    let result = evaluate(id, observation, Some(price_for(id)));
    assert(result == Evaluation::Unknown(UnknownReason::IncompleteDatapointCoverage));
    assert(wnetwork02::spec::savings_spec(result) == None::<i128>);
}

fn production_continuous_coverage_counterexamples()
    ensures
        !continuous_coverage_spec(
            4,
            3600,
            &[0, 3600, 3600, 10800],
            Policy {
                lookback_hours: 3,
                ..wnetwork02::spec::policy_spec(CheckId::NatSustainedZeroTraffic)
            },
            Interval { start_hour: 0, end_hour: 3 },
        ) && !continuous_coverage_spec(
            4,
            3600,
            &[0, 1800, 7200, 10800],
            Policy {
                lookback_hours: 4,
                ..wnetwork02::spec::policy_spec(CheckId::NatSustainedZeroTraffic)
            },
            Interval { start_hour: 0, end_hour: 4 },
        ),
        continuous_coverage_spec(
            2,
            1800,
            &[0, 1800],
            Policy {
                lookback_hours: 1,
                ..wnetwork02::spec::policy_spec(CheckId::NatSustainedZeroTraffic)
            },
            Interval { start_hour: 0, end_hour: 1 },
        ),
{
    let duplicate_timestamps: [i64; 4] = [0, 3600, 3600, 10800];
    let gapped_timestamps: [i64; 4] = [0, 1800, 7200, 10800];
    let hourly_timestamps: [i64; 2] = [0, 1800];
    proof {
        reveal(wnetwork02::spec::continuous_coverage_spec);
    }
    let nat_policy = Policy {
        lookback_hours: 3,
        ..wnetwork02::policy(CheckId::NatSustainedZeroTraffic)
    };
    assert(duplicate_timestamps@[1] as int - duplicate_timestamps@[0] as int == 3600);
    assert(duplicate_timestamps@[2] as int - duplicate_timestamps@[1] as int == 0);
    assert(duplicate_timestamps@[2] as int - duplicate_timestamps@[1] as int != 3600);
    assert(!wnetwork02::spec::continuous_coverage_spec(
        4,
        3600,
        &duplicate_timestamps,
        nat_policy,
        Interval { start_hour: 0, end_hour: 3 },
    ));
    let duplicate = continuous_coverage(
        4,
        3600,
        &duplicate_timestamps,
        nat_policy,
        Interval { start_hour: 0, end_hour: 3 },
    );
    assert(!duplicate);
    let gapped_policy = Policy {
        lookback_hours: 4,
        ..wnetwork02::policy(CheckId::NatSustainedZeroTraffic)
    };
    assert(gapped_timestamps@[0] as int == 0);
    assert(gapped_timestamps@[1] as int - gapped_timestamps@[0] as int == 1800);
    assert(gapped_timestamps@[2] as int - gapped_timestamps@[1] as int == 5400);
    assert(gapped_timestamps@[2] as int - gapped_timestamps@[1] as int != 3600);
    assert(gapped_timestamps@[3] as int == 10800);
    assert(!wnetwork02::spec::continuous_coverage_spec(
        4,
        3600,
        &gapped_timestamps,
        gapped_policy,
        Interval { start_hour: 0, end_hour: 4 },
    ));
    let gapped = continuous_coverage(
        4,
        3600,
        &gapped_timestamps,
        gapped_policy,
        Interval { start_hour: 0, end_hour: 4 },
    );
    assert(!gapped);
    let hourly_policy = Policy {
        lookback_hours: 1,
        ..wnetwork02::policy(CheckId::NatSustainedZeroTraffic)
    };
    assert(hourly_timestamps@[0] as int == 0);
    assert(hourly_timestamps@[1] as int - hourly_timestamps@[0] as int == 1800);
    let hourly_coverage = continuous_coverage(
        2,
        1800,
        &hourly_timestamps,
        hourly_policy,
        Interval { start_hour: 0, end_hour: 1 },
    );
    assert(hourly_coverage);
}

fn main() {
}

} // verus!
