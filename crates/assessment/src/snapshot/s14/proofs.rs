use super::decision::{AdmissionError, PageUsage, ReserveResult, release, reserve};
use super::PageAdmission;

#[kani::proof]
#[kani::unwind(8)]
fn two_reservations_respect_shared_caps_and_reject_adverse_inputs() {
    let max_pages: u8 = kani::any();
    let max_bytes: u8 = kani::any();
    let first: u8 = kani::any();
    let second: u8 = kani::any();
    kani::assume(max_pages >= 1 && max_pages <= 3);
    kani::assume(max_bytes >= 1 && max_bytes <= 8);
    kani::assume(first <= max_bytes);

    let first_result = reserve(
        PageUsage { pages: 0, bytes: 0 },
        usize::from(max_pages),
        usize::from(max_bytes),
        usize::from(first),
    );
    let ReserveResult::Reserved(after_first) = first_result else {
        assert!(false);
        return;
    };
    assert_eq!(after_first.pages, 1);
    assert!(after_first.pages <= usize::from(max_pages));
    assert!(after_first.bytes <= usize::from(max_bytes));

    let second_result = reserve(
        after_first,
        usize::from(max_pages),
        usize::from(max_bytes),
        usize::from(second),
    );
    if second > max_bytes {
        assert_eq!(
            second_result,
            ReserveResult::Oversized {
                requested: usize::from(second),
                limit: usize::from(max_bytes)
            }
        );
        kani::cover!(second > max_bytes, "oversized page rejected before staging");
    } else if max_pages == 1 {
        assert_eq!(second_result, ReserveResult::PagesFull { limit: 1 });
        kani::cover!(
            second <= max_bytes && max_pages == 1,
            "adjacent page limit enforced"
        );
    } else if u16::from(first) + u16::from(second) > u16::from(max_bytes) {
        assert_eq!(
            second_result,
            ReserveResult::BytesFull {
                limit: usize::from(max_bytes)
            }
        );
        kani::cover!(
            u16::from(first) + u16::from(second) > u16::from(max_bytes),
            "adjacent byte limit enforced"
        );
    } else {
        let ReserveResult::Reserved(after_second) = second_result else {
            assert!(false);
            return;
        };
        assert_eq!(after_second.pages, 2);
        assert_eq!(after_second.bytes, usize::from(first) + usize::from(second));
        assert!(after_second.pages <= usize::from(max_pages));
        assert!(after_second.bytes <= usize::from(max_bytes));
        kani::cover!(
            u16::from(first) + u16::from(second) == u16::from(max_bytes),
            "two reservations at exact byte limit"
        );
        assert_eq!(
            release(after_second, usize::from(second)),
            Some(after_first)
        );
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn cancellation_reclaims_final_permit_once_and_rejects_invalid_values() {
    let bytes: u8 = kani::any();
    let amount: u8 = kani::any();
    kani::assume(bytes > 0);
    let initial = PageUsage { pages: 0, bytes: 0 };
    let reserved = reserve(initial, 1, usize::from(bytes), usize::from(amount));
    if amount > bytes {
        assert_eq!(
            reserved,
            ReserveResult::Oversized {
                requested: usize::from(amount),
                limit: usize::from(bytes)
            }
        );
        kani::cover!(
            u16::from(amount) == u16::from(bytes) + 1,
            "adjacent oversized request rejected"
        );
        kani::cover!(amount > bytes, "oversized request rejected");
        return;
    }

    let ReserveResult::Reserved(active) = reserved else {
        assert!(false);
        return;
    };
    assert_eq!(active.pages, 1);
    assert_eq!(active.bytes, usize::from(amount));
    assert_eq!(release(active, usize::from(amount) + 1), None);
    let reclaimed = release(active, usize::from(amount));
    assert_eq!(reclaimed, Some(initial));
    assert_eq!(release(initial, usize::from(amount)), None);

    let Some(reclaimed) = reclaimed else {
        assert!(false);
        return;
    };
    let replay = reserve(reclaimed, 1, usize::from(bytes), usize::from(amount));
    let ReserveResult::Reserved(after_reacquire) = replay else {
        assert!(false);
        return;
    };
    assert_eq!(after_reacquire.pages, 1);
    assert_eq!(after_reacquire.bytes, usize::from(amount));
    assert_eq!(release(after_reacquire, usize::from(amount)), Some(initial));
    kani::cover!(amount == 0, "zero-byte reservation released and reacquired");
    kani::cover!(amount == bytes, "exact-limit reservation reclaimed");
    kani::cover!(amount < bytes, "interior reservation reclaimed");
}

#[kani::proof]
#[kani::unwind(8)]
fn dropping_real_final_permit_reclaims_capacity_for_exact_reacquisition() {
    let bytes: u8 = kani::any();
    kani::assume(bytes > 0 && bytes <= 4);
    kani::cover!(bytes == 1, "minimum bounded capacity");
    kani::cover!(bytes == 4, "maximum bounded capacity");

    let admission = PageAdmission::new(1, usize::from(bytes)).unwrap();
    let permit = admission.try_reserve(usize::from(bytes)).unwrap();
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: usize::from(bytes)
        }
    );

    drop(permit);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });

    let reacquired = admission.try_reserve(usize::from(bytes)).unwrap();
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: usize::from(bytes)
        }
    );
    drop(reacquired);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[kani::proof]
