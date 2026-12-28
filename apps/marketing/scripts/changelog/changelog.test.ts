import { describe, expect, it } from 'vitest';
import type { Changelog } from '../../src/features/changelog/core/changelog';
import { buildChangelog, type LiveBuild, type MergedPull } from './build';
import {
  type FetchJson,
  readLiveBuild,
  readLiveManifest,
  readMergedPulls,
} from './github';
import { parseNotesFile, parsePullBody } from './notes';

const sha = (digit: string) => digit.repeat(40);
const EMPTY: Changelog = {
  repository: 'acme/app',
  since: sha('0'),
  releases: [],
};

const note = (line: string) => `## Why\nText.\n\n## Что нового\n\n${line}\n`;

const pull = (
  number: number,
  change: Partial<MergedPull> = {}
): MergedPull => ({
  number,
  title: `feat(chat): change ${number}`,
  body: note(`- Новое · Чат: Изменение ${number}. Пояснение.`),
  labels: [],
  mergeCommit: `${number}`.padEnd(40, 'a'),
  mergedAt: `2026-01-01T00:00:${String(number).padStart(2, '0')}Z`,
  ...change,
});

const live = (digit: string, date: string, pulls: MergedPull[]): LiveBuild => ({
  sha: sha(digit),
  date,
  commits: new Set(pulls.map((item) => item.mergeCommit)),
});

const build = (
  pulls: MergedPull[],
  liveBuild: LiveBuild | undefined,
  previous = EMPTY,
  notesFile = ''
) =>
  buildChangelog({
    previous,
    pulls,
    live: liveBuild,
    notes: parseNotesFile(notesFile),
  });

const listed = (changelog: Changelog) =>
  changelog.releases.map((release) => [
    release.date,
    release.entries.map((entry) => entry.pull),
  ]);

describe('what is live', () => {
  const [one, two, three] = [pull(1), pull(2), pull(3)];
  const first = build([one, two], live('1', '2026-01-10', [one])).changelog;

  it('lists only merged changes that the live app contains', () => {
    const { changelog, report } = build(
      [one, two],
      live('1', '2026-01-10', [one])
    );
    expect(listed(changelog)).toEqual([['2026-01-10', [1]]]);
    expect(report.waiting).toEqual([2]);
  });

  it('puts later changes into a new release and keeps the old one', () => {
    const { changelog, report } = build(
      [one, two, three],
      live('2', '2026-01-12', [one, two]),
      first
    );
    expect(listed(changelog)).toEqual([
      ['2026-01-12', [2]],
      ['2026-01-10', [1]],
    ]);
    expect(report.added).toEqual([2]);
  });

  it('changes nothing when it runs again on the same build', () => {
    expect(
      build([one, two], live('1', '2026-01-10', [one]), first).changelog
    ).toEqual(first);
  });

  it('adds no release for a rebuild without merged changes', () => {
    expect(
      build([one, two], live('9', '2026-01-11', [one]), first).changelog
    ).toEqual(first);
  });

  it('withdraws what a rollback took out of the live app', () => {
    const second = build(
      [one, two],
      live('2', '2026-01-12', [one, two]),
      first
    ).changelog;
    const { changelog, report } = build(
      [one, two],
      live('1', '2026-01-10', [one]),
      second
    );
    expect(changelog).toEqual(first);
    expect(report.withdrawn).toEqual([2]);
  });

  it('returns to a listed build without repeating the release', () => {
    const both = live('2', '2026-01-12', [one, two]);
    const second = build([one, two], both).changelog;
    const back = build(
      [one, two],
      live('1', '2026-01-10', [one]),
      second
    ).changelog;
    expect(build([one, two], both, back).changelog).toEqual(second);
  });

  it('keeps the releases when the live build cannot be recognised', () => {
    expect(listed(build([one, two], undefined, first).changelog)).toEqual([
      ['2026-01-10', [1]],
    ]);
  });

  it('refuses to run when GitHub no longer returns a listed change', () => {
    expect(() => build([two], live('1', '2026-01-10', [two]), first)).toThrow(
      'already listed: 1'
    );
  });
});

