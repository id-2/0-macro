# Разрешённые следы прежнего имени

Проверка `scripts/check-old-brand.sh` читает эту таблицу и сама никаких исключений не хранит. Каждая строка отвечает на три вопроса: какое имя разрешено, где оно разрешено и почему его нельзя убрать сейчас.

- **Имя** — точное имя так, как его находит проверка. Слаг обрывается на втором дефисе, поэтому `macro-database-add` попадает под имя `macro-database`. Несколько имён в одной строке разделяются запятой.
- **Где** — шаблоны путей через запятую. Звёздочка закрывает и вложенные папки: `docs/*` покрывает `docs/design/x.md`. Одно звёздочное имя без папки закрывает весь репозиторий.
- **Почему** — причина, по которой имя осталось. Если причина перестала быть верной, строку удаляют, и проверка снова начинает ругаться на эти места.

Проверка ловит слаг (`macro-foo`), змеиный идентификатор (`macro_foo`), имя в стиле CamelCase (`MacroFoo`), переменную окружения (`MACRO_FOO`) и домен целиком (`macro.ai`, `macro.app`). В коде ищутся только идентификаторы, в документации, данных, стилях и сценариях — ещё слаги и домены.

У действующих страниц в `apps/web`, `apps/marketing` и `apps/marketing/public/startups` дополнительно проверяется отдельное слово `Macro` в заголовке (`<title>`). У сборки CEF проверяется имя пакета в `apps/web/tauri/desktop-cef/Cargo.toml`, а у проверочной сборки — прежние идентификатор и схема ссылки в `apps/web/tests/native/tauri.e2e.conf.json`. Для этих проверок прежнего имени исключения не действуют; обычная проверка документации и тестовых образцов сохраняется.

Отдельное слово `Macro` в тексте, который видят люди (подписи, окна, переводы, уведомления), проверяет `tooling/rox_rebrand/visible_name.py`. Там же записано, где слово остаётся данными: идентификаторы сохранённых тем, строки уже отправленных приглашений, класс SDK.

