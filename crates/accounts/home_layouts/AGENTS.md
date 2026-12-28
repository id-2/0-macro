# home_layouts

Which widgets Home shows, in what order and how wide. A layout belongs to a
person, to a team (its default) or to the whole installation (the owner's
default). Home uses the first one that exists in that order, then the web
app's built-in layout. Served at `/user/home-layout` and `/team/home-layout`
by authentication_service. Layers: [`core`](core/AGENTS.md), [`inbound`](inbound/AGENTS.md), [`outbound`](outbound/AGENTS.md).

## Gotchas

- A default never overwrites a personal layout: it only fills in for people
  who have none. Deleting a personal layout returns the person to the default.
- Widget ids are the web app's. The server bounds them and does not know which
  exist, so an older client can keep a widget that a newer one renamed.
- There is no route that writes the installation default. The owner's settings
  write it through `outbound::pg_home_layouts_repo::replace_global_layout`,
  inside their own journaled transaction and after their own access check.
