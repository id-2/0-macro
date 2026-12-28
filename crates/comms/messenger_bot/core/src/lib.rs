#![deny(missing_docs)]
//! External chats of messengers a person reaches through a bot of their own:
//! Telegram, MAX, VK Teams, Bitrix24, Lark. The person creates the bot at the
//! messenger, gives Macro its token and adds the bot to chats; Macro reads
//! the bot's events and sends as the bot. Nothing here speaks for a personal
//! account: no messenger above offers that officially.
//!
//! [`bot::BotMessenger`] is one messenger's API; [`service`] connects a bot
//! and lists its chats, [`provider`] serves its chats as external chats, and
//! [`worker`] reads events, sends and downloads.

pub mod bot;
pub mod models;
pub mod ports;
pub mod provider;
pub mod service;
pub mod signals;
pub mod worker;
