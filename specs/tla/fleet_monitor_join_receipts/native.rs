use std::io::Write;
use tokio::task::JoinSet;
#[derive(Clone, Copy, Debug)]
enum Error {
    Deadline,
    Draining,
    Task,
}
type Result<T> = std::result::Result<T, Error>;

include!("production.rs");

async fn enqueue(
    tasks: &mut JoinSet<Result<()>>,
    event: u8,
) -> std::result::Result<(), &'static str> {
    let handle = tasks.spawn(async move {
        match event {
            0 => Ok(()),
            1 => Err(Error::Deadline),
            2 => Err(Error::Draining),
            _ => std::future::pending().await,
        }
    });
    if event == 3 {
        handle.abort();
    }
    for _ in 0..100_000 {
        if handle.is_finished() {
            return Ok(());
        }
        tokio::task::yield_now().await;
    }
    Err("task failed to settle in fixture bound")
}

async fn record(input: &[u8]) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut tasks = JoinSet::new();
    for &event in input {
        enqueue(&mut tasks, event).await?;
    }
    let code = match join_all(&mut tasks).await {
        Ok(()) => 0,
        Err(Error::Deadline) => 1,
        Err(Error::Draining) => 2,
        Err(Error::Task) => 3,
    };
    fn at(input: &[u8], index: usize) -> u8 {
        input.get(index).copied().unwrap_or_default()
    }
    writeln!(
        std::io::stdout().lock(),
        "<<{}, {}, {}, {}, {}, {}>>",
        input.len(),
        at(input, 0),
        at(input, 1),
        at(input, 2),
        code,
        input.len() - tasks.len()
    )?;
    Ok(())
}

async fn records() -> std::result::Result<(), Box<dyn std::error::Error>> {
    record(&[]).await?;
    for a in 0..=3 {
        record(&[a]).await?;
        for b in 0..=3 {
            record(&[a, b]).await?;
            for c in 0..=3 {
                record(&[a, b, c]).await?;
            }
        }
    }
    Ok(())
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Builder::new_current_thread().build()?;
    rt.block_on(records())
}
