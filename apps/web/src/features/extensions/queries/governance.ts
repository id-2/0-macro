/**
 * HTTP helpers for Wave 0 governance v2 endpoints (U14, U19, U20, U26) and
 * safe CSS custom property application for validated extension themes.
 */

import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import {
  EXTENSIONS_CSRF_HEADER,
  type ExtensionApiError,
  errorFromResponse,
} from '@queries/extensions/client';
import { err, ok, type Result } from 'neverthrow';
import type {
  ActiveTheme,
  ContributionToggle,
  ExtensionPack,
  SlotHolderEntry,
} from '../core/types';

type GovernanceMethod = 'GET' | 'POST' | 'PUT';

async function requestGovernance<T extends object | null>(
  method: GovernanceMethod,
  path: string,
  body?: object
): Promise<Result<T, ExtensionApiError>> {
  let failure: ExtensionApiError | undefined;
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
  };
  if (method !== 'GET') headers[EXTENSIONS_CSRF_HEADER] = '1';
  const result = await fetchWithToken<T, string>(
    `${SERVER_HOSTS['document-storage-service']}/extensions${path}`,
    {
      method,
      headers,
      body: body ? JSON.stringify(body) : undefined,
      retry: { maxTries: 1 },
      errorResponseHandler: async (response) => {
        failure = await errorFromResponse(response);
        return { code: failure.code, message: failure.code };
      },
    }
  );
  if (result.isErr()) return err(failure ?? { code: 'unreachable' });
  return ok(result.value);
}

export function fetchSlotHolders(profileId: string) {
  return requestGovernance<SlotHolderEntry[]>(
    'GET',
    `/profiles/${encodeURIComponent(profileId)}/slot-holders`
  );
}

export function saveSlotHolder(
  profileId: string,
  slotId: string,
  qualifier: string,
  choice: string
) {
  return requestGovernance<SlotHolderEntry>(
    'PUT',
    `/profiles/${encodeURIComponent(profileId)}/slot-holders`,
    { slotId, qualifier, choice }
  );
}

export function fetchPacks() {
  return requestGovernance<ExtensionPack[]>('GET', '/packs');
}

export function planPackInstall(profileId: string, packId: string) {
  return requestGovernance<{
    packId: string;
    steps: { packageId: string; kind: string }[];
    rollbackSteps: { packageId: string; kind: string }[];
    missingPackages: string[];
    alreadyInstalled: string[];
  }>('POST', `/profiles/${encodeURIComponent(profileId)}/packs/plan`, {
    packId,
  });
}

export function fetchActiveTheme(profileId: string) {
  return requestGovernance<ActiveTheme | null>(
    'GET',
    `/profiles/${encodeURIComponent(profileId)}/theme`
  );
}

export function saveActiveTheme(
  profileId: string,
  input: {
    packageId: string | null;
    themeId: string | null;
    tokens: Record<string, string>;
  }
) {
  return requestGovernance<ActiveTheme | null>(
    'PUT',
    `/profiles/${encodeURIComponent(profileId)}/theme`,
    input
  );
}

export function fetchContributionToggles(profileId: string, packageId: string) {
  return requestGovernance<ContributionToggle[]>(
    'GET',
    `/profiles/${encodeURIComponent(profileId)}/packages/${encodeURIComponent(packageId)}/contributions`
  );
}

export function saveContributionToggle(
  profileId: string,
  packageId: string,
  contributionId: string,
  disabled: boolean
) {
  return requestGovernance<ContributionToggle>(
    'PUT',
    `/profiles/${encodeURIComponent(profileId)}/packages/${encodeURIComponent(packageId)}/contributions/${encodeURIComponent(contributionId)}`,
    { disabled }
  );
}

const SAFE_TOKEN_NAME = /^--[a-z0-9-]{1,62}$/;

/** Pure token safety guard matching `domain/theme.rs::is_safe_theme_token`. */
export function isSafeThemeToken(name: string, value: string): boolean {
  if (!SAFE_TOKEN_NAME.test(name)) return false;
  const trimmed = value.trim();
  if (!trimmed || trimmed.length > 128) return false;
  if (/[;{}\r\n]/.test(trimmed)) return false;
  const lower = trimmed.toLowerCase();
  if (lower.includes('url(') || lower.includes('expression(')) return false;
  return true;
}

/**
 * Apply validated theme custom properties on `target` (defaults to `document.documentElement`)
 * and return the applied property names for clean revert.
 */
export function applyExtensionThemeTokens(
  tokens: Record<string, string>,
  target: HTMLElement | undefined = typeof document === 'undefined'
    ? undefined
    : document.documentElement
): string[] {
  if (!target) return [];
  const applied: string[] = [];
  for (const [name, value] of Object.entries(tokens)) {
    if (!isSafeThemeToken(name, value)) continue;
    target.style.setProperty(name, value.trim());
    applied.push(name);
  }
  return applied;
}

/** Remove previously applied theme custom properties. */
export function clearExtensionThemeTokens(
  names: readonly string[],
  target: HTMLElement | undefined = typeof document === 'undefined'
    ? undefined
    : document.documentElement
): void {
  if (!target) return;
  for (const name of names) {
    if (SAFE_TOKEN_NAME.test(name)) {
      target.style.removeProperty(name);
    }
  }
}
