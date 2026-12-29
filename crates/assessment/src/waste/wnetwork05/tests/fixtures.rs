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

use super::super::*;

pub const START_MS: u64 = 1_700_000_000_000;
pub const END_MS: u64 = 1_700_003_600_000;
pub const TWO_HOUR_END_MS: u64 = 1_700_007_200_000;
pub const LOOKBACK_END_MS: u64 = 1_702_592_000_000;
pub const OVER_LOOKBACK_END_MS: u64 = 1_702_598_800_000;

#[derive(Clone, Copy, Debug)]
pub enum Mutation {
    None,
    MissingSubject,
    MissingKind,
    MissingSource,
    MissingInterval,
    MissingDependencyScope,
    MissingSignal,
    MissingQuantity,
    MissingSignalField,
    MissingEndpointType,
    MissingEndpointState,
    MissingEndpointCount,
    WrongKind,
    WrongSource,
    WrongSignal,
    IpamAssociated,
    EndpointActive,
    ActiveFlag,
    EndpointGateway,
    EndpointPending,
    EndpointDeleted,
    QuantityZero,
    QuantityWrongUnit,
    QuantityWrongSource,
    QuantityWrongProvenance,
    QuantityWrongSubject,
    IntervalZero,
    IntervalPartialHour,
    IntervalTooLong,
    IntervalFuture,
    IntervalStale,
    IntervalLookbackExact,
    IntervalLookbackOutside,
    IntervalDurationLookbackExact,
    IntervalDurationLookbackOutside,
    ScopeIncomplete,
    EndpointRoutesMissing,
    EndpointRoutesPartial,
    EndpointDnsMissing,
    EndpointDnsPartial,
    EndpointConsumersMissing,
    EndpointConsumersPartial,
    EndpointScopeIdentityMismatch,
    EndpointResourceIdentityMissing,
    EndpointScopeShort,
    EndpointShared,
    EndpointPrivateDns,
    PriceMissing,
    PriceWrongUnit,
    PriceZero,
    PriceBelow,
    PriceExact,
    PriceAbove,
    PriceOverflow,
    Protected,
    Retention,
    ProtectedAndRetention,
    EmptySubject,
    IpamResourcePresentEmpty,
    EndpointCountTwo,
    QuantityOneIpam,
    QuantityTwoEndpoint,
    PriceOne,
    PriceMax,
    IntervalTwoHours,
    IntervalAgeOneMs,
    IntervalAgeLookback,
    IntervalAgeLookbackPlusOne,
    ScopeTrue,
    ScopeFalse,
    SignalIpamNull,
    SignalIpamMissing,
    SignalEndpointZero,
    SignalEndpointMissing,
    PriceAws,
    PriceOtherUnit,
    QuantityAddressUnit,
    QuantityEndpointUnit,
    ProvenanceCidr,
    ProvenanceInventory,
    SourceIpam,
    SourceEndpoint,
    KindIpam,
    KindEndpoint,
    SubjectOther,
    DuplicateSubjectSame,
    ConflictingPrice,
    IntervalReversed,
    QuantityMax,
    ProtectedUnpriced,
}

#[derive(Clone, Copy, Debug)]
pub enum Expect {
    Priced(u64),
    Zero,
    Unpriced,
    Excluded(ExclusionReason),
    Unknown(UnknownReason),
    NoMatch(NoMatchReason),
}

pub fn interval() -> Interval {
    Interval {
        start_ms: START_MS,
        end_ms: END_MS,
        as_of_ms: END_MS,
    }
}

