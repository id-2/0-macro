/**
 * Runtime registry for `@rox-one/extension-sdk/ui`.
 *
 * The host web app calls `registerExtensionUiKit()` once during startup
 * (from `apps/web/src/lib/extension-host/ui-kit-bridge.ts`) so extension
 * packages can import Rox's real SolidJS `@ui` and feature components without
 * coupling the SDK package to `apps/web` internals. When unregistered (for
 * example in headless unit tests), every slot resolves to a minimal,
 * zero-DOM fallback.
 */

export type ExtensionUiComponent = (<_T = any>(props: any) => any) &
  Record<string, any>;

export type ExtensionUiNamespace = Record<string, any>;

export interface ExtensionToastApi {
  success(...args: any[]): unknown;
  failure(...args: any[]): unknown;
  alert(...args: any[]): unknown;
  loading(...args: any[]): unknown;
  promise(...args: any[]): unknown;
  embed(...args: any[]): unknown;
  custom(...args: any[]): unknown;
  dismiss(...args: any[]): unknown;
  isNewest(...args: any[]): unknown;
}

export interface ExtensionUiKit {
  readonly Card: ExtensionUiComponent;
  readonly Panel: ExtensionUiComponent;
  readonly Surface: ExtensionUiComponent;
  readonly Button: ExtensionUiComponent;
  readonly ButtonGroup: ExtensionUiComponent;
  readonly Input: ExtensionUiComponent;
  readonly InputGroup: ExtensionUiComponent;
  readonly TextField: ExtensionUiComponent;
  readonly Select: ExtensionUiComponent;
  readonly Checkbox: ExtensionUiComponent;
  readonly ToggleSwitch: ExtensionUiComponent;
  readonly Slider: ExtensionUiComponent;
  readonly Tabs: ExtensionUiComponent;
  readonly TabSelector: ExtensionUiComponent;
  readonly Dialog: ExtensionUiComponent;
  readonly ConfirmDialog: ExtensionUiComponent;
  readonly Dropdown: ExtensionUiComponent;
  readonly Tooltip: ExtensionUiComponent;
  readonly HoverCard: ExtensionUiComponent;
  readonly Badge: ExtensionUiComponent;
  readonly CountBadge: ExtensionUiComponent;
  readonly ProgressRing: ExtensionUiComponent;
  readonly ProgressPill: ExtensionUiComponent;
  readonly Spinner: ExtensionUiComponent;
  readonly Skeleton: ExtensionUiNamespace;
  readonly EmptyStatePanel: ExtensionUiComponent;
  readonly FileTree: ExtensionUiNamespace;
  readonly ColorPicker: ExtensionUiNamespace;
  readonly DatePicker: ExtensionUiComponent;
  readonly CommandMenuShell: ExtensionUiComponent;
  readonly ViewShell: ExtensionUiComponent;
  readonly SplitPanel: ExtensionUiComponent;
  readonly DiffView: ExtensionUiNamespace;
  readonly QueryChart: ExtensionUiComponent;
  readonly Kanban: ExtensionUiComponent;
  readonly Gantt: ExtensionUiNamespace;
  readonly CodeMirror: ExtensionUiComponent;
  readonly LexicalMarkdown: ExtensionUiComponent;
  readonly toast: ExtensionToastApi;
}

export type ExtensionUiKitKey = keyof ExtensionUiKit;

function fallbackRender(props: unknown): any {
  if (
    typeof props === 'object' &&
    props !== null &&
    'children' in props &&
    (props as { children?: unknown }).children !== undefined
  ) {
    return (props as { children?: unknown }).children;
  }
  return null;
}

function createFallbackComponent(): ExtensionUiComponent {
  const fn = (props: unknown) => fallbackRender(props);
  return new Proxy(fn, {
    get(target, prop) {
      if (
        typeof prop === 'symbol' ||
        prop === 'prototype' ||
        prop === 'name' ||
        prop === 'length'
      ) {
        return Reflect.get(target, prop);
      }
      return fn;
    },
  }) as ExtensionUiComponent;
}

function createFallbackNamespace(): ExtensionUiNamespace {
  const fn = (props: unknown) => fallbackRender(props);
  return new Proxy(
    {},
    {
      get(_target, prop) {
        if (typeof prop === 'symbol') return undefined;
        return fn;
      },
    }
  ) as ExtensionUiNamespace;
}

function createFallbackToast(): ExtensionToastApi {
  const noop = () => undefined;
  return {
    success: noop,
    failure: noop,
    alert: noop,
    loading: noop,
    promise: (value: unknown) => value,
    embed: noop,
    custom: noop,
    dismiss: noop,
    isNewest: () => false,
  };
}

function createFallbackUiKit(): ExtensionUiKit {
  return {
    Card: createFallbackComponent(),
    Panel: createFallbackComponent(),
    Surface: createFallbackComponent(),
    Button: createFallbackComponent(),
    ButtonGroup: createFallbackComponent(),
    Input: createFallbackComponent(),
    InputGroup: createFallbackComponent(),
    TextField: createFallbackComponent(),
    Select: createFallbackComponent(),
    Checkbox: createFallbackComponent(),
    ToggleSwitch: createFallbackComponent(),
    Slider: createFallbackComponent(),
    Tabs: createFallbackComponent(),
    TabSelector: createFallbackComponent(),
    Dialog: createFallbackComponent(),
    ConfirmDialog: createFallbackComponent(),
    Dropdown: createFallbackComponent(),
    Tooltip: createFallbackComponent(),
    HoverCard: createFallbackComponent(),
    Badge: createFallbackComponent(),
    CountBadge: createFallbackComponent(),
    ProgressRing: createFallbackComponent(),
    ProgressPill: createFallbackComponent(),
    Spinner: createFallbackComponent(),
    Skeleton: createFallbackNamespace(),
    EmptyStatePanel: createFallbackComponent(),
    FileTree: createFallbackNamespace(),
    ColorPicker: createFallbackNamespace(),
    DatePicker: createFallbackComponent(),
    CommandMenuShell: createFallbackComponent(),
    ViewShell: createFallbackComponent(),
    SplitPanel: createFallbackComponent(),
    DiffView: createFallbackNamespace(),
    QueryChart: createFallbackComponent(),
    Kanban: createFallbackComponent(),
    Gantt: createFallbackNamespace(),
    CodeMirror: createFallbackComponent(),
    LexicalMarkdown: createFallbackComponent(),
    toast: createFallbackToast(),
  };
}

const FALLBACK_UI_KIT: ExtensionUiKit = createFallbackUiKit();
let registeredKit: ExtensionUiKit | undefined;

/**
 * Registers the host's concrete SolidJS UI kit implementation. Subsequent
 * calls replace the previous kit.
 */
export function registerExtensionUiKit(kit: ExtensionUiKit): void {
  registeredKit = kit;
}

/**
 * Returns the registered host UI kit, or a minimal zero-DOM fallback when no
 * host has registered one yet.
 */
export function getExtensionUiKit(): ExtensionUiKit {
  return registeredKit ?? FALLBACK_UI_KIT;
}

/** Returns true when a host UI kit has been explicitly registered. */
export function isExtensionUiKitRegistered(): boolean {
  return registeredKit !== undefined;
}

/** Clears any registered host UI kit (intended for tests). */
export function resetExtensionUiKit(): void {
  registeredKit = undefined;
}