| Имя | Где | Почему |
| --- | --- | --- |
| `macro-theme`, `macro-selected` | `apps/web/index.html` | ключи браузера `macro-theme-mode` и `macro-selected-theme` нужны для переноса прежнего выбора темы до первой отрисовки |
| `macro_user`, `macro_organization` | `crates/platform/auth/rox_auth/src/middleware/decode_jwt.rs` | входные JWT claims `macro_user_id`, `macro_organization_id` сохраняются как aliases действующих токенов; parser предпочитает новые `rox_*` claims, а regression tests проверяют legacy и dual-claim токены |
| `macro_user` | `infra/stacks/fusionauth-instance/templates/populate_jwt_local.js` | локальный FusionAuth выдаёт одновременно `rox_user_id` и совместимый `macro_user_id`; удалять старый claim можно только вместе с миграцией его потребителей |
| `macro-inc` | `*` | ссылки на исходный публичный репозиторий `macro-inc/macro` и одноимённую организацию на GitHub; это чужое имя, а не наше |
| `macro-demo` | `README.md`, `apps/docs/*` | адрес опубликованной страницы записи на демонстрацию и запись журнала изменений о том же маршруте |
| `macro-app` | `README.md`, `docs/*` | имя страницы приложения в App Store и имена проектов Firebase `macro-app-prod` и `macro-app-dev`; адреса магазина и проектов менять нельзя |
| `macro-cla` | `CONTRIBUTING.md`, `services/*` | команда `/macro-cla` в комментариях, которую читает обработчик соглашения, и её описание |
| `macro.ai` | `agent-teammates/starter-agent/*`, `apps/web/*`, `crates/*`, `docs/*`, `infra/*`, `packages/*`, `services/*` | имя семейства инструментов агента в описаниях, инфраструктуре и подсказках; меняется только вместе с протоколом |
| `macro-inmem` | `.sqlx/*`, `docs/*` | прежнее значение поля harness у сессий агента и его описание в проектном документе; старые сессии читаются по этому значению |
| `macro-fusionauth` | `.agents/*` | имя контейнера FusionAuth на локальном стенде в навыке запуска |
| `MacroUserExtractor`, `macro-1614`, `macro_db`, `macro_device`, `macro_em`, `macro_env`, `macro_id`, `macro_middleware`, `macro_service`, `macro_user` | `apps/docs/*` | записи журнала изменений о прошлых выпусках: имена крейтов и заявок тогда были такими |
| `macro-user` | `crates/universal_input/*`, `services/bots/*` | имена заголовков `x-internal-macro-user-id` и `x-rox-bot-for-macro-user-id`, которые уже отправляют клиенты |
| `macro-chat`, `macro-company`, `macro-composer`, `macro-control`, `macro-feature`, `macro-hero`, `macro-home`, `macro-homepage`, `macro-is`, `macro-letter`, `macro-motion`, `macro-preview`, `macro-product`, `macro-result`, `macro-selection`, `macro-standalone`, `macro-task`, `macro-text`, `macro-tile`, `macro-workflow`, `MacroDPA` | `apps/marketing/*` | имена CSS-классов разметки маркетинга; пользователь их не видит, разметка переименовывается отдельно |
| `macro-document`, `macro-email`, `macro-icon`, `macro-mark` | `apps/marketing/*`, `apps/web/*` | имена CSS-классов и значков в разметке маркетинга и приложения |
| `macro-message` | `apps/marketing/*`, `apps/web/*`, `docs/*` | имена CSS-классов пузыря сообщения и их упоминание в документации |
| `macro-database` | `apps/marketing/*`, `infra/stacks/*` | имена CSS-классов макета базы и панели наблюдения за базой |
| `macro-call` | `apps/marketing/*`, `services/*` | имена CSS-классов макета звонка и ключ события в образце обработчика записи |
| `MACRO_SHEET`, `macro-assets`, `macro-at`, `macro-await`, `macro-bundle`, `macro-cef`, `macro-dmg`, `macro-edit`, `macro-editing`, `macro-enabled`, `macro-ios`, `macro-prox`, `macro-shell`, `macro-site`, `macro-static`, `macro-tauri`, `macro-toast`, `macro-video`, `macro_quote` | `apps/*` | имена CSS-классов, префиксы кэша в service worker, ключи SEO-миграции, ветка и инструмент сборки внешнего форка Tauri, переменные сборки и термины про макросы таблиц |
| `macro_rules`, `MACRO_RULES` | `apps/web/*`, `crates/*`, `rules/*`, `services/*`, `tooling/*`, `vendor/*` | служебное слово Rust для объявления макроса и его упоминания в правилах ast-grep; не имя продукта |
| `macro_definition`, `macro_invocation` | `tooling/xtask/crates/xtask_code_graph/*` | виды узлов в грамматике Rust для tree-sitter; не имя продукта |
| `macro_invocation` | `rules/*` | имя узла грамматики tree-sitter-rust, на который ссылаются правила ast-grep; не имя продукта |
| `macro_export` | `apps/web/*`, `crates/*`, `services/*`, `tooling/*`, `vendor/*` | атрибут Rust, открывающий макрос наружу; не имя продукта |
| `macro_use` | `crates/*`, `vendor/*` | стандартный атрибут Rust `#[macro_use]` для области видимости макросов; не имя продукта |
| `macro_db`, `macro_event`, `macro_user` | `tooling/scripts/crate_moves/*` | исторические TOML-манифесты и скрипт разделения крейтов upstream |
| `macro-connect` | `apps/web/*`, `crates/*`, `infra/*`, `packages/sdk/*` | имя службы подключений в описании API, инфраструктуре и в документации |
| `macro-computers` | `apps/web/*`, `crates/*`, `docs/*`, `infra/*`, `nix/hosts/*`, `services/*`, `tooling/*` | имя подсистемы удалённых компьютеров и её флага `enable-macro-computers` |
| `macro-local` | `apps/web/*`, `crates/*`, `docs/*`, `infra/local/*`, `tooling/xtask/*` | имена локального стенда: кэш пакетов, профиль compose и путь OpenBao |
| `macro-free` | `apps/web/*`, `docs/*` | английское «macro-free» о таблицах Excel без макросов, а не о продукте |
| `macro.app` | `apps/*`, `docs/*` | имя уже выпущенного мобильного пакета `com.macro.app.prod` в руководствах и тестовых сценариях (кроме жёстко проверяемого `tauri.e2e.conf.json`) |
| `macro-component`, `macro-style` | `apps/web/*`, `docs/*`, `services/*` | имена директив разметки холста блоков в описании и подсказке |
| `macro-access`, `macro-api` | `apps/web/*`, `packages/sdk/*` | имена заголовков доступа в описаниях API; клиенты их уже отправляют |
| `macro-agent` | `.agents/*`, `crates/*`, `docs/*`, `nix/macro-box/*`, `packages/*` | имя службы агента внутри MicroVM и её файлов запуска |
| `macro-code` | `crates/*` | имя заголовка `x-macro-code-execution` в загрузчике Deno |
| `macro-box` | `checks/*`, `crates/*`, `docs/*`, `nix/hosts/*`, `postmortems/*`, `nix/macro-box/*`, `packages/*`, `services/*`, `tooling/*` | имя подсистемы MicroVM, которая в дереве и на машинах до сих пор называется `macro-box` |
| `macro-lifecycle` | `crates/*`, `docs/*`, `infra/local/*`, `infra/openbao/*` | имена политик жизненного цикла секретов OpenBao |
| `macro-audit` | `crates/*`, `infra/local/*`, `infra/openbao/*` | имена аудита в спецификации и в сценариях OpenBao |
| `macro-generated` | `crates/*`, `tooling/*` | английское «macro-generated» о типах, порождённых макросом, а не о продукте |
| `macro-brain` | `crates/*` | имя службы гостевой машины агента |
| `macro-drafting` | `crates/*` | имя docker-сети стенда замеров черновиков |
| `macro-access`, `macro-refresh`, `macro_user`, `macro-sdk`, `macro-rox`, `macro-email`, `macro_rules`, `macro-app` | `docs/rebrand-migration.md`, `docs/stand-runbook.md` | журнал переименования и книга стенда называют прежние имена, потому что описывают сам перенос |
| `macro-1509`, `macro-1989`, `macro-2014`, `macro-2061` | `crates/*` | номера старых заявок в образце данных для проверки склейки задач |
| `MACRO_API` | `docker/*`, `services/transcription/*`, `tooling/xtask/*` | имя переменной окружения службы расшифровки и её описание |
| `macro-3564`, `macro-android`, `macro-assetlinks`, `macro-computer`, `macro-lgtm`, `macro-sourcemap`, `macro-task03` | `docs/*` | имена веток, путей, контейнеров и номеров заявок прошлых выпусков в проектной документации |
| `macro-internal` | `docs/*`, `infra/*` | имя внутреннего заголовка вызова и связанные с ним имена в инфраструктуре |
| `macro-db` | `crates/*`, `docs/*`, `infra/*`, `services/*`, `tooling/*` | имена баз и путей доступа, используемые стендом и книгами дежурств |
| `macro-435922` | `docs/*`, `nix/hosts/*` | номер проекта Google Cloud, к которому привязаны ресурсы |
| `macro-eng` | `docs/*`, `services/unfurl_service/*` | имя рабочего пространства Linear в ссылках на заявки |
| `macro-certs` | `infra/local/*` | путь к каталогу самоподписанных сертификатов локального стенда |
| `macro-passwords` | `infra/local/*`, `infra/openbao/*` | имя службы и аудитории выпуска паролей в OpenBao |
| `macro-dev` | `infra/openbao/*`, `infra/stacks/*` | имена путей и профилей разработки в OpenBao и в стеке |
| `macro-alert`, `macro-alerts`, `macro_alerts`, `macro-cache`, `macro-channel`, `macro-ci`, `macro-observability`, `macro-postgres`, `macro-run`, `macro-web`, `macro-2731` | `infra/stacks/*` | имена стеков, контейнеров, дашбордов и правил тревог стендов наблюдения |
| `macro-boxes` | `nix/hosts/*` | имена правил сетевого экрана для машин MicroVM |
| `macro_invocation` | `rules/ast-grep/*` | узел грамматики Rust в tree-sitter: вызов макроса языка, к продукту не относится |
| `macro-chromium`, `macro-display`, `macro-openbox` | `nix/macro-box/*` | имена служб и файлов графической среды MicroVM |
| `macro-swagger2openapi` | `nix/swagger2openapi/*` | имя пакета в файле блокировки зависимостей |
| `macro-my` | `packages/sdk-mcp/*` | имя инструмента `macro-my_principal_id` в снимке описания инструментов |
| `macro-new`, `macro-token` | `services/agent_harness_service/*` | имя бота `@macro-new` и переменная нагрузки `macro-token` в описании службы агента |
| `macro-logging` | `services/*` | имя корзины журналов в образце события |
| `macro-permissions` | `services/unfurl_service/*` | заголовок старой заявки в примере разбора ссылок |
| `macro-access`, `macro-api`, `macro-bot`, `macro-channel`, `macro-code`, `macro-connect`, `macro-crm`, `macro-email`, `macro-internal`, `macro-mail`, `macro-new`, `macro-pii`, `macro-refresh`, `macro-runtime`, `macro-sdk`, `macro-user` | `apps/web/*`, `crates/*`, `docs/*`, `infra/*`, `packages/*`, `services/*`, `tooling/*` | имена HTTP-заголовков, cookie, ключей OpenAPI и внутренних меток протокола, которые уже отправляют клиенты и сервисы для обратной совместимости |
| `macro-agent`, `macro-authentication`, `macro-feat`, `macro-minio`, `macro-progress`, `macro-proxy` | `docs/*` | фактические имена контейнеров текущего рабочего стенда и исторических веток в эксплуатационной документации |
| `macro-col`, `macro-logo` | `apps/marketing/*` | внутренние CSS-классы маркетинговой вёрстки |
| `macro-agents`, `macro-cluster`, `macro-compare`, `macro-convert`, `macro-event`, `macro-forgejo`, `macro-gql`, `macro-observability`, `macro-openbao`, `macro-opensearch`, `macro-provisioner` | `.agents/*`, `crates/*`, `docs/*`, `infra/*` | внутренние идентификаторы инфраструктурных стеков Pulumi/Kubernetes/OpenBao/OpenSearch и контейнеров стенда |
| `macro-base`, `macro-browser`, `macro-button`, `macro-checked`, `macro-computer`, `macro-credential`, `macro-dev`, `macro-docx`, `macro-env`, `macro-guest`, `macro-home`, `macro-hosted`, `macro-imap`, `macro-invocation`, `macro-key`, `macro-kms`, `macro-nix`, `macro-person`, `macro-prod`, `macro-refusal`, `macro-relay`, `macro-restore`, `macro-solver`, `macro-stream`, `macro-table`, `macro-transcriber`, `macro-ui`, `macro-warmup` | `.agents/*`, `crates/*`, `docker/*`, `docs/*`, `nix/*`, `packages/*`, `services/*`, `tooling/*` | внутренние имена служб MicroVM/NixOS, локальных тестовых контейнеров IMAP/relay, заголовков и проектных спецификаций |
| `macro.dev` | `crates/*`, `docs/*` | локальный домен разработки в тестовых и стендовых конфигурациях |
| `macro.com` | `.cursor/*`, `apps/docs/changelog/*`, `apps/marketing/seo/*`, `apps/marketing/src/app/utils/metaHost.test.ts`, `checks/*`, `crates/rox_db/rox_db_client/migrations/*`, `docs/*`, `tooling/pii/*`, `tooling/rox_rebrand/*`, `tooling/rox_sync/*`, `tooling/rox_verify/*`, `tooling/scripts/crate_moves/*`, `tooling/xtask/crates/xtask_workflows/src/workflows/vars.rs` | исторические заметки в `docs/`, журнал прошлых выпусков, захваченный снимок SEO-миграции, миграция переименования `@attachments.macro.com` → `@attachments.rox.one`, негативный тест `isProductionMetaHost`, список безопасных доменов PII-сканера и ID публичного ключа `nix-cache.macro.com-1`; во всех сервисах, приложениях, фикстурах, тестах и `.sqlx` бюджет `@macro.com` и `macro.com` равен `0` |
| `MACRO_NEW`, `MacroAppIds`, `MacroAuthorizationExtractor`, `MacroCalendars`, `MacroDB`, `MacroError`, `MacroToolCall`, `MacroUserAuthentication`, `MacroUserId`, `MacroUserIdStr`, `macro-call`, `macro-can`, `macro-computers`, `macro-connector`, `macro-db`, `macro-email`, `macro-internal`, `macro-light`, `macro-lists`, `macro-logo`, `macro-provisioner`, `macro-runtime`, `macro-s`, `macro-sdk`, `macro-sign`, `macro-signature`, `macro-staff`, `macro-user`, `macro-vs`, `macro-watermarks`, `macro-whatsapp`, `macro.ai`, `macro.com`, `macro_agent`, `macro_auth`, `macro_authorization`, `macro_cache`, `macro_cors`, `macro_db`, `macro_email`, `macro_entrypoint`, `macro_id`, `macro_mcp`, `macro_middleware`, `macro_quote`, `macro_redis`, `macro_services`, `macro_tower`, `macro_user` | `postmortems/*` | отчёты upstream о прошлых сбоях: имена в них показывают код и ссылки на дату сбоя, отчёты задним числом не переписываются |
| `macro-desktop`, `macro-rc` | `apps/docs/AI/bring-your-own.mdx`, `crates/ai/roxd/README.md` | действующая команда `/macro-rc`, которую ставит установщик и показывает приложение, и ссылка на раздел той же страницы |
| `macro-internal` | `.agents/skills/run-ci/SKILL.md` | имя репозитория upstream в командах `gh` |
| `macro-connect`, `macro-computers` | `checks/checks/python/feature_flag_readers.py`, `feature-flags.json` | ключи флагов в PostHog; переименование отключит функции |
| `macro-account` | `crates/accounts/account_manager/*`, `crates/platform/auth/rox_authorization/inbound/*`, `docs/agent-guide/channels.md`, `packages/sdk/README.md`, `packages/teammate/ARCHITECTURE.md` | действующее имя заголовка и модуля аккаунта |
| `macro-artifact`, `macro-theme` | `docs/architecture/artifacts.md` | тип данных `application/x-macro-artifact` и ключи темы в хранилище браузера |
| `macro-whatsapp` | `docs/architecture/whatsapp-linked-devices.md` | имя привязанного устройства, которое видят уже подключённые телефоны |
| `macro-enabled` | `packages/sdk/specs/storage.json` | файл Excel с макросами, к продукту не относится |
| `macro-id` | `services/email_service/src/bin/*` | действующий параметр команды `--macro-id` |
| `macro.dev` | `tooling/agent_session_view/*` | ключ `macro.dev/notifications` в сохранённых журналах агентов |
| `macro-catalog` | `tooling/connector_icons/*` | имя клиента в запросе к каталогу значков |
| `macro-test` | `tooling/seed_cli/*` | домен тестовых почтовых ящиков |
