# Автосинхронизация ROX с Upstream (Спецификация v2)

## 1. Назначение и канонические ветки

- **Продуктовый репозиторий:** `id-2/0-macro` (канонический ствол — **`main`**, защищён PR-only Ruleset).
- **Рабочая копия для волн фич:** `rox/workspace-YYYY-MM-DD` (создаётся от проверенного пост-синк `main`; текущая — `rox/workspace-2026-12-11`). Все ежедневные задачи ведутся в отдельных ветках `feat/*`, `fix/*`, `chore/*` и вливаются в `main` через Pull Request.
- **Зеркало официального upstream:** `upstream/main` — чистый fast-forward указатель на `macro-inc/macro:main` без единого коммита ROX. Пуш в `macro-inc/macro` технически заблокирован (`DISABLED_NO_UPSTREAM_PUSH`).
- **Неизменяемые бэкапы и архивы (`Ruleset #29289424`):**
  - `backup/rox-*` — датированные резервные ветки до и после крупных синхронизаций (`backup/rox-before-autosync-2a9080e8`, `backup/rox-pre-sync-2026-12-11-*`, `backup/rox-synced-2026-12-11-*`);
  - `archive/*` — полный сохранённый архив всех исторических веток ROX без удаления.
- **Управляющий репозиторий 24-часового сервиса:** приватный `id-2/rox-sync-control` (`bin/rox-sync-ctl`, `engine/{rules.py,apply.py,daily_sync.py}`, `policy/sync-policy.json`, `systemd/rox-autosync.{service,timer}`). Все upstream GitHub Actions автодеплои в `id-2/0-macro` переведены в ручной `workflow_dispatch: {}`, поэтому обновление `main` безопасно и никогда не вызывает несанкционированный деплой.

## 2. Программный глубокий ребренд и границы совместимости

Движок `tooling/rox_rebrand/apply.py` (синхронная копия в `rox-sync-control/engine/apply.py`) идемпотентно выполняет полный глубокий ребренд:

1. **Переименование путей и пакетов:** `crates/**/macro_*` → `crates/**/rox_*`, `crates/**/macrod` → `crates/**/roxd`, `@rox-one/*` → `@rox-one/*`, bundle ID `com.rox.one`, заголовки и манифесты `Rox`.
2. **Семантическое переименование идентификаторов:** `Macro*` → `Rox*`, `MACRO_*` → `ROX_*`, Rust-пути `rox_db_client::` → `rox_db_client::`, подмодули `crate::rox_user_links::*` с различением PostgreSQL-кастов (`macro_user_id::text` в SQL не переименовывается).
3. **Жёсткие инварианты совместимости БД и протокола:**
   - Физические таблицы, колонки, enum-типы PostgreSQL (`macro_user_id`, `macro_user_links` и др. из `PRESERVED_IDENTIFIERS`) и все исторические `.sql` миграции сохраняются байт-в-байт (контрольные суммы `_sqlx_migrations` неприкосновенны).
   - Пересчёт `.sqlx/query-*.json` выполняется детерминированно только при изменении SQL-строки вне исторических миграций.
   - Изоляция продуктовых фича-флагов сохраняет суффикс `-v2` (`PRODUCT_KEY_SUFFIX = "-v2"` в `feature_flags_core` и `apps/web/src/lib/core/constant/featureFlags.ts`).

## 3. Алгоритм 24-часовой синхронизации (Rebrand-Normalized 3-Way Merge)

Каждые 24 часа (`OnCalendar=*-*-* 05:17:00 UTC`, `Persistent=true`) `rox-autosync.service` запускает `rox-sync-ctl run-now`:

1. **Fetch & Mirror:** получает актуальный `HEAD` ветки `macro-inc/macro:main` (`U`) и обновляет `origin/upstream/main` (fast-forward).
2. **Проверка предка:** если `git merge-base --is-ancestor U origin/main`, фиксирует в `/var/lib/rox-autosync/latest-receipt.json` статус `"outcome": "up_to_date"` и завершает цикл без создания пустых веток или PR.
3. **Нормализованная проекция в пространство ROX:**
   - вычисляет `B = git merge-base origin/main U`;
   - материализует `B` и `U` во временных директориях, применяет к каждому `apply.py` и записывает нормализованные деревья `T(B)` и `T(U)` во временные Git-объекты;
   - выполняет `git merge-tree --write-tree --merge-base=T(B) origin/main T(U)`.
4. **Пост-обработка и верификация кандидата:**
   - при чистом слиянии материализует дерево, повторно прогоняет `apply.py`, проверяет идемпотентность (`apply.py --check` → `0`) и `bash scripts/check-old-brand.sh` → `0`;
   - создаёт merge-коммит с двумя родителями (`-p <main_sha> -p <U>`), пушит ветку `sync/upstream-YYYY-MM-DD` и открывает (или обновляет) Pull Request в `main`.
5. **Обработка структурных конфликтов:**
   - если `merge-tree` обнаружил пересечение правок в одних и тех же строках либо `check-old-brand.sh` нашёл новую неразмеченную утечку бренда, `main` остаётся нетронутым; контроллер сохраняет JSON-отчёт со списком файлов и открывает/обновляет Issue с меткой `autosync-conflict` для разрешения в отдельном PR.

## 4. Наблюдаемая приёмка

- `python3 tooling/rox_rebrand/apply.py --check` возвращает `0` (`rewritten_files: 0`, `moved_paths: 0`).
- `bash scripts/check-old-brand.sh` возвращает `0`.
- `python3 checks/checks/python/crate_layout.py`, `crate_hex_split.py`, `agents_md_guardrails.py` и `tooling/pii/scan.py` возвращают `0`.
- `git merge-base origin/main origin/upstream/main` равен точному синхронизированному SHA официального upstream (`8d27174a725df4d697d1ea607f7533f270637d39`).
- На сервере управления активен `rox-autosync.timer` (`systemctl is-active rox-autosync.timer == active`), `rox-sync-ctl doctor` подтверждает `"overall_healthy": true`, а `/var/lib/rox-autosync/latest-receipt.json` содержит верифицированный чек прогона.
