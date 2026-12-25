# Extensions catalog signing

The extensions catalog is `extensions/index/index.json` and
`extensions/index/revocations.json`, each with a detached Ed25519 signature
(`.sig`). `document_storage_service` verifies both at start. Outside the local
environment it accepts only the `production` trust domain. A catalog that fails
verification, including an expired one, is served as an empty catalog: no
extension can be enabled, and the service still starts.

| Document | Validity | Renewal |
|---|---|---|
| `revocations.json` | 180 days | daily job, once within 4 days of expiry |
| `index.json` | 360 days | same run as the revocation list |

The committed catalog is signed with these. `renew` without
`--index-valid-days` and `--revocations-valid-days` gives 30 and 7 days, and so
does the daily job. A longer validity needs fewer renewals and deploys, but an
instance that is never updated also trusts its old revocation list for longer.
A new revocation does not wait for the expiry: it takes effect with the next
deploy.

The index holds the 50 extensions and the 24 bot templates
(`extensions/catalog/bots`).

The CLI is `cargo run -p extension_catalog --features cli --bin extension-catalog -- <command>`,
run from the repository root. Below, `catalog` stands for it.

## Create the production key (once)

1. Create the key in a directory outside the repository:

   ```sh
   catalog keygen --trust-domain production --out ~/catalog-keys/production-key.json
   ```

   The command refuses a path inside the repository and never replaces an
   existing file. The file is readable by its owner only. It prints the key ID,
   never the key.
2. The command adds the public key to `extensions/trust/roots.json`. Commit
   that file. It holds no secret.
3. Store the key file contents in the secret store (Doppler, next to the Apple
   release key), and as the repository secret `EXTENSIONS_CATALOG_SIGNING_KEY`.
   Then delete the local file.
4. Sign the first production catalog: run the renewal by hand (next section)
   without `--if-within-days`. The current catalog is in the `test` domain; the
   first renewal with a production key moves it to `production`. It never
   moves back.

## The production roots

`roots.json` lists two production keys. The first, `fc75cdb1ba5f622c`, is
revoked: its private key is lost, so nobody can renew with it, and a copy that
turned up later must not be able to sign a catalog. `9561d8beaae6fea7` is
active and signs the current catalog. The secret
`EXTENSIONS_CATALOG_SIGNING_KEY` must hold the active key, or the daily job
can't renew.

## Renew by hand

```sh
catalog renew --signing-key-file /path/outside/repo/production-key.json \
  --index-valid-days 360 --revocations-valid-days 180
catalog verify
```

`renew` checks that the key is an active root in `roots.json` before it writes
anything. It writes both documents with new sequences and signs both. Commit
`extensions/index/`, merge and deploy `document_storage_service`.

## Scheduled renewal

`.github/workflows/extensions_catalog_renewal.yml` (source:
`tooling/xtask/crates/xtask_workflows/src/workflows/extensions_catalog_renewal.rs`)
runs daily on `main`:

1. With the secret set, it renews when a document expires within 4 days and
   opens or updates a pull request from `extensions/catalog-renewal`.
2. It fails when a document on `main` expires within 3 days
   (`catalog expiry --within-days 3`), and posts to Macro Alerts.

The key exists in the job only as a file under `$RUNNER_TEMP`, mode 600,
deleted when the step ends. The job never prints it.

A pull request opened with the job token does not start other workflows. Close
and reopen it, or push an empty commit, to run checks. The renewal takes effect
only after the merge and a deploy, because the catalog ships in the image.

## Delivery to the service

`docker/Dockerfile`, `docker/Dockerfile.prebuilt`, `docker/Dockerfile.rox-node`,
and `docker/Dockerfile.dev` copy `extensions/` to `/app/extensions`. The service
finds it from its working directory `/app`. Do not set `EXTENSIONS_CATALOG_DIR`
outside local compose: with that variable set, a catalog that fails verification
stops the service from starting.

## Check a package the build does not contain

Local environment only. `test-catalog` signs `rox.test-bundle` with a fresh
`test` key, which it does not save, and writes a catalog valid for 7 days:

```bash
catalog test-catalog --out /tmp/rox-test-catalog
```

Start the local stack with that catalog in place of the repository's:

```bash
ROX_LOCAL_EXTENSIONS_CATALOG=/tmp/rox-test-catalog just run_local
```

The catalog holds only this package. Install and enable it on the app's
extensions page. It has no messages of its own in the build, so it shows those of
`rox.control-package`. Its command "Control: run ping check" appears in the
command menu without a rebuild and disappears when the package is removed.
Remove the package before you go back to the normal catalog: an enabled package
that the catalog no longer holds makes the app report a load error.

## When the alert fires

- Secret not configured: create the key (above) or set the secret.
- Renewal pull request open: merge it and deploy `document_storage_service`.
- Renewal failed with `trust_failed: no signature by a known key`: the secret
  holds a key that is not an active root in `roots.json`.

## Lost or leaked key

1. Mark the old key `revoked` in `roots.json`.
2. Create a new key with `keygen` and replace the secret.
3. Renew by hand, commit, merge, deploy.

Clients that verified the old key keep refusing documents it signs after the
revocation ships.
