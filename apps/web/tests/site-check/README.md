# Site check

Opens a deployed site as a signed-in person and proves that the app starts with
the menu at the left and at the top, Home and the document list load, and, on
request, that a document keeps its text. It is the browser half of the
[release check](../../../../docs/guides/site-check.md), which explains the
session file and what a failure means. It needs a real deployment and a real
session, so CI does not run it.

```sh
SITE_CHECK_URL=https://localhost:24209 SITE_CHECK_SESSION=/private/session.json \
SITE_CHECK_REPORT=/private/browser.json \
  bunx playwright test -c tests/site-check/playwright.config.ts --trace off
```

- The account needs at least one file or folder at the top of Drive.
- Save the session under the same host name as `SITE_CHECK_URL`. A local stack's
  own certificate is accepted only for `localhost` and `127.0.0.1`.
- The site must serve a built app: a Vite dev server has no
  `bundle-manifest.json`, so the tests cannot tell which version they saw.

`SITE_CHECK_WRITES=1` also creates, edits and permanently deletes one document.
It reads the text back through the document service, which needs the sync
service and the AI editing worker; without them it fails with HTTP 502.
Traces and screenshots stay off, because they would hold the account's content.
