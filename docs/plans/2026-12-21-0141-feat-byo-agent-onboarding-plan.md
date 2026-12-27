---
title: BYO-agent workspace onboarding and context import - Plan
type: feat
date: 2026-12-21
topic: byo-agent-onboarding
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# BYO-agent workspace onboarding and context import - Plan

## Goal Capsule

- **Objective:** Новый или ещё не обжитый аккаунт Rox за один проход наполняется рабочей памятью пользователя, историей его прошлых ИИ-диалогов, стартовой структурой документов/таблиц/задач и подключёнными почтой, календарём и облачными сервисами силами того ИИ-клиента, которым человек уже пользуется каждый день — без необходимости владеть терминалом или программированием.
- **Means:** Карточка быстрого старта в нижнем слоте сайдбара, живое трёхшаговое окно онбординга с авто-детектом MCP-входа и управляемый сервером сеанс онбординга, доступный одинаково через API, TypeScript SDK и обе MCP-поверхности с идемпотентным пакетным импортом, защитными лимитами и откатом в один клик.
- **Product authority:** Требования `R1`–`R18` определяют продуктовое поведение и внешние контракты API, SDK и MCP. Соседние платформенные направления из раздела `How This Work Fits Together` не входят в активный объём этого плана.
- **Open blockers:** Нет (`Resolve Before Planning` пуст).

---

## Product Contract

### Summary

Карточка онбординга в левом нижнем углу главного сайдбара открывает живое трёхшаговое окно: пользователь выбирает свой ИИ-клиент, Rox автоматически фиксирует успешную MCP-авторизацию, после чего пользователь копирует короткий двухстрочный промпт или вызывает встроенный MCP slash-промпт. Сервер создаёт управляемый сеанс онбординга и шаг за шагом ведёт подключённого агента по пакетному переносу памяти, импорту архивных ИИ-сессий, подключению почты, календаря и облачных документов через одноразовые OAuth-действия и сборке стартового рабочего пространства с живым индикатором прогресса и полным откатом импорта в один клик.

### Problem Frame

При первом входе в Rox пользователь видит пустое рабочее пространство и пустую строку чата, тогда как его реальный рабочий контекст — факты о роли и привычках, текущие проекты, переписка с ИИ, почта, встречи, задачи и документы — уже накоплен в привычном ИИ-приложении и внешних сервисах. Пока пространство пустое, пользователь не получает отдачи от сквозного поиска, таблиц, задач и встроенных агентов Rox и вынужден либо настраивать интеграции поодиночке в глубине настроек, либо переносить контекст вручную.

Для пользователей без навыков программирования барьер ещё выше: подключение внешнего ИИ через сырые URL, JSON-конфиги или терминальные команды ломает сценарий на первом же шаге. При этом протокол MCP не позволяет серверу самостоятельно запустить генерацию сразу после OAuth-входа. Облачные веб-чаты (ChatGPT, Claude в браузере) знают накопленную память о человеке, но не имеют доступа к локальному диску и не отдают по MCP архив старых облачных диалогов. Локальные агенты (Cursor, Claude Code, Codex) видят файлы и логи сессий на компьютере, но не могут инициировать браузерный OAuth почты или календаря без участия человека. Текущие поверхности API, SDK и MCP в Rox также не дают замкнуть этот путь: импорт памяти принимает только по одной строке за запрос, импорта архивных ИИ-сессий не существует, а проверка подключённых интеграций скрыта от внешних декларативных MCP-клиентов.

### Key Decisions

