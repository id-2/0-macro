# daily_briefs

When a person's daily brief opens by itself, which sources it leaves out, and
the last day it opened. Served at `/user/daily-brief` by
authentication_service. Layers: [`core`](core/AGENTS.md), [`inbound`](inbound/AGENTS.md), [`outbound`](outbound/AGENTS.md).

## Gotchas

- The brief's content is not here. The web app builds it from reads that
  already apply the viewer's access (`apps/web/src/features/daily-brief`), so
  this family never sees another person's data.
- Source ids are the web app's. The server bounds them and stores the ones
  left out, so a source added later starts switched on.
- `shown` is claimed for a day, in the person's own time zone, by one caller:
  a second tab or device that asks for the same or an earlier day is told no.
- A day more than one away from the server's is refused, so a device with a
  wrong clock can't stop the brief from opening for months.
