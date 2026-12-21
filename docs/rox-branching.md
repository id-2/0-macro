# Архитектура веток, резервных копий и 24-часовой синхронизации ROX

Этот документ фиксирует структуру веток в официальном upstream-репозитории
(`macro-inc/macro`) и в нашем продуктовом монорепозитории (`id-2/0-macro`),
правила внесения изменений через Pull Request и порядок ежедневной (каждые 24 часа)
автоматической синхронизации с upstream поверх глубокого ребренда ROX.

---

## 1. Как устроены ветки в оригинальном Upstream (`macro-inc/macro`)

В официальном репозитории `macro-inc/macro` используется **строгая trunk-based модель**:

- **Единственная стабильная ветка — `main`** (защищена от прямых пушей; все изменения
  вливаются squash-коммитами через PR). На 2026-12-11 актуальный HEAD —
  `8d27174a725df4d697d1ea607f7533f270637d39` (релизный тег `v2026.12.10.2`,
  крупная декабрьская реорганизация монорепозитория на гексагональные слои
  `crates/<group>[/<subgroup>]/<name>/{core,inbound,outbound,cli}`).
- **Календарные релизные теги `vYYYY.M.D.N`** ставятся автоматически на коммиты `main`
  (например, `v2026.12.10.0`, `v2026.12.10.1`, `v2026.12.10.2`) — отдельных веток
  `release/*`, `develop` или `staging` в upstream **не существует**.
- Остальные ~3 440 веток в upstream — эфемерные рабочие и агентские ветки:
  - персональные ветки разработчиков (`<author>/<topic>`);
  - автоматические ветки облачных агентов (`cursor/*`, `codex/*`, `devin/*`);
  - `dependabot/*` и `gh-readonly-queue/main/*` (очередь merge queue).
- **Вывод для синхронизации ROX:** единственным достоверным источником обновлений
  upstream является `macro-inc/macro:main` (и его релизные теги `vYYYY.M.D.N`).

---

## 2. Организация веток в `id-2/0-macro`

Все ветки в `id-2/0-macro` разделены на 5 чётких категорий. Ни одна историческая или
сильно расходящаяся ветка не удаляется — они сохранены под защищённым префиксом
`archive/*`, а ключевые состояния зафиксированы датированными `backup/*`.

| Категория / Ветка | Назначение | Защита (GitHub Ruleset) |
| --- | --- | --- |
| **`main`** | Канонический продуктовый ствол ROX: последний синхронизированный upstream + полный глубокий ребренд + все продуктовые подсистемы ROX (`rox-account`, 50 расширений + Marketplace + 21 локаль, `enterprise`, S3/Drive storage gateway, `-v2` изоляция флагов). Автодеплой upstream нейтрализован (`workflow_dispatch`). | **PR-only**: запрещены прямые пуши, force-push и удаление. |
| **`rox/workspace-YYYY-MM-DD`** | Рабочая копия актуального пост-синк состояния `main` (например, `rox/workspace-2026-12-11`) для параллельной разработки и интеграции новых фич отдельными ветками. | Свободное ответвление `feat/*`, слияние в `main` через PR. |
| **`feat/*`, `fix/*`, `chore/*`, `docs/*`** | Короткоживущие ветки под конкретные задачи. Каждая новая задача создаётся в отдельной ветке (в linked worktree) от `main` или `rox/workspace-*` и проходит через Pull Request. | Стандартный PR-цикл. |
| **`sync/upstream-YYYY-MM-DD`** | Автоматические ветки 24-часового сервиса синхронизации (`rox-autosync.timer`). Поверх свежего `upstream/main` программно накатываются глубокий ребренд и патчи ROX, после чего открывается PR в `main`. | PR в `main` после прохождения проверок. |
| **`upstream/main`** | Чистое fast-forward зеркало официального `macro-inc/macro:main` без каких-либо коммитов ROX. | Только fast-forward от официального upstream. |
| **`backup/rox-*`** | Неизменяемые датированные резервные копии состояния исходников до и после крупных синхронизаций:<br>• `backup/rox-before-autosync-2a9080e8`<br>• `backup/rox-pre-sync-2026-12-11-main-c3505f00`<br>• `backup/rox-pre-sync-2026-12-11-work-097d1178`<br>• `backup/rox-synced-2026-12-11-<shortsha>` | **Read-only Ruleset (`#29289424`)**: запрещены удаление, force-push и любые изменения. |
| **`archive/*`** | Архив всех исторических и экспериментальных веток ROX (`archive/rox/work`, `archive/rox/unified-deploy`, `archive/rox/production-deploy`, `archive/feat/rox-account-system`, `archive/integration/rox-extensions`, `archive/integration/rox-catalog`, `archive/integration/rox-enterprise*`, `archive/feature/rox-autosync-v1`, `archive/feature/rox-clean-replay`, `archive/deploy/rox-node`, `archive/rebrand/rox-identifiers`, `archive/recovery/*`, `archive/groma-*`). | **Read-only Ruleset (`#29289424`)**: сохранены для истории и возможного извлечения идей. |

