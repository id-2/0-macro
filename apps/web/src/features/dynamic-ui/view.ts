/**
 * The dynamic-UI view, as `crates/ai/sessions/dynamic_ui` defines it. The server decodes
 * every view before the browser sees it, so the renderer takes the view as it
 * is serialized. Run `just gen-dynamic-ui-types` after changing a widget.
 */

import type {
  AgendaEvent_Serialize,
  ButtonAction,
  ButtonTone,
  CardItemType,
  ControlOption,
  DiffMode,
  EntityRef,
  KeyValueEntry,
  Query_Serialize,
  SegmentPart_Serialize,
  StateValue,
  StepItem_Serialize,
  StepStatus,
  TabPanel_Serialize,
  TagNode_Serialize,
  Tone,
  View_Serialize,
  Widget_Serialize,
} from './generated/types';

export type {
  ButtonAction,
  ButtonTone,
  CardItemType,
  ControlOption,
  DiffMode,
  EntityRef,
  KeyValueEntry,
  StateValue,
  StepStatus,
  Tone,
};
export type AgendaEvent = AgendaEvent_Serialize;
export type SegmentPart = SegmentPart_Serialize;
export type StepItem = StepItem_Serialize;
export type TabPanel = TabPanel_Serialize;
export type TagNode = TagNode_Serialize;
export type Query = Query_Serialize;
export type View = View_Serialize;
export type Widget = Widget_Serialize;

export type WidgetType = Widget['type'];

/** Narrow a `Widget` to a specific variant by its `type`. */
export type WidgetOf<T extends WidgetType> = Extract<Widget, { type: T }>;