pub fn base(id: PolicyId) -> NetworkObservation<'static> {
    match id {
        PolicyId::UnassociatedIpamAllocationCost => NetworkObservation {
            id,
            subject: Some("ipam-allocation-1"),
            resource_identity: None,
            kind: Some(NetworkKind::IpamPoolAllocation),
            source: Some(AwsSource::Ec2DescribeIpamPoolAllocations),
            interval: Some(Interval {
                start_ms: START_MS,
                end_ms: LOOKBACK_END_MS + HOUR_MS,
                as_of_ms: LOOKBACK_END_MS + HOUR_MS,
            }),
            inventory_scope: Some(InventoryScope::Complete),
            endpoint_scope: None,
            signal: Some(Signal::IpamAllocation {
                resource_id: Some(None),
            }),
            quantity: Some(ProvenQuantity {
                subject: "ipam-allocation-1",
                value: 1000,
                unit: Unit::Address,
                source: AwsSource::Ec2DescribeIpamPoolAllocations,
                provenance: Provenance::AllocationCidr,
            }),
            prices: EndpointPriceComponents {
                eni_hourly: None,
                data_processing: None,
            },
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        },
        PolicyId::OrphanedInterfaceEndpoint => NetworkObservation {
            id,
            subject: Some("endpoint-1"),
            resource_identity: Some(("123456789012", "us-east-1", "endpoint-1")),
            kind: Some(NetworkKind::VpcEndpoint),
            source: Some(AwsSource::Ec2DescribeVpcEndpoints),
            interval: Some(interval()),
            inventory_scope: Some(InventoryScope::Complete),
            endpoint_scope: Some(NetworkScopeEvidence {
                account: "123456789012",
                region: "us-east-1",
                subject: "endpoint-1",
                vpc_id: "vpc-1",
                interval: Interval {
                    start_ms: START_MS - LOOKBACK_MS,
                    end_ms: END_MS,
                    as_of_ms: END_MS,
                },
                routes: ScopeCompleteness::Complete,
                dns: ScopeCompleteness::Complete,
                service_consumers: ScopeCompleteness::Complete,
                evidence_reference: [1; 32],
                routes_consumer: false,
                dns_consumer: false,
                service_consumer: false,
                shared: false,
                private_dns_enabled: false,
                data_bytes: Some(0),
            }),
            signal: Some(Signal::InterfaceEndpoint {
                endpoint_type: Some(EndpointType::Interface),
                state: Some(EndpointState::Available),
                network_interface_count: Some(0),
            }),
            quantity: Some(ProvenQuantity {
                subject: "endpoint-1",
                value: 1,
                unit: Unit::Endpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                provenance: Provenance::EndpointInventory,
            }),
            prices: EndpointPriceComponents {
                eni_hourly: Some(PriceQuote {
                    unit: Unit::Endpoint,
                    micro_usd_per_unit_hour: 1_000_000,
                    source: PriceSource::AwsPricing,
                    queried_at_ms: 0,
                    effective_start_ms: 0,
                    effective_end_ms: None,
                    partition_code: 0,
                    region_bytes: std::array::from_fn(|index| match index {
                        0 => b'u',
                        1 => b's',
                        2 => b'-',
                        3 => b'e',
                        4 => b'a',
                        5 => b's',
                        6 => b't',
                        7 => b'-',
                        8 => b'1',
                        _ => 0,
                    }),
                    region_len: 9,
                }),
                data_processing: None,
            },
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        },
    }
}

fn other_kind(id: PolicyId) -> NetworkKind {
    match id {
        PolicyId::UnassociatedIpamAllocationCost => NetworkKind::VpcEndpoint,
        PolicyId::OrphanedInterfaceEndpoint => NetworkKind::IpamPoolAllocation,
    }
}

fn other_source(id: PolicyId) -> AwsSource {
    match id {
        PolicyId::UnassociatedIpamAllocationCost => AwsSource::Ec2DescribeVpcEndpoints,
        PolicyId::OrphanedInterfaceEndpoint => AwsSource::Ec2DescribeIpamPoolAllocations,
    }
}

fn other_unit(id: PolicyId) -> Unit {
    match id {
        PolicyId::UnassociatedIpamAllocationCost => Unit::Endpoint,
        PolicyId::OrphanedInterfaceEndpoint => Unit::Address,
    }
}

fn other_provenance(id: PolicyId) -> Provenance {
    match id {
        PolicyId::UnassociatedIpamAllocationCost => Provenance::EndpointInventory,
        PolicyId::OrphanedInterfaceEndpoint => Provenance::AllocationCidr,
    }
}

fn ipam_signal(resource_id: Option<Option<&'static str>>) -> Signal<'static> {
    Signal::IpamAllocation { resource_id }
}

fn endpoint_signal(
    endpoint_type: Option<EndpointType>,
    state: Option<EndpointState>,
    count: Option<u64>,
) -> Signal<'static> {
    Signal::InterfaceEndpoint {
        endpoint_type,
        state,
        network_interface_count: count,
    }
}

