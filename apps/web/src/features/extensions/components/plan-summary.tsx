import { t } from '@app/lib/i18n';
import { For, Show } from 'solid-js';
import { pickText } from '../core/localized';
import { byReach } from '../core/permission-model';
import type { Plan } from '../core/types';
import { errorText } from './labels';
import { PermissionTechnicalDetails, PermissionText } from './permission-list';
import { permissionName } from './permission-text';

/** `{ minutes, until }` of the plan's temporary enable, if it has one. */
export function temporaryEnable(
  plan: Plan,
  now: Date
): { minutes: number; until: string } | undefined {
  const ttl = plan.changes.find((change) => change.ttl !== undefined)?.ttl;
  if (ttl === undefined) return undefined;
  const until = new Date(now.getTime() + ttl * 1000);
  return {
    minutes: Math.ceil(ttl / 60),
    until: until.toLocaleTimeString(undefined, {
      hour: '2-digit',
      minute: '2-digit',
    }),
  };
}

/** The service's plan in words. The client computes none of it. */
export function PlanSummary(props: { plan: Plan; language: string }) {
  const effect = () => props.plan.effect;
  const added = () => byReach(effect().permissionsAdded, (p) => p.capability);
  return (
    <div class="flex flex-col gap-3 text-sm" data-testid="plan-summary">
      <For each={effect().blockedBy}>
        {(block) => (
          <p role="alert" class="text-failure">
            {t('extensions.planBlocked', {
              reason: block.message
                ? pickText(block.message, props.language)
                : errorText(block.code),
            })}
          </p>
        )}
      </For>
      <Show when={effect().newDependencies.length > 0}>
        <section>
          <h3 class="font-medium text-ink">
            {t('extensions.planNewDependencies')}
          </h3>
          <ul class="list-disc pl-5 text-ink-muted">
            <For each={effect().newDependencies}>{(id) => <li>{id}</li>}</For>
          </ul>
        </section>
      </Show>
      <Show when={effect().permissionsAdded.length > 0}>
        <section>
          <h3 class="font-medium text-ink">
            {t('extensions.planPermissionsAdded')}
          </h3>
          <Show when={effect().widens}>
            <p class="text-ink-muted">{t('extensions.planWidens')}</p>
          </Show>
          <ul
            class="mt-1 flex flex-col divide-y divide-divider"
            data-testid="plan-permissions"
          >
            <For each={added()}>
              {(permission) => (
                <li class="py-2">
                  <PermissionText spec={permission} language={props.language} />
                </li>
              )}
            </For>
          </ul>
          <PermissionTechnicalDetails specs={added()} />
        </section>
      </Show>
      <Show when={effect().permissionsRemoved.length > 0}>
        <section>
          <h3 class="font-medium text-ink">
            {t('extensions.planPermissionsRemoved')}
          </h3>
          <ul class="list-disc pl-5 text-ink-muted">
            <For each={effect().permissionsRemoved}>
              {(permission) => (
                <li>{permissionName(permission, props.language)}</li>
              )}
            </For>
          </ul>
        </section>
      </Show>
      <Show when={temporaryEnable(props.plan, new Date())}>
        {(temporary) => (
          <p class="text-ink" data-testid="plan-temporary">
            {t('extensions.planTemporary', temporary())}
          </p>
        )}
      </Show>
      <p class="text-ink-muted">{t('extensions.planAffectsSessions')}</p>
      <Show when={effect().agentsAffected > 0}>
        <p class="text-ink-muted">
          {t('extensions.planAffectsAgents', {
            count: effect().agentsAffected,
          })}
        </p>
      </Show>
      <p class="text-ink-muted">
        {effect().restart === 'pending'
          ? t('extensions.planRestartRequired')
          : t('extensions.planNoRestart')}
      </p>
      <Show when={effect().dataKept}>
        <p class="text-ink-muted">{t('extensions.planDataKept')}</p>
      </Show>
    </div>
  );
}