describe('what readers see', () => {
  const publish = (change: Partial<MergedPull>, notesFile = '') => {
    const item = pull(1, change);
    return build([item], live('1', '2026-01-10', [item]), EMPTY, notesFile);
  };
  const entries = (result: ReturnType<typeof publish>) =>
    result.changelog.releases.flatMap((release) => release.entries);

  it('asks for a note when a visible change has none', () => {
    const result = publish({ body: 'No section' });
    expect(entries(result)).toEqual([]);
    expect(result.report.missing).toEqual([1]);
  });

  it('stays silent about internal work without a note', () => {
    const result = publish({ title: 'ci: faster cache', body: '' });
    expect(entries(result)).toEqual([]);
    expect(result.report.missing).toEqual([]);
  });

  it.each([
    ['title', { title: 'fix(auth): close sessions' }],
    ['label', { labels: ['security'] }],
    ['note', { body: note('- Исправлено · Чат: Ключ больше не виден.') }],
    [
      'description',
      { body: `Closes a leak.\n${note('- Исправлено · Чат: Имена.')}` },
    ],
    ['change without a note', { title: 'fix: rotate tokens', body: '' }],
  ])('holds a security-related %s until a person allows it', (_, change) => {
    const result = publish(change);
    expect(entries(result)).toEqual([]);
    expect(result.report.held).toEqual([1]);
    expect(result.report.missing).toEqual([]);
  });

  it.each([
    'Защита сообщений',
    'Обход двухфакторной проверки закрыт',
    'Поле access_token',
    'Поле apiKey',
    'Session fixation',
    'Права участников канала',
  ])('holds a note about "%s"', (title) => {
    const body = note(`- Исправлено · Чат: ${title}.`);
    expect(publish({ body }).report.held).toEqual([1]);
  });

  it('publishes nothing from a note with a wrapped line', () => {
    const body = note('- Новое · Чат: Поиск. Находит сообщения и\nвложения.');
    const result = publish({ body });
    expect(entries(result)).toEqual([]);
    expect(result.report.malformed).toEqual([{ pull: 1, line: 'вложения.' }]);
  });

  it('does not take ordinary words for security', () => {
    const body = note(
      '- Улучшено · Чат: Включение звука. Кнопка справа доступна на телефоне, правки видны сразу.'
    );
    expect(entries(publish({ body }))).toHaveLength(1);
  });

  it('publishes a held change only from a reviewed note', () => {
    const change = { title: 'fix(auth): keep the session' };
    const line = '- Исправлено · Настройки: Вход не сбрасывается.';
    expect(entries(publish(change, `## #1\n${line}\n`))).toEqual([]);
    expect(entries(publish(change, `## #1 проверено\n${line}\n`))).toEqual([
      {
        kind: 'fixed',
        areas: ['Настройки'],
        title: 'Вход не сбрасывается',
        text: '',
        pull: 1,
      },
    ]);
  });

  it('rewrites a published text when its note is corrected', () => {
    const item = pull(1);
    const build1 = live('1', '2026-01-10', [item]);
    const before = build([item], build1).changelog;
    const after = build(
      [item],
      build1,
      before,
      '## #1\n- Улучшено · Чат: Новый текст.\n'
    ).changelog;
    expect(after.releases[0].entries[0].title).toBe('Новый текст');
    expect(after.releases[0].date).toBe('2026-01-10');
  });

  it('lists new things first, then improvements, then fixes', () => {
    const body = note(
      [
        '- Исправлено · Чат: В.',
        '- Улучшено · Чат: Б.',
        '- Новое · Чат: А.',
      ].join('\n')
    );
    expect(entries(publish({ body })).map((entry) => entry.title)).toEqual([
      'А',
      'Б',
      'В',
    ]);
  });
});

describe('reverts', () => {
  const original = pull(1);
  const other = pull(2);
  const revert = pull(3, {
    title: 'revert: take it back out',
    body: `Reverts merge commit \`${original.mergeCommit.slice(0, 10)}\`. The tree equals \`${other.mergeCommit.slice(0, 10)}\`.`,
  });

  it('hides a change that was taken back before it went live', () => {
    const all = [original, other, revert];
    const { changelog, report } = build(all, live('1', '2026-01-10', all));
    expect(listed(changelog)).toEqual([['2026-01-10', [2]]]);
    expect(report.cancelled.toSorted()).toEqual([1, 3]);
  });

  it('brings the change back when the revert itself is reverted', () => {
    const again = pull(4, {
      title: 'Revert "revert: take it back out"',
      body: 'Reverts acme/app#3',
    });
    const all = [original, other, revert, again];
    const { changelog } = build(all, live('1', '2026-01-10', all));
    expect(listed(changelog)).toEqual([['2026-01-10', [1, 2]]]);
  });

  it('removes a change that readers saw and asks for a note', () => {
    const before = build(
      [original],
      live('1', '2026-01-10', [original])
    ).changelog;
    const { changelog, report } = build(
      [original, revert],
      live('2', '2026-01-11', [original, revert]),
      before
    );
    expect(changelog.releases.flatMap((item) => item.entries)).toEqual([]);
    expect(report.cancelled).toEqual([1]);
    expect(report.missing).toEqual([3]);
  });

  it.each([
    ['several numbers', 'revert: both', 'Reverts #1 and reverts acme/app#2.'],
    ['an ordinary title', 'fix: back out', 'Why.\n\nReverts #1, #2'],
  ])('reads a revert with %s', (_, title, body) => {
    const all = [original, other, pull(3, { title, body })];
    const { report } = build(all, live('1', '2026-01-10', all));
    expect(report.cancelled).toEqual([1, 2, 3]);
  });

  it('does not take a mention of another revert for a revert', () => {
    const mention = pull(3, {
      body: `This follows #2, which reverts #1.\n${note('- Новое · Чат: Текст.')}`,
    });
    const all = [original, other, mention];
    const { report } = build(all, live('1', '2026-01-10', all));
    expect(report.cancelled).toEqual([]);
  });
});

