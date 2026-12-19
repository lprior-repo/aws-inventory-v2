#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn is_data_store_kind_spec(kind: &str) -> bool {
        kind@ =~= "aws::dynamodb::globaltable"@
            || kind@ =~= "aws::dynamodb::table"@
            || kind@ =~= "aws::docdb::dbcluster"@
            || kind@ =~= "aws::docdbelastic::cluster"@
            || kind@ =~= "aws::docdb::globalcluster"@
            || kind@ =~= "aws::ec2::snapshot"@
            || kind@ =~= "aws::ec2::volume"@
            || kind@ =~= "aws::efs::filesystem"@
            || kind@ =~= "aws::ecr::publicrepository"@
            || kind@ =~= "aws::ecr::repository"@
            || kind@ =~= "aws::elasticache::cachecluster"@
            || kind@ =~= "aws::elasticache::globalreplicationgroup"@
            || kind@ =~= "aws::elasticache::replicationgroup"@
            || kind@ =~= "aws::fsx::filesystem"@
            || kind@ =~= "aws::fsx::filecache"@
            || kind@ =~= "aws::fsx::volume"@
            || kind@ =~= "aws::kinesis::stream"@
            || kind@ =~= "aws::kinesisfirehose::deliverystream"@
            || kind@ =~= "aws::logs::loggroup"@
            || kind@ =~= "aws::memorydb::cluster"@
            || kind@ =~= "aws::msk::cluster"@
            || kind@ =~= "aws::neptune::dbcluster"@
            || kind@ =~= "aws::neptune::dbinstance"@
            || kind@ =~= "aws::opensearchservice::domain"@
            || kind@ =~= "aws::rds::dbcluster"@
            || kind@ =~= "aws::rds::dbinstance"@
            || kind@ =~= "aws::rds::globalcluster"@
            || kind@ =~= "aws::redshift::cluster"@
            || kind@ =~= "aws::s3::bucket"@
            || kind@ =~= "aws::s3express::directorybucket"@
            || kind@ =~= "aws::sqs::queue"@
            || kind@ =~= "aws::timestream::database"@
            || kind@ =~= "aws::timestream::table"@
            || kind@ =~= "aws::cloudtrail::eventdatastore"@
    }

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(store => ensures
    store == is_data_store_kind_spec(kind),
))]
pub(crate) fn is_data_store_kind(kind: &str) -> bool {
        kind == "aws::dynamodb::globaltable"
            || kind == "aws::dynamodb::table"
            || kind == "aws::docdb::dbcluster"
            || kind == "aws::docdbelastic::cluster"
            || kind == "aws::docdb::globalcluster"
            || kind == "aws::ec2::snapshot"
            || kind == "aws::ec2::volume"
            || kind == "aws::efs::filesystem"
            || kind == "aws::ecr::publicrepository"
            || kind == "aws::ecr::repository"
            || kind == "aws::elasticache::cachecluster"
            || kind == "aws::elasticache::globalreplicationgroup"
            || kind == "aws::elasticache::replicationgroup"
            || kind == "aws::fsx::filesystem"
            || kind == "aws::fsx::filecache"
            || kind == "aws::fsx::volume"
            || kind == "aws::kinesis::stream"
            || kind == "aws::kinesisfirehose::deliverystream"
            || kind == "aws::logs::loggroup"
            || kind == "aws::memorydb::cluster"
            || kind == "aws::msk::cluster"
            || kind == "aws::neptune::dbcluster"
            || kind == "aws::neptune::dbinstance"
            || kind == "aws::opensearchservice::domain"
            || kind == "aws::rds::dbcluster"
            || kind == "aws::rds::dbinstance"
            || kind == "aws::rds::globalcluster"
            || kind == "aws::redshift::cluster"
            || kind == "aws::s3::bucket"
            || kind == "aws::s3express::directorybucket"
            || kind == "aws::sqs::queue"
            || kind == "aws::timestream::database"
            || kind == "aws::timestream::table"
            || kind == "aws::cloudtrail::eventdatastore"
}