pub fn fixture(id: PolicyId, mutation: Mutation) -> NetworkObservation<'static> {
    let mut value = base(id);
    match mutation {
        Mutation::None
        | Mutation::PriceExact
        | Mutation::PriceAws
        | Mutation::ScopeTrue
        | Mutation::DuplicateSubjectSame => {}
        Mutation::MissingSubject => value.subject = None,
        Mutation::EmptySubject => value.subject = Some(""),
        Mutation::MissingKind => value.kind = None,
        Mutation::MissingSource => value.source = None,
        Mutation::MissingInterval => value.interval = None,
        Mutation::MissingDependencyScope => value.inventory_scope = None,
        Mutation::MissingSignal => value.signal = None,
        Mutation::MissingQuantity => value.quantity = None,
        Mutation::MissingSignalField => match id {
            PolicyId::UnassociatedIpamAllocationCost => {
                value.signal = Some(ipam_signal(None));
            }
            PolicyId::OrphanedInterfaceEndpoint => {
                value.signal = Some(endpoint_signal(
                    Some(EndpointType::Interface),
                    Some(EndpointState::Available),
                    None,
                ));
            }
        },
        Mutation::MissingEndpointType
        | Mutation::MissingEndpointState
        | Mutation::MissingEndpointCount => match id {
            PolicyId::UnassociatedIpamAllocationCost => {
                value.signal = Some(ipam_signal(None));
            }
            PolicyId::OrphanedInterfaceEndpoint => {
                let signal = match mutation {
                    Mutation::MissingEndpointType => {
                        endpoint_signal(None, Some(EndpointState::Available), Some(0))
                    }
                    Mutation::MissingEndpointState => {
                        endpoint_signal(Some(EndpointType::Interface), None, Some(0))
                    }
                    _ => endpoint_signal(
                        Some(EndpointType::Interface),
                        Some(EndpointState::Available),
                        None,
                    ),
                };
                value.signal = Some(signal);
            }
        },
        Mutation::WrongKind => value.kind = Some(other_kind(id)),
        Mutation::WrongSource => value.source = Some(other_source(id)),
        Mutation::WrongSignal => match id {
            PolicyId::UnassociatedIpamAllocationCost => {
                value.signal = Some(endpoint_signal(
                    Some(EndpointType::Interface),
                    Some(EndpointState::Available),
                    Some(0),
                ));
            }
            PolicyId::OrphanedInterfaceEndpoint => {
                value.signal = Some(ipam_signal(Some(None)));
            }
        },
        Mutation::IpamAssociated | Mutation::EndpointActive => match id {
            PolicyId::UnassociatedIpamAllocationCost => {
                value.signal = Some(ipam_signal(Some(Some("eni-attached"))));
            }
            PolicyId::OrphanedInterfaceEndpoint => {
                value.signal = Some(endpoint_signal(
                    Some(EndpointType::Interface),
                    Some(EndpointState::Available),
                    Some(1),
                ));
            }
        },
        Mutation::ActiveFlag => value.active_counterexample = true,
        Mutation::EndpointGateway | Mutation::EndpointPending | Mutation::EndpointDeleted => {
            match id {
                PolicyId::UnassociatedIpamAllocationCost => {
                    value.signal = Some(endpoint_signal(
                        Some(EndpointType::Interface),
                        Some(EndpointState::Available),
                        Some(0),
                    ));
                }
                PolicyId::OrphanedInterfaceEndpoint => {
                    let (kind, state) = match mutation {
                        Mutation::EndpointGateway => {
                            (EndpointType::Gateway, EndpointState::Available)
                        }
                        Mutation::EndpointPending => {
                            (EndpointType::Interface, EndpointState::Pending)
                        }
                        _ => (EndpointType::Interface, EndpointState::Deleted),
                    };
                    value.signal = Some(endpoint_signal(Some(kind), Some(state), Some(0)));
                }
            }
        }
        Mutation::QuantityZero => {
            if let Some(quantity) = value.quantity.as_mut() {
                quantity.value = 0;
            }
        }
        Mutation::QuantityMax => {
            if let Some(quantity) = value.quantity.as_mut() {
                quantity.value = u64::MAX;
            }
        }
        Mutation::QuantityWrongUnit => {
            if let Some(quantity) = value.quantity.as_mut() {
                quantity.unit = other_unit(id);
            }
        }
        Mutation::QuantityWrongSource => {
            if let Some(quantity) = value.quantity.as_mut() {
                quantity.source = other_source(id);
            }
        }
        Mutation::QuantityWrongProvenance => {
            if let Some(quantity) = value.quantity.as_mut() {
                quantity.provenance = other_provenance(id);
            }
        }
        Mutation::QuantityWrongSubject => {
            if let Some(quantity) = value.quantity.as_mut() {
                quantity.subject = "different-subject";
            }
        }
        Mutation::IntervalZero => {
            value.interval = Some(Interval {
                start_ms: START_MS,
                end_ms: START_MS,
                as_of_ms: START_MS,
            });
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.end_ms = START_MS;
                scope.interval.start_ms = START_MS.saturating_sub(LOOKBACK_MS);
                scope.interval.as_of_ms = START_MS;
            }
        }
        Mutation::IntervalReversed => {
            value.interval = Some(Interval {
                start_ms: END_MS,
                end_ms: START_MS,
                as_of_ms: END_MS,
            });
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.end_ms = START_MS;
                scope.interval.start_ms = END_MS.saturating_sub(LOOKBACK_MS);
                scope.interval.as_of_ms = END_MS;
            }
        }
        Mutation::IntervalPartialHour => {
            value.interval = Some(Interval {
                start_ms: START_MS,
                end_ms: START_MS.saturating_add(1),
                as_of_ms: START_MS.saturating_add(1),
            });
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.end_ms = START_MS.saturating_add(1);
                scope.interval.start_ms = START_MS.saturating_sub(LOOKBACK_MS);
                scope.interval.as_of_ms = START_MS.saturating_add(1);
            }
        }
        Mutation::IntervalTooLong | Mutation::IntervalDurationLookbackOutside => {
            value.interval = Some(Interval {
                start_ms: START_MS,
                end_ms: OVER_LOOKBACK_END_MS,
                as_of_ms: OVER_LOOKBACK_END_MS,
            });
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.end_ms = OVER_LOOKBACK_END_MS;
                scope.interval.start_ms = START_MS;
                scope.interval.as_of_ms = OVER_LOOKBACK_END_MS;
            }
        }
        Mutation::IntervalFuture => {
            value.interval = Some(Interval {
                start_ms: START_MS,
                end_ms: END_MS,
                as_of_ms: START_MS,
            });
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.end_ms = END_MS;
                scope.interval.start_ms = START_MS.saturating_sub(LOOKBACK_MS);
                scope.interval.as_of_ms = START_MS;
            }
        }
        Mutation::IntervalStale
        | Mutation::IntervalLookbackOutside
        | Mutation::IntervalAgeLookbackPlusOne => {
            let age = match mutation {
                Mutation::IntervalStale => LOOKBACK_MS.saturating_add(HOUR_MS),
                Mutation::IntervalLookbackOutside | Mutation::IntervalAgeLookbackPlusOne => {
                    LOOKBACK_MS.saturating_add(1)
                }
                _ => 0,
            };
            value.interval = Some(Interval {
                start_ms: START_MS,
                end_ms: END_MS,
                as_of_ms: END_MS.saturating_add(age),
            });
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.end_ms = END_MS;
                scope.interval.start_ms = START_MS.saturating_sub(LOOKBACK_MS);
                scope.interval.as_of_ms = END_MS.saturating_add(age);
            }
        }
        Mutation::IntervalLookbackExact | Mutation::IntervalAgeLookback => {
            value.interval = Some(Interval {
                start_ms: START_MS,
                end_ms: END_MS,
                as_of_ms: END_MS.saturating_add(LOOKBACK_MS),
            });
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.as_of_ms = END_MS.saturating_add(LOOKBACK_MS);
            }
        }
        Mutation::IntervalDurationLookbackExact => {
            value.interval = Some(Interval {
                start_ms: START_MS,
                end_ms: LOOKBACK_END_MS,
                as_of_ms: LOOKBACK_END_MS,
            });
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.end_ms = LOOKBACK_END_MS;
                scope.interval.as_of_ms = LOOKBACK_END_MS;
            }
        }
        Mutation::ScopeIncomplete | Mutation::ScopeFalse => {
            value.inventory_scope = Some(InventoryScope::Incomplete)
        }
        Mutation::EndpointRoutesMissing => {
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.routes = ScopeCompleteness::Missing;
            }
        }
        Mutation::EndpointRoutesPartial => {
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.routes = ScopeCompleteness::Partial;
            }
        }
        Mutation::EndpointDnsMissing => {
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.dns = ScopeCompleteness::Missing;
            }
        }
        Mutation::EndpointDnsPartial => {
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.dns = ScopeCompleteness::Partial;
            }
        }
        Mutation::EndpointConsumersMissing => {
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.service_consumers = ScopeCompleteness::Missing;
            }
        }
        Mutation::EndpointConsumersPartial => {
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.service_consumers = ScopeCompleteness::Partial;
            }
        }
        Mutation::EndpointScopeIdentityMismatch => {
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.account = "000000000000";
            }
        }
        Mutation::EndpointResourceIdentityMissing => value.resource_identity = None,
        Mutation::EndpointScopeShort => {
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.start_ms = scope
                    .interval
                    .end_ms
                    .saturating_sub(LOOKBACK_MS)
                    .saturating_add(1);
            }
        }
        Mutation::EndpointShared => {
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.shared = true;
            }
        }
        Mutation::EndpointPrivateDns => {
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.private_dns_enabled = true;
            }
        }
        Mutation::PriceMissing => value.prices.eni_hourly = None,
        Mutation::PriceWrongUnit | Mutation::PriceOtherUnit => {
            if let Some(price) = value.prices.eni_hourly.as_mut() {
                price.unit = other_unit(id);
            }
        }
        Mutation::PriceZero => {
            if let Some(price) = value.prices.eni_hourly.as_mut() {
                price.micro_usd_per_unit_hour = 0;
            }
        }
        Mutation::PriceBelow => {
            if let Some(price) = value.prices.eni_hourly.as_mut() {
                price.micro_usd_per_unit_hour = match id {
                    PolicyId::UnassociatedIpamAllocationCost => 999,
                    PolicyId::OrphanedInterfaceEndpoint => 999_999,
                };
            }
        }
        Mutation::PriceAbove | Mutation::ConflictingPrice => {
            if let Some(price) = value.prices.eni_hourly.as_mut() {
                price.micro_usd_per_unit_hour = match id {
                    PolicyId::UnassociatedIpamAllocationCost => 1001,
                    PolicyId::OrphanedInterfaceEndpoint => 1_000_001,
                };
            }
        }
        Mutation::PriceOverflow => {
            if let Some(price) = value.prices.eni_hourly.as_mut() {
                price.micro_usd_per_unit_hour = u64::MAX;
            }
            match id {
                PolicyId::UnassociatedIpamAllocationCost => {
                    if let Some(quantity) = value.quantity.as_mut() {
                        quantity.value = u64::MAX;
                    }
                }
                PolicyId::OrphanedInterfaceEndpoint => {
                    value.interval = Some(Interval {
                        start_ms: START_MS,
                        end_ms: LOOKBACK_END_MS,
                        as_of_ms: LOOKBACK_END_MS,
                    });
                }
            }
        }
        Mutation::Protected => value.protected = true,
        Mutation::ProtectedUnpriced => {
            value.protected = true;
            value.prices.eni_hourly = None;
        }
        Mutation::Retention => value.retention_blocks_cleanup = true,
        Mutation::ProtectedAndRetention => {
            value.protected = true;
            value.retention_blocks_cleanup = true;
        }
        Mutation::IpamResourcePresentEmpty => match id {
            PolicyId::UnassociatedIpamAllocationCost => {
                value.signal = Some(ipam_signal(Some(Some(""))));
            }
            PolicyId::OrphanedInterfaceEndpoint => {
                value.signal = Some(endpoint_signal(
                    Some(EndpointType::Interface),
                    Some(EndpointState::Available),
                    Some(1),
                ));
            }
        },
        Mutation::EndpointCountTwo => {
            if id == PolicyId::OrphanedInterfaceEndpoint {
                value.signal = Some(endpoint_signal(
                    Some(EndpointType::Interface),
                    Some(EndpointState::Available),
                    Some(2),
                ));
            }
        }
        Mutation::QuantityOneIpam | Mutation::QuantityTwoEndpoint => {
            if let Some(quantity) = value.quantity.as_mut() {
                quantity.value = match (id, mutation) {
                    (PolicyId::UnassociatedIpamAllocationCost, Mutation::QuantityOneIpam) => 1,
                    (PolicyId::UnassociatedIpamAllocationCost, Mutation::QuantityTwoEndpoint) => 2,
                    (PolicyId::OrphanedInterfaceEndpoint, Mutation::QuantityOneIpam) => 1,
                    (PolicyId::OrphanedInterfaceEndpoint, Mutation::QuantityTwoEndpoint) => 2,
                    _ => 1,
                };
            }
        }
        Mutation::PriceOne => {
            if let Some(price) = value.prices.eni_hourly.as_mut() {
                price.micro_usd_per_unit_hour = 1;
            }
        }
        Mutation::PriceMax => {
            if let Some(price) = value.prices.eni_hourly.as_mut() {
                price.micro_usd_per_unit_hour = u64::MAX;
            }
        }
        Mutation::IntervalTwoHours => {
            value.interval = Some(Interval {
                start_ms: START_MS,
                end_ms: TWO_HOUR_END_MS,
                as_of_ms: TWO_HOUR_END_MS,
            });
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.end_ms = TWO_HOUR_END_MS;
            }
        }
        Mutation::IntervalAgeOneMs => {
            value.interval = Some(Interval {
                start_ms: START_MS,
                end_ms: END_MS,
                as_of_ms: END_MS.saturating_add(1),
            });
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.interval.as_of_ms = END_MS.saturating_add(1);
            }
        }
        Mutation::SignalIpamNull => {
            if id == PolicyId::OrphanedInterfaceEndpoint {
                value.signal = Some(ipam_signal(Some(None)));
            }
        }
        Mutation::SignalIpamMissing => match id {
            PolicyId::UnassociatedIpamAllocationCost => value.signal = Some(ipam_signal(None)),
            PolicyId::OrphanedInterfaceEndpoint => value.signal = Some(ipam_signal(Some(None))),
        },
        Mutation::SignalEndpointZero => {
            if id == PolicyId::UnassociatedIpamAllocationCost {
                value.signal = Some(endpoint_signal(
                    Some(EndpointType::Interface),
                    Some(EndpointState::Available),
                    Some(0),
                ));
            }
        }
        Mutation::SignalEndpointMissing => match id {
            PolicyId::UnassociatedIpamAllocationCost => {
                value.signal = Some(endpoint_signal(
                    Some(EndpointType::Interface),
                    Some(EndpointState::Available),
                    Some(0),
                ));
            }
            PolicyId::OrphanedInterfaceEndpoint => {
                value.signal = Some(endpoint_signal(
                    Some(EndpointType::Interface),
                    Some(EndpointState::Available),
                    None,
                ));
            }
        },
        Mutation::QuantityAddressUnit | Mutation::QuantityEndpointUnit => {
            if let Some(quantity) = value.quantity.as_mut() {
                let requested = match mutation {
                    Mutation::QuantityAddressUnit => Unit::Address,
                    _ => Unit::Endpoint,
                };
                let own = match id {
                    PolicyId::UnassociatedIpamAllocationCost => Unit::Address,
                    PolicyId::OrphanedInterfaceEndpoint => Unit::Endpoint,
                };
                if requested != own {
                    quantity.unit = requested;
                }
            }
        }
        Mutation::ProvenanceCidr | Mutation::ProvenanceInventory => {
            if let Some(quantity) = value.quantity.as_mut() {
                let requested = match mutation {
                    Mutation::ProvenanceCidr => Provenance::AllocationCidr,
                    _ => Provenance::EndpointInventory,
                };
                let own = match id {
                    PolicyId::UnassociatedIpamAllocationCost => Provenance::AllocationCidr,
                    PolicyId::OrphanedInterfaceEndpoint => Provenance::EndpointInventory,
                };
                if requested != own {
                    quantity.provenance = requested;
                }
            }
        }
        Mutation::SourceIpam | Mutation::SourceEndpoint => {
            if let Some(quantity) = value.quantity.as_mut() {
                let requested = match mutation {
                    Mutation::SourceIpam => AwsSource::Ec2DescribeIpamPoolAllocations,
                    _ => AwsSource::Ec2DescribeVpcEndpoints,
                };
                let own = match id {
                    PolicyId::UnassociatedIpamAllocationCost => {
                        AwsSource::Ec2DescribeIpamPoolAllocations
                    }
                    PolicyId::OrphanedInterfaceEndpoint => AwsSource::Ec2DescribeVpcEndpoints,
                };
                if requested != own {
                    quantity.source = requested;
                }
            }
        }
        Mutation::KindIpam | Mutation::KindEndpoint => {
            let requested = match mutation {
                Mutation::KindIpam => NetworkKind::IpamPoolAllocation,
                _ => NetworkKind::VpcEndpoint,
            };
            let own = match id {
                PolicyId::UnassociatedIpamAllocationCost => NetworkKind::IpamPoolAllocation,
                PolicyId::OrphanedInterfaceEndpoint => NetworkKind::VpcEndpoint,
            };
            if requested != own {
                value.kind = Some(requested);
            }
        }
        Mutation::SubjectOther => {
            value.subject = Some("another-subject");
            if let Some(quantity) = value.quantity.as_mut() {
                quantity.subject = "another-subject";
            }
            if let Some((account, region, _)) = value.resource_identity {
                value.resource_identity = Some((account, region, "another-subject"));
            }
            if let Some(scope) = value.endpoint_scope.as_mut() {
                scope.subject = "another-subject";
            }
        }
    }
    value
}