- **Обновление существующего слота карточки в сайдбаре вместо второго баннера** `(session-settled: user-approved — chosen over adding a second stacked sidebar banner or a center-canvas banner: keeps one non-competing onboarding prompt in the Home sidebar with existing server-backed dismissal)`. Governs R1, R2.
- **Трёхшаговое живое окно с серверным авто-детектом MCP-входа и коротким промптом** `(session-settled: user-approved — chosen over a static instructions modal without OAuth detection or a CLI-only roxd pairing flow: lets non-programmers verify connection automatically before copying the prompt)`. Governs R3, R4, R5.
- **Управляемый сервером сеанс онбординга вместо длинного рецепта в тексте промпта** `(session-settled: user-approved — chosen over a stateless prompt-only checklist and over a two-agent relay that spends the user's Rox AI quota: keeps the copied prompt trivial, adapts steps to client capabilities on the server, and gives rollback an exact boundary)`. Governs R5, R6, R15, R16.
- **Адаптивный импорт архивных ИИ-сессий через API/SDK/MCP плюс загрузка файла экспорта в окне для веб-чатов** `(session-settled: user-approved — chosen over local-agent-only session import and over skipping historical chats in v1: gives both non-programmers on web chat apps and local-agent users a working path to bring conversation history)`. Governs R9, R10, R11.
- **Пакетный импорт коротких фактов в системную память плюс стартовый обзорный документ для длинного контекста** `(session-settled: user-approved — chosen over writing only to systemic ExplicitMemory or only to a Markdown profile document: makes imported preferences immediately active in Rox AI while avoiding the systemic memory size ceiling for project narratives)`. Governs R7, R8, R14.
- **Двусторонняя выдача OAuth-действий в чат агенту и в открытое окно Rox** `(session-settled: user-approved — chosen over chat-only settings links and over decoupling connectors from the agent run: lets non-programmers connect mail, calendar, and docs in one click inside the open Rox window while the agent observes completion)`. Governs R12, R13.
- **Прямая идемпотентная запись с привязкой к сеансу онбординга и кнопкой полного отката** `(session-settled: user-approved — chosen over a mandatory staging-preview queue before commit and over per-category chat confirmations: delivers immediate workspace population while keeping mistakes reversible in one click)`. Governs R15, R16.
- **Откат онбординга не разрывает авторизованные OAuth-интеграции** `(session-settled: user-approved — chosen over revoking OAuth grants during import rollback: preserves deliberate account connections the user completed in their browser while cleaning up generated workspace items)`. Governs R16.
- **Импортированные прошлые ИИ-диалоги хранятся как архивные сессии только для чтения и поиска** `(session-settled: user-approved — chosen over provisioning live runtime containers for imported transcripts: historical transcripts come from external tools without resumable runtime state, while follow-up work opens a new Rox conversation)`. Governs R10.
- **Защитные лимиты, квоты батчей и идемпотентность на всём новом контуре без ретроспективного глобального rate-limit на старые ручки** `(session-settled: user-approved — chosen over retrofitting all ~942 existing REST endpoints in this scope or shipping bulk import with payload caps only: protects bulk onboarding surfaces now without expanding scope into a platform-wide gateway project)`. Governs R17, R18.

<!-- ce-section: work-relationships -->
### How This Work Fits Together

Этот план покрывает единый сквозной сценарий **первичного онбординга и наполнения пространства Rox через внешний ИИ-клиент пользователя** (UI-точка входа и живое окно статуса, управляемый сеанс онбординга, новые поверхности API/SDK/MCP для пакетного импорта памяти, архивных сессий и статуса OAuth-интеграций, идемпотентный откат и защитные лимиты нового контура). Приведённая ниже раскладка соседних направлений отражает текущее понимание границ платформы и не является зафиксированной дорожной картой; последующие планы могут пересмотреть, объединить или отбросить эти кандидаты.

- **Глобальный rate-limiting и квотирование остальных существующих REST-ручек платформы**
  - `Can proceed independently of` этот план и `Shares` базовый Redis-механизм ограничения частоты запросов с R17.
- **Публичный пользовательский CLI для скриптов, таблиц и пакетного импорта из терминала**
  - `Depends on` новые методы SDK для пакетного импорта памяти, архивных сессий и статуса интеграций из R7, R9 и R12, но `Can proceed independently of` веб-интерфейс онбординга.
- **Непрерывная фоновая синхронизация будущих диалогов из внешних облачных ИИ-чатов после завершения онбординга**
  - `Still to decide` как отдельная продуктовая возможность после оценки востребованности разового/повторяемого импорта архивов из R9–R11.

### Actors

- A1. **Пользователь Rox** — владелец нового или слабо заполненного пространства (включая пользователей без технических навыков), работающий в облачном ИИ-чате или локальном ИИ-агенте.
- A2. **Внешний облачный ИИ-клиент** — MCP-клиент без доступа к локальной файловой системе пользователя (например, веб- или десктоп-чат ChatGPT или Claude), располагающий собственной памятью о пользователе и текущим диалогом.
- A3. **Внешний локальный ИИ-агент** — MCP- или SDK-клиент на компьютере пользователя (например, Cursor, Claude Code, Codex, OpenCode), имеющий доступ к локальным файлам и локальным логам сессий других агентов.
- A4. **Координатор онбординга Rox** — серверный контур Rox (OAuth-брокер MCP, обе MCP-поверхности и API онбординга/импорта), отслеживающий подключение клиента, ведущий сеанс онбординга и транслирующий живой статус в веб-интерфейс.

