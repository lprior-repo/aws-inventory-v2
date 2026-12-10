#[derive(Debug)]
enum SweepError {
    Operation(&'static str),
}
struct PageContextBudget {
    used: usize,
}
impl PageContextBudget {
    include!("charge.rs");
}

fn receipt(budget: &mut PageContextBudget, bytes: usize) -> Result<u8, String> {
    match budget.charge(bytes) {
        Ok(()) => Ok(1),
        Err(SweepError::Operation("page discovery contexts exceed the aggregate byte bound")) => Ok(0),
        Err(SweepError::Operation(other)) => Err(other.to_owned()),
    }
}

include!("cap.rs");

fn main() -> Result<(), String> {
    let table = [0, 1, MAX_PAGE_CONTEXT_BYTES - 1, MAX_PAGE_CONTEXT_BYTES,
                 MAX_PAGE_CONTEXT_BYTES + 1, usize::MAX];
    for (a, first_bytes) in table.into_iter().enumerate() {
        for (b, second_bytes) in table.into_iter().enumerate() {
            let mut budget = PageContextBudget { used: 0 };
            let first = receipt(&mut budget, first_bytes)?;
            let after_first = budget.used;
            let second = receipt(&mut budget, second_bytes)?;
            println!("{a},{b},{after_first},{first},{},{second}", budget.used);
        }
    }
    Ok(())
}
