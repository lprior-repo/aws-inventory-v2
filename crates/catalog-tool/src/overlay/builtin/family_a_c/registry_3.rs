use super::support::{NameError, ServiceOverlay, reviewed_service};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        super::support::model_deferred_service(
            "arc-region-switch",
            [super::arc_region_switch_0::part_0()?],
            super::arc_region_switch_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("arc-zonal-shift", [super::arc_zonal_shift_0::part_0()?])?,
        reviewed_service("artifact", [super::artifact_0::part_0()?])?,
        super::support::model_deferred_service(
            "athena",
            [
                super::athena_0::part_0()?,
                super::athena_0::part_1()?,
                super::athena_0::part_2()?,
            ],
            super::athena_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "auditmanager",
            [
                super::auditmanager_0::part_0()?,
                super::auditmanager_0::part_1()?,
            ],
            super::auditmanager_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "auto-scaling",
            [
                super::auto_scaling_0::part_0()?,
                super::auto_scaling_0::part_1()?,
                super::auto_scaling_0::part_2()?,
            ],
            super::auto_scaling_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "auto-scaling-plans",
            [super::auto_scaling_plans_0::part_0()?],
        )?,
        reviewed_service("b2bi", [super::b2bi_0::part_0()?, super::b2bi_0::part_1()?])?,
        super::support::model_deferred_service(
            "backup",
            [
                super::backup_0::part_0()?,
                super::backup_0::part_1()?,
                super::backup_0::part_2()?,
                super::backup_0::part_3()?,
                super::backup_0::part_4()?,
            ],
            super::backup_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "backup-gateway",
            [
                super::backup_gateway_0::part_0()?,
                super::backup_gateway_0::part_1()?,
            ],
            super::backup_gateway_0::MODEL_DEFERRALS,
        )?,
    ])
}
