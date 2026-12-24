use super::{
    BlockReason, Decision, DependencyScope, Evaluation, Evidence, EvidenceSource, Interval,
    PolicyId, PriceAmount, Protection, ProvenQuantity, Provenance, Publication, Remediation, Rule,
    Savings, Unit, UnpricedReason, evaluate, rule_for,
};
#[cfg(any(inventory_verus, flux))]
#[path = "../../prices/p01/decision.rs"]
mod pricing;
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p01::decision as pricing;
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::rate::ResolvedRate;
#[cfg(not(any(inventory_verus, flux)))]
use std::collections::BTreeMap;
#[cfg(not(any(inventory_verus, flux)))]
use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvenRate {
    amount_scaled: i128,
    currency: [u8; 3],
    unit: Unit,
    rate_year: u16,
    rate_month: u8,
    rate_day: u8,
    source: EvidenceSource,
    provenance: Provenance,
    scope: DependencyScope,
}
#[cfg_attr(inventory_verus, verus_verify)]
impl ProvenRate {
    #[allow(clippy::too_many_arguments)]
    fn from_billing_parts(
        amount_scaled: i128,
        currency: [u8; 3],
        unit: Unit,
        rate_year: u16,
        rate_month: u8,
        rate_day: u8,
        source: EvidenceSource,
        provenance: Provenance,
        scope: DependencyScope,
    ) -> Self {
        Self {
            amount_scaled,
            currency,
            unit,
            rate_year,
            rate_month,
            rate_day,
            source,
            provenance,
            scope,
        }
    }
    #[allow(clippy::too_many_arguments)]
    #[cfg(any(inventory_verus, test))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == proven_rate_spec(
            amount_scaled, currency, unit, rate_year, rate_month, rate_day, source, provenance, scope,
        ),
        result.amount_scaled_spec() == amount_scaled,
        result.currency_spec() == currency,
        result.unit_spec() == unit,
        result.rate_year_spec() == rate_year,
        result.rate_month_spec() == rate_month,
        result.rate_day_spec() == rate_day,
        result.source_spec() == source,
        result.provenance_spec() == provenance,
        result.scope_spec() == scope,
    ))]
    pub(crate) const fn new(
        amount_scaled: i128,
        currency: [u8; 3],
        unit: Unit,
        rate_year: u16,
        rate_month: u8,
        rate_day: u8,
        source: EvidenceSource,
        provenance: Provenance,
        scope: DependencyScope,
    ) -> Self {
        Self {
            amount_scaled,
            currency,
            unit,
            rate_year,
            rate_month,
            rate_day,
            source,
            provenance,
            scope,
        }
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.amount_scaled_spec()))]
    pub const fn amount_scaled(self) -> i128 {
        self.amount_scaled
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.currency_spec()))]
    pub const fn currency(self) -> [u8; 3] {
        self.currency
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.unit_spec()))]
    pub const fn unit(self) -> Unit {
        self.unit
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.rate_year_spec()))]
    pub const fn rate_year(self) -> u16 {
        self.rate_year
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.rate_month_spec()))]
    pub const fn rate_month(self) -> u8 {
        self.rate_month
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.rate_day_spec()))]
    pub const fn rate_day(self) -> u8 {
        self.rate_day
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.source_spec()))]
    pub const fn source(self) -> EvidenceSource {
        self.source
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.provenance_spec()))]
    pub const fn provenance(self) -> Provenance {
        self.provenance
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.scope_spec()))]
    pub const fn scope(self) -> DependencyScope {
        self.scope
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub observation: super::Observation,
    pub rate: Option<ProvenRate>,
}
impl Request {
    pub const fn new(observation: super::Observation, rate: Option<ProvenRate>) -> Self {
        Self { observation, rate }
    }

