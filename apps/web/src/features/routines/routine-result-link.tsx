import { useMacroMentionLinkResolver } from '@components/app/split-layout/split-router/mention-links';
import { openDocument } from '@core/component/LexicalMarkdown/component/core/BlockLink';
import { openInNewSplitForMention } from '@core/util/openInNewSplit';
import ArrowUpRightIcon from '@icon/system/regular/arrow-up-right.svg';
import { isAccessiblePreviewItem, useItemPreview } from '@queries/preview';
import { stringToItemType } from '@service-storage/itemType';
import { createCallback } from '@solid-primitives/rootless';
import { Button } from '@ui';
import { Show } from 'solid-js';
import type { ResultLinks } from './context/routine-slots';

/**
 * Items a run's code handed back: links on this app's own hosts to an item
 * it opens, as a mention would. Anything else (another host, another scheme,
 * a page that isn't an item) isn't listed.
 */
export function createRoutineResultLinks(): ResultLinks {
  const resolve = useMacroMentionLinkResolver();
  return {
    isItem: (url) => resolve?.(url) !== undefined,
    Link: (props) => (
      <Show when={resolve?.(props.url)}>
        {(mention) => {
          const [preview] = useItemPreview(() => ({
            id: mention().id,
            type: stringToItemType(mention().block) ?? 'document',
          }));
          const name = () => {
            const current = preview();
            return isAccessiblePreviewItem(current) && current.name
              ? current.name
              : props.url;
          };
          const open = createCallback(() =>
            openDocument(
              mention().block,
              mention().id,
              mention().params,
              openInNewSplitForMention(false, true)
            )
          );
          return (
            <Button
              variant="secondary"
              size="xs"
              class="max-w-full"
              onClick={open}
            >
              <span class="truncate">{name()}</span>
              <ArrowUpRightIcon class="size-3 shrink-0" />
            </Button>
          );
        }}
      </Show>
    ),
  };
}
