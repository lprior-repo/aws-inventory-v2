use anyhow::{Context, Result, ensure};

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
        let converted_region_index = u16::try_from(region_index).ok()?;
        if self.root_count == 1 && operation == "DescribeInstances" {
            return Some(0);
        }
        let root = converted_region_index.checked_mul(2)?;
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
    let converted_region_count = usize::from(region_count);
    ensure!(
        converted_region_count <= REGIONS.len(),
        "probe region bound"
    );
    let regions = REGIONS
        .iter()
        .take(converted_region_count)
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

pub(super) fn selectors(count: u16) -> Result<Vec<String>> {
    ensure!(
        usize::from(count) <= OPERATIONS.len(),
        "selector operation count exceeds supported operations"
    );
    Ok(OPERATIONS
        .iter()
        .take(usize::from(count))
        .map(|(service, operation)| format!("{service}:{operation}"))
        .collect())
}
#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use anyhow::{Context, Result, ensure};

    use super::{ProbePlan, probe_plan, selectors};

    #[test]
    fn supported_root_counts_match_their_literal_allocation_table() -> Result<()> {
        let expected = [
            (1, 1, 1, 0, 0),
            (2, 1, 1, 1, 0),
            (3, 1, 1, 1, 1),
            (4, 2, 2, 2, 0),
            (64, 32, 32, 32, 0),
        ];
        for (roots, regions, instances, volumes, buckets) in expected {
            let plan = probe_plan(roots)?;
            let actual = (
                plan.regions.len(),
                plan.instance_roots,
                plan.volume_roots,
                plan.bucket_roots,
            );
            let next_expected = (regions, instances, volumes, buckets);
            ensure!(
                actual == next_expected,
                "probe plan differs from literal expectation for {roots} roots: expected {next_expected:?}, got {actual:?}"
            );
            let assigned = assigned_roots(&plan)?;
            ensure!(
                assigned.len() == usize::from(roots),
                "not every requested root has one supported operation"
            );
        }
        Ok(())
    }

    #[test]
    fn selectors_preserve_exact_supported_operations_and_reject_overflow() -> Result<()> {
        ensure!(
            selectors(2)?
                == vec![
                    "ec2:DescribeInstances".to_owned(),
                    "s3:ListBuckets".to_owned()
                ],
            "supported operation selectors changed"
        );
        ensure!(
            selectors(3).is_err(),
            "unsupported operation count was silently truncated"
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
