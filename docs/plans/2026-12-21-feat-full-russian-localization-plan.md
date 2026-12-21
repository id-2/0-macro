# Full 100% Russian Localization Plan (Rox / `id-2/0-macro`)

- **Date:** 2026-12-21
- **Baseline commit:** `origin/main` (`538a3571a1be`)
- **Scope:** 100% localization of everything — `apps/web`, `apps/web/tauri`, backend routine catalog (`crates/ai/routines/routine_program/src/catalog.rs`), backend transactional emails/notifications/default names, `packages/*`, `apps/marketing`, and `apps/docs`.
- **Language rollout strategy:** Complete `en` (source keys) + `ru` (100% smart Russian localization) first in phased PRs; update the remaining 19 interface languages subsequently via `update-translations`.

---

## 1. Approved Russian Terminology & Style Standard

All translations must follow `apps/web/src/lib/i18n/glossary.md` (`ru` section) and the approved terminology below:

- **Form of address:** `вы` (lowercase, polite plural/formal).
- **Typography:** guillemets `«…»`, em-dash `—`, typographic ellipsis `…` (never `...`), sentence case matching English.
- **Plurals:** always use `PluralMessage` with all 4 Russian CLDR categories (`one`, `few`, `many`, `other`) via `Intl.PluralRules('ru')`; never use `count === 1 ? a : b`.
- **Locale formatting:** dates, times (24h, Monday first), numbers (`1 234,56`), lists (`Intl.ListFormat`), regions (`Intl.DisplayNames`), and sorting (`Intl.Collator`) must use `formatLocale()`, never hardcoded `'en'` / `'en-US'`.
- **Case & gender safety:** avoid broken case governance on dynamic `{{placeholders}}` (prefer `Перейти: {{label}}`, `Открыть: {{name}}`, `Остановить запуск «{{name}}»`) and avoid assuming masculine grammatical gender for unknown user names (prefer neutral/impersonal phrasings).
- **Approved product terms:**

| English term | Russian standard | Notes |
| --- | --- | --- |
| Routine / Routines | Автоматизация / Автоматизации | Replaces legacy «Рутина» everywhere |
| Reviews (surface) | Проверки кода | Replaces legacy «Ревью» |
| Pull request | Запрос на слияние | Short form `PR` allowed only in ultra-compact badges |
| Ready to merge | Готово к слиянию | |
| Checks failing | Ошибки проверок | |
| In review | На проверке | |
| Conflicts | Конфликты | |
| Merged | Слито | |
| Draft | Черновик | |
| Hotkey chord separator (`G then Y`) | `G → Y` | Visual separator `→`; screen-reader `затем` |
| AI | ИИ | Always `ИИ` in Russian copy (`AI` only inside third-party proper brands like OpenAI) |
| Email (surface / message / address) | Почта / письмо / email | Consistent distinction |
| Booking | Запись | Never «бронирование» |
| Agent Session (default title) | Сессия агента | Centralized display helper |
| Direct messages / DM | Личные сообщения / ЛС | |
| Thread (chat vs email) | Ветка (чат) / Цепочка (почта) | Context-aware |
| External (surface) | Внешние чаты | Or «Внешние» in compact rail |
| Teammate (agent vs person) | ИИ-напарник / Участник команды | |
| Computer / Runtime | Компьютер / Среда выполнения | |
| Workspace | Рабочее пространство | |
| Label (channel groups) vs Tag | Метка vs Тег | Preserved from glossary |
| Vault / Passwords | Хранилище / Пароли | Preserved from glossary |
| Split (pane) | Панель | Preserved from glossary |

---

## 2. Baseline Audit Summary

1. **Layer 1 — Existing i18n dictionary (`locales/en/*.ts` vs `locales/ru.ts`):**
   - 147 namespaces, 10,357 keys total.
   - 6,182 keys translated (59.69%), **4,175 keys missing (40.31%)** across **50 namespaces** (36 at 0% RU, 14 partially translated).
   - 0 stale, 0 placeholder mismatches, 0 stray keys, 0 `Macro` brand leaks.
   - Minor quality defects in existing `ru.ts`: 14 keys with `...` instead of `…`, inconsistent terms (`Рутина`/`Ревью`/`Pull request`/`AI`/`бронирование`), literal calques (`Открыть внешне`, `Отсутствующий чат`, `«Now»`), untranslated placeholder examples in `kb`.
2. **Layer 2 — Hardcoded English in `apps/web/src`:**
   - 1,222 of 3,806 `.tsx` files use `t()`; ~10,959 candidate hardcoded English UI literals.
   - 11 interactive feature tours (`tour.ts`) 100% hardcoded English.
   - `features/onboarding/` mixes hardcoded Cyrillic (22 files bypassing `t()`) with hardcoded English; `features/mobile-onboarding/` is 100% English.
   - 130 binary English plural ternaries (`=== 1 ?`), 60 hardcoded `'en'`/`'en-US'` locale formatters, 29 `inEnglish*()` calls.
   - Specific UI bugs confirmed from screenshots: `nav-items.ts` hardcoded `label: 'Activity'`; `Tooltip.tsx` / `Button.tsx` / `KeyboardShortcutsDialog.tsx` hardcoded `then`; `channels-view`, `reviews-view`, `whatsapp-linked`, `connector-import`, `routines` hardcoded literals.
