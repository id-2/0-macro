//! Server side of `rox.interactive-answers` (B06): the agent tool `present`,
//! model name `ext__rox_interactive_answers__present`.
//!
//! The model sends data, never code or HTML: a `dynamic_ui` view limited to
//! safe declarative widgets (`md`, `metric`, `table`, `progress`, `gauge`,
//! `callout`, `tabs`, `details`, `steps`, `code`, `diff`, `keyValue`, `badge`,
//! `divider`, `button`, `input`, `select`, `toggle`, `slider`, `image`,
//! `segmentedBar`, `sparkline`, `chart`, `choice` and `container`). The tool
//! decodes it with `dynamic_ui::decode_view`, applies the package's own limits
//! (size, widget count, nesting, Markdown without HTML, images or non-https
//! links, https-only images and links), and returns the decoded view for the
//! package's chat card plus its Markdown text version from
//! `dynamic_ui::view_to_markdown`.
//!
//! The tool is pure: the same call id and input give the same result, so a
//! repeated call has no second effect. It reads no host data and writes none;
//! the answer to a `choice` travels through the host's card answer path
//! (contract section 11), not through this module.
//!
//! Rewritten, not ported, from the ideas of bb-plugin-genui 0.3.2 by ComicBit
//! (Apache-2.0); see `extensions/rox.interactive-answers/NOTICE`.

mod impls;
mod markdown_policy;
#[cfg(test)]
mod test;
mod tool;

pub use impls::*;