fn assert_match(
    observation: &NetworkObservation<'_>,
    actual: Assessment<'_>,
    expected_decision: CostDecision,
    expected_remediation: Option<Remediation>,
) {
    match actual {
        Assessment::Match {
            id,
            evidence,
            decision,
            remediation,
        } => {
            assert_eq!(id, observation.id);
            assert_eq!(Some(evidence.subject), observation.subject);
            assert_eq!(Some(evidence.kind), observation.kind);
            assert_eq!(Some(evidence.source), observation.source);
            assert_eq!(Some(evidence.interval), observation.interval);
            let Some(interval) = observation.interval else {
                assert!(false, "matched evidence has an interval");
                return;
            };
            let Some(duration_ms) = interval.end_ms.checked_sub(interval.start_ms) else {
                assert!(false, "matched evidence interval is ordered");
                return;
            };
            let Some(hours) = duration_ms.checked_div(HOUR_MS) else {
                assert!(false, "hour duration is nonzero");
                return;
            };
            assert_eq!(evidence.hours, hours);
            assert_eq!(Some(evidence.signal), observation.signal);
            assert_eq!(Some(evidence.quantity), observation.quantity);
            assert_eq!(evidence.prices, observation.prices);
            assert_eq!(decision, expected_decision);
            assert_eq!(remediation, expected_remediation);
        }
        other => {
            assert!(false, "expected a match, got {other:?}");
        }
    }
}

