//! Pure, checked sizing for bounded page reservations.

use tokio::sync::Semaphore;

pub(in crate::execution) const DEFAULT_WORKING_FACTOR: u64 = 4;
const PAGE_OVERHEAD_BYTES: u64 = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::execution) struct CapacityInputs {
    /// The fleet-core host/cgroup minimum after its 3/4 headroom policy.
    pub(in crate::execution) available_memory_bytes: u64,
    pub(in crate::execution) cpu_parallelism: usize,
    /// Physical connection capacity. HTTP/2 request concurrency is independent.
    pub(in crate::execution) connection_capacity: usize,
    pub(in crate::execution) response_limit_bytes: u64,
    pub(in crate::execution) response_working_factor: u64,
    pub(in crate::execution) writer_budget_bytes: u64,
    pub(in crate::execution) explicit_headroom_bytes: u64,
    /// Existing fleet budget is a hard upper bound on the derived page slots.
    pub(in crate::execution) configured_slots: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::execution) enum CapacityError {
    ZeroResponseLimit,
    ZeroWorkingFactor,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::execution) struct CapacityPlan {
    pub(in crate::execution) available_memory_bytes: u64,
    pub(in crate::execution) page_reservation_bytes: u64,
    pub(in crate::execution) page_slots: usize,
    pub(in crate::execution) primary_slots: usize,
    pub(in crate::execution) successor_slots: usize,
    pub(in crate::execution) logical_request_slots: usize,
    pub(in crate::execution) physical_socket_slots: usize,
}

impl CapacityPlan {
    pub(in crate::execution) fn partition(capacity: usize, cpu_parallelism: usize) -> Self {
        // Keep at least half the budget available for admitting independent
        // work. At capacity two this still preserves one successor slot for
        // overlapping a continuation with its current page.
        let successor_slots = cpu_parallelism.min(capacity / 2);
        Self {
            available_memory_bytes: 0,
            page_reservation_bytes: 0,
            page_slots: capacity,
            primary_slots: capacity.saturating_sub(successor_slots),
            successor_slots,
            logical_request_slots: capacity,
            physical_socket_slots: capacity,
        }
    }
}

