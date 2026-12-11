//! The inbox a contact is known through, as the contacts crate records it.

use email_types::service::link::{Link, UserProvider};
use {contacts_core::models::list::InboxProvider, contacts_core::models::list::InboxSource};

#[cfg(test)]
pub(crate) mod recording;
#[cfg(test)]
mod test;

/// The contacts list an inbox of this provider fills, when backed by an
/// external connected inbox provider (`None` for first-party [`UserProvider::Rox`]).
pub fn inbox_provider(provider: UserProvider) -> Option<InboxProvider> {
    match provider {
        UserProvider::Gmail => Some(InboxProvider::Gmail),
        UserProvider::Outlook => Some(InboxProvider::Outlook),
        UserProvider::Imap => Some(InboxProvider::Imap),
        UserProvider::Rox => None,
    }
}

/// The source of contacts read from `link`: its owner's directory, under this
/// inbox, so the rows go when the inbox is disconnected.
pub fn inbox_source(link: &Link) -> Option<InboxSource> {
    inbox_provider(link.provider).map(|provider| InboxSource {
        owner: link.macro_id.clone(),
        link_id: link.id,
        provider,
    })
}