---

## 3. Ежедневный регламент работы с репозиторием

1. **Поступила задача → отдельная ветка в worktree:**
   - От актуального `main` (или рабочей копии `rox/workspace-2026-12-11`) создаётся
     ветка `feat/<slug>` / `fix/<slug>` / `chore/<slug>`.
   - Правки коммитятся атомарными Conventional Commits (`feat(scope): ...`).
2. **Проверка перед отправкой PR:**
   - `python3 tooling/rox_rebrand/apply.py --check` — гарантия отсутствия дрейфа ребренда;
   - `bash scripts/check-old-brand.sh` — отсутствие утечек старого бренда в коде, UI и метаданных сборок;
   - `python3 checks/checks/python/crate_layout.py` и `crate_hex_split.py` — соблюдение гексагональной структуры Rust-крейтов;
   - `python3 checks/checks/python/agents_md_guardrails.py` и `python3 tooling/pii/scan.py` — соблюдение бюджетов `CLAUDE.md`/`AGENTS.md`/`.agents/rules/` и приватности;
   - профильные тесты (`cargo check` / `cargo test` / `bun test`).
3. **Pull Request → Merge в `main`:**
   - Каждое изменение попадает в `main` только через Pull Request.

---

## 4. Как работает 24-часовая программная синхронизация с Upstream

Поскольку глубокий ребренд ROX переименовывает крейты, пути (`crates/**/macro_*` →
`crates/**/rox_*`, `macrod` → `roxd`), npm-пакеты (`@rox-one/*` → `@rox-one/*`) и
идентификаторы (`Macro*` → `Rox*`), наивный `git merge upstream/main` давал бы сотни
ложных конфликтов на каждом переименованном файле.

Поэтому синхронизация работает через **rebrand-normalized 3-way merge**
(`tooling/rox_rebrand/apply.py` + контроллер `id-2/rox-sync-control`):

1. Каждые 24 часа (`05:17 UTC`, `systemd` таймер `rox-autosync.timer` на выделенном
   сервере управления) контроллер `rox-sync-ctl` подтягивает `macro-inc/macro:main`
   и обновляет зеркало `upstream/main` в `id-2/0-macro`.
2. Если `upstream/main` уже является предком `main` (`git merge-base --is-ancestor`),
   записывается чек `outcome: "up_to_date"` без лишних PR.
3. Когда в upstream выходят новые коммиты:
   - Движок находит истинный общий предок `B = merge-base(main, upstream/main)` и
     новый коммит `U = upstream/main`.
   - В изолированных временных деревьях к `B` и `U` программно применяется
     идемпотентный `tooling/rox_rebrand/apply.py`, строя нормализованные проекции
     `T(B)` и `T(U)` в пространстве имён ROX (без переименования физических SQL-таблиц
     PostgreSQL и без изменения применённых миграций).
   - Выполняется 3-стороннее слияние `git merge-tree --write-tree --merge-base=T(B) main T(U)`,
     после чего поверх результата повторно прогоняется `apply.py` и `scripts/check-old-brand.sh`.
   - Создаётся коммит с двумя настоящими родителями (`main` и `U`, чтобы Git сохранял
     точную историю слияния с upstream), пушится ветка `sync/upstream-YYYY-MM-DD` и
     автоматически открывается Pull Request в `main`.
   - Если upstream изменил те же функциональные строки, что и кастомный код ROX,
     контроллер не ломает `main`, а формирует детальный отчёт со списком конфликтующих
     файлов и открывает/обновляет диагностический Issue для точечного разрешения в PR.
