import { formatLocale, t } from '@app/lib/i18n';
import { Badge, Button, cn, ToggleSwitch } from '@ui';
import { For, type JSX, Show } from 'solid-js';
import { pickText } from '../core/localized';
import type {
  ContributionToggle,
  ExtensionDetails,
  ExtensionListing,
  ExtensionRelease,
  InstallState,
} from '../core/types';
import { Disclosure } from './disclosure';
import { errorText, platformLabel } from './labels';

/** A card section: `h2` heading (S1) and its body. */
export function Section(props: {
  id: string;
  title: string;
  children: JSX.Element;
}) {
  return (
    <section
      id={props.id}
      aria-labelledby={`${props.id}-title`}
      class="flex min-w-0 flex-col gap-2 border-t border-divider pt-4 first:border-t-0 first:pt-0"
      data-section={props.id}
    >
      <h2
        id={`${props.id}-title`}
        tabIndex={-1}
        class="text-sm font-semibold text-ink outline-none"
      >
        {props.title}
      </h2>
      {props.children}
    </section>
  );
}

function formatDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return new Intl.DateTimeFormat(formatLocale(), {
    dateStyle: 'medium',
  }).format(date);
}

function formatTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return new Intl.DateTimeFormat(formatLocale(), {
    dateStyle: 'short',
    timeStyle: 'short',
  }).format(date);
}

/** What the package does: its example and the things it adds. */
export function WhatItDoes(props: {
  listing: ExtensionListing;
  language: string;
}) {
  const example = () => pickText(props.listing.example, props.language);
  return (
    <Show when={example() || props.listing.capabilities.length > 0}>
      <Section id="capabilities" title={t('extensions.sectionCapabilities')}>
        <ul class="list-disc pl-5 text-sm text-ink">
          <For each={props.listing.capabilities}>
            {(capability) => <li>{pickText(capability, props.language)}</li>}
          </For>
        </ul>
        <Show when={example()}>
          <p class="text-sm text-ink-muted">
            <span class="font-medium text-ink">{t('extensions.example')}:</span>{' '}
            {example()}
          </p>
        </Show>
      </Section>
    </Show>
  );
}

const SUPPORT_KEYS = {
  full: 'extensions.supportFull',
  partial: 'extensions.supportPartial',
  none: 'extensions.supportNone',
} as const;

