# Collaboration

Shared collaboration runtime used by the web app and non-browser workers.

- `@rox-one/collaboration/collab/*` contains the Loro manager, sync engine,
  awareness, snapshots, and write-ahead log. `account-copy.ts` opens one
  account's snapshot, log and tab channel for a document: the server credits an
  update to whoever sends it, so never key any of them by document alone.
- `@rox-one/collaboration/sync-service/*` contains the sync-service wire
  protocol and transport. Callers provide the environment-specific URL/token.
- `@rox-one/collaboration/websocket` contains the typed WebSocket runtime;
  deeper utilities are available through `websocket/*` subpaths. Use
  `withAutoConnect(false)` for session-owned sockets: construction and wake
  signals stay idle until `reconnect()`. `close()` stops retries; a subsequent
  reconnect resolves fresh credentials, discarding URLs from before the close,
  including closes during `UrlResolved` callbacks. Before a native socket exists,
  `readyState` reports CLOSED or CONNECTING, `bufferedAmount` is 0, and
  `extensions` is empty.

Browser authentication, sync HTTP endpoints, and document history UI remain in
`apps/web` because they depend on app state and browser policy.

The sync engine accepts captured editor states, so queued local writes must
finish before an unseen remote packet is imported. It waits for those writes
outside the document lock, then checks the queue again after acquiring it.
Native imports update the manager synchronously; the engine delivers that
state to the editor before yielding, so a later capture includes the remote
changes. A late state builder alone does not rebase an older captured state.
Stopped or replaced sessions discard their outstanding delivery callbacks.

Document load callers may pass `parentSpan` to the Loro manager and sync engine.
Seed and catch-up phases then retain their caller's trace across asynchronous
work. These components own their child phases and never end the supplied span.
Omitting context preserves independent instrumentation for non-view callers.

Browser health telemetry randomly samples 5% of engines. A sampled engine
reports up to four `collab.snapshot.export` observations, at least one minute
apart, with a coarse elapsed bucket and the outcome of the local Loro export.
Snapshot store and WAL latency are outside that measurement. At owner stop,
`collab.engine.window` reports the elapsed window, writable local Loro batches
per minute (including zero), and bucketed reconnect and running-reset counts.
The window includes reset time and covers engines whose owner calls stop.
WAL delivery can be diagnosed with the existing `wal.delivery_outage` signal,
which recovers after a server ACK and successful local delivery marking.
