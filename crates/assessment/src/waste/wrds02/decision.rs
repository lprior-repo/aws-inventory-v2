#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    IdleReader,
    UnusedProxy,
}

impl CheckId {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            CheckId::IdleReader => "rds.idle_reader"@,
            CheckId::UnusedProxy => "rds.unused_proxy"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::IdleReader => "rds.idle_reader",
            CheckId::UnusedProxy => "rds.unused_proxy",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::IdleReader => b"rds.idle_reader",
            CheckId::UnusedProxy => b"rds.unused_proxy",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    ReaderInstance,
    Proxy,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    DeletionProtection,
    BackupRetention,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsEvidence {
    pub kind: ResourceKind,
    /// Aurora reader connections or proxy client connections observed in the 720-hour window.
    pub connections_in_window: Option<i128>,
    /// True only when the full 720-hour connection metric window is present.
    pub connection_metrics_complete: Option<bool>,
    /// Exact billed reader-hours in DecimalScaled hour units, bound to billed_resource_digest.
    pub billed_reader_hours_scaled: Option<i128>,
    pub billed_resource_digest: Option<[u8; 32]>,
    /// Proxy backend connections observed in the same 720-hour window.
    pub backend_connections_in_window: Option<i128>,
    pub is_reader: Option<bool>,
    pub no_failover_duty: Option<bool>,
    pub no_read_capacity_duty: Option<bool>,
    pub lookback_hours: Option<i128>,
    pub target_references_complete: Option<bool>,
    pub consumer_scope_complete: Option<bool>,
    pub has_registered_consumer: Option<bool>,
    pub has_latent_consumer: Option<bool>,
    pub has_dr_consumer: Option<bool>,
    pub owner_confirmed_no_consumer: Option<bool>,
    pub protection: Option<Protection>,
    pub deployed_resource_digest: Option<[u8; 32]>,
    pub price_identity_digest: Option<[u8; 32]>,
    pub proxy_class_digest: Option<[u8; 32]>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthlyRate {
    pub usd_micros_per_month: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl MonthlyRate {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == unbound_rate_spec(usd_micros_per_month),
    ))]
    pub(crate) const fn unbound(usd_micros_per_month: Option<i128>) -> Self {
        Self {
            usd_micros_per_month,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(reason: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    #[cfg_attr(flux, flux::variant(NotAssessedReason[0]))]
    MissingConnections,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[1]))]
    MissingConnectionMetrics,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[2]))]
    MissingBilledQuantity,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[3]))]
    MissingLookbackHours,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[4]))]
    InvalidQuantity,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[5]))]
    MissingMonthlyRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[6]))]
    PriceQuoteUnavailable,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[7]))]
    PriceResourceMismatch,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[8]))]
    InvalidRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[9]))]
    RetentionProtected,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[10]))]
    MissingDeployedIdentity,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[11]))]
    MissingReaderRole,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[12]))]
    MissingReaderDutyEvidence,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[13]))]
    MissingProxyMetrics,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[14]))]
    MissingProxyReferences,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[15]))]
    MissingProxyConsumerEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, amount: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[0, amount]))]
    Priced { monthly_savings: i128 },
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[1, amount]))]
    BelowThreshold { delta: i128 },
    #[cfg_attr(flux, flux::variant((NotAssessedReason) -> Classification[2, 0]))]
    NotAssessed(NotAssessedReason),
    #[cfg_attr(flux, flux::variant(Classification[3, 0]))]
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricingGateError {
    PriceResourceMismatch,
    PriceQuoteUnavailable,
    MissingReaderRole,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quote_request_details_match_spec(
        expected_price_identity,
        request_price_identity,
        unique_offer_matches,
        supported_scope,
    ),
))]
pub(crate) fn quote_request_details_match(
    expected_price_identity: Option<[u8; 32]>,
    request_price_identity: Option<[u8; 32]>,
    unique_offer_matches: bool,
    supported_scope: bool,
) -> bool {
    let result = expected_price_identity.is_some()
        && expected_price_identity == request_price_identity
        && unique_offer_matches
        && supported_scope;
    #[cfg(inventory_verus)]
    proof! {
        assert(result == quote_request_details_match_spec(
            expected_price_identity,
            request_price_identity,
            unique_offer_matches,
            supported_scope,
        )) by { reveal(quote_request_details_match_spec); }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == pricing_request_gate_spec(
        evidence,
        request_resource_digest,
        currency_is_usd,
        expected_price_identity,
        request_price_identity,
        unique_offer_matches,
        supported_scope,
    ),
))]
pub(crate) fn pricing_request_gate(
    evidence: RdsEvidence,
    request_resource_digest: [u8; 32],
    currency_is_usd: bool,
    expected_price_identity: Option<[u8; 32]>,
    request_price_identity: Option<[u8; 32]>,
    unique_offer_matches: bool,
    supported_scope: bool,
) -> Result<(), PricingGateError> {
    let quote_details_match = quote_request_details_match(
        expected_price_identity,
        request_price_identity,
        unique_offer_matches,
        supported_scope,
    );
    match evidence.deployed_resource_digest {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                assert(pricing_request_gate_spec(
                    evidence,
                    request_resource_digest,
                    currency_is_usd,
                    expected_price_identity,
                    request_price_identity,
                    unique_offer_matches,
                    supported_scope,
                ) == Err(PricingGateError::PriceResourceMismatch)) by {
                    reveal(pricing_request_gate_spec);
                }
            }
            Err(PricingGateError::PriceResourceMismatch)
        }
        Some(digest) => {
            if digest != request_resource_digest {
                #[cfg(inventory_verus)]
                proof! {
                    assert(pricing_request_gate_spec(
                        evidence,
                        request_resource_digest,
                        currency_is_usd,
                        expected_price_identity,
                        request_price_identity,
                        unique_offer_matches,
                        supported_scope,
                    ) == Err(PricingGateError::PriceResourceMismatch)) by {
                        reveal(pricing_request_gate_spec);
                    }
                }
                Err(PricingGateError::PriceResourceMismatch)
            } else {
                match evidence.kind {
                    ResourceKind::ReaderInstance => match evidence.is_reader {
                        Some(true) if currency_is_usd && quote_details_match => {
                            #[cfg(inventory_verus)]
                            proof! {
                                assert(evidence.deployed_resource_digest == Some(request_resource_digest));
                                assert(quote_details_match == quote_request_details_match_spec(
                                    expected_price_identity,
                                    request_price_identity,
                                    unique_offer_matches,
                                    supported_scope,
                                )) by { reveal(quote_request_details_match_spec); }
                                assert(pricing_request_gate_spec(
                                    evidence,
                                    request_resource_digest,
                                    currency_is_usd,
                                    expected_price_identity,
                                    request_price_identity,
                                    unique_offer_matches,
                                    supported_scope,
                                ) == Ok(())) by {
                                    reveal(pricing_request_gate_spec);
                                    reveal(quote_request_details_match_spec);
                                }
                            }
                            Ok(())
                        }
                        Some(true) => {
                            #[cfg(inventory_verus)]
                            proof! {
                                assert(evidence.deployed_resource_digest == Some(request_resource_digest));
                                assert(!(currency_is_usd && quote_request_details_match_spec(
                                    expected_price_identity,
                                    request_price_identity,
                                    unique_offer_matches,
                                    supported_scope,
                                ))) by {
                                    reveal(quote_request_details_match_spec);
                                }
                                assert(pricing_request_gate_spec(
                                    evidence,
                                    request_resource_digest,
                                    currency_is_usd,
                                    expected_price_identity,
                                    request_price_identity,
                                    unique_offer_matches,
                                    supported_scope,
                                ) == Err(PricingGateError::PriceQuoteUnavailable)) by {
                                    reveal(pricing_request_gate_spec);
                                    reveal(quote_request_details_match_spec);
                                }
                            }
                            Err(PricingGateError::PriceQuoteUnavailable)
                        }
                        _ => {
                            #[cfg(inventory_verus)]
                            proof! {
                                assert(evidence.deployed_resource_digest == Some(request_resource_digest));
                                assert(pricing_request_gate_spec(
                                    evidence,
                                    request_resource_digest,
                                    currency_is_usd,
                                    expected_price_identity,
                                    request_price_identity,
                                    unique_offer_matches,
                                    supported_scope,
                                ) == Err(PricingGateError::MissingReaderRole)) by {
                                    reveal(pricing_request_gate_spec);
                                }
                            }
                            Err(PricingGateError::MissingReaderRole)
                        }
                    },
                    _ => {
                        #[cfg(inventory_verus)]
                        proof! {
                            assert(evidence.deployed_resource_digest == Some(request_resource_digest));
                            assert(pricing_request_gate_spec(
                                evidence,
                                request_resource_digest,
                                currency_is_usd,
                                expected_price_identity,
                                request_price_identity,
                                unique_offer_matches,
                                supported_scope,
                            ) == Err(PricingGateError::PriceQuoteUnavailable)) by {
                                reveal(pricing_request_gate_spec);
                            }
                        }
                        Err(PricingGateError::PriceQuoteUnavailable)
                    }
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == finding_binding_matches_spec(
        check,
        evidence,
        finding_resource_digest,
        finding_kind,
    ),
))]
pub(crate) fn finding_binding_matches(
    check: CheckId,
    evidence: RdsEvidence,
    finding_resource_digest: [u8; 32],
    finding_kind: ResourceKind,
) -> bool {
    let kind_matches = matches!(
        (check, evidence.kind, finding_kind),
        (
            CheckId::IdleReader,
            ResourceKind::ReaderInstance,
            ResourceKind::ReaderInstance
        ) | (
            CheckId::UnusedProxy,
            ResourceKind::Proxy,
            ResourceKind::Proxy
        )
    );
    let result = kind_matches && evidence.deployed_resource_digest == Some(finding_resource_digest);
    #[cfg(inventory_verus)]
    proof! {
        match (check, evidence.kind, finding_kind) {
            (CheckId::IdleReader, ResourceKind::ReaderInstance, ResourceKind::ReaderInstance)
            | (CheckId::UnusedProxy, ResourceKind::Proxy, ResourceKind::Proxy) => {
                assert(evidence.kind == finding_kind);
                assert(result == (evidence.deployed_resource_digest == Some(finding_resource_digest)));
                assert(finding_binding_matches_spec(
                    check,
                    evidence,
                    finding_resource_digest,
                    finding_kind,
                ) == (evidence.deployed_resource_digest == Some(finding_resource_digest))) by {
                    reveal(finding_binding_matches_spec);
                }
                assert(result == finding_binding_matches_spec(
                    check,
                    evidence,
                    finding_resource_digest,
                    finding_kind,
                ));
            },
            _ => {
                assert(!kind_matches);
                assert(!result);
                assert(!finding_binding_matches_spec(
                    check,
                    evidence,
                    finding_resource_digest,
                    finding_kind,
                )) by { reveal(finding_binding_matches_spec); }
            },
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == eligible_kind_spec(check, kind),
))]
pub(crate) fn eligible_kind(check: CheckId, kind: ResourceKind) -> bool {
    let result = matches!(
        (check, kind),
        (CheckId::IdleReader, ResourceKind::ReaderInstance)
            | (CheckId::UnusedProxy, ResourceKind::Proxy)
    );
    #[cfg(inventory_verus)]
    proof! {
        match check {
            CheckId::IdleReader => {
                assert(check == CheckId::IdleReader);
                assert(result == (kind == ResourceKind::ReaderInstance));
                reveal(eligible_kind_spec);
                assert(eligible_kind_spec(check, kind) == (kind == ResourceKind::ReaderInstance));
            },
            CheckId::UnusedProxy => {
                assert(check == CheckId::UnusedProxy);
                assert(result == (kind == ResourceKind::Proxy));
                reveal(eligible_kind_spec);
                assert(eligible_kind_spec(check, kind) == (kind == ResourceKind::Proxy));
            },
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(billed_hours_for_pricing_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !digest_matches {
        Err(NotAssessedReason::MissingBilledQuantity)
    } else if !has_billed {
        Err(NotAssessedReason::MissingBilledQuantity)
    } else if billed_hours_scalar < 0 {
        Err(NotAssessedReason::InvalidQuantity)
    } else {
        Ok(billed_hours_scalar)
    },
    result.is_ok() ==> result->Ok_0 >= 0,
))]
#[cfg_attr(flux, flux::sig(fn(
    e: RdsEvidence,
    request_resource_digest: [u8; 32],
    digest_matches: bool,
    has_billed: bool,
    billed_hours_scalar: i128,
) -> Result<
    i128[if digest_matches && has_billed && billed_hours_scalar >= 0 {
        billed_hours_scalar
    } else {
        0
    }],
    NotAssessedReason[if !digest_matches {
        2
    } else if !has_billed {
        2
    } else if billed_hours_scalar < 0 {
        4
    } else {
        0
    }]
