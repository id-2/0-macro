# Example projects (`/app/examples`)

## What it is

A read-only catalog of example projects by category. A card opens the example's
materials and links to the app section where a person does the same thing.

## Scope

- Owns: the catalog, its categories, and the examples' texts.
- Not here: reusable templates that create projects or tasks →
  `../project-templates`, `../task-templates`; the daily brief →
  `../daily-brief`; mail digests → `../email-view`. Examples show and link to
  these, never rebuild them.

## Gotchas

- `routes/routes.ts` loads `core/route.ts` at startup. Never import
  `core/catalog.ts` or `core/content/` there: the texts would join the startup
  bundle.
- To add an example, add its id and definition in `core/catalog.ts` and its texts
  in every file of `core/content/`; the types require both. A category without
  examples is not shown.
- Texts are fictional: roles instead of names, no real companies, customers, or
  addresses.
- `EXAMPLE_SECTION_PATHS` must name real app routes; `section-paths.test.tsx`
  checks them against the route table. A page inside a section goes in
  `EXAMPLE_SECTION_SEARCH`, by the section's own search namespace.

## Checks

- From `apps/web`: `just test src/features/examples`

## Related

- Docs: [`docs/agent-guide/examples.md`](../../../../../docs/agent-guide/examples.md)