3. **Layer 3 — Backend, Routine Catalog, Tauri, Packages, Marketing & Docs:**
   - 45 built-in routine templates in `crates/ai/routines/routine_program/src/catalog.rs`.
   - Backend default entity name `"Agent Session"` (`crates/ai/sessions/agent_session/core/src/model.rs`, `services/document_storage_service/src/extensions_runtime.rs`).
   - Tauri native desktop menus (`apps/web/tauri/src-tauri/src/desktop/app_menu.rs`).
   - Backend transactional emails (`create_merge_request.rs`, `mobile_welcome_email.rs`, `generate_email_link.rs`, `owner_directory/delivery.rs`, scheduling/notification emails) and raw English statuses (`account_state.rs`).
   - `apps/marketing` and `apps/docs` (still English, including legacy `switch-to-macro.mdx`).

---

## 3. Execution Phases

### Phase 0 — Foundation: Glossary, Modular `locales/ru/`, Audit Script
- [x] Update `apps/web/src/lib/i18n/glossary.md` (`ru` section) with all approved terms and Russian localization rules.
- [x] Split monolithic `apps/web/src/lib/i18n/locales/ru.ts` into per-namespace files under `apps/web/src/lib/i18n/locales/ru/<namespace>.ts` re-exported from `locales/ru.ts` (preserving exact compatibility with `i18n.test.ts` and `i18n-status.ts`).
- [x] Add `apps/web/scripts/i18n-audit-ru.ts` (and `package.json` script `i18n:audit:ru`) checking RU completeness, `...`, `Macro`, binary plural ternaries, hardcoded `'en-US'`, and hardcoded UI literal counts.

### Phase 1 — High-Visibility UI Fixes & Existing `ru` Quality Cleanup
- [x] Fix `apps/web/src/components/app/sidebar-next/nav-items.ts` (`activity` getter `t('nav.activity')`).
- [x] Localize chord separator in `Tooltip.tsx`, `Button.tsx`, `KeyboardShortcutsDialog.tsx` (`G → Y` visually via `t('common.hotkeyThen')` / `t('commandMenu.hotkeyThen')`, screen-reader `затем`) + translate `KeyboardShortcutsDialog.tsx` completely (`Keyboard shortcuts`, `This view`, `Everywhere`, `or`, `Shortcuts`).
- [x] Centralize default entity display name localization (`displayAgentSessionTitle` / `common.agentSessionDefaultTitle` -> `'Сессия агента'`) across `agents-sidebar`, `agent-session-header`, `inbox-card-layouts`, `rox.activity-board`, `rox.agent-graph`.
- [x] Apply approved terminology (`Автоматизация`, `Проверки кода`, `Запрос на слияние`, `ИИ`, `Запись`, `→`) and fix all calques/typography issues (`...` -> `…`, `Открыть внешне`, `Отсутствующий чат`, `«Now»`, `kb.*Placeholder`) across existing translated `ru` namespaces.

### Phase 2 — Complete All 4,175 Missing Keys in Existing `ru` Catalog (50 Namespaces -> 100%)
- [x] Batch 2A (Agents, Teammates, Computers, Extensions — 1,122 keys): `settingsAgents`, `teamAgents`, `agentWork`, `agentScreen`, `teammateSidebar`, `teammatePeople`, `agentControls`, `agentCreator`, `agentRequests`, `aiToolRows`, `agentSetup`, `agentCards`, `agentAssignee`, `agentAutoArchive`, `agentNotificationSettings`, `agentNavigation`, `computers`, `runtimeSharing`, `promptBlock`, `extensionHost`, `extensions`.
- [x] Batch 2B (Automations/Routines — 231 keys): `routinesList`, `routineFilters`, `subRoutines`, `routineDrafts`, `routineTemplates`, `routineMenu`, `routineSuggestions`.
- [x] Batch 2C (Comms & Notifications — 620 keys): `calls`, `channelSections`, `notificationsInbox`, `emailViews`.
- [x] Batch 2D (CRM, Drive, PR Page, Time Tracking — 1,096 keys): `crm`, `crmRecord`, `drive`, `prPage`, `timeTracking`.
- [x] Batch 2E (Shared Actions, Icons, Mail/Import, Search, Mobile, Plan — 1,106 keys): `entityIcons`, `entityActions`, `suggestions`, `imap`, `mailImport`, `databaseAnswers`, `accountManager`, `searchOperators`, `video`, `importJobs`, `searchResults`, `mobile`, `planRaise`.
- [x] Run `bun run i18n:status --accept ru`, verify `ru: up to date` (100% of all keys), `bun run test -- src/lib/i18n`, and `apps/web` typecheck.

