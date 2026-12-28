use crate::overlay::{NameError, ServiceOverlay};

macro_rules! services {
    ($($module:ident),+ $(,)?) => {
        $(mod $module;)+
        pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
            Ok(vec![$($module::overlay()?),+])
        }
    };
}

macro_rules! service_policy {
    ($name:literal, $approved:expr;
        $(defer { $($operation:ident => $review:expr,)+ })?
        $(deny { $($denied:ident => $reason:ident,)+ })?
        $(model [$($model:ident,)+])?
    ) => {
        pub(super) const NAME: &str = $name;
        pub(super) const MODEL_DEFERRALS: &[&str] = &[$($(stringify!($model)),+)?];

        pub(super) fn overlay() -> Result<$crate::overlay::ServiceOverlay, $crate::overlay::NameError> {
            super::support::reviewed(
                NAME, $approved, &[$($( (stringify!($operation), $review), )+)?],
                &[$($( (stringify!($denied), $crate::classes::DenyReason::$reason), )+)?],
                MODEL_DEFERRALS,
            )
        }
    };
}

mod support;

services![
    s_data_pipeline,
    s_database_migration_service,
    s_databrew,
    s_dataexchange,
    s_datasync,
    s_datazone,
    s_dax,
    s_deadline,
    s_detective,
    s_device_farm,
    s_devops_agent,
    s_devops_guru,
    s_direct_connect,
    s_directory_service,
    s_directory_service_data,
    s_dlm,
    s_docdb,
    s_docdb_elastic,
    s_drs,
    s_dsql,
    s_dynamodb_streams,
    s_ebs,
    s_ec2_instance_connect,
    s_ecr,
    s_ecr_public,
    s_efs,
    s_eks_auth,
    s_elastic_beanstalk,
    s_elastic_load_balancing,
    s_elasticache,
    s_elasticsearch_service,
    s_elementalinference,
    s_emr,
    s_emr_containers,
    s_emr_serverless,
    s_endusermessaging,
    s_entityresolution,
    s_eventbridge,
    s_eventbridgev2,
    s_evs,
    s_firehose,
    s_fis,
    s_fms,
    s_forecast,
    s_forecastquery,
    s_frauddetector,
    s_freetier,
    s_fsx,
];

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_d_f_misc;
#[cfg(test)]
mod tests_d_f_registry;
#[cfg(test)]
mod tests_descendants;
#[cfg(test)]
mod tests_eventbridge;

super::lowering::model_sources! {
    s_datazone, s_deadline, s_database_migration_service, s_directory_service, s_device_farm,
    s_devops_agent, s_drs, s_elasticache, s_direct_connect, s_emr, s_frauddetector, s_databrew,
    s_dataexchange, s_elasticsearch_service, s_ecr, s_docdb, s_eventbridge, s_fsx,
    s_entityresolution, s_fms, s_efs, s_elastic_load_balancing, s_detective,
    s_elastic_beanstalk, s_endusermessaging, s_devops_guru, s_elementalinference,
    s_emr_containers, s_fis, s_eventbridgev2, s_evs, s_emr_serverless, s_data_pipeline,
    s_docdb_elastic, s_ecr_public, s_dax, s_dlm,
}
