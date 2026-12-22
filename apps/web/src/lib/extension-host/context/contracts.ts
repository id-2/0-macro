/**
 * Capabilities the host needs from the app. The host owns these contracts;
 * production adapters live in `../extension-host.tsx`, tests pass fakes.
 */

import type { SettingValue } from '@rox-one/extension-sdk';
import type { Accessor } from 'solid-js';
import type { Disposer } from '../core/disposal-scope';
import type {
  EffectiveSet,
  ExtensionEntry,
  ExtensionErrorCode,
  ExtensionRuntimeState,
  HostManifest,
  PackageId,
  Platform,
  RuntimeExtensionEntry,
} from '../core/types';
import type { BrokerTransport, PackagePolicy } from '../primitives/broker';
import type {
  DocumentCreator,
  SplitOpener,
} from '../primitives/package-host';
import type { StyleTargetSurface } from '../primitives/style-slots';

/**
 * The effective set of the current identity. The production adapter is
 * `useExtensionEffectiveSetQuery` in `@queries/extensions/effective-set`, one
 * query keyed by (userId, teamId, profileId) over the management API. The
 * service computes policy; the host never does.
 *
 * - `pending`: no answer yet. The host keeps its current registrations.
 * - `ready`: apply this set.
 * - `error`: keep the last applied set (cached data stays on screen, FE-48).
 */
export type EffectiveSetState =
  | { status: 'pending' }
  | { status: 'ready'; set: EffectiveSet }
  | { status: 'error' };

export type ExtensionEnablementSource = {
  effectiveSet: Accessor<EffectiveSetState>;
};

/** A state change the management service records in its audit log. Ids and codes only. */
export type HealthTransition = {
  id: PackageId;
  version: string;
  profileId: string;
  state: ExtensionRuntimeState;
  errorCode?: ExtensionErrorCode;
};

export type ExtensionHealthSink = {
  report(transition: HealthTransition): void;
};

/** One palette row for a package command. Production wraps `registerHotkey`. */
export type CommandRow = {
  key: string;
  title: () => string;
  keywords: readonly string[];
  run: () => void;
};

export type CommandSink = {
  /** Must be called under the package's Solid root; returns the unregister. */
  register(row: CommandRow): Disposer;
};

/** Translation of a package message key in the interface language. */
export type PackageTranslator = (
  namespace: string,
  key: string,
  params?: Record<string, string | number>
) => string;

/** Subscribe to new notifications; returns the unsubscribe. */
export type NotificationFeed = {
  subscribe(
    listener: (notification: { id: string; entityId?: string }) => void
  ): Disposer;
};

/** Session status changes in this tab, the source of the `session.updated` topic. */
export type SessionUpdateFeed = {
  subscribe(
    listener: (update: { sessionId: string; status: string }) => void
  ): Disposer;
};

/** Stored values of package settings for the current profile. */
export type StoredSettings = {
  get(packageId: PackageId, key: string): SettingValue | undefined;
  set?(packageId: PackageId, key: string, value: SettingValue): Promise<void>;
};

/** Opens a `panel` contribution of a package, used by `Host.ui.open`. */
export type PanelOpener = (
  packageId: PackageId,
  contributionId: string
) => void;

export type ExtensionHostServices = {
  enablement: ExtensionEnablementSource;
  entries: readonly ExtensionEntry[];
  manifests: readonly HostManifest[];
  /** Optional dynamic resolver for runtime-installed external packages. */
  resolveEntry?: (
    id: PackageId,
    version: string
  ) => RuntimeExtensionEntry | undefined;
  platform: Platform;
  commands: CommandSink;
  translate: PackageTranslator;
  /** Interface language tag for `ActivationContext.locale`. Defaults to `en`. */
  locale?: () => string;
  notifications?: NotificationFeed;
  /** Source of `session.updated`; subscribed only while a package listens. */
  sessionUpdates?: SessionUpdateFeed;
  health?: ExtensionHealthSink;
  /**
   * Transport of the web broker behind `Host.data`, `Host.storage` and card
   * answers. Without it those calls reject `host_unavailable`.
   */
  transport?: BrokerTransport;
  /** Optional host restrictions, intersected with current service grants. */
  packagePolicy?: PackagePolicy;
  settings?: StoredSettings;
  openPanel?: PanelOpener;
  /** `Host.ui.openBeside`, checked against `ui.split` before it runs. */
  openBeside?: SplitOpener;
  /** `Host.documents.create`, for file types a provider declares with `create`. */
  createDocument?: DocumentCreator;
  /**
   * True while the visible surface is one where package input is never
   * accepted: Passwords, sign-in, the app's own consent prompts. Card answers
   * are refused there.
   */
  protectedSurface?: () => boolean;
  toast?: (text: string) => void;
  /** Error report for telemetry. Codes and ids only. */
  reportError?: (error: unknown, tags: Record<string, string>) => void;
  now?: () => number;
  /**
   * Whether `styleSlot` tokens and `sidebarGroup` projections reach the
   * screen (`enableExtensionSurfacesV2`). Off by default: the rows still
   * register, but nothing on screen changes.
   */
  surfacesEnabled?: () => boolean;
  /** Where `styleSlot` tokens are written; production passes the root element's style. */
  styleSurface?: StyleTargetSurface;
};
