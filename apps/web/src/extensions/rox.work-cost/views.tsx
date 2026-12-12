// SolidJS views for `rox.work-cost` (B18).

import type { ChatCardProps, ComponentProps } from '@rox-one/extension-sdk';
import { createResource, type JSX, onCleanup, Show } from 'solid-js';
import { loadWorkCostReport, type WorkCostReportView } from './model';

const listeners = new Set<() => void>();
export const subscribeWorkCost = (fn: () => void) => {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
};
export const notifyWorkCost = () => {
  for (const fn of listeners) fn();
};
export const clearWorkCostListeners = () => {
  listeners.clear();
};
export const workCostListenerCount = () => listeners.size;

const isReport = (v: unknown): v is WorkCostReportView =>
  typeof v === 'object' &&
  v !== null &&
  typeof (v as { pricingVersion?: unknown }).pricingVersion === 'number';

function formatUsd(amount: number): string {
  if (amount > 0 && amount < 0.01) return amount.toFixed(4);
  return amount.toFixed(2);
}

export function WorkCostPanel(props: ComponentProps): JSX.Element {
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  const [report, { refetch }] = createResource(sessionId, (id) =>
    loadWorkCostReport(props.host, id)
  );
  onCleanup(
    subscribeWorkCost(async () => {
      await refetch();
    })
  );

  return (
    <div class="flex flex-col gap-2 p-2" data-testid="work-cost-panel">
      <Show
        when={!report.error}
        fallback={<p>{props.host.ui.t('error_permission_denied')}</p>}
      >
        <Show
          when={report()}
          fallback={<p>{props.host.ui.t('help_overview')}</p>}
        >
          {(r) => (
            <div>
              <div>
                {props.host.ui.t('label_tariff_version', {
                  version: r().pricingVersion,
                })}
              </div>
              <div>
                {props.host.ui.t('label_session_total', {
                  amount: formatUsd(r().sessionTotalUsd),
                  currency: r().currency,
                })}
              </div>
              <div>
                {props.host.ui.t('label_family_total', {
                  amount: formatUsd(r().familyTotalUsd),
                  currency: r().currency,
                })}
              </div>
              <div>
                {props.host.ui.t('label_cache_split', {
                  read: formatUsd(r().cacheSplit.readUsd),
                  write: formatUsd(r().cacheSplit.writeUsd),
                  currency: r().currency,
                })}
              </div>
              <Show when={r().partial}>
                <div data-testid="work-cost-unpriced">
                  {props.host.ui.t('label_partial')}
                </div>
              </Show>
            </div>
          )}
        </Show>
      </Show>
    </div>
  );
}

export function WorkCostCard(props: ChatCardProps): JSX.Element {
  return (
    <Show when={isReport(props.result) ? props.result : undefined}>
      {(r) => (
        <div
          class="flex flex-col gap-1 rounded border p-2"
          data-testid="work-cost-card"
        >
          <span>
            {props.host.ui.t('label_tariff_version', {
              version: r().pricingVersion,
            })}
          </span>
          <span>
            {props.host.ui.t('label_family_total', {
              amount: formatUsd(r().familyTotalUsd),
              currency: r().currency,
            })}
          </span>
          <Show when={r().partial}>
            <span>{props.host.ui.t('label_unpriced')}</span>
          </Show>
        </div>
      )}
    </Show>
  );
}

export function WorkCostSettingsPage(props: ComponentProps): JSX.Element {
  return (
    <div data-testid="work-cost-settings">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>{props.host.ui.t('help_overview')}</p>
    </div>
  );
}
