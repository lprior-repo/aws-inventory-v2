use super::{BalanceError, BalancingLog, BalancingPrice, recommendation};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    MAX_SAVINGS_RECOMMENDATIONS, SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

pub const MAX_REPORT_FINDINGS: usize = MAX_SAVINGS_RECOMMENDATIONS;

pub fn savings_report_csv<'view, 'data>(
    log: &BalancingLog,
    view: &'view AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    prices: &[&BalancingPrice<'_, '_>],
) -> Result<String, BalanceError>
where
    'data: 'view,
{
    let finding_count = view.findings().count();
    if finding_count > MAX_REPORT_FINDINGS || prices.len() > MAX_REPORT_FINDINGS {
        return Err(BalanceError::ReportTooLarge);
    }
    let mut bindings: Vec<(FindingView<'view>, &BalancingPrice<'_, '_>)> = Vec::new();
    bindings
        .try_reserve_exact(finding_count)
        .map_err(|_| BalanceError::BatchAllocation)?;
    for finding in view.findings() {
        let index = log
            .active_position(finding.finding(), finding.resource())
            .ok_or(BalanceError::StaleFinding)?;
        if log.entries().get(index) != Some(finding.finding()) {
            return Err(BalanceError::StaleFinding);
        }
        let price = prices
            .iter()
            .find(|price| price.resource() == finding.resource())
            .copied()
            .ok_or(BalanceError::ResourceMismatch)?;
        if prices
            .iter()
            .filter(|candidate| candidate.resource() == finding.resource())
            .count()
            != 1
        {
            return Err(BalanceError::ResourceMismatch);
        }
        bindings.push((finding, price));
    }
    let mut amount_texts: Vec<Option<String>> = Vec::new();
    amount_texts
        .try_reserve_exact(bindings.len())
        .map_err(|_| BalanceError::BatchAllocation)?;
    for (finding, _) in &bindings {
        let amount_text = match finding.finding().envelope().amount_basis() {
            crate::evidence::fact::AmountBasis::Gross { usd_micros } => {
                let check = super::CheckId::from_rule_id(finding.finding().rule_id())
                    .ok_or(BalanceError::UnsupportedRule)?;
                Some(super::public::monthly_text(check, usd_micros)?)
            }
            crate::evidence::fact::AmountBasis::Absent
            | crate::evidence::fact::AmountBasis::Uncertain { .. } => None,
            crate::evidence::fact::AmountBasis::KnownZero
            | crate::evidence::fact::AmountBasis::Incremental { .. } => {
                return Err(BalanceError::UnsupportedAmountBasis);
            }
        };
        amount_texts.push(amount_text);
    }
    let mut recommendations: Vec<SavingsRecommendationInput<'_>> = Vec::new();
    recommendations
        .try_reserve_exact(bindings.len())
        .map_err(|_| BalanceError::BatchAllocation)?;
    for ((finding, price), amount_text) in bindings.iter().zip(&amount_texts) {
        recommendations.push(recommendation(
            log,
            *finding,
            price,
            amount_text.as_deref(),
        )?);
    }
    encode_savings_csv(view, safe_report, &recommendations).map_err(BalanceError::from)
}
