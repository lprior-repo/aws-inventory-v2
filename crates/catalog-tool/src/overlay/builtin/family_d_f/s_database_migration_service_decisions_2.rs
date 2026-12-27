use super::s_database_migration_service_decisions_1::FLEET_ADVISOR_RETIRED;
use super::support::{Review, decisions};

decisions! {
    "ListTagsForResource" => Review::summary("Lists all metadata tags attached to an DMS resource, including replication instance, endpoint, subnet group, and migration task."),
    "RunFleetAdvisorLsaAnalysis" => FLEET_ADVISOR_RETIRED,
}
