/**
 * Thin runtime-delegating facades for every primitive registered in the
 * extension UI kit. Each facade looks up the active implementation through
 * `getExtensionUiKit()` so packages remain decoupled from host app paths and
 * still run cleanly in zero-DOM unit tests.
 */
import {
  type ExtensionToastApi,
  type ExtensionUiComponent,
  type ExtensionUiKit,
  type ExtensionUiNamespace,
  getExtensionUiKit,
} from './registry';

function createComponentFacade<
  K extends Exclude<
    keyof ExtensionUiKit,
    'toast' | 'Skeleton' | 'FileTree' | 'ColorPicker' | 'DiffView' | 'Gantt'
  >,
>(key: K): ExtensionUiComponent {
  const dispatch = (props: unknown): any => {
    const impl = getExtensionUiKit()[key];
    return impl(props);
  };
  return new Proxy(dispatch, {
    get(target, prop) {
      if (
        typeof prop === 'symbol' ||
        prop === 'prototype' ||
        prop === 'name' ||
        prop === 'length'
      ) {
        return Reflect.get(target, prop);
      }
      const impl = getExtensionUiKit()[key] as Record<string, unknown>;
      return impl[prop];
    },
    set(target, prop, value) {
      if (typeof prop === 'symbol') {
        return Reflect.set(target, prop, value);
      }
      const impl = getExtensionUiKit()[key] as Record<string, unknown>;
      return Reflect.set(impl, prop, value);
    },
    defineProperty(target, prop, descriptor) {
      if (typeof prop === 'symbol') {
        return Reflect.defineProperty(target, prop, descriptor);
      }
      const impl = getExtensionUiKit()[key] as Record<string, unknown>;
      return Reflect.defineProperty(impl, prop, descriptor);
    },
    has(target, prop) {
      if (typeof prop === 'symbol') return Reflect.has(target, prop);
      return prop in getExtensionUiKit()[key];
    },
    ownKeys(target) {
      return Array.from(
        new Set([
          ...Reflect.ownKeys(target),
          ...Reflect.ownKeys(getExtensionUiKit()[key]),
        ])
      );
    },
    getOwnPropertyDescriptor(target, prop) {
      if (typeof prop === 'symbol') {
        return Reflect.getOwnPropertyDescriptor(target, prop);
      }
      const desc = Object.getOwnPropertyDescriptor(
        getExtensionUiKit()[key],
        prop
      );
      if (!desc) return Reflect.getOwnPropertyDescriptor(target, prop);
      return { ...desc, configurable: true };
    },
  }) as ExtensionUiComponent;
}

function createNamespaceFacade<
  K extends 'Skeleton' | 'FileTree' | 'ColorPicker' | 'DiffView' | 'Gantt',
>(key: K): ExtensionUiNamespace {
  return new Proxy(
    {},
    {
      get(target, prop) {
        if (typeof prop === 'symbol') return Reflect.get(target, prop);
        return getExtensionUiKit()[key][prop];
      },
      set(target, prop, value) {
        if (typeof prop === 'symbol') {
          return Reflect.set(target, prop, value);
        }
        return Reflect.set(getExtensionUiKit()[key], prop, value);
      },
      defineProperty(target, prop, descriptor) {
        if (typeof prop === 'symbol') {
          return Reflect.defineProperty(target, prop, descriptor);
        }
        return Reflect.defineProperty(
          getExtensionUiKit()[key],
          prop,
          descriptor
        );
      },
      has(target, prop) {
        if (typeof prop === 'symbol') return Reflect.has(target, prop);
        return prop in getExtensionUiKit()[key];
      },
      ownKeys(target) {
        return Array.from(
          new Set([
            ...Reflect.ownKeys(target),
            ...Reflect.ownKeys(getExtensionUiKit()[key]),
          ])
        );
      },
      getOwnPropertyDescriptor(target, prop) {
        if (typeof prop === 'symbol') {
          return Reflect.getOwnPropertyDescriptor(target, prop);
        }
        const desc = Object.getOwnPropertyDescriptor(
          getExtensionUiKit()[key],
          prop
        );
        if (!desc) return Reflect.getOwnPropertyDescriptor(target, prop);
        return { ...desc, configurable: true };
      },
    }
  ) as ExtensionUiNamespace;
}

export const Card = createComponentFacade('Card');
export const Panel = createComponentFacade('Panel');
export const Surface = createComponentFacade('Surface');
export const Button = createComponentFacade('Button');
export const ButtonGroup = createComponentFacade('ButtonGroup');
export const Input = createComponentFacade('Input');
export const InputGroup = createComponentFacade('InputGroup');
export const TextField = createComponentFacade('TextField');
export const Select = createComponentFacade('Select');
export const Checkbox = createComponentFacade('Checkbox');
export const ToggleSwitch = createComponentFacade('ToggleSwitch');
export const Slider = createComponentFacade('Slider');
export const Tabs = createComponentFacade('Tabs');
export const TabSelector = createComponentFacade('TabSelector');
export const Dialog = createComponentFacade('Dialog');
export const ConfirmDialog = createComponentFacade('ConfirmDialog');
export const Dropdown = createComponentFacade('Dropdown');
export const Tooltip = createComponentFacade('Tooltip');
export const HoverCard = createComponentFacade('HoverCard');
export const Badge = createComponentFacade('Badge');
export const CountBadge = createComponentFacade('CountBadge');
export const ProgressRing = createComponentFacade('ProgressRing');
export const ProgressPill = createComponentFacade('ProgressPill');
export const Spinner = createComponentFacade('Spinner');
export const Skeleton = createNamespaceFacade('Skeleton');
export const EmptyStatePanel = createComponentFacade('EmptyStatePanel');
export const FileTree = createNamespaceFacade('FileTree');
export const ColorPicker = createNamespaceFacade('ColorPicker');
export const DatePicker = createComponentFacade('DatePicker');
export const CommandMenuShell = createComponentFacade('CommandMenuShell');
export const ViewShell = createComponentFacade('ViewShell');
export const SplitPanel = createComponentFacade('SplitPanel');
export const DiffView = createNamespaceFacade('DiffView');
export const QueryChart = createComponentFacade('QueryChart');
export const Kanban = createComponentFacade('Kanban');
export const Gantt = createNamespaceFacade('Gantt');
export const CodeMirror = createComponentFacade('CodeMirror');
export const LexicalMarkdown = createComponentFacade('LexicalMarkdown');

export const toast: ExtensionToastApi = {
  success: (...args: unknown[]) => getExtensionUiKit().toast.success(...args),
  failure: (...args: unknown[]) => getExtensionUiKit().toast.failure(...args),
  alert: (...args: unknown[]) => getExtensionUiKit().toast.alert(...args),
  loading: (...args: unknown[]) => getExtensionUiKit().toast.loading(...args),
  promise: (...args: unknown[]) => getExtensionUiKit().toast.promise(...args),
  embed: (...args: unknown[]) => getExtensionUiKit().toast.embed(...args),
  custom: (...args: unknown[]) => getExtensionUiKit().toast.custom(...args),
  dismiss: (...args: unknown[]) => getExtensionUiKit().toast.dismiss(...args),
  isNewest: (...args: unknown[]) => getExtensionUiKit().toast.isNewest(...args),
};