describe('note format', () => {
  it('reads several areas and keeps a number with a dot in the title', () => {
    expect(
      parsePullBody(note('- Новое · Чат, Агенты: Модель 3.5 в чате. Быстрее.'))
        ?.notes
    ).toEqual([
      {
        kind: 'new',
        areas: ['Чат', 'Агенты'],
        title: 'Модель 3.5 в чате',
        text: 'Быстрее.',
      },
    ]);
  });

  it.each([
    ['unknown kind', '- Важно · Чат: Текст.'],
    ['unknown area', '- Новое · Склад: Текст.'],
    ['web address', '- Новое · Чат: Смотрите https://example.com.'],
    ['mail address', '- Новое · Чат: Пишите на user@example.com.'],
    ['markup', '- Новое · Чат: <b>Текст</b>.'],
    ['plain text', 'Просто текст'],
  ])('reports a line with an %s instead of publishing it', (_, line) => {
    const parsed = parsePullBody(note(line));
    expect(parsed?.notes).toEqual([]);
    expect(parsed?.malformed).toEqual([line]);
  });

  it('treats an untouched template as no note', () => {
    expect(parsePullBody(note('<!-- - Новое · Чат: Пример. -->'))).toBe(
      undefined
    );
  });

  it.each([
    ['closed', '<!--\n## Что нового\n\n- Новое · Чат: Пример.\n-->'],
    ['open', '## Что нового\n<!--\n- Новое · Чат: Пример.'],
  ])('never publishes text from a comment left %s', (_, body) => {
    expect(parsePullBody(body)).toBe(undefined);
  });

  it('ignores the signature of a tool after the section', () => {
    expect(parsePullBody(`${note('нет')}\n🤖 Generated by a tool`)).toEqual({
      notes: [],
      malformed: [],
      internal: true,
      reviewed: false,
    });
  });

  it('stops the section at the next heading', () => {
    const body = `${note('- Новое · Чат: Текст.')}\n## Risks\n\n- Не для страницы`;
    expect(parsePullBody(body)?.malformed).toEqual([]);
  });

  it('refuses a notes file with a repeated or unknown heading', () => {
    expect(() => parseNotesFile('## #1\nнет\n## #1\nнет\n')).toThrow('twice');
    expect(() => parseNotesFile('## #1 готово\nнет\n')).toThrow('Unknown');
  });
});

describe('GitHub and the live manifest', () => {
  it('ignores a build that carries a label instead of a commit', async () => {
    const fetchJson: FetchJson = async () => ({
      gitSha: 'local-build',
      bundleBuild: 1,
    });
    expect(await readLiveManifest(fetchJson, 'manifest')).toEqual({
      label: 'local-build',
    });
  });

  it('dates a build by the day in Moscow', async () => {
    const fetchJson: FetchJson = async () => ({
      gitSha: sha('1'),
      bundleBuild: Date.parse('2026-01-09T22:30:00Z'),
    });
    expect(await readLiveManifest(fetchJson, 'manifest')).toEqual({
      sha: sha('1'),
      date: '2026-01-10',
    });
  });

  it('collects every page of commits', async () => {
    const commits = Array.from({ length: 150 }, (_, index) => ({
      sha: `c${index}`,
    }));
    const fetchJson: FetchJson = async (url) => {
      const page = Number(new URL(url).searchParams.get('page'));
      return {
        total_commits: commits.length,
        commits: commits.slice((page - 1) * 100, page * 100),
      };
    };
    const build150 = await readLiveBuild(fetchJson, 'acme/app', sha('0'), {
      sha: sha('1'),
      date: '2026-01-10',
    });
    expect(build150.commits.size).toBe(150);
  });

  it('fails instead of returning a partial list of commits', async () => {
    const fetchJson: FetchJson = async () => ({
      total_commits: 5,
      commits: [],
    });
    await expect(
      readLiveBuild(fetchJson, 'acme/app', sha('0'), {
        sha: sha('1'),
        date: '2026-01-10',
      })
    ).rejects.toThrow('0 of 5');
  });

  it('skips pull requests that were closed without merging', async () => {
    const response = {
      number: 1,
      title: 'feat: x',
      body: null,
      labels: [],
      merged_at: null,
      merge_commit_sha: sha('1'),
    };
    const fetchJson: FetchJson = async () => [
      response,
      { ...response, number: 2, merged_at: '2026-01-01T00:00:00Z' },
    ];
    const pulls = await readMergedPulls(fetchJson, 'acme/app');
    expect(pulls.map((item) => item.number)).toEqual([2]);
  });

  it('returns a pull request once when it shifts to the next page', async () => {
    const response = (number: number) => ({
      number,
      title: 'feat: x',
      body: null,
      labels: [],
      merged_at: '2026-01-01T00:00:00Z',
      merge_commit_sha: sha('1'),
    });
    const fetchJson: FetchJson = async (url) =>
      new URL(url).searchParams.get('page') === '1'
        ? Array.from({ length: 100 }, (_, index) => response(index + 1))
        : [response(100), response(101)];
    const pulls = await readMergedPulls(fetchJson, 'acme/app');
    expect(pulls.map((item) => item.number).slice(-2)).toEqual([100, 101]);
    expect(pulls).toHaveLength(101);
  });
});
