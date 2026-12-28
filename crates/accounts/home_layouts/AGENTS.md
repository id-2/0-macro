# home_layouts

Which widgets Home shows, in what order and how wide. A layout belongs to a
person, to a team (its default) or to the whole installation (the owner's
default). Home uses the first one that exists in that order, then the web
app's built-in layout. Served at `/user/home-layout` and `/team/home-layout`
by authentication_service.

It also keeps each person's settings for the two configurable widgets, mail
(`mail-assistant`) and sessions (`session-review`), and what Home reports about
its widgets: `/user/home-widgets` and the AI tools `ReadHomeWidgets` and
`ConfigureHomeWidgets`. Layers: [`core`](core/AGENTS.md), [`inbound`](inbound/AGENTS.md), [`outbound`](outbound/AGENTS.md).

## Gotchas

- A default never overwrites a personal layout: it only fills in for people
  who have none. Deleting a personal layout returns the person to the default.
- Widget ids are the web app's. The server bounds them and does not know which
  exist, so an older client can keep a widget that a newer one renamed.
- There is no route that writes the installation default. The owner's settings
  write it through `outbound::pg_home_layouts_repo::replace_global_layout`,
  inside their own journaled transaction and after their own access check.
- Home always reports where its widgets are and whether they had data. How
  often actions are used and what is open beside Home are kept only after the
  person turns each on; turning one off deletes what it had collected.
- `ConfigureHomeWidgets` cannot turn remembering on: `tracking` is not in its
  input. Keep it that way, or an agent could widen what is recorded.
- A report carries kinds, app names and counts. `HomeSurfaceReport::validate`
  refuses anything that is not a short name, so no title or address gets in.
- A settings change is merged in the database (`||` per widget), so two devices
  changing different switches keep both.
