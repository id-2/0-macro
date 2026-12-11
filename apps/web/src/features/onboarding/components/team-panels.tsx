import CheckIcon from '@icon/system/regular/check.svg';
import LinkIcon from '@icon/system/regular/link.svg';
import { Button } from '@ui';
import { For, Show } from 'solid-js';
import type { TeamInvite } from '../context/onboarding-context';
import { ContinueButton, SecondaryButton, SkipButton } from './controls';

/** Already on a team — auto-joined by domain, or just created/joined here. */
export function OnTeamPanel(props: {
  name: string;
  /** Teammates just emailed from this step; asks for a heads-up when > 0. */
  invited?: number;
  finishing: boolean;
  copyingLink: boolean;
  onCopyLink: () => void;
  onContinue: () => void;
}) {
  return (
    <div class="flex flex-col gap-3">
      <div class="flex flex-col items-center gap-2 py-4 text-center">
        <span class="flex size-10 items-center justify-center rounded-full bg-success-bg text-success">
          <CheckIcon class="size-5" />
        </span>
        <p class="text-sm font-medium text-ink">Вы в команде {props.name}</p>
        {/* Copy must stay true for auto-join, invite-accept, and the
            optimistic mid-create flash alike. */}
        <Show
          when={(props.invited ?? 0) > 0}
          fallback={
            <p class="max-w-xs text-xs text-ink-muted leading-snug">
              Команда создана — всё, что добавляют коллеги в Rox, доступно и
              вам.
            </p>
          }
        >
          <p class="max-w-xs text-xs text-ink-muted leading-snug">
            {props.invited === 1
              ? 'Приглашение отправлено. Предупредите коллегу: отправьте ему ссылку в Slack или сообщением, чтобы он проверил почту.'
              : `Приглашения отправлены ${props.invited} коллегам. Предупредите их: отправьте ссылку в Slack или сообщением, чтобы они проверили почту.`}
          </p>
        </Show>
      </div>
      <ContinueButton
        label={
          props.finishing ? 'Открываем рабочее пространство…' : 'Продолжить'
        }
        disabled={props.finishing}
        onClick={props.onContinue}
        secondary={
          <SecondaryButton
            label="Скопировать ссылку-приглашение"
            icon={<LinkIcon class="size-5 shrink-0" aria-hidden="true" />}
            disabled={props.copyingLink || props.finishing}
            onClick={props.onCopyLink}
          />
        }
      />
    </div>
  );
}

/** Pending team invites — join one and move on. */
export function InvitesPanel(props: {
  invites: readonly TeamInvite[];
  joining: boolean;
  onJoin: (inviteId: string) => void;
  onSkip: () => void;
}) {
  return (
    <div class="flex flex-col gap-3">
      <For each={props.invites}>
        {(invite) => (
          <div class="flex items-center gap-2.5 rounded-lg border border-edge bg-surface px-4 py-3 text-sm">
            <span class="min-w-0 truncate text-ink">
              {invite.invitedBy} invited you to their team
            </span>
            <Button
              variant="primary"
              size="sm"
              class="ml-auto shrink-0"
              disabled={props.joining}
              onClick={() => props.onJoin(invite.id)}
            >
              Join
            </Button>
          </div>
        )}
      </For>
      <SkipButton disabled={props.joining} onClick={props.onSkip} />
    </div>
  );
}

export function TeamStatus(props: { message: string }) {
  return (
    <p role="status" class="text-center text-sm text-ink-muted">
      {props.message}
    </p>
  );
}

export function TeamLoadError(props: { onRetry: () => void }) {
  return (
    <p role="alert" class="text-center text-sm text-ink-muted">
      Couldn't load your team.{' '}
      <button type="button" class="underline" onClick={props.onRetry}>
        Try again
      </button>
    </p>
  );
}
