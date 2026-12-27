use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AcceptConnectionInvitation,
            AssociateAwsTrainingCertificationEmailDomain,
            CancelConnection,
            CancelConnectionInvitation,
            CancelProfileUpdateTask,
            CreateConnectionInvitation,
            CreatePartner,
            DisassociateAwsTrainingCertificationEmailDomain,
            PutAllianceLeadContact,
            PutProfileVisibility,
            RejectConnectionInvitation,
            SendEmailVerificationCode,
            StartProfileUpdateTask,
            StartQualificationsAssociationTask,
            StartQualificationsDisassociationTask,
            StartVerification,
            TagResource,
            UntagResource,
            UpdateConnectionPreferences
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            GetAllianceLeadContact,
            GetConnection,
            GetConnectionInvitation,
            GetConnectionPreferences,
            GetPartner,
            GetProfileUpdateTask,
            GetProfileVisibility,
            GetQualificationsAssociationDetails,
            GetQualificationsAssociationTask,
            GetQualificationsDisassociationTask,
            GetVerification,
            ListConnectionInvitations,
            ListConnections,
            ListPartners,
            ListTagsForResource
        ],
        "Partner account listing requires a catalog selection whose accepted value set is not pinned by this model; profile/contact bodies are not infrastructure inventory.",
    ),
];

define_overlay!("partnercentral-account", GROUPS, &[]);