fn expected_remediation(id: PolicyId) -> Option<Remediation> {
    Some(match id {
        PolicyId::UnassociatedIpamAllocationCost => Remediation::ReviewAndReleaseIpamAllocation,
        PolicyId::OrphanedInterfaceEndpoint => Remediation::ReviewAndDeleteOrphanedEndpoint,
    })
}

pub fn assert_control(observation: NetworkObservation<'static>, expected: Expect) {
    assert_network_control(observation, expected);
}

pub fn assert_endpoint_control(mut observation: NetworkObservation<'static>, expected: Expect) {
    if observation.id == PolicyId::OrphanedInterfaceEndpoint
        && !matches!(
            expected,
            Expect::Unknown(
                UnknownReason::InvalidInterval
                    | UnknownReason::ObservationOutsideLookback
                    | UnknownReason::EndpointScopeIntervalMismatch
                    | UnknownReason::EndpointScopeTooShort
            )
        )
    {
        if let (Some(interval), Some(scope)) =
            (observation.interval, observation.endpoint_scope.as_mut())
        {
            scope.interval.end_ms = interval.end_ms;
            scope.interval.start_ms = scope.interval.start_ms.min(interval.start_ms);
            scope.interval.as_of_ms = interval.as_of_ms;
        }
    }
    assert_network_control(observation, expected);
}

fn assert_network_control(observation: NetworkObservation<'static>, expected: Expect) {
    let actual = assess(observation);
    assert_eq!(actual.id(), observation.id);
    match expected {
        Expect::Priced(amount) => assert_match(
            &observation,
            actual,
            CostDecision::Priced {
                amount_micro_usd: amount,
            },
            expected_remediation(observation.id),
        ),
        Expect::Zero => assert_match(&observation, actual, CostDecision::CredibleZero, None),
        Expect::Unpriced => assert_match(
            &observation,
            actual,
            CostDecision::Unpriced {
                reason: UnpricedReason::MissingPrice,
            },
            expected_remediation(observation.id),
        ),
        Expect::Excluded(reason) => assert_match(
            &observation,
            actual,
            CostDecision::Excluded { reason },
            None,
        ),
        Expect::Unknown(reason) => assert_eq!(
            actual,
            Assessment::Unknown {
                id: observation.id,
                reason
            }
        ),
        Expect::NoMatch(reason) => assert_eq!(
            actual,
            Assessment::NoMatch {
                id: observation.id,
                reason
            }
        ),
    }
}
