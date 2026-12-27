use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    arc_region_switch_0, arc_zonal_shift_0, artifact_0, athena_0, auditmanager_0, auto_scaling_0,
    auto_scaling_plans_0, b2bi_0, backup_0, backup_gateway_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "arc-region-switch",
            &[arc_region_switch_0::part_0],
            &[arc_region_switch_0::REVIEWS],
            arc_region_switch_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "arc-zonal-shift",
            &[arc_zonal_shift_0::part_0],
            &[arc_zonal_shift_0::REVIEWS],
            &[],
        )?,
        reviewed_service("artifact", &[], &[artifact_0::REVIEWS], &[])?,
        reviewed_service(
            "athena",
            &[athena_0::part_1],
            &[athena_0::REVIEWS],
            athena_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "auditmanager",
            &[auditmanager_0::part_0, auditmanager_0::part_1],
            &[auditmanager_0::REVIEWS],
            auditmanager_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "auto-scaling",
            &[
                auto_scaling_0::part_0,
                auto_scaling_0::part_1,
                auto_scaling_0::part_2,
            ],
            &[auto_scaling_0::REVIEWS],
            auto_scaling_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "auto-scaling-plans",
            &[auto_scaling_plans_0::part_0],
            &[auto_scaling_plans_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "b2bi",
            &[b2bi_0::part_0, b2bi_0::part_1],
            &[b2bi_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "backup",
            &[
                backup_0::part_0,
                backup_0::part_1,
                backup_0::part_2,
                backup_0::part_3,
                backup_0::part_4,
            ],
            &[backup_0::REVIEWS],
            backup_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "backup-gateway",
            &[backup_gateway_0::part_0, backup_gateway_0::part_1],
            &[],
            backup_gateway_0::MODEL_DEFERRALS,
        )?,
    ])
}
