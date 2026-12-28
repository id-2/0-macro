# team_usage

What each person on a team has used in the last 30 days: AI tokens, agent
sessions, routine runs, disk space, and which model accounts of their own they
connected. Served at `GET /team/usage` by authentication_service.
Layers: [`core`](core/AGENTS.md), [`inbound`](inbound/AGENTS.md), [`outbound`](outbound/AGENTS.md).

## Gotchas

- Admins and the owner get everyone on their own team; any other member gets
  only themselves. The service decides from the receipt, so a route can't widen it.
- Numbers only. Never add prompts, session names, file names, keys or account
  addresses: a connected model is reported as connected, nothing else.
- The team's included AI and credit balance belong to its payer and come from
  `GET /ai-billing/summary`. Don't work out money here.
- Calls an agent teammate makes are recorded under the person who created it.
