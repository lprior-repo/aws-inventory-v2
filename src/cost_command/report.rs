//! Pure validation, library pipeline, roll-up and rendering of the cost
//! report (`Validate`, `Fold`, `Emit` in specs/tla/cost_command).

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

/// A stored-resource identity the candidate join looks for:
/// (account, region, resource ID).
pub type CandidateKey = (String, String, String);

/// `count = rowCount` (`row_count_mismatch`), then `count > 0`
/// (`empty_period`).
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

/// The library ledger and its account and region allocations.
pub struct Ledger<'id, 'data> {
    pub reconciliation: BillReconciliation<'id, 'data>,
    pub accounts: AccountCategoryTotals<'data, 'id>,
    pub regions: RegionTotals<'data>,
}

/// `reconcile_bill_exports`, `allocate_accounts` and `allocate_bill_regions`.
/// A library rejection of any line is `invalid_line`.
pub fn reconcile<'id, 'data>(
    exports: &[BillExport<'id, '_, 'data>],
) -> Result<Ledger<'id, 'data>, Refusal> {
    let reconciliation = reconcile_bill_exports(exports)
        .map_err(|error| refuse(Reason::InvalidLine, error.to_string()))?;
    let accounts = allocate_accounts(&reconciliation).map_err(|error| match error {
        AccountAllocationError::Overflow => refuse(Reason::Overflow, error.to_string()),
        _ => refuse(Reason::InvalidLine, error.to_string()),
    })?;
    let regions = allocate_bill_regions(&reconciliation).map_err(|error| match error {
        RegionAllocationError::Overflow => refuse(Reason::Overflow, error.to_string()),
        _ => refuse(Reason::InvalidLine, error.to_string()),
    })?;
    Ok(Ledger {
        reconciliation,
        accounts,
        regions,
    })
}

/// The normalized identity of each ledger line, in ledger order, or `None`
/// when it does not normalize (`normalize_cur_line`).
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

/// The distinct keys to look up, sorted.
pub fn distinct_keys(keys: &[Option<CandidateKey>]) -> Vec<CandidateKey> {
    keys.iter()
        .flatten()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The verdict of each line against the one stored-key snapshot.
pub fn verdicts(keys: &[Option<CandidateKey>], stored: &BTreeSet<CandidateKey>) -> Vec<Verdict> {
    keys.iter()
        .map(|key| match key {
            None => Verdict::Unnormalized,
            Some(key) if stored.contains(key) => Verdict::Matched,
            Some(_) => Verdict::NotStored,
        })
        .collect()
}

/// Totals of one currency. No FX conversion happens anywhere.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CurrencyReport {
    pub total: Sum,
    /// Cost lines whose shortest decimal was rounded to 10 digits.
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
    /// `None` without `--database-env`: the join is absent.
    pub candidate: Option<CandidateCounts>,
}

/// The library's eight charge categories by report name; the match is
/// exhaustive, so every line has exactly one (`CategoryPartition`).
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

pub fn account_name(account: AccountIdentity<'_>) -> String {
    match account {
        AccountIdentity::Account(id) => id.to_owned(),
        AccountIdentity::UnallocatedAccount => "unallocated".to_owned(),
    }
}

pub fn region_name(kind: RegionKind<'_>) -> String {
    match kind {
        RegionKind::Global => "global".to_owned(),
        RegionKind::UnknownRegion => "unknown".to_owned(),
        RegionKind::Regional(region) => region.to_owned(),
        RegionKind::Unallocated => "unallocated".to_owned(),
    }
}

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

/// Rolls the library buckets up per currency (`Fold`). `rounded` holds the
/// global row numbers of cost lines that were rounded; `verdicts`, when the
/// join ran, holds one verdict per ledger line.
pub fn build_report(
    period: &str,
    parts: usize,
    ledger: &Ledger<'_, '_>,
    rounded: &BTreeSet<usize>,
    verdicts: Option<&[Verdict]>,
) -> Result<Report, Refusal> {
    let mut currencies: BTreeMap<String, CurrencyReport> = BTreeMap::new();
    let mut categories: BTreeMap<String, [Sum; CATEGORY_COUNT]> = BTreeMap::new();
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
    let candidate = match verdicts {
        Some(verdicts) if verdicts.len() == contributions.len() => Some(count_verdicts(verdicts)),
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

/// Decimal text of an amount in units of 10^-10, without trailing zeros.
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

/// JSON rendering, ordered by currency and then bucket key, bytewise.
pub fn render_json(report: &Report) -> String {
    let mut text = serde_json::to_string_pretty(&report_value(report)).unwrap_or_default();
    text.push('\n');
    text
}

/// The JSON object `render_json` prints; the client report embeds it.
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

/// CSV rendering with the same ordering: `section,currency,key,total,lines`.
pub fn render_csv(report: &Report) -> String {
    let mut text = String::from("section,currency,key,total,lines\n");
    let mut row = |section: &str, currency: &str, key: &str, total: &str, lines: &str| {
        let fields = [section, currency, key, total, lines].map(csv_field);
        text.push_str(&fields.join(","));
        text.push('\n');
    };
    row("period", "", &report.period, "", "");
    for (currency, totals) in &report.currencies {
        row(
            "currency",
            currency,
            "",
            &money_text(totals.total.units),
            &totals.total.lines.to_string(),
        );
        row(
            "rounded_lines",
            currency,
            "",
            "",
            &totals.rounded_lines.to_string(),
        );
        for (section, map) in [("account", &totals.accounts), ("region", &totals.regions)] {
            for (key, sum) in map {
                row(
                    section,
                    currency,
                    key,
                    &money_text(sum.units),
                    &sum.lines.to_string(),
                );
            }
        }
        for (key, sum) in &totals.categories {
            row(
                "category",
                currency,
                key,
                &money_text(sum.units),
                &sum.lines.to_string(),
            );
        }
    }
    match report.candidate {
        Some(counts) => {
            row(
                "candidate_match",
                "",
                "matched",
                "",
                &counts.matched.to_string(),
            );
            row(
                "candidate_match",
                "",
                "unmatched",
                "",
                &counts.unmatched.to_string(),
            );
        }
        None => row("candidate_match", "", "absent", "", ""),
    }
    text
}

/// RFC 4180 quoting when a field holds a comma, quote or line break.
pub fn csv_field(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_owned()
    }
}

#[cfg(test)]
mod tests;
