use super::*;
use crate::cost_command::projection::OwnedRow;
use inventory_assessment::finance::bill::BillExport;
use proptest::prelude::*;

const PAYER: &str = "123456789012";
const ACCOUNT_A: &str = "111111111111";
const ACCOUNT_B: &str = "222222222222";

#[derive(Clone, Debug)]
struct Line {
    currency: &'static str,
    account: Option<&'static str>,
    region: &'static str,
    kind: &'static str,
    reservation: bool,
    amount: String,
    rounded: bool,
    resource: Option<&'static str>,
}

fn line(
    currency: &'static str,
    account: Option<&'static str>,
    region: &'static str,
    kind: &'static str,
    amount: &str,
) -> Line {
    Line {
        currency,
        account,
        region,
        kind,
        reservation: false,
        amount: amount.to_owned(),
        rounded: false,
        resource: None,
    }
}

fn owned(number: usize, line: &Line) -> OwnedRow {
    let interval_end = if line.kind == "Usage" {
        "2026-01-05T13:00:00Z"
    } else {
        "2026-01-05T12:00:00Z"
    };
    OwnedRow {
        row_number: number,
        cost_rounded: line.rounded,
        line_item_type: Some(line.kind.to_owned()),
        reservation_arn: line.reservation.then(|| {
            format!(
                "arn:aws:ec2:{}:{PAYER}:reserved-instances/ri-123",
                line.region
            )
        }),
        period_start: Some("2026-01-01T00:00:00Z".to_owned()),
        payer_account: Some(PAYER.to_owned()),
        usage_account: line.account.map(str::to_owned),
        region: Some(line.region.to_owned()),
        service: Some("AmazonEC2".to_owned()),
        usage: Some("BoxUsage:m7i.large".to_owned()),
        usage_start: Some("2026-01-05T12:00:00Z".to_owned()),
        usage_end: Some(interval_end.to_owned()),
        usage_amount: Some("1".to_owned()),
        amount: Some(line.amount.clone()),
        currency: Some(line.currency.to_owned()),
        resource_id: line.resource.map(str::to_owned),
    }
}

fn run(parts: &[Vec<Line>], stored: Option<&BTreeSet<CandidateKey>>) -> Result<Report, Refusal> {
    let mut number = 0;
    let rows: Vec<Vec<OwnedRow>> = parts
        .iter()
        .map(|part| {
            part.iter()
                .map(|line| {
                    number += 1;
                    owned(number, line)
                })
                .collect()
        })
        .collect();
    let rounded: BTreeSet<usize> = rows
        .iter()
        .flatten()
        .filter(|row| row.cost_rounded)
        .map(|row| row.row_number)
        .collect();
    let views: Vec<Vec<_>> = rows
        .iter()
        .map(|part| part.iter().map(OwnedRow::view).collect())
        .collect();
    let ids: Vec<String> = (0..parts.len())
        .map(|index| format!("data/part-{index}.parquet"))
        .collect();
    let exports: Vec<BillExport<'_, '_, '_>> = ids
        .iter()
        .zip(&views)
        .filter(|(_, item_rows)| !item_rows.is_empty())
        .map(|(id, item_rows)| BillExport::new(id, item_rows))
        .collect();
    let ledger = reconcile(&exports)?;
    let keys = candidate_keys(&ledger.reconciliation);
    let verdicts = stored.map(|inner_stored| verdicts(&keys, inner_stored));
    build_report(
        "2026-01",
        parts.len(),
        &ledger,
        &rounded,
        verdicts.as_deref(),
    )
}

fn units(text: &str) -> i128 {
    let negative = text.starts_with('-');
    let body = text.trim_start_matches('-');
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    let value: i128 = format!("{int}{frac:0<10}").parse().unwrap_or(i128::MAX);
    if negative { -value } else { value }
}

#[test]
fn counts_are_checked_before_the_library_runs() {
    assert_eq!(validate_counts(3, 3), Ok(()));
    assert_eq!(
        validate_counts(3, 4).map_err(|r| r.reason),
        Err(Reason::RowCountMismatch)
    );
    assert_eq!(
        validate_counts(4, 3).map_err(|r| r.reason),
        Err(Reason::RowCountMismatch)
    );
    assert_eq!(
        validate_counts(0, 0).map_err(|r| r.reason),
        Err(Reason::EmptyPeriod)
    );
}

