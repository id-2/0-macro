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
  const dispatch = (props: unknown): unknown => {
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
    has(_target, prop) {
      return prop in getExtensionUiKit()[key];
    },
    ownKeys() {
      return Reflect.ownKeys(getExtensionUiKit()[key]);
    },
    getOwnPropertyDescriptor(_target, prop) {
      const desc = Object.getOwnPropertyDescriptor(
        getExtensionUiKit()[key],
        prop
      );
      if (!desc) return undefined;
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
      get(_target, prop) {
        if (typeof prop === 'symbol') return undefined;
        return getExtensionUiKit()[key][prop];
      },
      has(_target, prop) {
        return prop in getExtensionUiKit()[key];
      },
      ownKeys() {
        return Reflect.ownKeys(getExtensionUiKit()[key]);
      },
      getOwnPropertyDescriptor(_target, prop) {
        const desc = Object.getOwnPropertyDescriptor(
          getExtensionUiKit()[key],
          prop
        );
        if (!desc) return undefined;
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
