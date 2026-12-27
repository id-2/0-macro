import { SettingsRowsSkeleton } from '@app/features/settings/components/settings-skeletons';
import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { type Accessor, type JSX, Match, Switch } from 'solid-js';
import type { Read } from '../context/bot-profile-context';

/** What stands in for a part that failed to load, with a way to try again. */
export function LoadFailed(props: { message?: string; onRetry: () => void }) {
  return (
    <div
      role="alert"
      class="flex flex-wrap items-center justify-between gap-3 py-2 text-sm text-ink-muted"
    >
      <span class="min-w-0">
        {props.message ?? t('botProfile.partLoadFailed')}
      </span>
      <Button variant="ghost" size="sm" onClick={() => props.onRetry()}>
        {t('common.retry')}
      </Button>
    </div>
  );
}

/** A part of the profile while it loads, after it failed, and with its data. */
export function Loaded<T>(props: {
  read: Read<T>;
  /** Names what loads, for a screen reader. */
  label: string;
  /** How many rows stand in while it loads. */
  rows?: number;
  control?: 'button' | 'toggle' | 'none';
  children: (data: Accessor<NonNullable<T>>) => JSX.Element;
}) {
  return (
    <Switch
      fallback={
        <SettingsRowsSkeleton
          label={props.label}
          count={props.rows ?? 2}
          control={props.control ?? 'none'}
        />
      }
    >
      <Match when={props.read.data()}>{(data) => props.children(data)}</Match>
      <Match when={props.read.status() === 'failed'}>
        <LoadFailed onRetry={() => props.read.retry()} />
      </Match>
    </Switch>
  );
}

/** One quiet line where a list has nothing in it. */
export function EmptyLine(props: { children: JSX.Element }) {
  return <p class="py-2 text-sm text-ink-muted">{props.children}</p>;
}
