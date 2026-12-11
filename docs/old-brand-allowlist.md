# Разрешённые следы прежнего имени

Проверка `scripts/check-old-brand.sh` читает эту таблицу и сама никаких исключений не хранит. Каждая строка отвечает на три вопроса: какое имя разрешено, где оно разрешено и почему его нельзя убрать сейчас.

- **Имя** — точное имя так, как его находит проверка. Слаг обрывается на втором дефисе, поэтому `macro-database-add` попадает под имя `macro-database`. Несколько имён в одной строке разделяются запятой.
- **Где** — шаблоны путей через запятую. Звёздочка закрывает и вложенные папки: `docs/*` покрывает `docs/design/x.md`. Одно звёздочное имя без папки закрывает весь репозиторий.
- **Почему** — причина, по которой имя осталось. Если причина перестала быть верной, строку удаляют, и проверка снова начинает ругаться на эти места.

Проверка ловит слаг (`macro-foo`), змеиный идентификатор (`macro_foo`), имя в стиле CamelCase (`MacroFoo`), переменную окружения (`MACRO_FOO`) и домен целиком (`macro.ai`, `macro.app`). В коде ищутся только идентификаторы, в документации, данных, стилях и сценариях — ещё слаги и домены.

У действующих страниц в `apps/web`, `apps/marketing` и `apps/marketing/public/startups` дополнительно проверяется отдельное слово `Macro` в заголовке (`<title>`). У сборки CEF проверяется имя пакета в `apps/web/tauri/desktop-cef/Cargo.toml`, а у проверочной сборки — прежние идентификатор и схема ссылки в `apps/web/tests/native/tauri.e2e.conf.json`. Для этих проверок прежнего имени исключения не действуют; обычная проверка документации и тестовых образцов сохраняется.

