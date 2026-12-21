//! Server module of `rox.read-aloud` (D22, current release 0.1.1).
//!
//! Reduces a single selected assistant message to visible speech segments and
//! drives start/stop TTS synthesis. Strictly isolates one target message ID:
//! neighboring messages, tool calls, reasoning blocks, fenced code blocks,
//! tables, images, HTML, math blocks, footnotes, and hidden metadata fields
//! are NEVER sent to the synthesizer.
//!
//! Adapted from `@deepseek-ai/dsh-read-aloud-bundle` (MIT, commit
//! `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notice: `extensions/rox.read-aloud/NOTICE`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