### Phase 3 — Extract Hardcoded English on Core Surfaces + 45 Routine Catalog Templates
- [ ] Chat & Channels: `channels-view`, `channel`, `channel-invitations`, `slack-import`, `connector-import`.
- [ ] Code Reviews & PRs: `reviews-view`, `block-pr`, `changes`, `components/diff-view`.
- [ ] External Chats / WhatsApp: `whatsapp-linked`, `external-view`, `external-chat`.
- [ ] Agents & Automations UI: `routines`, `block-agent`, `agent-cards`, `agent-reviews`, `agent-activity`, `agent-interactions`, `agents-view`, `teammate-sidebar`.
- [ ] 45 built-in routine catalog templates (`crates/ai/routines/routine_program/src/catalog.rs`): add `routineCatalog` (`en`/`ru`) keyed by `template.key` and render localized title/description/action/request/steps on the client; pass interface language to routine drafter prompts.

### Phase 4 — Onboarding, Tours, Auth, Settings, Billing, Core Workspace Tails
- [ ] All 11 feature tours (`*/tour.ts`) extracted to `locales/{en,ru}/tours.ts`.
- [ ] Refactor `features/onboarding/` (move hardcoded Cyrillic to `locales/{en,ru}/onboarding.ts`, translate remaining English views), translate `features/mobile-onboarding/`, `auth`, `gtm-invite`, `team-invitations`, `paywall`.
- [ ] Settings, billing, usage, theme, notification sounds, system status, access requests, owner-admin.
- [ ] Remaining hardcoded strings in `crm`, `next-soup`, `property`, `tasks-view`, `drive-view`, `notifications`, `calendar`, `projects`, `email-compose`, `meetings`, `email-view`, `entity`, `email-message`, `database-query`, `calendar-view`, `universal-input`, `command`, `calls-view`, `email-thread`, `integrations`, `sharing`, `passwords`, `suggestions`, `reminders`, `activity`, `saved-views`, `task-composer`, `home`, `inbox`.
- [ ] Rewrite `notification-description-helpers.ts` into full grammatical Russian `PluralMessage` templates.

### Phase 5 — Shared UI Primitives, Date/Number/Plural Localization, Remove `inEnglish*()`
- [ ] `lib/core`, `components/ui`, `components/icon`, `components/app`, `components/gantt`, `components/list`, `components/view-shell`, `components/date-time-range`, `components/entity-detail`, `components/navigation-stack`.
- [ ] Replace all 130 binary plural ternaries (`=== 1 ?`) with `PluralMessage`.
- [ ] Replace all 60 hardcoded `'en'` / `'en-US'` formatters with `formatLocale()`.
- [ ] Remove obsolete `inEnglishWhen()` / `inEnglish()` UI overrides (retain only analytics keys and explicit public booking `showInEnglish` toggle).

### Phase 6 — Document & Media Editors (100% Coverage)
- [ ] Localize `block-md`, `block-write`, `block-form`, `database`, `block-database`, `block-spreadsheet`, `block-pptx`, `block-fig`, `block-canvas`, `block-psd`, `block-ai`, `block-pdf`, `block-code`, and any user-visible strings in `packages/graphics`, `packages/lexical-core`, `packages/email-renderer`.
- [ ] Remove editor exclusions from `.agents/rules/web/i18n.md` and `rules/ast-grep/tsx-menu-label-translated.yml`.

### Phase 7 — Desktop (Tauri), Backend Emails/Notifications/Statuses, Marketing & Docs
- [ ] Localize Tauri native menus (`apps/web/tauri/src-tauri/src/desktop/app_menu.rs`) and desktop updater dialogs.
- [ ] Localize backend transactional emails (`authentication_service`, `notification_service`, `calendar_scheduling`) respecting user/team language (default `ru`) and replace raw English status strings in `account_state.rs` with typed codes.
- [ ] Localize `apps/marketing` and `apps/docs` (including replacing legacy `switch-to-macro.mdx` and providing full Russian product docs/landing copy).

### Phase 8 — CI Guardrails, Overflow Verification & Full Visual QA
- [ ] Add CI gate requiring `ru` to have `0 missing / 0 stale / 0 placeholderMismatch`.
- [ ] Expand `ast-grep` rules to flag hardcoded English literals in tooltips/dialogs/buttons/toasts/aria-labels, binary plural ternaries, hardcoded `'en-US'`, and direct Cyrillic literals outside `locales/ru/`.
- [ ] Expand Playwright i18n overflow tests (`apps/web/tests/ui/i18n/menus.tsx`) and execute full visual walkthrough across all routes.
- [ ] Follow-up pass: run `update-translations` for the remaining 19 languages.
