service_policy! { "batch";
    calls plans [
        ("DescribeComputeEnvironments", arn_tagged("computeEnvironments", "computeEnvironmentArn", &NEXT_TOKEN, &["computeEnvironmentArn"], "tags")?),
        ("DescribeJobDefinitions", denied(DenyReason::Secret)),
        ("DescribeJobQueues", arn_tagged("jobQueues", "jobQueueArn", &NEXT_TOKEN, &["jobQueueArn"], "tags")?),
        ("DescribeServiceEnvironments", arn_tagged("serviceEnvironments", "serviceEnvironmentArn", &NEXT_TOKEN, &["serviceEnvironmentArn"], "tags")?),
        ("ListConsumableResources", project!(
                read("consumableResources", arn("consumableResourceArn")?, Scope::Region, same_token("nextToken")?)?, ["consumableResourceArn"])),
        ("ListJobs", project!(
                read("jobSummaryList", Identity::Key(vec![path("jobId")?]), Scope::Region, same_token("nextToken")?)?, [],
                fixed: all_jobs_filter()?,
                expand: from_binding("jobQueue", "DescribeJobQueues", "jobQueueArn")?)),
        ("ListQuotaShares", project!(
                read("quotaShares", arn("quotaShareArn")?, Scope::Region, same_token("nextToken")?)?, [],
                expand: from_binding("jobQueue", "DescribeJobQueues", "jobQueueArn")?)),
        ("ListSchedulingPolicies", project!(
                read("schedulingPolicies", arn("arn")?, Scope::Region, same_token("nextToken")?)?, ["arn"])),
        ("ListServiceJobs", service_jobs()?),
    ]
    review {
        "CancelJob" => Requires(&["jobId", "reason"], "Cancels a job in an Batch job queue. Jobs that are in a SUBMITTED , PENDING , or RUNNABLE state are cancelled and the job status is updated to FAILED . A PENDING job is cancelled after all dependency jobs are completed.…"),
        "CancelJobs" => Requires(&["jobs", "reason"], "Cancels up to 50 jobs in an Batch job queue. This is a bulk version of CancelJob . Jobs that are in a SUBMITTED , PENDING , or RUNNABLE state are cancelled and the job status is updated to FAILED . A PENDING job is cancelled…"),
        "CreateComputeEnvironment" => Requires(&["computeEnvironmentName", "type"], "Creates an Batch compute environment. You can create MANAGED or UNMANAGED compute environments. MANAGED compute environments can use Amazon EC2 or Fargate resources. UNMANAGED compute environments can only use EC2 resources. In a…"),
        "CreateConsumableResource" => Requires(&["consumableResourceName"], "Creates an Batch consumable resource."),
        "CreateJobQueue" => Requires(&["jobQueueName", "priority"], "Creates an Batch job queue. When you create a job queue, you associate one or more compute environments to the queue and assign an order of preference for the compute environments. You also set a priority to the job queue that…"),
        "CreateQuotaShare" => Requires(&["quotaShareName", "jobQueue", "capacityLimits", "resourceSharingConfiguration", "preemptionConfiguration"], "Creates an Batch quota share. Each quota share operates as a virtual queue with a configured compute capacity, resource sharing strategy, and borrow limits."),
        "CreateSchedulingPolicy" => Requires(&["name"], "Creates an Batch scheduling policy."),
        "CreateServiceEnvironment" => Requires(&["serviceEnvironmentName", "serviceEnvironmentType", "capacityLimits"], "Creates a service environment for running service jobs. Service environments define capacity limits for specific service types such as SageMaker Training jobs."),
        "DeleteComputeEnvironment" => Requires(&["computeEnvironment"], "Deletes an Batch compute environment. Before you can delete a compute environment, you must set its state to DISABLED with the UpdateComputeEnvironment API operation and disassociate it from any job queues with the UpdateJobQueue…"),
        "DeleteConsumableResource" => Requires(&["consumableResource"], "Deletes the specified consumable resource."),
        "DeleteJobQueue" => Requires(&["jobQueue"], "Deletes the specified job queue. You must first disable submissions for a queue with the UpdateJobQueue operation. All jobs in the queue are eventually terminated when you delete a job queue. It's not necessary to disassociate…"),
        "DeleteQuotaShare" => Requires(&["quotaShareArn"], "Deletes the specified quota share. You must first disable submissions for the share by updating the state to DISABLED using the UpdateQuotaShare operation. All jobs in the share are eventually terminated when you delete a quota…"),
        "DeleteSchedulingPolicy" => Requires(&["arn"], "Deletes the specified scheduling policy. You can't delete a scheduling policy that's used in any job queues."),
        "DeleteServiceEnvironment" => Requires(&["serviceEnvironment"], "Deletes a Service environment. Before you can delete a service environment, you must first set its state to DISABLED with the UpdateServiceEnvironment API operation and disassociate it from any job queues with the UpdateJobQueue…"),
        "DeregisterJobDefinition" => Requires(&["jobDefinition"], "Deregisters an Batch job definition. Job definitions are permanently deleted after 180 days."),
        "DescribeConsumableResource" => Requires(&["consumableResource"], "Returns a description of the specified consumable resource."),
        "DescribeJobs" => Requires(&["jobs"], "Describes a list of Batch jobs."),
        "DescribeQuotaShare" => Requires(&["quotaShareArn"], "Returns a description of the specified quota share."),
        "DescribeSchedulingPolicies" => Requires(&["arns"], "Describes one or more of your scheduling policies."),
        "DescribeServiceJob" => Requires(&["jobId"], "The details of a service job."),
        "GetJobQueueSnapshot" => Requires(&["jobQueue"], "Provides a snapshot of job queue state, including ordering of RUNNABLE jobs, as well as capacity utilization for already dispatched jobs. The first 100 RUNNABLE jobs in the job queue are listed in order of dispatch. For job…"),
        "ListJobsByConsumableResource" => Requires(&["consumableResource"], "Returns a list of Batch jobs that require a specific consumable resource."),
        "ListTagsForResource" => Requires(&["resourceArn"], "Lists the tags for an Batch resource. Batch resources that support tags are compute environments, jobs, job definitions, job queues, and scheduling policies. ARNs for child jobs of array and multi-node parallel (MNP) jobs aren't…"),
        "RegisterJobDefinition" => Requires(&["jobDefinitionName", "type"], "Registers an Batch job definition."),
        "SubmitJob" => Requires(&["jobName", "jobQueue", "jobDefinition"], "Submits an Batch job from a job definition. Parameters that are specified during SubmitJob override parameters defined in the job definition. vCPU and memory requirements that are specified in the resourceRequirements objects in…"),
        "SubmitServiceJob" => Requires(&["jobName", "jobQueue", "serviceRequestPayload", "serviceJobType"], "Submits a service job to a specified job queue to run on SageMaker AI. A service job is a unit of work that you submit to Batch for execution on SageMaker AI."),
        "TagResource" => Requires(&["resourceArn", "tags"], "Associates the specified tags to a resource with the specified resourceArn . If existing tags on a resource aren't specified in the request parameters, they aren't changed. When a resource is deleted, the tags that are associated…"),
        "TerminateJob" => Requires(&["jobId", "reason"], "Terminates a job in a job queue. Jobs that are in the STARTING or RUNNING state are terminated, which causes them to transition to FAILED . Jobs that have not progressed to the STARTING state are cancelled."),
        "TerminateJobs" => Requires(&["jobs", "reason"], "Terminates up to 50 jobs in a job queue. This is a bulk version of TerminateJob . Jobs that are in the STARTING or RUNNING state are terminated, which causes them to transition to FAILED . Jobs that have not progressed to the…"),
        "TerminateServiceJob" => Requires(&["jobId", "reason"], "Terminates a service job in a job queue."),
        "TerminateServiceJobs" => Requires(&["jobs", "reason"], "Terminates up to 50 service jobs in a job queue. This is a bulk version of TerminateServiceJob . Batch reports the result for each service job individually in the response. Service jobs that were processed successfully are…"),
        "UntagResource" => Requires(&["resourceArn", "tagKeys"], "Deletes specified tags from an Batch resource."),
        "UpdateComputeEnvironment" => Requires(&["computeEnvironment"], "Updates an Batch compute environment."),
        "UpdateConsumableResource" => Requires(&["consumableResource"], "Updates a consumable resource."),
        "UpdateJobQueue" => Requires(&["jobQueue"], "Updates a job queue."),
        "UpdateQuotaShare" => Requires(&["quotaShareArn"], "Updates a quota share."),
        "UpdateSchedulingPolicy" => Requires(&["arn"], "Updates a scheduling policy."),
        "UpdateServiceEnvironment" => Requires(&["serviceEnvironment"], "Updates a service environment. You can update the state of a service environment from ENABLED to DISABLED to prevent new service jobs from being placed in the service environment."),
        "UpdateServiceJob" => Requires(&["jobId", "schedulingPriority"], "Updates the priority of a specified service job in an Batch job queue."),
    }
}

