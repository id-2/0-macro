//! A contacts ingress that records what producers publish.

use rox_user_id::user_id::RoxUserIdStr;
use rootcause::Report;
use std::collections::HashSet;
use std::sync::Mutex;
use {
    contacts_core::models::list::InboxSource, contacts_core::models::messages::ContactConnection,
    contacts_core::ports::ContactListIngress, contacts_core::ports::ContactsIngress,
};

/// One call a producer made.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Recorded {
    Nodes(HashSet<RoxUserIdStr<'static>>),
    Connections(Vec<ContactConnection>),
    InboxContacts(InboxSource, Vec<RoxUserIdStr<'static>>),
    DirectoryChanged(Vec<RoxUserIdStr<'static>>, Vec<RoxUserIdStr<'static>>),
}

/// Records every call; `fail` makes each one fail instead.
#[derive(Default)]
pub(crate) struct RecordingContactLists {
    pub(crate) calls: Mutex<Vec<Recorded>>,
    pub(crate) fail: bool,
}

impl RecordingContactLists {
    pub(crate) fn failing() -> Self {
        Self {
            fail: true,
            ..Self::default()
        }
    }

    pub(crate) fn calls(&self) -> Vec<Recorded> {
        self.calls.lock().unwrap().clone()
    }

    fn record(&self, call: Recorded) -> Result<(), Report> {
        if self.fail {
            return Err(rootcause::report!("contacts queue unavailable"));
        }
        self.calls.lock().unwrap().push(call);
        Ok(())
    }
}

impl ContactsIngress for RecordingContactLists {
    async fn enqueue_contacts(
        &self,
        users: HashSet<RoxUserIdStr<'static>>,
    ) -> Result<(), Report> {
        self.record(Recorded::Nodes(users))
    }

    async fn enqueue_contact_connections(
        &self,
        connections: Vec<ContactConnection>,
    ) -> Result<(), Report> {
        self.record(Recorded::Connections(connections))
    }
}

impl ContactListIngress for RecordingContactLists {
    async fn record_interactions(
        &self,
        _: Vec<RoxUserIdStr<'static>>,
        _: Vec<RoxUserIdStr<'static>>,
    ) -> Result<(), Report> {
        Err(rootcause::report!("email never records interactions"))
    }

    async fn record_inbox_contacts(
        &self,
        inbox: InboxSource,
        contacts: Vec<RoxUserIdStr<'static>>,
    ) -> Result<(), Report> {
        self.record(Recorded::InboxContacts(inbox, contacts))
    }

    async fn directory_changed(
        &self,
        users: Vec<RoxUserIdStr<'static>>,
        changed: Vec<RoxUserIdStr<'static>>,
    ) -> Result<(), Report> {
        self.record(Recorded::DirectoryChanged(users, changed))
    }

    async fn user_deleted(&self, _: RoxUserIdStr<'static>) -> Result<(), Report> {
        Err(rootcause::report!("email never deletes users"))
    }
}
