import type { JSX } from 'solid-js';
import { createUniqueId, For, Match, Show, Switch } from 'solid-js';
import {
  type CommandDraft,
  CommandRunner,
  OwnerErrorView,
  OwnerLoading,
  type OwnerQueryResult,
  useOwnerAdmin,
  useOwnerQuery,
} from '../OwnerAdmin';
import type { FeedReads } from './model';

/** Reads one `view` of the feed; `query` is undefined while there is none. */
export function useFeedRead<View extends keyof FeedReads>(
  view: View,
  query: () => Record<string, unknown> | undefined
): OwnerQueryResult<FeedReads[View]> {
  const owner = useOwnerAdmin();
  return useOwnerQuery(
    () => {
      const input = query();
      return input && `feed:${view}:${JSON.stringify(input)}`;
    },
    async (ctx) => {
      const answer = await owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'feed', { view, ...query() });
      owner.setFreshness(`лента от ${new Date().toLocaleTimeString('ru-RU')}`);
      return answer as FeedReads[View];
    }
  );
}

/** Tells a list that is loading, failed or arrived apart. */
export function ReadState<T>(props: {
  result: OwnerQueryResult<T>;
  label: string;
  children: JSX.Element;
}) {
  return (
    <Switch>
      <Match when={props.result.error()}>
        {(error) => (
          <OwnerErrorView error={error()} onRetry={props.result.refetch} />
        )}
      </Match>
      <Match when={props.result.data() === undefined}>
        <OwnerLoading label={props.label} />
      </Match>
      <Match when={true}>{props.children}</Match>
    </Switch>
  );
}

/** What the feed screens share: say what was done after a reload. */
export type OnDone = (message: string) => void;

/**
 * A command button. The list is read again after it applies, which clears the
 * button's own receipt, so the result is also said by the screen.
 */
export function FeedAction(props: {
  draft: CommandDraft;
  done: string;
  onDone: OnDone;
}) {
  return (
    <CommandRunner
      compact
      draft={() => props.draft}
      onApplied={() => props.onDone(props.done)}
    />
  );
}

export function TextField(props: {
  label: string;
  value: string;
  onInput: (value: string) => void;
  type?: 'text' | 'url' | 'number';
  hint?: string;
  rows?: number;
  disabled?: boolean;
}) {
  const onInput = (
    event: InputEvent & {
      currentTarget: HTMLInputElement | HTMLTextAreaElement;
    }
  ) => props.onInput(event.currentTarget.value);
  const hintId = createUniqueId();
  const describedBy = () => (props.hint ? hintId : undefined);
  return (
    <div>
      <label>
        {props.label}
        <Show
          when={props.rows}
          fallback={
            <input
              type={props.type ?? 'text'}
              value={props.value}
              disabled={props.disabled}
              aria-describedby={describedBy()}
              onInput={onInput}
            />
          }
        >
          {(rows) => (
            <textarea
              rows={rows()}
              value={props.value}
              aria-describedby={describedBy()}
              onInput={onInput}
            />
          )}
        </Show>
      </label>
      <Show when={props.hint}>
        <div id={hintId} class="owner-note">
          {props.hint}
        </div>
      </Show>
    </div>
  );
}

export function CheckField(props: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label class="owner-inline-check">
      <input
        type="checkbox"
        checked={props.checked}
        onChange={(event) => props.onChange(event.currentTarget.checked)}
      />
      {props.label}
    </label>
  );
}

/** A choice from fixed values; an empty first option means "any" or "none". */
export function ChoiceField(props: {
  label: string;
  value: string;
  options: readonly (readonly [value: string, label: string])[];
  onChange: (value: string) => void;
}) {
  return (
    <label>
      {props.label}
      <select
        value={props.value}
        onChange={(event) => props.onChange(event.currentTarget.value)}
      >
        <For each={props.options}>
          {([value, label]) => (
            <option value={value} selected={value === props.value}>
              {label}
            </option>
          )}
        </For>
      </select>
    </label>
  );
}
