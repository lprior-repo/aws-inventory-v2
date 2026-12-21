use super::{
    BlockReason, Decision, DependencyScope, Evaluation, Evidence, EvidenceSource, PolicyId,
    PriceAmount, Protection, ProvenQuantity, Provenance, Publication, Remediation, Rule, Savings,
    Unit, UnpricedReason, evaluate, rule_for,
};
#[cfg(any(inventory_verus, flux))]
#[path = "../../prices/p01/decision.rs"]
mod pricing;
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p01::decision as pricing;
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p01::{Rate, Unit as PriceUnit};
#[cfg(not(any(inventory_verus, flux)))]
use std::collections::BTreeMap;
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
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == proven_rate_spec(
        amount_scaled, currency, unit, rate_year, rate_month, rate_day, source, provenance, scope,
    )))]
    pub const fn new(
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
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.amount_scaled))]
    pub const fn amount_scaled(self) -> i128 {
        self.amount_scaled
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.currency))]
    pub const fn currency(self) -> [u8; 3] {
        self.currency
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.unit))]
    pub const fn unit(self) -> Unit {
        self.unit
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.rate_year))]
    pub const fn rate_year(self) -> u16 {
        self.rate_year
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.rate_month))]
    pub const fn rate_month(self) -> u8 {
        self.rate_month
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.rate_day))]
    pub const fn rate_day(self) -> u8 {
        self.rate_day
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.source))]
    pub const fn source(self) -> EvidenceSource {
        self.source
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.provenance))]
    pub const fn provenance(self) -> Provenance {
        self.provenance
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.scope))]
    pub const fn scope(self) -> DependencyScope {
        self.scope
    }

    #[cfg(not(any(inventory_verus, flux)))]
    pub fn from_rate(rate: Rate, scope: DependencyScope) -> Self {
        let unit = match rate.unit() {
            PriceUnit::Hours => Unit::Hours,
            PriceUnit::Bytes => Unit::Bytes,
            _ => Unit::Attachments,
        };
        Self::new(
            rate.amount().scaled_units(),
            rate.amount().currency().code(),
            unit,
            rate.rate_date().year(),
            rate.rate_date().month(),
            rate.rate_date().day(),
            EvidenceSource::BillingHoursLedger,
            Provenance::AwsBilling,
            scope,
        )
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
    pub fn from_rate(observation: super::Observation, rate: Rate, scope: DependencyScope) -> Self {
        Self::new(observation, Some(ProvenRate::from_rate(rate, scope)))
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
    pub open spec fn proven_rate_spec(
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
            let product = rate.amount_scaled as int * quantity.amount_scaled as int;
            quantity.amount_scaled >= 0
                && rate.amount_scaled >= 0
                && quantity.unit == rule.price_unit
                && quantity.source == rule.price_source
                && quantity.provenance == rule.price_provenance
                && Some(quantity.scope) == request.observation.dependency_scope
                && rate.unit == rule.price_unit
                && rate.source == rule.price_source
                && rate.provenance == rule.price_provenance
                && rate.rate_year == rule.rate_year
                && rate.rate_month == rule.rate_month
                && rate.rate_day == rule.rate_day
                && rate.scope == quantity.scope
                && quantity.partition.policy == request.observation.policy
                && Some(quantity.partition.subject) == request.observation.subject
                && Some(quantity.partition.interval) == request.observation.interval
                && Some(quantity.partition.scope) == request.observation.dependency_scope
                && product % super::PRICE_SCALE as int == 0
                && 0 <= product / super::PRICE_SCALE as int <= i128::MAX as int
        }
    }

    pub open spec fn valid_price(rule: Rule, evidence: Evidence, amount: PriceAmount) -> bool {
        amount.quantity_scaled >= 0
            && amount.rate_scaled >= 0
            && amount.minor >= 0
            && amount.minor as int == (amount.rate_scaled as int * amount.quantity_scaled as int) / super::PRICE_SCALE as int
            && amount.unit == rule.price_unit
            && amount.source == rule.price_source
            && amount.provenance == rule.price_provenance
            && amount.rate_year == rule.rate_year
            && amount.rate_month == rule.rate_month
            && amount.rate_day == rule.rate_day
            && Some(amount.scope) == evidence.scope
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    evaluation.decision != Decision::Match || evaluation.evidence.is_some(),
    ensures
    result.is_Priced() ==> evaluation.decision == Decision::Match,
    result.is_Priced() ==> evaluation.evidence.is_some(),
    result.is_Priced() ==> valid_price(evaluation.rule, evaluation.evidence.get_Some_0(), result->Priced_0),
    result.is_Priced() ==> result->Priced_0.rate_scaled == request.rate.get_Some_0().amount_scaled,
    result.is_Priced() ==> result->Priced_0.quantity_scaled == request.observation.quantity.get_Some_0().amount_scaled,
    result.is_Priced() ==> result->Priced_0.source == request.rate.get_Some_0().source,
    result.is_Priced() ==> result->Priced_0.provenance == request.rate.get_Some_0().provenance,
    result.is_Priced() ==> result->Priced_0.currency == request.rate.get_Some_0().currency,
    evaluation.decision == Decision::Match && evaluation.evidence.is_some()
        && evaluation.evidence.get_Some_0().protection == Some(Protection::Unprotected)
        && price_admissible(*request, evaluation.rule) ==> result.is_Priced(),
))]
fn price_input(evaluation: &Evaluation, request: &Request) -> PriceInput {
    if evaluation.decision != Decision::Match
        || evaluation.evidence.and_then(|evidence| evidence.protection)
            != Some(Protection::Unprotected)
    {
        return PriceInput::None;
    }
    let rule = evaluation.rule;
    let Some(evidence) = evaluation.evidence else {
        return PriceInput::Unpriced(UnpricedReason::QuantityNotProven);
    };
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
        || rate.unit != rule.price_unit
        || rate.source != rule.price_source
        || rate.provenance != rule.price_provenance
        || rate.rate_year != rule.rate_year
        || rate.rate_month != rule.rate_month
        || rate.rate_day != rule.rate_day
        || rate.scope != quantity.scope
    {
        return PriceInput::Unpriced(UnpricedReason::RateNotProven);
    }
    #[cfg(inventory_verus)]
    proof! {
        if price_admissible(*request, rule) {
            reveal(price_admissible);
            assert((rate.amount_scaled as int * quantity.amount_scaled as int) % super::PRICE_SCALE as int == 0);
            assert(0 <= (rate.amount_scaled as int * quantity.amount_scaled as int) / super::PRICE_SCALE as int);
            assert((rate.amount_scaled as int * quantity.amount_scaled as int) / super::PRICE_SCALE as int <= i128::MAX as int);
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quantity.amount_scaled >= 0
    && quantity.unit == rule.price_unit
    && quantity.source == rule.price_source
    && quantity.provenance == rule.price_provenance
    && Some(quantity.scope) == evidence.scope
    && quantity.partition.policy == request.observation.policy
    && Some(quantity.partition.subject) == request.observation.subject
    && Some(quantity.partition.interval) == evidence.interval
    && Some(quantity.partition.scope) == request.observation.dependency_scope))]
