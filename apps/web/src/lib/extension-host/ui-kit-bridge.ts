/**
 * Registers Rox's real SolidJS `@ui` and feature components into
 * `@rox-one/extension-sdk/ui`.
 *
 * Phase 3 glue call site: invoke `initExtensionUiKit()` once inside
 * `ExtensionHostProvider` in `apps/web/src/lib/extension-host/extension-host.tsx`
 * before rendering extension views.
 */

import { DiffView } from '@app/components/diff-view';
import { Gantt } from '@app/components/gantt/gantt';
import {
  Kanban,
  KanbanCard,
  KanbanCardInsertion,
  KanbanHandle,
  KanbanLane,
} from '@app/components/kanban/kanban';
import { ViewShell } from '@app/components/view-shell';
import { QueryChart } from '@app/features/database-query/components/query-chart';
import { CodeMirror } from '@block-code/component/CodeMirror';
import { SplitPanel } from '@components/app/split-panel';
import { MarkdownShell } from '@core/component/LexicalMarkdown/builder/MarkdownShell';
import { StaticMarkdown } from '@core/component/LexicalMarkdown/component/core/StaticMarkdown';
import { toast } from '@core/component/Toast/Toast';
import {
  type ExtensionUiKit,
  isExtensionUiKitRegistered,
  registerExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import {
  Badge,
  Button,
  ButtonGroup,
  Card,
  Checkbox,
  ColorPicker,
  CommandMenuShell,
  ConfirmDialog,
  CountBadge,
  DatePicker,
  Dialog,
  Dropdown,
  EmptyStatePanel,
  HoverCard,
  Input,
  InputGroup,
  Panel,
  ProgressPill,
  ProgressRing,
  Select,
  Skeleton,
  Slider,
  Spinner,
  Surface,
  TabSelector,
  Tabs,
  TextField,
  ToggleSwitch,
  Tooltip,
} from '@ui';
import { FileTree } from '@ui/components/FileTree';

const KanbanCompound = Object.assign(Kanban, {
  Lane: KanbanLane,
  Card: KanbanCard,
  Handle: KanbanHandle,
  CardInsertion: KanbanCardInsertion,
});

const LexicalMarkdownCompound = Object.assign(StaticMarkdown, {
  StaticMarkdown,
  MarkdownShell,
});

const ROX_EXTENSION_UI_KIT: ExtensionUiKit = {
  Card,
  Panel,
  Surface,
  Button,
  ButtonGroup,
  Input,
  InputGroup,
  TextField,
  Select,
  Checkbox,
  ToggleSwitch,
  Slider,
  Tabs,
  TabSelector,
  Dialog,
  ConfirmDialog,
  Dropdown,
  Tooltip,
  HoverCard,
  Badge,
  CountBadge,
  ProgressRing,
  ProgressPill,
  Spinner,
  Skeleton,
  EmptyStatePanel,
  FileTree,
  ColorPicker,
  DatePicker,
  CommandMenuShell,
  ViewShell,
  SplitPanel,
  DiffView,
  QueryChart,
  Kanban: KanbanCompound,
  Gantt,
  CodeMirror,
  LexicalMarkdown: LexicalMarkdownCompound,
  toast,
};

/**
 * Idempotently installs Rox's SolidJS UI kit into `@rox-one/extension-sdk/ui`.
 */
export function initExtensionUiKit(): ExtensionUiKit {
  if (!isExtensionUiKitRegistered()) {
    registerExtensionUiKit(ROX_EXTENSION_UI_KIT);
  }
  return ROX_EXTENSION_UI_KIT;
}
