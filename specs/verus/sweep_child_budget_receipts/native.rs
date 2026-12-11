#[derive(Debug, PartialEq, Eq)]
enum SweepError {
    Operation(&'static str),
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

    fn receipt(budget: &mut PageContextBudget, bytes: usize) -> Result<u8, String> {
        match budget.charge(bytes) {
            Ok(()) => Ok(1),
            Err(AGGREGATE) => Ok(0),
            Err(SweepError::Operation(other)) => Err(other.to_owned()),
        }
    }

    pub(super) fn run() -> Result<(), String> {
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
            return Err("exact-cap constructor must succeed".into());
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
                println!("{a},{b},{after_first},{first},{},{second}", budget.used);
            }
        }
        Ok(())
    }
}

fn main() -> Result<(), String> {
    actual::run()
}