### Requirements

**Точка входа и живое окно онбординга**

- R1. Левый нижний слот главного сайдбара показывает карточку настройки пространства через ИИ пользователя для аккаунтов, где онбординг ещё не завершён и карточка не скрыта пользователем.
- R2. Закрытие карточки крестиком сохраняется на сервере для аккаунта пользователя на всех устройствах, а завершение сеанса онбординга скрывает карточку автоматически.
- R3. Нажатие на карточку открывает трёхшаговое окно онбординга с альтернативной ссылкой перехода к ручному подключению интеграций без ИИ и подставляет публичный MCP-адрес текущего окружения Rox без жёстко зашитого домена.
- R4. На первом шаге окно предлагает выбор приложения пользователя (Claude, ChatGPT, Cursor, CLI и другой MCP-клиент) с адаптированной под не-программиста инструкцией или ссылкой быстрого подключения и автоматически переводит шаг в выполненное состояние, как только сервер фиксирует OAuth-выдачу токена или первый аутентифицированный MCP-запрос этого пользователя.

```mermaid
flowchart TB
  Card["Home Sidebar Footer Card: Set up Rox with your AI"] --> Modal["Live 3-Step Setup Modal"]
  Modal --> Step1["Step 1: Pick AI App + Wait for Auto-Detected MCP Sign-In"]
  Modal --> Manual["Fallback Link: Set up manually without AI"]
  Step1 -->|"OAuth token or MCP request detected"| Step2["Step 2: Copy 2-Line Prompt or Run /rox-setup"]
  Step2 -->|"Agent starts onboarding run"| Step3["Step 3: Live Progress Checklist + 1-Click OAuth Buttons + Optional Chat Export Dropzone"]
  Step3 --> Done["Completed Summary + 1-Click Undo Import"]
```

**Управляемый сеанс онбординга и MCP-триггеры**

- R5. После прохождения первого шага окно открывает короткий двухстрочный промпт для копирования в один клик, а обе MCP-поверхности Rox одновременно публикуют нативный MCP prompt для запуска того же сценария в клиентах с поддержкой slash-промптов.
- R6. Сервер ведёт единый активный сеанс онбординга пользователя, возвращает внешнему агенту следующий ожидаемый шаг с учётом возможностей клиента (облачный чат или локальный агент) и направляет агента в этот сеанс даже тогда, когда пользователь после подключения MCP написал просьбу о настройке своими словами вместо вставки текста из окна.

**Пакетный импорт памяти и предпочтений**

- R7. API, SDK и обе MCP-поверхности предоставляют операцию записи для пакетного импорта фактов и предпочтений в системную явную память пользователя с автоматическим пропуском дубликатов уже существующих строк.
- R8. Если отдельные строки в пакете памяти отклоняются проверкой приватности чувствительных данных или превышают допустимый формат строки, операция сохраняет все валидные строки пакета и возвращает построчный отчёт о добавленных, пропущенных как дубликат и отклонённых записях без падения всего запроса.

**Импорт архивных ИИ-сессий**

- R9. API, SDK и обе MCP-поверхности предоставляют идемпотентный пакетный импорт завершённых внешних ИИ-сессий с дедупликацией по паре «внешний источник + внешний идентификатор сессии», сохраняя название источника, временные метки и реплики сторон.
- R10. Импортированные внешние сессии отображаются в истории и поиске Rox как архивные диалоги только для чтения с явной меткой исходного ИИ-инструмента, а действие продолжения работы создаёт новый живой диалог Rox со ссылкой на архивный контекст.
- R11. Когда к сеансу онбординга подключён облачный ИИ-клиент без доступа к локальному диску, третьему шагу окна онбординга доступна опциональная загрузка файла экспорта истории чатов (например, архива экспорта ChatGPT или Claude), которая обрабатывается в фоне и привязывает созданные архивные сессии к текущему сеансу онбординга.