| Имя | Где | Почему |
| --- | --- | --- |
| `macro-inc` | `*` | ссылки на исходный публичный репозиторий `macro-inc/macro` и одноимённую организацию на GitHub; это чужое имя, а не наше |
| `macro-demo` | `README.md`, `apps/docs/*` | адрес опубликованной страницы записи на демонстрацию и запись журнала изменений о том же маршруте |
| `macro-app` | `README.md`, `docs/*` | имя страницы приложения в App Store и имена проектов Firebase `macro-app-prod` и `macro-app-dev`; адреса магазина и проектов менять нельзя |
| `macro-cla` | `CONTRIBUTING.md`, `services/*` | команда `/macro-cla` в комментариях, которую читает обработчик соглашения, и её описание |
| `macro.ai` | `agent-teammates/starter-agent/*`, `apps/web/*`, `crates/*`, `docs/*`, `infra/*`, `packages/*`, `services/*` | имя семейства инструментов агента в описаниях, инфраструктуре и подсказках; меняется только вместе с протоколом |
| `MacroUserIdStr` | `.sqlx/*` | тип Rust в сохранённом кэше запросов sqlx: кэш помнит имя до переименования и обновляется пересборкой запросов |
| `macro-inmem` | `.sqlx/*`, `docs/*` | прежнее значение поля harness у сессий агента и его описание в проектном документе; старые сессии читаются по этому значению |
| `macro-fusionauth` | `.agents/*` | имя контейнера FusionAuth на локальном стенде в навыке запуска |
| `macro_user` | `apps/docs/*`, `crates/*`, `infra/stacks/*`, `packages/sdk/*`, `services/agent_harness_service/*`, `tooling/ai_billing_cli/*`, `tooling/seed_cli/*` | имя крейта `macro_user_id` и его полей в документации и в данных стенда; переименование требует миграции |
| `MacroUserExtractor`, `macro-1614`, `macro_db`, `macro_device`, `macro_em`, `macro_env`, `macro_id`, `macro_middleware`, `macro_service` | `apps/docs/*` | записи журнала изменений о прошлых выпусках: имена крейтов и заявок тогда были такими |
| `macro-user` | `crates/universal_input/*`, `services/bots/*` | имена заголовков `x-internal-macro-user-id` и `x-rox-bot-for-macro-user-id`, которые уже отправляют клиенты |
| `macro-chat`, `macro-company`, `macro-composer`, `macro-control`, `macro-feature`, `macro-hero`, `macro-home`, `macro-homepage`, `macro-is`, `macro-letter`, `macro-motion`, `macro-preview`, `macro-product`, `macro-result`, `macro-selection`, `macro-standalone`, `macro-task`, `macro-text`, `macro-tile`, `macro-workflow`, `MacroDPA` | `apps/marketing/*` | имена CSS-классов разметки маркетинга; пользователь их не видит, разметка переименовывается отдельно |
| `macro-document`, `macro-email`, `macro-icon`, `macro-mark` | `apps/marketing/*`, `apps/web/*` | имена CSS-классов и значков в разметке маркетинга и приложения |
| `macro-message` | `apps/marketing/*`, `apps/web/*`, `docs/*` | имена CSS-классов пузыря сообщения и их упоминание в документации |
| `macro-database` | `apps/marketing/*`, `infra/stacks/*` | имена CSS-классов макета базы и панели наблюдения за базой |
| `macro-call` | `apps/marketing/*`, `postmortems/*`, `services/*` | имена CSS-классов макета звонка и ключ события в образце обработчика записи |
| `MACRO_SHEET`, `macro-assets`, `macro-at`, `macro-await`, `macro-bundle`, `macro-cef`, `macro-dmg`, `macro-edit`, `macro-editing`, `macro-enabled`, `macro-ios`, `macro-prox`, `macro-shell`, `macro-site`, `macro-static`, `macro-tauri`, `macro-toast`, `macro-video`, `macro_quote` | `apps/*` | имена CSS-классов, префиксы кэша в service worker, ключи SEO-миграции, ветка и инструмент сборки внешнего форка Tauri, переменные сборки и термины про макросы таблиц |
| `macro_rules`, `MACRO_RULES` | `apps/web/*`, `crates/*`, `rules/*`, `services/*`, `tooling/*`, `vendor/*` | служебное слово Rust для объявления макроса и его упоминания в правилах ast-grep; не имя продукта |
| `macro_export` | `apps/web/*`, `crates/*`, `services/*`, `tooling/*`, `vendor/*` | атрибут Rust, открывающий макрос наружу; не имя продукта |
| `macro_use` | `crates/*`, `vendor/*` | стандартный атрибут Rust `#[macro_use]` для области видимости макросов; не имя продукта |
| `macro_task`, `macro_kms` | `crates/rox_db/rox_db_client/migrations/*` | идентификаторы в исторических зафиксированных SQL-миграциях: изменение байтов миграции нарушит контрольные суммы sqlx |
| `macro_event` | `tooling/scripts/crate_moves/*` | исторические TOML-манифесты разделения крейтов upstream |
| `macro-connect` | `apps/web/*`, `crates/*`, `infra/*`, `packages/sdk/*` | имя службы подключений в описании API, инфраструктуре и в документации |
| `macro-computers` | `apps/web/*`, `crates/*`, `docs/*`, `infra/*`, `nix/hosts/*`, `postmortems/*`, `services/*`, `tooling/*` | имя подсистемы удалённых компьютеров и её флага `enable-macro-computers` |
| `macro-local` | `apps/web/*`, `crates/*`, `docs/*`, `infra/local/*`, `tooling/xtask/*` | имена локального стенда: кэш пакетов, профиль compose и путь OpenBao |
| `macro-free` | `apps/web/*`, `docs/*` | английское «macro-free» о таблицах Excel без макросов, а не о продукте |
| `macro.app` | `apps/*`, `docs/*` | имя уже выпущенного мобильного пакета `com.macro.app.prod` в руководствах и тестовых сценариях (кроме жёстко проверяемого `tauri.e2e.conf.json`) |
| `macro-component`, `macro-style` | `apps/web/*`, `docs/*`, `services/*` | имена директив разметки холста блоков в описании и подсказке |
| `macro-access`, `macro-api` | `apps/web/*`, `packages/sdk/*` | имена заголовков доступа в описаниях API; клиенты их уже отправляют |
| `macro-agent` | `.agents/*`, `crates/*`, `docs/*`, `nix/macro-box/*`, `packages/*`, `postmortems/*` | имя службы агента внутри MicroVM и её файлов запуска |
| `macro-code` | `crates/*`, `postmortems/*` | имя заголовка `x-macro-code-execution` в загрузчике Deno |
| `macro-box` | `checks/*`, `crates/*`, `docs/*`, `nix/hosts/*`, `nix/macro-box/*`, `packages/*`, `postmortems/*`, `services/*`, `tooling/*` | имя подсистемы MicroVM, которая в дереве и на машинах до сих пор называется `macro-box` |
| `macro-lifecycle` | `crates/*`, `docs/*`, `infra/local/*`, `infra/openbao/*` | имена политик жизненного цикла секретов OpenBao |
| `macro-audit` | `crates/*`, `infra/local/*`, `infra/openbao/*` | имена аудита в спецификации и в сценариях OpenBao |
| `macro-generated` | `crates/*`, `tooling/*` | английское «macro-generated» о типах, порождённых макросом, а не о продукте |
| `macro-brain` | `crates/*`, `postmortems/*` | имя службы гостевой машины агента |
| `macro-drafting` | `crates/*` | имя docker-сети стенда замеров черновиков |
| `macro-access`, `macro-refresh`, `macro_user`, `macro-sdk`, `macro-rox`, `macro-email`, `macro_rules`, `macro-app` | `docs/rebrand-migration.md`, `docs/stand-runbook.md` | журнал переименования и книга стенда называют прежние имена, потому что описывают сам перенос |
| `macro-1509`, `macro-1989`, `macro-2014`, `macro-2061` | `crates/*` | номера старых заявок в образце данных для проверки склейки задач |
| `MACRO_API` | `docker/*`, `services/transcription/*`, `tooling/xtask/*` | имя переменной окружения службы расшифровки и её описание |
| `macro-3564`, `macro-android`, `macro-assetlinks`, `macro-computer`, `macro-lgtm`, `macro-sourcemap`, `macro-task03` | `docs/*` | имена веток, путей, контейнеров и номеров заявок прошлых выпусков в проектной документации |
| `macro-internal` | `docs/*`, `infra/*` | имя внутреннего заголовка вызова и связанные с ним имена в инфраструктуре |
| `macro-db` | `crates/*`, `docs/*`, `infra/*`, `postmortems/*`, `services/*`, `tooling/*` | имена баз и путей доступа, используемые стендом и книгами дежурств |
| `macro-435922` | `docs/*`, `nix/hosts/*` | номер проекта Google Cloud, к которому привязаны ресурсы |
| `macro-eng` | `docs/*`, `services/unfurl_service/*` | имя рабочего пространства Linear в ссылках на заявки |
| `macro-certs` | `infra/local/*` | путь к каталогу самоподписанных сертификатов локального стенда |
| `macro-passwords` | `infra/local/*`, `infra/openbao/*` | имя службы и аудитории выпуска паролей в OpenBao |
| `macro-dev` | `infra/openbao/*`, `infra/stacks/*` | имена путей и профилей разработки в OpenBao и в стеке |
| `macro-alert`, `macro-alerts`, `macro_alerts`, `macro-cache`, `macro-channel`, `macro-ci`, `macro-observability`, `macro-postgres`, `macro-run`, `macro-web`, `macro-2731` | `infra/stacks/*` | имена стеков, контейнеров, дашбордов и правил тревог стендов наблюдения |
| `macro-boxes` | `nix/hosts/*` | имена правил сетевого экрана для машин MicroVM |
| `macro-chromium`, `macro-display`, `macro-openbox` | `nix/macro-box/*` | имена служб и файлов графической среды MicroVM |
| `macro-swagger2openapi` | `nix/swagger2openapi/*` | имя пакета в файле блокировки зависимостей |
| `macro-my` | `packages/sdk-mcp/*` | имя инструмента `macro-my_principal_id` в снимке описания инструментов |
| `macro-new`, `macro-token` | `services/agent_harness_service/*` | имя бота `@macro-new` и переменная нагрузки `macro-token` в описании службы агента |
| `macro-logging` | `services/*` | имя корзины журналов в образце события |
| `macro-permissions` | `services/unfurl_service/*` | заголовок старой заявки в примере разбора ссылок |
| `MACRO_AI`, `MACRO_CODER`, `MacroPrompt`, `MacroPromptPermission`, `MacroPromptAttachment`, `macro_absorbed`, `macro_db`, `macro_draft`, `macro_em`, `macro_email`, `macro_id`, `macro_ids`, `macro_prompt`, `macro_user`, `macro_users`, `macro_uuid`, `macro_value`, `macro_workspace` | `.agents/*`, `.github/*`, `.sqlx/*`, `apps/docs/*`, `apps/marketing/*`, `apps/web/*`, `checks/*`, `crates/*`, `docs/*`, `infra/*`, `packages/*`, `postmortems/*`, `services/*`, `tooling/*` | физические имена таблиц и столбцов PostgreSQL (и одноимённых полей JSON API) в действующей базе данных, кэше `.sqlx`, проверочных скриптах, клиентах и исторических SQL-миграциях: переименование без отдельной миграции сломает рабочую схему и контрольные суммы миграций |
| `macro-access`, `macro-api`, `macro-bot`, `macro-channel`, `macro-code`, `macro-connect`, `macro-crm`, `macro-email`, `macro-internal`, `macro-mail`, `macro-new`, `macro-pii`, `macro-refresh`, `macro-runtime`, `macro-sdk`, `macro-user` | `apps/web/*`, `crates/*`, `docs/*`, `infra/*`, `packages/*`, `postmortems/*`, `services/*`, `tooling/*` | имена HTTP-заголовков, cookie, ключей OpenAPI и внутренних меток протокола, которые уже отправляют клиенты и сервисы для обратной совместимости |
| `macro-agent`, `macro-authentication`, `macro-feat`, `macro-minio`, `macro-progress`, `macro-proxy` | `docs/*` | фактические имена контейнеров текущего рабочего стенда и исторических веток в эксплуатационной документации |
| `macro-col`, `macro-logo` | `apps/marketing/*` | внутренние CSS-классы маркетинговой вёрстки |
| `macro-1912`, `macro-1913`, `macro-1915`, `macro-1917`, `macro-1940`, `macro-1966`, `macro-1986`, `macro-2094`, `macro-as`, `macro-atom`, `macro-brand`, `macro-camera`, `macro-canvas`, `macro-chat`, `macro-clipboard`, `macro-cmd`, `macro-composer`, `macro-copy`, `macro-create`, `macro-crop`, `macro-cursor`, `macro-dice`, `macro-document`, `macro-download`, `macro-embed`, `macro-entity`, `macro-error2`, `macro-figma`, `macro-file`, `macro-folder`, `macro-from`, `macro-globe`, `macro-group`, `macro-homepage`, `macro-icons`, `macro-image`, `macro-import`, `macro-is`, `macro-logo`, `macro-macro`, `macro-mcp`, `macro-message`, `macro-person`, `macro-plus`, `macro-prewarm`, `macro-quote`, `macro-restore`, `macro-rpc`, `macro-rss`, `macro-s`, `macro-save`, `macro-sidebar`, `macro-slo`, `macro-split`, `macro-star`, `macro-subscription`, `macro-trash`, `macro-unknown`, `macro-upload`, `macro-vs`, `macro-x` | `postmortems/*` | архивные разборы инцидентов и PR 2025–2026 годов: фиксируют исторические имена веток, CSS-классов, крейтов и заявок на момент событий |
| `macro-agents`, `macro-cluster`, `macro-compare`, `macro-convert`, `macro-event`, `macro-forgejo`, `macro-gql`, `macro-observability`, `macro-openbao`, `macro-opensearch`, `macro-provisioner` | `.agents/*`, `crates/*`, `docs/*`, `infra/*` | внутренние идентификаторы инфраструктурных стеков Pulumi/Kubernetes/OpenBao/OpenSearch и контейнеров стенда |
| `macro-base`, `macro-browser`, `macro-button`, `macro-checked`, `macro-computer`, `macro-credential`, `macro-dev`, `macro-docx`, `macro-env`, `macro-guest`, `macro-home`, `macro-hosted`, `macro-imap`, `macro-invocation`, `macro-key`, `macro-kms`, `macro-nix`, `macro-person`, `macro-prod`, `macro-refusal`, `macro-relay`, `macro-restore`, `macro-solver`, `macro-stream`, `macro-table`, `macro-transcriber`, `macro-ui`, `macro-warmup` | `.agents/*`, `crates/*`, `docker/*`, `docs/*`, `nix/*`, `packages/*`, `services/*`, `tooling/*` | внутренние имена служб MicroVM/NixOS, локальных тестовых контейнеров IMAP/relay, заголовков и проектных спецификаций |
| `macro.dev` | `crates/*`, `docs/*` | локальный домен разработки в тестовых и стендовых конфигурациях |
| `macro.com` | `.sqlx/*`, `apps/*`, `checks/*`, `crates/*`, `docs/*`, `infra/*`, `nix/*`, `packages/*`, `postmortems/*`, `services/*`, `tooling/*` | тестовые фикстуры, сохранённые литералы в кэше `.sqlx`, базовые снимки SEO-миграции и исторические проектные заметки; все пользовательские страницы, шаблоны писем, конфиги Tauri, README, документация и OpenAPI переписаны на `rox.one` движком `tooling/rox_rebrand/apply.py` |
