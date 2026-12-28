import { t } from '@app/lib/i18n';
import { StaticMarkdown } from '@core/component/LexicalMarkdown/component/core/StaticMarkdown';
import { unifiedListMarkdownTheme } from '@core/component/LexicalMarkdown/theme';
import { Skeleton } from '@ui';
import { Show } from 'solid-js';
import type { EntityDisplay } from '../context/activity-context';

/**
 * An activity row's entity reference rendered as a real document mention —
 * the same decorator the editor and notification rows use, with its hover
 * preview, access states, and click-to-open. Agent sessions and entity kinds
 * without a block mapping read as a plain icon + name chip.
 *
 * Takes the already-resolved display from the view so each row
 * subscribes to the entity's preview once. Must render under a
 * `<StaticMarkdownContext>` ancestor.
 */
export function EntityMention(props: {
  entityId: string;
  display: EntityDisplay;
}) {
  const mentionMarkdown = () => {
    const blockName = props.display.blockOrFileType();
    // A document mention would look a session up as a document.
    if (!blockName || blockName === 'agent') return undefined;
    return `<m-document-mention>${JSON.stringify({
      documentId: props.entityId,
      documentName: props.display.name(),
      blockName,
    })}</m-document-mention>`;
  };

  return (
    <Show
      when={!props.display.isLoading()}
      fallback={<Skeleton.Chip label={t('activity.loadingItem')} />}
    >
      <Show
        when={mentionMarkdown()}
        fallback={
          <span class="inline-flex min-w-0 max-w-full items-center gap-1.5 text-ink">
            <span class="flex shrink-0 items-center">
              {props.display.icon()}
            </span>
            <span class="truncate">{props.display.name()}</span>
          </span>
        }
      >
        {(markdown) => (
          <StaticMarkdown
            markdown={markdown()}
            theme={unifiedListMarkdownTheme}
            singleLine
          />
        )}
      </Show>
    </Show>
  );
}