fn quantity_proven(
    rule: Rule,
    evidence: Evidence,
    quantity: ProvenQuantity,
    request: &Request,
) -> bool {
    quantity.amount_scaled >= 0
        && quantity.unit == rule.price_unit
        && quantity.source == rule.price_source
        && quantity.provenance == rule.price_provenance
        && Some(quantity.scope) == evidence.scope
        && quantity.partition.policy == request.observation.policy
        && Some(quantity.partition.subject) == request.observation.subject
        && Some(quantity.partition.interval) == evidence.interval
        && Some(quantity.partition.scope) == request.observation.dependency_scope
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.policy == evaluation.rule.id,
    result.subject == evaluation.subject,
    result.decision == evaluation.decision,
    result.evidence == evaluation.evidence,
    evaluation.decision.is_Unknown() ==> result.savings == Savings::NotAssessed,
    evaluation.decision == Decision::NoMatch ==> result.savings == Savings::NoMatch,
    result.savings.is_Priced() ==> evaluation.decision == Decision::Match,
    result.savings.is_Priced() ==> evaluation.evidence.is_some(),
    result.savings.is_Priced() ==> valid_price(evaluation.rule, evaluation.evidence.get_Some_0(), result.savings->Priced_0),
    evaluation.decision == Decision::Match && evaluation.evidence.is_some()
        && evaluation.evidence.get_Some_0().protection == Some(Protection::Unprotected)
        && price.is_Priced() ==> result.savings == Savings::Priced(price->Priced_0),
    evaluation.decision == Decision::Match && evaluation.evidence.is_some()
        && evaluation.evidence.get_Some_0().protection == Some(Protection::Protected)
        ==> result.savings == Savings::Blocked(BlockReason::Protected),
    evaluation.decision == Decision::Match && evaluation.evidence.is_some()
        && evaluation.evidence.get_Some_0().protection == Some(Protection::RetentionLocked)
        ==> result.savings == Savings::Blocked(BlockReason::RetentionLocked),
))]
fn publish(evaluation: Evaluation, price: PriceInput) -> Publication {
    let mut savings = Savings::NotAssessed;
    let mut remediation = Remediation::NotAssessed;
    match evaluation.decision {
        Decision::Unknown(_) => {}
        Decision::NoMatch => {
            savings = Savings::NoMatch;
            remediation = Remediation::NoMatch;
        }
        Decision::Match => {
            let evidence = evaluation.evidence.unwrap();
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
    result.decision == super::classification(request.observation, rule_for(request.observation.policy)),
    result.decision.is_Unknown() ==> result.savings == Savings::NotAssessed,
    result.decision == Decision::NoMatch ==> result.savings == Savings::NoMatch,
    result.savings.is_Priced() ==> result.evidence.is_some(),
    result.savings.is_Priced() ==> valid_price(rule_for(request.observation.policy), result.evidence.get_Some_0(), result.savings->Priced_0),
    result.savings.is_Priced() ==> result.savings->Priced_0.rate_scaled == request.rate.get_Some_0().amount_scaled,
    result.savings.is_Priced() ==> result.savings->Priced_0.quantity_scaled == request.observation.quantity.get_Some_0().amount_scaled,
    result.savings.is_Priced() ==> result.savings->Priced_0.source == request.rate.get_Some_0().source,
    result.savings.is_Priced() ==> result.savings->Priced_0.provenance == request.rate.get_Some_0().provenance,
    result.savings.is_Priced() ==> result.savings->Priced_0.currency == request.rate.get_Some_0().currency,
    result.savings.is_Priced() ==> result.savings->Priced_0.minor as int ==
        (request.rate.get_Some_0().amount_scaled as int * request.observation.quantity.get_Some_0().amount_scaled as int) / super::PRICE_SCALE as int,
    request.observation.protection == Some(Protection::Unprotected)
        && super::classification(request.observation, rule_for(request.observation.policy)) == Decision::Match
        && price_admissible(request, rule_for(request.observation.policy))
        ==> result.savings.is_Priced(),
))]
pub fn assess(request: Request) -> Publication {
    let evaluation = evaluate(request.observation, rule_for(request.observation.policy));
    let price = price_input(&evaluation, &request);
    publish(evaluation, price)
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
        let mut staged = self.findings.clone();
        let mut batch = BTreeMap::new();
        for request in requests.iter().copied() {
            let key = (request.observation.policy, request.observation.subject);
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

    pub fn findings(&self) -> impl Iterator<Item = &Publication> {
        self.findings.values().map(|(_, finding)| finding)
    }

    pub(super) fn requests(&self) -> impl Iterator<Item = (&Request, &Publication)> {
        self.findings
            .values()
            .map(|(request, finding)| (request, finding))
    }
}