#[test]
fn the_conservation_pool_rolls_up_per_currency_with_every_bucket_kind() -> Result<(), Refusal> {
    let mut fee = line("USD", Some(ACCOUNT_A), "us-east-1", "Fee", "0.25");
    fee.reservation = true;
    let mut credit = line("USD", Some(ACCOUNT_B), "us-east-1", "Credit", "-0.17");
    credit.rounded = true;
    let parts = vec![
        vec![
            line("USD", Some(ACCOUNT_A), "us-east-1", "Usage", "2"),
            line("EUR", Some(ACCOUNT_B), "", "Tax", "-0.5"),
            credit,
        ],
        vec![
            line("USD", None, "global", "SavingsPlanNegation", "0"),
            fee,
            line(
                "EUR",
                Some(ACCOUNT_A),
                "us-east-1",
                "FlateRateSubscription",
                "0.35",
            ),
            line("EUR", Some(ACCOUNT_A), "not-a-region", "SomethingNew", "1"),
        ],
    ];
    let report = run(&parts, None)?;
    assert_eq!(report.lines, 7);
    assert_eq!(report.parts, 2);
    assert_eq!(report.candidate, None);
    let usd = report.currencies.get("USD").cloned().unwrap_or_default();
    let eur = report.currencies.get("EUR").cloned().unwrap_or_default();
    assert_eq!(
        usd.total,
        Sum {
            units: 20_800_000_000,
            lines: 4
        }
    );
    assert_eq!(usd.rounded_lines, 1);
    assert_eq!(
        eur.total,
        Sum {
            units: 8_500_000_000,
            lines: 3
        }
    );
    assert_eq!(eur.rounded_lines, 0);
    assert_eq!(
        usd.accounts.get("unallocated"),
        Some(&Sum { units: 0, lines: 1 })
    );
    assert_eq!(usd.regions.get("global"), Some(&Sum { units: 0, lines: 1 }));
    assert_eq!(
        eur.regions.get("unknown"),
        Some(&Sum {
            units: -5_000_000_000,
            lines: 1
        })
    );
    assert_eq!(
        eur.regions.get("unallocated"),
        Some(&Sum {
            units: 10_000_000_000,
            lines: 1
        })
    );
    assert_eq!(
        usd.categories.get("commitment"),
        Some(&Sum {
            units: 2_500_000_000,
            lines: 1
        })
    );
    assert_eq!(
        usd.categories.get("discount"),
        Some(&Sum { units: 0, lines: 1 })
    );
    assert_eq!(
        usd.categories.get("credit"),
        Some(&Sum {
            units: -1_700_000_000,
            lines: 1
        })
    );
    assert_eq!(
        eur.categories.get("fee"),
        Some(&Sum {
            units: 3_500_000_000,
            lines: 1
        })
    );
    assert_eq!(
        eur.categories.get("unclassified"),
        Some(&Sum {
            units: 10_000_000_000,
            lines: 1
        })
    );
    assert_eq!(
        eur.categories.get("tax"),
        Some(&Sum {
            units: -5_000_000_000,
            lines: 1
        })
    );
    for totals in [&usd, &eur] {
        for family in [&totals.accounts, &totals.regions] {
            let units: i128 = family.values().map(|sum| sum.units).sum();
            let lines: usize = family.values().map(|sum| sum.lines).sum();
            assert_eq!((units, lines), (totals.total.units, totals.total.lines));
        }
        let units: i128 = totals.categories.values().map(|sum| sum.units).sum();
        let lines: usize = totals.categories.values().map(|sum| sum.lines).sum();
        assert_eq!((units, lines), (totals.total.units, totals.total.lines));
    }
    Ok(())
}

