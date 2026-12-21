# Автосинхронизация ROX с Upstream (Спецификация v3)

## 1. Назначение и канонические ветки

- **Продуктовый репозиторий:** `id-2/0-macro` (канонический ствол — **`main`**, защищён PR-only GitHub Ruleset `#29307787`).
- **Рабочая копия для волн фич:** `rox/workspace-YYYY-MM-DD` (создаётся от проверенного пост-синк `main`; текущая — `rox/workspace-2026-12-11`). Все ежедневные задачи ведутся в отдельных ветках `feat/*`, `fix/*`, `chore/*` и вливаются в `main` исключительно через Pull Request.
- **Зеркало официального upstream:** `upstream/main` — чистый fast-forward указатель на `macro-inc/macro:main` без коммитов ROX.
- **Неизменяемые бэкапы и архивы (`Ruleset #29289424`):**
  - `backup/rox-*` — датированные резервные ветки до и после синхронизаций (`backup/rox-synced-YYYY-MM-DD-<shortsha>`);
  - `archive/*` — полный сохранённый архив исторических веток ROX без удаления.
- **Управляющий репозиторий 24-часового сервиса (сервер `butovo`):** приватный `id-2/rox-sync-control` (`bin/rox-sync-ctl`, `engine/{rules.py,apply.py,daily_sync.py,agent_fixer.py,changelog_ru.py,slack_reporter.py,test_rox_integrity.py}`, `policy/sync-policy.json`, `systemd/rox-autosync.{service,timer}`).

## 2. Программный глубокий ребренд и 5-секционный тест-сьют

Движок `tooling/rox_rebrand/apply.py` идемпотентно выполняет глубокий ребренд и очистку:

1. **Переименование путей, пакетов, физической схемы PostgreSQL и сборок:** `crates/**/rox_*`, `roxd`, `@rox-one/*`, полная миграция физической схемы PostgreSQL и всех 1 408 SQL-миграций (`rox_user`, `rox_user_id`, `rox_id`, `body_rox`, `RoxPrompt` и др. с автоматическим пересчётом `.sqlx`-кешей), а также все 7 конфигов `tauri*.conf.json`, `Info.plist`, `installer-hooks.nsh` (`roxd.exe`), `crash_reporter.cfg` → `Rox` / `com.rox.one` / `rox://`.
2. **Очистка чужих артефактов, логотипов и сторонних трекеров:** автоматическое удаление архивов инцидентов `postmortems/<YYYY>/`, прежних публичных фавиконок и почтовых логотипов в `apps/web/public` и `apps/marketing/public`, замена зелёного SVG-глифа `M` на знак `Rox` (`rox-mark.png`) и нейтрализация сторонних рекламных/аналитических идентификаторов (`G-52HPEL3FTV`, `AW-11035820781`, `GTM-M58X7PJ8`, `639142540393286`).
3. **Универсальный проверочный контур (`scripts/verify-rox-integrity.sh` / `tooling/rox_verify/test_rox_integrity.py` + `tooling/rox_verify/verify_pg_migrations.py`):**
   - `TestBrandAndIdentifierHygiene` — идемпотентность `apply.py --check`, `check-old-brand.sh`, метаданные десктопных и мобильных сборок;
   - `TestThirdPartyAndLegacyUrlHygiene` — отсутствие чужих трекеров, пикселей и старых доменов в HTML и шаблонах писем;
   - `TestMediaAssetsAndLogoIntegrity` — валидность бинарных заголовков PNG/ICNS/ICO, XML-структуры SVG, существование всех иконок манифестов и отсутствие старого логотипа;
   - `TestRoxPatchesAndSubsystems` — сохранность `enterprise`, `passwords`, `rox_auth`, 50 пакетов `extensions` (`acting_session_id`), `-v2` изоляции `ProductKey`, офлайн-кешей `.sqlx` и нейтрализации автодеплоев upstream;
   - `TestRussianLocalizationIntegrity` — полнота и валидность `apps/web/src/lib/i18n/locales/ru.ts`, `extensions/ru.ts` и всех 50 словарей `extensions/locales/ru/*.json`.

## 3. Суточный цикл синхронизации, агентской доводки, Slack-треда и русскоязычного Changelog

Каждые 24 часа (`OnCalendar=*-*-* 05:17:00 UTC`, `Persistent=true`) `rox-autosync.service` выполняет полный конвейер:

1. **Ежедневный тред в Slack (`#eng-releases`):** создаёт корневое сообщение дня с зафиксированной дельтой (наши коммиты/PR за сутки + новые коммиты/PR из `macro-inc/macro:main` поверх `merge-base`) и ведёт пошаговый журнал внутри этого треда.
2. **Проекция ребренда и 3-way слияние:** проецирует `T(base)` и `T(upstream)` через `apply.py` и накладывает поверх них все наши правки из `main` (`git merge-tree --write-tree --merge-base=T(base) main T(upstream)`).
3. **Автономная проверка и ремонт AI-агентом (`agent_fixer.py`):** при пересечениях слияния или срабатывании любого из 6 проверочных гейтов агент автоматически вносит точечные исправления и повторно прогоняет весь тест-сьют.
4. **Авто-вливание и датированный бэкап:** когда все тесты и гейты проходят (`exit 0`), контроллер открывает и автоматически вливает PR `sync/upstream-YYYY-MM-DD` → `main` (`merge_method=merge` с сохранением 2-parent истории upstream) и создаёт защищённую ветку бэкапа `backup/rox-synced-YYYY-MM-DD-<shortsha>`. При неразрешимом конфликте `main` не затрагивается — открывается `Draft PR` и отправляется уведомление в `#agent-failures`.
5. **Публикация русскоязычного Changelog (`#changelog` + GitHub Release):** после успешного обновления автоматически формируется и публикуется журнал изменений **полностью на русском языке** в двух группах:
   - **Группа 1 (наверху):** *Наши изменения (Rox)* — влитые PR из `id-2/0-macro`;
   - **Группа 2 (ниже):** *Синхронизированные обновления из Upstream* — влитые PR из `macro-inc/macro`;
   внутри каждой группы пункты разбиты по 8 продуктовым поверхностям со стандартными буллетами и прямыми ссылками на соответствующие Pull Request.
