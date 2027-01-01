use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub(super) fn may_claim(
    exhausted: &AtomicBool,
    mut cancelled: impl FnMut() -> bool,
    sample_expired: impl FnOnce() -> bool,
) -> bool {
    if exhausted.load(Relaxed) || cancelled() {
        return false;
    }
    if sample_expired() {
        exhausted.store(true, Relaxed);
        return false;
    }

    !cancelled()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, thread, time::Duration};

    #[test]
    fn predeadline_sample_cannot_clear_later_expiration() {
        let exhausted = AtomicBool::new(false);
        let timeout = Duration::from_secs(5);
        let (sampled, sample_ready) = mpsc::sync_channel(1);
        let (resume, resume_ready) = mpsc::sync_channel(1);
        thread::scope(|threads| {
            let exhausted_ref = &exhausted;
            let early = threads.spawn(move || {
                may_claim(
                    exhausted_ref,
                    || false,
                    || {
                        let expired = false;
                        assert!(sampled.send(()).is_ok());
                        assert!(resume_ready.recv_timeout(timeout).is_ok());
                        expired
                    },
                )
            });
            assert!(sample_ready.recv_timeout(timeout).is_ok());
            assert!(!may_claim(exhausted_ref, || false, || true));
            assert!(exhausted_ref.load(Relaxed));
            assert!(resume.send(()).is_ok());

            assert!(matches!(early.join(), Ok(true)));
            assert!(exhausted_ref.load(Relaxed));
            assert!(!may_claim(exhausted_ref, || false, || false));
        });
    }

    #[test]
    fn cancellation_does_not_sample_or_latch_expiration() {
        let exhausted = AtomicBool::new(false);
        let sampled = AtomicBool::new(false);
        assert!(!may_claim(
            &exhausted,
            || true,
            || sampled.swap(true, Relaxed),
        ));
        assert!(!sampled.load(Relaxed));
        assert!(!exhausted.load(Relaxed));
        assert!(may_claim(&exhausted, || false, || false));
    }
}