#[test]
fn tax_credit_and_refund_lines_without_a_service_still_count() -> Result<(), Refusal> {
    let blank = |number: usize,
                 kind: &'static str,
                 amount: &str,
                 service: Option<&str>,
                 usage: Option<&str>| {
        let mut row = owned(
            number,
            &line("USD", Some(ACCOUNT_A), "us-east-1", kind, amount),
        );
        row.service = service.map(str::to_owned);
        row.usage = usage.map(str::to_owned);
        row
    };
    let rows = [
        blank(1, "Tax", "1", None, Some("")),
        blank(2, "Credit", "-2", Some(""), None),
        blank(3, "Refund", "-3", None, None),
    ];
    let views = rows.each_ref().map(OwnedRow::view);
    for view in &views {
        assert_eq!(view.service, Some("unknown"));
        assert_eq!(view.usage, Some("unknown"));
    }
    let ledger = reconcile(&[BillExport::new("p", &views)])?;
    let report = build_report("2026-01", 1, &ledger, &BTreeSet::new(), None)?;
    assert_eq!(report.lines, 3);
    assert_eq!(report.currencies.len(), 1);
    let usd = report.currencies.get("USD").cloned().unwrap_or_default();
    assert_eq!(
        usd.total,
        Sum {
            units: -40_000_000_000,
            lines: 3,
        }
    );
    assert_eq!(
        usd.categories,
        BTreeMap::from([
            (
                "tax",
                Sum {
                    units: 10_000_000_000,
                    lines: 1,
                },
            ),
            (
                "credit",
                Sum {
                    units: -20_000_000_000,
                    lines: 1,
                },
            ),
            (
                "refund",
                Sum {
                    units: -30_000_000_000,
                    lines: 1,
                },
            ),
        ])
    );
    for kind in ["Tax", "Credit", "Refund"] {
        let row = blank(4, kind, "1", Some("AmazonEC2"), None);
        let view = row.view();
        assert_eq!(view.service, Some("AmazonEC2"));
        assert_eq!(view.usage, Some("unknown"));
        let next_row = blank(4, kind, "1", None, Some("BoxUsage:m7i.large"));
        let next_view = next_row.view();
        assert_eq!(next_view.service, Some("unknown"));
        assert_eq!(next_view.usage, Some("BoxUsage:m7i.large"));
    }
    for (service, usage) in [
        (None, Some("")),
        (Some(""), Some("BoxUsage:m7i.large")),
        (Some("AmazonEC2"), None),
    ] {
        let row = blank(1, "Usage", "1", service, usage);
        let next_views = [row.view()];
        assert_eq!(
            reconcile(&[BillExport::new("p", &next_views)])
                .map(|_| ())
                .map_err(|r| r.reason),
            Err(Reason::InvalidLine)
        );
    }
    Ok(())
}

#[test]
fn library_rejections_are_invalid_line() {
    let mut bad_account = line("USD", Some("12345"), "us-east-1", "Usage", "1");
    bad_account.kind = "Usage";
    assert_eq!(
        run(&[vec![bad_account]], None)
            .map(|_| ())
            .map_err(|r| r.reason),
        Err(Reason::InvalidLine)
    );
    let too_precise = line(
        "USD",
        Some(ACCOUNT_A),
        "us-east-1",
        "Usage",
        "0.00000000001",
    );
    assert_eq!(
        run(&[vec![too_precise]], None)
            .map(|_| ())
            .map_err(|r| r.reason),
        Err(Reason::InvalidLine)
    );
    let mut no_cost = owned(1, &line("USD", Some(ACCOUNT_A), "us-east-1", "Usage", "1"));
    no_cost.amount = None;
    let views = [no_cost.view()];
    let exports = [BillExport::new("p", &views)];
    assert_eq!(
        reconcile(&exports).map(|_| ()).map_err(|r| r.reason),
        Err(Reason::InvalidLine)
    );
}

#[test]
fn identical_rows_in_two_parts_do_not_collide_with_global_row_numbers() -> Result<(), Refusal> {
    let same = line("USD", Some(ACCOUNT_A), "us-east-1", "Usage", "1");
    let report = run(&[vec![same.clone()], vec![same]], None)?;
    assert_eq!(
        report.currencies.get("USD").map(|c| c.total),
        Some(Sum {
            units: 20_000_000_000,
            lines: 2
        })
    );
    Ok(())
}

