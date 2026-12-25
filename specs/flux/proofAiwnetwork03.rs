#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork03.rs"]
mod production;

#[flux::sig(fn() -> bool[true])]
pub fn vpn_below_threshold_is_idle() -> bool {
    production::vpn_signal_is_idle(true, 0, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_traffic_is_not_credible_idle_evidence() -> bool {
    !production::vpn_signal_is_idle(true, -1, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_lookback_is_complete() -> bool {
    production::interval_admits(2_592_000_000, 2_592_000_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn short_lookback_is_not_complete() -> bool {
    production::interval_admits(2_591_999_999, 2_592_000_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn empty_interval_is_not_complete() -> bool {
    production::interval_admits(0, 2_592_000_000)
}

#[flux::sig(fn() -> bool[true])]
pub fn complete_idle_vpn_matches_production_policy() -> bool {
    production::vpn_signal_is_idle(true, 0, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn active_tunnel_is_rejected_by_production_policy() -> bool {
    !production::vpn_signal_is_idle(true, 1_000_000, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn late_active_vpn_sample_is_no_match() -> bool {
    let scope = production::DependencyScope {
        account: 42,
        region: 7,
    };
    let series = production::VpnSeries {
        samples: [
            production::VpnSample {
                day_offset: 0,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 1,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 2,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 3,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 4,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 5,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 6,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 7,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 8,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 9,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 10,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 11,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 12,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 13,
                tunnels_up: 1,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 14,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 15,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 16,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 17,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 18,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 19,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 20,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 21,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 22,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 23,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 24,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 25,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 26,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 27,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 28,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
            production::VpnSample {
                day_offset: 29,
                tunnels_up: 0,
                traffic_bytes: 0,
            },
        ],
        present: [true; production::VPN_SERIES_DAYS],
    };
    let observation = production::Observation {
        policy: production::PolicyId::VpnSustainedIdle,
        subject: Some(202),
        kind: Some(production::NetworkKind::VpnConnection),
        source: Some(production::EvidenceSource::CloudWatchVpnTunnelMetrics),
        unit: Some(production::Unit::Bytes),
        interval: Some(production::Interval {
            start_ms: 0,
            end_ms: 2_592_000_000,
        }),
        subject_scope: Some(scope),
        dependency_scope: Some(scope),
        provenance: Some(production::Provenance::AwsCloudWatch),
        attachments: None,
        routes: None,
        bytes: None,
        series: Some(series),
        protection: Some(production::Protection::Unprotected),
        quantity: None,
    };
    let decision = production::classify(observation, production::rule_for(observation.policy));
    assert!(decision == production::Decision::NoMatch);
    true
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_transit_gateway_bytes_is_unknown() -> bool {
    let scope = production::DependencyScope {
        account: 42,
        region: 7,
    };
    let observation = production::Observation {
        policy: production::PolicyId::EmptyTransitGateway,
        subject: Some(101),
        kind: Some(production::NetworkKind::TransitGateway),
        source: Some(production::EvidenceSource::Ec2TransitGatewayAttachments),
        unit: Some(production::Unit::Attachments),
        interval: Some(production::Interval {
            start_ms: 0,
            end_ms: 2_592_000_000,
        }),
        subject_scope: Some(scope),
        dependency_scope: Some(scope),
        provenance: Some(production::Provenance::AwsEc2Api),
        attachments: Some(0),
        routes: Some(0),
        bytes: Some(-1),
        series: None,
        protection: Some(production::Protection::Unprotected),
        quantity: None,
    };
    let decision = production::classify(observation, production::rule_for(observation.policy));
    assert!(decision == production::Decision::Unknown(production::UnknownReason::InvalidSignal));
    true
}

#[flux::sig(fn() -> bool[true])]
pub fn quiet_transit_gateway_matches() -> bool {
    let scope = production::DependencyScope {
        account: 42,
        region: 7,
    };
    let observation = production::Observation {
        policy: production::PolicyId::EmptyTransitGateway,
        subject: Some(101),
        kind: Some(production::NetworkKind::TransitGateway),
        source: Some(production::EvidenceSource::Ec2TransitGatewayAttachments),
        unit: Some(production::Unit::Attachments),
        interval: Some(production::Interval {
            start_ms: 0,
            end_ms: 2_592_000_000,
        }),
        subject_scope: Some(scope),
        dependency_scope: Some(scope),
        provenance: Some(production::Provenance::AwsEc2Api),
        attachments: Some(0),
        routes: Some(0),
        bytes: Some(0),
        series: None,
        protection: Some(production::Protection::Unprotected),
        quantity: None,
    };
    let decision = production::classify(observation, production::rule_for(observation.policy));
    assert!(decision == production::Decision::Match);
    true
}
