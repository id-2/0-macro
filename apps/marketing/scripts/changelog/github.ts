import type { LiveBuild, MergedPull } from './build';

export type FetchJson = (url: string) => Promise<unknown>;

const API = 'https://api.github.com';
const PAGE_SIZE = 100;

interface PullResponse {
  number: number;
  title: string;
  body: string | null;
  labels: { name: string }[];
  merged_at: string | null;
  merge_commit_sha: string | null;
}

interface CompareResponse {
  total_commits: number;
  commits: { sha: string }[];
}

interface ManifestResponse {
  gitSha?: string;
  bundleBuild?: number;
}

/** Public data only. A token raises the hourly limit and is optional. */
export function httpJson(token: string | undefined): FetchJson {
  return async (url) => {
    const headers: Record<string, string> = { accept: 'application/json' };
    if (token && url.startsWith(`${API}/`))
      headers.authorization = `Bearer ${token}`;

    const response = await fetch(url, { headers });
    if (!response.ok) throw new Error(`${url} answered ${response.status}`);
    return response.json();
  };
}

export async function readMergedPulls(
  fetchJson: FetchJson,
  repository: string
): Promise<MergedPull[]> {
  // By number: a pull request closed meanwhile can shift one onto two pages.
  const merged = new Map<number, MergedPull>();
  for (let page = 1; ; page += 1) {
    // Sorted by creation, so a pull request updated meanwhile cannot move
    // between pages and be skipped.
    const batch = (await fetchJson(
      `${API}/repos/${repository}/pulls?state=closed&sort=created&direction=asc&per_page=${PAGE_SIZE}&page=${page}`
    )) as PullResponse[];
    for (const pull of batch) {
      if (!pull.merged_at || !pull.merge_commit_sha) continue;
      merged.set(pull.number, {
        number: pull.number,
        title: pull.title,
        body: pull.body ?? '',
        labels: pull.labels.map((label) => label.name),
        mergeCommit: pull.merge_commit_sha,
        mergedAt: pull.merged_at,
      });
    }
    if (batch.length < PAGE_SIZE) return [...merged.values()];
  }
}

/** Every commit `head` has on top of `base`, or a failure if any is absent. */
async function readCommits(
  fetchJson: FetchJson,
  repository: string,
  base: string,
  head: string
): Promise<Set<string>> {
  const commits = new Set<string>();
  for (let page = 1; ; page += 1) {
    const comparison = (await fetchJson(
      `${API}/repos/${repository}/compare/${base}...${head}?per_page=${PAGE_SIZE}&page=${page}`
    )) as CompareResponse;
    for (const commit of comparison.commits) commits.add(commit.sha);
    if (commits.size >= comparison.total_commits) return commits;
    if (comparison.commits.length === 0)
      throw new Error(
        `GitHub returned ${commits.size} of ${comparison.total_commits} commits up to ${head}`
      );
  }
}

const MOSCOW_DAY = new Intl.DateTimeFormat('en-CA', {
  timeZone: 'Europe/Moscow',
});

export function moscowDay(time: number): string {
  return MOSCOW_DAY.format(new Date(time));
}

export async function readLiveManifest(
  fetchJson: FetchJson,
  url: string
): Promise<{ sha: string; date: string } | { label: string }> {
  const manifest = (await fetchJson(url)) as ManifestResponse;
  const sha = manifest.gitSha ?? '';
  // Builds made by hand carry a label. Nothing can be proved about them.
  if (!/^[0-9a-f]{40}$/.test(sha) || !manifest.bundleBuild)
    return { label: sha };
  return { sha, date: moscowDay(manifest.bundleBuild) };
}

export async function readLiveBuild(
  fetchJson: FetchJson,
  repository: string,
  since: string,
  release: { sha: string; date: string }
): Promise<LiveBuild> {
  const commits = await readCommits(fetchJson, repository, since, release.sha);
  return { ...release, commits };
}
