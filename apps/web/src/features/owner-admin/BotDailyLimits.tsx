import { createMemo, createSignal, Show } from 'solid-js';
import { microsToInput, parseDollars } from '../usage/core/bot-limit';
import type {
  BotDailyLimitTarget,
  OwnerReason,
  TeamLimitsResponse,
} from './client';
import {
  type CommandDraft,
  CommandRunner,
  OwnerErrorView,
  OwnerLoading,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';

function dollars(micros: number): string {
  return `$${microsToInput(micros)}`;
}

/** One size of the bots' daily limit: its value, or none to take the size of
 *  the level above. */
export function BotDailyLimitForm(props: {
  /** Whom it is for, in the accusative: «для команды …». */
  whom: string;
  target: BotDailyLimitTarget;
  /** What is set now; null when nothing is. */
  micros: number | null;
  /** What holds while nothing is set here. */
  inherited: string;
  reason: OwnerReason;
  onApplied(): void;
}) {
  // Undefined follows what is set, so an applied change shows.
  const [typed, setTyped] = createSignal<string>();
  const text = () => typed() ?? microsToInput(props.micros);
  const micros = () => parseDollars(text());

  const draft = createMemo<CommandDraft>(() => {
    const next = micros();
    const problem = () => {
      if (next === undefined)
        return 'Введите сумму в долларах от 0 до 1 000 000';
      return next === props.micros ? 'Значение не изменилось' : undefined;
    };
    return {
      label:
        next === null && props.micros !== null
          ? `Убрать лимит ботов ${props.whom}`
          : `Задать лимит ботов ${props.whom}`,
      supported: problem() === undefined,
      unsupportedReason: problem(),
      command: {
        command_id: '',
        reason: props.reason,
        action: {
          kind: 'change',
          domain: 'team_limits',
          input: {
            action: 'set_bot_daily_limit',
            target: props.target,
            limit_micros: next ?? null,
          },
        },
      },
    };
  });

  return (
    <div class="owner-form">
      <label>
        Лимит ботов на человека, $ в день
        <input
          aria-label={`Лимит ботов ${props.whom}, $ в день`}
          inputmode="decimal"
          autocomplete="off"
          placeholder={props.inherited}
          value={text()}
          onInput={(event) => setTyped(event.currentTarget.value)}
        />
      </label>
      <div class="owner-note">
        {props.micros === null
          ? `Не задан: действует ${props.inherited}`
          : 'Пустое поле убирает это значение'}
      </div>
      <CommandRunner
        draft={draft}
        onApplied={() => {
          setTyped(undefined);
          props.onApplied();
        }}
      />
    </div>
  );
}

/** A person's id: what the console is given may be their address. */
function userIdOf(typed: string): string | undefined {
  const text = typed.trim().toLowerCase();
  if (!/^\S+@\S+$/.test(text)) return undefined;
  return text.includes('|') ? text : `macro|${text}`;
}

function UserLimit(props: { inherited: string; reason: OwnerReason }) {
  const owner = useOwnerAdmin();
  const [typed, setTyped] = createSignal('');
  const [userId, setUserId] = createSignal<string>();
  const result = useOwnerQuery<TeamLimitsResponse>(
    () => userId() && `bot_limit_user:${userId()}`,
    async (ctx) => {
      const page = await owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'team_limits', {
          bot_limit_user_id: userId(),
          limit: 1,
        });
      return page as TeamLimitsResponse;
    }
  );
  const user = () => result.data()?.bot_daily_limit?.user;

  return (
    <>
      <form
        class="owner-form"
        onSubmit={(event) => {
          event.preventDefault();
          setUserId(userIdOf(typed()));
        }}
      >
        <label>
          Почта или ID человека
          <input
            aria-label="Почта или ID человека"
            autocomplete="off"
            value={typed()}
            onInput={(event) => setTyped(event.currentTarget.value)}
          />
        </label>
        <div class="owner-row-actions">
          <button type="submit" class="owner-btn" disabled={!userIdOf(typed())}>
            Показать лимит
          </button>
        </div>
      </form>
      <Show when={result.loading()}>
        <OwnerLoading label="Читаю лимит человека…" />
      </Show>
      <Show when={result.error()}>
        {(error) => <OwnerErrorView error={error()} onRetry={result.refetch} />}
      </Show>
      <Show when={user()}>
        {(found) => (
          <BotDailyLimitForm
            whom={`для ${found().user_id}`}
            target={{ scope: 'user', user_id: found().user_id }}
            micros={found().limit_micros}
            inherited={props.inherited}
            reason={props.reason}
            onApplied={result.refetch}
          />
        )}
      </Show>
    </>
  );
}

/** The size of the bots' daily limit for everyone and for one person. A team's
 *  is on its card. */
export function BotDailyLimits(props: {
  limit: NonNullable<TeamLimitsResponse['bot_daily_limit']>;
  reason: OwnerReason;
  onApplied(): void;
}) {
  const everyone = () =>
    props.limit.platform_micros ?? props.limit.default_micros;

  return (
    <div class="owner-card" style={{ 'margin-bottom': '14px' }}>
      <h3 style={{ 'margin-top': '0' }}>Лимит «Боты» в день</h3>
      <p class="owner-note">
        Сколько фоновая работа всех ботов одного человека может потратить за
        сутки по UTC. Действует самый близкий размер: человека, его команды,
        общий. Сейчас для всех: {dollars(everyone())}.
      </p>
      <div
        class="owner-form-grid"
        style={{ display: 'grid', gap: '16px', 'margin-top': '12px' }}
      >
        <div>
          <strong>Для всех</strong>
          <BotDailyLimitForm
            whom="для всех"
            target={{ scope: 'platform' }}
            micros={props.limit.platform_micros}
            inherited={`${dollars(props.limit.default_micros)} по умолчанию`}
            reason={props.reason}
            onApplied={props.onApplied}
          />
        </div>
        <div>
          <strong>Для одного человека</strong>
          <UserLimit
            inherited="лимит команды или общий"
            reason={props.reason}
          />
        </div>
      </div>
    </div>
  );
}
