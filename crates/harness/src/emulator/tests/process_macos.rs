use super::{ChildOwner, TestResult};
use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};
use std::time::{Duration, Instant};

pub(super) type Identity = Pid;
const FLAGS: WaitIdOptions = WaitIdOptions::EXITED
    .union(WaitIdOptions::NOHANG)
    .union(WaitIdOptions::NOWAIT);

pub(super) fn capture(owner: &ChildOwner) -> Result<Identity, Box<dyn std::error::Error>> {
    owner.exited()?;
    Ok(owner.pid())
}

pub(super) fn assert_reaped(identity: Identity) -> TestResult {
    assert!(matches!(
        waitid(WaitId::Pid(identity), FLAGS),
        Err(rustix::io::Errno::CHILD)
    ));
    Ok(())
}

pub(super) fn await_zombie(identity: Identity) -> TestResult {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        if waitid(WaitId::Pid(identity), FLAGS)?.is_some() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Err("child did not exit within the process observation bound".into())
}
