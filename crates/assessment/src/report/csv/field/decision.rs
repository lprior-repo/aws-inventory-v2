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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next.is_some() == (left as int + right as int <= limit as int),
    next.is_some() ==> next.unwrap() as int == left as int + right as int,
))]
pub(in crate::report::csv) fn checked_sum(left: usize, right: usize, limit: usize) -> Option<usize> {
    let sum = left.checked_add(right)?;
    if sum <= limit {
        Some(sum)
    } else {
        None
    }
}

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
    let with_quotes = checked_sum(value_bytes, quotes, usize::MAX)?;
    let with_quote_overhead = checked_sum(with_quotes, quote_overhead, usize::MAX)?;
    checked_sum(with_quote_overhead, formula_prefix, usize::MAX)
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