>))]
pub(crate) fn billed_hours_for_pricing(
    e: RdsEvidence,
    request_resource_digest: [u8; 32],
    digest_matches: bool,
    has_billed: bool,
    billed_hours_scalar: i128,
) -> Result<i128, NotAssessedReason> {
    let result = if !digest_matches {
        Err(NotAssessedReason::MissingBilledQuantity)
    } else if !has_billed {
        Err(NotAssessedReason::MissingBilledQuantity)
    } else if billed_hours_scalar < 0 {
        Err(NotAssessedReason::InvalidQuantity)
    } else {
        Ok(billed_hours_scalar)
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(billed_hours_for_pricing_spec);
        assert(result == billed_hours_for_pricing_spec(e, request_resource_digest, digest_matches, has_billed, billed_hours_scalar));
    }
    result
}
#[cfg(inventory_verus)]
verus! {

pub open spec fn quote_request_details_match_spec(
    expected_price_identity: Option<[u8; 32]>,
    request_price_identity: Option<[u8; 32]>,
    unique_offer_matches: bool,
    supported_scope: bool,
) -> bool {
    expected_price_identity.is_some()
        && expected_price_identity == request_price_identity
        && unique_offer_matches
        && supported_scope
}

pub open spec fn pricing_request_gate_spec(
    evidence: RdsEvidence,
    request_resource_digest: [u8; 32],
    currency_is_usd: bool,
    expected_price_identity: Option<[u8; 32]>,
    request_price_identity: Option<[u8; 32]>,
    unique_offer_matches: bool,
    supported_scope: bool,
) -> Result<(), PricingGateError> {
    match evidence.deployed_resource_digest {
        Some(digest) if digest != request_resource_digest => {
            Err(PricingGateError::PriceResourceMismatch)
        }
        None => Err(PricingGateError::PriceResourceMismatch),
        Some(_) => match evidence.kind {
            ResourceKind::ReaderInstance => match evidence.is_reader {
                Some(true) if currency_is_usd && quote_request_details_match_spec(
                    expected_price_identity,
                    request_price_identity,
                    unique_offer_matches,
                    supported_scope,
                ) => Ok(()),
                Some(true) => Err(PricingGateError::PriceQuoteUnavailable),
                _ => Err(PricingGateError::MissingReaderRole),
            },
            _ => Err(PricingGateError::PriceQuoteUnavailable),
        },
    }
}

pub(crate) proof fn pricing_request_gate_accepts_usd_reader(
    evidence: RdsEvidence,
    digest: [u8; 32],
    expected_price_identity: Option<[u8; 32]>,
    request_price_identity: Option<[u8; 32]>,
) -> (result: ())
    requires
        evidence.deployed_resource_digest == Some(digest),
        evidence.kind == ResourceKind::ReaderInstance,
        evidence.is_reader == Some(true),
        quote_request_details_match_spec(
            expected_price_identity,
            request_price_identity,
            true,
            true,
        ),
    ensures
        pricing_request_gate_spec(
            evidence,
            digest,
            true,
            expected_price_identity,
            request_price_identity,
            true,
            true,
        ) == Ok(()),
{
    reveal(pricing_request_gate_spec);
    assert(pricing_request_gate_spec(
        evidence,
        digest,
        true,
        expected_price_identity,
        request_price_identity,
        true,
        true,
    ) == Ok(()));
}

pub(crate) proof fn pricing_request_gate_rejects_quote(
    evidence: RdsEvidence,
    digest: [u8; 32],
    currency_is_usd: bool,
    expected_price_identity: Option<[u8; 32]>,
    request_price_identity: Option<[u8; 32]>,
    unique_offer_matches: bool,
    supported_scope: bool,
) -> (result: ())
    requires
        evidence.deployed_resource_digest == Some(digest),
        evidence.kind == ResourceKind::ReaderInstance,
        evidence.is_reader == Some(true),
        !currency_is_usd
            || !quote_request_details_match_spec(
                expected_price_identity,
                request_price_identity,
                unique_offer_matches,
                supported_scope,
            ),
    ensures
        pricing_request_gate_spec(
            evidence,
            digest,
            currency_is_usd,
            expected_price_identity,
            request_price_identity,
            unique_offer_matches,
            supported_scope,
        ) == Err(PricingGateError::PriceQuoteUnavailable),
{
    reveal(pricing_request_gate_spec);
    assert(pricing_request_gate_spec(
        evidence,
        digest,
        currency_is_usd,
        expected_price_identity,
        request_price_identity,
        unique_offer_matches,
        supported_scope,
    ) == Err(PricingGateError::PriceQuoteUnavailable));
}

pub(crate) proof fn pricing_request_gate_rejects_resource_mismatch(
    evidence: RdsEvidence,
    request_resource_digest: [u8; 32],
    expected_price_identity: Option<[u8; 32]>,
    request_price_identity: Option<[u8; 32]>,
    unique_offer_matches: bool,
    supported_scope: bool,
) -> (result: ())
    requires
        evidence.deployed_resource_digest != Some(request_resource_digest),
    ensures
        pricing_request_gate_spec(
            evidence,
            request_resource_digest,
            true,
            expected_price_identity,
            request_price_identity,
            unique_offer_matches,
            supported_scope,
        ) == Err(PricingGateError::PriceResourceMismatch),
{
    reveal(pricing_request_gate_spec);
    assert(pricing_request_gate_spec(
        evidence,
        request_resource_digest,
        true,
        expected_price_identity,
        request_price_identity,
        unique_offer_matches,
        supported_scope,
    ) == Err(PricingGateError::PriceResourceMismatch));
}

pub open spec fn finding_binding_matches_spec(
    check: CheckId,
    evidence: RdsEvidence,
    finding_resource_digest: [u8; 32],
    finding_kind: ResourceKind,
) -> bool {
    let check_and_finding_kind_match = matches!(
        (check, finding_kind),
        (CheckId::IdleReader, ResourceKind::ReaderInstance)
            | (CheckId::UnusedProxy, ResourceKind::Proxy)
    );
    check_and_finding_kind_match
        && evidence.kind == finding_kind
        && evidence.deployed_resource_digest == Some(finding_resource_digest)
}

pub open spec fn unbound_rate_spec(usd_micros_per_month: Option<i128>) -> MonthlyRate {
    MonthlyRate { usd_micros_per_month }
}

pub open spec fn priced_amount_from_hours_spec(product: i128) -> Option<i128> {
    let p: int = product as int;
    if p >= 0 {
        Some((p / 10_000_000_000) as i128)
    } else {
        None
    }
}

pub open spec fn monthly_rate_from_scaled_amount_spec(scaled_amount: i128) -> Option<i128> {
    let s: int = scaled_amount as int;
    if s < 0 || s % 10_000 != 0 {
        None
    } else {
        Some((s / 10_000) as i128)
    }
}

pub open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid_spec(e: RdsEvidence) -> bool {
    opt_nonneg_spec(e.connections_in_window)
        && opt_nonneg_spec(e.backend_connections_in_window)
        && opt_nonneg_spec(e.billed_reader_hours_scaled)
        && match e.lookback_hours {
            Some(hours) => hours >= 720,
            None => true,
        }
}

pub open spec fn resolved_rate_spec(rate: MonthlyRate) -> Option<i128> {
    match rate.usd_micros_per_month {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    }
}

pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

pub open spec fn either_side_spec(delta: i128, threshold: i128) -> bool {
    match threshold_classification_spec(delta, threshold) {
        Classification::Priced { monthly_savings } =>
            monthly_savings == delta && delta > 0 && delta >= threshold,
        Classification::BelowThreshold { delta: d } =>
            d == delta && (delta <= 0 || delta < threshold),
        _ => false,
    }
}


pub open spec fn eligible_kind_spec(check: CheckId, kind: ResourceKind) -> bool {
    match check {
        CheckId::IdleReader => matches!(kind, ResourceKind::ReaderInstance),
        CheckId::UnusedProxy => matches!(kind, ResourceKind::Proxy),
    }
}

pub open spec fn reader_role_valid_spec(check: CheckId, e: RdsEvidence) -> bool {
    check != CheckId::IdleReader || e.is_reader == Some(true)
}

pub open spec fn idle_spec(e: RdsEvidence) -> bool {
    match e.connections_in_window {
        Some(connections) => connections == 0,
        None => false,
    }
}

pub open spec fn reader_duties_clear_spec(e: RdsEvidence) -> bool {
    e.no_failover_duty == Some(true) && e.no_read_capacity_duty == Some(true)
}

pub open spec fn proxy_references_complete_spec(e: RdsEvidence) -> bool {
    e.target_references_complete == Some(true) && e.consumer_scope_complete == Some(true)
}

pub open spec fn proxy_consumer_evidence_present_spec(e: RdsEvidence) -> bool {
    e.has_registered_consumer.is_some()
        && e.has_latent_consumer.is_some()
        && e.has_dr_consumer.is_some()
        && e.owner_confirmed_no_consumer.is_some()
}
pub open spec fn billed_hours_for_pricing_full_spec(
    e: RdsEvidence,
    request_resource_digest: [u8; 32],
) -> Result<i128, NotAssessedReason> {
    if e.billed_resource_digest != Some(request_resource_digest) {
        Err(NotAssessedReason::MissingBilledQuantity)
    } else {
        match e.billed_reader_hours_scaled {
            None => Err(NotAssessedReason::MissingBilledQuantity),
            Some(hours) if hours < 0 => Err(NotAssessedReason::InvalidQuantity),
            Some(hours) => Ok(hours),
        }
    }
}

pub open spec fn billed_hours_for_pricing_spec(
    e: RdsEvidence,
    request_resource_digest: [u8; 32],
    digest_matches: bool,
    has_billed: bool,
    billed_hours_scalar: i128,
) -> Result<i128, NotAssessedReason> {
    if !digest_matches {
        Err(NotAssessedReason::MissingBilledQuantity)
    } else if !has_billed {
        Err(NotAssessedReason::MissingBilledQuantity)
    } else if billed_hours_scalar < 0 {
        Err(NotAssessedReason::InvalidQuantity)
    } else {
        Ok(billed_hours_scalar)
    }
}

pub open spec fn billed_quantity_matches_deployed_spec(e: RdsEvidence) -> bool {
    e.billed_reader_hours_scaled.is_some()
        && e.deployed_resource_digest.is_some()
        && e.billed_resource_digest == e.deployed_resource_digest
}


#[cfg_attr(flux, flux::sig(fn(classification: Classification) -> int[
    match classification {
        Classification::Priced { .. } => 0,
        Classification::BelowThreshold { .. } => 1,
        Classification::NotAssessed(_) => 2,
        Classification::NotEligible => 3,
    }
]))]
pub open spec fn classification_kind_spec(classification: Classification) -> i32 {
    match classification {
        Classification::Priced { .. } => 0,
        Classification::BelowThreshold { .. } => 1,
        Classification::NotAssessed(_) => 2,
        Classification::NotEligible => 3,
    }
}

