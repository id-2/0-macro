//! Who receives realtime Soup events outside Macro: nobody, the access of
//! [`SoupTopicEvent`].

use crate::models::SoupTopicEvent;
use rox_event_broker_core::access::EventAccess;

impl EventAccess for SoupTopicEvent {
    type PublicPayload = rox_event_broker_core::access::Unexposed;

    fn access(
        &self,
    ) -> Result<
        rox_event_broker_core::access::Access<'_, Self::PublicPayload>,
        rox_event_broker_core::access::AccessError,
    > {
        use rox_event_broker_core::access::Access;

        Ok(match self {
            Self::Updated(_) | Self::Deleted(_) => Access::Internal {
                reason: "per-user Soup cache patch protocol derived from public events",
            },
        })
    }
}
