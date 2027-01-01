use super::fold::{
    CATEGORY_COUNT, CandidateCounts, Sum, Verdict, add, add_category, count_verdicts,
};
use super::refusal::{Reason, Refusal, refuse};
use inventory_assessment::finance::account_allocation::{
    AccountAllocationError, AccountCategoryTotals, AccountIdentity, allocate_accounts,
};
use inventory_assessment::finance::bill::{BillExport, BillReconciliation, reconcile_bill_exports};
use inventory_assessment::finance::charge_category::ChargeCategory;
use inventory_assessment::finance::region_allocation::{
    RegionAllocationError, RegionKind, RegionTotals, allocate_bill_regions,
};
use inventory_assessment::finance::resource_identity::{CurResourceIdentity, normalize_cur_line};
use inventory_assessment::prices::p01::Currency;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub type CandidateKey = (String, String, String);

pub fn validate_counts(read: usize, claimed: usize) -> Result<(), Refusal> {
    if read != claimed {
        return Err(refuse(
            Reason::RowCountMismatch,
            format!("read {read} rows but the manifest claims {claimed}"),
        ));
    }
    if read == 0 {
        return Err(refuse(
            Reason::EmptyPeriod,
            "the export lists no rows for this billing period",
        ));
    }
    Ok(())
}

pub struct Ledger<'id, 'data> {
    pub reconciliation: BillReconciliation<'id, 'data>,
    pub accounts: AccountCategoryTotals<'data, 'id>,
    pub regions: RegionTotals<'data>,
}

