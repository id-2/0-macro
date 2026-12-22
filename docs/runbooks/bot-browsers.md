# Bots' browsers

Personal bots browse with Cloudflare
[Browser Run](https://developers.cloudflare.com/browser-run/). Document storage
opens the browsers and serves their screens; how it works is in
[personal bots](../architecture/personal-bots.md#its-browser).

## Settings

All are document storage's (Doppler; locally `~/.config/macro/rox-local-secrets.env`
for the first two).

| Setting | What it does |
| --- | --- |
| `BOT_BROWSER_CLOUDFLARE_ACCOUNT_ID` | The Cloudflare account. |
| `BOT_BROWSER_CLOUDFLARE_API_TOKEN` | A secret: a token of that account with "Browser Run - Edit" and nothing else. |
| `BOT_BROWSER_PRICE_PER_HOUR_MICROS` | What an hour takes from the owner's daily limit for bots, in micro-dollars. Default 90000 ($0.09). |
| `BOT_BROWSER_LOGIN_KMS_KEY_ID` | Seals bots' logins. Unset, a bot has to be signed in again each time. |

The default price is Cloudflare's for browser hours past the ten a month a paid
Workers plan includes, read on 2026-12-21 on its
[pricing page](https://developers.cloudflare.com/browser-run/pricing/).
Cloudflare also charges $2 a month for each concurrent browser above ten,
averaged from daily peaks. That is not in the price per hour: raise the setting
to cover it. A change applies to browsers opened after it.

## Turning it on

1. Run the migrations, then deploy document storage and the agent harness. The
   harness reads the new tables, so it must not start before them.
2. Once every agent harness instance runs this release, set the account and the
   token together and restart document storage. An older harness doesn't know
   that a run can wait for its owner at a browser, and ends it as stopped. With
   one setting missing or malformed document storage starts without browsers and
   logs `bots have no browsers`.
3. As the owner of a personal bot, add a site to its list and ask the bot to
   open it. `GET /bots/{bot_id}/browser` answers `available: true` and the open
   session.

## Turning it off

Close what is open first, then remove both settings and restart document
storage. Without the settings nothing charges or closes a browser: Cloudflare
closes an unused one after 20 minutes, its time is not recorded, and what was
set aside for it stays off its owner's limit until the settings are back.

Browsers that are open or not paid for yet:

```sql
SELECT id, bot_id, browser_session_id, opened_at, reserved_micros, charged_micros
FROM bot_browser_sessions WHERE finished_at IS NULL ORDER BY opened_at;
```

## When something is wrong

- **A bot says `limit_reached`.** Its owner's daily limit for bots is spent, or
  set aside for runs in progress and other open browsers.
- **A bot says `browser_open`.** Its conversation or run has a browser already.
  After a crash while one was being opened, its row is removed ten minutes later.
- **A browser stays open for hours.** Its bot asked to approve a step
  (`bot_action_requests`, `status = 'pending'`). It closes when the money set
  aside for it is used up, three hours at most.
- **A bank's site stays blank.** The bot works on protected sites only while its
  owner has the browser's screen open in a web browser. It goes on within about
  half a minute; after 20 minutes without them the browser closes.
- **Taking control says to try again.** The page didn't answer. The bot is
  stopped already; it works on the next try, at the latest 40 seconds later.
- **An automation ends with "Sign-in needed".** Nobody came for half an hour, or
  document storage did not look after browsers for an hour and a half.
  Its site is in `bot_browser_login_holds` until the owner takes the browser over
  in a chat with the bot and hands it back on that site.
- **Browsers stay open.** Look for `could not look after a bot's browsers` in
  document storage's logs; it is tried again every 30 seconds. One browser that
  can't be closed holds back neither the others nor what is charged.
