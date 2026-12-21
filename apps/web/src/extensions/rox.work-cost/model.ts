// Client model for `rox.work-cost` (B18): formatting currency/tariff/cache split,
// unpriced detection, child-session edge attribution, budget evaluation,
// chart projection, and delete-data cleanup.

import type { Host } from '@rox-one/extension-sdk';

export type BudgetAlertLevel = 'none' | 'near' | 'over';

export interface WorkCostBudgetStatus {
  readonly capUsd: number;
  readonly spentUsd: number;
  readonly ratio: number;
  readonly alert: BudgetAlertLevel;
}

export interface SessionEdgeView {
  readonly parentId: string;
  readonly childId: string;
}

export interface WorkCostCallView {
  readonly callId: string;
  readonly sessionId: string;
  readonly stepIndex: number;
  readonly model: string;
  readonly costUsd: number | null;
  readonly cacheReadUsd: number;
  readonly cacheWriteUsd: number;
  readonly unpriced: boolean;
  readonly unpricedReason?: string | null;
}

export interface WorkCostReportView {
  readonly sessionId: string;
  readonly pricingVersion: number;
  readonly currency: string;
  readonly displayCurrency: string;
  readonly exchangeRate?: number;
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
  readonly edges?: readonly SessionEdgeView[];
  readonly calls?: readonly WorkCostCallView[];
  readonly budget?: WorkCostBudgetStatus | null;
}

export interface AttributionRow {
  readonly sessionId: string;
  readonly isRoot: boolean;
  readonly parentIds: readonly string[];
  readonly costUsd: number;
  readonly sharePercent: number;
  readonly unpricedCalls: number;
}

export interface EvaluatedBudget {
  readonly capUsd: number;
  readonly spentUsd: number;
  readonly remainingUsd: number;
  readonly ratio: number;
  readonly percent: number;
  readonly alert: BudgetAlertLevel;
  readonly includesChildren: boolean;
}

export interface WorkCostChartData {
  readonly mark: 'bar' | 'pie';
  readonly config: {
    readonly x: string;
    readonly y: string[];
    readonly title: string;
  };
  readonly stack: boolean;
  readonly title: string;
  readonly scale: 'category';
  readonly categories: string[];
  readonly series: string[];
  readonly points: Array<{
    readonly x: string;
    readonly label: string;
    readonly series: string;
    readonly value: number | null;
    readonly tip: string;
  }>;
  readonly omitted: number;
}

export function formatMoney(amount: number): string {
  const safe = Number.isFinite(amount) ? amount : 0;
  if (safe > 0 && safe < 0.01) return safe.toFixed(4);
  return safe.toFixed(2);
}

export function convertCurrency(
  amountUsd: number,
  displayCurrency: string,
  exchangeRate: number
): { amount: number; currency: string; rate: number } {
  const currency = displayCurrency.toUpperCase();
  const safeRate =
    currency === 'USD' || !Number.isFinite(exchangeRate) || exchangeRate <= 0
      ? 1
      : exchangeRate;
  return {
    amount: amountUsd * safeRate,
    currency,
    rate: safeRate,
  };
}

