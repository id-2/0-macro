# bots_core

The domain: models, ports and services. No I/O. Family guide: [`bots`](../AGENTS.md).

## Map

- `assignee_agents`: The agents a person may assign to a task or project, behind properties' `AgentAssignees` port.
- `browser_access`: Sites, logins and protected sites of a personal bot's browser.
- `browser_screens`: An open browser as its owner sees it: its screen, taking over, handing back, closing.
- `default_bot`: The personal bot every user starts with, its direct chat and its pin.
- `events`: Bot lifecycle event contracts.
- `lifecycle`: Pausing, resuming and deleting a personal bot, and the ports its work is stopped and cleaned up through.
- `models`: Bot domain models.
- `personal_settings`: What a personal bot's profile shows beside the agent itself.
- `ports`: Bot ports.
- `profile_fanout`: Pushes changed bot profiles to the people who see them.
- `proposals`: Changes to a personal bot that wait for its owner: the gate, stored proposals and answering them.
- `service`: Bot service.
- `tokens`: Bot token generation utilities.
