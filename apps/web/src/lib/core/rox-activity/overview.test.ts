import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  beginRoxActivity,
  clearRoxActivity,
  publishRoxStage,
  roxOverview,
  setRoxQueue,
} from './index';

afterEach(() => {
  clearRoxActivity();
  vi.useRealTimers();
});

describe('concurrent Rox activity', () => {
  it('counts sessions once, keeps focused progress and surfaces blockers in either order', () => {
    for (let i = 0; i < 10; i++) publishRoxStage(String(i), 'searching');
    publishRoxStage('2', 'reading');
    setRoxQueue('2', true);
    expect(roxOverview('2')).toMatchObject({
      stage: 'parallel',
      active: 10,
      queued: 1,
      selected: 'reading',
    });
    publishRoxStage('5', 'approval');
    publishRoxStage('3', 'error');
    publishRoxStage('8', 'writing');
    expect(roxOverview('2')).toMatchObject({
      stage: 'approval',
      approvals: 1,
      errors: 1,
      active: 8,
      selected: 'reading',
    });
    const stop = beginRoxActivity('listening');
    expect(roxOverview().stage).toBe('listening');
    stop();
    publishRoxStage('5', 'done');
    expect(roxOverview().stage).toBe('error');
    publishRoxStage('3', 'computing');
    expect(roxOverview().stage).toBe('parallel');
  });
  it('retains queued work across a terminal log entry and releases short-lived results', () => {
    vi.useFakeTimers();
    setRoxQueue('1', true);
    publishRoxStage('1', 'tool');
    publishRoxStage('1', 'done');
    expect(roxOverview('1').selected).toBe('queued');
    setRoxQueue('1', false);
    expect(roxOverview().stage).toBe('done');
    vi.advanceTimersByTime(3500);
    expect(roxOverview().stage).toBe('idle');
  });
  it('expires disconnected workers, preserving those still sending events', () => {
    vi.useFakeTimers();
    publishRoxStage('a', 'computing');
    publishRoxStage('b', 'tool');
    vi.advanceTimersByTime(100000);
    publishRoxStage('b', 'tool');
    vi.advanceTimersByTime(21000);
    expect(roxOverview()).toMatchObject({ stage: 'tool', active: 1 });
    vi.advanceTimersByTime(100000);
    expect(roxOverview().stage).toBe('idle');
  });
  it('isolates accounts, nested operations and late cleanup', () => {
    const old = beginRoxActivity('syncing');
    publishRoxStage('old', 'approval');
    clearRoxActivity();
    const stop = beginRoxActivity('syncing');
    const stop2 = beginRoxActivity('syncing');
    old();
    stop();
    stop();
    expect(roxOverview('old')).toMatchObject({
      stage: 'syncing',
      selected: undefined,
      approvals: 0,
    });
    stop2();
    expect(roxOverview().stage).toBe('idle');
  });
});
