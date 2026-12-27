import { t } from '@app/lib/i18n';
import PuzzlePieceIcon from '@icon/system/regular/puzzle-piece.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import UserIcon from '@icon/system/regular/user.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import type { SkillScopeKind } from '@service-storage/skills';
import { cn } from '@ui';
import type { Component } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { match } from 'ts-pattern';

export function scopeLabel(scopeKind: SkillScopeKind): string {
  return match(scopeKind)
    .with('system', () => t('skills.scopeSystem'))
    .with('personal', () => t('skills.scopePersonal'))
    .with('team', () => t('skills.scopeTeam'))
    .with('extension', () => t('skills.scopeExtension'))
    .exhaustive();
}

/** What a scope means for the person reading, in a sentence. */
export function scopeExplanation(scopeKind: SkillScopeKind): string {
  return match(scopeKind)
    .with('system', () => t('skills.explainSystem'))
    .with('personal', () => t('skills.explainPersonal'))
    .with('team', () => t('skills.explainTeam'))
    .with('extension', () => t('skills.explainExtension'))
    .exhaustive();
}

type ScopeLook = {
  icon: Component<{ class?: string }>;
  tile: string;
};

function scopeLook(scopeKind: SkillScopeKind): ScopeLook {
  return match(scopeKind)
    .with('system', () => ({
      icon: SparkleIcon,
      tile: 'bg-amber-bg text-amber-ink',
    }))
    .with('personal', () => ({
      icon: UserIcon,
      tile: 'bg-blue-bg text-blue-ink',
    }))
    .with('team', () => ({
      icon: UsersIcon,
      tile: 'bg-teal-bg text-teal-ink',
    }))
    .with('extension', () => ({
      icon: PuzzlePieceIcon,
      tile: 'bg-pink-bg text-pink-ink',
    }))
    .exhaustive();
}

/** The tile that marks where a skill comes from; the label beside it says it. */
export function ScopeIcon(props: { scopeKind: SkillScopeKind }) {
  const look = () => scopeLook(props.scopeKind);
  return (
    <span
      aria-hidden="true"
      class={cn(
        'flex size-7 shrink-0 items-center justify-center rounded-lg',
        look().tile
      )}
    >
      <Dynamic component={look().icon} class="size-4" />
    </span>
  );
}

export function ScopeLabel(props: { scopeKind: SkillScopeKind }) {
  return <span class="font-medium">{scopeLabel(props.scopeKind)}</span>;
}
