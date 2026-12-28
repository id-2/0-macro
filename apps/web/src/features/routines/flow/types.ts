import type { Point } from '@rox-one/graphics';

/** Display-only data. No model instructions, tool parameters or source code. */
export type FlowCanvasNode = {
  readonly id: string;
  readonly label: string;
  readonly kind: 'code' | 'agent';
  readonly status?: string;
  readonly tone?: 'ok' | 'error' | 'active' | 'idle';
};

export type FlowLayout = Readonly<Record<string, Point>>;

export type FlowCanvasLabels = Readonly<{
  board: string;
  code: string;
  agent: string;
  input: string;
  output: string;
  zoomIn: string;
  zoomOut: string;
  fit: string;
  undo: string;
  redo: string;
  earlier: string;
  later: string;
  connectHint: string;
  cancel: string;
  invalid: string;
  readOnly: string;
  empty: string;
  help: string;
}>;

export type FlowCanvasProps = {
  /** Change for another board or history snapshot. Stable during draft editing. */
  readonly boardKey: string;
  readonly nodes: readonly FlowCanvasNode[];
  readonly layout: FlowLayout;
  readonly selectedId?: string;
  readonly readOnly?: boolean;
  /** Keep layout editable but protect execution order while enabled. */
  readonly orderLocked?: boolean;
  readonly busy?: boolean;
  readonly labels: FlowCanvasLabels;
  readonly onSelect: (id: string) => void;
  /** The host updates controlled layout immediately, then persists separately. */
  readonly onLayout: (layout: FlowLayout) => void;
  /** Resolve true after the controlled order changes. False vetoes the edit. */
  readonly onReorder: (ids: readonly string[]) => boolean | Promise<boolean>;
};