**Подключение почты, календаря и внешних сервисов**

- R12. API, SDK и обе MCP-поверхности предоставляют безопасный метод чтения статуса подключённых сервисов пользователя (почта, календарь, облачные документы и трекеры задач) и запроса ссылок начала браузерной OAuth-авторизации без требования внутреннего контекста исполнения кода.
- R13. Когда агент запрашивает подключение недостающих интеграций в рамках сеанса онбординга, ссылки авторизации одновременно возвращаются агенту для показа в чате и отображаются кнопками подключения в один клик внутри открытого окна онбординга Rox, а после завершения OAuth сервер уведомляет сеанс онбординга о доступности новой интеграции.

**Организация пространства, идемпотентность и откат**

- R14. В рамках сеанса онбординга агент создаёт или обновляет стартовый обзорный документ рабочего контекста пользователя (активные проекты, направления и предпочтения, не помещающиеся в формат однострочной системной памяти) и при наличии данных формирует стартовые задачи, таблицы или сохранённые представления.
- R15. Каждая запись, созданная или добавленная через сеанс онбординга (строки памяти, архивные сессии, документы, таблицы, задачи и сохранённые представления), помечается принадлежностью к этому сеансу и атрибуцией клиента, а повторный запуск шага с теми же входными данными не создаёт дубликатов.
- R16. Окно онбординга в реальном времени отображает перечень созданных в сеансе элементов и предоставляет действие «Откатить импорт», которое удаляет все элементы данных, добавленные этим сеансом онбординга, сохраняя нетронутыми авторизованные пользователем OAuth-подключения внешних аккаунтов и любые данные, созданные вне этого сеанса.

**Лимиты и границы полномочий**

- R17. Все новые эндпоинты и MCP-вызовы сеанса онбординга, пакетного импорта памяти, импорта архивных сессий, загрузки файла экспорта и выдачи ссылок OAuth-подключений защищены серверными лимитами частоты запросов на пользователя и верхними пределами размера одного пакета и файла, возвращая структурированный отказ `429` или `400`/`413` до выполнения тяжёлой записи.
- R18. Внешний агент, работающий через MCP или токен сеанса онбординга, не получает доступа к выпуску или удалению API-ключей, смене способов входа, биллингу, управлению account managers, созданию постоянных секретных вебхуков таблиц и удалению аккаунта.

### Key Flows

```mermaid
sequenceDiagram
  participant U as A1: User (Rox Web + AI App)
  participant W as Rox Setup Modal
  participant S as A4: Rox Onboarding Coordinator
  participant A as A2/A3: External AI Agent

  U->>W: Clicks sidebar card, selects AI app
  U->>S: Completes MCP OAuth login from AI app
  S-->>W: Marks Step 1 Connected (client identified)
  U->>A: Pastes 2-line prompt (or invokes /rox-setup)
  A->>S: Starts / resumes onboarding run
  S-->>A: Returns next steps tailored to client kind
  A->>S: Batch-imports memory + starter context & sessions
  S-->>W: Streams live checklist progress & item counts
  A->>S: Requests missing email/calendar/docs connect actions
  S-->>W: Lights up 1-click OAuth connect buttons
  S-->>A: Returns safe browser OAuth links
  U->>S: Authorizes Gmail / Calendar / Docs in 1 click
  A->>S: Organizes starter views, tasks, or tables & completes run
  S-->>W: Shows summary + 1-Click Undo Import action
```

- F1. **Онбординг не-программиста через облачный ИИ-чат (ChatGPT или Claude)**
  - **Trigger:** A1 нажимает на карточку в нижнем слоте сайдбара и выбирает Claude или ChatGPT.
  - **Actors:** A1, A2, A4.
  - **Steps:** A1 копирует адрес MCP по короткой визуальной подсказке и проходит вход через браузерное окно OAuth; A4 фиксирует выдачу токена, автоматически отмечает Шаг 1 выполненным в окне Rox и открывает Шаг 2; A1 копирует двухстрочный промпт и отправляет его в A2; A2 запрашивает у A4 статус активного сеанса онбординга, пакетно переносит известные факты из своей памяти, создаёт стартовый документ контекста и запрашивает подключение почты и календаря; в открытом окне Rox загораются кнопки подключения почты и календаря в один клик (плюс опциональная зона загрузки архива старых чатов); A1 в один клик подключает аккаунты Google/Microsoft, после чего A2 настраивает стартовые задачи/представления и завершает сеанс.
  - **Outcome:** Пространство Rox заполнено памятью, стартовым контекстом и живой синхронизацией почты и календаря без единой команды в терминале.
  - **Covered by:** R1, R3, R4, R5, R6, R7, R8, R11, R12, R13, R14, R15.

