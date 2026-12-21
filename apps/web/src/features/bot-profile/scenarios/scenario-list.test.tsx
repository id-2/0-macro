/**
 * @vitest-environment jsdom
 */

import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest';
import type { Scenario, ScenarioNeed } from './catalog';
import { type KnownServices, missingNeed, scenarioLibrary } from './library';
import { ScenarioList } from './scenario-list';

beforeAll(() => setInterfaceLanguage('en'));
afterEach(cleanup);
afterAll(() => setInterfaceLanguage(DEFAULT_LANGUAGE));

function renderList(services: KnownServices, canInsert = true) {
  const used: string[] = [];
  const connected: ScenarioNeed[] = [];
  const [pendingId, setPendingId] = createSignal<string>();
  const show = (scenario: Scenario) => {
    const need = missingNeed(scenario, services);
    return {
      scenario,
      title: scenario.id,
      text: '',
      missing: need && { need, service: need },
    };
  };
  render(() => (
    <ScenarioList
      library={scenarioLibrary({ services, addedBots: [], botCount: 1 })}
      show={show}
      canInsert={canInsert}
      pendingId={pendingId()}
      onUse={(scenario) => used.push(scenario.id)}
      onConnect={(need) => connected.push(need)}
    />
  ));
  return { used, connected, setPendingId };
}

const button = (name: string) =>
  screen.getByRole<HTMLButtonElement>('button', { name });

describe('ScenarioList', () => {
  it('offers to connect what is missing in place of the action', () => {
    const { used, connected } = renderList({ mail: false });
    fireEvent.click(button('Show more'));

    expect(
      screen.queryByRole('button', { name: 'Insert: waiting_for_me' })
    ).toBeNull();
    fireEvent.click(button('Connect mail for “waiting_for_me”'));

    expect(connected).toEqual(['mail']);
    expect(used).toEqual([]);
  });

  it('shows six at first, then all, then six again', () => {
    renderList({});
    expect(screen.getAllByRole('listitem')).toHaveLength(6);

    fireEvent.click(button('Show more'));
    expect(screen.getAllByRole('listitem')).toHaveLength(20);

    fireEvent.click(button('Show fewer'));
    expect(screen.getAllByRole('listitem')).toHaveLength(6);
  });

  it('inserts nothing before the message field is there', () => {
    const { used } = renderList({}, false);

    expect(button('Insert: waiting_for_me').disabled).toBe(true);
    fireEvent.click(button('Set up: morning_mail'));

    expect(used).toEqual(['morning_mail']);
  });

  it('makes one automation at a time', () => {
    const { used, setPendingId } = renderList({});
    setPendingId('morning_mail');

    expect(button('Set up: morning_mail').disabled).toBe(true);
    expect(button('Set up: day_tasks').disabled).toBe(true);
    fireEvent.click(button('Insert: fit_today'));

    expect(used).toEqual(['fit_today']);
  });
});
