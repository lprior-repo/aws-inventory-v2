use crate::overlay::{NameError, ServiceOverlay};

macro_rules! services {
    ($($module:ident),+ $(,)?) => {
        $(mod $module;)+
        pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
            Ok(vec![$($module::overlay()?),+])
        }
    };
}

mod s_database_migration_service_decisions_0;
mod s_database_migration_service_decisions_1;
mod s_database_migration_service_decisions_2;
mod s_database_migration_service_decisions_3;
mod s_databrew_decisions_0;
mod s_datasync_decisions_0;
mod s_datasync_decisions_1;
mod s_dax_decisions_0;
mod s_deadline_decisions_2;
mod s_detective_decisions_0;
mod s_device_farm_decisions_0;
mod s_device_farm_decisions_1;
mod s_devops_agent_decisions_0;
mod s_devops_guru_decisions_0;
mod s_direct_connect_decisions_0;
mod s_direct_connect_decisions_1;
mod s_directory_service_data_decisions_0;
mod s_directory_service_decisions_1;
mod s_dlm_decisions_0;
mod s_docdb_decisions_0;
mod s_drs_decisions_0;
mod s_drs_decisions_1;
mod s_dsql_decisions_0;
mod s_dynamodb_streams_decisions_0;
mod s_ecr_decisions_0;
mod s_ecr_decisions_1;
mod s_ecr_public_decisions_0;
mod s_efs_decisions_0;
mod s_elastic_beanstalk_decisions_0;
mod s_elastic_beanstalk_decisions_1;
mod s_elastic_load_balancing_decisions_0;
mod s_elasticache_decisions_0;
mod s_elasticache_decisions_1;
mod s_elasticsearch_service_decisions_0;
mod s_elementalinference_decisions_0;
mod s_emr_decisions_0;
mod s_emr_decisions_1;
mod s_emr_serverless_decisions_0;
mod s_entityresolution_decisions_0;
mod s_eventbridge_decisions_0;
mod s_eventbridge_decisions_1;
mod s_evs_decisions_0;
mod s_firehose_decisions_0;
mod s_fis_decisions_0;
mod s_fms_decisions_0;
mod s_forecast_decisions_0;
mod s_forecast_decisions_1;
mod s_frauddetector_decisions_0;
mod s_frauddetector_decisions_1;
mod s_freetier_decisions_0;
mod s_fsx_decisions_0;
mod s_fsx_decisions_1;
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

pub(in crate::overlay) const MODEL_DEFERRALS: &[(&str, &[&str])] = &[
    ("datazone", s_datazone::MODEL_DEFERRALS),
    ("deadline", s_deadline::MODEL_DEFERRALS),
    (
        "database-migration-service",
        s_database_migration_service::MODEL_DEFERRALS,
    ),
    ("directory-service", s_directory_service::MODEL_DEFERRALS),
    ("device-farm", s_device_farm::MODEL_DEFERRALS),
    ("devops-agent", s_devops_agent::MODEL_DEFERRALS),
    ("drs", s_drs::MODEL_DEFERRALS),
    ("elasticache", s_elasticache::MODEL_DEFERRALS),
    ("direct-connect", s_direct_connect::MODEL_DEFERRALS),
    ("emr", s_emr::MODEL_DEFERRALS),
    ("frauddetector", s_frauddetector::MODEL_DEFERRALS),
    ("databrew", s_databrew::MODEL_DEFERRALS),
    ("dataexchange", s_dataexchange::MODEL_DEFERRALS),
    (
        "elasticsearch-service",
        s_elasticsearch_service::MODEL_DEFERRALS,
    ),
    ("ecr", s_ecr::MODEL_DEFERRALS),
    ("docdb", s_docdb::MODEL_DEFERRALS),
    ("eventbridge", s_eventbridge::MODEL_DEFERRALS),
    ("fsx", s_fsx::MODEL_DEFERRALS),
    ("entityresolution", s_entityresolution::MODEL_DEFERRALS),
    ("fms", s_fms::MODEL_DEFERRALS),
    ("efs", s_efs::MODEL_DEFERRALS),
    (
        "elastic-load-balancing",
        s_elastic_load_balancing::MODEL_DEFERRALS,
    ),
    ("detective", s_detective::MODEL_DEFERRALS),
    ("elastic-beanstalk", s_elastic_beanstalk::MODEL_DEFERRALS),
    ("endusermessaging", s_endusermessaging::MODEL_DEFERRALS),
    ("devops-guru", s_devops_guru::MODEL_DEFERRALS),
    ("elementalinference", s_elementalinference::MODEL_DEFERRALS),
    ("emr-containers", s_emr_containers::MODEL_DEFERRALS),
    ("fis", s_fis::MODEL_DEFERRALS),
    ("eventbridgev2", s_eventbridgev2::MODEL_DEFERRALS),
    ("evs", s_evs::MODEL_DEFERRALS),
    ("emr-serverless", s_emr_serverless::MODEL_DEFERRALS),
    ("data-pipeline", s_data_pipeline::MODEL_DEFERRALS),
    ("docdb-elastic", s_docdb_elastic::MODEL_DEFERRALS),
    ("ecr-public", s_ecr_public::MODEL_DEFERRALS),
    ("dax", s_dax::MODEL_DEFERRALS),
    ("dlm", s_dlm::MODEL_DEFERRALS),
];
