use std::io::Write as _;

struct HarnessError(&'static str);

impl std::fmt::Debug for HarnessError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.0, formatter)
    }
}

impl std::fmt::Display for HarnessError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for HarnessError {}

#[derive(Debug, PartialEq, Eq)]
enum SweepError {
    Operation(&'static str),
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

struct DiscoveryContext(Result<usize, ()>);

impl DiscoveryContext {
    fn encoded_len(&self) -> Result<usize, ()> {
        self.0
    }
}

mod actual {
    include!("context_budget.rs");

    const AGGREGATE: SweepError =
        SweepError::Operation("page discovery contexts exceed the aggregate byte bound");

    fn receipt(budget: &mut PageContextBudget, bytes: usize) -> Result<u8, HarnessError> {
        match budget.charge(bytes) {
            Ok(()) => Ok(1),
            Err(AGGREGATE) => Ok(0),
            Err(SweepError::Operation(other)) => Err(HarnessError(other)),
        }
    }

    pub(super) fn run() -> Result<(), HarnessError> {
        assert!(matches!(
            PageContextBudget::new(&DiscoveryContext(Err(())), usize::MAX),
            Err(SweepError::Operation("discovery ancestry exceeds bounds"))
        ));
        assert!(matches!(
            PageContextBudget::new(&DiscoveryContext(Ok(2)), usize::MAX),
            Err(AGGREGATE)
        ));
        assert!(matches!(
            PageContextBudget::new(&DiscoveryContext(Ok(MAX_PAGE_CONTEXT_BYTES + 1)), 1),
            Err(AGGREGATE)
        ));
        let Ok(mut test) = PageContextBudget::new(&DiscoveryContext(Ok(MAX_PAGE_CONTEXT_BYTES)), 1)
        else {
            return Err(HarnessError("exact-cap constructor must succeed"));
        };
        assert_eq!(test.used, 0);
        test.skip_request();
        assert_eq!(receipt(&mut test, usize::MAX)?, 0);
        assert_eq!((test.used, test.skipped_requests()), (0, 1));

        let table = [
            0,
            1,
            MAX_PAGE_CONTEXT_BYTES - 1,
            MAX_PAGE_CONTEXT_BYTES,
            MAX_PAGE_CONTEXT_BYTES + 1,
            usize::MAX,
        ];
        for (a, first_bytes) in table.into_iter().enumerate() {
            for (b, second_bytes) in table.into_iter().enumerate() {
                let mut budget = PageContextBudget {
                    used: 0,
                    skipped_requests: 0,
                };
                let first = receipt(&mut budget, first_bytes)?;
                let after_first = budget.used;
                let second = receipt(&mut budget, second_bytes)?;
                emit(format_args!(
                    "{a},{b},{after_first},{first},{},{second}",
                    budget.used
                ));
            }
        }
        Ok(())
    }
}

fn main() -> Result<(), HarnessError> {
    actual::run()
}
