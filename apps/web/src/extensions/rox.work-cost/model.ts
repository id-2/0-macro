// Client model for `rox.work-cost` (B18): formatting currency/tariff/cache split,
// unpriced detection, and delete-data cleanup.

import type { Host } from '@macro-inc/extension-sdk';

export interface WorkCostReportView {
  readonly sessionId: string;
  readonly pricingVersion: number;
  readonly currency: string;
  readonly displayCurrency: string;
  readonly sessionTotalUsd: number;
  readonly familyTotalUsd: number;
  readonly familyTotalDisplay: number;
  readonly cacheSplit: { readonly readUsd: number; readonly writeUsd: number };
  readonly partial: boolean;
  readonly steps: readonly {
    readonly stepIndex: number;
    readonly costUsd: number;
    readonly unpricedCalls: number;
  }[];
  readonly children: readonly {
    readonly sessionId: string;
    readonly costUsd: number;
    readonly unpricedCalls: number;
  }[];
}

export async function loadWorkCostReport(
  host: Host,
  sessionId: string
): Promise<WorkCostReportView | undefined> {
  if (!host.permissions.has('sessions.read')) {
    throw Object.assign(new Error('permission_denied'), {
      code: 'permission_denied',
    });
  }
  const stored = await host.storage.get<WorkCostReportView>(
    `report/${sessionId}`
  );
  return stored?.value;
}

export async function deleteAllWorkCostData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
