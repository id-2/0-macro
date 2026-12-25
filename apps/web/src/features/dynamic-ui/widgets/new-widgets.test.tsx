import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ChoiceAnswerContext, createChoiceAnswerPath } from '../choice-answer';
import { Compose, Render } from '../render';
import { ViewStateProvider } from '../state';
import type { View, Widget } from '../view';

vi.mock('@app/lib/i18n', () => ({
  t: (key: string) => key,
  formatLocale: () => 'en',
}));

vi.mock('@core/mobile/isTouchDevice', () => ({
  isTouchDevice: () => false,
}));

afterEach(cleanup);

describe('dynamic-ui declarative widgets', () => {
  it('renders display widgets as escaped text without raw HTML', () => {
    const widgets: Widget[] = [
      {
        type: 'metric',
        label: 'Revenue',
        value: '$1,240',
        delta: '+12%',
        note: 'MoM',
        tone: 'good',
      },
      {
        type: 'table',
        title: 'Summary',
        columns: ['Item', 'Count'],
        rows: [['<script>alert(1)</script>', '4']],
        caption: 'This week',
      },
      { type: 'progress', label: 'Rollout', value: 40, max: 80, tone: 'info' },
      {
        type: 'gauge',
        label: 'Load',
        value: 65,
        min: 0,
        max: 100,
        unit: '%',
        tone: 'warn',
      },
      {
        type: 'callout',
        title: 'Heads up',
        body: 'Staging resets nightly.',
        tone: 'info',
      },
      {
        type: 'details',
        summary: 'Extra info',
        open: true,
        children: [{ type: 'badge', text: 'Ready', tone: 'good' }],
      },
      {
        type: 'steps',
        title: 'Deploy',
        items: [
          { title: 'Build', detail: 'Compiled', status: 'done' },
          { title: 'Verify', status: 'current' },
        ],
      },
      { type: 'code', code: 'const x = 1;', language: 'ts', title: 'Snippet' },
      {
        type: 'diff',
        path: 'src/a.ts',
        patch: '@@ -1 +1 @@\n-old\n+new',
        style: 'unified',
      },
      {
        type: 'keyValue',
        title: 'Meta',
        entries: [{ key: 'Owner', value: 'Core' }],
      },
      { type: 'divider', label: 'Controls' },
      {
        type: 'segmentedBar',
        title: 'Quota',
        unit: 'GB',
        parts: [
          { label: 'Used', value: 30, tone: 'info' },
          { label: 'Free', value: 70, tone: 'neutral' },
        ],
      },
      {
        type: 'sparkline',
        label: 'Latency',
        values: [12, 18, 10, 14],
        tone: 'good',
        unit: 'ms',
      },
    ];

    render(() => (
      <Compose view={{ title: 'Dashboard', widgets } satisfies View} />
    ));
    expect(document.querySelector('script')).toBeNull();
    expect(screen.getByText('<script>alert(1)</script>')).toBeTruthy();
    expect(screen.getByTestId('dynamic-ui-metric').textContent).toContain(
      '$1,240'
    );
    expect(screen.getByRole('progressbar').getAttribute('aria-valuenow')).toBe(
      '40'
    );
    expect(screen.getByRole('meter').getAttribute('aria-valuenow')).toBe('65');
    expect(screen.getByRole('note').textContent).toContain(
      'Staging resets nightly.'
    );
    expect(screen.getByTestId('dynamic-ui-details').textContent).toContain(
      'Ready'
    );
    expect(screen.getByTestId('dynamic-ui-steps').textContent).toContain(
      'Build'
    );
    expect(screen.getByTestId('dynamic-ui-code').textContent).toContain(
      'const x = 1;'
    );
    expect(screen.getByTestId('dynamic-ui-diff').textContent).toContain('+new');
    expect(screen.getByTestId('dynamic-ui-key-value').textContent).toContain(
      'Core'
    );
    expect(screen.getByRole('separator').textContent).toContain('Controls');
    expect(
      screen.getByTestId('dynamic-ui-segmented-bar').textContent
    ).toContain('30 GB');
    expect(screen.getByTestId('dynamic-ui-sparkline').textContent).toContain(
      '14 ms'
    );
  });

  it('blocks non-https image urls and allows https images', () => {
    render(() => (
      <div>
        <Render
          node={{
            type: 'image',
            url: 'javascript:alert(1)',
            alt: 'Unsafe',
          }}
        />
        <Render
          node={{
            type: 'image',
            url: 'https://example.com/chart.png',
            alt: 'Safe chart',
            caption: 'Latest run',
          }}
        />
      </div>
    ));
    expect(screen.getByTestId('dynamic-ui-image-blocked')).toBeTruthy();
    const img = screen.getByAltText('Safe chart') as HTMLImageElement;
    expect(img.getAttribute('src')).toBe('https://example.com/chart.png');
    expect(screen.getByText('Latest run')).toBeTruthy();
  });

  it('wires reactive $state across input, toggle, tabs, metric and buttons', () => {
    const view: View = {
      state: { $tier: 'free', enabled: false, activeTab: 'overview' },
      widgets: [
        { type: 'metric', label: 'Tier', value: 'fallback', bind: '$tier' },
        {
          type: 'input',
          bind: 'tier',
          label: 'Tier input',
          placeholder: 'Enter tier',
        },
        { type: 'toggle', bind: 'enabled', label: 'Feature flag' },
        {
          type: 'tabs',
          title: 'Sections',
          bind: 'activeTab',
          items: [
            {
              value: 'overview',
              label: 'Overview',
              children: [{ type: 'badge', text: 'Overview body' }],
            },
            {
              value: 'details',
              label: 'Details',
              children: [{ type: 'badge', text: 'Details body' }],
            },
          ],
        },
        {
          type: 'button',
          label: 'Upgrade',
          variant: 'primary',
          action: { kind: 'setState', key: '$tier', value: 'pro' },
        },
        {
          type: 'button',
          label: 'Reset',
          variant: 'outline',
          action: { kind: 'resetState' },
        },
      ],
    };

    render(() => <Compose view={view} />);
    expect(screen.getByTestId('dynamic-ui-metric').textContent).toContain(
      'free'
    );

    const input = screen.getByLabelText('Tier input') as HTMLInputElement;
    fireEvent.input(input, { target: { value: 'team' } });
    expect(screen.getByTestId('dynamic-ui-metric').textContent).toContain(
      'team'
    );

    fireEvent.click(screen.getByRole('button', { name: 'Upgrade' }));
    expect(screen.getByTestId('dynamic-ui-metric').textContent).toContain(
      'pro'
    );

    fireEvent.click(screen.getByRole('button', { name: 'Reset' }));
    expect(screen.getByTestId('dynamic-ui-metric').textContent).toContain(
      'free'
    );

    const toggle = screen.getByRole('switch', { name: 'Feature flag' });
    expect(toggle.getAttribute('aria-checked')).toBe('false');
    fireEvent.click(toggle);
    expect(toggle.getAttribute('aria-checked')).toBe('true');

    expect(screen.getByText('Overview body')).toBeTruthy();
    fireEvent.click(screen.getByRole('radio', { name: 'Details' }));
    expect(screen.getByText('Details body')).toBeTruthy();
  });

  it('supports submitChoice buttons and disables unsafe openUrl actions', () => {
    const deliver = vi.fn(async () => {});
    const path = createChoiceAnswerPath(deliver);
    render(() => (
      <ChoiceAnswerContext.Provider value={path}>
        <ViewStateProvider initial={{ count: 1 }}>
          <Render
            node={{
              type: 'button',
              label: 'Approve',
              variant: 'primary',
              action: {
                kind: 'submitChoice',
                choiceId: 'approval',
                values: ['yes'],
              },
            }}
          />
          <Render
            node={{
              type: 'button',
              label: 'Bad link',
              action: {
                kind: 'openUrl',
                url: 'javascript:alert(1)',
              },
            }}
          />
          <Render
            node={{
              type: 'slider',
              bind: 'count',
              label: 'Count',
              min: 1,
              max: 10,
              step: 1,
            }}
          />
        </ViewStateProvider>
      </ChoiceAnswerContext.Provider>
    ));

    const bad = screen.getByRole('button', {
      name: 'Bad link',
    }) as HTMLButtonElement;
    expect(bad.disabled).toBe(true);

    fireEvent.click(screen.getByRole('button', { name: 'Approve' }));
    expect(deliver).toHaveBeenCalledWith({
      choiceId: 'approval',
      values: ['yes'],
    });
    expect(screen.getByTestId('dynamic-ui-slider').textContent).toContain('1');
  });
});
