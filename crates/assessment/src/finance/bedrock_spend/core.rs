#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ModelClass<'a> {
    #[cfg_attr(flux, flux::variant((&str) -> ModelClass[3]))]
    Known(&'a str),
    #[cfg_attr(flux, flux::variant(ModelClass[1]))]
    Unknown,
    #[cfg_attr(flux, flux::variant(ModelClass[2]))]
    InvalidModelId,
    #[cfg_attr(flux, flux::variant(ModelClass[0]))]
    Excluded,
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn select_model_spec<'a>(
        product_model: Option<&'a str>,
        resource_model: Option<&'a str>,
    ) -> Option<&'a str> {
        match (product_model, resource_model) {
            (Some(product), Some(resource)) if product@ != resource@ => None,
            (Some(product), _) => Some(product),
            (None, resource) => resource,
        }
    }

    pub(super) open spec fn classify_model_spec<'a>(
        observed_model: Option<&'a str>,
        model_valid: bool,
        inference_scope: bool,
    ) -> ModelClass<'a> {
        if !inference_scope {
            ModelClass::Excluded
        } else {
            match observed_model {
                None => ModelClass::Unknown,
                Some(_) if !model_valid => ModelClass::InvalidModelId,
                Some(model) => ModelClass::Known(model),
            }
        }
    }

    pub(super) open spec fn checked_add_spec(
        total_usage: i128,
        total_spend: i128,
        usage: i128,
        spend: i128,
    ) -> Option<(i128, i128)> {
        if i128::MIN as int <= total_usage as int + usage as int <= i128::MAX as int
            && i128::MIN as int <= total_spend as int + spend as int <= i128::MAX as int
        {
            Some((
                (total_usage as int + usage as int) as i128,
                (total_spend as int + spend as int) as i128,
            ))
        } else {
            None
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (left@ == right@),
))]
fn model_ids_match(left: &str, right: &str) -> bool {
    left == right
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(select_model_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == select_model_spec(product_model, resource_model),
))]
pub(super) fn select_model<'a>(
    product_model: Option<&'a str>,
    resource_model: Option<&'a str>,
) -> Option<&'a str> {
    match (product_model, resource_model) {
        (Some(product), Some(resource)) if model_ids_match(product, resource) => Some(product),
        (Some(_), Some(_)) => None,
        (Some(product), None) => Some(product),
        (None, resource) => resource,
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_model_spec))]
#[cfg_attr(flux, flux::sig(fn(observed_model: Option<&str>[@has_model], model_valid: bool, inference_scope: bool) -> ModelClass[if !inference_scope { 0 } else if !has_model { 1 } else if !model_valid { 2 } else { 3 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_model_spec(observed_model, model_valid, inference_scope),
))]
pub(super) fn classify_model<'a>(
    observed_model: Option<&'a str>,
    model_valid: bool,
    inference_scope: bool,
) -> ModelClass<'a> {
    if !inference_scope {
        ModelClass::Excluded
    } else {
        match observed_model {
            None => ModelClass::Unknown,
            Some(_) if !model_valid => ModelClass::InvalidModelId,
            Some(model) => ModelClass::Known(model),
        }
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(checked_add_spec))]
#[cfg_attr(flux, flux::sig(fn(total_usage: i128, total_spend: i128, usage: i128, spend: i128) -> Option<(i128[total_usage + usage], i128[total_spend + spend])>[i128::MIN <= total_usage + usage && total_usage + usage <= i128::MAX && i128::MIN <= total_spend + spend && total_spend + spend <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_add_spec(total_usage, total_spend, usage, spend),
))]
pub(super) fn checked_add(
    total_usage: i128,
    total_spend: i128,
    usage: i128,
    spend: i128,
) -> Option<(i128, i128)> {
    match (
        total_usage.checked_add(usage),
        total_spend.checked_add(spend),
    ) {
        (Some(usage), Some(spend)) => Some((usage, spend)),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpendFoldLine {
    pub model_known: bool,
    pub row_number: usize,
    pub usage_units: i128,
    pub spend_units: i128,
    pub currency: [u8; 3],
    pub is_credit: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpendFoldTotal {
    pub model_known: bool,
    pub usage_units: i128,
    pub spend_units: i128,
    pub currency: [u8; 3],
    pub source_count: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SpendFoldError {
    EmptyGroup,
    InvalidGroup,
    CurrencyMismatch { row_number: usize },
    Overflow { row_number: usize },
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn outcome_complete_spec(lines: Seq<SpendFoldLine>) -> bool {
        forall |index: int| 0 <= index < lines.len() ==> #[trigger] lines[index].model_known
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == outcome_complete_spec(lines@),
))]
pub(super) fn outcome_complete(lines: &[SpendFoldLine]) -> bool {
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= lines.len(),
            forall |line_index: int| 0 <= line_index < index as int
                ==> #[trigger] lines@[line_index].model_known,
        decreases lines.len() - index,
    ))]
    while index < lines.len() {
        let Some(line) = lines.get(index) else {
            return false;
        };
        if !line.model_known {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn fold_usage_prefix(p: Seq<SpendFoldLine>) -> int
        decreases p.len(),
    {
        if p.len() == 0 {
            0
        } else {
            fold_usage_prefix(p.drop_last()) + p[p.len() - 1].usage_units as int
        }
    }

    pub(super) closed spec fn fold_usage_sum(
        lines: Seq<SpendFoldLine>,
        end: int,
    ) -> int
        recommends 0 <= end <= lines.len(),
    {
        fold_usage_prefix(lines.subrange(0, end))
    }

    pub(super) closed spec fn fold_spend_prefix(p: Seq<SpendFoldLine>) -> int
        decreases p.len(),
    {
        if p.len() == 0 {
            0
        } else {
            fold_spend_prefix(p.drop_last()) + p[p.len() - 1].spend_units as int
        }
    }

    pub(super) closed spec fn fold_spend_sum(
        lines: Seq<SpendFoldLine>,
        end: int,
    ) -> int
        recommends 0 <= end <= lines.len(),
    {
        fold_spend_prefix(lines.subrange(0, end))
    }

    pub(super) closed spec fn fold_models_agree(lines: Seq<SpendFoldLine>) -> bool {
        lines.len() > 0
            && forall |index: int| 0 <= index < lines.len()
                ==> #[trigger] lines[index].model_known == lines[0].model_known
    }

    pub(super) closed spec fn fold_credit_usage_zero(lines: Seq<SpendFoldLine>) -> bool {
        forall |index: int| 0 <= index < lines.len()
            ==> !#[trigger] lines[index].is_credit || lines[index].usage_units == 0
    }

    pub(super) closed spec fn fold_currencies_differ(
        left: [u8; 3],
        right: [u8; 3],
    ) -> bool {
        left[0] != right[0] || left[1] != right[1] || left[2] != right[2]
    }

    pub(super) closed spec fn fold_currencies_agree(
        left: [u8; 3],
        right: [u8; 3],
    ) -> bool {
        left[0] == right[0] && left[1] == right[1] && left[2] == right[2]
    }

    pub(super) closed spec fn fold_currency_error(
        lines: Seq<SpendFoldLine>,
        row_number: usize,
    ) -> bool {
        exists |index: int|
            1 <= index < lines.len()
                && #[trigger] lines[index].row_number == row_number
                && fold_currencies_differ(lines[index].currency, lines[0].currency)
    }

    pub(super) closed spec fn fold_currency_error_first(
        lines: Seq<SpendFoldLine>,
        row_number: usize,
    ) -> bool {
        exists |index: int|
            1 <= index < lines.len()
                && #[trigger] lines[index].row_number == row_number
                && fold_currencies_differ(lines[index].currency, lines[0].currency)
                && forall |prior: int| 1 <= prior < index
                    ==> fold_currencies_agree(lines[prior].currency, lines[0].currency)
                        && !fold_sum_out_of_range(fold_usage_sum(lines, prior))
                        && !fold_sum_out_of_range(fold_spend_sum(lines, prior))
    }

    pub(super) closed spec fn fold_sum_out_of_range(value: int) -> bool {
        !((i128::MIN as int) <= value <= (i128::MAX as int))
    }

    pub(super) closed spec fn fold_overflow_error(
        lines: Seq<SpendFoldLine>,
        row_number: usize,
    ) -> bool {
        exists |index: int|
            1 <= index < lines.len()
                && #[trigger] lines[index].row_number == row_number
                && (fold_sum_out_of_range(
                        fold_usage_sum(lines, index) + lines[index].usage_units as int,
                    )
                    || fold_sum_out_of_range(
                        fold_spend_sum(lines, index) + lines[index].spend_units as int,
                    ))
    }

    pub(super) closed spec fn fold_overflow_error_first(
        lines: Seq<SpendFoldLine>,
        row_number: usize,
    ) -> bool {
        exists |index: int|
            1 <= index < lines.len()
                && #[trigger] lines[index].row_number == row_number
                && fold_currencies_agree(lines[index].currency, lines[0].currency)
                && (fold_sum_out_of_range(
                        fold_usage_sum(lines, index) + lines[index].usage_units as int,
                    )
                    || fold_sum_out_of_range(
                        fold_spend_sum(lines, index) + lines[index].spend_units as int,
                    ))
                && forall |prior: int| 1 <= prior < index
                    ==> fold_currencies_agree(lines[prior].currency, lines[0].currency)
                        && !fold_sum_out_of_range(fold_usage_sum(lines, prior))
                        && !fold_sum_out_of_range(fold_spend_sum(lines, prior))
    }

    pub(super) closed spec fn fold_total_reconciles(
        lines: Seq<SpendFoldLine>,
        total: SpendFoldTotal,
    ) -> bool {
        lines.len() > 0
            && total.model_known == lines[0].model_known
            && fold_currencies_agree(total.currency, lines[0].currency)
            && total.source_count == lines.len()
            && total.usage_units as int == fold_usage_sum(lines, lines.len() as int)
            && total.spend_units as int == fold_spend_sum(lines, lines.len() as int)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    lines.len() > 0,
    fold_models_agree(lines@),
    fold_credit_usage_zero(lines@),
    ensures match result {
            Ok(total) => fold_total_reconciles(lines@, total),
            Err(SpendFoldError::EmptyGroup) => lines@.len() == 0,
            Err(SpendFoldError::InvalidGroup) => false,
            Err(SpendFoldError::CurrencyMismatch { row_number }) =>
                fold_currency_error_first(lines@, row_number),
            Err(SpendFoldError::Overflow { row_number }) =>
                fold_overflow_error_first(lines@, row_number),
        },
    result.is_ok() ==> forall |index: int| 1 <= index < lines@.len()
        ==> fold_currencies_agree(lines@[index].currency, lines@[0].currency),
))]
pub(super) fn fold_spend_group(lines: &[SpendFoldLine]) -> Result<SpendFoldTotal, SpendFoldError> {
    let Some(first) = lines.first().copied() else {
        return Err(SpendFoldError::EmptyGroup);
    };
    let mut total = SpendFoldTotal {
        model_known: first.model_known,
        usage_units: first.usage_units,
        spend_units: first.spend_units,
        currency: first.currency,
        source_count: 1,
    };
    let mut index = 1usize;
    #[cfg(inventory_verus)]
    proof! {
        reveal_with_fuel(fold_usage_prefix, 4);
        reveal_with_fuel(fold_spend_prefix, 4);
        reveal(fold_currencies_agree);
        assert(fold_currencies_agree(first.currency, lines@[0].currency));
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            1 <= index <= lines.len(),
            total.model_known == lines@[0].model_known,
            fold_currencies_agree(first.currency, lines@[0].currency),
            fold_currencies_agree(total.currency, lines@[0].currency),
            forall |candidate: int| 1 <= candidate < index
                ==> fold_currencies_agree(lines@[candidate].currency, lines@[0].currency),
            forall |candidate: int| 1 <= candidate < index
                ==> !fold_sum_out_of_range(fold_usage_sum(lines@, candidate))
                    && !fold_sum_out_of_range(fold_spend_sum(lines@, candidate)),
            total.source_count == index,
            total.usage_units as int == fold_usage_sum(lines@, index as int),
            total.spend_units as int == fold_spend_sum(lines@, index as int),
        decreases lines.len() - index,
    ))]
    while index < lines.len() {
        let Some(line) = lines.get(index).copied() else {
            return Err(SpendFoldError::InvalidGroup);
        };
        if line.currency != first.currency {
            #[cfg(inventory_verus)]
            proof! {
                let line_view = lines@[index as int];
                reveal(fold_currency_error);
                reveal(fold_currencies_differ);
                reveal(fold_currencies_agree);
                assert(line_view.currency[0] != first.currency[0]
                    || line_view.currency[1] != first.currency[1]
                    || line_view.currency[2] != first.currency[2]);
                assert(fold_currencies_agree(first.currency, lines@[0].currency));
                assert(fold_currencies_differ(line_view.currency, first.currency));
                assert(fold_currencies_differ(line_view.currency, lines@[0].currency));
                assert(1 <= index && index < lines@.len());
                assert(lines@[index as int] =~= line_view);
                assert(fold_currencies_differ(
                    lines@[index as int].currency,
                    lines@[0].currency,
                ));
                assert(fold_currency_error_first(lines@, line.row_number)) by {
                    reveal(fold_currency_error_first);
                    reveal(fold_sum_out_of_range);
                    let candidate = index as int;
                    assert(1 <= candidate < lines@.len());
                    assert(lines@[candidate].row_number == line.row_number);
                    assert(fold_currencies_differ(
                        lines@[candidate].currency,
                        lines@[0].currency,
                    ));
                    assert forall |prior: int| 1 <= prior < candidate implies
                        fold_currencies_agree(lines@[prior].currency, lines@[0].currency)
                            && !fold_sum_out_of_range(fold_usage_sum(lines@, prior))
                            && !fold_sum_out_of_range(fold_spend_sum(lines@, prior)) by {
                        assert(fold_currencies_agree(lines@[prior].currency, lines@[0].currency));
                        assert(!fold_sum_out_of_range(fold_usage_sum(lines@, prior)));
                        assert(!fold_sum_out_of_range(fold_spend_sum(lines@, prior)));
                    }
                }
            }
            return Err(SpendFoldError::CurrencyMismatch {
                row_number: line.row_number,
            });
        }
        let Some((usage_units, spend_units)) = checked_add(
            total.usage_units,
            total.spend_units,
            line.usage_units,
            line.spend_units,
        ) else {
            #[cfg(inventory_verus)]
            proof! {
                reveal(fold_overflow_error);
                reveal(checked_add_spec);
                reveal(fold_sum_out_of_range);
                assert(checked_add_spec(
                    total.usage_units,
                    total.spend_units,
                    line.usage_units,
                    line.spend_units,
                ) == None);
                reveal(fold_usage_sum);
                reveal(fold_spend_sum);
                reveal_with_fuel(fold_usage_prefix, 4);
                reveal_with_fuel(fold_spend_prefix, 4);
                let line_view = lines@[index as int];
                let prefix = lines@.subrange(0, (index + 1) as int);
                let previous = lines@.subrange(0, index as int);
                assert(prefix.drop_last() =~= previous);
                assert(prefix =~= previous.push(line_view));
                assert(fold_usage_prefix(prefix)
                    == fold_usage_prefix(previous) + line_view.usage_units as int);
                assert(fold_spend_prefix(prefix)
                    == fold_spend_prefix(previous) + line_view.spend_units as int);
                assert(fold_usage_sum(lines@, index as int) == total.usage_units as int);
                assert(fold_spend_sum(lines@, index as int) == total.spend_units as int);
                assert(fold_usage_sum(lines@, (index + 1) as int)
                    == fold_usage_sum(lines@, index as int) + line_view.usage_units as int);
                assert(fold_spend_sum(lines@, (index + 1) as int)
                    == fold_spend_sum(lines@, index as int) + line_view.spend_units as int);
                assert(fold_sum_out_of_range(
                    fold_usage_sum(lines@, (index + 1) as int),
                ) || fold_sum_out_of_range(
                    fold_spend_sum(lines@, (index + 1) as int),
                ));
                assert(fold_overflow_error_first(lines@, line.row_number)) by {
                    reveal(fold_overflow_error_first);
                    reveal(fold_sum_out_of_range);
                    let candidate = index as int;
                    assert(1 <= candidate < lines@.len());
                    assert(lines@[candidate].row_number == line.row_number);
                    assert(fold_currencies_agree(lines@[candidate].currency, lines@[0].currency));
                    assert(fold_sum_out_of_range(
                        fold_usage_sum(lines@, candidate)
                            + lines@[candidate].usage_units as int,
                    ) || fold_sum_out_of_range(
                        fold_spend_sum(lines@, candidate)
                            + lines@[candidate].spend_units as int,
                    ));
                    assert forall |prior: int| 1 <= prior < candidate implies
                        fold_currencies_agree(lines@[prior].currency, lines@[0].currency)
                            && !fold_sum_out_of_range(fold_usage_sum(lines@, prior))
                            && !fold_sum_out_of_range(fold_spend_sum(lines@, prior)) by {
                        assert(fold_currencies_agree(lines@[prior].currency, lines@[0].currency));
                        assert(!fold_sum_out_of_range(fold_usage_sum(lines@, prior)));
                        assert(!fold_sum_out_of_range(fold_spend_sum(lines@, prior)));
                    }
                }
            }
            return Err(SpendFoldError::Overflow {
                row_number: line.row_number,
            });
        };
        total.usage_units = usage_units;
        total.spend_units = spend_units;
        let next_index = index.checked_add(1).ok_or(SpendFoldError::Overflow {
            row_number: line.row_number,
        })?;
        total.source_count = next_index;
        index = next_index;
        #[cfg(inventory_verus)]
        proof! {
            reveal(checked_add_spec);
            reveal(fold_sum_out_of_range);
            reveal_with_fuel(fold_usage_prefix, 4);
            reveal_with_fuel(fold_spend_prefix, 4);
            let line_view = lines@[(index - 1) as int];
            assert(usage_units == total.usage_units);
            assert(spend_units == total.spend_units);
            assert(total.usage_units as int
                == fold_usage_sum(lines@, (index - 1) as int) + line_view.usage_units as int);
            assert(total.spend_units as int
                == fold_spend_sum(lines@, (index - 1) as int) + line_view.spend_units as int);
            let prefix = lines@.subrange(0, index as int);
            let prev_prefix = lines@.subrange(0, (index - 1) as int);
            assert(prefix.drop_last() =~= prev_prefix);
            assert(prefix =~= prev_prefix.push(line_view));
            assert(fold_usage_prefix(prefix) == fold_usage_prefix(prev_prefix) + line_view.usage_units as int);
            assert(fold_spend_prefix(prefix) == fold_spend_prefix(prev_prefix) + line_view.spend_units as int);
            assert(!fold_sum_out_of_range(fold_usage_sum(lines@, index as int))) by {
                reveal(fold_sum_out_of_range);
                assert(i128::MIN as int <= total.usage_units as int
                    && total.usage_units as int <= i128::MAX as int);
                assert(fold_usage_sum(lines@, index as int) == total.usage_units as int);
            }
            assert(!fold_sum_out_of_range(fold_spend_sum(lines@, index as int))) by {
                reveal(fold_sum_out_of_range);
                assert(i128::MIN as int <= total.spend_units as int
                    && total.spend_units as int <= i128::MAX as int);
                assert(fold_spend_sum(lines@, index as int) == total.spend_units as int);
            }
        }
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(fold_total_reconciles);
        reveal(fold_currencies_agree);
        let first_view = lines@[0];
        assert(total.currency[0] == first_view.currency[0]
            && total.currency[1] == first_view.currency[1]
            && total.currency[2] == first_view.currency[2]);
    }
    Ok(total)
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn credit_zero_lines() -> Seq<SpendFoldLine> {
        seq![
            SpendFoldLine {
                model_known: true,
                row_number: 3,
                usage_units: 0,
                spend_units: 100,
                currency: [85u8, 83u8, 68u8],
                is_credit: false,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 7,
                usage_units: 0,
                spend_units: -25i128,
                currency: [85u8, 83u8, 68u8],
                is_credit: true,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 9,
                usage_units: 0,
                spend_units: 0,
                currency: [85u8, 83u8, 68u8],
                is_credit: true,
            },
        ]
    }

    pub(super) closed spec fn mixed_currency_lines() -> Seq<SpendFoldLine> {
        seq![
            SpendFoldLine {
                model_known: true,
                row_number: 3,
                usage_units: 10,
                spend_units: 100,
                currency: [85u8, 83u8, 68u8],
                is_credit: false,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 7,
                usage_units: 5,
                spend_units: 200,
                currency: [69u8, 85u8, 82u8],
                is_credit: false,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 9,
                usage_units: 1,
                spend_units: 1,
                currency: [69u8, 85u8, 82u8],
                is_credit: false,
            },
        ]
    }

    pub(super) closed spec fn overflow_lines() -> Seq<SpendFoldLine> {
        seq![
            SpendFoldLine {
                model_known: true,
                row_number: 8,
                usage_units: i128::MAX,
                spend_units: 0,
                currency: [85u8, 83u8, 68u8],
                is_credit: false,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 9,
                usage_units: 1,
                spend_units: 0,
                currency: [85u8, 83u8, 68u8],
                is_credit: false,
            },
        ]
    }

    closed spec fn known_signed_lines() -> Seq<SpendFoldLine> {
        seq![
            SpendFoldLine {
                model_known: true,
                row_number: 3,
                usage_units: 40,
                spend_units: 100,
                currency: [85u8, 83u8, 68u8],
                is_credit: false,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 7,
                usage_units: 0,
                spend_units: -25i128,
                currency: [85u8, 83u8, 68u8],
                is_credit: true,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 9,
                usage_units: 0,
                spend_units: 0,
                currency: [85u8, 83u8, 68u8],
                is_credit: true,
            },
        ]
    }

    #[verus_verify]
    fn proof_known_signed_sources_reconcile() -> (result: Result<SpendFoldTotal, SpendFoldError>)
        ensures
            result.is_ok(),
            result.is_ok() ==> fold_total_reconciles(known_signed_lines(), result->Ok_0),
            result.is_ok() ==> result->Ok_0.model_known,
            result.is_ok() ==> result->Ok_0.source_count == 3,
            result.is_ok() ==> result->Ok_0.usage_units == 40,
            result.is_ok() ==> result->Ok_0.spend_units == 75,
    {
        let lines = [
            SpendFoldLine {
                model_known: true,
                row_number: 3,
                usage_units: 40,
                spend_units: 100,
                currency: [85u8, 83u8, 68u8],
                is_credit: false,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 7,
                usage_units: 0,
                spend_units: -25i128,
                currency: [85u8, 83u8, 68u8],
                is_credit: true,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 9,
                usage_units: 0,
                spend_units: 0,
                currency: [85u8, 83u8, 68u8],
                is_credit: true,
            },
        ];
        let result = fold_spend_group(&lines);
        proof! {
            reveal(known_signed_lines);
            assert(lines@ == known_signed_lines());
            reveal(fold_models_agree);
            reveal(fold_credit_usage_zero);
            assert(fold_models_agree(lines@));
            assert(fold_credit_usage_zero(lines@));
            reveal(fold_total_reconciles);
            reveal_with_fuel(fold_usage_prefix, 4);
            reveal_with_fuel(fold_spend_prefix, 4);
            assert(result.is_ok());
        }
        result
    }

    #[verus_verify]
    pub(super) fn proof_credit_zero_group_folds_to_zero_usage_and_net_spend()
        -> (result: Result<SpendFoldTotal, SpendFoldError>)
        ensures
            result.is_ok(),
            result.is_ok() ==> fold_total_reconciles(credit_zero_lines(), result->Ok_0),
            result.is_ok() ==> result->Ok_0.model_known,
            result.is_ok() ==> result->Ok_0.source_count == 3,
            result.is_ok() ==> result->Ok_0.usage_units == 0,
            result.is_ok() ==> result->Ok_0.spend_units == 75,
    {
        let lines = [
            SpendFoldLine {
                model_known: true,
                row_number: 3,
                usage_units: 0,
                spend_units: 100,
                currency: [85u8, 83u8, 68u8],
                is_credit: false,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 7,
                usage_units: 0,
                spend_units: -25i128,
                currency: [85u8, 83u8, 68u8],
                is_credit: true,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 9,
                usage_units: 0,
                spend_units: 0,
                currency: [85u8, 83u8, 68u8],
                is_credit: true,
            },
        ];
        let result = fold_spend_group(&lines);
        proof! {
            reveal(credit_zero_lines);
            assert(lines@ == credit_zero_lines());
            reveal(fold_models_agree);
            reveal(fold_credit_usage_zero);
            assert(fold_models_agree(lines@));
            assert(fold_credit_usage_zero(lines@));
            reveal(fold_total_reconciles);
            reveal_with_fuel(fold_usage_prefix, 4);
            reveal_with_fuel(fold_spend_prefix, 4);
            assert(result.is_ok());
        }
        result
    }

    #[verus_verify]
    pub(super) fn proof_currency_mismatch_between_group_members_is_reported()
        -> (result: Result<SpendFoldTotal, SpendFoldError>)
    {
        let lines = [
            SpendFoldLine {
                model_known: true,
                row_number: 3,
                usage_units: 10,
                spend_units: 100,
                currency: [85u8, 83u8, 68u8],
                is_credit: false,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 7,
                usage_units: 5,
                spend_units: 200,
                currency: [69u8, 85u8, 82u8],
                is_credit: false,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 9,
                usage_units: 1,
                spend_units: 1,
                currency: [69u8, 85u8, 82u8],
                is_credit: false,
            },
        ];
        let result = fold_spend_group(&lines);
        proof! {
            reveal(mixed_currency_lines);
            assert(lines@ == mixed_currency_lines());
            reveal(fold_models_agree);
            reveal(fold_credit_usage_zero);
            assert(fold_models_agree(lines@));
            assert(fold_credit_usage_zero(lines@));
            assert(fold_currency_error_first(lines@, 7)) by {
                reveal(fold_currency_error_first);
                reveal(fold_currencies_differ);
                reveal(fold_currencies_agree);
                reveal(fold_sum_out_of_range);
                let index = 1int;
                assert(lines@[index].row_number == 7);
                assert(fold_currencies_differ(lines@[index].currency, lines@[0].currency));
                assert(forall |prior: int| 1 <= prior < index
                    ==> fold_currencies_agree(lines@[prior].currency, lines@[0].currency)
                        && !fold_sum_out_of_range(fold_usage_sum(lines@, prior))
                        && !fold_sum_out_of_range(fold_spend_sum(lines@, prior)));
            }
        }
        result
    }

    #[verus_verify]
    pub(super) fn proof_overflow_in_group_accumulation_is_reported_at_its_row()
        -> (result: Result<SpendFoldTotal, SpendFoldError>)
    {
        let lines = [
            SpendFoldLine {
                model_known: true,
                row_number: 8,
                usage_units: i128::MAX,
                spend_units: 0,
                currency: [85u8, 83u8, 68u8],
                is_credit: false,
            },
            SpendFoldLine {
                model_known: true,
                row_number: 9,
                usage_units: 1,
                spend_units: 0,
                currency: [85u8, 83u8, 68u8],
                is_credit: false,
            },
        ];
        let result = fold_spend_group(&lines);
        proof! {
            reveal(overflow_lines);
            assert(lines@ == overflow_lines());
            reveal(fold_models_agree);
            reveal(fold_credit_usage_zero);
            assert(fold_models_agree(lines@));
            assert(fold_credit_usage_zero(lines@));
            assert(fold_overflow_error_first(lines@, 9)) by {
                reveal(fold_overflow_error_first);
                reveal(fold_currencies_agree);
                reveal(fold_sum_out_of_range);
                reveal(fold_usage_sum);
                reveal_with_fuel(fold_usage_prefix, 3);
                let index = 1int;
                assert(lines@[index].row_number == 9);
                assert(fold_currencies_agree(lines@[index].currency, lines@[0].currency));
                assert(fold_usage_sum(lines@, index) == i128::MAX as int);
                assert(fold_sum_out_of_range(
                    fold_usage_sum(lines@, index) + lines@[index].usage_units as int,
                ));
                assert(forall |prior: int| 1 <= prior < index
                    ==> fold_currencies_agree(lines@[prior].currency, lines@[0].currency)
                        && !fold_sum_out_of_range(fold_usage_sum(lines@, prior))
                        && !fold_sum_out_of_range(fold_spend_sum(lines@, prior)));
            }
        }
        result
    }
}
