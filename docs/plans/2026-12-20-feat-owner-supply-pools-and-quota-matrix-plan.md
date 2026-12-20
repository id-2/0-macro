---
title: Rox Owner Supply Pools, Quota Matrix, and Free-Model Fallback — Plan
type: feat
date: 2026-12-20
topic: owner-supply-pools-and-quota-matrix
artifact_contract: ce-unified-plan/v1
parent_plans:
  - docs/plans/2026-12-15-0155-feat-rox-owner-admin-plan.md
  - docs/plans/2026-12-16-0808-feat-rox-account-state-contract-plan.md
related_issues:
  - ASI-705
  - id-2/0-macro#103
  - id-2/0-macro#106
---

# Rox Owner Supply Pools, Quota Matrix, and Free-Model Fallback — Plan

## Goal Capsule

- **Objective:** Превратить админку владельца (`/app/owner`) и связку `0-macro` ↔ `omniroute-ops` (Core) ↔ `rox-api-omniroute` (Gateway) в полноценную операционную консоль управления мощностью ИИ: подключение платных API-ключей (OpenAI, Anthropic, Gemini) с жёсткими хардкапами, подключение подписочных аккаунтов (`Google AI Ultra`, `ChatGPT Pro $200`, `Claude Max`, `OpenCode Go`) в **общие пулы с контролируемым овербукингом**, нарезку этих лимитов на пользователей с живым отображением остатков относительно ёмкости API, и **автоматический fallback на отдельный пул бесплатных моделей (`free-models`)** при исчерпании окна подписки, `429` или личной квоты пользователя.
- **Means:** Три связанных слоя поверх единого `Account State Contract` (PR #106 / `ASI-705`):
  1. **Supply Layer (`omniroute-ops` Core + прокси `0-macro`):** `upstream_sources`, `capacity_pools` (включая выделенный пул `free-models`), зашифрованное хранение ключей, хардкапы (`USD`, `req`, `RU`, скользящие окна `5h`/`24h`/`7d`/`30d`), `max_concurrency`, авто-калибровка на `429` и cooldown.
  2. **Allocation & Admission Engine (`0-macro` + `omniroute-ops` Core + `rox-api-omniroute`):** `pool_allocations` (общий пул с овербукингом + персональные потолки и разовые бусты), двойная атомарная проверка при каждом запросе (личный остаток пользователя И хардкап источника) и прозрачный fallback в `free-models` с заголовком `X-Rox-Fallback-Pool`.
  3. **Owner Console UI/UX Redesign (`apps/web/src/features/owner-admin/` + `apps/web/src/features/settings/rox-account/`):** перенос на `@ui` дизайн-систему Rox, дашборд ёмкости, экраны «Источники и Пулы» и «Нарезка лимитов», замена сырого JSON в `Limits.tsx` на визуальный конструктор, 15-минутный Passkey `sudo`-режим для рутинных правок квот, скрытая точка входа в меню владельца и витрина остатков в кабинете пользователя.
- **Product authority:** Дополняет, но не подменяет `2026-12-15-0155-feat-rox-owner-admin-plan.md` (аудит, биллинг, спонсорство, приёмка) и `2026-12-16-0808-feat-rox-account-state-contract-plan.md` (единый контракт аккаунта, активация, отказ от общего `ROX_API_KEY`).

---

## 1. Зафиксированные продуктовые решения

| # | Решение | Выбор | Обоснование и инвариант |
| --- | --- | --- | --- |
| D1 | **Модель распределения подписок** | **Общий пул с контролируемым овербукингом** (по умолчанию целевой коридор `110–150%`, настраивается на пул) | Пользователи не расходуют подписки синхронно. Овербукинг максимизирует утилизацию `Claude Max`, `ChatGPT Pro $200`, `Google AI Ultra`, `OpenCode Go`, а персональные потолки на окно (`5h`, `24h`, `7d`) не дают одному пользователю сжечь весь пул. |
| D2 | **Политика при исчерпании окна / квоты / `429`** | **Fallback на отдельный пул бесплатных моделей (`free-models`)** | Пользователь не упирается в глухую ошибку: запрос автоматически уходит в настраиваемый пул бесплатных моделей (например, Gemini Flash free tier, OpenRouter `:free`, локальные/дешёвые модели в OmniRoute) с явной индикацией `X-Rox-Fallback-Pool: free-models` и баннером в UI до сброса окна. |
| D3 | **Единица учёта мощности** | **Двойная шкала: `USD (microUSD)` для API-ключей + `Request Units (RU)` и запросы для подписок** | API-ключи имеют точный прайс за токен; подписки имеют оконные лимиты. RU-веса (напр., `fast = 0.25 RU`, `standard = 1.0 RU`, `frontier/thinking = 3.0 RU`) позволяют справедливо делить подписку между разными моделями внутри одного окна. |
| D4 | **Защита подписочных аккаунтов** | **`max_concurrency = 1..2` на аккаунт + `safe_buffer_pct` (10–15%) + авто-калибровка при `429`** | Снижает риск антифрода и каскадных `429`. При раннем `429` источник переходит в `cooldown` с таймером, а наблюдаемая ёмкость окна пересчитывается без обнуления. |
| D5 | **Уровень подтверждения в `/app/owner`** | **Двухуровневый Passkey:** обязательный Passkey + визуальный diff на опасные операции и **15-минутное `sudo`-окно** на рутинную нарезку квот | Сохраняет криптографическую границу владельца для ключей, хардкапов и политик, но убирает трение при распределении лимитов на 10–50 пользователей. |
| D6 | **Прозрачность для пользователя без утечки инфраструктуры** | **Витрина остатков в `/app/settings/overview` и `/app/settings/inference-usage`** | Пользователь видит свои остатки по группам моделей, таймер сброса окна и факт переключения на бесплатный пул, но **никогда** не видит upstream-ключи, аккаунты подписок или суммарную ёмкость владельца. |

---

## 2. Целевая архитектура и границы систем

```mermaid
flowchart TB
  subgraph ROX_UI["apps/web (app.rox.one)"]
    OWN["/app/owner — Админка владельца\nОбзор · Источники и Пулы · Нарезка лимитов · Люди · Правила · Расход · Журнал"]
    CAB["/app/settings/overview & inference-usage\nЛичный кабинет: остатки по окнам и статус fallback"]
  end

  subgraph ROX_AUTH["0-macro: authentication_service"]
    OAPI["/auth/owner/*\nCSRF + Passkey + 15m Sudo + Audit"]
    SUP["service/owner_supply.rs\nИсточники, хардкапы, пулы, free-models"]
    ALLOC["service/owner_allocations.rs\nМатрица квот, овербукинг, бусты"]
    CAPI["/auth/account/quotas\nБезопасная проекция остатков"]
  end

  subgraph CORE["omniroute-ops: Core"]
    SRC["upstream_sources (зашифр. ключи + OAuth подписки)\nHard Caps · Concurrency · 429 Cooldown"]
    POOL["capacity_pools\nClaude Max · ChatGPT Pro · Google Ultra · OpenCode Go · API Keys · Free Models"]
    ADM["Dual-Barrier Admission + Settlement\n1) User Quota  2) Source Hard Cap  3) Free-Pool Fallback"]
    BOT["packages/admin-bot\nTelegram-алерты: 80%/95% cap, 429, OAuth expired"]
  end

  subgraph GW["rox-api-omniroute: Gateway (api.rox.one)"]
    RT["Signed Account Context + Pool Router\nX-Rox-Pool · X-Rox-Fallback-Pool · X-Rox-Quota-Remaining"]
  end

  OWN -->|HTTPS + CSRF| OAPI
  CAB -->|Session| CAPI
  OAPI --> SUP
  OAPI --> ALLOC
  SUP -->|Signed Management API| SRC
  SUP --> POOL
  ALLOC -->|Push effective pool allocations| ADM
  CAPI -->|Read remaining projection| ADM
  GW -->|Pre-call reserve & settle| ADM
  ADM --> BOT
```

### Граница ответственности репозиториев (без дублирования правды)

| Репозиторий | Чем владеет | Чего НЕ делает |
| --- | --- | --- |
| **`id-2/0-macro`** (`authentication_service`, `rox_db_client`, `apps/web`) | Идентичность аккаунтов (`account_id`), матрица назначений (`pool_allocations`), пресеты тарифов, аудит владельца, Passkey + 15m `sudo`-сессии, UI `/app/owner` и `/app/settings/*`. | Не хранит plaintext API-ключи и OAuth-токены подписок; не выполняет прямой HTTP-вызов к OpenAI/Anthropic/Google. |
| **`id-2/omniroute-ops`** (`packages/core`, `packages/admin-bot`) | Шифрованное хранение `upstream_sources`, живые счётчики окон (`5h`/`24h`/`7d`/`30d`), `max_concurrency`, авто-калибровка на `429`, двойной атомарный допуск (`user_quota` ∩ `source_hard_cap`), роутинг в `free-models`, Telegram-алерты. | Не хранит бизнес-роли Rox, команды и UI-настройки пользователей. |
| **`id-2/rox-api-omniroute`** (Gateway) | Исполнение маршрута, передача подписанного контекста аккаунта, переключение на `free-models` по решению Core, возврат служебных заголовков `X-Rox-Fallback-Pool` и `X-Rox-Quota-Remaining`. | Не принимает самостоятельных решений о лимитах в обход Core. |

---

## 3. Модель данных и контракты

### 3.1. `omniroute-ops` Core (SQLite/Postgres миграции в `packages/core/src/migrations.ts`)

1. **`upstream_sources`**
   - `source_id TEXT PRIMARY KEY`
   - `provider TEXT NOT NULL` — `openai_api | anthropic_api | gemini_api | google_ultra | chatgpt_pro_200 | claude_max | opencode_go | openrouter_free | custom_openai`
   - `source_kind TEXT NOT NULL` — `api_key | subscription | free_upstream`
   - `display_name TEXT NOT NULL` (напр., `Claude Max #1`, `Anthropic Prod Key`)
   - `secret_ciphertext BLOB` / `secret_hint TEXT` (только последние 4 символа, напр. `sk-ant-...9f2a`; plaintext никогда не возвращается в GET)
   - `oauth_account_ref TEXT` (ссылка на OAuth-подключение OmniRoute для подписок)
   - `models_json TEXT NOT NULL` (список разрешённых моделей + RU-веса `{"claude-sonnet-4": 1.0, "claude-opus-4": 3.0}`)
   - **Жёсткие хардкапы (`hard_caps`):**
     - `hard_cap_usd_day_micro INTEGER` (NULL если не задан)
     - `hard_cap_usd_month_micro INTEGER`
     - `hard_cap_ru_5h REAL`
     - `hard_cap_ru_24h REAL`
     - `hard_cap_ru_7d REAL`
     - `hard_cap_ru_30d REAL`
     - `hard_cap_rpm INTEGER`
     - `max_concurrency INTEGER NOT NULL DEFAULT 2`
     - `safe_buffer_pct INTEGER NOT NULL DEFAULT 10` (резерв владельца, 0–50%)
   - **Наблюдаемое состояние (live telemetry):**
     - `status TEXT NOT NULL` — `healthy | degraded | cooldown | exhausted | auth_expired | paused`
     - `cooldown_until TEXT`
     - `observed_cap_ru_5h REAL` (авто-калибруемый потолок после `429`)
     - `last_429_at TEXT`, `last_error_code TEXT`, `updated_at TEXT`

2. **`capacity_pools`**
   - `pool_id TEXT PRIMARY KEY` (напр., `pool_claude_max`, `pool_chatgpt_pro`, `pool_google_ultra`, `pool_opencode_go`, `pool_paid_api`, **`pool_free_models`**)
   - `name TEXT NOT NULL`
   - `pool_role TEXT NOT NULL` — `primary | fallback_free`
   - `routing_strategy TEXT NOT NULL` — `least_used | fill_first | priority_order | round_robin`
   - `target_overcommit_pct INTEGER NOT NULL DEFAULT 135` (зелёный `≤100%`, жёлтый `101..target_overcommit_pct`, красный `>target_overcommit_pct`)
   - `fallback_pool_id TEXT REFERENCES capacity_pools(pool_id)` (по умолчанию указывает на `pool_free_models`)
   - `fallback_on_user_quota INTEGER NOT NULL DEFAULT 1`
   - `fallback_on_pool_exhausted INTEGER NOT NULL DEFAULT 1`
   - `fallback_on_429 INTEGER NOT NULL DEFAULT 1`
   - `enabled INTEGER NOT NULL DEFAULT 1`

3. **`capacity_pool_members`**
   - `pool_id TEXT NOT NULL`, `source_id TEXT NOT NULL`, `priority INTEGER NOT NULL DEFAULT 100`, `weight INTEGER NOT NULL DEFAULT 100`

4. **`pool_window_counters`** (атомарный учёт фактического расхода по окнам `5h`, `24h`, `7d`, `30d`)
   - Ключ `(scope_type ['source'|'pool'|'account_pool'], scope_id, window_kind, window_start_iso)`
   - Поля: `used_requests`, `used_ru`, `used_tokens_in`, `used_tokens_out`, `used_micro_usd`, `in_flight_count`, `reset_at`

### 3.2. `0-macro` (`crates/rox_db/rox_db_client/migrations/20261221010000_owner_supply_allocations.sql`)

1. **`owner_pool_allocation_presets`** — шаблоны квот для тарифов (`free`, `friends`, `team`, `pro`, `power`) по каждому `pool_id`:
   - `preset_id`, `pool_id`, `limit_ru_5h`, `limit_ru_24h`, `limit_ru_7d`, `limit_usd_month_micro`, `share_pct`, `priority_tier` (`high | normal | low`), `allow_free_fallback BOOLEAN NOT NULL DEFAULT true`.
2. **`owner_account_pool_allocations`** — персональные переопределения на `account_id`:
   - `account_id UUID`, `pool_id TEXT`, `mode TEXT` (`inherit_preset | fixed | percent_of_pool | blocked`), поля лимитов на окна `5h`/`24h`/`7d`/`30d` и `usd_month_micro`, `ai_paused BOOLEAN NOT NULL DEFAULT false`, `updated_by_command_id UUID`.
3. **`owner_account_quota_boosts`** — разовые добавки (`+10 запросов сегодня` без изменения тарифа):
   - `boost_id UUID PRIMARY KEY`, `account_id UUID`, `pool_id TEXT`, `extra_ru DOUBLE PRECISION`, `extra_usd_micro BIGINT`, `expires_at TIMESTAMPTZ NOT NULL`, `reason TEXT`, `command_id UUID`.
4. **`owner_sudo_sessions`** — 15-минутное подтверждённое окно для рутинных правок квот:
   - `sudo_session_id UUID PRIMARY KEY`, `owner_account_id UUID NOT NULL`, `credential_id TEXT NOT NULL`, `granted_at TIMESTAMPTZ NOT NULL`, `expires_at TIMESTAMPTZ NOT NULL`, `revoked_at TIMESTAMPTZ`, `scope TEXT NOT NULL` (`routine_allocations`).
   - **Инвариант безопасности:** `owner_sudo_sessions` **никогда** не допускается для операций уровня `critical` (`add_source`, `rotate_source_secret`, `delete_source`, `update_global_hard_cap`, `publish_policy`, `rollback_policy`, `close_account`, `revoke_owner`) — для них всегда требуется свежая подпись Passkey.

### 3.3. Алгоритм двойного допуска и Free-Pool Fallback (в Core + Gateway)

При каждом запросе пользователя `(account_id, requested_model, estimated_ru, estimated_micro_usd)`:
1. Найти целевой пул `P` для `requested_model` из эффективной матрицы `account_id`.
2. Проверить **Барьер A (личный остаток пользователя в `P`)**: `user_used(window) + estimated <= user_limit(window) + active_boosts(window)`.
3. Проверить **Барьер B (живой хардкап источников в `P`)**: среди `healthy` источников с `in_flight < max_concurrency` найти источник `S`, где `source_used + estimated <= effective_cap * (1 - safe_buffer_pct/100)`.
4. **Если оба барьера пройдены:** зарезервировать `in_flight + 1` и расчётный объём, отправить запрос в `S`, по завершении выполнить `settle` по реальным токенам/RU.
   - Если от провайдера пришёл `429`: поставить `S` в `cooldown`, откалибровать `observed_cap`, попробовать следующий `healthy` источник в `P`.
5. **Если Барьер A не пройден (личная квота исчерпана) ИЛИ Барьер B не пройден (пул исчерпан / все источники в cooldown):**
   - Если у пула и пользователя включён `fallback_pool_id = pool_free_models`:
     - Выбрать первый доступный источник/модель в `pool_free_models` с учётом мягкого anti-abuse RPM лимита бесплатного пула.
     - Выполнить запрос через `pool_free_models`, добавить в ответ заголовки:
       - `X-Rox-Served-Pool: pool_free_models`
       - `X-Rox-Fallback-Reason: user_window_exhausted | pool_exhausted | upstream_cooldown`
       - `X-Rox-Primary-Reset-At: <ISO timestamp>`
       - `X-Rox-Model-Served: <actual free model id>`
     - Записать факт `fallback_to_free = true` в журнал расхода (не списывая платный лимит!).
   - Если `pool_free_models` выключен или тоже недоступен: вернуть честный `429` с кодом причины и точным временем `reset_at` (никогда не списывать сверх хардкапа!).

---

## 4. API-контракты между `apps/web`, `authentication_service` и `omniroute-ops` Core

### 4.1. Новые домены в `services/authentication_service/src/api/owner.rs`
Расширяем `OwnerDomain` (`Directory | Membership | Policy | Services | Capacity` → + **`Supply`** + **`Allocations`**):
- `POST /auth/owner/read` (`domain: "supply"`):
  - `view: "dashboard"` — сводка всех пулов (включая `pool_free_models`), % загрузки, % овербукинга, алерты, топ-5 пользователей.
  - `view: "sources"` — список `upstream_sources` (только метаданные и `secret_hint`, без секретов!), живые остатки по окнам и статус cooldown.
  - `view: "pools"` — список `capacity_pools`, состав источников, стратегия балансировки, цепочка fallback.
- `POST /auth/owner/read` (`domain: "allocations"`):
  - `view: "matrix"` — полная матрица `пользователи × пулы` с полями: `allocated`, `used`, `remaining`, `reset_at`, `active_boost`, `in_fallback_mode`, плюс агрегат пула (`pool_effective_capacity`, `total_allocated`, `overcommit_pct`, `pool_remaining_now`).
  - `view: "user_detail"` (`account_id`) — детальные остатки пользователя, активные бусты и последние 20 запросов с колонкой `served_pool / fallback_reason`.
- `POST /auth/owner/sudo/activate` — одноразовая Passkey-подпись, открывающая 15-минутное `sudo`-окно для рутинных команд (`set_user_allocation`, `grant_boost`, `toggle_ai_pause`).
- `POST /auth/owner/commands/preview` & `/execute` — добавляются команды:
  - `supply.upsert_api_key` *(critical — всегда свежий Passkey)*
  - `supply.upsert_subscription` *(critical)*
  - `supply.update_hard_caps` *(critical)*
  - `supply.upsert_pool` (включая конфигурацию `pool_free_models` и порядок бесплатных моделей) *(critical)*
  - `supply.test_source` / `supply.toggle_source_pause` *(sudo OK)*
  - `allocations.upsert_preset` *(critical)*
  - `allocations.set_user_allocation` *(sudo OK)*
  - `allocations.grant_boost` *(sudo OK)*
  - `allocations.toggle_user_ai_pause` *(sudo OK)*

### 4.2. Клиентский endpoint для личного кабинета пользователя
- `GET /auth/account/quotas` (добавить в `services/authentication_service/src/api/account_cabinet.rs`):
  - Возвращает **только** обезличенную проекцию для текущего `account_id`:
    - список доступных групп моделей (напр., `Claude`, `ChatGPT`, `Gemini`, `Coding`),
    - `remaining_requests`, `limit_requests`, `window_label` (`5ч` / `24ч` / `30д`), `reset_at`,
    - `fallback_active: boolean`, `fallback_label` (напр., `«Бесплатные модели до 02:15»`).
  - **Запрещено возвращать:** названия ваших подписок (`chatgpt_pro_200`), ID ключей, общий размер пула владельца или % овербукинга.

---

## 5. План доработки UI/UX админки (`/app/owner`)

1. **Переход на `@ui` и единую оболочку Rox:** отказ от моноширинного inline-CSS `OWNER_CSS` в пользу токенов `themeColorTokens.ts`, поддержка светлой/тёмной темы и скрытый пункт `Панель владельца` в пользовательском меню (отображается только при `200 OK` от `/auth/owner/session`).
2. **Обновлённая навигация (9 чистых разделов вместо разрозненных 11):**
   - **Обзор** (новый живой дашборд пулов, овербукинга и алертов)
   - **Источники и Пулы** *(новый)* — API-ключи с хардкапами, подписки (`Google Ultra`, `ChatGPT Pro 200`, `Claude Max`, `OpenCode Go`) и отдельный блок **`Бесплатные модели (Fallback)`**
   - **Нарезка лимитов** *(новый)* — матрица «По пулам» / «По пользователям», ползунки квот, живой индикатор овербукинга, шаблоны тарифов
   - **Люди** *(обновлённый `Directory.tsx`)* — колонка живых остатков, карточка с прогресс-барами, быстрый `+10 запросов сегодня` буст, пауза ИИ и трассировка запросов (`Primary` vs `Fallback`)
   - **Команды и Компании** (объединённый вид из `Directory.tsx`)
   - **Правила** *(переработанный `Limits.tsx`)* — визуальный конструктор вместо голого JSON `<textarea>` (JSON только в опциональном «Режиме кода»)
   - **Расход и Мощность** (объединение `Usage.tsx` + `Capacity.tsx` с автозагрузкой существующих пулов без ручного ввода строк)
   - **Сервисы и Ключи** (`Services.tsx` + read-only инвентарь `Keys.tsx`)
   - **Журнал** (`Audit.tsx`)
3. **Интерактивный прототип для согласования визуала:** создан рядом в [owner-admin-prototype.html](file:///Users/t/Projects/0-macro-architecture/owner-supply-pools/owner-admin-prototype.html) — полностью кликабельный автономный прототип всех ключевых экранов, симуляции `429`, овербукинга и fallback на пул бесплатных моделей.

---

## 6. Последовательность реализации (PRs и Implementation Units)

> **Предусловие:** PR #106 (`Account State Contract PR1`) и базовый `ASI-705` (единый `account_id` и отказ от общего `ROX_API_KEY`).

| PR | Репозиторий | Units | Границы файлов | Критерий приёмки и верификация |
| --- | --- | --- | --- | --- |
| **PR-S1: Supply & Pools Core** | `id-2/omniroute-ops` | `S1` (таблицы `upstream_sources`, `capacity_pools`, `pool_window_counters`, шифрование ключей), `S2` (менеджмент-API `/rox/owner/sources`, `/rox/owner/pools`, тест источника, `pool_free_models`) | `packages/core/src/migrations.ts`, `packages/core/src/supply.ts` *(new)*, `packages/core/src/rox-api.ts`, `packages/core/src/store.ts` | Unit + integration тесты в `packages/core`: секрет шифруется и не утекает в GET; хардкап блокирует сверхлимит; `pool_free_models` конфигурируется отдельно. |
| **PR-S2: Dual-Barrier Admission & Free-Pool Fallback** | `id-2/omniroute-ops` + `id-2/rox-api-omniroute` | `S3` (двойной барьер: `user_quota` ∩ `source_hard_cap`, `max_concurrency`, авто-калибровка на `429` + cooldown), `S4` (маршрутизация fallback в `pool_free_models` и заголовки `X-Rox-Fallback-*`) | `omniroute-ops/packages/core/src/settlement.ts`, `packages/core/src/admission.ts` *(new)*; `rox-api-omniroute` router/proxy | E2E-тест на 2 одновременных юзерах: при исчерпании окна подписки или `429` запрос уходит в `pool_free_models`, платный счётчик не уменьшается, заголовок `X-Rox-Fallback-Pool: pool_free_models` присутствует. |
| **PR-S3: Owner Supply & Allocations Backend + 15m Sudo** | `id-2/0-macro` | `S5` (миграция `owner_supply_allocations.sql`, `owner_sudo_sessions`), `S6` (`owner_supply.rs`, `owner_allocations.rs`, интеграция в `api/owner.rs` + `account_cabinet.rs` `/account/quotas`) | `crates/rox_db/rox_db_client/migrations/20261221010000_owner_supply_allocations.sql`, `services/authentication_service/src/service/owner_supply.rs` *(new)*, `owner_allocations.rs` *(new)*, `api/owner.rs`, `api/account_cabinet.rs` | `cargo test -p authentication_service owner_supply owner_allocations`: критичные команды отклоняют `sudo` и требуют свежий Passkey; буст истекает по TTL; `/account/quotas` не содержит upstream-метаданных. |
| **PR-S4: Owner Console Redesign (`/app/owner`)** | `id-2/0-macro` | `S7` (дизайн-система `@ui`, скрытая кнопка входа, 15m `sudo` UX, дашборд «Обзор»), `S8` (экраны «Источники и Пулы» + блок «Бесплатные модели», «Нарезка лимитов» с калькулятором овербукинга, обновлённые «Люди» и визуальные «Правила») | `apps/web/src/features/owner-admin/OwnerAdmin.tsx`, `SupplyPools.tsx` *(new)*, `AllocationsMatrix.tsx` *(new)*, `Directory.tsx`, `Limits.tsx`, `client.ts` | `pnpm --filter @macro/web test owner-admin` + `typecheck` + визуальная проверка в браузере (light/dark, desktop/mobile). |
| **PR-S5: User Cabinet Quota View & Admin-Bot Alerts** | `id-2/0-macro` + `id-2/omniroute-ops` | `S9` (блок остатков и индикатор fallback в `/app/settings/overview` и `/app/settings/inference-usage`), `S10` (алерты в `packages/admin-bot`: 80%/95% hard cap, `429` cooldown, протухший OAuth подписки, суточная сводка) | `apps/web/src/features/settings/rox-account/Overview.tsx`, `InferenceUsage.tsx`; `omniroute-ops/packages/admin-bot/src/alerts.ts` *(new)* | Unit-тесты UI кабинета + тесты `admin-bot` на дедупликацию алертов (не чаще 1 раза в окно на источник). |

---

## 7. Риски и меры защиты

| Риск | Последствие | Мера в архитектуре |
| --- | --- | --- |
| Ранний `429` / скрытое урезание окна подписки провайдером | Пользователи получают ошибки до исчерпания номинального лимита | `max_concurrency = 1..2`, буфер 10–15%, авто-cooldown, авто-калибровка `observed_cap` и мгновенный fallback в `pool_free_models`. |
| Перерасход платного API-ключа из-за гонки параллельных запросов | Выход за жёсткий денежный лимит | Предавторизационный резерв (`reserve`) до вызова провайдера в одной транзакции Core; при исчерпании — мгновенный переход в `pool_free_models` или отказ. |
| Утечка ключей или данных о подписках пользователю | Компрометация ключей / раскрытие внутренней кухни | Ключи шифруются в Core, в UI возвращается только `secret_hint`; `/auth/account/quotas` отдаёт только агрегированные остатки и таймер сброса. |
| Избыточный овербукинг (>150%) на малом числе подписок | Пользователи часто попадают в бесплатный пул раньше своего лимита | Живой индикатор овербукинга в «Нарезке лимитов» + график доли fallback-запросов на «Обзоре» (если доля fallback > 15% за 24ч — алерт владельцу докупить/добавить слот). |
