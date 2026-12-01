use anyhow::{ensure, Context, Result};

pub(super) const REGIONS: [&str; 32] = [
    "us-east-1",
    "us-east-2",
    "us-west-1",
    "us-west-2",
    "af-south-1",
    "ap-east-1",
    "ap-south-1",
    "ap-south-2",
    "ap-northeast-1",
    "ap-northeast-2",
    "ap-northeast-3",
    "ap-southeast-1",
    "ap-southeast-2",
    "ap-southeast-3",
    "ap-southeast-4",
    "ap-southeast-5",
    "ap-southeast-6",
    "ap-southeast-7",
    "ca-central-1",
    "eu-central-1",
    "eu-central-2",
    "eu-north-1",
    "eu-south-1",
    "eu-south-2",
    "eu-west-1",
    "eu-west-2",
    "eu-west-3",
    "il-central-1",
    "me-central-1",
    "me-south-1",
    "sa-east-1",
    "mx-central-1",
];

#[derive(Clone)]
pub(crate) struct ProbePlan {
    pub(crate) root_count: u16,
    pub(crate) regions: Vec<String>,
    pub(crate) selectors: Vec<String>,
    pub(crate) instance_roots: u16,
    pub(crate) volume_roots: u16,
    pub(crate) bucket_roots: u16,
}

impl ProbePlan {
    pub(crate) fn root_index(&self, operation: &str, region: &str) -> Option<u16> {
        if operation == "ListBuckets" && self.bucket_roots == 1 {
            return self.root_count.checked_sub(1);
        }
        let region_index = self.regions.iter().position(|item| item == region)?;
        let region_index = u16::try_from(region_index).ok()?;
        if self.root_count == 1 && operation == "DescribeInstances" {
            return Some(0);
        }
        let root = region_index.checked_mul(2)?;
        match operation {
            "DescribeInstances" if self.instance_roots > 0 => Some(root),
            "DescribeVolumes" if self.volume_roots > 0 => root.checked_add(1),
            _ => None,
        }
    }
}

pub(crate) fn probe_plan(root_count: u16) -> Result<ProbePlan> {
    ensure!((1..=64).contains(&root_count), "probe root bound");
    let bucket_roots = if root_count > 1 && root_count % 2 == 1 {
        1
    } else {
        0
    };
    let regional_roots = root_count
        .checked_sub(bucket_roots)
        .context("probe regional root count underflow")?;
    let region_count = if root_count == 1 {
        1
    } else {
        regional_roots / 2
    };
    let region_count = usize::from(region_count);
    ensure!(region_count <= REGIONS.len(), "probe region bound");
    let regions = REGIONS
        .iter()
        .take(region_count)
        .map(|region| (*region).to_owned())
        .collect();
    let mut selectors = vec!["ec2:DescribeInstances".to_owned()];
    let (instance_roots, volume_roots) = if root_count == 1 {
        (1, 0)
    } else {
        selectors.push("ec2:DescribeVolumes".to_owned());
        (regional_roots / 2, regional_roots / 2)
    };
    if bucket_roots == 1 {
        selectors.push("s3:ListBuckets".to_owned());
    }
    Ok(ProbePlan {
        root_count,
        regions,
        selectors,
        instance_roots,
        volume_roots,
        bucket_roots,
    })
}

pub(super) const OPERATIONS: [(&str, &str); 2] =
    [("ec2", "DescribeInstances"), ("s3", "ListBuckets")];

pub(super) fn selectors(count: u16) -> Vec<String> {
    OPERATIONS
        .iter()
        .take(usize::from(count))
        .map(|(service, operation)| format!("{service}:{operation}"))
        .collect()
}
#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use anyhow::{ensure, Context, Result};

    use super::{probe_plan, ProbePlan};

    #[test]
    fn all_supported_root_counts_are_preserved() -> Result<()> {
        for requested in 1..=64 {
            check_requested_root_count(requested)?;
        }
        Ok(())
    }

    fn check_requested_root_count(requested: u16) -> Result<()> {
        let plan = probe_plan(requested)?;
        let expected_buckets = if requested > 1 && requested % 2 == 1 {
            1
        } else {
            0
        };
        let regional_roots = requested
            .checked_sub(expected_buckets)
            .context("regional root expectation underflow")?;
        let expected_regions = if requested == 1 {
            1
        } else {
            regional_roots / 2
        };
        let expected_operation_roots = if requested == 1 {
            (1, 0)
        } else {
            (regional_roots / 2, regional_roots / 2)
        };
        ensure!(
            plan.root_count == requested
                && plan.regions.len() == usize::from(expected_regions)
                && plan.instance_roots == expected_operation_roots.0
                && plan.volume_roots == expected_operation_roots.1
                && plan.bucket_roots == expected_buckets,
            "requested roots were not assigned to supported operations"
        );
        let assigned = assigned_roots(&plan)?;
        ensure!(
            assigned.len() == usize::from(requested),
            "not every requested root has one supported operation"
        );
        Ok(())
    }

    fn assigned_roots(plan: &ProbePlan) -> Result<BTreeSet<u16>> {
        let mut assigned = BTreeSet::new();
        for region in &plan.regions {
            for operation in ["DescribeInstances", "DescribeVolumes"] {
                if let Some(root) = plan.root_index(operation, region) {
                    ensure!(assigned.insert(root), "regional root was reused");
                }
            }
        }
        if plan.bucket_roots == 1 {
            let home_region = plan.regions.first().context("probe region missing")?;
            let root = plan
                .root_index("ListBuckets", home_region)
                .context("bucket root missing")?;
            ensure!(
                assigned.insert(root),
                "bucket root overlaps a regional root"
            );
        }
        Ok(assigned)
    }
}
