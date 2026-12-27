use super::policy;

reviewed_service! {
    "iotsecuretunneling", vec![regional!(ListTunnels => "tunnelSummaries", arn("tunnelArn"), policy::NEXT_LOWER)?];
    defer "Tunnel summaries omit source/destination access tokens and are approved. DescribeTunnel and other detail/capability paths are not approved; tunnel lifecycle mutations are denied." => [DescribeTunnel ListTagsForResource];
    Mutating => [
        CloseTunnel OpenTunnel RotateTunnelAccessToken TagResource UntagResource
    ];
}
