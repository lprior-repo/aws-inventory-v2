use super::support::{Review, decisions};
decisions! {
    "ListJobRunAttempts" => Review::exact("Selected arn identifies the job run, not an individual attempt; attempt is an integer. Current selected string identity cannot encode the distinct (job ARN, attempt number) key without collapsing attempts."),
}
