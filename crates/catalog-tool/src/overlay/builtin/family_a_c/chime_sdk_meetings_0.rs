use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "BatchCreateAttendee",
            &["MeetingId", "Attendees"],
            "Creates up to 100 attendees for an active Amazon Chime SDK meeting. For more information about the Amazon Chime SDK, see Using the Amazon Chime SDK in the Amazon Chime Developer Guide .",
        ),
        reviewed_missing_binding(
            "BatchUpdateAttendeeCapabilitiesExcept",
            &["MeetingId", "ExcludedAttendeeIds", "Capabilities"],
            "Updates AttendeeCapabilities except the capabilities listed in an ExcludedAttendeeIds table. You use the capabilities with a set of values that control what the capabilities can do, such as SendReceive data. For more information…",
        ),
        reviewed_missing_binding(
            "CreateAttendee",
            &["MeetingId", "ExternalUserId"],
            "Creates a new attendee for an active Amazon Chime SDK meeting. For more information about the Amazon Chime SDK, see Using the Amazon Chime SDK in the Amazon Chime Developer Guide .",
        ),
        reviewed_missing_binding(
            "CreateMeeting",
            &["ClientRequestToken", "MediaRegion", "ExternalMeetingId"],
            "Creates a new Amazon Chime SDK meeting in the specified media Region with no initial attendees. For more information about specifying media Regions, see Available Regions and Using meeting Regions , both in the Amazon Chime SDK…",
        ),
        reviewed_missing_binding(
            "CreateMeetingWithAttendees",
            &[
                "ClientRequestToken",
                "MediaRegion",
                "ExternalMeetingId",
                "Attendees",
            ],
            "Creates a new Amazon Chime SDK meeting in the specified media Region, with attendees. For more information about specifying media Regions, see Available Regions and Using meeting Regions , both in the Amazon Chime SDK Developer…",
        ),
        reviewed_missing_binding(
            "DeleteAttendee",
            &["MeetingId", "AttendeeId"],
            "Deletes an attendee from the specified Amazon Chime SDK meeting and deletes their JoinToken . Attendees are automatically deleted when a Amazon Chime SDK meeting is deleted. For more information about the Amazon Chime SDK, see…",
        ),
        reviewed_missing_binding(
            "DeleteMeeting",
            &["MeetingId"],
            "Deletes the specified Amazon Chime SDK meeting. The operation deletes all attendees, disconnects all clients, and prevents new clients from joining the meeting. For more information about the Amazon Chime SDK, see Using the…",
        ),
        reviewed_missing_binding(
            "GetAttendee",
            &["MeetingId", "AttendeeId"],
            "Gets the Amazon Chime SDK attendee details for a specified meeting ID and attendee ID. For more information about the Amazon Chime SDK, see Using the Amazon Chime SDK in the Amazon Chime Developer Guide .",
        ),
        reviewed_missing_binding(
            "GetMeeting",
            &["MeetingId"],
            "Gets the Amazon Chime SDK meeting details for the specified meeting ID. For more information about the Amazon Chime SDK, see Using the Amazon Chime SDK in the Amazon Chime Developer Guide .",
        ),
        ("ListAttendees", denied(DenyReason::Secret)),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceARN"],
            "Returns a list of the tags available for the specified resource.",
        ),
        reviewed_missing_binding(
            "StartMeetingTranscription",
            &["MeetingId", "TranscriptionConfiguration"],
            "Starts transcription for the specified meetingId . For more information, refer to Using Amazon Chime SDK live transcription in the Amazon Chime SDK Developer Guide . If you specify an invalid configuration, a TranscriptFailed…",
        ),
        reviewed_missing_binding(
            "StopMeetingTranscription",
            &["MeetingId"],
            "Stops transcription for the specified meetingId . For more information, refer to Using Amazon Chime SDK live transcription in the Amazon Chime SDK Developer Guide . By default, Amazon Transcribe may use and store audio content…",
        ),
        (
            "TagResource",
            deferred_missing_binding(&["ResourceARN", "Tags"], "The resource that supports tags."),
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ResourceARN", "TagKeys"],
            "Removes the specified tags from the specified resources. When you specify a tag key, the action removes both that key and its associated value. The operation succeeds even if you attempt to remove tags from a resource that were…",
        ),
        reviewed_missing_binding(
            "UpdateAttendeeCapabilities",
            &["MeetingId", "AttendeeId", "Capabilities"],
            "The capabilities that you want to update. You use the capabilities with a set of values that control what the capabilities can do, such as SendReceive data. For more information about those values, see . When using capabilities,…",
        ),
    ])
}
