# Example projects

`/app/examples` is a read-only catalog of ready-made example projects. Open it
from the rail's **More** menu, or **More views** on touch. It is hidden from the
rail until a person shows it in Customize sidebar.

- The catalog shows one card per example, category tabs with counts, and a
  search over titles, summaries, and material titles. The filter lives in the
  URL (`s0.examples.category`, `s0.examples.q`), so Back from an example returns
  to it. A search with no match offers **Show all examples**.
- `/app/examples/<id>` shows the example's materials (documents and task lists)
  on one page, and one button that opens the matching section: Tasks, Projects,
  Drive, Knowledge Base, Home's Brief tab, Mail, or Agents. An unknown id shows
  a message with a way back to the catalog.
- The materials ship with the web app: nothing is requested from the backend,
  and opening an example creates nothing in the workspace. Russian and English
  have their own texts; other languages show the English ones.

Cards carry `data-example="<id>"`. Ids are in
`apps/web/src/features/examples/core/catalog.ts`.
