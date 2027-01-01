use super::policy;
use crate::overlay::{Identity, IdentityField, MemberPath, NameError};

reviewed_service! {
    "kinesis-video", vec![
        regional!(ListStreams => "StreamInfoList", arn("StreamARN"), policy::NEXT)?,
        regional!(ListSignalingChannels => "ChannelInfoList", arn("ChannelARN"), policy::NEXT)?,
        (
            "DescribeMappedResourceConfiguration",
            policy::bind(
                policy::listing(
                    "MappedResourceConfigurationList",
                    mapped_identity()?,
                    &policy::NEXT,
                    &["ARN", "Type"],
                )?,
                "StreamARN",
                "ListStreams",
                "StreamARN",
            )?,
        ),
    ];
    defer "Stream and signaling-channel metadata are approved with NextToken. Media/edge configuration, endpoint/capability discovery and tags need separate scoped review; video contents are not collected." => [
        DescribeEdgeConfiguration DescribeImageGenerationConfiguration DescribeMediaStorageConfiguration
        DescribeNotificationConfiguration DescribeSignalingChannel DescribeStream
        DescribeStreamStorageConfiguration GetDataEndpoint GetSignalingChannelEndpoint
        ListEdgeAgentConfigurations ListTagsForResource ListTagsForStream
    ];
    Mutating => [
        CreateSignalingChannel CreateStream DeleteEdgeConfiguration DeleteSignalingChannel DeleteStream
        StartEdgeConfigurationUpdate TagResource TagStream UntagResource UntagStream UpdateDataRetention
        UpdateImageGenerationConfiguration UpdateMediaStorageConfiguration
        UpdateNotificationConfiguration UpdateSignalingChannel UpdateStream
        UpdateStreamStorageConfiguration
    ];
}

fn mapped_identity() -> Result<Identity, NameError> {
    Ok(Identity::CorrelatedKey(vec![
        IdentityField::Request(MemberPath::new("StreamARN")?),
        IdentityField::Selected(MemberPath::new("Type")?),
        IdentityField::Selected(MemberPath::new("ARN")?),
    ]))
}