- F2. **Онбординг через локального ИИ-агента с доступом к диску (Cursor, Claude Code, Codex)**
  - **Trigger:** A1 выбирает локального агента на Шаге 1 окна онбординга и выполняет подключение по deep-link или готовой команде.
  - **Actors:** A1, A3, A4.
  - **Steps:** После авто-галочки на Шаге 1 A1 отправляет стартовый промпт (или вызывает MCP slash-промпт) в A3; A4 определяет локального клиента и ведёт A3 по пакетному импорту локальных файлов памяти, пакетной загрузке найденных на диске прошлых сессий локальных агентов, переносу выбранных пользователем рабочих заметок/задач/таблиц и выдаче OAuth-кнопок для почты и календаря.
  - **Outcome:** В Rox перенесены память, доступные для поиска архивы прошлых локальных сессий со всех агентов и рабочие материалы пользователя без дублей.
  - **Covered by:** R4, R5, R6, R7, R9, R10, R12, R13, R14, R15.

- F3. **Свободная формулировка пользователя без вставки скопированного промпта**
  - **Trigger:** A1 завершил Шаг 1 (подключил MCP), но вместо копирования промпта из Шага 2 просто написал в своём ИИ-чате: «Помоги настроить мой аккаунт Rox».
  - **Actors:** A1, A2 или A3, A4.
  - **Steps:** При обращении к MCP A4 видит незавершённый сеанс онбординга пользователя и через инструкции/инструмент онбординга передаёт агенту тот же пошаговый план сеанса, а окно в Rox синхронно отображает прогресс выполнения.
  - **Outcome:** Сценарий онбординга проходит успешно даже без точной вставки текста промпта.
  - **Covered by:** R6, R15.

- F4. **Полный откат результатов импорта онбординга**
  - **Trigger:** A1 видит в сводке окна онбординга лишние или неточные элементы, созданные агентом, и нажимает «Откатить импорт».
  - **Actors:** A1, A4.
  - **Steps:** A4 находит все записи памяти, архивные сессии, документы, таблицы, задачи и представления, привязанные к идентификатору этого сеанса онбординга, удаляет их атомарно для пользователя и сбрасывает статус сеанса, не затрагивая подключённые через OAuth почту и календарь.
  - **Outcome:** Пространство возвращается к чистому состоянию по данным импорта, интеграции остаются подключёнными, пользователь может запустить импорт заново.
  - **Covered by:** R15, R16.

### Acceptance Examples

- AE1. **Автоматическое завершение Шага 1 при OAuth-подключении MCP**
  - **Covers R4.**
  - **Given:** Пользователь открыл окно онбординга в Rox на Шаге 1 («Ожидание подключения вашего ИИ»).
  - **When:** Пользователь завершает OAuth-авторизацию MCP-клиента в соседней вкладке или приложении.
  - **Then:** Шаг 1 в открытом окне Rox автоматически переключается в состояние «Подключено» с названием клиента и разблокирует Шаг 2 без перезагрузки страницы и без ручного подтверждения.

- AE2. **Частичное отклонение чувствительных строк при пакетном импорте памяти**
  - **Covers R7, R8.**
  - **Given:** У пользователя в системной памяти уже есть строка `Предпочитает краткие сводки по утрам`.
  - **When:** Внешний агент отправляет пакет из 3 строк: ту же строку-дубликат, новую строку `Ведёт продукт в часовом поясе Europe/Moscow` и строку с номером банковской карты или паролем.
  - **Then:** Сервер сохраняет новую валидную строку, пропускает дубликат, отклоняет чувствительную строку и возвращает успешный ответ со счётчиками `1 добавлена, 1 дубликат пропущен, 1 отклонена фильтром приватности`.