fn service_jobs() -> Result<OperationOverlay, NameError> {
    Ok(project!(
            read("jobSummaryList", Identity::Arn(path("jobArn")?), Scope::Region, same_token("nextToken")?)?, ["jobArn"],
            fixed: all_jobs_filter()?,
            expand: from_binding("jobQueue", "DescribeJobQueues", "jobQueueArn")?))
}

fn all_jobs_filter() -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    let filter = FixedValue::structure([
        ("name", FixedValue::String("JOB_NAME".to_owned())),
        (
            "values",
            FixedValue::list([FixedValue::String("*".to_owned())]),
        ),
    ])?;
    fixed([("filters", FixedValue::list([filter]))])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn given_service_jobs_when_planned_then_all_queues_and_statuses_are_covered()
    -> Result<(), Box<dyn std::error::Error>> {
        let compiled = super::super::consumer_fixture::compile(
            "batch",
            "2016-08-10",
            &["DescribeJobQueues", "ListServiceJobs"],
        )?;
        let catalog =
            inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&compiled.bytes)?;
        let plan = catalog
            .lookup("batch", "ListServiceJobs")
            .ok_or("service jobs missing")?;
        assert!(plan.bindings().iter().any(|binding| matches!(&binding.source,
            inventory_core::catalog::runtime::BindingSource::Operation { operation, .. } if operation.as_ref() == "DescribeJobQueues")));
        assert_eq!(service_jobs()?.fixed, all_jobs_filter()?);
        assert_eq!(service_jobs()?.class, Some(OverlayClass::Expand));
        Ok(())
    }
}
