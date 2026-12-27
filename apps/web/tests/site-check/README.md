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

`SITE_CHECK_WRITES=1` also creates, edits and permanently deletes one document.
Traces and screenshots stay off, because they would hold the account's content.