pub fn reconcile<'id, 'data>(
    exports: &[BillExport<'id, '_, 'data>],
) -> Result<Ledger<'id, 'data>, Refusal> {
    let reconciliation = reconcile_bill_exports(exports)
        .map_err(|error| refuse(Reason::InvalidLine, error.to_string()))?;
    let accounts = allocate_accounts(&reconciliation).map_err(|error| {
        let reason = if error == AccountAllocationError::Overflow {
            Reason::Overflow
        } else {
            Reason::InvalidLine
        };
        refuse(reason, error.to_string())
    })?;
    let regions = allocate_bill_regions(&reconciliation).map_err(|error| {
        let reason = if error == RegionAllocationError::Overflow {
            Reason::Overflow
        } else {
            Reason::InvalidLine
        };
        refuse(reason, error.to_string())
    })?;
    Ok(Ledger {
        reconciliation,
        accounts,
        regions,
    })
}

#[must_use]
pub fn candidate_keys(reconciliation: &BillReconciliation<'_, '_>) -> Vec<Option<CandidateKey>> {
    reconciliation
        .contributions()
        .iter()
        .map(
            |contribution| match normalize_cur_line(contribution.source_line().normalized()) {
                CurResourceIdentity::Matched(key) => Some((
                    key.account().as_str().to_owned(),
                    key.region().as_str().to_owned(),
                    key.resource_id().as_str().to_owned(),
                )),
                CurResourceIdentity::Unmatched(_) => None,
            },
        )
        .collect()
}

#[must_use]
pub fn distinct_keys(keys: &[Option<CandidateKey>]) -> Vec<CandidateKey> {
    keys.iter()
        .flatten()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[must_use]
pub fn verdicts(keys: &[Option<CandidateKey>], stored: &BTreeSet<CandidateKey>) -> Vec<Verdict> {
    keys.iter()
        .map(|key| match key {
            None => Verdict::Unnormalized,
            Some(matched_key) if stored.contains(matched_key) => Verdict::Matched,
            Some(_) => Verdict::NotStored,
        })
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CurrencyReport {
    pub total: Sum,
    pub rounded_lines: usize,
    pub accounts: BTreeMap<String, Sum>,
    pub regions: BTreeMap<String, Sum>,
    pub categories: BTreeMap<&'static str, Sum>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub period: String,
    pub parts: usize,
    pub lines: usize,
    pub currencies: BTreeMap<String, CurrencyReport>,
    pub candidate: Option<CandidateCounts>,
}

#[must_use]
pub const fn category_index(category: ChargeCategory) -> usize {
    match category {
        ChargeCategory::Unclassified => 0,
        ChargeCategory::Usage => 1,
        ChargeCategory::Credit => 2,
        ChargeCategory::Refund => 3,
        ChargeCategory::Tax => 4,
        ChargeCategory::Fee => 5,
        ChargeCategory::Discount => 6,
        ChargeCategory::Commitment => 7,
    }
}

pub const CATEGORY_NAMES: [&str; CATEGORY_COUNT] = [
    "unclassified",
    "usage",
    "credit",
    "refund",
    "tax",
    "fee",
    "discount",
    "commitment",
];

#[must_use]
pub fn account_name(account: AccountIdentity<'_>) -> String {
    match account {
        AccountIdentity::Account(id) => id.to_owned(),
        AccountIdentity::UnallocatedAccount => "unallocated".to_owned(),
    }
}

#[must_use]
pub fn region_name(kind: RegionKind<'_>) -> String {
    match kind {
        RegionKind::Global => "global".to_owned(),
        RegionKind::UnknownRegion => "unknown".to_owned(),
        RegionKind::Regional(region) => region.to_owned(),
        RegionKind::Unallocated => "unallocated".to_owned(),
    }
}

#[must_use]
pub fn currency_name(currency: Currency) -> String {
    String::from_utf8_lossy(&currency.code()).into_owned()
}

fn overflow() -> Refusal {
    refuse(
        Reason::Overflow,
        "a report total exceeds the supported range",
    )
}

fn bump(
    map: &mut BTreeMap<String, Sum>,
    key: String,
    units: i128,
    lines: usize,
) -> Result<(), Refusal> {
    let slot = map.entry(key).or_default();
    *slot = add(*slot, units, lines).ok_or_else(overflow)?;
    Ok(())
}

fn add_categories(
    ledger: &Ledger<'_, '_>,
    currencies: &mut BTreeMap<String, CurrencyReport>,
) -> Result<(), Refusal> {
    let mut categories: BTreeMap<String, [Sum; CATEGORY_COUNT]> = BTreeMap::new();
    for total in ledger.accounts.categories() {
        let slots = categories
            .entry(currency_name(total.currency()))
            .or_insert([Sum::default(); CATEGORY_COUNT]);
        add_category(
            slots,
            category_index(total.category()),
            total.amount().scaled_units(),
            total.line_count(),
        )
        .ok_or_else(overflow)?;
    }
    for (currency, slots) in categories {
        let entry = currencies.entry(currency).or_default();
        for (name, sum) in CATEGORY_NAMES.into_iter().zip(slots) {
            if sum.lines > 0 {
                entry.categories.insert(name, sum);
            }
        }
    }
    Ok(())
}

pub fn build_report(
    period: &str,
    parts: usize,
    ledger: &Ledger<'_, '_>,
    rounded: &BTreeSet<usize>,
    verdicts: Option<&[Verdict]>,
) -> Result<Report, Refusal> {
    let mut currencies: BTreeMap<String, CurrencyReport> = BTreeMap::new();
    let contributions = ledger.reconciliation.contributions();
    for contribution in contributions {
        let line = contribution.source_line();
        let entry = currencies
            .entry(currency_name(line.currency()))
            .or_default();
        entry.total = add(entry.total, line.amount().scaled_units(), 1).ok_or_else(overflow)?;
        if rounded.contains(&line.row_number()) {
            entry.rounded_lines = entry.rounded_lines.checked_add(1).ok_or_else(overflow)?;
        }
    }
    for total in ledger.accounts.accounts() {
        let entry = currencies
            .entry(currency_name(total.currency()))
            .or_default();
        bump(
            &mut entry.accounts,
            account_name(total.account()),
            total.amount().scaled_units(),
            total.line_count(),
        )?;
    }
    for bucket in ledger.regions.buckets() {
        let entry = currencies
            .entry(currency_name(bucket.currency()))
            .or_default();
        bump(
            &mut entry.regions,
            region_name(bucket.identity().kind()),
            bucket.net().scaled_units(),
            bucket.line_count(),
        )?;
    }
    add_categories(ledger, &mut currencies)?;
    let candidate = match verdicts {
        Some(present_verdicts) if present_verdicts.len() == contributions.len() => {
            Some(count_verdicts(present_verdicts))
        }
        Some(_) => {
            return Err(refuse(
                Reason::Overflow,
                "candidate verdicts do not match the ledger",
            ));
        }
        None => None,
    };
    Ok(Report {
        period: period.to_owned(),
        parts,
        lines: contributions.len(),
        currencies,
        candidate,
    })
}

#[must_use]
pub fn money_text(units: i128) -> String {
    const SCALE: u128 = 10_000_000_000;
    let magnitude = units.unsigned_abs();
    let whole = magnitude.checked_div(SCALE).unwrap_or_default();
    let fraction = magnitude.checked_rem(SCALE).unwrap_or_default();
    let mut text = String::new();
    if units < 0 {
        text.push('-');
    }
    text.push_str(&whole.to_string());
    if fraction != 0 {
        let digits = format!("{fraction:010}");
        text.push('.');
        text.push_str(digits.trim_end_matches('0'));
    }
    text
}

const BASIS: &str = "validated CUR 2.0 rows read from the export manifest; the source is not authenticated, totals are per currency with no conversion, and candidate matches are not attested attribution";

fn buckets(map: &BTreeMap<String, Sum>, key: &str) -> Value {
    Value::Array(
        map.iter()
            .map(|(name, sum)| json!({key: name, "total": money_text(sum.units), "lines": sum.lines}))
            .collect(),
    )
}

#[must_use]
pub fn render_json(report: &Report) -> String {
    format!("{:#}\n", report_value(report))
}

#[must_use]
pub fn report_value(report: &Report) -> Value {
    let currencies: Vec<Value> = report
        .currencies
        .iter()
        .map(|(currency, totals)| {
            let categories: BTreeMap<String, Sum> = totals
                .categories
                .iter()
                .map(|(name, sum)| ((*name).to_owned(), *sum))
                .collect();
            json!({
                "currency": currency,
                "total": money_text(totals.total.units),
                "lines": totals.total.lines,
                "rounded_lines": totals.rounded_lines,
                "accounts": buckets(&totals.accounts, "account"),
                "regions": buckets(&totals.regions, "region"),
                "categories": buckets(&categories, "category"),
            })
        })
        .collect();
    let candidate = match report.candidate {
        Some(counts) => json!({"matched": counts.matched, "unmatched": counts.unmatched}),
        None => Value::Null,
    };
    json!({
        "period": report.period,
        "basis": BASIS,
        "parts": report.parts,
        "lines": report.lines,
        "rounding": "shortest round-trip decimal of each double, rounded half to even at the 10th fractional digit",
        "currencies": currencies,
        "candidate_match": candidate,
    })
}

pub fn render_csv(
    report: &Report,
) -> Result<String, inventory_assessment::report::csv::field::FieldError> {
    use inventory_assessment::report::csv::field::{FieldError, append_field};
    let mut text = String::from("section,currency,key,total,lines\n");
    let mut row = |section: &str,
                   currency: &str,
                   key: &str,
                   total: &str,
                   lines: &str|
     -> Result<(), FieldError> {
        for field in [section, currency, key] {
            append_field(&mut text, field)?;
            text.push(',');
        }
        text.push_str(total);
        text.push(',');
        text.push_str(lines);
        text.push('\n');
        Ok(())
    };
    row("period", "", &report.period, "", "")?;
    for (currency, totals) in &report.currencies {
        row(
            "currency",
            currency,
            "",
            &money_text(totals.total.units),
            &totals.total.lines.to_string(),
        )?;
        row(
            "rounded_lines",
            currency,
            "",
            "",
            &totals.rounded_lines.to_string(),
        )?;
        for (section, map) in [("account", &totals.accounts), ("region", &totals.regions)] {
            for (key, sum) in map {
                row(
                    section,
                    currency,
                    key,
                    &money_text(sum.units),
                    &sum.lines.to_string(),
                )?;
            }
        }
        for (key, sum) in &totals.categories {
            row(
                "category",
                currency,
                key,
                &money_text(sum.units),
                &sum.lines.to_string(),
            )?;
        }
    }
    if let Some(counts) = report.candidate {
        for (label, count) in [("matched", counts.matched), ("unmatched", counts.unmatched)] {
            row("candidate_match", "", label, "", &count.to_string())?;
        }
    } else {
        row("candidate_match", "", "absent", "", "")?;
    }
    Ok(text)
}

#[cfg(test)]
mod tests;