#[cfg_attr(flux, flux::sig(fn(classification: Classification) -> i128[
    match classification {
        Classification::Priced { monthly_savings } => monthly_savings,
        Classification::BelowThreshold { delta } => delta,
        _ => 0,
    }
]))]
pub open spec fn classification_amount_spec(classification: Classification) -> i128 {
    match classification {
        Classification::Priced { monthly_savings } => monthly_savings,
        Classification::BelowThreshold { delta } => delta,
        _ => 0,
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    e: RdsEvidence,
    rate: MonthlyRate,
    savings_threshold: i128,
) -> Classification {
    if !eligible_kind_spec(check, e.kind) {
        Classification::NotEligible
    } else if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if !reader_role_valid_spec(check, e) {
        Classification::NotAssessed(NotAssessedReason::MissingReaderRole)
    } else if check == CheckId::IdleReader
        && (e.no_failover_duty.is_none() || e.no_read_capacity_duty.is_none()) {
        Classification::NotAssessed(NotAssessedReason::MissingReaderDutyEvidence)
    } else if check == CheckId::UnusedProxy
        && (e.target_references_complete != Some(true)
            || e.consumer_scope_complete != Some(true))
    {
        Classification::NotAssessed(NotAssessedReason::MissingProxyReferences)
    } else if check == CheckId::UnusedProxy && e.backend_connections_in_window.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingProxyMetrics)
    } else if check == CheckId::UnusedProxy && !proxy_consumer_evidence_present_spec(e) {
        Classification::NotAssessed(NotAssessedReason::MissingProxyConsumerEvidence)
    } else if e.connection_metrics_complete != Some(true) {
        Classification::NotAssessed(NotAssessedReason::MissingConnectionMetrics)
    } else if check == CheckId::IdleReader && e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if check == CheckId::IdleReader && !billed_quantity_matches_deployed_spec(e)
    {
        Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity)
    } else if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if e.connections_in_window.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingConnections)
    } else if e.lookback_hours.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    } else if !idle_spec(e) {
        Classification::BelowThreshold { delta: 0 }
    } else if check == CheckId::IdleReader && !reader_duties_clear_spec(e) {
        Classification::BelowThreshold { delta: 0 }
    } else if check == CheckId::UnusedProxy && e.backend_connections_in_window.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingProxyMetrics)
    } else if check == CheckId::UnusedProxy
        && (e.backend_connections_in_window != Some(0)
            || e.has_registered_consumer != Some(false)
            || e.has_latent_consumer != Some(false)
            || e.has_dr_consumer != Some(false))
    {
        Classification::BelowThreshold { delta: 0 }
    } else if check == CheckId::UnusedProxy && e.owner_confirmed_no_consumer != Some(true) {
        Classification::NotAssessed(NotAssessedReason::MissingProxyConsumerEvidence)
    } else if e.protection.is_some() {
        Classification::NotAssessed(NotAssessedReason::RetentionProtected)
    } else if check == CheckId::UnusedProxy {
        Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable)
    } else {
        match rate.usd_micros_per_month {
            None => Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate),
            Some(r) if r < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(savings) => threshold_classification_spec(savings, savings_threshold),
        }
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
fn quantities_are_invalid(e: RdsEvidence) -> bool {
    matches!(e.connections_in_window, Some(connections) if connections < 0)
        || matches!(e.backend_connections_in_window, Some(connections) if connections < 0)
        || matches!(e.billed_reader_hours_scaled, Some(hours) if hours < 0)
        || matches!(e.lookback_hours, Some(hours) if hours < 720)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
#[cfg_attr(flux, flux::sig(fn(delta: i128[@d], threshold: i128[@t]) -> Classification[if d > 0 && d >= t { 0 } else { 1 }, d]))]
pub(crate) fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    let result = if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == threshold_classification_spec(delta, threshold)) by {
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == monthly_rate_from_scaled_amount_spec(scaled_amount),
))]
#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128[@s]) -> Option<i128[if s >= 0 && s % 10_000 == 0 { s / 10_000 } else { 0 }]>))]
pub(crate) fn monthly_rate_from_scaled_amount(scaled_amount: i128) -> Option<i128> {
    let result = if scaled_amount < 0 || scaled_amount % 10_000i128 != 0 {
        None
    } else {
        Some(scaled_amount / 10_000i128)
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(monthly_rate_from_scaled_amount_spec);
        assert(result == monthly_rate_from_scaled_amount_spec(scaled_amount));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_amount_from_hours_spec(product),
))]
#[cfg_attr(flux, flux::sig(fn(product: i128) -> Option<i128>))]
pub(crate) fn priced_amount_from_hours(product: i128) -> Option<i128> {
    let result = if product >= 0 {
        Some((product / 10_000_000_000i128) as i128)
    } else {
        None
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(priced_amount_from_hours_spec);
        assert(result == priced_amount_from_hours_spec(product));
    }
    result
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, rate, savings_threshold),
))]
pub(crate) fn classify(
    check: CheckId,
    e: RdsEvidence,
    rate: MonthlyRate,
    savings_threshold: i128,
) -> Classification {
    let eligible = eligible_kind(check, e.kind);
    let quantities_invalid = quantities_are_invalid(e);
    let result = if !eligible {
        Classification::NotEligible
    } else if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if matches!(check, CheckId::IdleReader) && !matches!(e.is_reader, Some(true)) {
        Classification::NotAssessed(NotAssessedReason::MissingReaderRole)
    } else if matches!(check, CheckId::IdleReader)
        && (e.no_failover_duty.is_none() || e.no_read_capacity_duty.is_none())
    {
        Classification::NotAssessed(NotAssessedReason::MissingReaderDutyEvidence)
    } else if matches!(check, CheckId::UnusedProxy)
        && (e.target_references_complete != Some(true) || e.consumer_scope_complete != Some(true))
    {
        Classification::NotAssessed(NotAssessedReason::MissingProxyReferences)
    } else if matches!(check, CheckId::UnusedProxy) && e.backend_connections_in_window.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingProxyMetrics)
    } else if matches!(check, CheckId::UnusedProxy)
        && (e.has_registered_consumer.is_none()
            || e.has_latent_consumer.is_none()
            || e.has_dr_consumer.is_none()
            || e.owner_confirmed_no_consumer.is_none())
    {
        Classification::NotAssessed(NotAssessedReason::MissingProxyConsumerEvidence)
    } else if e.connection_metrics_complete != Some(true) {
        Classification::NotAssessed(NotAssessedReason::MissingConnectionMetrics)
    } else if matches!(check, CheckId::IdleReader) && e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if matches!(check, CheckId::IdleReader)
        && (e.billed_reader_hours_scaled.is_none()
            || e.billed_resource_digest != e.deployed_resource_digest)
    {
        Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity)
    } else if quantities_invalid {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match e.connections_in_window {
            None => Classification::NotAssessed(NotAssessedReason::MissingConnections),
            Some(_) if e.lookback_hours.is_none() => {
                Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
            }
            Some(connections) if connections != 0 => Classification::BelowThreshold { delta: 0 },
            Some(_)
                if matches!(check, CheckId::IdleReader)
                    && (e.no_failover_duty != Some(true)
                        || e.no_read_capacity_duty != Some(true)) =>
            {
                Classification::BelowThreshold { delta: 0 }
            }
            Some(_)
                if matches!(check, CheckId::UnusedProxy)
                    && (e.backend_connections_in_window != Some(0)
                        || e.has_registered_consumer != Some(false)
                        || e.has_latent_consumer != Some(false)
                        || e.has_dr_consumer != Some(false)) =>
            {
                Classification::BelowThreshold { delta: 0 }
            }
            Some(_)
                if matches!(check, CheckId::UnusedProxy)
                    && e.owner_confirmed_no_consumer != Some(true) =>
            {
                Classification::NotAssessed(NotAssessedReason::MissingProxyConsumerEvidence)
            }
            Some(_) if e.protection.is_some() => {
                Classification::NotAssessed(NotAssessedReason::RetentionProtected)
            }
            Some(_) if matches!(check, CheckId::UnusedProxy) => {
                Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable)
            }
            Some(_) => match rate.usd_micros_per_month {
                None => Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate),
                Some(r) if r < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
                Some(savings) => threshold_classification(savings, savings_threshold),
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(eligible == eligible_kind_spec(check, e.kind));
        assert(quantities_invalid == !quantities_valid_spec(e));
        assert(result == classify_spec(check, e, rate, savings_threshold)) by {
            reveal(classify_spec);
            reveal(eligible_kind_spec);
            reveal(reader_role_valid_spec);
            reveal(quantities_valid_spec);
            reveal(opt_nonneg_spec);
            reveal(idle_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}