    #[cfg(not(any(inventory_verus, flux)))]
    pub fn from_resolved_price(
        observation: super::Observation,
        resolved: ResolvedRate<'_>,
    ) -> Option<Self> {
        let scope = observation.dependency_scope?;
        let rule = rule_for(observation.policy);
        let indexed = resolved.rate();
        let rate = indexed.as_rate()?;
        let expected_usage_suffix = match observation.policy {
            PolicyId::EmptyTransitGateway => "-TGW-Hours",
            PolicyId::VpnSustainedIdle => "-VPN-Hours",
        };
        let dimensions = resolved.offer().dimensions();
        let service = dimensions
            .iter()
            .find(|(key, _)| key == "servicecode")
            .map(|(_, value)| value.as_str());
        let usage = dimensions
            .iter()
            .find(|(key, _)| key == "usagetype")
            .map(|(_, value)| value.as_str());
        let region_dimension = dimensions
            .iter()
            .find(|(key, _)| key == "regionCode")
            .map(|(_, value)| value.as_str());
        let region_digest = blake3::hash(resolved.source().region().as_str().as_bytes());
        let region = region_digest
            .as_bytes()
            .iter()
            .take(4)
            .fold(0u32, |value, byte| (value << 8) | u32::from(*byte));
        let date = rate.rate_date();
        if service != Some("AmazonVPC")
            || !usage.is_some_and(|value| value.ends_with(expected_usage_suffix))
            || region_dimension != Some(resolved.source().region().as_str())
            || indexed.term_type() != "OnDemand"
            || !resolved.metadata().applies_to().is_empty()
            || rate.unit() != crate::prices::p01::Unit::Hours
            || rate.amount().currency() != crate::prices::p01::Currency::USD
            || rate.amount().scaled_units() < 0
            || scope.region != region
            || date.year() != rule.rate_year
            || date.month() != rule.rate_month
            || date.day() != rule.rate_day
        {
            return None;
        }
        Some(Self::new(
            observation,
            Some(ProvenRate::from_billing_parts(
                rate.amount().scaled_units(),
                rate.amount().currency().code(),
                Unit::Hours,
                date.year(),
                date.month(),
                date.day(),
                EvidenceSource::BillingHoursLedger,
                Provenance::AwsBilling,
                scope,
            )),
        ))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PriceInput {
    None,
    Priced(PriceAmount),
    Unpriced(UnpricedReason),
}

#[cfg(inventory_verus)]
verus! {
    impl ProvenRate {
        pub closed spec fn amount_scaled_spec(self) -> i128 { self.amount_scaled }
        pub closed spec fn currency_spec(self) -> [u8; 3] { self.currency }
        pub closed spec fn unit_spec(self) -> Unit { self.unit }
        pub closed spec fn rate_year_spec(self) -> u16 { self.rate_year }
        pub closed spec fn rate_month_spec(self) -> u8 { self.rate_month }
        pub closed spec fn rate_day_spec(self) -> u8 { self.rate_day }
        pub closed spec fn source_spec(self) -> EvidenceSource { self.source }
        pub closed spec fn provenance_spec(self) -> Provenance { self.provenance }
        pub closed spec fn scope_spec(self) -> DependencyScope { self.scope }
    }

    pub closed spec fn proven_rate_spec(
        amount_scaled: i128,
        currency: [u8; 3],
        unit: Unit,
        rate_year: u16,
        rate_month: u8,
        rate_day: u8,
        source: EvidenceSource,
        provenance: Provenance,
        scope: DependencyScope,
    ) -> ProvenRate {
        ProvenRate {
            amount_scaled,
            currency,
            unit,
            rate_year,
            rate_month,
            rate_day,
            source,
            provenance,
            scope,
        }
    }

    pub open spec fn price_admissible(request: Request, rule: Rule) -> bool {
        request.observation.quantity.is_some() && request.rate.is_some() && {
            let quantity = request.observation.quantity.get_Some_0();
            let rate = request.rate.get_Some_0();
            let product = rate.amount_scaled_spec() as int * quantity.amount_scaled as int;
            quantity.amount_scaled >= 0
            && rate.amount_scaled_spec() >= 0
            && quantity.unit == rule.price_unit
                && quantity.source == rule.price_source
                && quantity.provenance == rule.price_provenance
                && Some(quantity.scope) == request.observation.dependency_scope
                && rate.unit_spec() == rule.price_unit
                && rate.source_spec() == rule.price_source
                && rate.provenance_spec() == rule.price_provenance
                && rate.rate_year_spec() == rule.rate_year
                && rate.rate_month_spec() == rule.rate_month
                && rate.rate_day_spec() == rule.rate_day
                && rate.scope_spec() == quantity.scope
                && quantity.partition.policy == request.observation.policy
                && Some(quantity.partition.subject) == request.observation.subject
                && Some(quantity.partition.interval) == request.observation.interval
                && Some(quantity.partition.scope) == request.observation.dependency_scope
                && product % super::price_scale_spec() == 0
                && 0 <= product / super::price_scale_spec() <= i128::MAX as int
        }
    }

    pub proof fn price_admissible_true_if_valid(request: Request, rule: Rule)
        requires
            request.observation.quantity.is_some(),
            request.rate.is_some(),
            request.observation.quantity.get_Some_0().amount_scaled >= 0,
            request.rate.get_Some_0().amount_scaled_spec() >= 0,
            request.observation.quantity.get_Some_0().unit == rule.price_unit,
            request.observation.quantity.get_Some_0().source == rule.price_source,
            request.observation.quantity.get_Some_0().provenance == rule.price_provenance,
            Some(request.observation.quantity.get_Some_0().scope) == request.observation.dependency_scope,
            request.rate.get_Some_0().unit_spec() == rule.price_unit,
            request.rate.get_Some_0().source_spec() == rule.price_source,
            request.rate.get_Some_0().provenance_spec() == rule.price_provenance,
            request.rate.get_Some_0().rate_year_spec() == rule.rate_year,
            request.rate.get_Some_0().rate_month_spec() == rule.rate_month,
            request.rate.get_Some_0().rate_day_spec() == rule.rate_day,
            request.rate.get_Some_0().scope_spec() == request.observation.quantity.get_Some_0().scope,
            request.observation.quantity.get_Some_0().partition.policy == request.observation.policy,
            Some(request.observation.quantity.get_Some_0().partition.subject) == request.observation.subject,
            Some(request.observation.quantity.get_Some_0().partition.interval) == request.observation.interval,
            Some(request.observation.quantity.get_Some_0().partition.scope) == request.observation.dependency_scope,
            (request.rate.get_Some_0().amount_scaled_spec() as int * request.observation.quantity.get_Some_0().amount_scaled as int) % super::price_scale_spec() == 0,
            0 <= (request.rate.get_Some_0().amount_scaled_spec() as int * request.observation.quantity.get_Some_0().amount_scaled as int) / super::price_scale_spec() <= i128::MAX as int,
        ensures price_admissible(request, rule),
    {
        reveal(price_admissible);
    }
    pub open spec fn quantity_proven_spec(
        rule: Rule,
        evidence: Evidence,
        quantity: ProvenQuantity,
        request: Request,
    ) -> bool {
        quantity.amount_scaled >= 0
            && quantity.unit == rule.price_unit
            && quantity.source == rule.price_source
            && quantity.provenance == rule.price_provenance
            && Some(quantity.scope) == evidence.scope
            && quantity.partition.policy == request.observation.policy
            && Some(quantity.partition.subject) == request.observation.subject
            && Some(quantity.partition.interval) == request.observation.interval
            && Some(quantity.partition.scope) == request.observation.dependency_scope
    }

    pub open spec fn valid_price(rule: Rule, evidence: Evidence, amount: PriceAmount) -> bool {
        amount.quantity_scaled_spec() >= 0
            && amount.rate_scaled_spec() >= 0
            && amount.minor_spec() >= 0
            && amount.minor_spec() as int == (amount.rate_scaled_spec() as int * amount.quantity_scaled_spec() as int) / super::price_scale_spec()
            && amount.unit_spec() == rule.price_unit
            && amount.source_spec() == rule.price_source
            && amount.provenance_spec() == rule.price_provenance
            && amount.rate_year_spec() == rule.rate_year
            && amount.rate_month_spec() == rule.rate_month
            && amount.rate_day_spec() == rule.rate_day
            && Some(amount.scope_spec()) == evidence.scope
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    evaluation.decision_spec() != Decision::Match || evaluation.evidence_spec().is_some(),
    evaluation.matches_observation(request.observation, super::rule_for_spec(request.observation.policy)),
    ensures
    result matches PriceInput::Priced(_) ==> evaluation.decision_spec() == Decision::Match,
    result matches PriceInput::Priced(_) ==> evaluation.evidence_spec().is_some(),
    result matches PriceInput::Priced(amount) ==> valid_price(evaluation.rule_spec(), evaluation.evidence_spec().get_Some_0(), amount),
    result matches PriceInput::Priced(amount) ==> amount.minor_spec() >= 0,
    result matches PriceInput::Priced(amount) ==> amount.rate_scaled_spec() == request.rate.get_Some_0().amount_scaled_spec(),
    result matches PriceInput::Priced(amount) ==> amount.quantity_scaled_spec() == request.observation.quantity.get_Some_0().amount_scaled,
    result matches PriceInput::Priced(amount) ==> amount.source_spec() == request.rate.get_Some_0().source_spec(),
    result matches PriceInput::Priced(amount) ==> amount.provenance_spec() == request.rate.get_Some_0().provenance_spec(),
    result matches PriceInput::Priced(amount) ==> amount.currency_spec() == request.rate.get_Some_0().currency_spec(),
        evaluation.decision_spec() == Decision::Match && evaluation.evidence_spec().is_some()
        && evaluation.evidence_spec().get_Some_0().protection == Some(Protection::Unprotected)
        && price_admissible(*request, evaluation.rule_spec()) ==> result matches PriceInput::Priced(_),
))]
fn price_input(evaluation: &Evaluation, request: &Request) -> PriceInput {
    #[cfg(inventory_verus)]
    proof! {
        reveal(Evaluation::decision_spec);
        reveal(Evaluation::evidence_spec);
        reveal(price_admissible);
        reveal(super::price_scale_spec);
        reveal(ProvenRate::amount_scaled_spec);
        reveal(ProvenRate::currency_spec);
        reveal(ProvenRate::unit_spec);
        reveal(ProvenRate::rate_year_spec);
        reveal(ProvenRate::rate_month_spec);
        reveal(ProvenRate::rate_day_spec);
        reveal(ProvenRate::source_spec);
        reveal(ProvenRate::provenance_spec);
        reveal(ProvenRate::scope_spec);
        reveal(PriceAmount::minor_spec);
        reveal(PriceAmount::unit_spec);
        reveal(PriceAmount::currency_spec);
        reveal(PriceAmount::rate_year_spec);
        reveal(PriceAmount::rate_month_spec);
        reveal(PriceAmount::rate_day_spec);
        reveal(PriceAmount::rate_scaled_spec);
        reveal(PriceAmount::quantity_scaled_spec);
        reveal(PriceAmount::source_spec);
        reveal(PriceAmount::provenance_spec);
        reveal(PriceAmount::scope_spec);
    }
    if !decision_is_match(evaluation.decision) {
        return PriceInput::None;
    }
    let rule = evaluation.rule;
    let Some(evidence) = evaluation.evidence else {
        return PriceInput::Unpriced(UnpricedReason::QuantityNotProven);
    };
    if !is_unprotected(evidence.protection) {
        return PriceInput::None;
    }
    let Some(quantity) = request.observation.quantity else {
        return PriceInput::Unpriced(UnpricedReason::QuantityUnavailable);
    };
    let Some(rate) = request.rate else {
        return PriceInput::Unpriced(UnpricedReason::RateUnavailable);
    };
    if !quantity_proven(rule, evidence, quantity, request) {
        return PriceInput::Unpriced(UnpricedReason::QuantityNotProven);
    }
    if rate.amount_scaled < 0
        || !unit_eq(rate.unit, rule.price_unit)
        || !source_eq(rate.source, rule.price_source)
        || !provenance_eq(rate.provenance, rule.price_provenance)
        || rate.rate_year != rule.rate_year
        || rate.rate_month != rule.rate_month
        || rate.rate_day != rule.rate_day
        || !scope_eq(rate.scope, quantity.scope)
    {
        return PriceInput::Unpriced(UnpricedReason::RateNotProven);
    }
    #[cfg(inventory_verus)]
    proof! {
        if price_admissible(*request, rule) {
            reveal(price_admissible);
            assert((rate.amount_scaled as int * quantity.amount_scaled as int) % super::price_scale_spec() == 0);
            assert(0 <= (rate.amount_scaled as int * quantity.amount_scaled as int) / super::price_scale_spec());
            assert((rate.amount_scaled as int * quantity.amount_scaled as int) / super::price_scale_spec() <= i128::MAX as int);
        }
    }
    match pricing::checked_price_amount(
        rate.amount_scaled,
        quantity.amount_scaled,
        true,
        rate.currency,
        (rate.rate_year, rate.rate_month, rate.rate_day),
    ) {
        Ok((minor, currency, (rate_year, rate_month, rate_day))) => {
            let amount = PriceAmount {
                minor,
                currency,
                unit: rule.price_unit,
                rate_year,
                rate_month,
                rate_day,
                rate_scaled: rate.amount_scaled,
                quantity_scaled: quantity.amount_scaled,
                source: rate.source,
                provenance: rate.provenance,
                scope: rate.scope,
            };
            if minor < 0 {
                PriceInput::Unpriced(UnpricedReason::NegativeAmount)
            } else {
                PriceInput::Priced(amount)
            }
        }
        Err(_) => PriceInput::Unpriced(UnpricedReason::PricingRejected),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantity_proven_spec(rule, evidence, quantity, *request),
))]
fn quantity_proven(
    rule: Rule,
    evidence: Evidence,
    quantity: ProvenQuantity,
    request: &Request,
) -> bool {
    #[cfg(inventory_verus)]
    proof! {
        reveal(quantity_proven_spec);
    }
    quantity.amount_scaled >= 0
        && unit_eq(quantity.unit, rule.price_unit)
        && source_eq(quantity.source, rule.price_source)
        && provenance_eq(quantity.provenance, rule.price_provenance)
        && opt_scope_eq(evidence.scope, Some(quantity.scope))
        && policy_eq(quantity.partition.policy, request.observation.policy)
        && opt_u64_eq(
            request.observation.subject,
            Some(quantity.partition.subject),
        )
        && opt_interval_eq(
            request.observation.interval,
            Some(quantity.partition.interval),
        )
        && opt_scope_eq(
            request.observation.dependency_scope,
            Some(quantity.partition.scope),
        )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn unit_eq(a: Unit, b: Unit) -> bool {
    match a {
        Unit::Attachments => matches!(b, Unit::Attachments),
        Unit::Bytes => matches!(b, Unit::Bytes),
        Unit::Hours => matches!(b, Unit::Hours),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn source_eq(a: EvidenceSource, b: EvidenceSource) -> bool {
    match a {
        EvidenceSource::Ec2TransitGatewayAttachments => {
            matches!(b, EvidenceSource::Ec2TransitGatewayAttachments)
        }
        EvidenceSource::CloudWatchVpnTunnelMetrics => {
            matches!(b, EvidenceSource::CloudWatchVpnTunnelMetrics)
        }
        EvidenceSource::BillingHoursLedger => matches!(b, EvidenceSource::BillingHoursLedger),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn provenance_eq(a: Provenance, b: Provenance) -> bool {
    match a {
        Provenance::AwsEc2Api => matches!(b, Provenance::AwsEc2Api),
        Provenance::AwsCloudWatch => matches!(b, Provenance::AwsCloudWatch),
        Provenance::AwsBilling => matches!(b, Provenance::AwsBilling),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn policy_eq(a: PolicyId, b: PolicyId) -> bool {
    match a {
        PolicyId::EmptyTransitGateway => matches!(b, PolicyId::EmptyTransitGateway),
        PolicyId::VpnSustainedIdle => matches!(b, PolicyId::VpnSustainedIdle),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == Decision::Match)))]
fn decision_is_match(a: Decision) -> bool {
    matches!(a, Decision::Match)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (p == Some(Protection::Unprotected))))]
fn is_unprotected(p: Option<Protection>) -> bool {
    matches!(p, Some(Protection::Unprotected))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn scope_eq(a: DependencyScope, b: DependencyScope) -> bool {
    a.account == b.account && a.region == b.region
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn opt_scope_eq(a: Option<DependencyScope>, b: Option<DependencyScope>) -> bool {
    match a {
        Some(x) => match b {
            Some(y) => scope_eq(x, y),
            None => false,
        },
        None => b.is_none(),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn opt_u64_eq(a: Option<u64>, b: Option<u64>) -> bool {
    match a {
        Some(x) => match b {
            Some(y) => x == y,
            None => false,
        },
        None => b.is_none(),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn interval_eq(a: Interval, b: Interval) -> bool {
    a.start_ms == b.start_ms && a.end_ms == b.end_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn opt_interval_eq(a: Option<Interval>, b: Option<Interval>) -> bool {
    match a {
        Some(x) => match b {
            Some(y) => interval_eq(x, y),
            None => false,
        },
        None => b.is_none(),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    evaluation.decision_spec() != Decision::Match || evaluation.evidence_spec().is_some(),
    price matches PriceInput::Priced(amount) ==> evaluation.evidence_spec().is_some()
        && valid_price(evaluation.rule_spec(), evaluation.evidence_spec().get_Some_0(), amount),
    ensures
    result.policy == evaluation.rule_spec().id,
    result.subject == evaluation.subject_spec(),
    result.decision == evaluation.decision_spec(),
    result.evidence == evaluation.evidence_spec(),
    evaluation.decision_spec() matches Decision::Unknown(_) ==> result.savings == Savings::NotAssessed,
    evaluation.decision_spec() == Decision::NoMatch ==> result.savings == Savings::NoMatch,
    result.savings matches Savings::Priced(_) ==> evaluation.decision_spec() == Decision::Match,
    result.savings matches Savings::Priced(_) ==> price matches PriceInput::Priced(_),
    evaluation.decision_spec() == Decision::Match && evaluation.evidence_spec().is_some()
        && evaluation.evidence_spec().get_Some_0().protection == Some(Protection::Unprotected)
        && (match price { PriceInput::Priced(amount) => amount.minor_spec() >= 0, _ => false })
        ==> result.savings matches Savings::Priced(_),
    result.savings matches Savings::Priced(_) ==> evaluation.evidence_spec().is_some(),
    result.savings matches Savings::Priced(amount) ==> valid_price(evaluation.rule_spec(), evaluation.evidence_spec().get_Some_0(), amount),
    match (price, result.savings) {
        (PriceInput::Priced(expected), Savings::Priced(actual)) => actual == expected,
        _ => true,
    },
    evaluation.decision_spec() == Decision::Match && evaluation.evidence_spec().is_some()
        && evaluation.evidence_spec().get_Some_0().protection == Some(Protection::Protected)
        ==> result.savings == Savings::Blocked(BlockReason::Protected),
    evaluation.decision_spec() == Decision::Match && evaluation.evidence_spec().is_some()
        && evaluation.evidence_spec().get_Some_0().protection == Some(Protection::RetentionLocked)
        ==> result.savings == Savings::Blocked(BlockReason::RetentionLocked),
))]
fn publish(evaluation: Evaluation, price: PriceInput) -> Publication {
    let mut savings = Savings::NotAssessed;
    let mut remediation = Remediation::NotAssessed;
    match (evaluation.decision, evaluation.evidence) {
        (Decision::Unknown(_), _) => {}
        (Decision::NoMatch, _) => {
            savings = Savings::NoMatch;
            remediation = Remediation::NoMatch;
        }
        (Decision::Match, Some(evidence)) => {
            match evidence.protection {
                Some(Protection::Protected) => {
                    savings = Savings::Blocked(BlockReason::Protected);
                    remediation = Remediation::Blocked(BlockReason::Protected);
                }
                Some(Protection::RetentionLocked) => {
                    savings = Savings::Blocked(BlockReason::RetentionLocked);
                    remediation = Remediation::Blocked(BlockReason::RetentionLocked);
                }
                Some(Protection::Unprotected) => {
                    remediation = Remediation::ReviewCleanup;
                    savings = match price {
                        PriceInput::Priced(amount) if amount.minor >= 0 => Savings::Priced(amount),
                        PriceInput::Priced(_) => Savings::Unpriced(UnpricedReason::NegativeAmount),
                        PriceInput::Unpriced(reason) => Savings::Unpriced(reason),
                        PriceInput::None => Savings::Unpriced(UnpricedReason::RateUnavailable),
                    };
                }
                None => {}
            }
        }
        (Decision::Match, None) => {}
    }
    Publication {
        policy: evaluation.rule.id,
        subject: evaluation.subject,
        decision: evaluation.decision,
        evidence: evaluation.evidence,
        savings,
        remediation,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.policy == request.observation.policy,
    result.subject == request.observation.subject,
    result.decision == super::classification(request.observation, super::rule_for_spec(request.observation.policy)),
    result.decision != Decision::Match ==> result.evidence.is_none(),
    result.decision == Decision::Match ==> result.evidence == Some(Evidence {
        source: request.observation.source,
        unit: request.observation.unit,
        interval: request.observation.interval,
        scope: request.observation.dependency_scope,
        provenance: request.observation.provenance,
        protection: request.observation.protection,
        attachments: request.observation.attachments,
        routes: request.observation.routes,
        bytes: request.observation.bytes,
        series: request.observation.series,
    }),
    result.decision matches Decision::Unknown(_) ==> result.savings == Savings::NotAssessed,
    result.decision == Decision::NoMatch ==> result.savings == Savings::NoMatch,
    result.savings matches Savings::Priced(_) ==> result.evidence.is_some(),
    result.savings matches Savings::Priced(amount) ==> valid_price(super::rule_for_spec(request.observation.policy), result.evidence.get_Some_0(), amount),
    result.savings matches Savings::Priced(amount) ==> amount.rate_scaled_spec() == request.rate.get_Some_0().amount_scaled_spec(),
    result.savings matches Savings::Priced(amount) ==> amount.quantity_scaled_spec() == request.observation.quantity.get_Some_0().amount_scaled,
    result.savings matches Savings::Priced(amount) ==> amount.source_spec() == request.rate.get_Some_0().source_spec(),
    result.savings matches Savings::Priced(amount) ==> amount.provenance_spec() == request.rate.get_Some_0().provenance_spec(),
    result.savings matches Savings::Priced(amount) ==> amount.currency_spec() == request.rate.get_Some_0().currency_spec(),
    result.savings matches Savings::Priced(amount) ==> amount.minor_spec() as int ==
        (request.rate.get_Some_0().amount_scaled_spec() as int * request.observation.quantity.get_Some_0().amount_scaled as int) / super::price_scale_spec(),
    request.observation.protection == Some(Protection::Unprotected)
        && super::classification(request.observation, super::rule_for_spec(request.observation.policy)) == Decision::Match
        && price_admissible(request, super::rule_for_spec(request.observation.policy))
        ==> result.savings matches Savings::Priced(_),
))]
pub fn assess(request: Request) -> Publication {
    let rule = rule_for(request.observation.policy);
    let evaluation = evaluate(request.observation, rule);
    #[cfg(inventory_verus)]
    proof! {
        reveal(Publication::evidence_spec);
        reveal(Evaluation::evidence_spec);
        reveal(Evaluation::matches_observation);
        reveal(ProvenRate::amount_scaled_spec);
        reveal(ProvenRate::currency_spec);
        reveal(ProvenRate::unit_spec);
        reveal(ProvenRate::rate_year_spec);
        reveal(ProvenRate::rate_month_spec);
        reveal(ProvenRate::rate_day_spec);
        reveal(ProvenRate::source_spec);
        reveal(ProvenRate::provenance_spec);
        reveal(ProvenRate::scope_spec);
        reveal(PriceAmount::minor_spec);
        reveal(PriceAmount::unit_spec);
        reveal(PriceAmount::currency_spec);
        reveal(PriceAmount::rate_year_spec);
        reveal(PriceAmount::rate_month_spec);
        reveal(PriceAmount::rate_day_spec);
        reveal(PriceAmount::rate_scaled_spec);
        reveal(PriceAmount::quantity_scaled_spec);
        reveal(PriceAmount::source_spec);
        reveal(PriceAmount::provenance_spec);
        reveal(PriceAmount::scope_spec);
        assert(rule == super::rule_for_spec(request.observation.policy));
        assert(evaluation.matches_observation(request.observation, rule));
        if evaluation.decision == Decision::Match {
            assert(evaluation.evidence_spec().get_Some_0().protection == request.observation.protection);
        }
    }
    let price = price_input(&evaluation, &request);
    publish(evaluation, price)
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("conflicting request for policy {policy:?} and subject {subject:?}")]
pub struct Conflict {
    pub policy: PolicyId,
    pub subject: Option<u64>,
}
#[cfg(not(any(inventory_verus, flux)))]
#[derive(Default)]
pub struct Consumer {
    findings: BTreeMap<(PolicyId, Option<u64>), (Request, Publication)>,
}
#[cfg(not(any(inventory_verus, flux)))]
impl Consumer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply(&mut self, requests: &[Request]) -> Result<Vec<Publication>, Conflict> {
        self.apply_routed(
            requests
                .iter()
                .copied()
                .map(|request| (request, request.observation.subject)),
        )
    }

    pub(super) fn apply_routed(
        &mut self,
        requests: impl IntoIterator<Item = (Request, Option<u64>)>,
    ) -> Result<Vec<Publication>, Conflict> {
        let mut staged = self.findings.clone();
        let mut batch = BTreeMap::new();
        for (request, routed_subject) in requests {
            let key = (request.observation.policy, routed_subject);
            if let Some(previous) = batch.get(&key) {
                if previous != &request {
                    return Err(Conflict {
                        policy: key.0,
                        subject: key.1,
                    });
                }
                continue;
            }
            batch.insert(key, request);
            let publication = assess(request);
            staged.insert(key, (request, publication));
        }
        let output = staged.values().map(|(_, finding)| *finding).collect();
        self.findings = staged;
        Ok(output)
    }

    pub(super) fn requests_routed(
        &self,
    ) -> impl Iterator<Item = ((PolicyId, Option<u64>), (&Request, &Publication))> {
        self.findings
            .iter()
            .map(|(key, (request, finding))| (*key, (request, finding)))
    }

    pub fn findings(&self) -> impl Iterator<Item = &Publication> {
        self.findings.values().map(|(_, finding)| finding)
    }

    pub(super) fn requests(&self) -> impl Iterator<Item = (&Request, &Publication)> {
        self.findings
            .values()
            .map(|(request, finding)| (request, finding))
    }
}
