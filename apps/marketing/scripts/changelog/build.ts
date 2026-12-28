import {
  CHANGE_KINDS,
  type ChangeEntry,
  type Changelog,
  type ChangelogRelease,
} from '../../src/features/changelog/core/changelog';
import { type PullNotes, parsePullBody } from './notes';

export interface MergedPull {
  number: number;
  title: string;
  body: string;
  labels: string[];
  mergeCommit: string;
  mergedAt: string;
}

/** What the live app runs, and every commit it has on top of `since`. */
export interface LiveBuild {
  sha: string;
  date: string;
  commits: ReadonlySet<string>;
}

export interface Report {
  /** Listed for the first time by this run. */
  added: number[];
  /** Listed before, but the live app no longer has them. */
  withdrawn: number[];
  /** Merged, not known to be in the live app. */
  waiting: number[];
  /** Touch security, keys or access. A person has to allow the text. */
  held: number[];
  /** Taken back by a later change, and reverts that nobody could notice. */
  cancelled: number[];
  /** Live and probably visible to users, but nobody wrote a note. */
  missing: number[];
  /** A broken line. Nothing of this pull request is listed until it is fixed. */
  malformed: { pull: number; line: string }[];
}

const SENSITIVE_TOPIC =
  /\b(auth\w*|oauth|sso|security|secure|access|permissions?|tokens?|secrets?|credentials?|keys?|encrypt\w*|passwords?|passkeys?|vulnerab\w*|cve|exploit\w*|leaks?|xss|csrf|ssrf|injection|approvals?|private|privacy|bypass\w*|takeover|hijack\w*|fixation|traversal|sandbox|rights|2fa|mfa)\b|безопасн|уязвим|защи[тщ]|взлом|обход|двухфактор|аутентиф|авториз|(?<![а-яё])доступ(?!н)|(?<![а-яё])прав(?:[аоуе]|ам|ами|ах)?(?![а-яё])|разрешени|токен|секрет|(?<![а-яё])ключ|шифр|парол|утечк|подтвержден/i;
const SENSITIVE_BODY =
  /\b(vulnerab\w*|cve-\d+|exploit\w*|leak(?:s|ed|ing)?|xss|csrf|ssrf)\b|уязвим|утечк/i;

/** Titles that promise a visible change. Others need a note to be listed. */
const VISIBLE_TYPE = /^(feat|fix|perf|revert)(\([^)]*\))?!?:/;
const KNOWN_TYPE = /^[a-z]+(\([^)]*\))?!?:/;

function isSensitive(pull: MergedPull, notes: PullNotes | undefined): boolean {
  const texts = notes?.notes.flatMap((note) => [note.title, note.text]) ?? [];
  // Names from code hide the words: access_token, apiKey.
  const topic = [pull.title, ...pull.labels, ...texts]
    .join('\n')
    .replace(/([a-z])([A-Z])/g, '$1 $2')
    .replaceAll('_', ' ');
  return SENSITIVE_TOPIC.test(topic) || SENSITIVE_BODY.test(pull.body);
}

/**
 * The pull requests a revert takes back, by number or by merge commit. Only an
 * explicit "Reverts …" counts: such texts often name other commits as well.
 */
