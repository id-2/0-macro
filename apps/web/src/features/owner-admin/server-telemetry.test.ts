import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  appendTrend,
  dashboardFrameUrl,
  fetchServerTelemetry,
  filterContainers,
} from './server-telemetry';

describe('dashboardFrameUrl', () => {
  it('opens a private Grafana Cloud dashboard in kiosk mode', () => {
    expect(dashboardFrameUrl(' https://acme.grafana.net/d/abc?orgId=1 ')).toBe(
      'https://acme.grafana.net/d/abc?orgId=1&kiosk=tv'
    );
  });

  it.each([
    'https://acme.grafana.net/public-dashboards/abc',
    'https://acme.grafana.net/d/abc?kiosk=1',
    'https://metrics.example.com/d/abc',
  ])('keeps %s as it is', (link) => {
    expect(dashboardFrameUrl(link)).toBe(link);
  });

  it.each(['', 'not a link', 'javascript:alert(1)', 'data:text/html,hi'])(
    'refuses to frame %j',
    (link) => {
      expect(dashboardFrameUrl(link)).toBe('');
    }
  );

  it('changes the address on reload and keeps the hash', () => {
    expect(dashboardFrameUrl('https://metrics.example.com/d/abc#top', 2)).toBe(
      'https://metrics.example.com/d/abc?_r=2#top'
    );
  });
});

describe('filterContainers', () => {
  const containers = [
    { name: 'postgres', status: 'Up 2 days', health: 'healthy' },
    { name: 'email', status: 'Exited (1)', health: 'exited' },
    { name: 'storage', status: 'Up 1 hour', health: 'unhealthy' },
  ];
  const names = (search: string, onlyProblems: boolean) =>
    filterContainers(containers, search, onlyProblems).map(({ name }) => name);

  it('matches the name or the status, ignoring case', () => {
    expect(names(' POST ', false)).toEqual(['postgres']);
    expect(names('up', false)).toEqual(['postgres', 'storage']);
  });

  it('combines the search with the problem filter', () => {
    expect(names('', true)).toEqual(['email', 'storage']);
    expect(names('up', true)).toEqual(['storage']);
  });
});

it('keeps the last 24 trend samples', () => {
  const full = Array.from({ length: 24 }, (_, index) => index);
  expect(appendTrend([], 5)).toEqual([5]);
  expect(appendTrend(full, 24)).toEqual([...full.slice(1), 24]);
});

describe('fetchServerTelemetry', () => {
  afterEach(() => vi.unstubAllGlobals());

  it("explains the app's own page in place of telemetry", async () => {
    vi.stubGlobal('fetch', async () => new Response('<!doctype html>'));
    await expect(fetchServerTelemetry()).rejects.toThrow(
      'сервис телеметрии не подключён'
    );
  });
});
