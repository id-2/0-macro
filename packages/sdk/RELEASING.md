# Releasing the SDK

The configured release path publishes `@rox-one/sdk` when a push to `main`
changes the package manifest or release workflow and its version is not yet on
npm. It requires enabled GitHub workflows and the npm trusted publishers
described below; repository files alone do not establish either setting. Once
configured, bump the version in the same PR that changes the SDK. If npm already
has that version, the release workflow resolves to a no-op.

[Release SDK](../../.github/workflows/release-sdk.yml) validates the package,
runs `npm publish`, and only then pushes the `sdk-vX.Y.Z` tag, so a release tag
always names a commit that actually shipped.

Agents can use [`release-sdk`](../../.agents/skills/release-sdk/SKILL.md).

## Bump

From `packages/sdk`, on the branch carrying your SDK change:

```sh
just bump          # patch; also accepts minor, major, or an explicit X.Y.Z
```

The script refuses a version npm already has, and touches only the `version`
field. Commit it with the rest of your change — reviewers should see the API
change and the version it ships in one diff.

Then run the same validation the release workflow runs. The SDK is a member of
the root Bun workspace, so `bun install` here resolves from the root `bun.lock`:

```sh
bun install --frozen-lockfile
bun run check && bun test && bun run coverage && bun run build && bun run check:pack
npm pack --dry-run --ignore-scripts
```

The compiled JavaScript and declaration files referenced by `exports` must
appear in the package listing. `check:pack` installs the tarball into isolated
core, browser, and Node consumers and checks imports, types, and bundle isolation. `coverage` checks endpoint wrappers, not test
coverage. `SDK Check` runs the same package suite on the PR and again on the
merge to `main`. Generated-code freshness is checked on the PR by the web app
workflow's `Generated Code Check`; if it reports staleness, run
`just update-generated` and review the diff. Run
`just check` from the repository root before committing.

Once npm has the current manifest version, forgetting to bump publishes
nothing: open a follow-up PR with the bump.

## What happens on merge

When enabled, `Release SDK` runs on a push to `main` touching
`packages/sdk/package.json` or its workflow file.

Any such push can publish a manifest version already ahead of npm, including a
metadata-only change. Check workflow activation and npm state before merging
when publication is not intended. The release runs these steps:

1. `bun install --frozen-lockfile` installs the resolver and validation dependencies.
2. `bun scripts/resolve-release.ts` reads the manifest version and asks npm
   about it. Already published → no-op. Below what npm serves → fails, since
   that is an accidental downgrade. The policy lives in
   [`scripts/release.ts`](scripts/release.ts), shared with `just bump` and
   unit-tested in [`tests/release.test.ts`](tests/release.test.ts); `semver`
   does the comparing.
3. For a new version, runs `check`, `test`, `coverage`, `build`, `check:pack`.
4. `npm publish --access public --tag "$DIST_TAG"` over OIDC trusted publishing. A prerelease
   version publishes under the `next` dist-tag so it never becomes what a plain
   `npm install` resolves to.
5. Pushes the lightweight tag `sdk-vX.Y.Z` at the released commit.

Both publication workflows share one concurrency group and do not cancel an
active publish. GitHub does not guarantee queue order, so the resolver also
rejects a stale version before publishing. The summary distinguishes an
unresolved release, an already published version, unconfirmed publication,
and a successful publish whose release tag was not confirmed.

Verify:

```sh
gh run list --repo id-2/0-macro-internal --workflow release-sdk.yml --branch main \
  --json databaseId,headSha,status,conclusion,url
npm view "@rox-one/sdk@<version>" version repository dist.tarball dist.attestations --json --registry=https://registry.npmjs.org
npm view @rox-one/sdk dist-tags --json --registry=https://registry.npmjs.org
```

A merged bump, a green job, or a pushed tag is not proof of publication; the npm
version is. If the run has not appeared or npm has not updated, allow a short
bounded wait and report pending status rather than claiming success.

Trusted publishing automatically generates npm provenance for this public
package from its public repository. Inspect the
published version's attestation and confirm that its source repository and
commit match the release run. A registry integrity hash or registry signature
alone does not establish that source relationship. npm documents this in its
[provenance guide](https://docs.npmjs.com/generating-provenance-statements/).

## One-time npm setup

The workflows use OIDC trusted publishing and do not read an npm token. A
package maintainer must register the publisher on npmjs.com. Check the actual
package settings; public registry metadata does not show the publisher's
configuration or establish maintainer access:

| Setting | Value |
| --- | --- |
| Provider | GitHub Actions |
| Organization | `id-2` |
| Repository | `0-macro-internal` |
| Workflow filename | `release-sdk.yml` |
| Environment | Leave blank; the job declares no environment |
| Allowed actions | Allow direct publishing with `npm publish` |

Register `publish-sdk.yml` as a second trusted publisher to keep the recovery
path below working. Until this is done, every release fails at `npm publish`
with an authentication error. Do not interpret network or authentication errors as proof
that the package or version is available. npm documents the requirement in its
[trusted publishing guide](https://docs.npmjs.com/trusted-publishers/).

A newly registered publisher must complete its first successful publication
within npm's two-day activation window; otherwise the configuration expires
and must be registered again.

`packages/sdk/package.json` must keep repository metadata matching
`https://github.com/id-2/0-macro`. Both jobs use GitHub-hosted runners, Node 24,
and npm 11.5.1 or newer, as required for this trusted publishing path. The SDK
PR check has read-only repository access and receives no inherited secrets.

## Recovery

[Publish SDK](../../.github/workflows/publish-sdk.yml) remains as the manual
path, triggered by pushing an `sdk-v*` tag. Use it when a release commit is
already on `main` but the automatic run failed for a transient reason and left
the version unpublished:

```sh
git fetch origin main --tags
git merge-base --is-ancestor "$sdk_release_sha" origin/main
git tag "sdk-v${sdk_version}" "$sdk_release_sha"
git push origin "refs/tags/sdk-v${sdk_version}"
```

It re-checks that the tag version matches the manifest and that the commit is on
`main`, then uses the same resolver and concurrency group as `Release SDK`.
Already published versions are no-ops, downgrades fail, and prereleases use
`next`. Tags pushed by `Release SDK` use `GITHUB_TOKEN`, which does not start
another workflow run.

On failure, read the job logs and check npm before retrying: a run may have
published before a later step failed. Code fixes go through a new PR and a new
version. Never overwrite an existing npm version, move a release tag, or publish
locally as a shortcut. Report missing npm access or setup as a concrete blocker.

## Maintaining the workflows

Both workflows are generated from Rust:
[`release_sdk.rs`](../../tooling/xtask/crates/xtask_workflows/src/workflows/release_sdk.rs)
and
[`publish_sdk.rs`](../../tooling/xtask/crates/xtask_workflows/src/workflows/publish_sdk.rs).
Change the source and regenerate with `just x workflows` from the repository
root; do not hand-edit the generated YAML.