#[test]
fn the_candidate_join_uses_the_one_snapshot() -> Result<(), Refusal> {
    let mut stored_line = line("USD", Some(ACCOUNT_A), "us-east-1", "Usage", "1");
    stored_line.resource = Some("i-0123456789abcdef0");
    let mut missing_line = stored_line.clone();
    missing_line.resource = Some("i-0fedcba9876543210");
    let no_resource = line("USD", Some(ACCOUNT_A), "us-east-1", "Usage", "2");
    let mut no_account = stored_line.clone();
    no_account.account = None;
    let parts = vec![vec![stored_line, missing_line, no_resource, no_account]];
    let unrun = run(&parts, None)?;
    assert_eq!(unrun.candidate, None);
    let mut number = 0;
    let rows: Vec<OwnedRow> = parts[0]
        .iter()
        .map(|l| {
            number += 1;
            owned(number, l)
        })
        .collect();
    let views: Vec<_> = rows.iter().map(OwnedRow::view).collect();
    let exports = [BillExport::new("p", &views)];
    let ledger = reconcile(&exports)?;
    let keys = candidate_keys(&ledger.reconciliation);
    assert_eq!(keys.iter().filter(|key| key.is_none()).count(), 2);
    let distinct = distinct_keys(&keys);
    assert_eq!(distinct.len(), 2);
    let stored: BTreeSet<CandidateKey> = distinct
        .iter()
        .filter(|key| key.2.ends_with("ef0"))
        .cloned()
        .collect();
    let report = run(&parts, Some(&stored))?;
    assert_eq!(
        report.candidate,
        Some(CandidateCounts {
            matched: 1,
            unmatched: 3
        })
    );
    let none = run(&parts, Some(&BTreeSet::new()))?;
    assert_eq!(
        none.candidate,
        Some(CandidateCounts {
            matched: 0,
            unmatched: 4
        })
    );
    assert_eq!(none.currencies, report.currencies);
    assert_eq!(
        verdicts(&keys, &stored)
            .iter()
            .filter(|v| **v == Verdict::Matched)
            .count(),
        1
    );
    let short = [Verdict::Matched];
    assert_eq!(
        build_report("2026-01", 1, &ledger, &BTreeSet::new(), Some(&short))
            .map(|_| ())
            .map_err(|r| r.reason),
        Err(Reason::Overflow)
    );
    Ok(())
}

#[test]
fn money_text_is_exact_and_minimal() {
    assert_eq!(money_text(0), "0");
    assert_eq!(money_text(1), "0.0000000001");
    assert_eq!(money_text(-1), "-0.0000000001");
    assert_eq!(money_text(15_000_000_000), "1.5");
    assert_eq!(money_text(-20_000_000_000), "-2");
    assert_eq!(
        money_text(i128::MIN),
        "-17014118346046923173168730371.5884105728"
    );
    assert_eq!(
        money_text(i128::MAX),
        "17014118346046923173168730371.5884105727"
    );
}

#[test]
fn csv_fields_are_quoted_only_when_needed()
-> Result<(), inventory_assessment::report::csv::field::FieldError> {
    for (raw, expected) in [
        ("us-east-1", "us-east-1"),
        ("a,b", "\"a,b\""),
        ("say \"hi\"", "\"say \"\"hi\"\"\""),
        ("a\nb", "\"a\nb\""),
        ("a\rb", "\"a\rb\""),
        ("=1", "'=1"),
    ] {
        let mut text = String::new();
        inventory_assessment::report::csv::field::append_field(&mut text, raw)?;
        assert_eq!(text, expected);
    }
    Ok(())
}