#[kani::unwind(8)]
fn real_permit_api_rejects_oversized_after_full_capacity() {
    let bytes: u8 = kani::any();
    kani::assume(bytes > 0 && bytes <= 4);
    kani::cover!(bytes == 1, "minimum bounded page size");
    kani::cover!(bytes == 4, "maximum bounded page size");

    let page_bytes = usize::from(bytes);
    let max_bytes = page_bytes * 2;
    let admission = PageAdmission::new(2, max_bytes).unwrap();
    let first = admission.try_reserve(page_bytes).unwrap();
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: page_bytes
        }
    );

    let second = admission.try_reserve(page_bytes).unwrap();
    let full = PageUsage {
        pages: 2,
        bytes: max_bytes,
    };
    assert_eq!(admission.usage(), full);
    kani::cover!(
        admission.usage().pages == 2 && admission.usage().bytes == max_bytes,
        "two real permits occupy the shared capacity"
    );
    assert!(matches!(
        admission.try_reserve(page_bytes),
        Err(AdmissionError::PageCapacity { limit: 2 })
    ));
    assert_eq!(admission.usage(), full);

    let oversized = max_bytes + 1;
    assert_eq!(
        admission.checked_page_bytes(oversized),
        Err(AdmissionError::OversizedPage {
            requested: oversized,
            limit: max_bytes,
        })
    );
    assert_eq!(admission.usage(), full);
    match admission.try_reserve(oversized) {
        Err(error) => assert_eq!(
            error,
            AdmissionError::OversizedPage {
                requested: oversized,
                limit: max_bytes,
            }
        ),
        Ok(permit) => {
            drop(permit);
            assert!(false);
        }
    }
    let after_oversized = admission.usage();
    assert_eq!(after_oversized, full);
    kani::cover!(
        oversized > max_bytes
            && after_oversized.pages == 2
            && after_oversized.bytes == max_bytes,
        "oversized reservation rejected without changing full usage"
    );

    drop(first);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: page_bytes,
        }
    );
    let reacquired = admission.try_reserve(page_bytes).unwrap();
    assert_eq!(admission.usage(), full);
    drop((second, reacquired));
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[kani::proof]
#[kani::unwind(8)]
fn invalid_accounting_never_returns_an_over_limit_reservation() {
    let pages: u8 = kani::any();
    let bytes: u8 = kani::any();
    let max_pages: u8 = kani::any();
    let max_bytes: u8 = kani::any();
    let requested: u8 = kani::any();
    let result = reserve(
        PageUsage {
            pages: usize::from(pages),
            bytes: usize::from(bytes),
        },
        usize::from(max_pages),
        usize::from(max_bytes),
        usize::from(requested),
    );
    if let ReserveResult::Reserved(next) = result {
        assert!(pages < max_pages);
        assert!(bytes <= max_bytes);
        assert!(u16::from(bytes) + u16::from(requested) <= u16::from(max_bytes));
        assert_eq!(next.pages, usize::from(pages) + 1);
        assert_eq!(next.bytes, usize::from(bytes) + usize::from(requested));
    }
    kani::cover!(
        matches!(result, ReserveResult::Oversized { .. }),
        "oversized request rejected"
    );
    kani::cover!(
        matches!(result, ReserveResult::PagesFull { .. }),
        "page exhaustion rejected"
    );
    kani::cover!(
        matches!(result, ReserveResult::BytesFull { .. }),
        "byte exhaustion rejected"
    );
}
