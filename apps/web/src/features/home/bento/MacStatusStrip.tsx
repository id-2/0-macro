export type MacStatusStripProps = {
  /** Sessions among the listed ones whose agent is at work right now. */
  workingAgents: number;
  syncLabel: string;
};

/**
 * Top status line: flush directly on the panel with a hairline divider and
 * no card slab underneath. It lists only what Home has read.
 */
export function MacStatusStrip(props: MacStatusStripProps) {
  return (
    <div
      data-testid="mac-status-strip"
      class="flex w-full flex-wrap items-center gap-x-3 gap-y-2 border-b border-edge-muted/60 bg-transparent px-1 py-2 text-[11px] font-medium text-ink"
    >
      <span class="flex items-center gap-2">
        <span
          class={`size-2 shrink-0 rounded-full ${
            props.workingAgents > 0 ? 'bg-emerald-500' : 'bg-edge'
          }`}
          aria-hidden="true"
        />
        <span class="tabular-nums">
          Агентов в работе: {props.workingAgents}
        </span>
      </span>
      <span class="h-3 w-px bg-edge-muted/60" aria-hidden="true" />
      <span class="text-ink-muted">{props.syncLabel}</span>
    </div>
  );
}
