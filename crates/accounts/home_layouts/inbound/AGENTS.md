# home_layouts_inbound

The inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core. Family guide: [`home_layouts`](../AGENTS.md).

## Map

- `axum_router`: Axum routers for the personal and team Home layout endpoints.
- `toolset`: AI tools that read and change the person's own widget settings.
- `widgets_router`: Axum router for the widget settings and surface reports.
