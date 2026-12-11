import { t } from '@app/lib/i18n';
import { For, Show } from 'solid-js';
import { pickText } from '../core/localized';
import type { Plan } from '../core/types';
import { errorText } from './labels';

/** The service's plan in words. The client computes none of it. */
export function PlanSummary(props: { plan: Plan; language: string }) {
  const effect = () => props.plan.effect;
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
          <ul class="mt-1 flex flex-col gap-1" data-testid="plan-permissions">
            <For each={effect().permissionsAdded}>
              {(permission) => (
                <li class="flex flex-col">
                  <span class="text-ink">
                    {pickText(permission.title, props.language)}
                  </span>
                  <span class="text-ink-muted">
                    {t('extensions.permissionReason', {
                      reason: pickText(permission.reason, props.language),
                    })}
                  </span>
                </li>
              )}
            </For>
          </ul>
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
                <li>{pickText(permission.title, props.language)}</li>
              )}
            </For>
          </ul>
        </section>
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
