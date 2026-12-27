import {
  StaticMarkdown,
  StaticMarkdownContext,
} from '@core/component/LexicalMarkdown/component/core/StaticMarkdown';
import { createMemo } from 'solid-js';
import { splitSkillMarkdown } from '../core/skills-catalog';

/** Skill instructions as the app renders Markdown elsewhere, at a small size. */
export function SkillMarkdownPreview(props: {
  markdownBody: string;
  /** The title shown above, so a first heading that repeats it is left out. */
  title?: string;
}) {
  const body = createMemo(
    () => splitSkillMarkdown(props.markdownBody, props.title).body
  );

  return (
    <div class="max-w-[75ch] text-xs leading-relaxed text-ink">
      <StaticMarkdownContext lazy={false}>
        <StaticMarkdown
          markdown={body()}
          target="external"
          promptBlocks={false}
        />
      </StaticMarkdownContext>
    </div>
  );
}
