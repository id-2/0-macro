# rox_aws_config

## What it is

Builds shared AWS SDK configuration and normalizes AWS endpoint URLs for the local stack.

## Start here

- [src/lib.rs](src/lib.rs)

## Checks

- `just rust-test -p rox_aws_config`

## Gotchas

- Without `LOCAL_S3_ACCESS_KEY_ID` and `LOCAL_S3_SECRET_ACCESS_KEY` the local S3
  client uses the test key published in this repository. Any stack reachable
  from outside must set both.
- Setting that pair also turns on link signing
  (`distribution_urls_need_signature`), so the stack then needs signer keys and
  the gate in `infra/self-hosted`.
- Build a Lambda client from `lambda_config()`, so `LOCAL_LAMBDA_URL` applies.
