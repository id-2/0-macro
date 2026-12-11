// Pure URL parsing, status mapping, and viewed-file helpers for rox.gitlab-merge-requests.
// Adapted from deepseek-ai/deepseek-harness (packages/experimental/forge-gitlab,
// commit da0d9842537f4ce472691d53ad9467eaa5a0b0a8, MIT, Copyright (c) 2026 DeepSeek).

import type { Host } from '@macro-inc/extension-sdk';

export type CheckState =
  | 'success'
  | 'failure'
  | 'neutral'
  | 'cancelled'
  | 'skipped'
  | 'pending';
export type ChecksRollup = 'none' | 'success' | 'failure' | 'pending';

export interface GitLabMrRef {
  readonly host: string;
  readonly owner: string;
  readonly name: string;
  readonly iid: number;
}

export interface PipelineCheck {
  readonly name: string;
  readonly state: CheckState;
  readonly stage: string | null;
}

export interface MergeRequestViewData {
  readonly ref: GitLabMrRef;
  readonly title: string;
  readonly sourceBranch: string;
  readonly targetBranch: string;
  readonly headSha: string;
  readonly checks: readonly PipelineCheck[];
  readonly checksRollup: ChecksRollup;
  readonly files: readonly { readonly path: string; readonly diff: string }[];
  readonly secretRefId: string;
}

const SEGMENT = /^[A-Za-z0-9_.-]+$/;

export function parseGitLabMrUrl(url: string): GitLabMrRef | null {
  const match =
    /^https?:\/\/([^/]+)\/(.+?)\/-\/merge_requests\/(\d+)(?:[/?#].*)?$/i.exec(
      url.trim()
    );
  if (!match) return null;
  const [, host = '', project = '', digits = ''] = match;
  const iid = Number(digits);
  if (!Number.isSafeInteger(iid) || iid <= 0) return null;
  const parts = project.split('/');
  if (
    parts.length < 2 ||
    !parts.every((p) => SEGMENT.test(p) && p !== '.' && p !== '..')
  ) {
    return null;
  }
  return {
    host: host.toLowerCase(),
    owner: parts.slice(0, -1).join('/'),
    name: parts[parts.length - 1] ?? '',
    iid,
  };
}

export function formatMrHeader(
  sourceBranch: string,
  targetBranch: string,
  iid: number
): string {
  return `${sourceBranch} → ${targetBranch} · !${iid}`;
}

export function mrScopeKey(ref: GitLabMrRef): string {
  return `gitlab-mr:${ref.host}/${ref.owner}/${ref.name}!${ref.iid}`;
}

export function mapJobState(
  status: string | null,
  allowFailure: boolean
): CheckState {
  switch (status) {
    case 'SUCCESS':
      return 'success';
    case 'FAILED':
      return allowFailure ? 'neutral' : 'failure';
    case 'CANCELED':
    case 'CANCELING':
      return 'cancelled';
    case 'SKIPPED':
      return 'skipped';
    case 'MANUAL':
      return allowFailure ? 'skipped' : 'pending';
    default:
      return 'pending';
  }
}

export function isOpaqueSecretRef(refId: string): boolean {
  return /^sec_[A-Za-z0-9_-]{4,120}$/.test(refId);
}

export async function clearGitLabData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: 'gitlab-mr:' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
}
