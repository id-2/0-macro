import {
  type RoxMentionLink,
  useMacroMentionLinkResolver,
} from '@components/app/split-layout/split-router/mention-links';
import { openDocument } from '@core/component/LexicalMarkdown/component/core/BlockLink';
import { openInNewSplitForMention } from '@core/util/openInNewSplit';
import ArrowUpRightIcon from '@icon/system/regular/arrow-up-right.svg';
import { isAccessiblePreviewItem, useItemPreview } from '@queries/preview';
import { stringToItemType } from '@service-storage/itemType';
import { createCallback } from '@solid-primitives/rootless';
import { Button } from '@ui';
import { Show } from 'solid-js';

/**
 * An item a run's code handed back, opening beside the run as a mention
 * does. A link the app can't open as an item opens in the browser.
 */
export function RoutineResultLink(props: { url: string }) {
  const resolve = useMacroMentionLinkResolver();
  return (
    <Show
      when={resolve?.(props.url)}
      fallback={
        <a
          href={props.url}
          target="_blank"
          rel="noopener noreferrer"
          class="inline-flex max-w-full items-center gap-0.5 text-sm text-ink underline-offset-2 hover:underline"
        >
          <span class="truncate">{props.url}</span>
          <ArrowUpRightIcon class="size-3 shrink-0" />
        </a>
      }
    >
      {(mention) => <ItemResult mention={mention()} url={props.url} />}
    </Show>
  );
}

/** The item by its name once its preview loads. */
function ItemResult(props: { mention: RoxMentionLink; url: string }) {
  const [preview] = useItemPreview(() => ({
    id: props.mention.id,
    type: stringToItemType(props.mention.block) ?? 'document',
  }));
  const name = () => {
    const current = preview();
    return isAccessiblePreviewItem(current) && current.name
      ? current.name
      : props.url;
  };
  const open = createCallback(() =>
    openDocument(
      props.mention.block,
      props.mention.id,
      props.mention.params,
      openInNewSplitForMention(false, true)
    )
  );
  return (
    <Button variant="secondary" size="xs" class="max-w-full" onClick={open}>
      <span class="truncate">{name()}</span>
      <ArrowUpRightIcon class="size-3 shrink-0" />
    </Button>
  );
}