- AE3. **Идемпотентность повторного импорта архивных сессий**
  - **Covers R9, R10, R15.**
  - **Given:** Агент уже импортировал внешнюю сессию `(source: "claude-code", externalId: "sess-42")` в рамках онбординга.
  - **When:** Пользователь повторно отправляет стартовый промпт или агент повторяет запрос после сетевого сбоя с тем же `(source, externalId)`.
  - **Then:** Вторая копия сессии не создаётся, существующая архивная сессия остаётся в единственном экземпляре в режиме только для чтения, а ответ помечает запись как уже импортированную.

- AE4. **Синхронное подключение почты и календаря для не-программиста**
  - **Covers R12, R13.**
  - **Given:** У пользователя не подключены Gmail и Google Calendar, а окно онбординга открыто на Шаге 3.
  - **When:** Внешний агент вызывает инструмент проверки подключений онбординга и запрашивает ссылки подключения почты и календаря.
  - **Then:** Агент получает безопасные браузерные ссылки для вывода в чате, а в открытом окне Rox одновременно появляются кнопки подключения Gmail и Google Calendar в один клик; после завершения OAuth статус в сеансе меняется на подключённый.

- AE5. **Граница отката импорта по отношению к OAuth-интеграциям и ручным данным**
  - **Covers R15, R16.**
  - **Given:** В ходе сеанса онбординга агент добавил 12 строк памяти, 8 архивных сессий, стартовый документ и таблицу задач, пользователь подключил Google Calendar по кнопке в окне и вручную создал отдельную личную заметку вне сеанса.
  - **When:** Пользователь нажимает «Откатить импорт» в окне онбординга.
  - **Then:** Удаляются только 12 строк памяти, 8 архивных сессий, стартовый документ и таблица задач этого сеанса; подключение Google Calendar и созданная вручную заметка остаются на месте.

- AE6. **Срабатывание защитных лимитов и границ прав для MCP-агента**
  - **Covers R17, R18.**
  - **Given:** Внешний агент подключён по MCP от имени пользователя.
  - **When:** Агент превышает частоту вызовов пакетного импорта или пытается создать постоянный пользовательский API-ключ / секретный вебхук таблицы.
  - **Then:** При превышении частоты возвращается `429` без частичной записи, а попытка выпустить ключ или секретный вебхук отклоняется с `403`.

### Success Criteria

- Пользователь без навыков программирования проходит путь от клика по карточке в сайдбаре до заполненной памяти, стартового документа контекста и подключённой почты/календаря в веб-чате Claude или ChatGPT без единого обращения к терминалу или редактирования JSON вручную.
- Повторный запуск того же стартового промпта одним и тем же агентом приводит к нулю дублирующихся строк памяти, архивных сессий и стартовых документов.
- Откат сеанса онбординга удаляет 100% элементов данных, помеченных этим сеансом, и 0 элементов, созданных пользователем вне сеанса.

### Scope Boundaries

- Ретроспективное включение глобального rate-limiting на все остальные ~942 существующие REST-ручки платформы не входит в этот план (покрывается только новый контур онбординга и пакетного импорта per R17).
- Разработка и публикация отдельного пользовательского CLI-бинаря для терминала не входит в этот план.
- Постоянная фоновая синхронизация новых облачных чатов из ChatGPT или Claude после завершения импорта не входит в этот план.
- Превращение импортированных внешних логов сессий в живые исполняемые контейнеры внешних рантаймов не входит в этот план (только архивные диалоги с возможностью начать новый живой диалог Rox по их контексту per R10).

### Dependencies / Assumptions

- **Ограничения клиентской стороны MCP:** внешние MCP-клиенты сами инициируют первый запрос после OAuth, а поддержка нативных MCP `prompts` различается между клиентами, поэтому копируемый двухстрочный промпт из окна Rox остаётся обязательным универсальным путём наряду с нативным MCP slash-промптом (R5).
- **Публичный URL MCP окружения:** фронтенд и сервер получают базовый публичный адрес MCP из конфигурации активного деплоя (например, self-hosted домена или облачного шлюза), а не из зашитой константы (R3).
- **Браузерная природа OAuth внешних провайдеров:** подключение Google, Microsoft, Notion, Slack, Linear и GitHub всегда требует подтверждения самим пользователем в браузере; агент может инициировать выдачу ссылки и отслеживать завершение, но не может пройти согласие за человека (R12, R13).

### Outstanding Questions

#### Resolve Before Planning

Нет открытых блокеров.

#### Deferred to Planning

