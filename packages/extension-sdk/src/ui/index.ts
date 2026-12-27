/**
 * SolidJS UI kit entrypoint (`@rox-one/extension-sdk/ui`).
 *
 * Host apps register concrete Rox components once via `registerExtensionUiKit`.
 * Extension packages import UI primitives and host hooks from this module.
 * Core `.` and `./testing` entrypoints never import `./ui`, preserving zero-DOM
 * compatibility for server and pure-TS test environments.
 */

export {
  type HostDataState,
  type HostSettingState,
  type HostStorageState,
  type HostTranslateFn,
  type TargetObjectState,
  useHostData,
  useHostSetting,
  useHostStorage,
  useHostTranslate,
  useTargetObject,
} from './hooks';

export {
  Badge,
  Button,
  ButtonGroup,
  Card,
  Checkbox,
  CodeMirror,
  ColorPicker,
  CommandMenuShell,
  ConfirmDialog,
  CountBadge,
  DatePicker,
  Dialog,
  DiffView,
  Dropdown,
  EmptyStatePanel,
  FileTree,
  Gantt,
  HoverCard,
  Input,
  InputGroup,
  Kanban,
  LexicalMarkdown,
  Panel,
  ProgressPill,
  ProgressRing,
  QueryChart,
  Select,
  Skeleton,
  Slider,
  Spinner,
  SplitPanel,
  Surface,
  TabSelector,
  Tabs,
  TextField,
  ToggleSwitch,
  Tooltip,
  toast,
  ViewShell,
} from './primitives';

export {
  type ExtensionToastApi,
  type ExtensionUiComponent,
  type ExtensionUiKit,
  type ExtensionUiKitKey,
  type ExtensionUiNamespace,
  getExtensionUiKit,
  isExtensionUiKitRegistered,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from './registry';
