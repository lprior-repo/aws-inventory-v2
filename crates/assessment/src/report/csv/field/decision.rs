#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
verus! {
    pub open spec fn field_input_is_bounded_spec(input_bytes: usize, maximum: usize) -> bool {
        input_bytes as int <= maximum as int
    }

    pub open spec fn checked_encoded_length_spec(
        value_bytes: usize,
        quotes: usize,
        quote_overhead: usize,
        formula_prefix: usize,
    ) -> Option<usize> {
        let total = value_bytes as int + quotes as int
            + quote_overhead as int + formula_prefix as int;
        if total <= usize::MAX as int {
            Some(total as usize)
        } else {
            None
        }
    }
}


#[cfg_attr(
    flux,
    flux::sig(fn(input_bytes: usize, maximum: usize) -> bool[input_bytes <= maximum])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == field_input_is_bounded_spec(input_bytes, maximum),
))]
pub(crate) fn field_input_is_bounded(input_bytes: usize, maximum: usize) -> bool {
    input_bytes <= maximum
}

#[cfg_attr(
    flux,
    flux::sig(fn(input_bytes: usize, maximum: usize) -> Option<usize{v: v == input_bytes && input_bytes <= maximum}>)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (input_bytes as int <= maximum as int),
    result.is_some() ==> result.unwrap() == input_bytes,
))]
pub(crate) fn checked_input_field_length(input_bytes: usize, maximum: usize) -> Option<usize> {
    if field_input_is_bounded(input_bytes, maximum) {
        Some(input_bytes)
    } else {
        None
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(value_bytes: usize, quotes: usize, quote_overhead: usize, formula_prefix: usize)
        -> Option<usize{v: v == value_bytes + quotes + quote_overhead + formula_prefix}>)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_encoded_length_spec(value_bytes, quotes, quote_overhead, formula_prefix),
))]
pub(crate) fn checked_encoded_length(
    value_bytes: usize,
    quotes: usize,
    quote_overhead: usize,
    formula_prefix: usize,
) -> Option<usize> {
    if quotes > usize::MAX.saturating_sub(value_bytes) {
        return None;
    }
    let with_quotes = value_bytes.saturating_add(quotes);
    if quote_overhead > usize::MAX.saturating_sub(with_quotes) {
        return None;
    }
    let with_quote_overhead = with_quotes.saturating_add(quote_overhead);
    if formula_prefix > usize::MAX.saturating_sub(with_quote_overhead) {
        return None;
    }
    Some(with_quote_overhead.saturating_add(formula_prefix))
}

#[cfg(inventory_verus)]
verus! {
    proof fn input_bound_decides_every_length(input_bytes: usize, maximum: usize)
        ensures field_input_is_bounded_spec(input_bytes, maximum) == (input_bytes as int <= maximum as int),
    {
    }


    proof fn field_encoded_length_rejects_unrepresentable_sum(
        value_bytes: usize,
        quotes: usize,
        quote_overhead: usize,
        formula_prefix: usize,
    )
        ensures
            checked_encoded_length_spec(value_bytes, quotes, quote_overhead, formula_prefix).is_none()
                == (value_bytes as int + quotes as int + quote_overhead as int + formula_prefix as int
                    > usize::MAX as int),
    {
    }


    proof fn field_encoded_length_preserves_representable_sum(
        value_bytes: usize,
        quotes: usize,
        quote_overhead: usize,
        formula_prefix: usize,
    )
        ensures
            checked_encoded_length_spec(value_bytes, quotes, quote_overhead, formula_prefix).is_some()
                == (value_bytes as int + quotes as int + quote_overhead as int + formula_prefix as int
                    <= usize::MAX as int),
    {
    }
}
