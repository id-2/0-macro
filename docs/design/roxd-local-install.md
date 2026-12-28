# Local installation of RoxD

Status: the services' catalog, the choice of modules, the gateway, the status
report and the `roxd local` commands are built (`crates/ai/local_services`,
`crates/ai/roxd/cli/src/local_services.rs`). The installer, published images
and the app's side are not; see [What is left](#what-is-left).

A person runs Rox's own services on their computer. Notes are always there,
every other module is loaded by choice, each service has its own address, one
can be stopped without the others, and it is always visible what works and why
something does not.

Not here: where a person's data lives and how it is synchronised
([Storage modes](#storage-modes)), and pairing the app with RoxD.

## Modules

| Module | Needs beyond the services of notes | All services together, right after the start |
| --- | --- | --- |
| `notes`, always loaded | | 3,350 MiB measured, 4,060 in the catalog |
| `tasks`, `projects`, `extensions` | nothing | the same |
| `search` | search indexer | + 30 MiB |
| `files` | object store, file intake, pictures | + 230 MiB |
| `agent` | vault, agent, agent editing, notifications | + 1,320 MiB |
| `mail` | vault, mail, people | + 250 MiB |
| `calendar` | vault, calendar, people | + 190 MiB |
| all nine | | 5,110 MiB measured, 5,830 in the catalog |

The additions are the catalog's rounded-up numbers. `roxd local plan` prints
the sum for the current choice and the question before `load` prints the new one.

Tasks, projects and extensions live in the same server as notes, so not loading
them saves no memory; it only hides them.

Notes alone still carry the search index (820 MiB) and the event log (560 MiB).
Nothing in notes uses them once everything runs. The document server refuses
to start without them: `services/document_storage_service/src/server.rs` ends
on a failed OpenSearch health check, and
`crates/notifications/notification/inbound/src/notification_consumer.rs` ends
without Kafka. Making those two checks non-fatal would take about 1,400 MiB
off the smallest installation.

## Services

`needs`: does not work without it. `starts with`: must answer while the
service starts and may stop later. Each of the 24 was stopped in turn on a
running stack while 20 actions of the app were repeated; the last column is
what failed. A test keeps the catalog free of cycles and unknown names.

| Service | Containers | Needs | Starts with | MiB | Offline | Without it |
| --- | --- | --- | --- | --- | --- | --- |
| `database` | postgres | | | 350 | yes | almost everything |
| `cache` | redis | | | 220 | yes | signing in |
| `queues` | localstack | | | 440 | yes | nothing while the rest runs |
| `events` | kafka | | | 560 | yes | search of new notes, agent sessions |
| `identity` | db, fusionauth | | | 640 | yes | signing in |
| `vault` | openbao | | | 110 | yes | nothing while the rest runs |
| `object-store` | minio | | | 140 | yes | uploading files |
| `search-index` | search | | | 820 | yes | search |
| `sign-in-mail` | mailpit | | | 20 | yes | sign-in codes |
| `gateway` | rox-gateway | | | 30 | yes | every address |
| `accounts` | authentication-service | database, cache, identity | queues, sign-in-mail | 130 | partly | signing in, chat messages |
| `documents` | document_storage_service | database | cache, queues, events, search-index, accounts | 290 | yes | notes, tasks, projects, files, search, chat, extensions |
| `live-text` | sync_service | | | 460 | yes | reading and editing the text of notes |
| `text-format` | lexical_service | | | 50 | yes | creating notes and tasks, agent sessions |
| `live-updates` | connection_gateway | cache | queues | 20 | yes | chat messages, agent sessions, live updates |
| `search-indexer` | search_processing_service | search-index, events, database, live-text, text-format | | 30 | yes | search of new notes; old ones are still found |
| `file-intake` | storage_events, storage_gate, document_upload_finalizer | object-store, documents | queues | 60 | yes | uploads stay unfinished |
| `pictures` | static_file_service, static_file_cdn | object-store | queues | 30 | yes | avatars and pictures |
| `links` | unfurl_service, image_proxy_service | | | 30 | no | previews of links |
| `people` | contacts_service | database | queues | 30 | yes | suggestions of people |
| `notifications` | notification_service | database | queues, events, cache | 40 | partly | notifications |
| `agent` | agent_harness_service | documents, live-updates, text-format, events | queues, vault | 210 | partly | agent sessions |
| `agent-editing` | ai_editing_worker | live-text | | 960 | partly | agents' edits, reading a note as Markdown through the API |
| `mail` | email_service, email_pubsub_workers | database | cache, queues, events, vault | 110 | no | mail |
| `calendar` | calendar_service | database | cache, queues, events, vault | 50 | partly | calendar |

"Partly" is never left alone: the report names what is missing, for example
"answers from a model that runs in the cloud".

## Installing

A set of services is a directory with a manifest, `~/.macrod/local/bundle/bundle.json`:

```json
{
  "schema": 1,
  "version": "2027.1.0",
  "project": "rox-local",
  "composeFiles": ["compose.yml"],
  "envFiles": ["local.env"],
  "projectDirectory": ".",
  "gateway": {
    "image": "caddy:2@sha256:…",
    "network": "rox-local_default",
    "httpsPort": 443,
    "httpPort": 80,
    "appDirectory": "app",
    "routesDirectory": "routes"
  },
  "dataFormats": { "database": "1416", "live-text": "wrangler-4.102" }
}
```

1. The installer checks for a program that runs Linux containers and answers
   `docker compose`. On macOS and Windows that means a virtual machine. Other
   programs fit behind the `ServiceRuntime` port without touching the rest.
2. It downloads the set, checks its signature, unpacks it into a versioned
   directory and points `bundle` at it. Secrets are generated on the computer.
   The published values of the development stack must never be used.
3. It asks which modules to load, with their memory, and runs `roxd local load`
   for each.
4. Only if the person wants `rox.local` addresses it shows the hosts lines and
   the certificate to trust, each as its own question with administrator
   rights. Without them everything works at `rox.localhost`.

**Update.** Unpack beside the old set, move the link, `roxd local up`. If the
new version writes a service's data in another format, `up` refuses before it
starts anything, until that data is copied and `roxd local accept-data
<service>` is run. The report keeps showing the format the data is in. This is
a real trap: a newer Wrangler rewrites a table of `live-text`, after which the
older one does not open it.

**Going back.** Point the link at the old set and run `up`. Safe while no data
format has changed; otherwise restore the copy first.

**Removing.** `roxd local down`, then remove the containers, the hosts lines
and the certificate. The volumes hold the person's notes, so they are deleted
only on a separate yes.

### Files

| Path in `~/.macrod` | Contents | Written by |
| --- | --- | --- |
| `local-modules.json` | loaded modules, services stopped by hand, on or off | `roxd local` |
| `local/bundle/` | the installed set, or a link to it | the installer |
| `local/data-formats.json` | the format each service's data last ran with | `roxd local` |
| `local/status/status.json` | the report below | `roxd local` |
| `local/status/index.html` | the status page | `roxd local` |
| `local/gateway/` | the gateway's configuration | `roxd local` |
| `local/lock` | held while a command changes something | `roxd local` |

## Addresses

| Address | What | Needs |
| --- | --- | --- |
| `https://rox.local` | the app, services under the same paths as on the site | hosts lines, trusted certificate |
| `https://<service>.rox.local` | one service, for example `documents.rox.local` | the same |
| `http://rox.localhost`, `http://<service>.rox.localhost` | the same without encryption | nothing |
| `services.` before either name, or `/services/` | the status page | |

- `.local` belongs to multicast DNS
  ([RFC 6762](https://datatracker.ietf.org/doc/html/rfc6762.html)), so without
  hosts lines the names would be asked of the whole network.
  `roxd local hosts` prints the lines and changes nothing. They include `::1`,
  because a missing IPv6 line makes some systems wait for the network first.
- Browsers resolve `*.localhost` to this computer and treat it as
  [secure](https://developer.mozilla.org/en-US/docs/Web/Security/Secure_contexts),
  so sign-in and storage work there without a certificate.
- Passkeys and signed file links are bound to a name. A person who starts at
  `rox.localhost` and moves to `rox.local` registers the passkey again.
- A service that is off answers `503` with
  `{"error":"service-off","service":"calendar"}`, so the app can say which one.

## Commands

| Command | Link |
| --- | --- |
| `roxd local status [--json]` | `rox:///services`, `rox:///services/<service>` |
| `roxd local start <service>`, `stop <service>` | `rox:///services/<service>/start`, `…/stop` |
| `roxd local load <module>`, `unload <module>` | `rox:///services/modules/<module>/load`, `…/unload` |
| `roxd local up`, `down`, `plan`, `watch`, `hosts`, `accept-data` | none |

Any page can open a link, so one that changes something is never carried out
at once. `roxd local open <link>` answers with a question that names what stops
working, and only `--confirmed` runs it. Links take no parameters; anything
unknown is refused, not guessed. `down` and `accept-data` have no link.

`up` keeps a service that was stopped by hand stopped. `stop` stops only the
named service. After `down`, `up` and `load` start every loaded module again,
`unload` leaves everything stopped, and `start` asks for `up` first.

## Status

`roxd local status --json` and `local/status/status.json` hold the same report.
`roxd local watch` renews it every 5 seconds.

```json
{
  "schema": 1,
  "checkedAt": 1798429517,
  "runtimeAnswers": true,
  "version": "2027.1.0",
  "modules": [
    {
      "name": "notes",
      "state": "limited",
      "reason": { "kind": "without", "losses": [{ "service": "links", "lost": "previews of links" }] },
      "worksOffline": { "level": "yes" }
    }
  ],
  "services": [
    {
      "name": "links",
      "state": "stopped",
      "reason": { "kind": "stopped-by-hand" },
      "version": "2027.1.0",
      "dataFormat": null,
      "worksOffline": { "level": "no", "limit": "previews of links and outside pictures" },
      "host": "links.rox.local"
    }
  ]
}
```

| State | Means |
| --- | --- |
| `available` | answers its check, and so does everything it needs |
| `limited` | works; `losses` names what does not |
| `starting` | not ready yet |
| `unavailable` | should work and does not |
| `stopped` | stopped by a person: one service, or everything with `down` |
| `not-chosen` | no loaded module uses it |
| `not-installed` | chosen, but not in the installed set |
| `unknown` | the program that runs the services does not answer |

| Reason | Means |
| --- | --- |
| `stopped-by-hand` | a command stopped it |
| `ended` | it ended on its own, with `code` |
| `restarting` | it keeps ending and starting |
| `not-answering` | it runs and fails its check |
| `needs` | it waits for `service` |
| `without` | it works with `losses` |
| `not-checked` | it runs and has no check of its own |

Readers treat a report older than 20 seconds as old and never show its states
as current. An unknown `schema` is read as `unknown`. `version` is the
installed set; after an update it runs from the next `up` on.

## Storage modes

Modes belong to an account and services to a computer, so the report has no
mode and `roxd local` reads none. The `mode` record beside an account's data
file is owned by the [storage modes design](roxd-modes.md); `worksOffline`, `dataFormat` and
`state` are what it reads from here.

## What was checked

On a Linux stand in the cloud with made-up data, at commit `fb0b6addbc`. The
20 actions are sign-in; creating, reading and editing notes (in two tabs, and
through the agents' editor); creating tasks and projects; lists of documents,
projects, extensions, mail, calendar, notifications and people; an upload with
its download; a chat message; live updates; search by name and by text; and an
agent session up to the point where it is ready for a question.

| Check | Result |
| --- | --- |
| Notes alone, from nothing | 13 containers answer in 28 s |
| All nine modules loaded one by one | each in 4 to 15 s, all `available` |
| 20 actions through `https://rox.local` | 20 of 20 |
| The same with the containers' way to the internet blocked | 20 of 20 |
| Everything stopped and started again without the internet | 44 s, 20 of 20 |
| `live-text` stopped by link | asks first; projects, files, extensions, mail, calendar, chat and agent sessions go on; `up` keeps it stopped; after `start` older notes read back whole |
| A service killed, another frozen | `unavailable` with the reason; the others go on |
| Watcher ended | the page says within 22 s that its data is old |
| Unknown host names and link forms, another page at the sign-in codes | refused |
| First `up` with nothing but the installed set | notes `available` after 31 s, the status page answers |

The first start without the internet failed until three Wrangler settings were
added (`WRANGLER_OFFLINE` in the catalog): `live-text` waited more than two
minutes for an update check and held everything after it.
`WRANGLER_HIDE_BANNER` is the one that skips the check. It is not in
Cloudflare's documentation, so check a cold start without the internet after
every Wrangler update.

Not checked: an answer from a model, macOS and Windows, a real installer, code in an agent's sandbox,
a real phone.

## Security

- The gateway listens on `127.0.0.1` only, has a read-only file system and no
  extra rights, and refuses other host names, so an outside page cannot reach
  the services by pointing its name at this computer.
- The development Compose files also publish ports of the database, the search
  index and others. The set for people must publish the gateway alone.
- Other users of the same computer can open the local addresses.
  `sign-in-mail` shows sign-in codes to them, so on a shared computer codes
  are no protection. The gateway refuses other pages there with `403`:
  Mailpit before 1.28.2 accepts WebSockets from any page
  ([CVE-2026-22689](https://osv.dev/vulnerability/CVE-2026-22689)). The
  development stack still has 1.20; the set for people needs a fixed one.
- `live-text` has a fixed list of origins. The gateway replaces the origin only
  for the installation's own page; any other keeps its own and is refused.
- Nothing trusts a certificate, edits the hosts file or changes a firewall by
  itself.

## What is left

1. Published, pinned images and a Compose set that publishes only the gateway.
   Where they are published and who signs them is open.
2. The installer with generated secrets, and `roxd local watch` as a part of
   the daemon.
3. The app: `rox:///services…` handed to `roxd local open` with a question
   (`apps/web/tauri/navigation_plugin/src/scheme.rs`), and a settings screen
   that reads the report. The app has no such screen yet.
4. The two start checks of the document server that keep the search index and
   the event log in the smallest installation.
5. Notes without any server on the desktop. Today only the native mobile app
   opens notes with nothing running.
