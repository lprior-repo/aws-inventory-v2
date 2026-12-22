use super::{BalanceError, BalancingLog, BalancingPrice, FindingInput, RecordResult, record};

pub const MAX_BATCH_INPUTS: usize = 4096;

pub fn record_batch<'resource, 'price, 'index>(
    log: &mut BalancingLog,
    inputs: &[FindingInput<'resource>],
    prices: &[&'price BalancingPrice<'resource, 'index>],
) -> Result<Vec<RecordResult>, BalanceError> {
    if inputs.len() != prices.len() {
        return Err(BalanceError::BatchLengthMismatch);
    }
    if inputs.len() > MAX_BATCH_INPUTS {
        return Err(BalanceError::BatchTooLarge);
    }
    let mut staged = log.clone();
    let mut results = Vec::new();
    results
        .try_reserve_exact(inputs.len())
        .map_err(|_| BalanceError::BatchAllocation)?;
    for (input, price) in inputs.iter().zip(prices) {
        results.push(record(&mut staged, *input, price)?);
    }
    *log = staged;
    Ok(results)
}