- Точные числовые пороги для `R17`: максимальное число строк памяти в одном батче, максимальное число сессий/сообщений в одном запросе импорта, предельный размер загружаемого файла экспорта чатов в `R11` и окна Redis rate-limit для новых ручек.
- Время жизни незавершённого сеанса онбординга в `R6` (через какой период неактивности незавершённый сеанс перестаёт перехватывать свободные запросы в MCP и требует повторного открытия из окна) и срок доступности кнопки «Откатить импорт» из `R16` после завершения онбординга.
- Набор поддерживаемых в первой версии форматов файлов экспорта в `R11` (стандартный `conversations.json` / `.zip` из ChatGPT и экспорт из Claude) и схема маппинга их ролей в модель архивной сессии.
- Точный механизм доставки живых обновлений статуса в открытое окно онбординга (`R4`, `R13`, `R16`): переиспользование существующего SSE/WebSocket-канала событий пользователя или лёгкий polling пока модальное окно открыто.

### Sources / Research

- Нижний слот карточки онбординга в сайдбаре и серверное хранение скрытий: `apps/web/src/features/home/home-view.tsx:73-84`, `apps/web/src/features/home/components/HomeSetupPromotion.tsx:33-53`, `apps/web/src/features/sidebar-promotion/sidebar-promotion.tsx:13-54`, `crates/onboarding/src/inbound/axum_router.rs:64-76,177-189`.
- Две текущие MCP-поверхности (обе публикуют только `tools` без `prompts`) и общий OAuth-брокер с привязкой токена к пользователю и имени клиента: `docs/architecture/mcp-surfaces.md`, `services/agent_harness_service/src/public_mcp.rs:71-79,147-152,272-286`, `services/agent_harness_service/src/public_mcp/tool_service.rs:216-247`, `services/mcp_auth_proxy/src/inbound/axum_router.rs:902,910`, `services/mcp_auth_proxy/src/domain/service.rs:334-376`, `services/mcp-chatgpt-worker/src/app.ts:311-314`, `packages/sdk-mcp/src/tools.ts:183-248`.
- Текущее создание только живых управляемых или внешних `workspace`-сессий без импорта исторических транскриптов: `crates/agent_session/src/inbound/axum_router.rs:205-228,1887-1953`, `packages/sdk/src/entities/agent-sessions/namespace.ts:46-63`.
- Текущая однострочная модель `ExplicitMemory` (лимит 32 000 байт, запрет `\n`/`\r`, `409` по `revision`, `422` от Jev-фильтра чувствительных данных и попадание `memory.edit` в `memory_delete` из-за `@destructive`): `crates/memory/src/domain/models.rs:94-129`, `crates/memory/src/inbound/axum_router.rs:76-87,184-208,262-270`, `crates/memory/src/outbound/jev_judge.rs:101-118`, `packages/sdk/src/entities/memory/namespace.ts:13-62`.
- Исключение текущих методов `connectedApps` из декларативного MCP из-за привязки к внутреннему `CodeExecution`: `packages/sdk/src/entities/connected-apps/namespace.ts:43-112`, `packages/sdk/src/entities/connected-apps/connector.ts:79-96`, `crates/ai_tools/src/lib.rs:319-324,347-354`, а также существующие точки чтения провайдеров почты и календаря `packages/sdk/src/entities/email/namespace.ts:246-257`, `packages/sdk/src/entities/calendar/namespace.ts:144-154`.
- Существующий Redis rate-limiter (реализован как fixed-window TTL счётчик в `crates/rate_limit/src/outbound/redis.rs:59-75` и `crates/rate_limit/src/inbound.rs:25,75`, несмотря на упоминание sliding-window в `crates/rate_limit/AGENTS.md:5-6`) и политика защиты аккаунта от scoped-программ `AccountHolderOrInternal` в `crates/platform/auth/rox_authorization/inbound/src/axum/policy.rs:280-296`.

## Technical plan

### Approved refinements

