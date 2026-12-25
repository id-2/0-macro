import { t } from '@app/lib/i18n';
import type { SlotId, SlotPropsMap } from '@rox-one/extension-sdk';
import {
  type Component,
  createMemo,
  createResource,
  For,
  type JSX,
  Show,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { ExtensionBoundary } from '../components/extension-boundary';
import { useOptionalExtensionHost } from '../context/extension-host-context';
import type { ObjectType } from '../core/types';
import type { ExtensionHost } from '../primitives/host';
import type { SlotRow } from '../primitives/slots';

type SlotMountProps<S extends SlotId> = {
  slot: S;
  props: SlotPropsMap[S];
};

/** Wrapper that marks a place without adding a layout box. */
function Mark(props: {
  slot: SlotId;
  extension?: string;
  children: JSX.Element;
}) {
  return (
    <span
      data-slot={props.slot}
      data-extension={props.extension}
      style={{ display: 'contents' }}
    >
      {props.children}
    </span>
  );
}

/** One slot contribution, inside its own boundary. */
function SlotContribution<S extends SlotId>(
  props: SlotMountProps<S> & {
    host: ExtensionHost;
    row: SlotRow;
    builtin?: () => JSX.Element;
  }
) {
  const [component] = createResource(
    () => props.row.key,
    (key) => props.host.loadComponent<Record<string, unknown>>(key)
  );
  // A frozen snapshot: package code cannot write back into host state.
  const snapshot = createMemo(() =>
    Object.freeze(structuredClone(props.props))
  );
  return (
    <Mark slot={props.slot} extension={props.row.packageId}>
      <ExtensionBoundary
        name={props.row.packageId}
        failedLabel={t('extensionHost.failed')}
        onError={(error) =>
          props.host.slots.reportSlotError(props.row.key, error)
        }
        fallback={props.builtin?.()}
        builtin={props.builtin}
      >
        <Show when={component()} fallback={props.builtin?.()}>
          {(loaded) => (
            <Dynamic
              component={loaded() as Component<Record<string, unknown>>}
              host={props.host.packageHost(props.row.packageId)}
              slot={props.slot}
              props={snapshot()}
            />
          )}
        </Show>
      </ExtensionBoundary>
    </Mark>
  );
}

/**
 * An exclusive place: the holder the service picked, or the built-in view
 * while enablement is pending, when there is no holder, and after the holder
 * throws. The built-in view replaces nothing around it, so scroll stays put.
 */
export function ExclusiveSlot<S extends SlotId>(
  props: SlotMountProps<S> & {
    qualifier?: string;
    builtin: () => JSX.Element;
  }
) {
  const host = useOptionalExtensionHost();
  const holder = () => {
    if (!host || host.enablementPending?.()) return undefined;
    return host.slots.holderFor(props.slot, props.qualifier);
  };
  return (
    <Show
      when={host && holder()}
      keyed
      fallback={<Mark slot={props.slot}>{props.builtin()}</Mark>}
    >
      {(row) => (
        <SlotContribution
          host={host as ExtensionHost}
          row={row}
          slot={props.slot}
          props={props.props}
          builtin={props.builtin}
        />
      )}
    </Show>
  );
}

/**
 * The `tool-result-view` qualifier of a tool name: lower case, every other
 * character `-`, as a manifest `LocalId` spells it (`read_document` and
 * `ReadDocument` both read `read-document`).
 */
export function toolResultQualifier(toolName: string): string | undefined {
  const spelled = toolName
    .replace(/([a-z0-9])([A-Z])/g, '$1-$2')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .replace(/^[^a-z]+/, '')
    .slice(0, 32)
    .replace(/-+$/, '');
  return spelled.length >= 2 ? spelled : undefined;
}

/**
 * Normalizes a `document-preview` `fileOpener` extension or filename
 * (e.g. `.sqlite`, `.parquet`, `.jsonl`, `.sql`, `.docx`, `.pdf`) into a
 * manifest qualifier slug.
 */
export function normalizeDocumentPreviewQualifier(
  raw: string
): string | undefined {
  const trimmed = raw.trim().toLowerCase();
  if (
    !trimmed ||
    trimmed.includes('..') ||
    trimmed.includes('/') ||
    trimmed.includes('\\')
  ) {
    return undefined;
  }
  const dot = trimmed.lastIndexOf('.');
  const ext =
    dot >= 0 && dot < trimmed.length - 1 ? trimmed.slice(dot + 1) : trimmed;
  const slug = ext.replace(/[^a-z0-9-]+/g, '-').replace(/^-+|-+$/g, '');
  if (!slug || slug === 'unknown' || !/^[a-z]/.test(slug)) return undefined;
  return slug.slice(0, 48).replace(/-+$/, '');
}

/** An additive place: every live contribution, in key order. */
export function AdditiveSlot<S extends SlotId>(
  props: SlotMountProps<S> & { objectType?: ObjectType }
) {
  const host = useOptionalExtensionHost();
  const rows = () =>
    host ? host.slots.rowsFor(props.slot, props.objectType) : [];
  return (
    <For each={rows()}>
      {(row) => (
        <SlotContribution
          host={host as ExtensionHost}
          row={row}
          slot={props.slot}
          props={props.props}
        />
      )}
    </For>
  );
}
