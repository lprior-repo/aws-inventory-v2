use super::{Bounds, Budget, Duration, SqlError, SqlResult, SqlValue};

pub(super) struct TransactionPlan<'a> {
    pub(super) watchdog: Duration,
    pub(super) statement_timeout: String,
    pub(super) schema: &'a str,
}

impl<'a> TransactionPlan<'a> {
    pub(super) const BEGIN: &'static str = "BEGIN TRANSACTION READ ONLY";

    pub(super) fn new(bounds: &Bounds, server_millis: u64, schema: &'a str) -> Self {
        Self {
            watchdog: Duration::from_millis(bounds.millis.saturating_add(1_000)),
            statement_timeout: format!("{server_millis}ms"),
            schema,
        }
    }
}

pub(super) struct Accumulator {
    output: SqlResult,
    budget: Budget,
    fetch_limit: usize,
}

impl Accumulator {
    pub(super) fn new<'a>(
        bounds: &Bounds,
        names: impl ExactSizeIterator<Item = &'a str> + Clone,
    ) -> Result<Self, SqlError> {
        let mut budget = Budget::new(*bounds).map_err(SqlError::from)?;
        budget.charge_columns(names.clone()).map_err(SqlError::from)?;
        let mut columns = Vec::new();
        columns
            .try_reserve_exact(names.len())
            .map_err(|_| SqlError::Allocation)?;
        columns.extend(names.map(str::to_owned));
        let mut rows = Vec::new();
        rows.try_reserve_exact(bounds.rows)
            .map_err(|_| SqlError::Allocation)?;
        Ok(Self {
            output: SqlResult { columns, rows },
            budget,
            fetch_limit: bounds.rows.saturating_add(1),
        })
    }

    pub(super) const fn fetch_limit(&self) -> usize {
        self.fetch_limit
    }

    pub(super) fn push(
        mut self,
        width: usize,
        mut decode: impl FnMut(usize, &mut Budget) -> Result<SqlValue, SqlError>,
    ) -> Result<Self, SqlError> {
        self.budget.charge_row(width).map_err(SqlError::from)?;
        let mut values = Vec::new();
        values
            .try_reserve_exact(width)
            .map_err(|_| SqlError::Allocation)?;
        for index in 0..width {
            values.push(decode(index, &mut self.budget)?);
        }
        self.output.rows.push(values);
        Ok(self)
    }

    pub(super) fn finish(self) -> SqlResult {
        self.output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn disabled_server_timeout_keeps_read_only_and_client_watchdog() {
        let plan = TransactionPlan::new(&Bounds::default(), 0, "inventory");
        assert_eq!(TransactionPlan::BEGIN, "BEGIN TRANSACTION READ ONLY");
        assert_eq!(plan.statement_timeout, "0ms");
        assert_eq!(plan.watchdog, Duration::from_secs(6));
        assert_eq!(plan.schema, "inventory");
    }

    #[test]
    fn header_rejects_excess_columns_before_decoding() {
        let bounds = Bounds {
            columns: 1,
            ..Bounds::default()
        };
        assert!(matches!(
            Accumulator::new(&bounds, ["a", "b"].into_iter()),
            Err(SqlError::Bounds(crate::sql::bounds::BoundsError::ResultTooLarge { bound: "columns" }))
        ));
    }

    #[test]
    fn exact_limits_preserve_duplicate_headers_and_cell_order() {
        let bounds = Bounds {
            rows: 1,
            cells: 2,
            bytes: 4,
            ..Bounds::default()
        };
        let result = Accumulator::new(&bounds, ["é", "é"].into_iter())
            .and_then(|a| a.push(2, |i, _| Ok(SqlValue::Bool(i == 0))))
            .map(Accumulator::finish);
        assert!(
            matches!(result, Ok(output) if output.columns == ["é", "é"] && output.rows == [[SqlValue::Bool(true), SqlValue::Bool(false)]])
        );
    }

    proptest! {
        #[test]
        fn timeout_units_are_independent(millis in 1u64..=5000, server in 0u64..=5000) {
            let plan = TransactionPlan::new(&Bounds { millis, ..Bounds::default() }, server, "s");
            prop_assert_eq!(plan.watchdog, Duration::from_millis(millis).saturating_add(Duration::from_secs(1)));
            prop_assert_eq!(plan.statement_timeout, format!("{server}ms"));
        }

        #[test]
        fn first_exceeded_limit_rejects_the_entire_result(rows in 1usize..10, cells in 1usize..20, bytes in 1usize..24, count in 0usize..12) {
            let bounds = Bounds { rows, cells, bytes, ..Bounds::default() };
            let mut result = Accumulator::new(&bounds, ["é", "x"].into_iter());
            if let Ok(ref a) = result {
                prop_assert_eq!(a.fetch_limit(), rows.saturating_add(1));
            }
            let mut expected = (bytes < 3).then_some("bytes");
            for n in 1..=count {
                let used = n.saturating_mul(2);
                expected = expected.or_else(|| {
                    if n > rows {
                        Some("rows")
                    } else if used > cells {
                        Some("cells")
                    } else if used.saturating_add(3) > bytes {
                        Some("bytes")
                    } else {
                        None
                    }
                });
                result = result.and_then(|a| a.push(2, |_, budget| {
                    budget.charge_bytes(1)?;
                    Ok(SqlValue::Bool(true))
                }));
            }
            let actual = match result {
                Ok(a) => { prop_assert_eq!(a.finish().rows.len(), count); None },
                Err(SqlError::Bounds(crate::sql::bounds::BoundsError::ResultTooLarge { bound })) => Some(bound),
                Err(error) => return Err(TestCaseError::fail(error.to_string())),
            };
            prop_assert_eq!(actual, expected);
        }
    }
}
