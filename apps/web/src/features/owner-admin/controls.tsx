import { createMemo, createSignal, For, Show } from 'solid-js';
import type { OwnerReason } from './client';
import { planName, REASON_LABELS } from './labels';
import {
  OwnerErrorView,
  OwnerLoading,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import { formatDateTime } from './present';

const REASONS = Object.entries(REASON_LABELS) as [OwnerReason, string][];

/** Why a change is made. The journal keeps the answer next to the change. */
export function ReasonSelect(props: {
  value: OwnerReason;
  onChange: (next: OwnerReason) => void;
}) {
  return (
    <label>
      Основание, попадёт в журнал
      <select
        aria-label="Основание команды"
        value={props.value}
        onChange={(event) => {
          const reason = REASONS.find(
            ([name]) => name === event.currentTarget.value
          );
          if (reason) props.onChange(reason[0]);
        }}
      >
        <For each={REASONS}>
          {([name, label]) => <option value={name}>{label}</option>}
        </For>
      </select>
    </label>
  );
}

/** Tiers an owner can grant by hand. Free is what remains without a grant. */
const GRANTABLE_PLANS = ['rox_pilot', 'premium', 'business', 'max'];

export function PlanSelect(props: {
  value: string;
  onChange: (next: string) => void;
}) {
  return (
    <label>
      Тариф
      <select
        aria-label="Тариф"
        value={props.value}
        onChange={(event) => props.onChange(event.currentTarget.value)}
      >
        <For each={GRANTABLE_PLANS}>
          {(tier) => <option value={tier}>{planName(tier)}</option>}
        </For>
      </select>
    </label>
  );
}

const pad = (value: number) => String(value).padStart(2, '0');

/** The browser's local time as a `datetime-local` field expects it. */
export function toLocalInput(date: Date): string {
  const day = `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
  return `${day}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** The instant a `datetime-local` value means, or `undefined` if incomplete. */
export function fromLocalInput(value: string): string | undefined {
  const date = new Date(value);
  return value && !Number.isNaN(date.getTime())
    ? date.toISOString()
    : undefined;
}

/** A date and time in the console's zone. The value is a local input string. */
export function MomentInput(props: {
  label: string;
  value: string;
  min?: string;
  onChange: (next: string) => void;
}) {
  const owner = useOwnerAdmin();
  return (
    <label>
      {props.label}, {owner.timezone()}
      <input
        type="datetime-local"
        aria-label={props.label}
        value={props.value}
        min={props.min}
        onInput={(event) => props.onChange(event.currentTarget.value)}
      />
      {/* The field itself follows the browser's language, not the console's. */}
      <Show when={fromLocalInput(props.value)}>
        {(at) => (
          <span class="owner-note">
            {formatDateTime(at(), owner.timezone())}
          </span>
        )}
      </Show>
    </label>
  );
}

/** Moves through a list the server returns page by page. */
export function Pager(props: {
  offset: number;
  size: number;
  shown: number;
  next: number | null | undefined;
  onChange: (offset: number) => void;
}) {
  return (
    <Show when={props.offset > 0 || typeof props.next === 'number'}>
      <nav aria-label="Страницы списка" class="owner-row-actions">
        <button
          type="button"
          class="owner-btn"
          disabled={props.offset === 0}
          onClick={() => props.onChange(Math.max(0, props.offset - props.size))}
        >
          Назад
        </button>
        <button
          type="button"
          class="owner-btn"
          disabled={typeof props.next !== 'number'}
          onClick={() => {
            if (typeof props.next === 'number') props.onChange(props.next);
          }}
        >
          Дальше
        </button>
        <span class="owner-note">
          Показаны {props.offset + 1} по {props.offset + props.shown}
        </span>
      </nav>
    </Show>
  );
}

type FoundAccount = {
  account_id: string;
  handle?: string | null;
  display_name?: string | null;
};

export function personName(person: {
  display_name?: string | null;
  handle?: string | null;
  username?: string | null;
}): string | undefined {
  const username = person.handle ?? person.username;
  const name = person.display_name;
  if (name && username && name !== username) return `${name} @${username}`;
  return name ?? (username ? `@${username}` : undefined);
}

/**
 * A display name with its username. Without either, the masked address or the
 * end of the ID keeps nameless rows of a list apart.
 */
export function PersonName(props: {
  person: Parameters<typeof personName>[0] & {
    account_id?: string | null;
    profiles?: Array<{ email_hint?: string | null; primary?: boolean }>;
  };
}) {
  const mark = () => {
    const profiles = props.person.profiles ?? [];
    const profile = profiles.find(({ primary }) => primary) ?? profiles[0];
    if (profile?.email_hint) return profile.email_hint;
    const id = props.person.account_id;
    return id ? `ID …${id.slice(-8)}` : undefined;
  };
  const username = () => props.person.handle ?? props.person.username;
  return (
    <Show
      when={props.person.display_name ?? username()}
      fallback={
        <>
          <span>Без имени</span>
          <Show when={mark()}>
            {(text) => <span class="owner-note"> · {text()}</span>}
          </Show>
        </>
      }
    >
      {(name) => (
        <>
          <span>{name()}</span>
          <Show when={username()}>
            <span class="owner-note"> @{username()}</span>
          </Show>
        </>
      )}
    </Show>
  );
}

/** Finds an account by name, username or address, so nobody types an id. */
export function AccountPicker(props: {
  label: string;
  value: string;
  onChange: (accountId: string) => void;
}) {
  const owner = useOwnerAdmin();
  const [text, setText] = createSignal('');
  const [asked, setAsked] = createSignal('');
  const [picked, setPicked] = createSignal<FoundAccount>();
  const found = useOwnerQuery<{ items: FoundAccount[] }>(
    () => (asked() ? `pick:${asked()}` : undefined),
    async (ctx) =>
      (await owner.client().readDomain(ctx, owner.csrf() ?? '', 'directory', {
        view: 'accounts',
        search: asked(),
        limit: 6,
      })) as { items: FoundAccount[] }
  );
  const chosen = createMemo(() =>
    picked()?.account_id === props.value ? picked() : undefined
  );
  const search = () => setAsked(text().trim());

  return (
    <div class="owner-stack">
      <label>
        {props.label}
        <span class="owner-row-actions owner-actions-inline">
          <input
            type="search"
            aria-label={props.label}
            placeholder="Имя, username или почта"
            value={text()}
            onInput={(event) => setText(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key !== 'Enter') return;
              event.preventDefault();
              search();
            }}
          />
          <button
            type="button"
            class="owner-btn"
            disabled={!text().trim()}
            onClick={search}
          >
            Найти
          </button>
        </span>
      </label>
      <Show when={chosen()}>
        {(person) => (
          <span>
            Выбран:{' '}
            <strong>{personName(person()) ?? person().account_id}</strong>
          </span>
        )}
      </Show>
      <Show when={found.loading()}>
        <OwnerLoading label="Ищу…" />
      </Show>
      <Show when={found.error()}>
        {(error) => <OwnerErrorView error={error()} onRetry={found.refetch} />}
      </Show>
      <Show when={!chosen() && found.data()}>
        {(page) => (
          <div class="owner-row-actions owner-actions-inline">
            <For
              each={page().items}
              fallback={<span class="owner-note">Никого не нашлось</span>}
            >
              {(person) => (
                <button
                  type="button"
                  class="owner-chip"
                  onClick={() => {
                    setPicked(person);
                    props.onChange(person.account_id);
                  }}
                >
                  {personName(person) ?? person.account_id}
                </button>
              )}
            </For>
          </div>
        )}
      </Show>
    </div>
  );
}
