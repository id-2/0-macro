# messenger_bot_core

Part of [`messenger_bot`](../AGENTS.md): the domain. `bot.rs` is the port one messenger
implements (`BotMessenger`) and the registry of those that are on (`Messengers`);
`service.rs` connects and disconnects, `provider.rs` serves added chats, `worker.rs`
has one round of each background job (the caller owns the loops). No I/O.
