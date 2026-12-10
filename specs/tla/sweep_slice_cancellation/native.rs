mod drain {
    #[path = "../exact.rs"]
    mod slice_latch;
    #[test]
    fn cancellation_after_clear_sample_does_not_revoke_permission() {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        let exhausted = AtomicBool::new(false);
        let cancelled = AtomicBool::new(false);
        assert!(slice_latch::may_claim(
            &exhausted,
            || cancelled.load(Relaxed),
            || {
                cancelled.store(true, Relaxed);
                false
            }
        ));
        assert!(!slice_latch::may_claim(
            &exhausted,
            || cancelled.load(Relaxed),
            || panic!("cancelled before sampling")
        ));
        assert!(!exhausted.load(Relaxed));
    }

    #[test]
    fn latched_path_skips_both_callbacks() {
        let exhausted = std::sync::atomic::AtomicBool::new(true);
        assert!(!slice_latch::may_claim(
            &exhausted,
            || panic!("already latched"),
            || panic!("already latched")
        ));
    }
}