/** Deduplicates child-session rows and resolves parent edge lineage safely. */
export function buildAttributionRows(
  report: WorkCostReportView
): AttributionRow[] {
  const parentsByChild = new Map<string, Set<string>>();
  for (const edge of report.edges ?? []) {
    let parents = parentsByChild.get(edge.childId);
    if (!parents) {
      parents = new Set<string>();
      parentsByChild.set(edge.childId, parents);
    }
    parents.add(edge.parentId);
  }

  const total = Math.max(0, report.familyTotalUsd);
  const share = (cost: number) =>
    total > 0 ? Math.round((cost / total) * 100) : 0;

  const dedupedChildren = new Map<
    string,
    { costUsd: number; unpricedCalls: number }
  >();
  for (const child of report.children) {
    if (child.sessionId === report.sessionId) continue;
    if (!dedupedChildren.has(child.sessionId)) {
      dedupedChildren.set(child.sessionId, {
        costUsd: child.costUsd,
        unpricedCalls: child.unpricedCalls,
      });
    }
  }

  const rootUnpriced = report.steps.reduce(
    (sum, step) => sum + step.unpricedCalls,
    0
  );
  const rows: AttributionRow[] = [
    {
      sessionId: report.sessionId,
      isRoot: true,
      parentIds: [],
      costUsd: report.sessionTotalUsd,
      sharePercent: share(report.sessionTotalUsd),
      unpricedCalls: rootUnpriced,
    },
  ];

  for (const [sessionId, child] of dedupedChildren.entries()) {
    const edgeParents = parentsByChild.get(sessionId);
    rows.push({
      sessionId,
      isRoot: false,
      parentIds: edgeParents ? [...edgeParents].sort() : [report.sessionId],
      costUsd: child.costUsd,
      sharePercent: share(child.costUsd),
      unpricedCalls: child.unpricedCalls,
    });
  }

  return rows;
}

export function evaluateBudget(
  report: WorkCostReportView,
  configuredCapUsd: number,
  includesChildren: boolean
): EvaluatedBudget | null {
  const cap =
    Number.isFinite(configuredCapUsd) && configuredCapUsd > 0
      ? configuredCapUsd
      : (report.budget?.capUsd ?? 0);
  if (!Number.isFinite(cap) || cap <= 0) return null;

  const spentUsd = includesChildren
    ? report.familyTotalUsd
    : report.sessionTotalUsd;
  const ratio = spentUsd / cap;
  const alert: BudgetAlertLevel =
    ratio >= 1 ? 'over' : ratio >= 0.8 ? 'near' : 'none';
  return {
    capUsd: cap,
    spentUsd,
    remainingUsd: Math.max(0, cap - spentUsd),
    ratio,
    percent: Math.round(ratio * 100),
    alert,
    includesChildren,
  };
}

export function buildStepChartData(
  report: WorkCostReportView,
  title: string,
  stepLabel: (index: number) => string
): WorkCostChartData | null {
  if (report.steps.length === 0) return null;
  const points = report.steps.map((step) => {
    const label = stepLabel(step.stepIndex);
    return {
      x: label,
      label,
      series: title,
      value: step.costUsd,
      tip: `${label}: ${formatMoney(step.costUsd)} ${report.currency}`,
    };
  });
  return {
    mark: 'bar',
    config: { x: 'step', y: ['cost'], title },
    stack: false,
    title,
    scale: 'category',
    categories: points.map((p) => p.label),
    series: [title],
    points,
    omitted: 0,
  };
}

export function buildAttributionChartData(
  rows: readonly AttributionRow[],
  currency: string,
  title: string
): WorkCostChartData | null {
  const positive = rows.filter((row) => row.costUsd > 0);
  if (positive.length === 0) return null;
  const points = positive.map((row) => ({
    x: row.sessionId,
    label: row.sessionId,
    series: title,
    value: row.costUsd,
    tip: `${row.sessionId}: ${formatMoney(row.costUsd)} ${currency} (${row.sharePercent}%)`,
  }));
  return {
    mark: 'pie',
    config: { x: 'session', y: ['cost'], title },
    stack: false,
    title,
    scale: 'category',
    categories: points.map((p) => p.label),
    series: [title],
    points,
    omitted: 0,
  };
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
  if (stored?.value) return stored.value;
  if (host.permissions.has('usage.read') && host.data?.sessions?.cost) {
    try {
      const live = await host.data.sessions.cost(sessionId, {
        includeChildren: true,
      });
      return {
        sessionId,
        pricingVersion: 0,
        currency: live.currency,
        displayCurrency: live.currency,
        sessionTotalUsd: live.total,
        familyTotalUsd: live.total,
        familyTotalDisplay: live.total,
        cacheSplit: { readUsd: 0, writeUsd: 0 },
        partial: live.rows === 0,
        steps: [],
        children: [],
      };
    } catch {
      return undefined;
    }
  }
  return undefined;
}

export async function deleteAllWorkCostData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
