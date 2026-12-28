# web_search

Web search and page fetch for every agent and the SDK: one `SearchProvider`
port with Exa and Tavily adapters behind the `WebSearch`/`WebFetch` tools and
cognition's `POST /web/search` and `/web/fetch`. The service meters vendor
credits to the user (`UsageAmount::ProviderCredits`, pricing ids `exa` and `tavily`).
A new vendor also needs its `ai_pricing` row (a migration).
Check: `just rust-test -p web_search_core -p web_search_inbound -p web_search_outbound --features axum` (vendors mocked, no network). Layers: [`core`](core/AGENTS.md), [`inbound`](inbound/AGENTS.md), [`outbound`](outbound/AGENTS.md).

- Exa answers when `EXA_API_KEY` is set, Tavily otherwise. Exa reports dollars, so its credit is $0.001.
- Both keys are optional at startup so a missing secret can't stop a
  host; calls then fail with `web_search_not_configured`, returned as 404 so an
  unset key isn't a server error. Never log the key.
- Only the HTTP routes are rate limited; tool calls are bounded by agent turns.
- Usage is recorded for every answered call; when a vendor leaves the cost out, the adapter records the basic call's price.
- Code mode hides the tools (`covered_by_code_sdk`); agents there use the SDK.
