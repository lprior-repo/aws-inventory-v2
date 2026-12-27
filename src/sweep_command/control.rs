use anyhow::Result;
use inventory_sweep::SweepControl;

pub(crate) async fn run<T>(work: impl AsyncFnOnce(SweepControl) -> Result<T>) -> Result<T> {
    let control = SweepControl::default();
    let cancel = control.cancel.clone();
    crate::signal_watcher::supervise(&cancel, work(control)).await
}
