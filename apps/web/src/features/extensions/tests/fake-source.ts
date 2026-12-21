import { err, ok } from 'neverthrow';
import { type Accessor, createMemo, createSignal } from 'solid-js';
import type {
  CatalogInput,
  ExtensionsSource,
  Loadable,
} from '../context/extensions-context';
import { allTexts } from '../core/localized';
import type {
  ApplyOutcome,
  Change,
  ExtensionDetails,
  ExtensionFailure,
  ExtensionListing,
  ExtensionSummary,
  InstallState,
  Plan,
  ProfileList,
} from '../core/types';
import {
  AGENT_GRAPH_RELEASES,
  agentGraphListing,
  docSearchListing,
  installState,
  PROFILES,
} from './fixtures';

type StoredPlan = { plan: Plan; profileId: string; change: Change };

/**
 * An in-memory management service with the contract's rules: search over
 * every language of a package, consent bound to the plan digest, apply
 * refused without it, revoke by operation id. Records calls for assertions.
 */
export function createFakeExtensionsService(
  seed: Record<string, Record<string, InstallState>> = {}
) {
  const listings: ExtensionListing[] = [
    agentGraphListing(),
    docSearchListing(),
  ];
  const installs = new Map<string, Map<string, InstallState>>(
    Object.entries(seed).map(([profile, packages]) => [
      profile,
      new Map(Object.entries(packages)),
    ])
  );
  const plans = new Map<string, StoredPlan>();
  const consents = new Set<string>();
  const [version, setVersion] = createSignal(0);
  const bump = () => setVersion((v) => v + 1);
  const calls = {
    consent: [] as { planId: string; digest: string }[],
    apply: [] as { planId: string; digest: string }[],
    revoke: [] as {
      profileId: string;
      packageId: string;
      capabilities: string[];
      operationId: string;
    }[],
  };
  let nextPlan = 1;
  /** When set, the next apply answer is lost after the change is made. */
  let loseNextApplyAnswer = false;

  const stateOf = (profileId: string, packageId: string) =>
    installs.get(profileId)?.get(packageId) ?? null;

  function setState(
    profileId: string,
    packageId: string,
    state: InstallState | null
  ) {
    const profile = installs.get(profileId) ?? new Map<string, InstallState>();
    if (state) profile.set(packageId, state);
    else profile.delete(packageId);
    installs.set(profileId, profile);
    bump();
  }

  function matches(listing: ExtensionListing, input: CatalogInput) {
    const query = input.query.trim().toLocaleLowerCase();
    if (!query) return true;
    return [...allTexts(listing.displayName), ...allTexts(listing.task)].some(
      (text) => text.includes(query)
    );
  }

  function inScope(summary: ExtensionSummary, input: CatalogInput) {
    if (input.scope === 'installed') return summary.state?.installed === true;
    if (input.scope === 'updates') return summary.state?.update != null;
    return true;
  }

  function loaded<T>(data: Accessor<T | undefined>): Loadable<T> {
    return {
      data,
      loading: () => false,
      failure: () => undefined,
      retry: () => undefined,
    };
  }

  function makePlan(profileId: string, change: Change): Plan {
    const listing = listings.find((l) => l.id === change.packageId);
    const widens = change.kind === 'install' || change.kind === 'update';
    const planId = `plan-${nextPlan++}`;
    return {
      planId,
      profileId,
      digest: `sha256:${planId}:${change.kind}`,
      changes: [change],
      consent: widens ? 'required' : 'not_required',
      expiresAt: '2026-12-11T12:10:00Z',
      effect: {
        newDependencies: [],
        permissionsAdded: widens ? (listing?.permissions ?? []) : [],
        permissionsRemoved: [],
        widens,
        agentsAffected: profileId === 'p-team' ? 2 : 0,
        restart: 'none',
        dataKept: change.kind === 'disable' || change.kind === 'remove',
        blockedBy: [],
      },
    };
  }

  function applyChange(profileId: string, change: Change): ApplyOutcome {
    const listing = listings.find((l) => l.id === change.packageId);
    const current = stateOf(profileId, change.packageId);
    if (!listing) return { application: 'refused', code: 'unknown_package' };
    if (change.kind === 'install') {
      setState(
        profileId,
        change.packageId,
        installState({
          activeVersion: listing.version,
          grants: listing.permissions.map((p) => ({
            capability: p.capability,
            scope: p.scope,
            status: 'granted',
          })),
        })
      );
      return { application: 'applied', activeVersion: listing.version };
    }
    if (!current) return { application: 'refused', code: 'not_installed' };
    if (change.kind === 'enable' || change.kind === 'disable') {
      setState(profileId, change.packageId, {
        ...current,
        enabled: change.kind === 'enable',
      });
      return {
        application: 'applied',
        activeVersion: current.activeVersion ?? '',
      };
    }
    if (change.kind === 'rollback') {
      if (!current.canRollback || !current.previousVersion)
        return { application: 'refused', code: 'no_previous_version' };
      setState(profileId, change.packageId, {
        ...current,
        activeVersion: current.previousVersion,
        previousVersion: null,
        canRollback: false,
      });
      return { application: 'applied', activeVersion: current.previousVersion };
    }
    if (change.kind === 'remove') {
      setState(profileId, change.packageId, null);
      return { application: 'applied' };
    }
    return { application: 'refused', code: 'invalid_input' };
  }

  const fail = (code: string): ExtensionFailure => ({ code, retryable: false });

  const source: ExtensionsSource = {
    profiles: () => loaded<ProfileList>(() => PROFILES),
    catalog: (input) =>
      loaded(
        createMemo(() => {
          version();
          const current = input();
          if (!current) return undefined;
          return listings
            .filter((listing) => matches(listing, current))
            .map((listing) => ({
              listing,
              state: stateOf(current.profileId, listing.id),
            }))
            .filter((summary) => inScope(summary, current));
        })
      ),
    details: (input) =>
      loaded(
        createMemo((): ExtensionDetails | undefined => {
          version();
          const current = input();
          if (!current) return undefined;
          const listing = listings.find((l) => l.id === current.packageId);
          if (!listing) return undefined;
          return {
            listing,
            state: stateOf(current.profileId, listing.id),
            releases: AGENT_GRAPH_RELEASES,
            verification: { status: 'verified', signer: 'rox-catalog' },
          };
        })
      ),
    async plan(profileId, changes) {
      const change = changes[0];
      if (!change) return err(fail('invalid_input'));
      const plan = makePlan(profileId, change);
      plans.set(plan.planId, { plan, profileId, change });
      return ok(plan);
    },
    async consent({ planId, digest }) {
      calls.consent.push({ planId, digest });
      const stored = plans.get(planId);
      if (!stored || stored.plan.digest !== digest)
        return err(fail('plan_stale'));
      consents.add(digest);
      return ok(undefined);
    },
    async apply({ planId, digest }) {
      calls.apply.push({ planId, digest });
      const stored = plans.get(planId);
      if (!stored || stored.plan.digest !== digest)
        return err(fail('plan_stale'));
      if (stored.plan.consent === 'required' && !consents.has(digest))
        return err(fail('consent_missing'));
      const outcome = applyChange(stored.profileId, stored.change);
      (stored as StoredPlan & { outcome?: ApplyOutcome }).outcome = outcome;
      if (loseNextApplyAnswer) {
        loseNextApplyAnswer = false;
        return err({ code: 'unreachable', retryable: true });
      }
      return ok(outcome);
    },
    async operation({ planId }) {
      const stored = plans.get(planId) as
        | (StoredPlan & { outcome?: ApplyOutcome })
        | undefined;
      if (!stored) return err(fail('not_found'));
      return ok(stored.outcome ?? { application: 'unknown' });
    },
    async revoke(profileId, packageId, capabilities, operationId) {
      calls.revoke.push({ profileId, packageId, capabilities, operationId });
      const current = stateOf(profileId, packageId);
      if (!current) return err(fail('not_installed'));
      setState(profileId, packageId, {
        ...current,
        grants: current.grants.map((grant) =>
          capabilities.includes(grant.capability)
            ? { ...grant, status: 'revoked' }
            : grant
        ),
      });
      return ok(undefined);
    },
    async checkHealth() {
      bump();
      return ok(undefined);
    },
  };

  return {
    source,
    calls,
    stateOf,
    loseNextApplyAnswer() {
      loseNextApplyAnswer = true;
    },
  };
}