#[test]
fn renderings_are_deterministic_and_agree() -> Result<(), Refusal> {
    let mut credit = line("USD", Some(ACCOUNT_B), "us-east-1", "Credit", "-0.17");
    credit.rounded = true;
    let parts = vec![vec![
        line("USD", Some(ACCOUNT_A), "us-east-1", "Usage", "2"),
        line("EUR", None, "", "Tax", "-0.5"),
        credit,
    ]];
    let report = run(&parts, Some(&BTreeSet::new()))?;
    let csv = render_csv(&report).map_err(|_| overflow())?;
    assert_eq!(
        csv,
        "section,currency,key,total,lines\n\
         period,,2026-01,,\n\
         currency,EUR,,-0.5,1\n\
         rounded_lines,EUR,,,0\n\
         account,EUR,unallocated,-0.5,1\n\
         region,EUR,unknown,-0.5,1\n\
         category,EUR,tax,-0.5,1\n\
         currency,USD,,1.83,2\n\
         rounded_lines,USD,,,1\n\
         account,USD,111111111111,2,1\n\
         account,USD,222222222222,-0.17,1\n\
         region,USD,us-east-1,1.83,2\n\
         category,USD,credit,-0.17,1\n\
         category,USD,usage,2,1\n\
         candidate_match,,matched,,0\n\
         candidate_match,,unmatched,,3\n"
    );
    let json: serde_json::Value = serde_json::from_str(&render_json(&report)).unwrap_or_default();
    assert_eq!(json["period"], "2026-01");
    assert_eq!(json["lines"], 3);
    assert_eq!(json["currencies"][0]["currency"], "EUR");
    assert_eq!(json["currencies"][1]["total"], "1.83");
    assert_eq!(json["currencies"][1]["rounded_lines"], 1);
    assert_eq!(
        json["currencies"][1]["accounts"][1]["account"],
        "222222222222"
    );
    assert_eq!(json["currencies"][1]["categories"][0]["category"], "credit");
    assert_eq!(json["candidate_match"]["unmatched"], 3);
    assert!(render_json(&report).ends_with("}\n"));
    let absent = run(&parts, None)?;
    assert!(
        render_csv(&absent)
            .map_err(|_| overflow())?
            .ends_with("candidate_match,,absent,,\n")
    );
    assert!(render_json(&absent).contains("\"candidate_match\": null"));
    Ok(())
}

#[test]
fn category_names_follow_the_library_order() {
    let all = [
        ChargeCategory::Unclassified,
        ChargeCategory::Usage,
        ChargeCategory::Credit,
        ChargeCategory::Refund,
        ChargeCategory::Tax,
        ChargeCategory::Fee,
        ChargeCategory::Discount,
        ChargeCategory::Commitment,
    ];
    let indices: Vec<usize> = all.into_iter().map(category_index).collect();
    assert_eq!(indices, (0..CATEGORY_COUNT).collect::<Vec<_>>());
    assert_eq!(
        CATEGORY_NAMES.iter().collect::<BTreeSet<_>>().len(),
        CATEGORY_COUNT
    );
    assert_eq!(
        crate::cost_command::fold::MAX_LINES,
        inventory_assessment::finance::bill::MAX_BILL_LINES
    );
}

const KINDS: [&str; 8] = [
    "Usage", "Credit", "Refund", "Tax", "Fee", "Discount", "RIFee", "Unknown",
];
const REGIONS: [&str; 4] = ["us-east-1", "", "global", "nowhere"];

