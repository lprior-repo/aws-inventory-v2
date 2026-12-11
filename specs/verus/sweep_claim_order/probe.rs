extern crate self as inventory_engine;
pub mod inventory {
    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct WorkLease(pub u8);
}
mod execution {
    use crate::inventory::WorkLease;
    use std::{cell::{Cell, RefCell},collections::BTreeMap,sync::{Arc,Mutex,MutexGuard,PoisonError,atomic::{AtomicU64,AtomicUsize,Ordering}},time::Duration};
    use tokio::sync::{Notify,OwnedSemaphorePermit,Semaphore};
    #[derive(Debug)]
    pub(super) enum SweepError { Operation(&'static str) }
    #[derive(Default)]
    #[cfg_attr(test, derive(Debug, PartialEq, Eq))]
    pub(super) struct SweepSummary {
        resource_writes:u64,
        #[cfg(test)]
        rows:u64,
        #[cfg(test)]
        scopes:u64,
    }
    include!("extract.rs");
    mod scheduler;
    enum Page { Initial(u8), Rejected(Admitted) }

    fn code(items: &[WorkLease]) -> u8 {
        items.iter().fold(0, |n, x| n*10+x.0)
    }

    pub async fn run(payload: &[WorkLease]) -> Result<(), Box<dyn std::error::Error>> {
        let claiming = &Notify::new();
        let recorded = &Notify::new();
        let slots = &Arc::new(Semaphore::new(2));
        let owned = &Owned::default();
        let claims = &Cell::new(0_u8);
        let completed = &Cell::new(0_u8);
        let rejected_started = &RefCell::new(Vec::new());
        let returned_free = &Cell::new(0usize);

        let result = tokio::time::timeout(Duration::from_secs(2), scheduler::run(3, || true, |limit| {
            let call=claims.get();
            claims.set(call+1);
            async move {
                match call {
                    0 => {assert_eq!(limit,3); Ok(vec![Page::Initial(0),Page::Initial(1),Page::Initial(2)])}
                    1 => {
                        assert_eq!(limit,2);
                        let permit=Arc::clone(slots).acquire_many_owned(2).await.map_err(|_|SweepError::Operation("reserve adapter"))?;
                        let reservation=Reservation{permit:Some(permit),count:2};
                        claiming.notify_one();
                        recorded.notified().await;
                        let admitted=stage_claim(owned,reservation,payload.to_vec())?;
                        returned_free.set(slots.available_permits());
                        Ok(admitted.into_iter().map(Page::Rejected).collect())
                    }
                    _ => Err(SweepError::Operation("unexpected extra claim")),
                }
            }
        }, |page| async move {
            match page {
              Page::Initial(2) => {claiming.notified().await;Err(SweepError::Operation("first page error"))}
              Page::Initial(_) => Ok(SweepSummary::default()),
              Page::Rejected(page) => {
                  rejected_started.borrow_mut().push(page.lease.0);
                  assert!(page.permit.is_some());
                  assert!(page.id<2);
                  Ok(SweepSummary::default())
              }
            }
        }, |_| {
            completed.set(completed.get()+1);
            if completed.get()==3 {recorded.notify_one();}
        })).await?;
        assert!(matches!(result,Err(SweepError::Operation("first page error"))));
        assert_eq!(claims.get(),2);
        assert_eq!(slots.available_permits(),2);
        let after = owned.take();
        let empty = owned.take().is_empty();
        println!("{},{},{},{},{},{}",code(payload),code(&after),returned_free.get(),slots.available_permits(),rejected_started.borrow().len(),u8::from(empty));
        Ok(())
    }
}
#[tokio::main(flavor="current_thread")]
async fn main() -> Result<(),Box<dyn std::error::Error>> {
    for case in [&[1][..],&[2],&[1,1],&[1,2],&[2,1],&[2,2]] {
        let values=case.iter().copied().map(inventory::WorkLease).collect::<Vec<_>>();
        execution::run(&values).await?;
    }
    Ok(())
}
