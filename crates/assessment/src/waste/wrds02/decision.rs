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
            CheckId::IdleReader => "wrds02.idle_reader"@,
            CheckId::UnusedProxy => "wrds02.unused_proxy"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::IdleReader => "wrds02.idle_reader",
            CheckId::UnusedProxy => "wrds02.unused_proxy",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::IdleReader => b"wrds02.idle_reader",
            CheckId::UnusedProxy => b"wrds02.unused_proxy",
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
    pub connections_in_window: Option<i128>,
    pub is_reader: Option<bool>,
    pub lookback_hours: Option<i128>,
    pub protection: Option<Protection>,
    pub deployed_resource_digest: Option<[u8; 32]>,
    pub price_identity_digest: Option<[u8; 32]>,
    pub proxy_class_digest: Option<[u8; 32]>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MonthlyRate {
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingConnections,
    MissingLookbackHours,
    InvalidQuantity,
    MissingMonthlyRate,
    PriceQuoteUnavailable,
    PriceResourceMismatch,
    InvalidRate,
    RetentionProtected,
    MissingDeployedIdentity,
    MissingReaderRole,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, amount: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Classification {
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
pub(crate) enum PricingGateError {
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
    let result = match (check, evidence.kind, finding_kind) {
        (CheckId::IdleReader, ResourceKind::ReaderInstance, ResourceKind::ReaderInstance)
        | (CheckId::UnusedProxy, ResourceKind::Proxy, ResourceKind::Proxy) => {
            evidence.deployed_resource_digest == Some(finding_resource_digest)
        }
        _ => false,
    };
    #[cfg(inventory_verus)]
    proof! {
        match (check, evidence.kind, finding_kind) {
            (CheckId::IdleReader, ResourceKind::ReaderInstance, ResourceKind::ReaderInstance)
            | (CheckId::UnusedProxy, ResourceKind::Proxy, ResourceKind::Proxy) => {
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
    let result = match (check, kind) {
        (CheckId::IdleReader, ResourceKind::ReaderInstance)
        | (CheckId::UnusedProxy, ResourceKind::Proxy) => true,
        _ => false,
    };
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

#[cfg(inventory_verus)]
verus! {

pub(crate) open spec fn quote_request_details_match_spec(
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

pub(crate) open spec fn pricing_request_gate_spec(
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

pub(crate) open spec fn finding_binding_matches_spec(
    check: CheckId,
    evidence: RdsEvidence,
    finding_resource_digest: [u8; 32],
    finding_kind: ResourceKind,
) -> bool {
    match (check, evidence.kind, finding_kind) {
        (CheckId::IdleReader, ResourceKind::ReaderInstance, ResourceKind::ReaderInstance)
        | (CheckId::UnusedProxy, ResourceKind::Proxy, ResourceKind::Proxy) =>
            evidence.deployed_resource_digest == Some(finding_resource_digest),
        _ => false,
    }
}

pub(crate) open spec fn unbound_rate_spec(usd_micros_per_month: Option<i128>) -> MonthlyRate {
    MonthlyRate { usd_micros_per_month }
}

pub(crate) open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub(crate) open spec fn quantities_valid_spec(e: RdsEvidence) -> bool {
    opt_nonneg_spec(e.connections_in_window)
        && opt_nonneg_spec(e.lookback_hours)
        && match e.lookback_hours {
            Some(hours) => hours > 0,
            None => true,
        }
}

pub(crate) open spec fn resolved_rate_spec(rate: MonthlyRate) -> Option<i128> {
    match rate.usd_micros_per_month {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    }
}

pub(crate) open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

pub(crate) open spec fn either_side_spec(delta: i128, threshold: i128) -> bool {
    match threshold_classification_spec(delta, threshold) {
        Classification::Priced { monthly_savings } =>
            monthly_savings == delta && delta > 0 && delta >= threshold,
        Classification::BelowThreshold { delta: d } =>
            d == delta && (delta <= 0 || delta < threshold),
        _ => false,
    }
}


pub(crate) open spec fn eligible_kind_spec(check: CheckId, kind: ResourceKind) -> bool {
    match check {
        CheckId::IdleReader => matches!(kind, ResourceKind::ReaderInstance),
        CheckId::UnusedProxy => matches!(kind, ResourceKind::Proxy),
    }
}

pub(crate) open spec fn reader_role_valid_spec(check: CheckId, e: RdsEvidence) -> bool {
    check != CheckId::IdleReader || e.is_reader == Some(true)
}

pub(crate) open spec fn idle_spec(e: RdsEvidence, ceiling: i128) -> bool {
    match e.connections_in_window {
        Some(connections) => connections <= ceiling,
        None => false,
    }
}

pub(crate) open spec fn classify_spec(
    check: CheckId,
    e: RdsEvidence,
    rate: MonthlyRate,
    idle_connection_ceiling: i128,
    savings_threshold: i128,
) -> Classification {
    if !eligible_kind_spec(check, e.kind) {
        Classification::NotEligible
    } else if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if !reader_role_valid_spec(check, e) {
        Classification::NotAssessed(NotAssessedReason::MissingReaderRole)
    } else if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if e.connections_in_window.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingConnections)
    } else if e.lookback_hours.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    } else if !idle_spec(e, idle_connection_ceiling) {
        Classification::BelowThreshold { delta: 0 }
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
        || matches!(e.lookback_hours, Some(hours) if hours <= 0)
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
    result.is_some() == (scaled_amount >= 0 && scaled_amount % 10_000i128 == 0),
    result.unwrap_or(0) == if scaled_amount >= 0 && scaled_amount % 10_000i128 == 0 {
        scaled_amount / 10_000i128
    } else {
        0
    },
))]
pub(crate) fn monthly_rate_from_scaled_amount(scaled_amount: i128) -> Option<i128> {
    if scaled_amount < 0 || scaled_amount % 10_000i128 != 0 {
        None
    } else {
        Some(scaled_amount / 10_000i128)
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, rate, idle_connection_ceiling, savings_threshold),
))]
pub(crate) fn classify(
    check: CheckId,
    e: RdsEvidence,
    rate: MonthlyRate,
    idle_connection_ceiling: i128,
    savings_threshold: i128,
) -> Classification {
    let eligible = eligible_kind(check, e.kind);
    let quantities_invalid = quantities_are_invalid(e);
    #[cfg(inventory_verus)]
    let lookback_valid = matches!(e.lookback_hours, Some(hours) if hours > 0);
    let result = if !eligible {
        Classification::NotEligible
    } else if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if matches!(check, CheckId::IdleReader) && !matches!(e.is_reader, Some(true)) {
        Classification::NotAssessed(NotAssessedReason::MissingReaderRole)
    } else if quantities_invalid {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match e.connections_in_window {
            None => Classification::NotAssessed(NotAssessedReason::MissingConnections),
            Some(_) if e.lookback_hours.is_none() => {
                Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
            }
            Some(connections) if connections > idle_connection_ceiling => {
                Classification::BelowThreshold { delta: 0 }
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
        assert(lookback_valid == match e.lookback_hours { Some(hours) => hours > 0, None => false });
        assert(result == classify_spec(check, e, rate, idle_connection_ceiling, savings_threshold)) by {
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
