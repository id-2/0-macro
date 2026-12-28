#![deny(missing_docs)]
//! Adapters of [`messenger_bot_core`]: Postgres, KMS and the messengers'
//! bot APIs.

pub mod bitrix24;
pub mod http;
pub mod kms;
pub mod lark;
pub mod max;
mod media;
pub mod pg;
pub mod telegram;
pub mod vk_teams;
