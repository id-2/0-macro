# Canvas on a large scene

A page with the real canvas editor on a board of 3,000 nodes, and a script that
works on it with browser input, times it, and checks that nothing was lost. It
is a measurement to run by hand; CI does not run it and it has no pass limit.

The board (`scene.ts`) is the same on every run: 1,500 labelled boxes and
ellipses, 1,200 Markdown cards and 300 code blocks with Mermaid source, some of
them in groups, joined by connectors bound at both ends. The page mounts the
production editor, session persistence and Loro backend; the sync server is in
memory (`block-fig/browser-test/memory-sync.ts`), so no number here contains a
network.

From `apps/web`:

```sh
bunx vite build --config tests/engines/canvas-scale/vite.config.ts
bun tests/engines/canvas-scale/measure.ts --runs 3
```

`--chrome <path>` picks the browser, `--headed` shows it, `--nodes` changes the
size, `--out <file>` keeps every sample, and `--dist <folder>` measures another
build. To compare two versions, build each into its own folder and measure both
with one copy of `measure.ts`, one after the other on the same idle machine.

## What the numbers mean

- **Gestures** (pan, zoom, drag, area select, typing) send one input event for
  every frame of a 120 Hz screen. `fps` counts animation frames, `frameP95` is
  the 95th percentile between two of them, and `latencyP95` the time from an
  input event to the end of the next frame that follows it.
- **Overview** fits the whole board on screen, where text is too small to read;
  **working** is a scale of 0.5 with some fifty nodes on screen.
- **Steps** (open, drop, undo, start and finish editing, save, open again) run
  until the canvas has nothing left to draw and has painted it.
- **ok** after a run means that the items, their text, their order and the
  connectors' ends were the same on screen, on the server, and after opening
  the board again from the browser's own copy and from the server.

They see the page's main thread. Time the browser spends rasterizing after a
frame is handed over is not in them, and neither is a shape that appears a few
frames after the view reached it.