fn arbitrary_line() -> impl Strategy<Value = Line> {
    (
        prop::sample::select(vec!["USD", "EUR"]),
        prop::sample::select(vec![Some(ACCOUNT_A), Some(ACCOUNT_B), None]),
        prop::sample::select(REGIONS.to_vec()),
        prop::sample::select(KINDS.to_vec()),
        -10_000_000i64..10_000_000,
        any::<bool>(),
        prop::sample::select(vec![
            None,
            Some("i-0aaaaaaaaaaaaaaaa"),
            Some("i-0bbbbbbbbbbbbbbbb"),
        ]),
    )
        .prop_map(
            |(currency, account, region, kind, cents, rounded, resource)| Line {
                currency,
                account,
                region,
                kind,
                reservation: false,
                amount: money_text(i128::from(cents) * 100_000_000),
                rounded,
                resource,
            },
        )
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    #[test]
    fn every_bucket_family_conserves_the_lines_and_order_does_not_matter(
        lines in prop::collection::vec(arbitrary_line(), 1..24),
        split in 0usize..24,
        seed in any::<u64>(),
        stored_mask in any::<u8>(),
    ) {
        let inner_split = split.min(lines.len());
        let parts = vec![lines[..inner_split].to_vec(), lines[inner_split..].to_vec()];
        let stored: BTreeSet<CandidateKey> = [("a", ACCOUNT_A, "i-0aaaaaaaaaaaaaaaa"), ("b", ACCOUNT_B, "i-0bbbbbbbbbbbbbbbb")]
            .into_iter()
            .enumerate()
            .filter(|(index, _)| stored_mask & (1 << index) != 0)
            .map(|(_, (_, account, id))| (account.to_owned(), "us-east-1".to_owned(), id.to_owned()))
            .collect();
        let report = run(&parts, Some(&stored)).map_err(|refusal| TestCaseError::fail(refusal.to_string()))?;
        for currency in ["USD", "EUR"] {
            let expected: i128 = lines.iter().filter(|l| l.currency == currency).map(|l| units(&l.amount)).sum();
            let count = lines.iter().filter(|l| l.currency == currency).count();
            let rounded = lines.iter().filter(|l| l.currency == currency && l.rounded).count();
            match report.currencies.get(currency) {
                None => prop_assert_eq!(count, 0),
                Some(totals) => {
                    prop_assert_eq!(totals.total, Sum { units: expected, lines: count });
                    prop_assert_eq!(totals.rounded_lines, rounded);
                    for family in [&totals.accounts, &totals.regions] {
                        prop_assert_eq!(family.values().map(|s| s.units).sum::<i128>(), expected);
                        prop_assert_eq!(family.values().map(|s| s.lines).sum::<usize>(), count);
                    }
                    prop_assert_eq!(totals.categories.values().map(|s| s.units).sum::<i128>(), expected);
                    prop_assert_eq!(totals.categories.values().map(|s| s.lines).sum::<usize>(), count);
                }
            }
        }
        let counts = report.candidate.unwrap_or_default();
        prop_assert_eq!(counts.matched + counts.unmatched, lines.len());
        let mut shuffled = lines.clone();
        let mut state = seed;
        for index in (1..shuffled.len()).rev() {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            shuffled.swap(index, usize::try_from(state >> 33).unwrap_or(0) % (index + 1));
        }
        let other = run(&[shuffled], Some(&stored)).map_err(|refusal| TestCaseError::fail(refusal.to_string()))?;
        prop_assert_eq!(&other.currencies, &report.currencies);
        prop_assert_eq!(other.candidate, report.candidate);
        prop_assert_eq!(render_csv(&other), render_csv(&report));
    }
}

#[test]
fn cost_report_is_the_pipeline_over_an_export() -> Result<(), Refusal> {
    let mut stored_line = line("USD", Some(ACCOUNT_A), "us-east-1", "Usage", "1");
    stored_line.resource = Some("i-0123456789abcdef0");
    stored_line.rounded = true;
    let mut other = stored_line.clone();
    other.resource = Some("i-0fedcba9876543210");
    other.rounded = false;
    let parts = vec![
        vec![stored_line],
        Vec::new(),
        vec![
            other,
            line("EUR", Some(ACCOUNT_B), "eu-west-1", "Usage", "2"),
        ],
    ];
    let mut number = 0;
    let export = crate::cost_command::Export {
        parts: parts
            .iter()
            .enumerate()
            .map(|(index, part)| crate::cost_command::Part {
                file_id: format!("data/part-{index}.parquet"),
                rows: part
                    .iter()
                    .map(|line| {
                        number += 1;
                        owned(number, line)
                    })
                    .collect(),
            })
            .collect(),
        claimed_rows: 3,
    };
    let keys = crate::cost_command::lookup_keys(&export)?;
    assert_eq!(keys.len(), 2);
    let stored: BTreeSet<CandidateKey> = keys.iter().take(1).cloned().collect();
    let report = crate::cost_command::cost_report(&export, "2026-01", Some(&stored))?;
    assert_eq!(report, run(&parts, Some(&stored))?);
    assert_eq!(report.parts, 3);
    assert_eq!(report.candidate.map(|counts| counts.matched), Some(1));
    let unjoined = crate::cost_command::cost_report(&export, "2026-01", None)?;
    assert_eq!(unjoined, run(&parts, None)?);
    assert_eq!(
        serde_json::from_str::<Value>(&render_json(&report)).ok(),
        Some(report_value(&report))
    );
    let wrong = crate::cost_command::Export {
        claimed_rows: 4,
        ..export
    };
    assert_eq!(
        crate::cost_command::lookup_keys(&wrong)
            .map(|_| ())
            .map_err(|refusal| refusal.reason),
        Err(Reason::RowCountMismatch)
    );
    Ok(())
}
