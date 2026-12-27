use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AcceptConnectionInvitation",
            "AssociateAwsTrainingCertificationEmailDomain",
            "CancelConnection",
            "CancelConnectionInvitation",
            "CancelProfileUpdateTask",
            "CreateConnectionInvitation",
            "CreatePartner",
            "DisassociateAwsTrainingCertificationEmailDomain",
            "PutAllianceLeadContact",
            "PutProfileVisibility",
            "RejectConnectionInvitation",
            "SendEmailVerificationCode",
            "StartProfileUpdateTask",
            "StartQualificationsAssociationTask",
            "StartQualificationsDisassociationTask",
            "StartVerification",
            "TagResource",
            "UntagResource",
            "UpdateConnectionPreferences",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "GetAllianceLeadContact",
            "GetConnection",
            "GetConnectionInvitation",
            "GetConnectionPreferences",
            "GetPartner",
            "GetProfileUpdateTask",
            "GetProfileVisibility",
            "GetQualificationsAssociationDetails",
            "GetQualificationsAssociationTask",
            "GetQualificationsDisassociationTask",
            "GetVerification",
            "ListConnectionInvitations",
            "ListConnections",
            "ListPartners",
            "ListTagsForResource",
        ],
        "Partner account listing requires a catalog selection whose accepted value set is not pinned by this model; profile/contact bodies are not infrastructure inventory.",
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("partnercentral-account", GROUPS, &[])
}
