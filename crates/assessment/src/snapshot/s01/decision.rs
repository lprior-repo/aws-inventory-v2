#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(offset: u64, end: u64, minimum: u64, file_length: u64) -> bool[minimum <= offset && offset <= end && end <= file_length]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (minimum <= offset && offset <= end && end <= file_length),
))]
pub(crate) fn range_valid(offset: u64, end: u64, minimum: u64, file_length: u64) -> bool {
    minimum <= offset && offset <= end && end <= file_length
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (offset + length <= u64::MAX),
    result.is_some() ==> result.unwrap() == offset + length,
))]
pub(crate) fn range_end(offset: u64, length: u64) -> Option<u64> {
    offset.checked_add(length)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RangeError {
    Overflow,
    Overlap,
    OutOfBounds,
    NotAdjacent,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (
        offset as int + length as int <= u64::MAX as int
        && minimum <= offset
        && offset as int + length as int <= file_length as int
    ),
    result.is_ok() ==> result.unwrap() == offset as int + length as int,
))]
pub(crate) fn ordered_range(
    offset: u64,
    length: u64,
    minimum: u64,
    file_length: u64,
) -> Result<u64, RangeError> {
    let end = range_end(offset, length).ok_or(RangeError::Overflow)?;
    if offset < minimum {
        return Err(RangeError::Overlap);
    }
    if !range_valid(offset, end, minimum, file_length) {
        return Err(RangeError::OutOfBounds);
    }
    Ok(end)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (minimum <= offset && offset as int + length as int <= file@.len()),
    result.is_ok() ==> result.unwrap()@ == file@.subrange(offset as int, offset as int + length as int),
))]
pub(crate) fn select_section(
    file: &[u8],
    offset: u64,
    length: u64,
    minimum: u64,
) -> Result<&[u8], RangeError> {
    let file_length = u64::try_from(file.len()).map_err(|_| RangeError::OutOfBounds)?;
    let end = ordered_range(offset, length, minimum, file_length)?;
    let start = usize::try_from(offset).map_err(|_| RangeError::OutOfBounds)?;
    let limit = usize::try_from(end).map_err(|_| RangeError::OutOfBounds)?;
    file.get(start..limit).ok_or(RangeError::OutOfBounds)
}

#[cfg(inventory_verus)]
verus! {
pub closed spec fn adjacent_ranges_valid(
    first_offset: u64,
    first_length: u64,
    second_offset: u64,
    second_length: u64,
    minimum: u64,
    file_length: u64,
) -> bool {
    first_offset as int + first_length as int <= u64::MAX as int
        && minimum <= first_offset
        && first_offset as int + first_length as int <= file_length as int
        && first_offset as int + first_length as int == second_offset as int
        && second_offset as int + second_length as int <= u64::MAX as int
        && second_offset as int + second_length as int <= file_length as int
}

pub(crate) proof fn adjacent_ranges_valid_lower_minimum(
    first_offset: u64,
    first_length: u64,
    second_offset: u64,
    second_length: u64,
    minimum: u64,
    file_length: u64,
)
    requires adjacent_ranges_valid(
        first_offset,
        first_length,
        second_offset,
        second_length,
        minimum,
        file_length,
    ),
    ensures adjacent_ranges_valid(
        first_offset,
        first_length,
        second_offset,
        second_length,
        0,
        file_length,
    ),
{
    reveal(adjacent_ranges_valid);
}

pub(crate) fn ordered_range_positive_witness() -> (result: u64)
    ensures result == 3,
{
    match ordered_range(1, 2, 1, 7) {
        Ok(end) => end,
        Err(_) => 0,
    }
}

pub(crate) fn adjacent_ranges_positive_witness() -> (result: bool)
    ensures result,
{
    match adjacent_ranges(1, 2, 3, 4, 1, 7) {
        Ok((first_end, second_end)) => first_end == 3 && second_end == 7,
        Err(_) => false,
    }
}

pub(crate) fn join_verified_positive_witness() -> (result: bool)
    ensures result,
{
    match join_verified((1, 2, 10u8), (3, 4, 20u8), 1, 7) {
        Ok((first, second)) => first == 10 && second == 20,
        Err(_) => false,
    }
}
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == adjacent_ranges_valid(
        first_offset,
        first_length,
        second_offset,
        second_length,
        minimum,
        file_length,
    ),
    result.is_ok() ==> result.unwrap().0 as int
        == first_offset as int + first_length as int,
    result.is_ok() ==> result.unwrap().1 as int
        == second_offset as int + second_length as int,
))]
pub(crate) fn adjacent_ranges(
    first_offset: u64,
    first_length: u64,
    second_offset: u64,
    second_length: u64,
    minimum: u64,
    file_length: u64,
) -> Result<(u64, u64), RangeError> {
    let first_end = range_end(first_offset, first_length).ok_or(RangeError::Overflow)?;
    if first_offset < minimum {
        return Err(RangeError::Overlap);
    }
    if first_end > file_length {
        return Err(RangeError::OutOfBounds);
    }
    if first_end < second_offset {
        return Err(RangeError::NotAdjacent);
    }
    if first_end > second_offset {
        return Err(RangeError::Overlap);
    }
    let second_end = range_end(second_offset, second_length).ok_or(RangeError::Overflow)?;
    if second_end > file_length {
        return Err(RangeError::OutOfBounds);
    }
    Ok((first_end, second_end))
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == adjacent_ranges_valid(
        first.0, first.1, second.0, second.1, minimum, file_length,
    ),
    result.is_ok() ==> result.unwrap() == (first.2, second.2),
))]
pub(crate) fn join_verified<T>(
    first: (u64, u64, T),
    second: (u64, u64, T),
    minimum: u64,
    file_length: u64,
) -> Result<(T, T), RangeError> {
    adjacent_ranges(first.0, first.1, second.0, second.1, minimum, file_length)?;
    Ok((first.2, second.2))
}