- Detect a successful MCP grant or authenticated MCP call for the current account. A prior connection can satisfy step 1. Poll while the window is open every two seconds; no new realtime transport. Only a pending run active within the last 24 hours supplies MCP onboarding guidance.
- A chat can receive a link to the signed-in Rox setup window, never a provider OAuth authorization URL. The existing user-initiated consent flow remains the only way to connect a provider. Read actual connection status, not link-click state.
- Accept standard ChatGPT and Claude JSON or ZIP exports in a background job. Never execute transcript content. Retain only supported role text, metadata and source attribution. A web client cannot read old chats without the export.
- Freeze a run against new writes before rollback. Keep explicitly authorized connectors, user-created data, and results the user edited after creation. Report preserved items instead of calling the rollback complete for them. A failed rollback remains retryable.
- Keep live ChatGPT and Claude app checks separate from protocol automation. Native prompts are advisory; copy-paste remains the universal route.

### Units and dependencies

| Unit | Owned boundary | Requirements and evidence |
| --- | --- | --- |
| U1 Coordinator | Accounts onboarding and Cognition composition; run, provenance and OAuth evidence migrations | R4/R6/R15/R16/R17: owner isolation, idempotent start, step transition, inactivity expiry and rollback freeze; test time and transaction boundaries. |
| U2 Memory import | AI memory core, repository and inbound router | R7/R8/R15/R17: classify each line separately, honor the existing memory cap, preserve valid changes when another line is rejected, track identity and prevent double writes and unsafe rollback. |
| U3 Archived sessions | Agent-session model, repository, API, history and search | R9/R10/R15/R17: deduplicate `(owner, source, external ID)`, preserve message ordering and timestamps, readonly archive with a new live session on continuation; reject non-owners and never provision a runtime for imports. |
| U4 Chat-export upload | Bounded ingestion, background jobs and parsers | R11/R17; consumes U3: both standard formats have fixtures, ignore malicious archive layout, reject unsupported/oversized input before writes, worker reports real progress and rolls imported rows into U1 provenance. |
| U5 Connections and workspace | Provider status, authenticated setup link, starter context and optional workspace records | R12–R16; uses U1: record requested providers, verify real connected state, idempotently create startup context and optional entities, and use revision/ownership guards on rollback. |
| U6 MCP | Both servers and broker, prompt, run instructions and scope | R4–R6/R12/R17/R18; uses U1 and U8: use verified identity, expose `rox-setup`, guide free-form setup only for active runs, reject privileged account changes and never return raw provider authorization links. |
| U7 Web UI | Existing Home sidebar promotion plus the setup dialog | R1–R5/R11/R13/R16; integrates U1/U4/U5/U6: dismiss/complete persists, correct environment URL, automatic transition with no reload, accessible copy, upload, provider and rollback states. |
| U8 SDK and integration | OpenAPI exports, TS SDK, generated Code Mode and declarative tool catalog; cross-domain rollback composition | R5/R7/R9/R12/R14/R17/R18; validate SDK and both MCP transports against server behavior, compare generated surfaces, keep user-only rollback and upload out of MCP capabilities. |

### Interfaces and gates

- Keep dedicated versionable JSON contracts under Cognition `/onboarding/agent` for current status, start, advance, connections, workspace and rollback. Use the existing memory and agent-session routes for their imports. Every mutation receives an explicit run ID when it acts on an existing run; the server resolves it against the authenticated owner at the write boundary.
- Use IDs from the server for new agent-produced records, stable keys for retry, and a transactional run lock for writes. Per-item ownership/revision evidence is part of rollback correctness, not just audit metadata. Return structured errors for wrong state, limits, and unsafe inputs; cap both compressed and uncompressed archive sizes.
- Verify the exact final revision using focused Rust domain/HTTP tests, SDK type checks and tool generation, archive fixtures, and a live browser against the actual local frontend. Acceptance must include AE1–AE6, retry after lost response, wrong-account reads and writes, expired setup, edited-item preservation, archive readonly behavior, standard export parsing, and safe OAuth links. Note real-client OAuth or deployment as unverified if not exercised.
- `ENABLE_AGENT_ONBOARDING` defaults off. Only enable it in an isolated environment with fresh credentials, or after all MCP replicas use scoped access tokens and broker-only refresh credentials and the identity provider confirms any legacy upstream refresh families (including successors) and access tokens can no longer authenticate. The old broker returned tokens indistinguishable from browser sessions; elapsed access-token TTL alone and deleting the broker's token bindings do not retire refresh grants. This is an operator verification and approval gate, not a migration that revokes users' sessions. Verify an old grant can neither call a human-only action nor obtain a new browser session before enabling.
