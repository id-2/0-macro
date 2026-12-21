//! Contacts adapter for channel side effects.

use channels_core::ports::ChannelContactsDispatcher;
use contacts_core::ports::{ContactListIngress, ContactsIngress};
use rox_user_id::user_id::RoxUserIdStr;
use std::{collections::HashSet, sync::Arc};

/// Contacts ingress adapter.
pub struct ContactsChannelDispatcher<I> {
    ingress: Arc<I>,
}

impl<I> Clone for ContactsChannelDispatcher<I> {
    fn clone(&self) -> Self {
        Self {
            ingress: self.ingress.clone(),
        }
    }
}

impl<I> ContactsChannelDispatcher<I> {
    /// Create a contacts adapter.
    pub fn new(ingress: Arc<I>) -> Self {
        Self { ingress }
    }
}

impl<I> ChannelContactsDispatcher for ContactsChannelDispatcher<I>
where
    I: ContactsIngress + ContactListIngress,
{
    type Err = anyhow::Error;

    async fn enqueue_contacts(
        &self,
        users: HashSet<RoxUserIdStr<'static>>,
    ) -> Result<(), Self::Err> {
        self.ingress
            .enqueue_contacts(users)
            .await
            .map_err(|e| anyhow::anyhow!("{e:?}"))
    }

    async fn record_interactions(
        &self,
        users: Vec<RoxUserIdStr<'static>>,
        peers: Vec<RoxUserIdStr<'static>>,
    ) -> Result<(), Self::Err> {
        self.ingress
            .record_interactions(users, peers)
            .await
            .map_err(|e| anyhow::anyhow!("{e:?}"))
    }
}
