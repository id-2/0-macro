import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  type ChoiceAnswer,
  ChoiceAnswerContext,
  createChoiceAnswerPath,
} from '../choice-answer';
import { Chart } from './Chart';
import { Choice } from './Choice';

vi.mock('@app/lib/i18n', () => ({
  t: (key: string) => key,
  formatLocale: () => 'en',
}));

beforeEach(() => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const options = [
  { value: 'a', label: 'A' },
  { value: 'b', label: 'B' },
];

function settle() {
  return new Promise<void>((resolve) => queueMicrotask(resolve));
}

describe('choice', () => {
  it('sends exactly one answer when Send is pressed twice', async () => {
    const delivered: ChoiceAnswer[] = [];
    const deliver = vi.fn(async (answer: ChoiceAnswer) => {
      delivered.push(answer);
    });
    const path = createChoiceAnswerPath(deliver);
    render(() => (
      <ChoiceAnswerContext.Provider value={path}>
        <Choice choiceId="plan" prompt="Which plan?" options={options} />
      </ChoiceAnswerContext.Provider>
    ));
    fireEvent.click(screen.getByLabelText('B'));
    const send = screen.getByRole('button');
    fireEvent.click(send);
    fireEvent.click(send);
    await settle();
    fireEvent.click(send);
    expect(deliver).toHaveBeenCalledTimes(1);
    expect(delivered).toEqual([{ choiceId: 'plan', values: ['b'] }]);
    expect(path.state()).toBe('sent');
    expect(screen.getByRole('status').textContent).toBe(
      'dynamicUiWidgets.choiceSent'
    );
    expect((screen.getByLabelText('A') as HTMLInputElement).disabled).toBe(
      true
    );
  });

  it('renders read-only outside a card that can take an answer', () => {
    render(() => (
      <Choice choiceId="plan" prompt="Which plan?" options={options} />
    ));
    expect(screen.queryByRole('button')).toBeNull();
    expect((screen.getByLabelText('A') as HTMLInputElement).disabled).toBe(
      true
    );
  });

  it('ends the card when the agent no longer waits', async () => {
    const path = createChoiceAnswerPath(async () => {
      throw { code: 'too_late' };
    });
    path.send({ choiceId: 'plan', values: ['a'] });
    await settle();
    await settle();
    path.send({ choiceId: 'plan', values: ['a'] });
    expect(path.state()).toBe('failed');
    expect(path.errorCode()).toBe('too_late');
  });

  it('counts an answer the server already holds as sent', async () => {
    const deliver = vi.fn(async () => {
      throw { code: 'idempotency_key_reused' };
    });
    const path = createChoiceAnswerPath(deliver);
    path.send({ choiceId: 'plan', values: ['a'] });
    await settle();
    await settle();
    path.send({ choiceId: 'plan', values: ['a'] });
    expect(deliver).toHaveBeenCalledTimes(1);
    expect(path.state()).toBe('sent');
  });

  it('keeps a script in a prompt or label as text', () => {
    render(() => (
      <Choice
        choiceId="x"
        prompt="<img src=x onerror=alert(1)>"
        options={[
          { value: 'a', label: '<script>alert(1)</script>' },
          { value: 'b', label: 'B' },
        ]}
      />
    ));
    expect(document.querySelector('script')).toBeNull();
    expect(document.querySelector('img')).toBeNull();
    expect(screen.getByText('<script>alert(1)</script>')).toBeTruthy();
  });
});

describe('chart', () => {
  it('draws one bar per value and labels as text', async () => {
    render(() => (
      <Chart
        type="chart"
        kind="bar"
        title="Hours"
        labels={['Mon', '<b>Tue</b>']}
        series={[{ name: 'Hours', values: [3, 1.5] }]}
      />
    ));
    await waitFor(() => expect(document.querySelector('svg')).toBeTruthy());
    expect(document.querySelectorAll('svg rect').length).toBeGreaterThanOrEqual(
      2
    );
    expect(document.querySelector('b')).toBeNull();
    expect(screen.getByText('<b>Tue</b>')).toBeTruthy();
  });

  it('draws one line per series', async () => {
    render(() => (
      <Chart
        type="chart"
        kind="line"
        title="Series"
        labels={['Mon', 'Tue']}
        series={[
          { name: 'A', values: [1, 2] },
          { name: 'B', values: [2, 1] },
        ]}
      />
    ));
    await waitFor(() => expect(document.querySelector('svg')).toBeTruthy());
    expect(document.querySelectorAll('svg path').length).toBeGreaterThanOrEqual(2);
  });
});
