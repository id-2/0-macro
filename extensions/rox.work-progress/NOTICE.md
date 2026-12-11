# Notices for `rox.work-progress`

`rox.work-progress` adapts parts of `@deepseek-ai/dsh-timeline` 0.2.3-alpha.4 from
https://github.com/deepseek-ai/deepseek-harness at commit `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`,
path `packages/experimental/timeline`.

| Rox file | Upstream file | Mode |
|---|---|---|
| `crates/extension_packages/src/work_progress/tree.rs`, `apps/web/src/extensions/rox.work-progress/model.ts` | `src/tasks.ts` (weighted progress) | ported, reduced |
| `crates/extension_packages/src/work_progress/periods.rs` | `src/periods.ts` | ported, reduced |
| `crates/extension_packages/src/work_progress/report.rs` | `src/reports.ts`, after kermanx/dsh-progress-check | rewritten |
| `crates/extension_packages/src/work_progress/tools.rs` | `src/tools.ts` | rewritten, 3 tools |
| `apps/web/src/extensions/rox.work-progress/views.tsx` | `src/client/*` (React) | rewritten in SolidJS |

Not reused: `icon.svg`, `docs/preview.svg`, the name "DeepSeek Harness". No d3 code is used, so the
ISC notices of d3-array, d3-time and internmap do not apply.

## MIT License (package)

Copyright (c) 2026 Magolor

## MIT License (repository)

Copyright (c) 2026 DeepSeek

## MIT License (scheduler and report format, kermanx/dsh-progress-check at 8e6928affbfcc494049159794f604a18abde0200)

Copyright (c) 2026 kermanx

## License text (identical for the three notices above)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
