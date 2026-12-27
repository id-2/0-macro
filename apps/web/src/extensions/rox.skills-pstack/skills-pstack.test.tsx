import type { ExtensionManifest } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import mod from './index';
import {
  filterSkills,
  getPackInstructions,
  listPackSkills,
  utf8ByteLength,
} from './model';
import manifest from './rox-extension.json';
import { SettingsPage } from './views';

function makeTestKit(): ExtensionUiKit {
  const passThrough = (props: {
    children?: JSX.Element;
    class?: string;
    'data-testid'?: string;
  }) => (
    <div class={props.class} data-testid={props['data-testid']}>
      {props.children}
    </div>
  );
  const card = Object.assign(passThrough, {
    Header: passThrough,
    Title: passThrough,
    Description: passThrough,
    Body: passThrough,
    Footer: passThrough,
  });
  return {
    Card: card,
    Panel: passThrough,
    Surface: passThrough,
    Button: (props: {
      children?: JSX.Element;
      'data-testid'?: string;
      onClick?: () => void;
    }) => (
      <button
        type="button"
        data-testid={props['data-testid']}
        onClick={() => props.onClick?.()}
      >
        {props.children}
      </button>
    ),
    ButtonGroup: passThrough,
    Input: (props: {
      value?: string;
      placeholder?: string;
      'aria-label'?: string;
      onInput?: (
        event: InputEvent & { currentTarget: HTMLInputElement }
      ) => void;
    }) => (
      <input
        value={props.value ?? ''}
        placeholder={props.placeholder}
        aria-label={props['aria-label']}
        onInput={(event) => props.onInput?.(event)}
      />
    ),
    InputGroup: passThrough,
    TextField: passThrough,
    Select: passThrough,
    Checkbox: passThrough,
    ToggleSwitch: (props: {
      label?: string;
      checked?: boolean;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={props.checked}
          onChange={(event) => props.onChange?.(event.currentTarget.checked)}
        />
        <span>{props.label}</span>
      </label>
    ),
    Slider: passThrough,
    Tabs: (props: {
      options?: Array<{ value: string; label: string }>;
      onChange?: (value: string) => void;
    }) => (
      <div role="tablist">
        <For each={props.options}>
          {(opt) => (
            <button
              type="button"
              role="tab"
              onClick={() => props.onChange?.(opt.value)}
            >
              {opt.label}
            </button>
          )}
        </For>
      </div>
    ),
    TabSelector: passThrough,
    Dialog: passThrough,
    ConfirmDialog: passThrough,
    Dropdown: passThrough,
    Tooltip: passThrough,
    HoverCard: passThrough,
    Badge: passThrough,
    CountBadge: passThrough,
    ProgressRing: passThrough,
    ProgressPill: passThrough,
    Spinner: passThrough,
    Skeleton: {},
    EmptyStatePanel: (props: { description?: string }) => (
      <div>{props.description}</div>
    ),
    FileTree: {},
    ColorPicker: {},
    DatePicker: passThrough,
    CommandMenuShell: passThrough,
    ViewShell: passThrough,
    SplitPanel: passThrough,
    DiffView: {},
    QueryChart: passThrough,
    Kanban: passThrough,
    Gantt: {},
    CodeMirror: passThrough,
    LexicalMarkdown: passThrough,
    toast: {
      success: vi.fn(),
      failure: vi.fn(),
      alert: vi.fn(),
      loading: vi.fn(),
      promise: (v: unknown) => v,
      embed: vi.fn(),
      custom: vi.fn(),
      dismiss: vi.fn(),
      isNewest: () => false,
    },
  };
}

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.skills-pstack', () => {
  it('stays within manifest byte limits and activates all 5 skills and instructions', async () => {
    expect(manifest.manifestVersion).toBe('0.2');
    expect(manifest.execution.server).toBe(false);
    expect(manifest.permissions).toEqual([]);

    const skills = listPackSkills();
    expect(skills.map((s) => s.name)).toEqual([
      'architect',
      'diagnosing-bugs',
      'code-review',
      'blast-radius',
      'figure-it-out',
    ]);
    for (const skill of skills) {
      expect(utf8ByteLength(skill.name)).toBeLessThanOrEqual(64);
      expect(utf8ByteLength(skill.description)).toBeLessThanOrEqual(1024);
      expect(skill.markdownBytes).toBeLessThanOrEqual(64 * 1024);
    }

    const instructions = getPackInstructions();
    expect(instructions).not.toBeNull();
    expect(instructions!.textBytes).toBeLessThanOrEqual(2 * 1024);

    expect(filterSkills(skills, 'downstream').map((s) => s.name)).toEqual([
      'blast-radius',
    ]);

    const th = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: mod,
    });
    await th.activate();
    expect(th.registrations().agentSkill).toBe(5);
    expect(th.registrations().agentInstructions).toBe(1);
    expect(th.registrations().settingsPage).toBe(1);
    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
  });

  it('filters skills, expands markdown previews, and switches to pack instructions tab', () => {
    const fakeHost = {
      context: { signal: new AbortController().signal },
      settings: {
        get: () => false,
        set: async () => {},
        onChange: () => () => {},
      },
      ui: { t: (key: string) => key },
    } as never;

    render(() => <SettingsPage host={fakeHost} />);
    expect(screen.getByTestId('skills-pstack-notice')).toBeTruthy();

    fireEvent.input(screen.getByLabelText('ui_search_placeholder'), {
      target: { value: 'blast' },
    });
    expect(screen.getByTestId('pstack-skill-card-blast-radius')).toBeTruthy();
    expect(screen.queryByTestId('pstack-skill-card-architect')).toBeNull();

    fireEvent.click(screen.getByTestId('pstack-skill-toggle-blast-radius'));
    expect(
      screen.getByTestId('pstack-skill-markdown-blast-radius').textContent
    ).toContain('Search all callers');

    fireEvent.click(screen.getByRole('tab', { name: 'ui_tab_instructions' }));
    expect(
      screen.getByTestId('skills-pstack-instructions').textContent
    ).toContain('blast-radius');
  });
});