/** Whether this Rox runs the release, and a platform table with `th scope` (S11). */
export function Compatibility(props: {
  listing: ExtensionListing;
  language: string;
}) {
  return (
    <Section id="compatibility" title={t('extensions.compatTitle')}>
      <p class="text-sm text-ink">
        {props.listing.compat.ok
          ? t('extensions.compatOk')
          : t('extensions.compatNo')}
      </p>
      <table class="w-full text-left text-sm">
        <caption class="sr-only">{t('extensions.platformsCaption')}</caption>
        <thead>
          <tr>
            <th scope="col" class="py-1 font-medium text-ink-muted">
              {t('extensions.columnPlatform')}
            </th>
            <th scope="col" class="py-1 font-medium text-ink-muted">
              {t('extensions.columnSupport')}
            </th>
          </tr>
        </thead>
        <tbody>
          <For each={props.listing.platforms}>
            {(entry) => (
              <tr>
                <th scope="row" class="py-1 font-normal text-ink">
                  {platformLabel(entry.platform)}
                </th>
                <td class="py-1 text-ink">
                  {t(SUPPORT_KEYS[entry.support])}
                  <Show when={entry.note}>
                    {(note) => (
                      <span class="block text-xs text-ink-muted">
                        {pickText(note(), props.language)}
                      </span>
                    )}
                  </Show>
                </td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
      <Show when={props.listing.compat.range}>
        {(range) => (
          <p class="text-xs text-ink-muted">
            {t('extensions.compatRange')}{' '}
            {t('extensions.compatRangeValue', range())}
          </p>
        )}
      </Show>
    </Section>
  );
}

export function Dependencies(props: {
  listing: ExtensionListing;
  language: string;
}) {
  const empty = () =>
    props.listing.dependencies.length === 0 &&
    props.listing.connections.length === 0;
  return (
    <Section id="dependencies" title={t('extensions.sectionDependencies')}>
      <Show
        when={!empty()}
        fallback={
          <p class="text-sm text-ink-muted">{t('extensions.noDependencies')}</p>
        }
      >
        <ul class="flex flex-col gap-1 text-sm text-ink">
          <For each={props.listing.connections}>
            {(connection) => (
              <li>
                {connection.required
                  ? t('extensions.connectionRequired', {
                      name: pickText(connection.title, props.language),
                    })
                  : pickText(connection.title, props.language)}
              </li>
            )}
          </For>
          <For each={props.listing.dependencies}>
            {(dependency) => (
              <li>
                {dependency.optional
                  ? t('extensions.dependencyOptional', {
                      name: dependency.name ?? dependency.id,
                    })
                  : (dependency.name ?? dependency.id)}
              </li>
            )}
          </For>
        </ul>
      </Show>
    </Section>
  );
}

/** Releases newest first; "Restore" sits on the previous release when the host allows it. */
export function VersionList(props: {
  releases: ExtensionRelease[];
  activeVersion: string | null;
  /** The catalog's version, when it is newer than the installed one. */
  availableVersion?: string;
  language: string;
  rollbackVersion?: string;
  onRollback?: () => void;
}) {
  return (
    <Section id="versions" title={t('extensions.sectionVersions')}>
      <ul class="flex flex-col gap-3 text-sm">
        <For each={props.releases}>
          {(release) => (
            <li class="flex flex-col gap-1" data-version={release.version}>
              <div class="flex flex-wrap items-center gap-2">
                <span class="font-medium text-ink">{release.version}</span>
                <Show when={release.version === props.activeVersion}>
                  <Badge size="xs" variant="success">
                    {t('extensions.versionCurrent')}
                  </Badge>
                </Show>
                <Show when={release.version === props.availableVersion}>
                  <Badge size="xs" variant="accent">
                    {t('extensions.versionAvailable')}
                  </Badge>
                </Show>
                <Show when={release.revoked}>
                  <Badge size="xs" variant="outline">
                    {t('extensions.versionRevoked')}
                  </Badge>
                </Show>
                <Show when={release.publishedAt}>
                  <span class="text-xs text-ink-muted">
                    {t('extensions.publishedOn', {
                      date: formatDate(release.publishedAt),
                    })}
                  </span>
                </Show>
              </div>
              <Show when={release.changes}>
                {(changes) => (
                  <p class="text-ink-muted">
                    {pickText(changes(), props.language)}
                  </p>
                )}
              </Show>
              <Show
                when={
                  props.onRollback &&
                  release.version === props.rollbackVersion &&
                  !release.revoked
                }
              >
                <div>
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    onClick={() => props.onRollback?.()}
                  >
                    {t('extensions.rollbackTo', { version: release.version })}
                  </Button>
                </div>
              </Show>
            </li>
          )}
        </For>
      </ul>
      <Show when={props.releases.every((release) => !release.changes)}>
        <p class="text-xs text-ink-muted">{t('extensions.changesMissing')}</p>
      </Show>
    </Section>
  );
}

const SOURCE_KEYS = {
  adaptation: 'extensions.origin',
  'clean-room': 'extensions.originCleanRoom',
  original: 'extensions.originOriginal',
} as const;

/** Who made the release, where it comes from and whether its signature holds. */
export function SourceInfo(props: { details: ExtensionDetails }) {
  const listing = () => props.details.listing;
  const current = () =>
    props.details.releases.find((r) => r.version === listing().version);
  return (
    <Section id="source" title={t('extensions.sectionSource')}>
      <p class="text-sm font-medium text-ink">
        {props.details.verification.status === 'verified'
          ? t('extensions.signatureVerified')
          : t('extensions.signatureUnverified')}
      </p>
      <dl class="flex flex-col gap-1.5 text-sm">
        <div>
          <dt class="text-xs text-ink-muted">{t('extensions.publisher')}</dt>
          <dd class="text-ink wrap-anywhere">
            {listing().publisher.name}
            <Show when={listing().publisher.verified}>
              <span class="block text-xs text-ink-muted">
                {t('extensions.publisherVerified')}
              </span>
            </Show>
          </dd>
        </div>
        <Show
          when={listing().source.upstreamName || listing().source.upstreamUrl}
          fallback={
            <div class="text-ink">{t(SOURCE_KEYS[listing().source.kind])}</div>
          }
        >
          <div>
            <dt class="text-xs text-ink-muted">
              {t(SOURCE_KEYS[listing().source.kind])}
            </dt>
            <dd class="text-ink wrap-anywhere">
              {listing().source.upstreamName ?? listing().source.upstreamUrl}
            </dd>
          </div>
        </Show>
        <Show when={listing().license}>
          <div>
            <dt class="text-xs text-ink-muted">{t('extensions.license')}</dt>
            <dd class="text-ink wrap-anywhere">{listing().license}</dd>
          </div>
        </Show>
      </dl>
      <Disclosure summary={t('extensions.technicalDetails')}>
        <dl class="flex flex-col gap-1.5 text-xs">
          <TechnicalRow
            label={t('extensions.packageId')}
            value={listing().id}
          />
          <TechnicalRow
            label={t('extensions.version')}
            value={listing().version}
          />
          <TechnicalRow
            label={t('extensions.sourceRepository')}
            value={listing().source.upstreamUrl}
          />
          <TechnicalRow
            label={t('extensions.contentHash')}
            value={current()?.contentHash}
          />
        </dl>
      </Disclosure>
    </Section>
  );
}

/** One exact value; an empty one has no row. */
function TechnicalRow(props: { label: string; value: string | undefined }) {
  return (
    <Show when={props.value}>
      <div>
        <dt class="text-ink-muted">{props.label}</dt>
        <dd class="font-mono text-ink wrap-anywhere">{props.value}</dd>
      </div>
    </Show>
  );
}

const HEALTH_KEYS = {
  ok: 'extensions.healthOk',
  degraded: 'extensions.healthDegraded',
  failed: 'extensions.healthFailed',
} as const;

/** Health, saved vs activation state, timing, crash report, and dependency edges (U17). */
export function Diagnostics(props: {
  state: InstallState;
  language: string;
  checking: boolean;
  suspended?: boolean;
  onRecheck: () => void;
  onResume?: () => void;
}) {
  const health = () => props.state.health;
  return (
    <Section id="diagnostics" title={t('extensions.sectionHealth')}>
      <div role="status" class="flex flex-col gap-1.5 text-sm">
        <p class="text-ink" data-health={health().status}>
          {t(HEALTH_KEYS[health().status])}
        </p>
        <Show when={health().savedState || health().activationState}>
          <Disclosure summary={t('extensions.technicalDetails')}>
            <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-xs">
              <Show when={health().savedState}>
                {(saved) => (
                  <>
                    <dt class="text-ink-muted">
                      {t('extensions.healthSavedState')}
                    </dt>
                    <dd class="font-mono text-ink">{saved()}</dd>
                  </>
                )}
              </Show>
              <Show when={health().activationState}>
                {(activation) => (
                  <>
                    <dt class="text-ink-muted">
                      {t('extensions.healthActivationState')}
                    </dt>
                    <dd class="flex items-center gap-2 font-mono text-ink">
                      <span>{activation()}</span>
                      <Show when={activation() === 'waiting_dependency'}>
                        <Badge size="xs" variant="outline">
                          {t('extensions.healthWaitingDependency')}
                        </Badge>
                      </Show>
                    </dd>
                  </>
                )}
              </Show>
              <Show when={health().activationMs !== undefined}>
                <dt class="text-ink-muted">
                  {t('extensions.healthActivationMs')}
                </dt>
                <dd class="font-mono text-ink">
                  {t('extensions.healthDurationMs', {
                    ms: String(health().activationMs ?? 0),
                  })}
                </dd>
              </Show>
              <Show when={health().chunkBytes !== undefined}>
                <dt class="text-ink-muted">
                  {t('extensions.healthChunkBytes')}
                </dt>
                <dd class="font-mono text-ink">
                  {t('extensions.healthBytes', {
                    bytes: String(health().chunkBytes ?? 0),
                  })}
                </dd>
              </Show>
            </dl>
          </Disclosure>
        </Show>
        <Show when={health().lastCrashReport}>
          {(report) => (
            <div class="rounded-xl bg-inset p-3 text-xs">
              <p class="font-medium text-failure">
                {t('extensions.healthCrashReport', {
                  contribution: report().contributionId,
                })}
              </p>
              <p class="text-ink">{report().errorMessage}</p>
              <p class="text-ink-muted">{formatTime(report().occurredAt)}</p>
            </div>
          )}
        </Show>
        <Show when={(health().dependencyEdges ?? []).length > 0}>
          <div class="flex flex-col gap-1 text-xs">
            <p class="text-ink-muted">
              {t('extensions.healthDependencyEdges')}
            </p>
            <ul class="flex flex-col gap-1">
              <For each={health().dependencyEdges ?? []}>
                {(edge) => (
                  <li class="flex items-center gap-2">
                    <span class="font-mono text-ink">{edge.toPackage}</span>
                    <Badge
                      size="xs"
                      variant={edge.satisfied ? 'success' : 'outline'}
                    >
                      {edge.satisfied
                        ? t('extensions.healthDependencySatisfied')
                        : t('extensions.healthDependencyMissing')}
                    </Badge>
                  </li>
                )}
              </For>
            </ul>
          </div>
        </Show>
        <Show when={health().code}>
          {(code) => (
            <p class="text-ink-muted">
              {t('extensions.healthErrorCode', { code: code() })}{' '}
              {errorText(code())}
            </p>
          )}
        </Show>
        <Show when={health().message}>
          {(message) => (
            <p class="text-ink-muted">{pickText(message(), props.language)}</p>
          )}
        </Show>
        <Show when={health().checkedAt}>
          {(checkedAt) => (
            <p class="text-xs text-ink-muted">
              {t('extensions.healthLastCheck', {
                time: formatTime(checkedAt()),
              })}
            </p>
          )}
        </Show>
        <Show when={props.state.lastOperation}>
          {(operation) => (
            <p class="text-xs text-ink-muted">
              {t('extensions.lastOperation', {
                id: operation().operationId,
                status: operation().status,
              })}
            </p>
          )}
        </Show>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <Show when={props.suspended && props.onResume}>
          <Button
            type="button"
            size="sm"
            variant="primary"
            onClick={() => props.onResume?.()}
          >
            {t('extensions.retry')}
          </Button>
        </Show>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={props.checking}
          onClick={() => props.onRecheck()}
        >
          {t('extensions.recheck')}
        </Button>
      </div>
    </Section>
  );
}

/** Per-contribution enable/disable switches persisting across updates (U26). */
export function ContributionToggles(props: {
  toggles: ContributionToggle[];
  busyId?: string;
  onToggle: (contributionId: string, disabled: boolean) => void;
}) {
  return (
    <Show when={props.toggles.length > 0}>
      <Section id="contributions" title={t('extensions.sectionContributions')}>
        <p class="text-xs text-ink-muted">
          {t('extensions.contributionsHint')}
        </p>
        <ul class="flex flex-col divide-y divide-divider">
          <For each={props.toggles}>
            {(item) => (
              <li
                class="flex items-center justify-between gap-3 py-2"
                data-contribution-toggle={item.contributionId}
              >
                <span
                  class={cn(
                    'min-w-0 text-ink wrap-anywhere',
                    item.title ? 'text-sm' : 'font-mono text-xs'
                  )}
                >
                  {item.title ?? item.contributionId}
                </span>
                <ToggleSwitch
                  size="sm"
                  checked={!item.disabled}
                  disabled={props.busyId === item.contributionId}
                  onChange={(enabled: boolean) =>
                    props.onToggle(item.contributionId, !enabled)
                  }
                  label={t('extensions.contributionToggleLabel', {
                    id: item.title ?? item.contributionId,
                  })}
                  labelClass="sr-only"
                />
              </li>
            )}
          </For>
        </ul>
      </Section>
    </Show>
  );
}
