import { t } from '@app/lib/i18n';
import { Badge, Button } from '@ui';
import { For, Show } from 'solid-js';
import type { PermissionRow } from '../core/card-model';
import { pickText } from '../core/localized';

const STATUS_KEYS = {
  granted: 'extensions.permissionGranted',
  'not-granted': 'extensions.permissionNotGranted',
  revoked: 'extensions.permissionRevoked',
  denied: 'extensions.permissionDenied',
  pending: 'extensions.permissionPending',
} as const;

/**
 * Each row reads as "right, scope, reason, status" (S6). Revoke shows only on
 * a granted permission and only when the host passes `onRevoke`.
 */
export function PermissionList(props: {
  rows: PermissionRow[];
  language: string;
  packageName: string;
  onRevoke?: (capability: string) => void;
}) {
  return (
    <Show
      when={props.rows.length > 0}
      fallback={
        <p class="text-sm text-ink-muted">{t('extensions.noPermissions')}</p>
      }
    >
      <ul class="flex flex-col divide-y divide-edge-muted">
        <For each={props.rows}>
          {(row) => {
            const title = () => pickText(row.spec.title, props.language);
            return (
              <li
                class="flex flex-wrap items-start gap-3 py-2 touch:min-h-[44px]"
                data-capability={row.spec.capability}
              >
                <div class="min-w-0 flex-1">
                  <p class="text-sm font-medium text-ink">{title()}</p>
                  <p class="text-xs text-ink-muted">
                    {t('extensions.permissionScope', { scope: row.spec.scope })}
                  </p>
                  <p class="text-xs text-ink-muted">
                    {t('extensions.permissionReason', {
                      reason: pickText(row.spec.reason, props.language),
                    })}
                  </p>
                </div>
                <div class="flex flex-wrap shrink-0 items-center gap-2">
                  <Badge size="xs" variant="outline">
                    {row.spec.required
                      ? t('extensions.permissionRequired')
                      : t('extensions.permissionOptional')}
                  </Badge>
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
                      variant="ghost"
                      aria-label={t('extensions.permissionRevokeNamed', {
                        permission: title(),
                        name: props.packageName,
                      })}
                      onClick={() => props.onRevoke?.(row.spec.capability)}
                    >
                      {t('extensions.permissionRevoke')}
                    </Button>
                  </Show>
                </div>
              </li>
            );
          }}
        </For>
      </ul>
    </Show>
  );
}