function revertedPulls(pull: MergedPull, pulls: MergedPull[]): MergedPull[] {
  const statement = /^revert\b/i.test(pull.title)
    ? /\breverts\s+(.+)/gi
    : /^[-* ]*reverts\s+(.+)/gim;
  return [...pull.body.matchAll(statement)].flatMap(([, rest]) => {
    const number = '(?:[\\w.-]+/[\\w.-]+)?#\\d+';
    const numbers = rest.match(
      new RegExp(`^${number}(?:(?:,| and|, and)(?: reverts)? ${number})*`, 'i')
    );
    if (numbers) {
      const targets = [...numbers[0].matchAll(/#(\d+)/g)].map(([, id]) =>
        Number(id)
      );
      return pulls.filter((other) => targets.includes(other.number));
    }
    const commit = rest.match(/^(?:merge\s+)?commit\s+`?([0-9a-f]{7,40})\b/i);
    if (!commit) return [];
    return pulls.filter((other) => other.mergeCommit.startsWith(commit[1]));
  });
}

/**
 * Live changes that a later one took back. The revert itself is hidden too
 * when both went live together, because readers never saw anything change.
 */
function takenBack(
  shipped: MergedPull[],
  releaseOf: Map<number, string>
): Set<number> {
  const hidden = new Set<number>();
  // Newest first, so a revert of a revert brings the original back.
  const newestFirst = shipped.toSorted((a, b) =>
    b.mergedAt.localeCompare(a.mergedAt)
  );
  const undone = new Set<number>();
  for (const pull of newestFirst) {
    if (undone.has(pull.number)) continue;
    const targets = revertedPulls(pull, shipped).filter(
      (target) => target.number !== pull.number
    );
    for (const target of targets) {
      undone.add(target.number);
      hidden.add(target.number);
    }
    const release = releaseOf.get(pull.number);
    if (
      targets.length > 0 &&
      targets.every((target) => releaseOf.get(target.number) === release)
    )
      hidden.add(pull.number);
  }
  return hidden;
}

function assignReleases(
  previous: ChangelogRelease[],
  live: LiveBuild,
  shipped: number[]
): ChangelogRelease[] {
  const isLive = new Set(shipped);
  const kept = previous
    .map((release) => ({
      ...release,
      pulls: release.pulls.filter((pull) => isLive.has(pull)),
    }))
    .filter((release) => release.pulls.length > 0);

  const known = new Set(kept.flatMap((release) => release.pulls));
  const arrived = shipped.filter((pull) => !known.has(pull));
  if (arrived.length === 0) return kept;
  // The app came back to a build that is already listed.
  if (kept.some((release) => release.sha === live.sha))
    return kept.map((release) =>
      release.sha === live.sha
        ? { ...release, pulls: [...release.pulls, ...arrived] }
        : release
    );
  return [
    { sha: live.sha, date: live.date, pulls: arrived, entries: [] },
    ...kept,
  ];
}

/**
 * Works out the changelog from what is merged and what is live.
 *
 * A pull request belongs to the first release that had it, so a repeated run
 * changes nothing. One that is no longer in the live app leaves the page.
 * Texts are read again on every run, so a corrected note reaches old releases.
 * Without a recognised live build only the texts are refreshed.
 */
export function buildChangelog(input: {
  previous: Changelog;
  pulls: MergedPull[];
  notes: Map<number, PullNotes>;
  live: LiveBuild | undefined;
}): { changelog: Changelog; report: Report } {
  const { previous, live, notes } = input;
  const pulls = new Map(input.pulls.map((pull) => [pull.number, pull]));
  const listedBefore = previous.releases.flatMap((release) => release.pulls);

  const unknown = listedBefore.filter((number) => !pulls.has(number));
  if (unknown.length > 0)
    throw new Error(
      `GitHub did not return pull requests that are already listed: ${unknown.join(', ')}`
    );

  const shipped = live
    ? input.pulls
        .filter((pull) => live.commits.has(pull.mergeCommit))
        .map((pull) => pull.number)
        .sort((a, b) => a - b)
    : listedBefore;
  const assigned = live
    ? assignReleases(previous.releases, live, shipped)
    : previous.releases;

  const report: Report = {
    added: shipped.filter((pull) => !listedBefore.includes(pull)),
    withdrawn: listedBefore.filter((pull) => !shipped.includes(pull)),
    waiting: input.pulls
      .map((pull) => pull.number)
      .filter((pull) => !shipped.includes(pull))
      .sort((a, b) => a - b),
    held: [],
    cancelled: [],
    missing: [],
    malformed: [],
  };

  const entriesOf = (pull: MergedPull): ChangeEntry[] => {
    const own = notes.get(pull.number) ?? parsePullBody(pull.body);
    if (!own) {
      // A title in no known form may hide anything, so it is reported too.
      const visible =
        VISIBLE_TYPE.test(pull.title) || !KNOWN_TYPE.test(pull.title);
      const list = isSensitive(pull, own) ? report.held : report.missing;
      if (visible) list.push(pull.number);
      return [];
    }
    if (own.internal) return [];

    for (const line of own.malformed)
      report.malformed.push({ pull: pull.number, line });
    if (!own.reviewed && isSensitive(pull, own)) {
      report.held.push(pull.number);
      return [];
    }
    // A wrapped line would otherwise be published without its end.
    if (own.malformed.length > 0) return [];
    return own.notes.map((note) => ({ ...note, pull: pull.number }));
  };

  const membersOf = (release: ChangelogRelease) =>
    release.pulls.flatMap((number) => pulls.get(number) ?? []);
  const cancelled = takenBack(
    assigned.flatMap(membersOf),
    new Map(
      assigned.flatMap((release) =>
        release.pulls.map((pull) => [pull, release.sha] as const)
      )
    )
  );
  report.cancelled = [...cancelled].sort((a, b) => a - b);

  const releases = assigned.map((release) => {
    const entries = membersOf(release)
      .filter((pull) => !cancelled.has(pull.number))
      .flatMap(entriesOf)
      .sort(
        (a, b) => CHANGE_KINDS.indexOf(a.kind) - CHANGE_KINDS.indexOf(b.kind)
      );
    return { ...release, entries };
  });

  return { changelog: { ...previous, releases }, report };
}
