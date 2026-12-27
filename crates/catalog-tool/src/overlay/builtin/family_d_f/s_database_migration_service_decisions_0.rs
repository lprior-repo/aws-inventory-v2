use super::s_database_migration_service_decisions_1::FLEET_ADVISOR_RETIRED;
use super::support::{Review, decisions};

decisions! {
    "BatchStartRecommendations" => FLEET_ADVISOR_RETIRED,
    "CreateInstanceProfile" => Review::summary("Creates the instance profile using the specified parameters."),
    "DescribeAccountAttributes" => Review::summary("Lists all of the DMS attributes for a customer account."),
    "DescribeApplicableIndividualAssessments" => Review::summary("Provides a list of individual assessments that you can specify for a new premigration assessment run, given one or more parameters."),
}