pub(in crate::execution) fn plan_capacity(
    input: CapacityInputs,
) -> Result<CapacityPlan, CapacityError> {
    if input.response_limit_bytes == 0 {
        return Err(CapacityError::ZeroResponseLimit);
    }
    if input.response_working_factor == 0 {
        return Err(CapacityError::ZeroWorkingFactor);
    }
    let page_reservation_bytes = input
        .response_limit_bytes
        .checked_mul(input.response_working_factor)
        .and_then(|bytes| bytes.checked_add(PAGE_OVERHEAD_BYTES))
        .ok_or(CapacityError::ArithmeticOverflow)?;
    let reserved_bytes = input
        .writer_budget_bytes
        .checked_add(input.explicit_headroom_bytes)
        .ok_or(CapacityError::ArithmeticOverflow)?;
    let available_memory_bytes = input.available_memory_bytes;
    let page_memory_bytes = available_memory_bytes.saturating_sub(reserved_bytes);
    let memory_slots = page_memory_bytes
        .checked_div(page_reservation_bytes)
        .ok_or(CapacityError::ArithmeticOverflow)?;
    let configured_slots =
        u64::try_from(input.configured_slots).map_err(|_| CapacityError::ArithmeticOverflow)?;
    let semaphore_limit =
        u64::try_from(Semaphore::MAX_PERMITS).map_err(|_| CapacityError::ArithmeticOverflow)?;
    let page_slots = usize::try_from(memory_slots.min(configured_slots).min(semaphore_limit))
        .map_err(|_| CapacityError::ArithmeticOverflow)?;
    let partition = CapacityPlan::partition(page_slots, input.cpu_parallelism.max(1));
    Ok(CapacityPlan {
        available_memory_bytes,
        page_reservation_bytes,
        page_slots,
        primary_slots: partition.primary_slots,
        successor_slots: partition.successor_slots,
        logical_request_slots: page_slots,
        physical_socket_slots: page_slots.min(input.connection_capacity),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1_048_576;
    const GIB: u64 = 1_073_741_824;
    const INPUT_MEMORY: [u64; 6] = [512 * MIB, GIB, 4 * GIB, 16 * GIB, 64 * GIB, 128 * GIB];
    const INPUT_CPUS: [usize; 6] = [1, 2, 4, 8, 16, 64];
    const INPUT_RESPONSES: [u64; 5] = [1_024, 65_536, MIB, 8 * MIB, 64 * MIB];
    const INPUT_CONNECTIONS: [usize; 6] = [1, 8, 64, 256, 1_024, 4_096];

    fn inputs(memory: u64, cpus: usize, response: u64, connections: usize) -> CapacityInputs {
        CapacityInputs {
            available_memory_bytes: memory,
            cpu_parallelism: cpus,
            connection_capacity: connections,
            response_limit_bytes: response,
            response_working_factor: DEFAULT_WORKING_FACTOR,
            writer_budget_bytes: 0,
            explicit_headroom_bytes: 0,
            configured_slots: usize::MAX,
        }
    }

    #[test]
    fn workload_grid_preserves_memory_and_transport_bounds() -> Result<(), CapacityError> {
        for memory in INPUT_MEMORY {
            for cpus in INPUT_CPUS {
                for response in INPUT_RESPONSES {
                    for connections in INPUT_CONNECTIONS {
                        let plan = plan_capacity(inputs(memory, cpus, response, connections))?;
                        assert_eq!(
                            plan.page_slots,
                            usize::try_from(memory / plan.page_reservation_bytes)
                                .unwrap_or(usize::MAX)
                        );
                        assert_eq!(plan.logical_request_slots, plan.page_slots);
                        assert_eq!(plan.physical_socket_slots, plan.page_slots.min(connections));
                        assert_eq!(
                            plan.primary_slots.saturating_add(plan.successor_slots),
                            plan.page_slots
                        );
                        assert_eq!(plan.successor_slots, cpus.min(plan.page_slots / 2));
                        assert!(plan.primary_slots >= plan.page_slots.div_ceil(2));
                        assert!(plan.available_memory_bytes <= memory);
                        assert!(plan.page_slots == 0 || plan.primary_slots > 0);
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn cgroup_exhaustion_and_fixed_budgets_never_wrap() -> Result<(), CapacityError> {
        let mut input = inputs(64 * GIB, 8, 8 * MIB, 4_096);
        input.available_memory_bytes = 0;
        assert_eq!(plan_capacity(input)?.page_slots, 0);
        input.available_memory_bytes = 8 * GIB;
        input.writer_budget_bytes = 2 * GIB;
        input.explicit_headroom_bytes = GIB;
        let plan = plan_capacity(input)?;
        assert_eq!(plan.available_memory_bytes, 8 * GIB);
        assert_eq!(
            plan.page_slots,
            usize::try_from(5 * GIB / plan.page_reservation_bytes)
                .map_err(|_| CapacityError::ArithmeticOverflow)?
        );
        Ok(())
    }

    #[test]
    fn eight_core_sixty_four_gib_host_has_bounded_admission() -> Result<(), CapacityError> {
        // Host/cgroup memory is passed after fleet-core's 3/4 headroom policy.
        let plan = plan_capacity(inputs(48 * GIB, 8, 8 * MIB, 4_096))?;
        assert_eq!(plan.page_slots, 1_533);
        assert_eq!(plan.primary_slots, 1_525);
        assert_eq!(plan.successor_slots, 8);
        Ok(())
    }

    #[test]
    fn single_slot_operation_and_small_bodies_are_supported() -> Result<(), CapacityError> {
        let mut input = inputs(GIB, 64, 1_024, 1);
        input.configured_slots = 1;
        let plan = plan_capacity(input)?;
        assert_eq!(plan.page_slots, 1);
        assert_eq!(plan.primary_slots, 1);
        assert_eq!(plan.successor_slots, 0);
        assert_eq!(plan.physical_socket_slots, 1);
        Ok(())
    }

    #[test]
    fn successor_reserve_scales_with_capacity_and_keeps_a_slot_at_two() {
        for (capacity, cpus, primary, successor) in [
            (0, 8, 0, 0),
            (1, 8, 1, 0),
            (2, 8, 1, 1),
            (8, 8, 4, 4),
            (8, 2, 6, 2),
        ] {
            let plan = CapacityPlan::partition(capacity, cpus);
            assert_eq!(plan.primary_slots, primary);
            assert_eq!(plan.successor_slots, successor);
            assert_eq!(plan.primary_slots + plan.successor_slots, capacity);
        }
    }

    #[test]
    fn reservation_arithmetic_overflow_is_typed() {
        assert_eq!(
            plan_capacity(inputs(u64::MAX, 1, u64::MAX, 1)),
            Err(CapacityError::ArithmeticOverflow)
        );
        let mut input = inputs(0, 1, 1, 1);
        input.writer_budget_bytes = u64::MAX;
        input.explicit_headroom_bytes = 1;
        assert_eq!(plan_capacity(input), Err(CapacityError::ArithmeticOverflow));
    }
}
