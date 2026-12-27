import { t } from '@app/lib/i18n';
import { Badge, Button } from '@ui';
import { For, type JSX, Show } from 'solid-js';
import type { PermissionRow } from '../core/card-model';
import { pickText } from '../core/localized';
import {
  byReach,
  type PermissionReach,
  permissionReach,
} from '../core/permission-model';
import type { PermissionSpec } from '../core/types';
import { Disclosure } from './disclosure';
import { permissionName, reachLabel, scopeText } from './permission-text';

const STATUS_KEYS = {
  granted: 'extensions.permissionGranted',
  'not-granted': 'extensions.permissionNotGranted',
  revoked: 'extensions.permissionRevoked',
  denied: 'extensions.permissionDenied',
  pending: 'extensions.permissionPending',
} as const;

const REACH_CLASSES: Record<PermissionReach, string> = {
  unknown: 'bg-amber-bg text-ink',
  computer: 'bg-amber-bg text-ink',
  outside: 'bg-amber-bg text-ink',
  change: 'bg-blue-bg text-ink',
  read: 'bg-hover text-ink-muted',
};

/** One permission in words: what it allows, how far it reaches, where, and why. */
export function PermissionText(props: {
  spec: PermissionSpec;
  language: string;
  badges?: JSX.Element;
}) {
  const reach = () => permissionReach(props.spec.capability);
  const reason = () => pickText(props.spec.reason, props.language);
  return (
    <div class="min-w-0 flex-1 basis-60">
      <p class="text-sm font-medium text-ink wrap-anywhere">
        {permissionName(props.spec, props.language)}
      </p>
      <div class="my-1 flex flex-wrap items-center gap-1.5">
        <Badge size="xs" class={REACH_CLASSES[reach()]}>
          {reachLabel(reach())}
        </Badge>
        {props.badges}
      </div>
      <p class="text-xs text-ink-muted wrap-anywhere">
        {t('extensions.permissionScope', { scope: scopeText(props.spec) })}
      </p>
      <Show when={reason()}>
        <p class="text-xs text-ink-muted">
          {t('extensions.permissionReason', { reason: reason() })}
        </p>
      </Show>
      <Show when={reach() === 'unknown'}>
        <p class="text-xs text-ink">{t('extensions.reachUnknownHint')}</p>
      </Show>
    </div>
  );
}

/** The exact capability and scope of each permission, as the service has them. */
export function PermissionTechnicalDetails(props: { specs: PermissionSpec[] }) {
  return (
    <Disclosure summary={t('extensions.permissionTechnical')}>
      <table class="w-full text-left text-xs">
        <thead class="text-ink-muted">
          <tr>
            <th scope="col" class="py-1 pr-3 font-medium">
              {t('extensions.permissionColumnCapability')}
            </th>
            <th scope="col" class="py-1 font-medium">
              {t('extensions.permissionColumnScope')}
            </th>
          </tr>
        </thead>
        <tbody class="align-top font-mono text-ink">
          <For each={props.specs}>
            {(spec) => (
              <tr>
                <th scope="row" class="py-1 pr-3 font-normal">
                  {spec.capability}
                </th>
                <td class="py-1 wrap-anywhere">
                  {[spec.scope, ...(spec.scopeNames ?? [])].join(' ')}
                </td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </Disclosure>
  );
}

/**
 * Each row reads as "right, reach, scope, reason, status" (S6), weightiest
 * first. Revoke shows only on a granted permission and only when the host
 * passes `onRevoke`.
 */
export function PermissionList(props: {
  rows: PermissionRow[];
  language: string;
  packageName: string;
  onRevoke?: (capability: string) => void;
}) {
  const rows = () => byReach(props.rows, (row) => row.spec.capability);
  const weighty = () =>
    props.rows.filter((row) => permissionReach(row.spec.capability) !== 'read')
      .length;
  return (
    <Show
      when={props.rows.length > 0}
      fallback={
        <p class="text-sm text-ink-muted">{t('extensions.noPermissions')}</p>
      }
    >
      <p class="text-sm text-ink">
        {t('extensions.permissionsSummary', { count: props.rows.length })}
        <Show when={weighty() > 0}>
          {', '}
          {t('extensions.permissionsWeighty', { count: weighty() })}
        </Show>
      </p>
      <ul class="flex flex-col divide-y divide-divider">
        <For each={rows()}>
          {(row) => (
            <li
              class="flex flex-wrap items-start gap-3 py-3 touch:min-h-[44px]"
              data-capability={row.spec.capability}
            >
              <PermissionText
                spec={row.spec}
                language={props.language}
                badges={
                  <Badge size="xs" variant="outline">
                    {row.spec.required
                      ? t('extensions.permissionRequired')
                      : t('extensions.permissionOptional')}
                  </Badge>
                }
              />
              <div class="flex shrink-0 flex-wrap items-center gap-2">
                <Badge
                  size="xs"
                  variant={row.status === 'granted' ? 'success' : 'secondary'}
                  data-status={row.status}
                >
                  {t(STATUS_KEYS[row.status])}
                </Badge>
                <Show when={props.onRevoke && row.status === 'granted'}>
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    class="touch:h-11"
                    aria-label={t('extensions.permissionRevokeNamed', {
                      permission: permissionName(row.spec, props.language),
                      name: props.packageName,
                    })}
                    onClick={() => props.onRevoke?.(row.spec.capability)}
                  >
                    {t('extensions.permissionRevoke')}
                  </Button>
                </Show>
              </div>
            </li>
          )}
        </For>
      </ul>
      <PermissionTechnicalDetails specs={rows().map(({ spec }) => spec)} />
    </Show>
  );
}
