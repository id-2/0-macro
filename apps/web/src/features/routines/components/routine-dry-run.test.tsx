import { fireEvent, render, screen } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { describe, expect, it, vi } from 'vitest';
import type { DryRun } from '../core/dry-run';
import { RoutineDryRun } from './routine-dry-run';

const finished: DryRun = {
  runId: 'run-1',
  state: 'finished',
  byPerson: true,
  current: true,
  drafts: [
    {
      summary: 'Send email to ada@example.com: Report',
      recipients: ['ada@example.com'],
      text: 'All good this week.',
    },
    { summary: 'Send a message to channel:7', recipients: ['channel:7'] },
  ],
};

describe('trying a routine out', () => {
  it('starts one trial at a time and shows what it drafted once it ends', () => {
    const [run, setRun] = createSignal<DryRun>();
    const onStart = vi.fn(() => {
      setRun({ ...finished, state: 'running', drafts: [] });
    });
    const onOpenRun = vi.fn();
    render(() => (
      <RoutineDryRun
        run={run()}
        required={true}
        enabled={false}
        disabled={false}
        onStart={onStart}
        onOpenRun={onOpenRun}
        DraftLine={(props) => <>{props.draft.summary}</>}
      />
    ));

    fireEvent.click(screen.getByRole('button'));
    expect(onStart).toHaveBeenCalledTimes(1);
    const [open, again] = screen.getAllByRole<HTMLButtonElement>('button');
    expect(again.disabled).toBe(true);
    expect(screen.queryAllByRole('listitem')).toHaveLength(0);

    setRun(finished);
    const drafts = screen.getAllByRole('listitem');
    expect(drafts).toHaveLength(2);
    expect(drafts[0].textContent).toContain('All good this week.');
    expect(again.disabled).toBe(false);
    fireEvent.click(open);
    expect(onOpenRun).toHaveBeenCalledWith('run-1');

    // What it drafted then is not what the routine would do now.
    setRun({ ...finished, current: false });
    expect(screen.queryAllByRole('listitem')).toHaveLength(0);
  });
});
