// Localized extension namespaces for `pl` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Rozszerzenia',
  persistListFilters: 'Zachowuj filtry list',
  persistListFiltersDescription:
    'Zachowuj filtry list i ostatnio wybraną kartę po ponownym załadowaniu na tym urządzeniu.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Wykres: {{series}}',
    choiceReadOnly: 'Odpowiedz w swojej wiadomości.',
    choiceSend: 'Wyślij',
    choiceSending: 'Wysyłanie…',
    choiceSent: 'Wysłano',
    choiceTooLate: 'Agent nie czeka już na tę odpowiedź.',
    choiceFailed: 'Nie udało się wysłać. Spróbuj ponownie.',
    textVersionShow: 'Pokaż wersję tekstową',
    textVersionHide: 'Ukryj wersję tekstową',
  },
  extActionReview: {
    card_name: 'Przegląd akcji',
    card_summary: 'Ocena ryzyka przez model przed wywołaniem narzędzia.',
    card_description:
      'Zanim agent uruchomi narzędzie, model porównuje wywołanie z Twoim poleceniem i ocenia ryzyko. Ryzykowne wywołanie czeka na Twoje potwierdzenie. Zawsze decyduje polityka hosta: pozytywna rekomendacja nigdy nie odblokowuje zabronionej akcji.',
    help_overview:
      'Każdy przegląd wykonuje jedno dodatkowe zapytanie do modelu. Reguły hosta zawsze mają pierwszeństwo przed recenzentem: zabroniony zapis pozostaje zablokowany nawet wtedy, gdy model zaleca zezwolenie.',
    listing_task: 'Oceniaj ryzykowne wywołania narzędzi przed ich wykonaniem',
    listing_example:
      'Wstrzymuj ryzykowne zapisy do zatwierdzenia przez właściciela, gwarantując, że odmowy polityki hosta nigdy nie zostaną ominięte.',
    listing_cap_advise:
      'Doradcza klasyfikacja ryzyka (niskie, średnie, wysokie) przed uruchomieniem narzędzia',
    listing_cap_hold:
      'Opcjonalne wstrzymanie zamienia ryzykowne wywołania w potwierdzenie właściciela',
    listing_cap_host_wins:
      'Polityka hosta zawsze wygrywa: zgoda modelu nigdy nie omija odmowy hosta',
    listing_first_run: 'Otwórz panel przeglądu akcji',
    kw_review: 'przegląd',
    kw_safety: 'bezpieczeństwo',
    kw_approval: 'zatwierdzanie',
    tool_review_status_title: 'Status przeglądu akcji',
    panel_review: 'Przegląd akcji',
    panel_settings: 'Przegląd akcji',
    perm_sessions_read_reason:
      'Analiza oczekujących wywołań narzędzi i kontekstu sesji w celu oceny ryzyka.',
    perm_model_call_reason:
      'Zapytanie modelu o doradczą ocenę ryzyka przed uruchomieniem narzędzia.',
    setting_mode_label: 'Co zrobić z ryzykownym wywołaniem',
    setting_mode_help:
      'Wybierz, czy rekomendacja odmowy ma tylko wyświetlać uwagę, czy wstrzymywać wywołanie do potwierdzenia.',
    setting_mode_recommend: 'Tylko pokaż rekomendację',
    setting_mode_hold: 'Pokaż rekomendację i zapytaj mnie',
    'setting_reviewed-tools_label': 'Narzędzia do przeglądu',
    'setting_reviewed-tools_help':
      'Ogranicz przeglądy do wywołań zapisu i zewnętrznych albo oceniaj każde wywołanie narzędzia.',
    'setting_reviewed-tools_write': 'Tylko narzędzia zapisu i zewnętrzne',
    'setting_reviewed-tools_all': 'Wszystkie wywołania narzędzi',
    'setting_fail-closed_label': 'Pytaj właściciela, jeśli recenzent zawiedzie',
    'setting_fail-closed_help':
      'Po włączeniu nieprawidłowe odpowiedzi recenzenta lub przekroczenie czasu wstrzymują wywołanie do potwierdzenia właściciela.',
    ui_no_reviews: 'W tej sesji nie oceniono jeszcze żadnych wywołań narzędzi.',
    ui_host_wins_note:
      'Reguły bezpieczeństwa hosta obowiązują zawsze. Zgoda modelu nigdy nie odblokowuje zabronionej akcji.',
    ui_effective_run: 'Dozwolone',
    ui_effective_prompt: 'Wstrzymane do potwierdzenia',
    ui_effective_refuse: 'Zablokowane przez politykę hosta',
    aria_review_card: 'Podsumowanie oceny przeglądu akcji',
    aria_review_panel: 'Panel boczny przeglądu akcji',
    aria_settings_page: 'Ustawienia przeglądu akcji',
    diag_sessions_read_missing: 'Uprawnienie sessions.read zostało cofnięte.',
    diag_model_call_missing:
      'Uprawnienie model.call zostało cofnięte; przegląd akcji nie może oceniać wywołań.',
    error_failed:
      'Przegląd nie zakończył się. Wywołanie czeka na Twoje potwierdzenie.',
    error_denied: 'Przegląd odradził to wywołanie: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Tablica aktywności',
    card_summary:
      'Praca w toku w projektach wraz ze stanem wykonawców, ukończeniem i aktualnością danych.',
    card_description:
      'Obserwuj pracę agentów we wszystkich swoich projektach na jednej tablicy. Każda karta pokazuje status sesji, kondycję środowiska wykonawczego, elementy wymagające uwagi oraz wyniki ukończenia. Gdy źródło danych rozłączy się, karty wyraźnie pokazują czas ostatniego potwierdzenia bez fałszywego sukcesu.',
    help_overview:
      'Nieaktualna karta wyświetla ostatni potwierdzony stan sprzed utraty źródła. Ponowne połączenie uzgadnia każdą sesję bez duplikatów.',
    listing_first_run: 'Otwórz tablicę aktywności',
    panel_board: 'Tablica aktywności',
    panel_session_board: 'Aktywność sesji',
    panel_settings: 'Tablica aktywności',
    action_dismiss_attention: 'Odrzuć powiadomienie wymagające uwagi',
    command_open_board: 'Otwórz tablicę aktywności',
    keyword_board: 'tablica',
    keyword_status: 'status',
    tool_show_title: 'Pokaż migawkę tablicy aktywności',
    perm_sessions_read_reason:
      'Odczyt stanu i wyników ukończenia sesji, które możesz przeglądać.',
    perm_tasks_read_reason:
      'Odczyt powiązanych zadań i grupowania według projektów dla aktywnych sesji.',
    perm_profile_read_reason:
      'Odczyt kondycji środowiska wykonawców dla sesji w Twoim profilu.',
    'setting_stale-after-seconds_label':
      'Oznaczaj dane jako nieaktualne po (sekundy)',
    'setting_stale-after-seconds_help':
      'Liczba sekund bez potwierdzenia ze źródła, po której karty są oznaczane jako nieaktualne (od 15 do 900).',
    'setting_group-by_label': 'Grupuj według',
    'setting_group-by_project': 'Projekt',
    'setting_group-by_executor': 'Wykonawca',
    'setting_group-by_status': 'Status',
    'setting_recent-completed-limit_label': 'Ostatnio ukończone karty',
    'setting_show-offline-executors_label':
      'Pokazuj wykonawców offline na kartach',
    column_working: 'W pracy',
    column_attention: 'Wymaga uwagi',
    column_completed: 'Ukończono',
    column_failed: 'Błąd',
    freshness_live: 'Na żywo',
    freshness_stale: 'Nieaktualne od {{time}}',
    freshness_recovering: 'Aktualizowanie',
    executor_connected: 'Połączono',
    executor_offline: 'Offline',
    executor_reconnecting: 'Ponowne łączenie',
    ui_empty: 'Brak aktywnych ani niedawnych sesji agentów.',
    error_source_lost:
      'Utracono połączenie. Wyświetlany jest ostatni potwierdzony stan.',
    error_permission_denied:
      'Rozszerzenie nie ma uprawnienia do odczytu sesji.',
  },
  extAgentBrowser: {
    card_name: 'Przeglądarka agenta',
    card_summary:
      'Pozwól agentowi sterować izolowaną przeglądarką i pokazywać podgląd na żywo w rozmowie.',
    card_description:
      'Agent otwiera izolowaną przeglądarkę w wybranym przez Ciebie środowisku wykonawczym, wykonuje akcje na stronie, robi zrzuty ekranu i wyświetla kartę podglądu na żywo. W każdej chwili możesz przejąć lub cofnąć kontrolę. Sesje zamykają się po 30 minutach bezczynności.',
    help_overview:
      'Poproś agenta o otwarcie dozwolonej strony. W rozmowie pojawi się karta podglądu na żywo z akcjami „Przejmij kontrolę” i „Cofnij kontrolę”.',
    listing_first_run: 'Cofnij wszystkie aktywne sesje przeglądarki',
    tool_open_title: 'Otwórz izolowaną przeglądarkę',
    tool_run_title: 'Wykonaj akcję w przeglądarce',
    tool_preview_title: 'Przechwyć klatkę podglądu',
    tool_close_title: 'Zamknij sesję przeglądarki',
    action_revoke: 'Cofnij kontrolę',
    action_take_over: 'Przejmij kontrolę',
    command_revoke_all: 'Cofnij kontrolę nad wszystkimi przeglądarkami',
    panel_settings: 'Przeglądarka agenta',
    adapter_browser_host: 'Wykonawca izolowanej przeglądarki',
    perm_sessions_read_reason:
      'Powiązywanie każdej sesji przeglądarki z jej nadrzędną sesją agenta.',
    perm_computer_control_reason:
      'Uruchamianie i sterowanie izolowaną przeglądarką w wybranym środowisku wykonawczym.',
    perm_process_launch_reason:
      'Uruchamianie izolowanego procesu Chromium w wybranym środowisku wykonawczym.',
    perm_network_connect_reason:
      'Otwieranie wyłącznie hostów, na które zezwalasz.',
    perm_files_write_reason:
      'Przechowywanie tymczasowych zrzutów ekranu do czasu zamknięcia sesji przeglądarki.',
    setting_allowed_hosts_label: 'Dozwolone hosty',
    setting_allowed_hosts_help:
      'Rozdzielone przecinkami nazwy hostów, które przeglądarka może odwiedzać (na przykład 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Limit bezczynności (minuty)',
    setting_run_timeout_label: 'Limit czasu akcji (sekundy)',
    setting_preview_enabled_label: 'Pokazuj klatki podglądu na żywo na czacie',
    state_live: 'Na żywo',
    state_ended: 'Zakończono',
    state_revoked: 'Cofnięto',
    state_unavailable: 'Niedostępne',
    ui_frame_sequence: 'Klatka #{{seq}}',
    ui_no_frame: 'Klatka podglądu niedostępna',
    ui_revoked_notice:
      'Kontrola została cofnięta. Żadne kolejne akcje przeglądarki nie zostaną uruchomione.',
    ui_takeover_notice: 'Kontrola nad tą sesją przeglądarki została przejęta.',
    diag_missing_control:
      'Uprawnienie sterowania przeglądarką nie zostało przyznane.',
    diag_missing_hosts: 'Nie skonfigurowano żadnych dozwolonych hostów.',
    error_control_revoked:
      'Kontrola została cofnięta. Otwórz nową sesję, aby kontynuować.',
    error_host_not_allowed: 'Ten host nie znajduje się na liście dozwolonych.',
    error_browser_missing:
      'W tym środowisku wykonawczym nie znaleziono przeglądarki Chromium.',
    error_session_not_owned:
      'Ta sesja przeglądarki należy do innej sesji agenta.',
  },
  extAgentGraph: {
    card_name: 'Graf agentów',
    card_summary: 'Mapa zadań, sesji, wywołań narzędzi i podagentów na żywo.',
    card_description:
      'Pokazuje na żywo powiązania między zadaniami, sesjami, wywołaniami narzędzi i podagentami. Otwórz dowolny węzeł, aby przejść do jego źródła. Sesje i gałęzie, do których nie masz dostępu, nigdy nie są wyświetlane.',
    help_overview:
      'Otwórz Graf agentów obok zadania lub sesji, aby obserwować aktywnych podagentów i uruchomienia narzędzi. Kliknij dowolny węzeł, aby sprawdzić szczegóły i przejść do jego źródła.',
    listing_task:
      'Śledź w czasie rzeczywistym powiązania między zadaniami, sesjami agentów, wywołaniami narzędzi i podagentami.',
    listing_example:
      'Otwórz uruchomienie zadania, aby zobaczyć jego sesję, wywołania narzędzi i delegowane uruchomienia podagentów w jednym drzewie.',
    listing_first_run: 'Otwórz Graf agentów',
    cap_live_graph: 'Graf zadań, sesji, wywołań narzędzi i podagentów na żywo',
    cap_jump_source:
      'Przechodzenie z dowolnego węzła do źródłowej sesji lub zadania',
    cap_visibility_filter:
      'Ścisłe filtrowanie widoczności dla prywatnych sesji i gałęzi',
    keyword_graph: 'graf',
    keyword_subagents: 'podagenci',
    keyword_lineage: 'pochodzenie',
    panel_graph: 'Graf agentów',
    panel_overview: 'Przegląd grafu agentów',
    panel_settings: 'Graf agentów',
    action_open_graph: 'Otwórz w Grafie agentów',
    action_open_source: 'Otwórz źródło',
    command_open_graph: 'Otwórz Graf agentów',
    perm_sessions_read_reason:
      'Odczyt widocznych sesji, wywołań narzędzi i podagentów w celu narysowania grafu.',
    perm_tasks_read_reason: 'Pokazywanie, które zadanie uruchomiło sesję.',
    'setting_window-hours_label': 'Okno przeglądu (godziny)',
    'setting_window-hours_help':
      'Ile godzin ostatnich sesji uwzględnić w przeglądzie (od 1 do 168).',
    'setting_max-sessions_label': 'Sesje w przeglądzie',
    'setting_max-sessions_help':
      'Maksymalna liczba sesji pokazywanych w grafie przeglądu (od 1 do 100).',
    'setting_turns-per-session_label': 'Tury na sesję',
    'setting_turns-per-session_help':
      'Ile ostatnich tur wyświetlać dla jednej sesji (od 1 do 20).',
    'setting_color-by_label': 'Koloruj według',
    'setting_color-by_help':
      'Wybierz, czy węzły mają być kolorowane według typu, czy według bieżącego statusu.',
    'setting_color-by_type': 'Typ węzła',
    'setting_color-by_status': 'Bieżący status',
    kind_task: 'Zadanie',
    kind_session: 'Sesja',
    kind_turn: 'Tura',
    kind_tool: 'Wywołanie narzędzia',
    kind_subagent: 'Podagent',
    kind_more: 'Wcześniejsze kroki',
    status_running: 'Działa',
    status_waiting: 'Oczekuje',
    status_queued: 'W kolejce',
    status_done: 'Zakończono',
    status_failed: 'Błąd',
    status_cancelled: 'Anulowano',
    status_idle: 'Bezczynny',
    ui_empty: 'Brak widocznej aktywności agentów.',
    ui_filter_all: 'Wszystkie węzły',
    ui_filter_active: 'Tylko aktywne',
    ui_zoom_in: 'Powiększ',
    ui_zoom_out: 'Pomniejsz',
    ui_node_count: 'Węzły: {{count}}',
    ui_earlier_steps: 'Wcześniejsze kroki: +{{count}}',
    ui_click_to_show: 'Kliknij, aby rozwinąć',
    state_truncated: 'Graf został skrócony (limit węzłów: {{count}}).',
    help_collapsed:
      'Zakończone tury są domyślnie zwinięte. Rozwiń węzeł, aby zobaczyć jego kroki.',
    error_no_permission: 'Graf wymaga uprawnienia do odczytu sesji agentów.',
    error_no_task_permission: 'Graf wymaga uprawnienia do odczytu zadań.',
    error_load_failed: 'Graf nie mógł otworzyć źródła. Spróbuj ponownie.',
    error_source_unavailable: 'Obiekt źródłowy jest niedostępny.',
    aria_graph_region: 'Panel Grafu agentów',
    aria_graph_canvas: 'Diagram Grafu agentów',
    aria_toggle_active: 'Przełącz filtr aktywnych węzłów',
    aria_toggle_color: 'Zmień tryb kolorowania węzłów',
    aria_zoom_in: 'Powiększ graf',
    aria_zoom_out: 'Pomniejsz graf',
    aria_select_node: 'Sprawdź węzeł {{label}}',
    aria_node_details: 'Szczegóły wybranego węzła',
    aria_open_source: 'Otwórz obiekt źródłowy',
    aria_settings_region: 'Ustawienia Grafu agentów',
  },
  extAgentSessionInspector: {
    card_name: 'Inspektor',
    card_summary:
      'Statystyki i diagnostyka sesji ze ścisłym ukrywaniem sekretów.',
    card_description:
      'Pokazuje wszystko, co Rox zapisał dla sesji agenta: zdarzenia pogrupowane według tur i kroków, lokalizację błędów według zdarzenia oraz statystyki na turę dla tokenów, pamięci podręcznej, opóźnień, czasu modelu i czasu narzędzi. Sekrety są ukrywane w interfejsie i eksporcie. Cudze sesje pozostają niedostępne.',
    help_overview:
      'Otwórz Inspektora obok dowolnej dostępnej sesji agenta. Przełączaj się między Zdarzeniami i Statystykami, filtruj według typu zdarzenia, aby namierzyć błędy, lub eksportuj zredagowaną diagnostykę JSON.',
    listing_task:
      'Diagnozuj błędy i analizuj statystyki tokenów oraz opóźnień na turę dla sesji agenta.',
    listing_example:
      'Przefiltruj 3-turową sesję według „tool”, aby znaleźć nieudane wywołanie i sprawdzić jego pochodzenie w turze i kroku.',
    listing_first_run: 'Otwórz Inspektora',
    cap_events_log:
      'Zdarzenia pogrupowane według tur i kroków z filtrem typu i lokalizatorem błędów',
    cap_statistics:
      'Statystyki na turę: tokeny, trafienia pamięci podręcznej, opóźnienie pierwszego tokenu, czas modelu i narzędzi',
    cap_redacted_export:
      'Wielowarstwowe ukrywanie sekretów w interfejsie i eksporcie diagnostyki JSON',
    keyword_inspector: 'inspektor',
    keyword_diagnostics: 'diagnostyka',
    keyword_statistics: 'statystyki',
    panel_inspector: 'Inspektor',
    panel_settings: 'Inspektor',
    action_open_inspector: 'Otwórz w Inspektorze',
    action_export: 'Eksportuj diagnostykę',
    action_locate_failure: 'Znajdź błąd',
    command_export_diagnostics: 'Eksportuj diagnostykę sesji',
    tool_inspect_session_title: 'Sprawdź diagnostykę sesji',
    perm_sessions_read_reason:
      'Wyświetlanie zredagowanych zdarzeń i statystyk dla sesji, które możesz już otworzyć.',
    'setting_default-view_label': 'Domyślna karta',
    'setting_default-view_help':
      'Wybierz, czy Inspektor ma otwierać się na Zdarzeniach czy Statystykach.',
    'setting_extra-redaction-patterns_label': 'Dodatkowe wzorce redakcji',
    'setting_extra-redaction-patterns_help':
      'Dodatkowe wyrażenia regularne stosowane obok reguł redakcji hosta; nie mogą wyłączyć wbudowanych reguł.',
    view_events: 'Zdarzenia',
    view_statistics: 'Statystyki',
    filter_type: 'Filtruj według typu',
    filter_failures_only: 'Tylko błędy',
    status_ok: 'OK',
    status_running: 'Działa',
    status_failed: 'Błąd',
    status_cancelled: 'Anulowano',
    ui_turn_step: 'Tura {{turn}} · Krok {{step}}',
    ui_ancestry: 'Tura {{turn}} / Krok {{step}}',
    ui_open_session_first:
      'Otwórz sesję agenta, aby sprawdzić jej zdarzenia i statystyki.',
    ui_no_events: 'Brak pasujących zdarzeń zarejestrowanych dla tej sesji.',
    col_turn: 'Tura',
    col_steps: 'Kroki',
    col_tokens: 'Tokeny',
    col_cache: 'Pamięć podręczna',
    col_first_token: 'Pierwszy token',
    col_model_ms: 'Model',
    col_tool_ms: 'Narzędzia',
    col_errors: 'Błędy',
    toast_export_ready:
      'Otwórz Inspektora w sesji, aby pobrać zredagowaną diagnostykę JSON.',
    redacted: '[ukryte]',
    help_redaction:
      'Sekrety, nagłówki, surowe argumenty narzędzi i metadane są ukrywane w widoku oraz w eksportach.',
    error_no_access: 'Nie masz dostępu do tej sesji.',
    error_no_permission:
      'Inspektor wymaga uprawnienia do odczytu sesji agentów.',
    aria_inspector_region: 'Panel Inspektora sesji',
    aria_settings_region: 'Ustawienia Inspektora sesji',
    aria_view_tabs: 'Widoki Inspektora',
    aria_tab_events: 'Pokaż zdarzenia sesji',
    aria_tab_statistics: 'Pokaż statystyki sesji',
    aria_locate_failure: 'Przejdź do pierwszego zdarzenia z błędem',
    aria_export_diagnostics: 'Eksportuj zredagowaną diagnostykę JSON',
    aria_failures_only: 'Pokazuj tylko zdarzenia z błędem',
    aria_select_event:
      'Wybierz zdarzenie {{type}} w turze {{turn}}, kroku {{step}}',
    aria_event_detail: 'Szczegóły i pochodzenie wybranego zdarzenia',
    aria_stats_table: 'Statystyki sesji na turę',
  },
  extAgentTerminals: {
    card_name: 'Terminale agentów',
    card_summary: 'Obserwuj terminale agenta i przejmuj nad nimi kontrolę.',
    card_description:
      'Daje agentowi terminale pozostające otwarte między wywołaniami narzędzi i pojawiające się jako karty obok sesji. Możesz obserwować wyjście, przejąć kontrolę i zatrzymać polecenie. Inne profile nie widzą tego strumienia.',
    help_passwords:
      'Nigdy nie pozwalaj agentowi wpisywać haseł. Wpisuj je samodzielnie.',
    listing_first_run: 'Otwórz terminale agentów',
    panel_terminals: 'Terminale agentów',
    panel_settings: 'Ustawienia Terminali agentów',
    action_take_over: 'Przejmij kontrolę',
    action_stop: 'Zatrzymaj',
    adapter_terminal: 'Adapter wykonawcy PTY terminala agenta',
    tool_open_title: 'Otwórz terminal',
    tool_send_title: 'Wyślij do terminala',
    tool_read_title: 'Odczytaj wyjście terminala',
    tool_signal_title: 'Wyślij sygnał do terminala',
    tool_close_title: 'Zamknij terminal',
    tool_list_title: 'Wyświetl terminale',
    perm_sessions_read_reason:
      'Powiązywanie terminali z aktywną sesją i profilem jej właściciela.',
    perm_process_launch_reason: 'Uruchamianie powłoki na maszynie sesji.',
    'setting_max-agent-terminals_label':
      'Maksymalna liczba otwartych terminali',
    'setting_max-read-bytes_label': 'Maksymalny bufor odczytu (bajty)',
    'setting_idle-silence-ms_label': 'Okno ciszy bezczynności (ms)',
    'setting_timeout-ms_label': 'Limit czasu oczekiwania polecenia (ms)',
    setting_cols_label: 'Kolumny terminala',
    setting_rows_label: 'Wiersze terminala',
    badge_agent_control: 'Kontrola agenta',
    badge_user_control: 'Kontrola użytkownika',
    label_terminal_output: 'Wyjście terminala',
    state_no_terminals: 'Brak aktywnych terminali dla tej sesji.',
    toast_stopped: 'Terminal został zatrzymany.',
    error_taken_over:
      'Kontrolujesz ten terminal. Agent może go tylko odczytywać.',
    error_limit: 'Osiągnięto limit terminali. Najpierw zamknij jeden z nich.',
    error_not_found: 'Nie znaleziono terminala.',
  },
  extAgentTraces: {
    card_name: 'Ślady agentów',
    card_summary:
      'Oś czasu wywołań narzędzi, oczekiwań, błędów i podagentów z oczyszczaniem sekretów.',
    card_description:
      'Zobacz, na co agent poświęca czas w każdej turze: wywołania narzędzi, oczekiwanie na Ciebie, błędy i podagentów. Filtruj odcinki, wskazuj najdłuższe nakładające się wywołanie, porównuj tury i eksportuj zredagowany OTLP JSON lub HTML.',
    help_overview:
      'Otwórz panel Ślad w dowolnej widocznej sesji agenta, aby sprawdzić sumy faz, znaleźć najwolniejsze nakładające się wywołanie i wyeksportować oczyszczone osie czasu.',
    listing_task:
      'Sprawdź, na co tura agenta poświęciła czas w podziale na narzędzia, oczekiwania, błędy i podagentów.',
    listing_example:
      'Znajdź najwolniejsze z trzech nakładających się wywołań narzędzi i wyeksportuj zredagowany zrzut śladu.',
    listing_first_run: 'Otwórz Ślady agentów',
    cap_waterfall:
      'Wykres kaskadowy tury z podziałem na fazy i sumą przedziałów',
    cap_slowest_call:
      'Automatyczne wyróżnienie najdłuższego nakładającego się wywołania',
    cap_redacted_export:
      'Oczyszczanie sekretów w interfejsie oraz eksportach OTLP JSON i HTML',
    keyword_traces: 'ślady',
    keyword_waterfall: 'kaskada',
    keyword_otlp: 'otlp',
    panel_trace: 'Ślad',
    panel_overview: 'Ślady',
    panel_settings: 'Ślady agentów',
    action_trace_session: 'Śledź tę sesję',
    action_export_otlp: 'Eksportuj OTLP JSON',
    action_export_html: 'Eksportuj zrzut HTML',
    command_open_traces: 'Otwórz Ślady agentów',
    tool_agent_traces_title: 'Sprawdź ślady agentów',
    perm_sessions_read_reason:
      'Odczyt zredagowanego widoku dziennika sesji, które możesz otworzyć, aby zbudować oś czasu.',
    perm_network_connect_reason:
      'Opcjonalnie: wysyłanie zredagowanych śladów OTLP do skonfigurowanego hosta kolektora.',
    'setting_redaction-patterns_label': 'Dodatkowe wzorce redakcji',
    'setting_redaction-patterns_help':
      'Wzorce wyrażeń regularnych rozdzielone przecinkami lub nowymi liniami, dodawane do wbudowanych reguł ukrywania sekretów.',
    'setting_export-includes-arguments_label':
      'Dołączaj zredagowane argumenty w eksportach',
    'setting_export-includes-arguments_help':
      'Domyślnie wyłączone. Nawet po włączeniu wszystkie wykryte sekrety są zastępowane przez [redacted].',
    'setting_otlp-endpoint_label': 'Punkt końcowy śladów OTLP/HTTP',
    'setting_otlp-endpoint_help':
      'Opcjonalny adres URL kolektora do automatycznego eksportu tur.',
    'setting_auto-export_label': 'Automatycznie eksportuj zakończone tury',
    'setting_auto-export_help':
      'Domyślnie wyłączone. Wymaga opcjonalnego uprawnienia network.connect.',
    phase_waiting: 'Oczekiwanie na Ciebie',
    phase_startup: 'Uruchamianie',
    phase_compaction: 'Kompaktowanie',
    phase_tools: 'Narzędzia',
    phase_subagents: 'Podagenci',
    phase_writing: 'Pisanie',
    phase_thinking: 'Myślenie',
    phase_model: 'Model',
    filter_all: 'Wszystkie',
    filter_tools: 'Narzędzia',
    filter_subagents: 'Podagenci',
    filter_waits: 'Oczekiwania',
    filter_errors: 'Błędy',
    label_slowest: 'Najwolniejsze wywołanie',
    ui_turn_label: 'Tura #{{index}}',
    ui_compare_none: 'Bez porównania',
    ui_compare_heading: 'Porównanie tur',
    ui_filter_placeholder: 'Filtruj odcinki…',
    ui_open_session_first: 'Otwórz sesję agenta, aby sprawdzić jej ślad.',
    ui_no_turns: 'Brak zarejestrowanych tur dla tej sesji.',
    ui_timing_unavailable:
      'Wykryto odtworzoną historię: czasy poszczególnych odcinków mogą być przybliżone.',
    help_redaction:
      'Widoki interfejsu i eksporty zastępują klucze, tokeny i hasła napisem [redacted].',
    error_no_permission:
      'Ślady agentów wymagają uprawnienia do odczytu sesji agentów.',
    error_no_turn: 'Ta sesja nie ma takiej tury.',
    error_export_blocked:
      'Automatyczny eksport wymaga opcjonalnego uprawnienia network.connect.',
    error_collector_failed: 'Kolektor OTLP odrzucił ślad.',
    aria_traces_region: 'Panel Śladów agentów',
    aria_overview_region: 'Przegląd Śladów agentów',
    aria_settings_region: 'Ustawienia Śladów agentów',
    aria_select_turn: 'Wybierz turę',
    aria_compare_turn: 'Wybierz turę do porównania',
    aria_filter_query: 'Filtruj odcinki według tekstu',
    aria_filter_kind: 'Filtruj odcinki według kategorii',
    aria_export_otlp: 'Eksportuj zredagowany OTLP JSON',
    aria_export_html: 'Eksportuj zredagowany zrzut HTML',
  },
  extCatalogSources: {
    card_name: 'Źródła katalogu',
    card_summary:
      'Importuj podpisane zewnętrzne indeksy rozszerzeń do kolejki szkiców kuratora.',
    card_description:
      'Dodaje podpisane źródła indeksów rozszerzeń innych firm dla kuratorów. Każdy zweryfikowany wpis trafia wyłącznie jako szkic do przeglądu kuratorskiego — nic nie jest publikowane automatycznie ani bezpośrednio instalowalne. Wyłączenie tego rozszerzenia nie zakłóca działania głównego Rox Marketplace.',
    help_overview:
      'Skonfiguruj każdy adres URL źródła wraz z przypiętym kluczem publicznym Ed25519. Nieprawidłowe lub brakujące podpisy są odrzucane przed utworzeniem jakiegokolwiek szkicu.',
    listing_first_run: 'Otwórz kolejkę szkiców kuratora',
    panel_settings: 'Źródła katalogu',
    panel_drafts: 'Szkice kuratora (zewnętrzne)',
    command_import: 'Importuj podpisany indeks do szkiców kuratora',
    tool_read_title: 'Wyświetl źródła katalogu i szkice',
    perm_network_connect_reason:
      'Pobieranie podpisanego pliku indeksu oraz jego odłączonego podpisu Ed25519.',
    perm_profile_read_reason:
      'Odczyt skonfigurowanych zewnętrznych źródeł katalogu i przygotowanych szkiców.',
    perm_profile_write_reason:
      'Zapisywanie definicji zewnętrznych źródeł katalogu i przypiętych kluczy publicznych.',
    perm_catalog_propose_reason:
      'Przesyłaj zweryfikowane zewnętrzne wpisy rozszerzeń jako szkice kuratorskie bez ich publikowania ani instalowania.',
    setting_sources_label: 'Źródła podpisanych indeksów',
    setting_sources_help:
      'Lista adresów URL HTTPS indeksów sparowanych z przypiętymi kluczami publicznymi Ed25519.',
    setting_max_bytes_label: 'Maksymalny rozmiar indeksu (bajty)',
    setting_timeout_label: 'Limit czasu pobierania (ms)',
    ui_draft_badge: 'Szkic (wymaga przeglądu kuratora)',
    ui_no_drafts:
      'Nie przygotowano jeszcze żadnych szkiców zewnętrznych indeksów',
    ui_source_hash: 'Skrót zawartości: {{hash}}',
    ui_import_requested:
      'Import podpisanego indeksu został dodany do szkiców kuratora',
    error_signature_invalid:
      'Podpis indeksu nie pasuje do przypiętego klucza. Nic nie zostało zaimportowane.',
    error_signature_missing:
      'Indeks nie ma odłączonego podpisu. Nic nie zostało zaimportowane.',
    error_not_curator: 'Tylko kurator może zaimportować zewnętrzny indeks.',
    error_fetch_failed: 'Nie udało się pobrać indeksu.',
    error_too_large: 'Indeks przekracza maksymalny dozwolony rozmiar.',
    diag_no_network:
      'Uprawnienie sieciowe nie zostało przyznane; import zewnętrznych indeksów jest wyłączony.',
    diag_invalid_source_url:
      'Co najmniej jeden skonfigurowany adres URL źródła nie jest prawidłowym punktem końcowym HTTPS.',
  },
  extChatStyling: {
    card_name: 'Stylizacja rozmów',
    card_summary:
      'Odwracalna stylizacja wiadomości, pola wpisywania i aktywności oparta na tokenach projektu Rox w jasnym i ciemnym motywie.',
    card_description:
      'Oferuje alternatywną stylizację wiadomości użytkownika, pola wpisywania, wierszy narzędzi i wskaźników pracy opartą wyłącznie na semantycznych tokenach projektu Rox. Działa w jasnym i ciemnym motywie, zachowuje szkic wiadomości i fokus podczas przełączania oraz natychmiast przywraca domyślny wygląd po wyłączeniu.',
    help_overview:
      'Animacje wyłączają się automatycznie, gdy Twój system włącza ograniczenie ruchu. Wyłączenie rozszerzenia przywraca domyślną stylizację bez żadnych pozostawionych atrybutów.',
    listing_first_run: 'Podgląd Stylizacji rozmów',
    panel_style_preview: 'Podgląd Stylizacji rozmów',
    panel_settings: 'Stylizacja rozmów',
    command_toggle_styling: 'Przełącz stylizację rozmów',
    'setting_user-bubbles_label': 'Dymki dla wiadomości użytkownika',
    setting_composer_label: 'Styl pola wpisywania',
    setting_composer_default: 'Standardowy',
    setting_composer_raised: 'Uniesiony',
    'setting_tool-rows_label': 'Wiersze wywołań narzędzi',
    'setting_tool-rows_surface': 'Wypełniona powierzchnia',
    'setting_tool-rows_outline': 'Kontur',
    'setting_tool-rows_plain': 'Zwykły',
    'setting_compact-work-rows_label': 'Kompaktowe wiersze pracy',
    'setting_work-indicator_label': 'Wskaźnik pracy',
    'setting_work-indicator_rox': 'Standardowy',
    'setting_work-indicator_grid': 'Siatka',
    'setting_work-indicator_dots': 'Kropki',
    'setting_label-shimmer_label': 'Połysk na aktywnych etykietach pracy',
    'setting_code-chips_label': 'Konturowe znaczniki kodu w linii',
    ui_preview_user_msg: 'Podgląd szkicu wiadomości',
    ui_preview_tool_row: 'Uruchamianie sprawdzenia w przestrzeni roboczej',
    error_variant_invalid:
      'Odrzucono nieprawidłowy wariant stylizacji; zachowano domyślny wygląd rozmowy.',
    diag_variant_unmounted:
      'Stylizacja rozmów jest włączona, ale obecnie nie jest podłączony żaden kontener czatu.',
  },
  extComputerControl: {
    card_name: 'Sterowanie komputerem',
    card_summary:
      'Pozwól agentowi pracować w jednym wybranym przez Ciebie oknie na macOS lub Windows.',
    card_description:
      'Agent widzi i obsługuje wyłącznie wybrane przez Ciebie okno. Hasła, ekrany logowania, okna uprawnień i wszystkie pozostałe okna pozostają poza jego zasięgiem. Cofnięcie dostępu natychmiast zatrzymuje wprowadzanie.',
    tool_act_title: 'Obsługuj wybrane okno',
    adapter_desktop_title: 'Adapter sterowania oknem pulpitu',
    panel_settings: 'Sterowanie komputerem',
    perm_computer_control_reason:
      'Obserwowanie oraz wysyłanie kliknięć lub wpisywania wyłącznie do jednego wybranego przez Ciebie okna.',
    perm_sessions_read_reason:
      'Powiązywanie dzierżaw okien z aktywną sesją agenta.',
    perm_process_launch_reason:
      'Uruchamianie podpisanego pomocnika pulpitu Rox na macOS lub Windows.',
    setting_system_input_label:
      'Zezwalaj na prośby o użycie systemowej myszy i klawiatury',
    setting_lease_label: 'Dostęp wygasa po (minuty)',
    setting_max_hold_label: 'Maksymalny czas przytrzymania myszy (ms)',
    setting_protected_apps_label:
      'Dodatkowe aplikacje, których agent nigdy nie może dotykać (oddzielone przecinkami)',
    setting_screenshot_edge_label: 'Maksymalny dłuższy bok zrzutu ekranu (px)',
    picker_title: 'Wybierz okno dla agenta',
    picker_empty: 'Obecnie nie można udostępnić żadnego okna.',
    action_grant_window: 'Udostępnij wybrane okno',
    action_revoke: 'Cofnij dostęp',
    action_stop: 'Zatrzymaj sterowanie komputerem',
    status_ready: 'Gotowe do wyboru okna',
    error_protected_surface: 'To okno jest chronione i nie można nim sterować.',
    error_window_not_selected:
      'Agent może pracować wyłącznie w wybranym przez Ciebie oknie.',
    error_secure_field_focused:
      'Wprowadzanie jest wstrzymane, gdy aktywne jest pole hasła.',
    error_lease_revoked: 'Dostęp został cofnięty. Wybierz okno ponownie.',
    error_lease_expired: 'Dostęp wygasł. Wybierz okno ponownie.',
    error_session_locked:
      'Ekran jest zablokowany. Sterowanie komputerem jest wstrzymane.',
    error_helper_unavailable:
      'Pomocnik nie działa. Otwórz ustawienia rozszerzenia.',
    error_os_permission_missing:
      'Przyznaj pomocnikowi Rox uprawnienia Dostępność oraz Nagrywanie ekranu w ustawieniach systemu.',
    error_unsupported_platform:
      'Sterowanie komputerem działa wyłącznie na komputerach z macOS i Windows.',
    help_undo:
      'Już wysłanych akcji nie można cofnąć. Sprawdź okno przed kolejnym krokiem.',
  },
  extConnectionsManager: {
    card_name: 'Połączenia',
    card_summary: 'Zarządzaj konektorami i zewnętrznymi serwerami MCP.',
    card_description:
      'Jedna strona dla Twoich połączonych aplikacji i własnych serwerów MCP. Dodaj serwer, przetestuj go, włącz lub wyłącz oraz usuń. Wyłączony serwer nie udostępnia agentowi żadnych narzędzi.',
    help_overview:
      'Wyłączenie rozszerzenia zachowuje zapisane serwery MCP w Ustawieniach. Usunięcie serwera kasuje jego uprawnienie OAuth.',
    listing_first_run: 'Dodaj serwer MCP',
    page_connections_title: 'Połączenia',
    action_add: 'Dodaj serwer MCP',
    action_test: 'Testuj połączenie',
    action_enable: 'Włącz',
    action_disable: 'Wyłącz',
    action_remove: 'Usuń',
    tool_probe_title: 'Testuj połączenie z serwerem MCP',
    tool_invoke_title: 'Wywołaj zarządzane narzędzie MCP',
    perm_connections_manage_reason:
      'Wyświetlanie, dodawanie, włączanie, wyłączanie, testowanie i usuwanie Twoich serwerów MCP.',
    perm_sessions_read_reason:
      'Odświeżanie stanu połączeń dla otwartych sesji.',
    perm_network_connect_reason:
      'Sprawdzanie zapisanych serwerów spełniających reguły ochrony adresów i listy dozwolonych organizacji.',
    setting_allowed_hosts_label: 'Dozwolone hosty serwerów',
    setting_allowed_hosts_help:
      'Wzorce hostów oddzielone przecinkami (np. mcp.example.com, *.example.com). Puste pole używa wyłącznie ochrony adresów Rox.',
    setting_confirm_before_enable_label: 'Potwierdzaj przed włączeniem serwera',
    form_name_label: 'Nazwa serwera',
    form_url_label: 'Adres URL serwera',
    status_enabled: 'Włączony',
    status_disabled: 'Wyłączony',
    test_ok: 'Połączono. Narzędzia: {{count}}',
    test_failed: 'Nie udało się połączyć: {{reason}}',
    ui_empty: 'Nie dodano jeszcze własnych serwerów MCP.',
    ui_server_added: 'Dodano serwer {{name}}.',
    error_host_not_allowed: 'Twoja organizacja nie zezwala na ten adres.',
    error_name_taken: 'Serwer o tej nazwie już istnieje.',
    error_conflict: 'Lista uległa zmianie. Przejrzyj ją i spróbuj ponownie.',
    error_invalid_draft: 'Sprawdź nazwę serwera, adres URL i nagłówki.',
    confirm_enable:
      'Ten serwer będzie odbierać żądania wysyłane przez Twoich agentów. Włączyć go?',
    diag_missing_permission:
      'Przyznaj uprawnienie connections.manage, aby zarządzać serwerami MCP.',
  },
  extConnectorDingtalk: {
    card_name: 'Dane robocze DingTalk',
    card_summary: 'Odczytuj swój harmonogram DingTalk z poziomu Rox przez dws.',
    card_description:
      'Połącz konto DingTalk używane przez dws na Twoim komputerze. Agent odczytuje harmonogram widoczny dla Twojego konta. Odrzucona autoryzacja zatrzymuje akcję: Rox nie ponawia próby i nie rozpoczyna nowego logowania. Rox nie instaluje dws.',
    tool_run_title: 'Odczytaj harmonogram DingTalk',
    adapter_cli_title: 'Adapter dostawcy dws',
    setting_bin_dir_label: 'Folder z dws',
    setting_allow_changes_label: 'Zezwalaj na zmiany',
    setting_timeout_label: 'Limit czasu polecenia (ms)',
    help_admin:
      'Administrator Twojej organizacji musi zezwolić na dostęp CLI w konsoli deweloperskiej DingTalk.',
    detail_connected_as: 'Zalogowano jako {{name}}, {{corp}}',
    account_title: 'Konto DingTalk',
    status_connected: 'Połączono',
    status_disconnected: 'Niepołączono',
    status_checking: 'Sprawdzanie',
    status_unavailable: 'Niedostępne',
    action_connect: 'Połącz z DingTalk',
    action_sign_out: 'Wyloguj',
    action_retry: 'Ponów',
    action_cancel: 'Anuluj',
    action_open: 'Otwórz stronę autoryzacji',
    sign_out_body:
      'Spowoduje to również wylogowanie CLI w Twoim własnym terminalu na tym komputerze.',
    perm_launch:
      'Uruchamianie narzędzia CLI dostawcy dws na wybranym komputerze.',
    perm_read: 'Odczyt danych widocznych dla Twojego konta.',
    perm_write: 'Wprowadzanie zmian w danych po Twojej zgodzie.',
    perm_connect: 'Logowanie i wylogowywanie konta.',
    help_shared:
      'CLI utrzymuje jedno logowanie na komputer. Rox i Twój terminal współdzielą je.',
    help_disable:
      'Wyłączenie rozszerzenia usuwa jego narzędzie, przewodnik oraz sekcję konta. Twoje dokumenty i sesje w Rox pozostają nietknięte.',
    error_cli_missing:
      'dws nie jest zainstalowane na tym komputerze. Rox go nie instaluje. Zainstaluj je samodzielnie lub wskaż folder w ustawieniach.',
    error_cli_not_executable:
      'Znaleziono dws, ale nie można go uruchomić. Sprawdź uprawnienia pliku.',
    error_platform:
      'DingTalk nie jest obsługiwane na tej platformie komputerowej.',
    error_no_runtime: 'Najpierw wybierz komputer dla tego rozszerzenia.',
    error_signed_out:
      'DingTalk nie jest połączone. Połącz je na stronie rozszerzenia.',
    error_unverified:
      'Nie udało się potwierdzić logowania do DingTalk. Spróbuj ponownie.',
    error_auth_denied:
      'Autoryzacja została odrzucona. Nic nie zapisano i nie rozpoczęto nowego logowania.',
    error_change_not_allowed:
      'Ta akcja modyfikuje dane. Zmiany nie są dozwolone dla tego rozszerzenia.',
    error_command_failed: 'Polecenie zakończyło się błędem.',
    error_timeout: 'Polecenie nie zakończyło się na czas.',
    error_output_too_large: 'Polecenie zwróciło więcej niż 1 MiB danych.',
    error_revoked: 'Dostęp został cofnięty. Polecenie nie zostało uruchomione.',
  },
  extConnectorFeishu: {
    card_name: 'Dokumenty Feishu / Lark',
    card_summary:
      'Odczytuj i edytuj dokumenty Feishu z poziomu Rox przez lark-cli.',
    card_description:
      'Połącz konto Feishu lub Lark, z którego lark-cli już korzysta na Twoim komputerze. Agent otwiera dokumenty, do których masz dostęp, a po zezwoleniu na zmiany także je edytuje. Rox nie instaluje lark-cli.',
    tool_run_title: 'Wykonaj akcję na dokumencie Feishu',
    adapter_cli_title: 'Adapter dostawcy lark-cli',
    setting_bin_dir_label: 'Folder z lark-cli',
    setting_allow_changes_label: 'Zezwalaj na zmiany',
    setting_timeout_label: 'Limit czasu polecenia (ms)',
    settings_link_app: 'Powiąż aplikację',
    error_no_app:
      'W lark-cli nie powiązano żadnej aplikacji Feishu. Najpierw powiąż aplikację.',
    confirm_replace_app:
      'Powiązanie innej aplikacji zastąpi bieżącą konfigurację lark-cli oraz jej logowania.',
    account_title: 'Konto Feishu',
    status_connected: 'Połączono',
    status_disconnected: 'Niepołączono',
    status_checking: 'Sprawdzanie',
    status_unavailable: 'Niedostępne',
    action_connect: 'Połącz z Feishu',
    action_sign_out: 'Wyloguj',
    action_retry: 'Ponów',
    action_cancel: 'Anuluj',
    action_open: 'Otwórz stronę autoryzacji',
    sign_out_body:
      'Spowoduje to również wylogowanie CLI w Twoim własnym terminalu na tym komputerze.',
    perm_launch:
      'Uruchamianie narzędzia CLI dostawcy lark-cli na wybranym komputerze.',
    perm_read: 'Odczyt danych widocznych dla Twojego konta.',
    perm_write: 'Wprowadzanie zmian w danych po Twojej zgodzie.',
    perm_connect: 'Logowanie i wylogowywanie konta.',
    help_shared:
      'CLI utrzymuje jedno logowanie na komputer. Rox i Twój terminal współdzielą je.',
    help_disable:
      'Wyłączenie rozszerzenia usuwa jego narzędzie, przewodnik oraz sekcję konta. Twoje dokumenty i sesje w Rox pozostają nietknięte.',
    error_cli_missing:
      'lark-cli nie jest zainstalowane na tym komputerze. Rox go nie instaluje. Zainstaluj je samodzielnie lub wskaż folder w ustawieniach.',
    error_cli_not_executable:
      'Znaleziono lark-cli, ale nie można go uruchomić. Sprawdź uprawnienia pliku.',
    error_platform:
      'Feishu nie jest obsługiwane na tej platformie komputerowej.',
    error_no_runtime: 'Najpierw wybierz komputer dla tego rozszerzenia.',
    error_signed_out:
      'Feishu nie jest połączone. Połącz je na stronie rozszerzenia.',
    error_unverified:
      'Nie udało się potwierdzić logowania do Feishu. Spróbuj ponownie.',
    error_auth_denied:
      'Autoryzacja została odrzucona. Nic nie zapisano i nie rozpoczęto nowego logowania.',
    error_change_not_allowed:
      'Ta akcja modyfikuje dane. Zmiany nie są dozwolone dla tego rozszerzenia.',
    error_command_failed: 'Polecenie zakończyło się błędem.',
    error_timeout: 'Polecenie nie zakończyło się na czas.',
    error_output_too_large: 'Polecenie zwróciło więcej niż 1 MiB danych.',
    error_revoked: 'Dostęp został cofnięty. Polecenie nie zostało uruchomione.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary:
      'Przeglądaj swój harmonogram Tencent Meeting w Rox przez tmeet.',
    card_description:
      'Połącz konto Tencent Meeting używane przez tmeet na Twoim komputerze. Agent wyświetla spotkania danego dnia w Twojej strefie czasowej. Zmiana spotkania wymaga osobnej zgody. Rox nie instaluje tmeet.',
    tool_run_title: 'Wyświetl lub zaktualizuj harmonogram Tencent Meeting',
    adapter_cli_title: 'Adapter dostawcy tmeet',
    setting_bin_dir_label: 'Folder z tmeet',
    setting_allow_changes_label: 'Zezwalaj na zmiany',
    setting_timeout_label: 'Limit czasu polecenia (ms)',
    setting_time_zone_label: 'Strefa czasowa dla list spotkań',
    detail_connected_as: 'Zalogowano jako {{name}}',
    help_tz: 'Godziny są wyświetlane w strefie czasowej Twojego profilu Rox.',
    account_title: 'Konto Tencent Meeting',
    status_connected: 'Połączono',
    status_disconnected: 'Niepołączono',
    status_checking: 'Sprawdzanie',
    status_unavailable: 'Niedostępne',
    action_connect: 'Połącz z Tencent Meeting',
    action_sign_out: 'Wyloguj',
    action_retry: 'Ponów',
    action_cancel: 'Anuluj',
    action_open: 'Otwórz stronę autoryzacji',
    sign_out_body:
      'Spowoduje to również wylogowanie CLI w Twoim własnym terminalu na tym komputerze.',
    perm_launch:
      'Uruchamianie narzędzia CLI dostawcy tmeet na wybranym komputerze.',
    perm_read: 'Odczyt danych widocznych dla Twojego konta.',
    perm_write: 'Wprowadzanie zmian w danych po Twojej zgodzie.',
    perm_connect: 'Logowanie i wylogowywanie konta.',
    help_shared:
      'CLI utrzymuje jedno logowanie na komputer. Rox i Twój terminal współdzielą je.',
    help_disable:
      'Wyłączenie rozszerzenia usuwa jego narzędzie, przewodnik oraz sekcję konta. Twoje dokumenty i sesje w Rox pozostają nietknięte.',
    error_cli_missing:
      'tmeet nie jest zainstalowane na tym komputerze. Rox go nie instaluje. Zainstaluj je samodzielnie lub wskaż folder w ustawieniach.',
    error_cli_not_executable:
      'Znaleziono tmeet, ale nie można go uruchomić. Sprawdź uprawnienia pliku.',
    error_platform:
      'Tencent Meeting nie jest obsługiwane na tej platformie komputerowej.',
    error_no_runtime: 'Najpierw wybierz komputer dla tego rozszerzenia.',
    error_signed_out:
      'Tencent Meeting nie jest połączone. Połącz je na stronie rozszerzenia.',
    error_unverified:
      'Nie udało się potwierdzić logowania do Tencent Meeting. Spróbuj ponownie.',
    error_auth_denied:
      'Autoryzacja została odrzucona. Nic nie zapisano i nie rozpoczęto nowego logowania.',
    error_change_not_allowed:
      'Ta akcja modyfikuje dane. Zmiany nie są dozwolone dla tego rozszerzenia.',
    error_command_failed: 'Polecenie zakończyło się błędem.',
    error_timeout: 'Polecenie nie zakończyło się na czas.',
    error_output_too_large: 'Polecenie zwróciło więcej niż 1 MiB danych.',
    error_revoked: 'Dostęp został cofnięty. Polecenie nie zostało uruchomione.',
  },
  extConnectorWecom: {
    card_name: 'Katalog WeCom',
    card_summary:
      'Wyszukuj współpracowników w katalogu WeCom z poziomu Rox przez wecom-cli.',
    card_description:
      'Połącz bota WeCom używanego przez wecom-cli na Twoim komputerze. Agent przeszukuje katalog po nazwisku i pokazuje dział oraz stanowisko danej osoby. Rox nie instaluje wecom-cli.',
    tool_run_title: 'Przeszukaj katalog WeCom',
    adapter_cli_title: 'Adapter dostawcy wecom-cli',
    setting_bin_dir_label: 'Folder z wecom-cli',
    setting_allow_changes_label: 'Zezwalaj na zmiany',
    setting_timeout_label: 'Limit czasu polecenia (ms)',
    help_no_revoke:
      'wecom-cli nie potrafi cofnąć swojej autoryzacji. Rozłączenie natychmiast blokuje wszystkie polecenia w Rox. Sesja logowania CLI na komputerze pozostaje aktywna, dopóki samodzielnie jej nie usuniesz.',
    action_disconnect: 'Rozłącz',
    action_change_bot: 'Zmień bota',
    account_title: 'Konto WeCom',
    status_connected: 'Połączono',
    status_disconnected: 'Niepołączono',
    status_checking: 'Sprawdzanie',
    status_unavailable: 'Niedostępne',
    action_connect: 'Połącz z WeCom',
    action_sign_out: 'Wyloguj',
    action_retry: 'Ponów',
    action_cancel: 'Anuluj',
    action_open: 'Otwórz stronę autoryzacji',
    sign_out_body:
      'Spowoduje to również wylogowanie CLI w Twoim własnym terminalu na tym komputerze.',
    perm_launch:
      'Uruchamianie narzędzia CLI dostawcy wecom-cli na wybranym komputerze.',
    perm_read: 'Odczyt danych widocznych dla Twojego konta.',
    perm_write: 'Wprowadzanie zmian w danych po Twojej zgodzie.',
    perm_connect: 'Łączenie i rozłączanie konta WeCom.',
    help_shared:
      'CLI utrzymuje jedno logowanie na komputer. Rox i Twój terminal współdzielą je.',
    help_disable:
      'Wyłączenie rozszerzenia usuwa jego narzędzie, przewodnik oraz sekcję konta. Twoje dokumenty i sesje w Rox pozostają nietknięte.',
    error_cli_missing:
      'wecom-cli nie jest zainstalowane na tym komputerze. Rox go nie instaluje. Zainstaluj je samodzielnie lub wskaż folder w ustawieniach.',
    error_cli_not_executable:
      'Znaleziono wecom-cli, ale nie można go uruchomić. Sprawdź uprawnienia pliku.',
    error_platform:
      'WeCom nie jest obsługiwane na tej platformie komputerowej.',
    error_no_runtime: 'Najpierw wybierz komputer dla tego rozszerzenia.',
    error_signed_out:
      'WeCom nie jest połączone. Połącz je na stronie rozszerzenia.',
    error_unverified:
      'Nie udało się potwierdzić logowania do WeCom. Spróbuj ponownie.',
    error_auth_denied:
      'Autoryzacja została odrzucona. Nic nie zapisano i nie rozpoczęto nowego logowania.',
    error_change_not_allowed:
      'Ta akcja modyfikuje dane. Zmiany nie są dozwolone dla tego rozszerzenia.',
    error_command_failed: 'Polecenie zakończyło się błędem.',
    error_timeout: 'Polecenie nie zakończyło się na czas.',
    error_output_too_large: 'Polecenie zwróciło więcej niż 1 MiB danych.',
    error_revoked: 'Dostęp został cofnięty. Polecenie nie zostało uruchomione.',
  },
  extControlPackage: {
    card_name: 'Pakiet kontrolny akceptacji',
    card_summary:
      'Pakiet wyłącznie testowy z poleceniem, panelem bocznym i obsługą zdarzeń do weryfikacji rozszerzalności hosta.',
    card_description:
      'Łączy się przez standardowe Rox Extension SDK bez żadnych wyjątków po stronie hosta. Wyłączony z 50 kuratorskich adaptacji katalogu.',
    listing_task:
      'Zweryfikuj rejestrację poleceń, paneli i zdarzeń, sprawdzanie uprawnień oraz czyste wyłączanie.',
    listing_example:
      'Uruchom kontrolne polecenie ping, sprawdź panel boczny, dostarcz zdarzenie dwukrotnie i wyłącz pakiet.',
    listing_first_run: 'Uruchom kontrolny ping',
    cap_command: 'Rejestruje jedną akcję palety poleceń',
    cap_panel: 'Renderuje jeden panel boczny na dokumentach i zadaniach',
    cap_event:
      'Obsługuje object.opened oraz notification.received w sposób idempotentny',
    command_ping: 'Kontrola: uruchom sprawdzenie ping',
    command_ping_keyword: 'kontrola ping akceptacja',
    panel_title: 'Status pakietu kontrolnego',
    panel_no_target: 'Brak aktywnego obiektu',
    panel_target_label: 'Cel',
    panel_ping_count_label: 'Ukończone pingi',
    panel_last_marker_label: 'Ostatni znacznik',
    panel_event_count_label: 'Unikalne zdarzenia',
    panel_none: 'Brak',
    perm_tasks_read_reason:
      'Odczytuje ograniczoną listę zadań podczas kontrolnego polecenia ping, aby potwierdzić egzekwowanie uprawnień hosta.',
    setting_marker_prefix_label: 'Prefiks znacznika',
    setting_marker_prefix_help:
      'Prefiks zapisywany w znaczniku ping w pamięci rozszerzenia.',
    toast_ping_done: 'Kontrolny ping {{marker}} (zadania: {{count}})',
    diag_not_active: 'Pakiet kontrolny nie jest aktywny.',
    diag_permission_missing:
      'Wymagana funkcja tasks.read nie została przyznana.',
  },
  extConversationGroups: {
    card_name: 'Grupy rozmów',
    card_summary:
      'Sortuj i grupuj rozmowy w zwijanych sekcjach z dozwolonymi akcjami zbiorczymi.',
    card_description:
      'Porządkuje rozmowy dzięki ręcznej kolejności, trybom sortowania i zwijanym sekcjom. Wykonuje akcje zbiorcze na wybranych rozmowach, sprawdzając uprawnienia dla każdego elementu i zgłaszając wyniki częściowe. Kolejność jest zapamiętywana między uruchomieniami dla każdego profilu.',
    help_overview:
      'Przełącz kolejność sortowania na „Ręczne”, aby przeciągać rozmowy we własnej kolejności, albo zaznacz wiele rozmów, aby wykonać akcje zbiorcze.',
    listing_first_run: 'Otwórz Grupy rozmów',
    panel_groups: 'Grupy rozmów',
    panel_settings: 'Grupy rozmów',
    action_bulk: 'Zbiorcza akcja na rozmowach',
    command_collapse_all: 'Zwiń wszystkie sekcje rozmów',
    perm_sessions_read_reason:
      'Wyświetlanie rozmów, które możesz otworzyć, aby je sortować i grupować.',
    perm_sessions_write_reason:
      'Archiwizowanie, przywracanie lub oznaczanie wybranych rozmów tam, gdzie masz uprawnienia.',
    perm_profile_read_reason:
      'Przypisanie zapisanej kolejności, własnych grup i zwiniętych sekcji do aktywnego profilu.',
    'setting_sort-mode_label': 'Kolejność sortowania',
    'setting_sort-mode_manual': 'Ręczne',
    'setting_sort-mode_recent': 'Najnowsze',
    'setting_sort-mode_waiting': 'Najdłużej oczekujące',
    'setting_sort-mode_created': 'Data utworzenia',
    'setting_group-by_label': 'Grupuj według',
    'setting_group-by_none': 'Brak',
    'setting_group-by_status': 'Status',
    'setting_group-by_type': 'Typ',
    'setting_group-by_custom': 'Własne grupy',
    'setting_confirm-bulk_label': 'Pytaj przed wykonaniem akcji zbiorczych',
    ui_result_partial:
      'Wykonano: {{done}}, odmówiono: {{refused}}, bez zmian: {{unchanged}}',
    ui_ungrouped: 'Bez grupy',
    ui_empty: 'Brak rozmów w tej sekcji',
    error_no_permission: 'Nie możesz modyfikować tej rozmowy.',
    error_order_not_saved: 'Nie udało się zapisać kolejności rozmów.',
    diag_missing_sessions_read:
      'Grupy rozmów wymagają uprawnienia sessions.read do wyświetlania rozmów.',
    diag_missing_sessions_write:
      'Akcje zbiorcze są niedostępne, ponieważ uprawnienie sessions.write zostało cofnięte.',
  },
  extConversationTitles: {
    card_name: 'Tytuły podążające za rozmową',
    card_summary:
      'Odświeżaj automatyczne tytuły przy zmianie tematu, zachowując tytuły wpisane ręcznie.',
    card_description:
      'Gdy zmienia się temat rozmowy, jej automatyczny tytuł jest aktualizowany na podstawie Twoich promptów przy użyciu model.call i sessions.rename. Trafny tytuł jest zachowywany słowo w słowo, a ręcznie edytowany tytuł nigdy nie jest nadpisywany.',
    help_overview:
      'Wyłączenie rozszerzenia zachowuje wszystkie bieżące tytuły i pozostawia aktywne wbudowane nazywanie z pierwszej wiadomości. Użyj „Zachowaj ten tytuł”, aby zablokować dowolny tytuł przed automatycznymi zmianami.',
    listing_first_run: 'Odśwież tytuł rozmowy teraz',
    command_refresh_title: 'Odśwież tytuł teraz',
    keyword_title: 'tytuł',
    keyword_rename: 'zmień nazwę',
    action_pin_title: 'Zachowaj ten tytuł',
    panel_settings: 'Tytuły podążające za rozmową',
    perm_sessions_read_reason:
      'Odczyt Twoich wiadomości promptów w celu ustalenia, czy tytuł powinien się zmienić.',
    perm_sessions_write_reason:
      'Zmiana nazw rozmów, których tytuł został wygenerowany automatycznie.',
    perm_model_call_reason:
      'Zapytanie szybkiego modelu o zwięzły tytuł przy zmianie tematu.',
    'setting_target-words_label': 'Docelowa długość tytułu (słowa)',
    'setting_target-words_help':
      'Docelowa liczba słów dla tytułów innych niż CJK, od 1 do 20.',
    'setting_target-cjk-characters_label':
      'Docelowa długość tytułu (znaki CJK)',
    'setting_target-cjk-characters_help':
      'Docelowa liczba znaków dla tytułów CJK, od 2 do 40.',
    'setting_max-input-bytes_label':
      'Maksymalny rozmiar wejścia promptów (bajty)',
    'setting_max-input-bytes_help':
      'Rozmowy przekraczające ten limit bajtów JSON są pomijane bez przycinania.',
    'setting_max-output-tokens_label': 'Maksymalna liczba tokenów wyjściowych',
    'setting_max-output-tokens_help':
      'Limit tokenów odpowiedzi modelu tytułów, od 8 do 128.',
    'setting_timeout-ms_label': 'Limit czasu modelu (ms)',
    'setting_timeout-ms_help':
      'Maksymalny czas oczekiwania na jedno wywołanie generowania tytułu, od 1000 do 60000 ms.',
    setting_scope_label: 'Gdzie tytuły są odświeżane',
    setting_scope_help:
      'Wybierz wyłącznie klasyczne czaty albo klasyczne czaty i sesje agentów.',
    setting_scope_classic: 'Tylko klasyczne czaty AI',
    setting_scope_all: 'Klasyczne czaty AI i sesje agentów',
    'setting_min-prompts-before-retitle_label':
      'Minimalna liczba promptów przed automatycznym odświeżeniem',
    'setting_min-prompts-before-retitle_help':
      'Liczba promptów użytkownika wymagana przed uruchomieniem automatycznego sprawdzania zmiany tematu.',
    ui_pinned_badge: 'Tytuł przypięty (ręczny)',
    ui_generated_badge: 'Tytuł automatyczny',
    ui_title_updated: 'Zaktualizowano tytuł na „{{title}}”',
    ui_title_unchanged: 'Bieżący tytuł nadal pasuje do tematu.',
    ui_title_pinned_toast:
      'Tytuł został zablokowany przed automatycznymi zmianami.',
    ui_diag_ok: 'Tytuły podążające za rozmową działają prawidłowo.',
    error_title_pinned:
      'Ten tytuł został edytowany ręcznie i nigdy nie jest automatycznie nadpisywany.',
    error_input_too_large:
      'Prompty przekraczają limit bajtów. Tytuł pozostał bez zmian.',
    error_not_admitted:
      'Automatyczne tytuły są wstrzymane: osiągnięto limit użycia AI.',
    error_empty_title: 'Model zwrócił pusty lub nieprawidłowy tytuł.',
    error_permission_denied:
      'Brak wymaganych uprawnień (sessions.read, sessions.write, model.call).',
    error_invalid_settings:
      'Ustawienia generowania tytułów wykraczają poza dozwolony zakres.',
  },
  extDeepseekChatImport: {
    card_name: 'Import czatów DeepSeek',
    card_summary:
      'Prześlij eksport ZIP z DeepSeek do wybranej przestrzeni roboczej.',
    card_description:
      'Importuj czaty wyeksportowane ze strony DeepSeek. Każda rozmowa staje się czatem w Rox z oryginalnym tytułem, pytaniami, rozumowaniem, linkami i odpowiedziami. Ponowny import tego samego archiwum nie tworzy duplikatów.',
    help_overview: 'Wyłączenie rozszerzenia zachowuje zaimportowane czaty.',
    listing_first_run: 'Importuj czaty DeepSeek',
    command_open_import: 'Importuj czaty DeepSeek',
    panel_import_title: 'Importuj czaty DeepSeek',
    page_settings_title: 'Import czatów DeepSeek',
    tool_import_status_title: 'Status importu DeepSeek',
    perm_files_read_reason:
      'Odczyt wybranego przez Ciebie archiwum eksportu ZIP.',
    perm_documents_write_reason:
      'Tworzenie jednego czatu dla każdej zaimportowanej rozmowy w wybranej przestrzeni roboczej.',
    setting_max_sessions_label: 'Maksymalna liczba rozmów na import',
    setting_max_upload_bytes_label: 'Maksymalny rozmiar archiwum (bajty)',
    setting_max_entry_bytes_label: 'Maksymalny rozmiar wpisu (bajty)',
    setting_max_zip_entries_label: 'Maksymalna liczba wpisów ZIP',
    setting_max_title_chars_label: 'Maksymalna długość tytułu czatu',
    dialog_file: 'Plik eksportu',
    dialog_target: 'Przestrzeń robocza',
    dialog_import: 'Importuj',
    dialog_progress: 'Importowanie {{done}}/{{total}}',
    dialog_result:
      'Zaimportowano: {{imported}}. Już zaimportowane: {{existing}}. Pominięto: {{skipped}}.',
    error_too_large: 'Archiwum przekracza limit rozmiaru.',
    error_unsafe_path:
      'Archiwum zawiera ścieżkę pliku wychodzącą poza archiwum. Nic nie zostało zaimportowane.',
    error_unreadable_archive: 'Plik nie jest czytelnym archiwum ZIP.',
    error_missing_manifest: 'W archiwum brakuje pliku manifest.json.',
    error_missing_index: 'W archiwum brakuje pliku chat_session_index.json.',
    error_unsupported_version: 'Ta wersja eksportu nie jest obsługiwana.',
    error_no_conversations: 'Eksport nie zawiera żadnych rozmów.',
    error_target_not_found: 'Wybrana przestrzeń robocza już nie istnieje.',
    error_busy: 'Trwa już inny import.',
    error_cancelled: 'Import został anulowany.',
  },
  extExternalTaskboard: {
    card_name: 'Zewnętrzna tablica zadań',
    card_summary:
      'Zgłoszenia z GitHub, GitLab, Gitea, Linear i Jira w projekcie jako lista i tablica kanban.',
    card_description:
      'Powiąż jeden zewnętrzny tracker z projektem i przeglądaj jego zgłoszenia jako listę lub tablicę kanban ze stronicowaniem, pamięcią podręczną i stanem synchronizacji. Zmiana połączonego konta natychmiast usuwa wszystkie stare dane z pamięci podręcznej. Tylko do odczytu w v0.1.',
    help_overview:
      'Ta wersja odczytuje zewnętrzne zgłoszenia bez ich modyfikowania. Zmiana konta czyści zapisane w pamięci podręcznej dane poprzedniego konta.',
    listing_first_run: 'Otwórz zewnętrzną tablicę zadań',
    panel_board: 'Zewnętrzne zadania',
    panel_settings: 'Zewnętrzna tablica zadań',
    action_link_source: 'Powiąż zewnętrzny tracker',
    command_refresh: 'Odśwież zewnętrzną tablicę zadań',
    keyword_taskboard: 'tablica zadań',
    keyword_kanban: 'kanban',
    tool_list_title: 'Wyświetl zapisane zgłoszenia z zewnętrznego trackera',
    adapter_source_title: 'Adapter HTTP zewnętrznego trackera',
    perm_tasks_read_reason:
      'Odczyt metadanych zadań projektu w celu powiązania zewnętrznego trackera.',
    perm_sessions_read_reason:
      'Udostępnianie zapisanych zewnętrznych zadań sesjom agentów w projekcie.',
    perm_connections_use_reason:
      'Odczyt zewnętrznych zgłoszeń przez wybrane przez Ciebie połączenie z trackerem.',
    perm_network_connect_reason:
      'Wywoływanie oficjalnych API zatwierdzonych hostów trackerów (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Tracker',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'Repozytorium GitHub (owner/repo)',
    'setting_gitlab-project_label': 'Projekt GitLab (host/group/project)',
    'setting_gitea-repo_label': 'Repozytorium Gitea (host/owner/repo)',
    'setting_linear-team-key_label': 'Klucz zespołu Linear',
    'setting_jira-base-url_label':
      'Adres URL witryny Jira (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Klucz projektu Jira',
    'setting_default-layout_label': 'Domyślny układ',
    layout_list: 'Lista',
    layout_board: 'Tablica kanban',
    'setting_cache-ttl-minutes_label':
      'Czas ważności pamięci podręcznej (minuty)',
    'setting_max-pages-per-sync_label':
      'Maksymalna liczba stron na synchronizację',
    category_backlog: 'Backlog',
    category_todo: 'Do zrobienia',
    category_in_progress: 'W toku',
    category_in_review: 'W przeglądzie',
    category_done: 'Gotowe',
    status_idle: 'Bezczynny',
    status_syncing: 'Synchronizowanie strony {{page}}',
    status_ok: 'Zsynchronizowano (zgłoszenia: {{count}}, strony: {{pages}})',
    status_partial: 'Częściowo zsynchronizowano (zgłoszenia: {{count}})',
    status_stale: 'Wyświetlanie danych z pamięci podręcznej (nieaktualne)',
    status_error: 'Synchronizacja nie powiodła się',
    error_AUTH_REQUIRED: 'Połącz ponownie konto trackera.',
    error_HOST_NOT_GRANTED: 'Dostęp do tego hosta nie został przyznany.',
    error_RATE_LIMITED:
      'Osiągnięto limit zapytań trackera. Spróbuj ponownie za {{seconds}} s.',
    error_PAGINATION_LOOP:
      'Tracker powtórzył kursor stronicowania. Ładowanie zostało zatrzymane.',
    error_JIRA_URL_INVALID:
      'Adres URL Jira musi być adresem HTTPS w domenie atlassian.net.',
    error_permission_denied:
      'Rozszerzenie nie ma uprawnienia dostępu do zadań.',
    ui_empty: 'Brak zapisanych zewnętrznych zgłoszeń.',
  },
  extGitWorktrees: {
    card_name: 'Git worktrees',
    card_summary: 'Twórz i przełączaj drzewa robocze Git z poziomu sesji.',
    card_description:
      'Poproś o pracę na nowej gałęzi. Agent utworzy osobne drzewo robocze Git, będzie w nim pracować i może wrócić do pierwotnej kopii roboczej. Twoja bieżąca kopia robocza pozostaje bez zmian.',
    help_overview:
      'Wyłączenie rozszerzenia usuwa narzędzia. Istniejące drzewa robocze i gałęzie pozostają bez zmian.',
    panel_settings: 'Ustawienia Git worktrees',
    adapter_worktree: 'Współdzielony adapter wykonawcy Git worktree',
    tool_enter_title: 'Wejdź do Git worktree',
    tool_exit_title: 'Wyjdź z Git worktree',
    card_worktree_result: 'Status Git worktree',
    badge_worktree_created: 'Utworzono worktree',
    badge_worktree_entered: 'Wejście do worktree',
    label_path: 'Ścieżka',
    label_branch: 'Gałąź',
    label_base_commit: 'Commit bazowy',
    perm_sessions_read_reason:
      'Odczyt katalogu głównego repozytorium sesji i stanu drzew roboczych.',
    perm_sessions_write_reason:
      'Przenoszenie tej sesji do drzewa roboczego i z powrotem.',
    perm_process_launch_reason:
      'Uruchamianie Git na Twojej maszynie w celu tworzenia i wyświetlania drzew roboczych.',
    perm_files_write_reason:
      'Zapisywanie nowej kopii roboczej w katalogu .agents/worktrees w repozytorium.',
    setting_directory_label: 'Folder drzew roboczych w repozytorium',
    'setting_name-prefix_label': 'Prefiks generowanych nazw',
    'setting_retain-on-archive_label':
      'Zachowuj drzewa robocze po zarchiwizowaniu sesji',
    'setting_timeout-ms_label': 'Limit czasu polecenia Git (ms)',
    'setting_max-output-bytes_label': 'Maksymalny rozmiar wyjścia Git (bajty)',
    error_already_exists:
      'Gałąź lub folder o tej nazwie już istnieje. Wybierz inną nazwę lub wejdź do istniejącego drzewa roboczego.',
    error_not_found: 'W tym repozytorium nie ma drzewa roboczego o tej nazwie.',
    error_not_entered: 'Ta sesja nie znajduje się w drzewie roboczym.',
    error_invalid_argument:
      'Nazwa drzewa roboczego lub rewizja początkowa są nieprawidłowe.',
    error_command_failed:
      'Git zgłosił błąd. Utworzone dotąd gałąź i folder zostały zachowane.',
    error_timeout:
      'Git nie zakończył działania na czas. Sprawdź repozytorium przed ponowieniem.',
    error_executor_unavailable:
      'Ta sesja nie ma podłączonej maszyny. Sparuj maszynę w Ustawieniach, aby korzystać z drzew roboczych.',
  },
  extGithubAgent: {
    card_name: 'GitHub dla Agentów',
    card_summary:
      'Podłącz dozwolone repozytoria, wybierz zgłoszenie lub pull request i przekaż jego kontekst agentowi.',
    card_description:
      'Wyświetla zgłoszenia i pull requesty z dozwolonych przez Ciebie repozytoriów. Wybierz element w edytorze wiadomości lub dołącz zaznaczony fragment diffa do sesji agenta. Cofnięcie dostępu do repozytorium natychmiast usuwa je z wyszukiwania i pamięci podręcznej.',
    help_overview:
      'Dodaj co najmniej jedno repozytorium w ustawieniach. Zapisane zgłoszenia i pull requesty synchronizują się co 15 minut i pozostają ograniczone do listy dozwolonych.',
    listing_first_run: 'Otwórz elementy GitHub',
    panel_items: 'GitHub',
    panel_settings: 'GitHub dla Agentów',
    action_attach_selection: 'Dołącz fragment diffa',
    command_pick_item: 'Wybierz zgłoszenie lub pull request GitHub',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Wyświetl zgłoszenia i pull requesty GitHub',
    tool_get_item_title: 'Otwórz zgłoszenie lub pull request GitHub',
    tool_send_diff_title: 'Wyślij fragment diffa do agenta',
    perm_sessions_read_reason:
      'Odczyt aktywnej sesji agenta w celu powiązania zgłoszeń i pull requestów.',
    perm_sessions_start_reason:
      'Uruchamianie sesji agenta z wybranym zgłoszeniem, pull requestem lub fragmentem diffa.',
    perm_connections_use_reason:
      'Odczyt zgłoszeń i pull requestów przez Twoje powiązane konto GitHub.',
    perm_network_connect_reason:
      'Wywoływanie GitHub REST API pod adresem api.github.com.',
    'setting_allowed-repos_label': 'Dozwolone repozytoria',
    'setting_allowed-repos_help':
      'Jawna lista wpisów owner/repo. Pusta lista niczego nie synchronizuje.',
    'setting_sync-issues_label': 'Synchronizuj zgłoszenia',
    'setting_sync-pull-requests_label': 'Synchronizuj pull requesty',
    'setting_max-diff-lines_label': 'Maksymalna liczba wierszy fragmentu diffa',
    'setting_max-diff-lines_help':
      'Maksymalna liczba wierszy w jednym dołączonym fragmencie diffa (od 20 do 500).',
    ui_empty_allowlist:
      'Nie dodano jeszcze żadnych repozytoriów. Dodaj repozytorium w ustawieniach.',
    ui_empty_items:
      'Brak zapisanych zgłoszeń ani pull requestów dla dozwolonych repozytoriów.',
    ui_revoke_repo: 'Cofnij dostęp do repozytorium',
    ui_send_to_agent: 'Wyślij do agenta',
    ui_refresh: 'Odśwież',
    ui_diff_attached:
      'Dołączono {{file}}:{{start}}-{{end}} z {{repo}}#{{number}}',
    error_github_not_linked:
      'Najpierw połącz swoje konto GitHub w Ustawieniach.',
    error_repository_not_allowed:
      'To repozytorium nie znajduje się na liście dozwolonych.',
    error_rate_limited:
      'Osiągnięto limit zapytań GitHub. Synchronizacja zostanie wznowiona automatycznie.',
    error_permission_denied:
      'Rozszerzenie nie ma uprawnienia do wykonania tej akcji.',
    diag_no_repos_allowed:
      'Nie zezwolono na żadne repozytoria. Dodaj co najmniej jeden wpis owner/repo.',
    diag_connection_missing:
      'Nie przyznano połączenia z GitHub ani dostępu do sieci.',
  },
  extGitlabMergeRequests: {
    card_name: 'Panel GitLab',
    card_summary: 'Zmiany i sprawdzenia merge requestu obok sesji.',
    card_description:
      'Trzymaj merge request GitLab obok swojej rozmowy. Zobacz jego stan, zadania potoku i diff w bieżącym head. Uruchom sesję w osobnym drzewie roboczym, aby odizolować zadanie.',
    help_readonly:
      'Wersja 1 jest tylko do odczytu. Komentuj, zatwierdzaj i scalaj w GitLab.',
    listing_first_run: 'Otwórz panel merge requestu GitLab',
    panel_gitlab_mr: 'Merge request GitLab',
    panel_settings: 'Ustawienia panelu GitLab',
    action_open_mr: 'Otwórz merge request',
    action_start_worktree: 'Uruchom sesję w drzewie roboczym',
    action_connect_gitlab: 'Połącz z GitLab',
    perm_sessions_read_reason:
      'Wyszukiwanie linków do merge requestów w wynikach narzędzi tej sesji.',
    perm_network_connect_reason:
      'Odczyt merge requestów, diffów i zadań potoków ze wskazanych przez Ciebie hostów GitLab.',
    perm_secrets_use_reason:
      'Używanie niejawnego odniesienia poświadczeń do logowania w GitLab. Token jest przechowywany zaszyfrowany i nigdy nie jest ujawniany.',
    setting_hosts_label: 'Hosty GitLab',
    setting_hosts_help:
      'Dodaj host zarządzany samodzielnie po nazwie, na przykład gitlab.example.com.',
    'setting_timeout-ms_label': 'Limit czasu żądania (ms)',
    'setting_max-output-bytes_label': 'Maksymalny rozmiar odpowiedzi (bajty)',
    'setting_status-batch-size_label': 'Rozmiar partii zapytań o status',
    'setting_max-concurrent-requests_label':
      'Maksymalna liczba równoczesnych żądań',
    label_ci_checks: 'Sprawdzenia CI',
    label_changed_files: 'Zmienione pliki',
    state_no_mr_linked:
      'Z tą sesją nie powiązano jeszcze żadnego merge requestu GitLab.',
    error_unauthenticated:
      'GitLab odrzucił logowanie dla {{host}}. Połącz się z GitLab ponownie.',
    error_unavailable: 'GitLab pod adresem {{host}} nie odpowiedział.',
    error_worktree_unavailable:
      'Dostawca kopii roboczych jest niedostępny. Włącz kopie robocze Git lub spróbuj ponownie.',
    error_not_found:
      'Ten merge request nie istnieje lub Twoje konto go nie widzi.',
    error_stale:
      'Merge request uległ zmianie. Odśwież, aby załadować nowy head.',
    error_too_large:
      'Ten diff jest zbyt duży, aby wyświetlić go tutaj. Otwórz go w GitLab.',
    error_host_not_configured:
      'Host {{host}} nie znajduje się na liście hostów GitLab. Dodaj go w ustawieniach rozszerzenia.',
    error_host_conflict:
      'Host {{host}} jest już obsługiwany przez integrację GitHub.',
  },
  extImBots: {
    card_name: 'Boty Feishu/Lark i QQ',
    card_summary:
      'Połącz boty komunikatorów z agentami Rox. Każdy czat otrzymuje własną sesję.',
    card_description:
      'Twórz dowolną liczbę botów Feishu, Lark i QQ. Każdy bot ma własne niejawne odniesienie do sekretu, własną regułę dostępu i własnego agenta. Każdy czat każdego bota ma osobną historię, a ponowne dostarczenie wiadomości nigdy nie wywołuje drugiej odpowiedzi.',
    tool_im_reply_title: 'Wyślij odpowiedź bota',
    adapter_platform_title: 'Adapter platformy botów IM',
    perm_external_connect_reason:
      'Utrzymywanie połączenia z platformą komunikatora dla każdego bota.',
    perm_secret_store_reason:
      'Stosowanie sekretu każdego bota przez niejawne odniesienie bez odczytu jego wartości.',
    perm_sessions_read_reason:
      'Sprawdzanie sesji powiązanych z każdym czatem bota.',
    perm_sessions_start_reason:
      'Umożliwienie wybranemu agentowi obsługi przychodzących wiadomości dla każdego bota.',
    setting_dedup_hours_label:
      'Czas przechowywania deduplikacji zdarzeń (godziny)',
    setting_live_channels_label: 'Włącz aktywne kanały Feishu/Lark i QQ',
    page_title: 'Boty',
    action_add: 'Dodaj bota',
    action_check: 'Sprawdź konfigurację',
    action_remove: 'Usuń bota',
    field_platform: 'Platforma',
    field_app_id: 'ID aplikacji',
    field_secret: 'Sekret aplikacji',
    field_access: 'Kto może rozmawiać z botem',
    field_access_owner: 'Tylko ja',
    field_access_everyone: 'Każdy, kto ma do niego dostęp',
    field_agent: 'Agent',
    state_running: 'Połączono',
    state_stopped: 'Zatrzymany',
    state_failed: 'Błąd połączenia',
    state_simulator: 'Lokalny symulator',
    error_conflict: 'Bot o tym ID aplikacji już istnieje.',
    error_configuration: 'Ustawienia bota są niekompletne.',
    error_unavailable: 'Ta platforma jest niedostępna.',
    error_live_disabled:
      'Aktywne kanały są wyłączone. Działają wyłącznie lokalne symulatory.',
    error_uncertain:
      'Odpowiedź mogła nie zostać dostarczona. Sprawdź czat przed ponownym wysłaniem.',
    error_permission: 'Wysyłanie jest wyłączone dla tego bota.',
    help_sessions:
      'Każdy czat każdego bota ma własną sesję. Wyślij /new na czacie, aby zacząć od nowa.',
  },
  extInteractiveAnswers: {
    card_name: 'Odpowiedzi interaktywne',
    card_summary: 'Wykresy i pytania z opcjami wewnątrz odpowiedzi agentów.',
    card_description:
      'Agenci odpowiadają wykresem lub pytaniem z opcjami, wyświetlonym ze sprawdzonego widoku. Twój wybór wraca do agenta jednorazowo. Każda karta ma wersję tekstową, także gdy to rozszerzenie jest wyłączone.',
    help_text_version:
      'Otwórz wersję tekstową pod kartą, aby przeczytać tę samą treść bez karty.',
    tool_present_title: 'Pokaż odpowiedź interaktywną',
    perm_sessions_read_reason: 'Odczyt sesji agenta zawierającej kartę.',
    perm_sessions_write_reason:
      'Wysłanie Twojej wybranej odpowiedzi z powrotem do agenta.',
    'setting_allow-charts_label': 'Zezwalaj na wykresy',
    'setting_allow-charts_help':
      'Po wyłączeniu agenci odpowiadają tekstem i tabelami zamiast wykresów.',
    'setting_allow-choices_label': 'Zezwalaj na pytania z opcjami',
    'setting_allow-choices_help':
      'Po wyłączeniu agenci pytają tekstem, a Ty odpowiadasz w swojej wiadomości.',
    error_invalid_input:
      'Ta karta została odrzucona: jej zawartość jest nieprawidłowa.',
    error_policy_denied:
      'Ten typ karty jest wyłączony w ustawieniach rozszerzenia.',
    error_too_late: 'Agent nie czeka już na tę odpowiedź.',
    error_permission_revoked:
      'Nie można wysłać odpowiedzi: rozszerzenie utraciło uprawnienie zapisu do sesji.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary:
      'Wyszukuj zgłoszenia Linear po kluczu i otwieraj je jako karty.',
    card_description:
      'Korzysta z Twojego konta Linear przez oficjalny serwer MCP Linear. Podaj klucz zgłoszenia, aby otrzymać kartę z jego tytułem, statusem i osobą przypisaną. Tylko do odczytu w tej wersji.',
    help_overview:
      'Wyłączenie rozszerzenia zachowuje połączenie z Linear. Rozłącz je w Ustawienia → Integracje.',
    listing_first_run: 'Otwórz zgłoszenie Linear',
    tool_find_issue_title: 'Znajdź zgłoszenie Linear po kluczu',
    page_settings_title: 'Linear',
    action_open_issue: 'Otwórz zgłoszenie Linear',
    action_open_in_linear: 'Otwórz w Linear',
    perm_connections_use_reason:
      'Wywoływanie Linear przez oficjalne połączenie MCP z Twoją autoryzacją.',
    perm_sessions_read_reason:
      'Usuwanie zapisanego stanu zgłoszeń przy zamykaniu lub odświeżaniu sesji.',
    perm_network_connect_reason:
      'Łączenie z hostowanym punktem końcowym MCP Linear pod adresem mcp.linear.app.',
    setting_issue_card_fields_label: 'Pola na karcie zgłoszenia',
    setting_issue_card_fields_help:
      'Rozdzielona przecinkami lista pól do wyświetlenia: state, assignee, priority, labels.',
    field_state: 'Status',
    field_assignee: 'Osoba przypisana',
    field_priority: 'Priorytet',
    status_connected: 'Połączono',
    error_not_connected:
      'Linear nie jest połączony. Połącz go w Ustawienia → Integracje.',
    error_consent_revoked:
      'Dostęp do Linear został cofnięty dla tego rozszerzenia.',
    error_issue_not_found:
      'Żadne zgłoszenie o tym kluczu nie jest widoczne dla Twojego konta.',
    error_invalid_key: 'Wpisz klucz, na przykład ENG-123.',
    error_admin_approval_required:
      'Twoja przestrzeń robocza Linear wymaga zgody administratora dla tej aplikacji.',
    error_upstream_unavailable: 'Serwer MCP Linear jest obecnie niedostępny.',
  },
  extMachineFiles: {
    card_name: 'Pliki maszyny',
    card_summary:
      'Przeglądaj, przesyłaj i zmieniaj nazwy plików w katalogu udostępnionym na maszynie.',
    card_description:
      'Pracuj z plikami na komputerze Rox lub sparowanej maszynie w obrębie jednego udostępnionego katalogu. Przesyłaj pliki w wznawianych fragmentach, zmieniaj ich nazwy, otwieraj je i przekazuj plik agentowi sesji.',
    help_grant:
      'Wybierz jeden katalog. Rozszerzenie nie może niczego odczytywać ani zmieniać poza nim.',
    listing_first_run: 'Otwórz Pliki maszyny',
    panel_machine_files: 'Pliki maszyny',
    panel_session_files: 'Pliki sesji',
    panel_settings: 'Ustawienia Plików maszyny',
    action_open: 'Otwórz plik',
    action_rename: 'Zmień nazwę',
    action_send_to_agent: 'Wyślij do agenta',
    action_upload: 'Prześlij',
    command_open: 'Otwórz Pliki maszyny',
    adapter_files: 'Adapter wykonawcy Plików maszyny',
    perm_sessions_read_reason:
      'Sprawdzanie, która sesja otrzymuje załącznik pliku.',
    perm_sessions_write_reason:
      'Dołączanie wybranego pliku do promptu sesji, którą możesz edytować.',
    perm_files_read_reason:
      'Wyświetlanie zawartości udostępnionego katalogu i otwieranie wybranych plików.',
    perm_files_write_reason:
      'Przesyłanie plików, zmiana nazw wpisów i tworzenie folderów w udostępnionym katalogu.',
    'setting_show-hidden_label': 'Pokazuj ukryte pliki',
    'setting_chunk-size-bytes_label': 'Rozmiar fragmentu przesyłania',
    'setting_start-in-session-workspace_label':
      'Otwieraj kartę sesji w przestrzeni roboczej sesji',
    state_empty_directory: 'Ten katalog jest pusty.',
    toast_renamed: 'Zmieniono nazwę pliku.',
    toast_attached_to_agent: 'Dołączono plik do sesji agenta.',
    error_path_escape: 'Ta ścieżka wykracza poza udostępniony katalog.',
    error_grant_revoked: 'Dostęp do tego katalogu został cofnięty.',
    error_name_exists: 'Wpis o tej nazwie już istnieje.',
    error_invalid_name: 'Ta nazwa jest niedozwolona.',
    error_machine_offline: 'Maszyna jest offline.',
    error_permission_denied:
      'Do wykonania tej akcji wymagane jest uprawnienie.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Dołączaj strony Notion i odczytuj ich bloki na czacie.',
    card_description:
      'Korzysta z Twojego konta Notion przez oficjalny serwer MCP Notion. Dołącz stronę, a następnie pytaj o jej bloki. Rox odczytuje tylko dołączone przez Ciebie strony i nie przechowuje ich zawartości.',
    help_overview:
      'Aby skopiować strony Notion do dokumentów Rox, użyj funkcji Import w Ustawienia → Integracje.',
    listing_first_run: 'Dołącz stronę Notion',
    action_attach_page: 'Dołącz stronę Notion',
    action_open_in_notion: 'Otwórz w Notion',
    action_remove: 'Usuń',
    tool_read_block_title: 'Odczytaj blok Notion',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Dołączone strony',
    ui_no_attached_pages: 'Nie dołączono jeszcze żadnych stron Notion.',
    perm_connections_use_reason:
      'Wywoływanie Notion przez oficjalne połączenie MCP z Twoją autoryzacją.',
    perm_sessions_read_reason:
      'Usuwanie zapisanych uchwytów sesji po jej zamknięciu.',
    perm_network_connect_reason:
      'Łączenie z hostowanym punktem końcowym MCP Notion pod adresem mcp.notion.com.',
    setting_max_block_bytes_label: 'Maksymalny rozmiar bloku (bajty)',
    setting_max_block_bytes_help:
      'Górny limit tekstu zwracanego przy odczycie jednego bloku (od 1024 do 65536).',
    error_not_connected:
      'Notion nie jest połączone. Połącz je w Ustawienia → Integracje.',
    error_consent_revoked:
      'Dostęp do Notion został cofnięty dla tego rozszerzenia.',
    error_page_not_found:
      'Nie znaleziono tej strony lub nie została udostępniona Twojemu połączeniu.',
    error_page_not_attached: 'Dołącz stronę przed jej odczytaniem.',
    error_block_too_large: 'Ten blok przekracza dozwolony limit.',
    error_upstream_unavailable: 'Serwer MCP Notion jest obecnie niedostępny.',
  },
  extOfficeReadonly: {
    card_name: 'Dokumenty Office (tylko do odczytu)',
    card_summary:
      'Podglądaj pliki DOCX, XLSX i PPTX bez modyfikowania pliku źródłowego.',
    card_description:
      'Dodaje przeglądarkę tylko do odczytu dla dokumentów Word (DOCX), Excel (XLSX) i PowerPoint (PPTX) z wyłączoną edycją i bez sesji synchronizacji. Pliki źródłowe pozostają całkowicie nietknięte. Nieobsługiwane platformy otwierają tryb awaryjny PDF lub pobieranie.',
    help_overview:
      'Tryb tylko do odczytu nigdy nie zapisuje zmian w pliku źródłowym ani nie uruchamia sesji wspólnej edycji.',
    listing_first_run: 'Podejrzyj lokalny plik Office tylko do odczytu',
    action_open: 'Otwórz tylko do odczytu',
    panel_viewer: 'Przeglądarka Office tylko do odczytu',
    command_open_file: 'Wyświetl plik Office z tego komputera',
    panel_settings: 'Dokumenty Office',
    tool_inspect_title: 'Sprawdź plik Office tylko do odczytu',
    perm_documents_read_reason:
      'Odczyt bajtów dokumentu Office otwieranego w podglądzie.',
    perm_files_read_reason:
      'Odczyt wybranego lokalnego pliku Office bez jego importowania ani zmieniania.',
    setting_default_open_label: 'Domyślny tryb otwierania plików Office',
    setting_fallback_label: 'Tryb awaryjny na nieobsługiwanych platformach',
    open_ask: 'Pytaj za każdym razem',
    open_readonly: 'Podgląd tylko do odczytu',
    open_editor: 'Pełny edytor Rox',
    fallback_pdf: 'Pokaż podgląd awaryjny PDF',
    fallback_download: 'Zaproponuj pobranie pliku',
    badge_readonly: 'Tylko do odczytu',
    ui_fallback_banner: 'Wyświetlanie trybu awaryjnego ({{mode}}): {{reason}}',
    ui_source_hash: 'SHA-256 źródła: {{hash}}',
    ui_no_document:
      'Wybierz plik DOCX, XLSX lub PPTX do podglądu tylko do odczytu.',
    error_unsupported_platform:
      'Ta platforma nie może uruchomić natywnej przeglądarki Office. Aktywny jest tryb awaryjny.',
    error_unsupported_format:
      'Obsługiwane są wyłącznie pliki DOCX, XLSX i PPTX.',
    error_render_failed:
      'Przeglądarka nie mogła wyrenderować tego dokumentu. Aktywny jest tryb awaryjny.',
    error_permission: 'Dostęp do odczytu tego pliku nie został przyznany.',
    diag_no_read_permission:
      'Nie przyznano ani documents.read, ani files.read.',
  },
  extProjectMemory: {
    card_name: 'Pamięć projektu',
    card_summary:
      'Przechowuj długoterminową wiedzę o projekcie wraz ze źródłem, współdzieloną przez wszystkich agentów projektu.',
    card_description:
      'Agenci zapisują fakty, decyzje i procedury w pamięci bieżącego projektu. Każdy wpis zachowuje źródło i autora. Każdy agent tego samego projektu może go odczytać; sąsiednie projekty nigdy go nie widzą. Usunięte wpisy są wykluczone ze wszystkich przyszłych wyszukiwań.',
    help_overview:
      'Poproś agenta o zapamiętanie faktu lub użyj opcji „Zapamiętaj w projekcie” na wiadomości. Pamięć jest ściśle izolowana dla każdego projektu.',
    listing_first_run: 'Otwórz pamięć projektu',
    panel_memory: 'Pamięć projektu',
    panel_settings: 'Pamięć projektu',
    action_remember: 'Zapamiętaj w projekcie',
    tool_search_title: 'Przeszukaj pamięć projektu',
    tool_add_title: 'Zapisz w pamięci projektu',
    tool_get_title: 'Odczytaj wpis pamięci projektu',
    tool_forget_title: 'Usuń wpis pamięci projektu',
    perm_sessions_read_reason:
      'Ustalenie projektu bieżącej sesji i dołączenie katalogu pamięci projektu.',
    perm_documents_read_reason:
      'Odczyt metadanych projektu w celu wyświetlania pamięci w obrębie projektu.',
    perm_messages_read_reason:
      'Zapisanie odniesienia do wybranej wiadomości jako pochodzenia wpisu.',
    'setting_inject-catalog_label':
      'Dodawaj podsumowanie pamięci do instrukcji agenta',
    'setting_catalog-max-chars_label':
      'Limit rozmiaru podsumowania katalogu (znaki)',
    'setting_catalog-max-chars_help':
      'Maksymalna liczba znaków dodawanych do instrukcji agenta (od 500 do 3900).',
    'setting_agents-may-write_label': 'Agenci mogą zapisywać wpisy',
    'setting_max-results_label': 'Domyślny limit wyników wyszukiwania',
    'setting_max-results_help':
      'Domyślna maksymalna liczba wpisów zwracanych przez jedno wyszukiwanie (od 5 do 100).',
    kind_fact: 'Fakt',
    kind_preference: 'Preferencja',
    kind_decision: 'Decyzja',
    kind_procedure: 'Procedura',
    kind_episode: 'Epizod',
    kind_reference: 'Odniesienie',
    ui_empty: 'Brak wpisów w pamięci projektu.',
    ui_open_project_first: 'Otwórz projekt, aby zobaczyć jego pamięć.',
    ui_delete_record: 'Usuń wpis',
    ui_source_label: 'Źródło: {{source}}',
    error_project_context_required:
      'Otwórz projekt, aby korzystać z pamięci projektu.',
    error_name_exists: 'Wpis o tej nazwie już istnieje w tym projekcie.',
    error_not_found_in_scope: 'Nie znaleziono wpisu pamięci w tym projekcie.',
    error_secret_detected:
      'Ten tekst wygląda na tajny klucz lub hasło. Nic nie zostało zapisane.',
    error_unsafe_content:
      'Ten tekst wygląda na wstrzyknięcie promptu. Nic nie zostało zapisane.',
    error_version_conflict:
      'Wpis został zmieniony równolegle. Odczytaj go ponownie i spróbuj jeszcze raz.',
    error_permission_denied:
      'Rozszerzenie nie ma uprawnienia do wykonania tej akcji.',
  },
  extProviderLimits: {
    card_name: 'Limity dostawców',
    card_summary: 'Pozostały limit, źródło i czas resetu dla każdego dostawcy.',
    card_description:
      'Wyświetla limity każdego połączonego dostawcy obok siebie na kompaktowym pasku wraz z pozostałym procentem, źródłem odczytu i czasem resetu. Gdy dostawca nie zwraca odczytu, pokazuje wartość nieznaną i czas ostatniej aktualizacji zamiast zmyślać zero.',
    help_overview:
      'Dostawca wyświetla status „Nieznany” do czasu otrzymania odczytu. Dane uwierzytelniające API są wskazywane wyłącznie przez niejawne odniesienie do sekretu hosta.',
    listing_first_run: 'Otwórz pasek limitów dostawców',
    panel_limits: 'Limity dostawców',
    panel_settings: 'Limity dostawców',
    command_refresh: 'Odśwież limity dostawców',
    perm_connections_use_reason:
      'Wyświetlanie połączonych dostawców i odczyt migawek ich limitów.',
    perm_network_connect_reason:
      'Odczyt salda konta DeepSeek z api.deepseek.com.',
    perm_secrets_use_reason:
      'Autoryzacja zapytania o saldo przy użyciu niejawnego odniesienia do sekretu stosowanego przez hosta. Rozszerzenie nigdy nie widzi sekretu.',
    setting_compact_window_label: 'Okno w widoku kompaktowym',
    setting_warn_at_label: 'Próg ostrzeżenia (%)',
    setting_deepseek_ref_label: 'Odniesienie do sekretu DeepSeek',
    setting_deepseek_ref_help:
      'Niejawny identyfikator odniesienia do sekretu zarządzany przez Rox; surowe klucze są odrzucane.',
    setting_deepseek_budget_label: 'Budżet doładowania DeepSeek (USD)',
    window_weekly: 'Tygodniowe',
    window_five_hour: 'Pięciogodzinne',
    value_unknown: 'Nieznany',
    value_left: 'Pozostało {{percent}}%',
    value_resets: 'Reset: {{time}}',
    value_last_update: 'Ostatnia aktualizacja: {{time}}',
    value_never: 'nigdy',
    value_source: 'Źródło: {{source}}',
    level_normal: 'Normalny',
    level_warn: 'Ostrzeżenie',
    level_critical: 'Krytyczny',
    level_unknown: 'Nieznany',
    error_key_rejected: 'Dostawca odrzucił dane uwierzytelniające.',
    error_no_permission:
      'Brak uprawnień sieciowych lub dostępu do sekretu dla tego dostawcy.',
    error_unreachable:
      'Dostawca nie odpowiedział. Wyświetlany jest ostatni znany odczyt.',
    diag_no_permissions: 'Nie przyznano żadnych uprawnień odczytu dostawców.',
    diag_raw_secret_rejected:
      'Skonfigurowane odniesienie wygląda na surowy klucz API zamiast niejawnego odniesienia do sekretu.',
    ui_refresh_done: 'Odświeżono limity dostawców',
    ui_no_providers: 'Brak skonfigurowanych połączonych dostawców',
  },
  extRalphLoops: {
    card_name: 'Pętle Ralph',
    card_summary: 'Nowy podagent w każdej iteracji.',
    card_description:
      'Uruchom pętlę Ralph z określonym celem. Rox uruchamia świeżego agenta w każdej rundzie, przekazując wyłącznie cel i poprzedni ograniczony raport. Pętla kończy się po ukończeniu, blokadzie, osiągnięciu limitu rund lub wcześniejszym zatrzymaniu.',
    help_overview:
      'Ukończenie opiera się na raporcie wykonawcy. Każda runda uruchamia izolowaną sesję agenta i wlicza się do globalnego budżetu rund.',
    listing_task: 'Uruchamiaj iteracje Ralph ze świeżym agentem',
    listing_example:
      'Uruchom dwa jawne przebiegi z osobnymi sesjami podagentów, egzekwowaniem globalnego budżetu i wcześniejszym zatrzymaniem.',
    listing_cap_fresh_agent:
      'Świeża izolowana sesja podagenta w każdej rundzie',
    listing_cap_budget: 'Globalny limit rund i ograniczone raporty przekazania',
    listing_cap_stop:
      'Wcześniejsze zatrzymanie przerywa bieżącą rundę i blokuje kolejne przebiegi',
    listing_first_run: 'Zatrzymaj aktywną pętlę Ralph',
    kw_ralph: 'ralph',
    kw_loop: 'pętla',
    kw_iteration: 'iteracja',
    kw_stop: 'zatrzymaj',
    tool_ralph_title: 'Uruchom pętlę Ralph',
    tool_ralph_report_title: 'Prześlij raport rundy Ralph',
    command_stop_ralph: 'Zatrzymaj pętlę Ralph',
    panel_settings: 'Pętle Ralph',
    perm_sessions_read_reason:
      'Odczyt informacji o sesji wywołującej i raportów z rund.',
    perm_sessions_start_reason:
      'Uruchamianie jednej świeżej sesji agenta na rundę aż do skonfigurowanego limitu.',
    perm_sessions_write_reason:
      'Zatrzymywanie aktywnych sesji rund uruchomionych przez tę pętlę.',
    perm_agents_delegate_reason:
      'Delegowanie izolowanych rund iteracji z bieżącej sesji.',
    'setting_max-rounds_label': 'Limit rund',
    'setting_max-rounds_help':
      'Domyślna liczba rund i górny limit, o jaki może poprosić pojedyncze żądanie (1–256).',
    'setting_max-handoff-chars_label':
      'Maksymalna długość raportu przekazania (znaki)',
    'setting_max-handoff-chars_help':
      'Największy ustrukturyzowany raport przekazywany między kolejnymi rundami.',
    'setting_max-result-chars_label':
      'Maksymalna długość wyniku końcowego (znaki)',
    'setting_max-result-chars_help':
      'Górny limit końcowego zserializowanego wyniku Ralph.',
    'setting_agent-id_label': 'Agent rundy',
    'setting_agent-id_help':
      'Pozostaw puste, aby użyć agenta sesji wywołującej.',
    ui_status_running: 'Działa (runda {{rounds}})',
    ui_status_complete: 'Ukończono (rundy: {{rounds}})',
    ui_status_blocked: 'Zablokowano (rundy: {{rounds}})',
    'ui_status_budget-limited': 'Osiągnięto limit rund: {{rounds}}',
    ui_status_aborted: 'Zatrzymano w rundzie {{rounds}}',
    'ui_status_round-failed':
      'Runda {{rounds}} zakończyła się błędem bez raportu',
    ui_agents_started: 'Uruchomione świeże sesje: {{count}}',
    ui_stop: 'Zatrzymaj',
    ui_stop_requested: 'Zażądano zatrzymania aktywnej pętli Ralph.',
    ui_no_active_run: 'Brak aktywnej pętli Ralph do zatrzymania.',
    aria_ralph_card: 'Status uruchomienia pętli Ralph',
    aria_stop_ralph: 'Zatrzymaj tę pętlę Ralph',
    aria_settings_page: 'Ustawienia Pętli Ralph',
    diag_sessions_read_missing: 'Uprawnienie sessions.read zostało cofnięte.',
    diag_sessions_start_missing: 'Uprawnienie sessions.start zostało cofnięte.',
    diag_sessions_write_missing: 'Uprawnienie sessions.write zostało cofnięte.',
    diag_max_rounds_invalid:
      'Limit rund musi być liczbą całkowitą od 1 do 256.',
    error_round_failed: 'Runda {{round}} zakończyła się bez raportu.',
    error_invalid_result: 'Runda zwróciła raport niezgodny ze schematem.',
    error_args_invalid:
      'Cel jest pusty lub limit rund wykracza poza zakres 1..{{max}}.',
    error_aborted: 'Pętla Ralph została zatrzymana.',
  },
  extReadAloud: {
    card_name: 'Czytaj na głos',
    card_summary:
      'Posłuchaj pojedynczej odpowiedzi asystenta i zatrzymaj odtwarzanie w dowolnym momencie.',
    card_description:
      'Dodaje przyciski „Czytaj na głos” i „Zatrzymaj czytanie” dla zakończonych odpowiedzi asystenta. Do syntezatora trafia wyłącznie widoczny tekst z jednej wybranej odpowiedzi — sąsiednie wiadomości, bloki kodu, tabele, wywołania narzędzi, rozumowanie i ukryte pola nigdy nie są wysyłane.',
    help_overview:
      'Głosy urządzenia utrzymują syntezę mowy na Twojej maszynie. Głosy w chmurze Rox wymagają wyraźnej zgody.',
    listing_first_run: 'Zatrzymaj bieżące czytanie na głos',
    action_read: 'Czytaj na głos',
    action_stop: 'Zatrzymaj czytanie',
    panel_settings: 'Czytaj na głos',
    tool_plan_title: 'Zaplanuj segmenty mowy dla jednej wiadomości',
    perm_messages_read_reason:
      'Odczyt widocznego tekstu pojedynczej wybranej odpowiedzi asystenta.',
    perm_connections_use_reason:
      'Synteza mowy przy użyciu głosów w chmurze Rox po ich włączeniu.',
    setting_synthesizer_label: 'Źródło głosu',
    setting_voice_label: 'Głos',
    setting_segment_seconds_label: 'Docelowa długość segmentu (sekundy)',
    synth_device: 'To urządzenie',
    synth_cloud: 'Chmura Rox',
    error_permission:
      'Czytanie jest wyłączone. Zezwól na dostęp do wybranej odpowiedzi.',
    error_unavailable: 'Na tym urządzeniu nie ma dostępnego głosu mowy.',
    error_synthesis:
      'Synteza mowy nie powiodła się. Kliknij ponownie, aby ponowić.',
    diag_missing_message_read:
      'Uprawnienie messages.read nie zostało przyznane; rozszerzenie Czytaj na głos nie może odczytywać odpowiedzi.',
    ui_stopped: 'Zatrzymano czytanie na głos',
    ui_started: 'Czytanie odpowiedzi na głos',
  },
  extRussianGlossary: {
    card_name: 'Rosyjskie objaśnienia',
    card_summary:
      'Lokalny rosyjski słownik dla poleceń i podpowiedzi rozszerzeń innych firm z porównaniem oryginału i wersji rosyjskiej.',
    card_description:
      'Wyświetla lokalne rosyjskie objaśnienie obok oryginalnego brzmienia angielskiego dla opisów, poleceń i podpowiedzi rozszerzeń innych firm. Polecenia, flagi, ścieżki i nazwy produktów pozostają bez zmian. Wbudowany język rosyjski w Rox nie zależy od tego rozszerzenia, a żadne logi, pola, wiadomości ani kod nigdy nie są wysyłane do żadnego tłumacza.',
    help_overview:
      'To rozszerzenie nie wymaga żadnych uprawnień sieciowych. Wszystkie wyszukiwania w słowniku pozostają lokalnie w Twoim profilu.',
    listing_first_run: 'Otwórz rosyjski słownik',
    panel_glossary: 'Rosyjskie objaśnienia',
    panel_settings: 'Rosyjskie objaśnienia',
    command_lookup: 'Sprawdź rosyjskie objaśnienie',
    tool_glossary_lookup_title: 'Sprawdź wpis rosyjskiego słownika',
    setting_enabled_label:
      'Pokazuj rosyjskie objaśnienia na kartach innych firm',
    'setting_show-original-first_label':
      'Pokazuj oryginalny tekst przed wersją rosyjską',
    setting_preserve_label: 'Dodatkowe nazwy pozostawiane bez zmian',
    setting_preserve_help:
      'Jeden identyfikator lub nazwa marki w wierszu (maks. 2000 znaków).',
    ui_original_label: 'Oryginał',
    ui_russian_label: 'Rosyjskie objaśnienie',
    ui_no_translation: 'Brak lokalnego rosyjskiego objaśnienia',
    ui_privacy_note:
      'Wyłącznie lokalny słownik: zero dostępu do sieci; logi, pola, wiadomości i kod są wykluczone.',
    error_not_eligible:
      'Wykluczone źródło: logi, pola formularzy, wiadomości czatu i kod nigdy nie są tłumaczone.',
    error_fragment_lost:
      'Wersja rosyjska pominęła chronione polecenie lub nazwę i została odrzucona.',
    error_entry_too_long: 'Tekst słownika jest ograniczony do 2400 znaków.',
    diag_disabled_by_setting:
      'Rosyjskie objaśnienia są wstrzymane w ustawieniach rozszerzenia.',
  },
  extSessionCollab: {
    card_name: 'Współdzielone sesje',
    card_summary:
      'Udostępnianie sesji agentów z dostępem tylko do podglądu, ograniczonym zapisem i tworzeniem kopii.',
    card_description:
      'Udostępnij sesję agenta osobie z zespołu z uprawnieniami tylko do podglądu lub ograniczonego zapisu oraz osobno określ, czy może utworzyć własną kopię. Cofnięcie dostępu zamyka jej strumień i natychmiast blokuje ponowne wejście.',
    help_overview:
      'Otwórz „Współpraca” we własnej sesji, aby zarządzać poziomami dostępu, możliwością tworzenia kopii i historią audytu. Wyłączenie rozszerzenia usuwa elementy sterujące współpracą, zachowując podstawowe udostępnianie i istniejące kopie.',
    listing_first_run: 'Utwórz moją kopię współdzielonej sesji',
    action_collaborate: 'Współpraca',
    panel_collab: 'Współpraca w sesji',
    panel_settings: 'Współdzielone sesje',
    command_fork_session: 'Utwórz moją kopię (Fork sesji)',
    keyword_fork: 'kopia',
    keyword_share: 'udostępnij',
    tool_collab_status_title: 'Sprawdź stan współpracy',
    perm_sessions_read_reason:
      'Odczyt sesji i listy osób mających do niej dostęp.',
    perm_sessions_write_reason:
      'Zmiana poziomów udostępniania, cofanie dostępu lub wysyłanie promptów z ograniczonym zapisem.',
    perm_sessions_start_reason:
      'Tworzenie własnej kopii współdzielonej sesji, gdy tworzenie kopii jest dozwolone.',
    'setting_default-tier_label': 'Domyślny poziom dostępu',
    'setting_default-tier_help':
      'Początkowy poziom dostępu podczas udostępniania sesji.',
    'setting_allow-fork-by-default_label':
      'Domyślnie zezwalaj na tworzenie kopii',
    'setting_allow-fork-by-default_help':
      'Czy nowe udostępnienia pozwalają członkom zespołu utworzyć kopię zakończonej historii.',
    'setting_share-ttl-hours_label':
      'Domyślny czas wygaśnięcia udostępnienia (godziny)',
    'setting_share-ttl-hours_help':
      'Liczba godzin do automatycznego wygaśnięcia udostępnienia (0 oznacza brak wygaśnięcia, maks. 720).',
    'setting_max-active-shares_label':
      'Maksymalna liczba aktywnych udostępnień na sesję',
    'setting_max-active-shares_help':
      'Górny limit aktywnych współpracowników w jednej sesji, od 1 do 100.',
    tier_view: 'Tylko podgląd',
    tier_write: 'Ograniczony zapis',
    switch_fork: 'Zezwól na tworzenie kopii',
    action_grant: 'Udostępnij dostęp',
    action_fork: 'Utwórz moją kopię',
    action_revoke: 'Cofnij dostęp',
    ui_user_placeholder: 'Identyfikator użytkownika współpracownika…',
    ui_user_aria: 'Identyfikator użytkownika współpracownika',
    ui_shares_heading: 'Aktywni współpracownicy',
    ui_no_shares: 'Brak aktywnych udostępnień dla tej sesji.',
    ui_audit_heading: 'Dziennik audytu dostępu',
    ui_no_audit: 'Nie zarejestrowano jeszcze żadnych zdarzeń audytu.',
    ui_open_session_first: 'Otwórz sesję agenta, aby zarządzać współpracą.',
    ui_fork_allowed_badge: 'Kopia dozwolona',
    ui_fork_blocked_badge: 'Kopia wyłączona',
    ui_diag_ok: 'Współdzielone sesje działają prawidłowo.',
    error_write_refused: 'To udostępnienie jest tylko do podglądu.',
    error_fork_refused: 'Właściciel nie zezwolił na tworzenie kopii.',
    error_revoked: 'Dostęp do tej sesji został cofnięty.',
    error_expired: 'To udostępnienie wygasło.',
    error_permission_denied: 'Brak wymaganych uprawnień sesji do współpracy.',
    error_invalid_settings:
      'Ustawienia współpracy wykraczają poza dozwolony zakres.',
  },
  extSessionEnvironment: {
    card_name: 'Środowisko sesji',
    card_summary:
      'Uruchamiaj wywołania narzędzi sesji na dozwolonym hoście SSH w wybranym katalogu.',
    card_description:
      'Dodaje wybór hosta SSH i katalogu roboczego do sesji agentów. Aliasy hostów muszą być jawnie dodane do listy dozwolonych, a ich klucze SSH przypięte. Po rozłączeniu wywołania narzędzi kończą się czystym błędem i nic nigdy nie przełącza się awaryjnie na wykonanie lokalne.',
    help_overview:
      'Dodaj aliasy hostów SSH i odciski SHA256 w ustawieniach. Jeśli połączenie SSH zostanie zerwane, sesja pozostaje przypięta do tego hosta i odrzuca wykonanie, dopóki nie połączy się ponownie lub jej nie wyczyścisz.',
    listing_first_run: 'Sprawdź panel środowiska sesji',
    adapter_ssh_env: 'Wykonawca środowiska sesji SSH',
    action_choose_env: 'Wybierz środowisko SSH',
    panel_environment: 'Środowisko sesji',
    panel_settings: 'Hosty SSH',
    perm_sessions_read_reason:
      'Odczyt aktywnej sesji agenta i wybranego środowiska.',
    perm_sessions_write_reason:
      'Zapisanie wybranego hosta SSH i katalogu w sesji.',
    perm_process_launch_reason:
      'Uruchamianie lokalnego klienta OpenSSH na sparowanym komputerze.',
    perm_network_connect_reason:
      'Nawiązywanie połączenia SSH wyłącznie z hostami z listy dozwolonych.',
    perm_files_read_reason:
      'Odczyt aliasów hostów z Twojej konfiguracji SSH na żądanie.',
    setting_hosts_label: 'Dozwolone aliasy hostów SSH',
    setting_hosts_help:
      'Rozdzielone przecinkami aliasy SSH dopuszczone do wyboru. Puste pole oznacza brak.',
    setting_host_keys_label: 'Przypięte klucze hostów SSH',
    setting_host_keys_help: 'Wpisy host=SHA256:... rozdzielone średnikami.',
    setting_connect_timeout_label: 'Limit czasu połączenia (ms)',
    label_local_machine: 'Maszyna lokalna',
    ui_host: 'Host: {{host}}',
    ui_cwd: 'Katalog: {{cwd}}',
    ui_status_connected: 'Połączono',
    ui_status_disconnected: 'Rozłączono (brak trybu lokalnego)',
    ui_status_revoked: 'Dzierżawa cofnięta',
    error_unreachable:
      'Nie można połączyć się z {{host}}. Nic nie zostało uruchomione lokalnie.',
    error_host_key:
      'Klucz SSH hosta {{host}} jest nieznany lub uległ zmianie. Najpierw zweryfikuj odcisk.',
    error_not_directory: 'Host {{host}} nie ma takiego katalogu.',
    error_unknown_host: 'Host {{host}} nie znajduje się na liście dozwolonych.',
    diag_no_hosts:
      'Nie dodano jeszcze żadnych hostów SSH do listy dozwolonych.',
    diag_missing_ssh_perms:
      'Uprawnienia wykonywania SSH (process.launch / network.connect) nie zostały przyznane.',
    ui_selected_toast: 'Zaktualizowano środowisko sesji',
  },
  extSessionHandoff: {
    card_name: 'Przekazanie sesji',
    card_summary:
      'Przekaż wybraną część sesji innemu agentowi lub maszynie wraz z łączem do oryginału.',
    card_description:
      'Kontynuuj pracę w nowej sesji u innego dostawcy lub na innej maszynie. Wybierz zakres tur, sprawdź co zostanie dołączone, a co wykluczone, a następnie potwierdź. Ponowne odtworzenie nie tworzy duplikatów, a poświadczenia i nieautoryzowane pliki są zawsze wykluczane.',
    help_overview:
      'Podgląd pokazuje wszystkie wykluczone poświadczenia i niedostępne załączniki przed potwierdzeniem przekazania.',
    listing_first_run: 'Rozpocznij przekazanie sesji',
    panel_handoff: 'Przekaż',
    panel_settings: 'Przekazanie sesji',
    action_handoff_up_to_here: 'Przekaż aż dotąd',
    command_start_handoff: 'Przekaż zakres sesji',
    keyword_handoff: 'przekazanie',
    keyword_transfer: 'transfer',
    tool_preview_title: 'Podgląd przekazania sesji',
    tool_start_title: 'Rozpocznij potwierdzone przekazanie sesji',
    perm_sessions_read_reason:
      'Odczyt wybranego zakresu tur sesji źródłowej w celu utworzenia dokumentu przekazania.',
    perm_sessions_start_reason:
      'Otwieranie sesji docelowej na wybranym agencie lub maszynie.',
    perm_files_read_reason:
      'Dołączanie plików z wybranego zakresu, do których otwarcia masz uprawnienia.',
    'setting_default-target-agent_label': 'Domyślny agent docelowy',
    'setting_include-tool-output_label':
      'Dołączaj wyjście narzędzi do dokumentu przekazania',
    'setting_max-document-chars_label':
      'Maksymalny rozmiar dokumentu przekazania (znaki)',
    'setting_require-explicit-confirmation_label':
      'Wymagaj jawnego potwierdzenia przed utworzeniem sesji docelowej',
    preview_title: 'Przejrzyj przekazanie',
    preview_excluded: 'Wykluczone',
    preview_confirm: 'Potwierdź przekazanie',
    status_created: 'Przekazano',
    status_picked_up: 'Podjęto',
    status_failed: 'Nie podjęto',
    card_from: 'Kontynuacja z {{session}}',
    card_to: 'Kontynuowano w {{session}}',
    excluded_credential: 'Wygląda na poświadczenie',
    excluded_no_access: 'Brak dostępu do tego pliku',
    excluded_too_large: 'Przycięto do limitu rozmiaru dokumentu',
    error_confirmation_required:
      'Przed przekazaniem wymagane jest jawne potwierdzenie użytkownika.',
    error_permission_denied:
      'Rozszerzenie nie ma uprawnienia do tego przekazania.',
  },
  extSessionResume: {
    card_name: 'Wznawianie sesji',
    card_summary: 'Kontynuuje turę przerwaną przez ponowne uruchomienie.',
    card_description:
      'Gdy ponowne uruchomienie przerwie agentowi w trakcie tury, Rox automatycznie kontynuuje tę turę jeden raz. Jeśli ta sama tura zawiedzie drugi raz, Rox prosi o jawne ręczne potwierdzenie, aby uniknąć nieskończonej pętli.',
    help_overview:
      'Automatyczne wznawianie uruchamia się co najwyżej raz na łańcuch przerwań. Po drugiej awarii samodzielnie wybierasz, które sesje kontynuować, a które odrzucić.',
    listing_task: 'Odzyskuj przerwane tury po ponownym uruchomieniu',
    listing_example:
      'Automatycznie wznów przerwaną turę jeden raz i poproś o potwierdzenie po drugiej awarii.',
    listing_cap_auto_once:
      'Automatyczne idempotentne odzyskiwanie jeden raz po ponownym uruchomieniu',
    listing_cap_no_loop:
      'Druga awaria wymaga jawnego ręcznego potwierdzenia (brak nieskończonej pętli)',
    listing_cap_recovery_card:
      'Karta odzyskiwania pozwalająca kontynuować wybrane sesje lub je odrzucić',
    listing_first_run: 'Kontynuuj przerwane sesje',
    kw_resume: 'wznów',
    kw_recovery: 'odzyskiwanie',
    kw_restart: 'restart',
    tool_resume_status_title: 'Status wznawiania sesji',
    panel_recovery: 'Przerwane sesje',
    panel_settings: 'Wznawianie sesji',
    command_continue_interrupted: 'Kontynuuj przerwane sesje',
    perm_sessions_read_reason:
      'Wyszukiwanie sesji, których ostatnia tura została przerwana przez ponowne uruchomienie.',
    perm_sessions_write_reason:
      'Wysłanie jednego promptu kontynuacji w celu wznowienia przerwanej sesji.',
    setting_policy_label: 'Po ponownym uruchomieniu',
    setting_policy_help:
      'Co zrobić, gdy tura sesji zostanie przerwana po raz pierwszy.',
    setting_policy_resume: 'Kontynuuj automatycznie jeden raz',
    setting_policy_ask: 'Zapytaj mnie przed kontynuowaniem',
    setting_policy_off: 'Nic nie rób',
    'setting_repeat-policy_label': 'Po drugiej awarii',
    'setting_repeat-policy_help':
      'Co zrobić, jeśli wznowiona tura zostanie ponownie przerwana.',
    'setting_repeat-policy_ask': 'Wymagaj jawnego potwierdzenia',
    'setting_repeat-policy_off': 'Zatrzymaj i wyczyść znacznik',
    setting_concurrency_label: 'Równoczesne przywracania',
    setting_concurrency_help:
      'Maksymalna liczba przerwanych sesji wznawianych jednocześnie (1–4).',
    'setting_selection-limit_label': 'Limit indywidualnego wyboru',
    'setting_selection-limit_help':
      'Maksymalna liczba sesji wymienionych osobno na karcie odzyskiwania (1–50).',
    ui_card_title: 'Kontynuować przerwane sesje?',
    ui_card_continue: 'Kontynuuj wybrane',
    ui_card_dismiss: 'Nie kontynuuj',
    ui_no_interrupted: 'Brak przerwanych sesji oczekujących na odzyskanie.',
    ui_resume_confirmed: 'Wybrane sesje dodano do kolejki kontynuacji.',
    ui_resume_dismissed: 'Odrzucono przerwane sesje.',
    'ui_status_awaiting-decision': 'Oczekuje na potwierdzenie',
    ui_status_queued: 'W kolejce',
    ui_status_resuming: 'Kontynuowanie',
    ui_status_resumed: 'Wznowiono',
    ui_status_failed: 'Nie udało się kontynuować',
    aria_recovery_card: 'Karta decyzji o odzyskaniu sesji',
    aria_recovery_panel: 'Panel boczny przerwanych sesji',
    aria_settings_page: 'Ustawienia Wznawiania sesji',
    aria_select_session: 'Wybierz sesję {{title}} do kontynuowania',
    aria_continue_selected: 'Kontynuuj wybrane przerwane sesje',
    aria_dismiss_all: 'Nie kontynuuj przerwanych sesji',
    diag_sessions_read_missing: 'Uprawnienie sessions.read zostało cofnięte.',
    diag_sessions_write_missing:
      'Uprawnienie sessions.write zostało cofnięte; nie można wznawiać sesji.',
    diag_concurrency_invalid:
      'Liczba równoczesnych przywracań musi być liczbą całkowitą od 1 do 4.',
    error_busy: 'Ta sesja już działa.',
    error_failed: 'Nie udało się kontynuować: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Wyszukiwanie w sesjach',
    card_summary:
      'Wyszukuj wcześniejsze sesje agentów po frazie w granicach Twojego dostępu.',
    card_description:
      'Pozwala Tobie i agentowi wyszukiwać wcześniejsze sesje po frazie i przechodzić bezpośrednio do dopasowanej wiadomości. Wyniki i podpowiedzi autouzupełniania pochodzą wyłącznie z sesji, które możesz już otworzyć.',
    help_overview:
      'Użyj polecenia wyszukiwania lub pozwól agentowi wywołać narzędzia wyszukiwania w sesjach. Cudze sesje nigdy nie pojawiają się w wynikach ani podpowiedziach, a wbudowane wyszukiwanie Rox pozostaje dostępne po wyłączeniu rozszerzenia.',
    listing_first_run: 'Otwórz wyszukiwanie w sesjach',
    panel_results: 'Wyszukiwanie w sesjach',
    panel_settings: 'Wyszukiwanie w sesjach',
    command_open_search: 'Przeszukaj poprzednie sesje',
    keyword_search: 'szukaj',
    keyword_history: 'historia',
    tool_session_search_title: 'Przeszukaj poprzednie sesje',
    tool_session_event_search_title: 'Przeszukaj wiadomości sesji',
    tool_session_event_read_title: 'Odczytaj dopasowaną wiadomość',
    perm_sessions_read_reason:
      'Wyszukiwanie wcześniejszych wiadomości po frazie w sesjach, które możesz już otworzyć.',
    'setting_max-search-results_label': 'Maksymalna liczba wyników',
    'setting_max-search-results_help':
      'Górny limit zwracanych dopasowań na zapytanie, od 1 do 100.',
    'setting_search-timeout-ms_label': 'Limit czasu wyszukiwania (ms)',
    'setting_search-timeout-ms_help':
      'Maksymalny czas oczekiwania na wyniki wyszukiwania, od 1000 do 30000 ms.',
    setting_scope_label: 'Zakres wyszukiwania',
    setting_scope_help:
      'Ogranicz dopasowania do bieżącego projektu lub przeszukuj wszystkie dostępne sesje.',
    setting_scope_same_project: 'Tylko ten sam projekt',
    setting_scope_all_accessible: 'Wszystkie dostępne sesje',
    'setting_highlight-context-lines_label':
      'Wiersze kontekstu wokół dopasowania',
    'setting_highlight-context-lines_help':
      'Liczba sąsiednich wierszy wyświetlanych w podglądzie, od 1 do 10.',
    ui_query_placeholder: 'Szukaj wiadomości w poprzednich sesjach…',
    ui_query_aria: 'Przeszukaj poprzednie sesje po frazie',
    ui_search_button: 'Szukaj',
    ui_suggestions_label: 'Podpowiedzi',
    ui_results_count: 'Dopasowania: {{count}}',
    ui_jump_to_message: 'Przejdź do wiadomości',
    ui_selected_message: 'Wybrano wiadomość {{messageId}} w {{sessionId}}',
    ui_empty_results: 'Nic nie znaleziono. Zawęź frazę lub rozszerz zakres.',
    ui_capped_results: 'Zbyt wiele wyników. Zawęź frazę.',
    ui_recent_queries: 'Ostatnie wyszukiwania',
    ui_clear_recent: 'Wyczyść ostatnie wyszukiwania',
    ui_scope_badge: 'Zakres: {{scope}}',
    ui_diag_ok: 'Wyszukiwanie w sesjach działa prawidłowo.',
    error_not_found: 'Nic nie znaleziono lub sesja jest niedostępna.',
    error_permission_denied:
      'Do przeszukiwania poprzednich sesji wymagane jest uprawnienie odczytu sesji.',
    error_invalid_settings:
      'Ustawienia wyszukiwania wykraczają poza dozwolony zakres.',
  },
  extSharedNotes: {
    card_name: 'Wspólne notatki',
    card_summary:
      'Edytuj notatki Markdown w rozmowach i przeglądaj propozycje zmian agentów przed ich zastosowaniem.',
    card_description:
      'Dodaje edytowalną kartę notatki Markdown do rozmów oraz panel boczny z propozycjami. Agenci proponują edycje na poziomie bloków zamiast bezpośredniego nadpisywania. Wielu uczestników może niezależnie akceptować propozycje i cofać ostatnią edycję bez utraty pozostałych.',
    help_overview:
      'Otwórz notatkę lub poproś agenta o zaproponowanie zmian. Akceptuj, odrzucaj, cofaj lub ponawiaj każdą edycję bloku niezależnie.',
    listing_first_run: 'Otwórz wspólne notatki',
    panel_proposals: 'Propozycje zmian',
    panel_settings: 'Wspólne notatki',
    action_review_proposals: 'Przejrzyj propozycje zmian',
    command_open_notes: 'Otwórz wspólne notatki',
    tool_notes_read_title: 'Odczytaj wspólną notatkę',
    tool_notes_propose_title: 'Zaproponuj edycję notatki',
    tool_notes_resolve_title: 'Rozstrzygnij propozycję notatki',
    perm_sessions_read_reason:
      'Odczyt kontekstu aktywnej sesji w celu dołączania kart notatek i sprawdzania dostępu.',
    perm_messages_write_reason:
      'Wstawianie lub aktualizowanie karty wspólnej notatki w rozmowie.',
    perm_documents_read_reason:
      'Odczyt dokumentów Markdown w celu obliczenia różnic bloków dla propozycji.',
    perm_documents_write_reason:
      'Zastosowanie proponowanej edycji w dokumencie dopiero po Twojej akceptacji.',
    'setting_agent-edits-require-review_label':
      'Edycje agentów wymagają przeglądu',
    'setting_agent-edits-require-review_help':
      'Zachowuj zmiany agentów jako propozycje, dopóki uczestnik ich nie zaakceptuje.',
    'setting_autosave-delay-ms_label': 'Opóźnienie autozapisu (ms)',
    'setting_max-proposal-bytes_label': 'Maksymalny rozmiar propozycji (bajty)',
    ui_accept: 'Akceptuj',
    ui_reject: 'Odrzuć',
    ui_undo: 'Cofnij',
    ui_redo: 'Ponów',
    ui_status_pending: 'Zaproponowano',
    ui_status_accepted: 'Zaakceptowano',
    ui_status_rejected: 'Odrzucono',
    ui_status_undone: 'Cofnięto',
    ui_empty: 'Brak propozycji zmian dla tej notatki',
    ui_resolved_by: 'Rozstrzygnięto przez {{actor}}',
    error_proposal_stale: 'Notatka zmieniła się po utworzeniu tej propozycji.',
    error_proposal_not_pending: 'Ta propozycja nie oczekuje już na decyzję.',
    error_version_conflict:
      'Propozycja uległa zmianie. Przeładuj ją, aby kontynuować.',
    error_nothing_to_undo:
      'Ta propozycja nie ma zaakceptowanej zmiany do cofnięcia.',
    error_undo_conflict:
      'Późniejsza edycja zmieniła ten sam blok. Selektywne cofanie jest zablokowane.',
    error_forbidden: 'Nie masz uprawnień do edycji tej notatki.',
    error_proposal_too_large:
      'Propozycja przekracza skonfigurowany limit rozmiaru.',
    diag_missing_sessions_read:
      'Wspólne notatki wymagają uprawnienia sessions.read do rozpoznania kontekstu notatki.',
  },
  extSideChat: {
    card_name: 'Rozmowa poboczna',
    card_summary: 'Rozgałęź rozmowę w bieżącej wiadomości i kontynuuj ją obok.',
    card_description:
      'Polecenie /side kopiuje rozmowę do bieżącej wiadomości do rozmowy pobocznej obok głównego dialogu. Odpowiadaj w gałęzi pobocznej i wracaj w dowolnym momencie bez zmieniania głównego dialogu.',
    help_overview:
      'Uruchom /side lub wybierz „Rozgałęź tutaj” na wiadomości. Rozmowa poboczna zachowuje łącze do wiadomości źródłowej; wyłączenie rozszerzenia zamyka panel boczny, pozostawiając utworzone rozmowy bez zmian.',
    listing_first_run: 'Rozpocznij rozmowę poboczną (/side)',
    command_side: 'Rozmowa poboczna (/side)',
    keyword_side: 'poboczna',
    keyword_branch: 'gałąź',
    action_branch_here: 'Rozgałęź tutaj do rozmowy pobocznej',
    panel_side_pane: 'Rozmowa poboczna',
    panel_side_list: 'Rozmowy poboczne',
    panel_settings: 'Rozmowa poboczna',
    tool_side_branch_title: 'Rozgałęź do rozmowy pobocznej',
    perm_sessions_read_reason:
      'Odczyt historii rozmowy źródłowej do wiadomości rozgałęzienia.',
    perm_sessions_start_reason:
      'Tworzenie nowej rozmowy pobocznej należącej do Ciebie.',
    perm_sessions_write_reason:
      'Wysyłanie odpowiedzi w rozmowie pobocznej bez zmieniania głównego dialogu.',
    'setting_list-visible-rows_label':
      'Widoczne wiersze na liście rozmów pobocznych',
    'setting_list-visible-rows_help':
      'Liczba rozmów pobocznych wyświetlanych przed przewijaniem, od 1 do 25.',
    'setting_auto-focus-side_label':
      'Przenoś fokus do panelu pobocznego po /side',
    'setting_auto-focus-side_help':
      'Automatycznie przenoś kursor do pola wpisywania rozmowy pobocznej.',
    'setting_max-links-per-source_label':
      'Maksymalna liczba gałęzi pobocznych na rozmowę',
    'setting_max-links-per-source_help':
      'Limit zapisanych łączy pobocznych na rozmowę źródłową, od 1 do 100.',
    ui_backlink: 'Rozgałęziono z {{sourceId}} w wiadomości {{messageId}}',
    ui_return_main: 'Wróć do głównego dialogu',
    ui_reply_placeholder: 'Odpowiedz w rozmowie pobocznej…',
    ui_reply_aria: 'Wiadomość odpowiedzi w rozmowie pobocznej',
    ui_send_reply: 'Wyślij',
    ui_empty_list:
      'Z tego dialogu nie utworzono jeszcze żadnych rozmów pobocznych.',
    ui_open_side: 'Otwórz',
    ui_no_active_side:
      'Uruchom /side na wiadomości w rozmowie, aby otworzyć gałąź poboczną.',
    ui_diag_ok: 'Rozmowa poboczna działa prawidłowo.',
    error_no_turn:
      'Ta rozmowa nie ma wiadomości, od których można ją rozgałęzić.',
    error_side_source:
      'Z rozmowy pobocznej nie można uruchomić kolejnej rozmowy pobocznej.',
    error_subagent_source:
      'Z rozmowy podagenta nie można uruchomić rozmowy pobocznej.',
    error_create_failed:
      'Nie udało się utworzyć rozmowy pobocznej. Spróbuj ponownie.',
    error_permission_denied:
      'Brak wymaganych uprawnień sesji dla rozmów pobocznych.',
    error_invalid_settings:
      'Ustawienia rozmowy pobocznej wykraczają poza dozwolony zakres.',
  },
  extSpecialists: {
    card_name: 'Specjaliści',
    card_summary:
      'Niezależny katalog asystentów-specjalistów z izolowanymi rozmowami, rolami w projektach i własną pamięcią.',
    card_description:
      'Twórz dedykowanych specjalistów do powtarzalnych obszarów pracy. Każdy specjalista ma izolowane instrukcje, prywatną pamięć, powiązane projekty i własną listę rozmów. Wyłączenie rozszerzenia przywraca standardową nawigację Agentów przy zachowaniu wszystkich rozmów i zapisanych danych.',
    help_overview:
      'Wyłączenie Specjalistów przywraca standardową nawigację bez utraty rozmów ani pamięci specjalistów. Usunięcie danych rozszerzenia kasuje zapisane rekordy specjalistów osobno.',
    listing_first_run: 'Otwórz Specjalistów',
    panel_specialists: 'Specjaliści',
    panel_settings: 'Specjaliści',
    action_assign_specialist: 'Przypisz do specjalisty',
    command_new_specialist: 'Utwórz specjalistę',
    tool_read_state_title: 'Odczytaj stan specjalisty',
    tool_update_state_title: 'Zaktualizuj stan specjalisty',
    perm_sessions_read_reason:
      'Wyświetlanie i oddzielanie rozmów agentów dla każdego specjalisty.',
    perm_sessions_write_reason:
      'Powiązywanie i archiwizowanie rozmów należących do specjalisty.',
    perm_sessions_start_reason:
      'Rozpoczynanie nowych rozmów z instrukcjami wybranego specjalisty.',
    perm_profile_read_reason:
      'Przypisanie katalogów i pamięci specjalistów do aktywnego profilu.',
    'setting_auto-complete-days_label':
      'Oznaczaj bezczynne rozmowy specjalisty jako zakończone po (dni)',
    'setting_auto-archive-enabled_label':
      'Automatycznie archiwizuj zakończone rozmowy',
    'setting_auto-archive-days_label': 'Archiwizuj zakończone rozmowy po (dni)',
    ui_empty: 'W tym profilu nie utworzono jeszcze żadnych specjalistów',
    ui_projects: 'Powiązane projekty',
    ui_conversations: 'Rozmowy',
    error_project_already_owned:
      'Ten projekt ma już przypisanego specjalistę-właściciela.',
    error_state_conflict:
      'Stan specjalisty zmienił się równolegle. Przeładuj i spróbuj ponownie.',
    error_memory_full: 'Pamięć specjalisty jest ograniczona do 3000 znaków.',
    error_settings_invalid_json:
      'Ustawienia specjalisty muszą być prawidłowym obiektem JSON.',
    error_session_unbound:
      'Ta rozmowa nie jest powiązana z żadnym specjalistą.',
    diag_missing_sessions_read:
      'Specjaliści wymagają uprawnienia sessions.read, aby izolować rozmowy poszczególnych specjalistów.',
  },
  extSubagentClaudeCode: {
    card_name: 'Podagent Claude Code',
    card_summary: 'Deleguj jedno zadanie do Claude Code.',
    card_description:
      'Przekaż jedno samodzielne zadanie do świeżego, nietrwałego uruchomienia Claude Code w folderze sesji. Delegowania nie współdzielą historii, a stderr nigdy nie trafia do sesji.',
    help_overview:
      'Każde zadanie uruchamia się raz w nowym procesie bez zachowywania sesji. Zadania nie współdzielą historii. Pliki zmienione przed anulowaniem nie są przywracane.',
    listing_task: 'Deleguj jedno zadanie do Claude Code',
    listing_example:
      'Uruchom dwa izolowane delegowania Claude Code bez wspólnej historii i bez wycieku stderr.',
    listing_cap_one_shot:
      'Świeży nietrwały proces dla każdego delegowanego zadania',
    listing_cap_no_history: 'Zero wspólnej historii i zero wycieku stderr',
    listing_cap_isolation:
      'Wyraźna odmowa autoryzacji; brak tokenów Rox i dodatkowego dostępu do danych',
    listing_first_run: 'Anuluj aktywne delegowanie do Claude Code',
    kw_claude: 'claude',
    kw_subagent: 'podagent',
    kw_delegate: 'deleguj',
    kw_cancel: 'anuluj',
    tool_subagent_claude_code_title: 'Podagent Claude Code',
    adapter_claude_title: 'Adapter bezgłowego CLI Claude Code',
    command_cancel_delegation: 'Anuluj delegowanie do Claude Code',
    panel_settings: 'Podagent Claude Code',
    perm_sessions_read_reason:
      'Sprawdzanie dostępu do sesji wywołującej i zapisywanie pochodzenia delegacji.',
    perm_process_launch_reason:
      'Uruchamianie dozwolonego Claude Code CLI na Twojej maszynie dla każdego delegowanego zadania.',
    perm_agents_delegate_reason:
      'Delegowanie jednego samodzielnego zadania z bieżącej sesji agenta.',
    'setting_executable-path_label': 'Ścieżka do Claude Code CLI',
    'setting_executable-path_help':
      'Musi wskazywać dozwolony plik binarny claude na maszynie sesji.',
    setting_model_label: 'Model',
    setting_model_help:
      'Pozostaw puste, aby użyć natywnych ustawień modelu Claude Code.',
    'setting_permission-mode_label': 'Tryb uprawnień',
    'setting_permission-mode_help':
      'Nieinteraktywny tryb uprawnień dla bezgłowych uruchomień Claude Code.',
    'setting_permission-mode_dont-ask':
      'Odrzucaj wszystko, na co wcześniej nie zezwolono',
    'setting_permission-mode_accept-edits':
      'Akceptuj edycje plików, odrzucaj pozostałe żądania',
    'setting_permission-mode_auto':
      'Pozwól decydować klasyfikatorowi Claude Code',
    'setting_permission-mode_plan': 'Tylko zaplanuj i zwróć plan',
    'setting_permission-mode_bypass':
      'Pomiń sprawdzanie uprawnień (wymaga obejścia uprawnień na maszynie)',
    'setting_dispose-grace-ms_label': 'Czas oczekiwania na zamknięcie (ms)',
    'setting_dispose-grace-ms_help':
      'Czas oczekiwania przed wymuszonym zakończeniem anulowanego procesu Claude Code (500–30000).',
    ui_status_running: 'Działa',
    ui_status_completed: 'Zakończono',
    ui_status_error: 'Błąd',
    ui_status_aborted: 'Anulowano',
    ui_cancel: 'Anuluj',
    ui_cancel_requested:
      'Zażądano anulowania delegowanego zadania Claude Code.',
    ui_no_active_delegation:
      'Brak aktywnego delegowania Claude Code do anulowania.',
    aria_delegation_card: 'Wynik delegowania podagenta Claude Code',
    aria_cancel_delegation: 'Anuluj to delegowane zadanie Claude Code',
    aria_settings_page: 'Ustawienia podagenta Claude Code',
    diag_sessions_read_missing: 'Uprawnienie sessions.read zostało cofnięte.',
    diag_process_launch_missing:
      'Uprawnienie process.launch nie zostało przyznane na tej maszynie.',
    diag_executable_invalid:
      'Ścieżka pliku wykonywalnego musi wskazywać dozwolone claude CLI.',
    diag_grace_invalid:
      'Czas oczekiwania na zamknięcie musi mieścić się w zakresie od 500 do 30000 ms.',
    error_executable_missing: 'Nie znaleziono Claude Code CLI w {{path}}.',
    error_not_signed_in:
      'Claude Code nie jest zalogowany na tej maszynie. Zaloguj się i spróbuj ponownie.',
    error_failed:
      'Claude Code zatrzymał się przed udzieleniem odpowiedzi ({{stage}}, {{category}}).',
    error_aborted: 'Delegowane zadanie Claude Code zostało anulowane.',
    error_executor_unavailable: 'Ta sesja nie ma podłączonej maszyny.',
  },
  extSubagentCodex: {
    card_name: 'Podagent Codex',
    card_summary: 'Deleguj jedno zadanie do Codex przez jego app-server.',
    card_description:
      'Przekaż jedno samodzielne zadanie do nowego uruchomienia Codex w folderze sesji. Sesja otrzymuje z powrotem wyłącznie końcową odpowiedź lub krótką informację o błędzie. Codex korzysta z własnego logowania i ustawień.',
    help_overview:
      'Każde zadanie uruchamia się raz w efemerycznym wątku Codex. Nie ma kontynuacji ani wznawiania. Anulowanie zatrzymuje wyłącznie delegowane zadanie.',
    listing_task: 'Deleguj jedno zadanie do Codex',
    listing_example:
      'Uruchom wydzielone zadanie w efemerycznym wątku Codex i zwróć tylko końcową odpowiedź.',
    listing_cap_one_shot:
      'Jednorazowy efemeryczny wątek app-server dla każdego zadania',
    listing_cap_cancel:
      'Anulowanie zatrzymuje wyłącznie delegowane uruchomienie',
    listing_cap_isolation:
      'Brak przekazywania tokenów Rox ani dodatkowego dostępu do danych podagentowi',
    listing_first_run: 'Anuluj aktywne delegowanie do Codex',
    kw_codex: 'codex',
    kw_subagent: 'podagent',
    kw_delegate: 'deleguj',
    kw_cancel: 'anuluj',
    tool_subagent_codex_title: 'Podagent Codex',
    adapter_codex_title: 'Adapter app-server Codex CLI',
    command_cancel_delegation: 'Anuluj delegowanie do Codex',
    panel_settings: 'Podagent Codex',
    perm_sessions_read_reason:
      'Sprawdzanie dostępu do sesji wywołującej i zapisywanie pochodzenia delegacji.',
    perm_process_launch_reason:
      'Uruchamianie dozwolonego Codex CLI na Twojej maszynie dla każdego delegowanego zadania.',
    perm_agents_delegate_reason:
      'Delegowanie jednego samodzielnego zadania z bieżącej sesji agenta.',
    'setting_executable-path_label': 'Ścieżka do Codex CLI',
    'setting_executable-path_help':
      'Musi wskazywać dozwolony plik binarny codex na maszynie sesji.',
    setting_model_label: 'Model',
    setting_model_help:
      'Pozostaw puste, aby użyć natywnych ustawień modelu Codex.',
    'setting_permission-mode_label': 'Tryb zatwierdzania',
    'setting_permission-mode_help':
      'Nieinteraktywna polityka zatwierdzania przekazywana do Codex thread/start.',
    'setting_permission-mode_never':
      'Nigdy nie pytaj (zablokowane akcje kończą się błędem w Codex)',
    'setting_permission-mode_approve':
      'Pozwól Codex samodzielnie oceniać własne żądania',
    'setting_permission-mode_bypass':
      'Pomiń zatwierdzanie i piaskownicę (wymaga obejścia uprawnień na maszynie)',
    'setting_dispose-grace-ms_label': 'Czas oczekiwania na zamknięcie (ms)',
    'setting_dispose-grace-ms_help':
      'Czas oczekiwania przed wymuszonym zakończeniem anulowanego procesu Codex (500–30000).',
    ui_status_running: 'Działa',
    ui_status_completed: 'Zakończono',
    ui_status_error: 'Błąd',
    ui_status_aborted: 'Anulowano',
    ui_cancel: 'Anuluj',
    ui_cancel_requested: 'Zażądano anulowania delegowanego zadania Codex.',
    ui_no_active_delegation: 'Brak aktywnego delegowania Codex do anulowania.',
    aria_delegation_card: 'Wynik delegowania podagenta Codex',
    aria_cancel_delegation: 'Anuluj to delegowane zadanie Codex',
    aria_settings_page: 'Ustawienia podagenta Codex',
    diag_sessions_read_missing: 'Uprawnienie sessions.read zostało cofnięte.',
    diag_process_launch_missing:
      'Uprawnienie process.launch nie zostało przyznane na tej maszynie.',
    diag_executable_invalid:
      'Ścieżka pliku wykonywalnego musi wskazywać dozwolone codex CLI.',
    diag_grace_invalid:
      'Czas oczekiwania na zamknięcie musi mieścić się w zakresie od 500 do 30000 ms.',
    error_executable_missing: 'Nie znaleziono Codex CLI w {{path}}.',
    error_not_signed_in:
      'Codex nie jest zalogowany na tej maszynie. Uruchom codex login i spróbuj ponownie.',
    error_failed:
      'Codex zatrzymał się przed udzieleniem odpowiedzi ({{stage}}, {{category}}).',
    error_aborted: 'Delegowane zadanie Codex zostało anulowane.',
    error_executor_unavailable: 'Ta sesja nie ma podłączonej maszyny.',
  },
  extTeamTasks: {
    card_name: 'Zadania zespołu',
    card_summary:
      'Deleguj zadanie agentowi z presetu i śledź uruchomienie na zadaniu.',
    card_description:
      'Dodaje akcję Deleguj z gotowymi presetami, panel powiązanych uruchomień agentów na każdym zadaniu oraz akcję otwierającą wynik uruchomienia obok zadania. Jedno delegowanie uruchamia jeden przebieg.',
    listing_task: 'Deleguj zadania agentom',
    listing_first_run: 'Deleguj bieżące zadanie',
    action_delegate_task: 'Deleguj do agenta',
    action_attach_to_task: 'Dołącz do otwartego zadania',
    action_open_result_beside: 'Otwórz wynik obok',
    action_detach: 'Odłącz',
    panel_task_runs: 'Uruchomienia agentów',
    panel_empty: 'Brak uruchomień agentów dla tego zadania.',
    panel_presets: 'Presety delegowania',
    presets_empty: 'Brak presetów.',
    command_delegate_current_task: 'Deleguj bieżące zadanie do agenta',
    setting_delegation_presets_label: 'Presety delegowania',
    setting_delegation_presets_help:
      'Każdy preset wskazuje współpracownika-agenta oraz opcjonalne instrukcje. Akcja Deleguj używa pierwszego presetu.',
    setting_advance_status_label: 'Przenieś zadanie do „W toku” po delegowaniu',
    perm_tasks_read_reason:
      'Wyświetlanie zadania i powiązanych z nim uruchomień agentów.',
    perm_tasks_write_reason:
      'Zmiana statusu zadania i wiązanie uruchomień z zadaniem.',
    perm_sessions_read_reason:
      'Wyświetlanie statusu uruchomienia na żywo w zadaniu.',
    perm_sessions_start_reason:
      'Uruchamianie jednego przebiegu agenta dla delegowanego zadania.',
    status_starting: 'Uruchamianie',
    status_working: 'W pracy',
    status_idle: 'Bezczynny',
    status_completed: 'Ukończono',
    status_failed: 'Błąd',
    toast_delegated: 'Delegowano z presetem {{preset}}',
    toast_attached: 'Dołączono sesję do zadania',
    error_preset_not_found:
      'Najpierw utwórz preset delegowania w ustawieniach.',
    error_no_current_task: 'Najpierw otwórz zadanie.',
    error_session_not_attached:
      'To zadanie nie ma jeszcze żadnego uruchomienia agenta.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Odczytuj dokumenty i tabele Tencent Docs w Rox przez oficjalny serwer MCP.',
    card_description:
      'Połącz swoje konto Tencent Docs. Agent odczytuje dokumenty i tabele, które możesz otworzyć. Edycja pozostaje wyłączona, dopóki nie przełączysz trybu dostępu na odczyt i zapis.',
    listing_first_run: 'Połącz z Tencent Docs',
    account_title: 'Konto Tencent Docs',
    tool_read_table_title: 'Odczytaj tabelę Tencent Docs',
    tool_call_tool_title: 'Wywołaj narzędzie MCP Tencent Docs',
    action_connect: 'Połącz z Tencent Docs',
    action_reconnect: 'Połącz ponownie',
    action_sign_out: 'Wyloguj',
    action_retry: 'Ponów',
    action_cancel: 'Anuluj',
    action_open: 'Otwórz stronę autoryzacji',
    status_connected: 'Połączono',
    status_disconnected: 'Niepołączono',
    status_connecting: 'Łączenie',
    status_reconnect: 'Połącz ponownie',
    status_unavailable: 'Niedostępne',
    mode_read_only: 'Tylko do odczytu',
    mode_read_write: 'Odczyt i zapis',
    setting_access_mode_label: 'Tryb dostępu',
    setting_access_mode_help:
      'Tryb tylko do odczytu blokuje wszystkie narzędzia edycji, zanim jakiekolwiek żądanie API opuści Rox.',
    perm_network_reason:
      'Łączenie z oficjalnym serwerem MCP Tencent Docs pod adresem docs.qq.com.',
    perm_read_reason:
      'Odczyt dokumentów i tabel, które Twoje konto może otworzyć.',
    perm_connect_reason:
      'Logowanie do Tencent Docs przez Twoje połączenie MCP w Rox.',
    error_read_only:
      'Włączony jest tryb tylko do odczytu. Edycja została zatrzymana przed wysłaniem żądania do Tencent Docs.',
    error_unknown_tool:
      'To narzędzie nie jest sklasyfikowane jako tylko do odczytu, więc tryb tylko do odczytu je blokuje.',
    error_auth_incomplete:
      'Autoryzacja nie została ukończona. Spróbuj ponownie.',
    error_unavailable: 'Nie można obecnie połączyć się z Tencent Docs.',
    help_sign_out:
      'Wylogowanie usuwa uprawnienie zapisane w Rox. Tencent Docs nie udostępnia punktu cofania dostępu, więc usuń aplikację również w ustawieniach Tencent Docs.',
    help_browser: 'Dokończ autoryzację w przeglądarce na tym komputerze.',
  },
  extThemeCheck: {
    card_name: 'Sprawdzanie motywu',
    card_summary:
      'Podglądaj tokeny projektu Rox, powierzchnie, stany i kontrast WCAG bez zmieniania głównego motywu.',
    card_description:
      'Wyświetla semantyczne tokeny Rox, przykładowe powierzchnie oraz stany interaktywne wraz ze współczynnikami kontrastu WCAG dla każdej pary. Twoje aktywne ustawienie motywu nigdy nie jest modyfikowane; zamknięcie podglądu przywraca wszystkie oryginalne tokeny.',
    help_overview:
      'Zamknij panel podglądu lub wyłącz rozszerzenie, aby natychmiast przywrócić oryginalny motyw.',
    listing_first_run: 'Otwórz Sprawdzanie motywu',
    panel_theme_check: 'Sprawdzanie motywu',
    panel_settings: 'Sprawdzanie motywu',
    command_open_theme_check: 'Otwórz Sprawdzanie motywu',
    perm_profile_read_reason:
      'Odczyt katalogu motywów profilu w celu podglądu tokenów i obliczania kontrastu.',
    setting_threshold_label: 'Próg kontrastu',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label': 'Podgląd w całym bieżącym oknie',
    'setting_apply-preview-to-app_help':
      'Tymczasowo podglądaj tokeny w głównym elemencie okna do momentu zamknięcia panelu.',
    'setting_include-large-text_label':
      'Sprawdzaj także pary dużego tekstu (3.0:1)',
    ui_surfaces: 'Powierzchnie i stany',
    ui_token_sheet: 'Arkusz kontrastu tokenów',
    ui_problems: 'Problemy z kontrastem',
    ui_no_problems: 'Wszystkie sprawdzone pary tokenów spełniają próg',
    ui_low_contrast: 'Niski kontrast: {{ratio}} z wymaganych {{threshold}}',
    ui_close_preview: 'Zamknij podgląd',
    error_theme_invalid:
      'Ten motyw nie przeszedł walidacji ThemeV3 i nie można go podejrzeć.',
    error_color_unparsed: 'Nie udało się przetworzyć tej wartości koloru.',
    error_owner_conflict: 'Inna sesja podglądu używa obecnie podglądu okna.',
    diag_preview_stuck:
      'Aktywny podgląd pozostał otwarty i można go bezpiecznie przywrócić.',
  },
  extVoiceInput: {
    card_name: 'Wprowadzanie głosowe',
    card_summary:
      'Dyktuj do dowolnego szkicu z rozpoznawaniem lokalnym lub za zgodą przez transkrypcję w chmurze Rox.',
    card_description:
      'Dodaje wybór dostawcy (lokalny rozpoznawacz na komputerze lub chmura Rox /dictation/transcribe), wybór mikrofonu oraz transkrypcję pliku audio do aktywnego szkicu. Bez Twojej zgody mikrofon pozostaje wyłączony, a żaden dźwięk nie opuszcza Twojego urządzenia.',
    help_overview:
      'Dostawca jest wybierany przed rozpoczęciem nagrywania i nigdy nie przełącza się po cichu na chmurę w razie błędu rozpoznawania lokalnego.',
    listing_first_run: 'Przepisz plik audio do szkicu',
    panel_settings: 'Wprowadzanie głosowe',
    command_transcribe_file: 'Przepisz plik audio do szkicu',
    action_dictate: 'Dyktuj do szkicu',
    adapter_local_recognizer: 'Lokalny rozpoznawacz mowy',
    perm_files_read_reason:
      'Odczyt wybranego przez Ciebie pliku audio w celu transkrypcji.',
    perm_network_connect_reason:
      'Wysyłanie dźwięku do /dictation/transcribe wyłącznie za Twoją wyraźną zgodą na chmurę.',
    perm_connections_use_reason:
      'Korzystanie z zatwierdzonego punktu końcowego dyktowania w chmurze Rox.',
    perm_profile_read_reason:
      'Odczyt preferencji wprowadzania głosowego w profilu.',
    setting_provider_label: 'Dostawca rozpoznawania',
    setting_language_label: 'Język (ISO 639-1 lub auto)',
    setting_device_label: 'Urządzenie mikrofonu',
    setting_cloud_consent_label:
      'Zezwól na przesyłanie dźwięku do chmury Rox (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Domyślnie wyłączone. Bez zgody dźwięk nigdy nie opuszcza Twojego urządzenia.',
    provider_auto: 'Automatycznie (najpierw lokalnie)',
    provider_local: 'Na tym komputerze',
    provider_cloud: 'Chmura Rox',
    error_permission_microphone:
      'Dostęp do mikrofonu jest wyłączony. Zezwól na niego, aby dyktować.',
    error_permission_upload:
      'Przesyłanie dźwięku do chmury jest wyłączone. Udziel zgody lub przełącz się na rozpoznawanie lokalne.',
    error_recording_too_long: 'Nagranie przekracza limit 299 sekund.',
    error_recording_too_large: 'Nagranie przekracza limit 8 MiB.',
    error_model_missing: 'Lokalny model mowy nie jest jeszcze przygotowany.',
    diag_no_provider_ready:
      'Nie włączono ani modelu lokalnego, ani zatwierdzonego przesyłania do chmury.',
    ui_transcript_inserted: 'Wstawiono transkrypcję do szkicu',
  },
  extWorkCost: {
    card_name: 'Koszt pracy',
    card_summary: 'Koszt kroku, całej sesji oraz jej zadań podrzędnych.',
    card_description:
      'Pokazuje koszt każdego kroku sesji agenta, sumę sesji oraz sumę wraz z zadaniami podrzędnymi. Każda kwota podaje wersję cennika i walutę oraz wyodrębnia tokeny z pamięci podręcznej. Współdzielone zadanie podrzędne jest liczone raz. Modele bez znanej ceny są wyraźnie oznaczone jako bez wyceny.',
    help_overview:
      'Kwoty pochodzą wyłącznie z zapisów użycia i obowiązującego cennika Rox. Nie stanowią faktury.',
    listing_first_run: 'Otwórz koszt pracy',
    panel_cost: 'Koszt pracy',
    panel_settings: 'Koszt pracy',
    action_show_cost: 'Pokaż koszt pracy',
    tool_cost_status_title: 'Sprawdź koszt pracy sesji',
    perm_sessions_read_reason:
      'Odczyt zapisów użycia Twojej sesji agenta, obowiązującej wersji cennika i powiązań z sesjami podrzędnymi.',
    perm_profile_read_reason:
      'Odczyt metadanych cennika profilu oraz preferencji wyświetlanej waluty.',
    'setting_show-chip_label': 'Pokazuj znacznik kosztu',
    'setting_chip-shows_label': 'Znacznik pokazuje',
    'setting_chip-shows_total_step': 'Sumę i ostatni krok',
    'setting_chip-shows_total': 'Tylko sumę',
    'setting_display-currency_label': 'Wyświetlana waluta',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Kurs wymiany na USD (ręczny)',
    'setting_session-budget-usd_label': 'Budżet sesji (USD)',
    'setting_budget-includes-children_label':
      'Wliczaj zadania podrzędne do budżetu',
    'setting_budget-alerts_label': 'Alerty budżetowe przy 80% i 100%',
    'setting_show-cache-split_label':
      'Pokazuj podział kosztu tokenów z pamięci podręcznej',
    label_unpriced: 'Cena nieznana',
    label_partial: 'Częściowo: niektóre wywołania nie mają ceny',
    label_tariff_version: 'Wersja cennika {{version}}',
    label_session_total: 'Sesja: {{amount}} {{currency}}',
    label_family_total: 'Z podrzędnymi: {{amount}} {{currency}}',
    label_cache_split:
      'Pamięć podręczna odczyt {{read}} / zapis {{write}} {{currency}}',
    error_permission_denied: 'Dostęp do zapisów użycia nie został przyznany.',
    error_pricing_unavailable:
      'Nie udało się odczytać cennika. Wyświetlane są tokeny bez kosztu.',
  },
  extWorkProgress: {
    card_name: 'Postęp pracy',
    card_summary: 'Drzewo zadań i raporty okresowe dla pracy agentów.',
    card_description:
      'Pokazuje, nad czym agent pracuje i co już ukończył. Drzewo zadań i pasek postępu śledzą sesję. Raporty okresowe zapisują, co zmieniło się w każdym przedziale czasu.',
    help_overview:
      'Agent publikuje swoje drzewo zadań narzędziem i w trakcie pracy oznacza zadania jako ukończone. Plan sesji agenta kodującego pojawia się w tym samym drzewie. Raporty są wyłączone, dopóki nie włączysz modułu Raporty.',
    listing_first_run: 'Otwórz panel postępu',
    part_reports: 'Raporty okresowe',
    panel_progress: 'Postęp',
    panel_settings: 'Postęp pracy',
    command_open_panel: 'Otwórz postęp pracy',
    tool_progress_plan_title: 'Opublikuj drzewo zadań',
    tool_progress_update_title: 'Zaktualizuj status zadania',
    tool_progress_read_title: 'Odczytaj drzewo zadań',
    perm_sessions_read_reason:
      'Sprawdzanie, czy możesz otworzyć sesję, oraz odczyt jej planu.',
    perm_model_call_reason:
      'Tworzenie krótkiego raportu za każdy okres przy użyciu modelu sesji. Koszt obciąża właściciela sesji. Używane tylko przy włączonych Raportach okresowych.',
    'setting_report-intervals_label': 'Interwały raportów (minuty)',
    'setting_report-intervals_help':
      'Od jednej do pięciu wartości rosnąco, od 15 do 10080.',
    'setting_max-tasks_label': 'Zadania na sesję',
    'setting_max-tasks_help':
      'Górny limit zadań w drzewie jednej sesji, od 1 do 1000.',
    'setting_auto-open_label': 'Otwieraj panel, gdy sesja otrzyma drzewo zadań',
    ui_empty: 'Brak drzewa zadań dla tej sesji',
    ui_progress: 'Ukończono {{done}} z {{total}}',
    ui_percent: '{{percent}}%',
    ui_reports: 'Raporty',
    ui_no_reports: 'Brak raportów',
    ui_report_period: '{{level}}: od {{start}} do {{end}}',
    ui_status_pending: 'Oczekuje',
    ui_status_active: 'W toku',
    ui_status_done: 'Gotowe',
    ui_status_blocked: 'Zablokowane',
    ui_status_retired: 'Wycofane',
    ui_intervals_invalid:
      'Użyj od jednej do pięciu wartości rosnąco z zakresu od 15 do 10080',
    ui_save: 'Zapisz',
    ui_saved: 'Zapisano',
    ui_open_session_first: 'Otwórz sesję agenta, aby zobaczyć jej postęp',
    error_not_found: 'Nie znaleziono sesji lub nie masz do niej dostępu',
    error_permission_denied: 'Rozszerzenie nie ma uprawnienia do tej operacji',
  },
  extWorkspaceEditor: {
    card_name: 'Edytor przestrzeni roboczej',
    card_summary:
      'Drzewo plików, wyszukiwanie, karty i bezpieczny zapis dla kopii roboczej sesji.',
    card_description:
      'Otwórz kopię roboczą stojącą za sesją agenta. Przeglądaj drzewo plików, wyszukuj tekst w plikach, trzymaj pliki w kartach i edytuj je. Zapis sprawdza rewizję pliku i zatrzymuje się, jeśli ktoś inny zmienił plik.',
    help_revision: 'Każdy zapis porównuje plik z wcześniej otwartą wersją.',
    listing_first_run: 'Szukaj w plikach przestrzeni roboczej',
    panel_workspace_files: 'Pliki przestrzeni roboczej',
    panel_workspace_browser: 'Przeglądarka przestrzeni roboczej',
    panel_settings: 'Ustawienia Edytora przestrzeni roboczej',
    command_search_in_files: 'Szukaj w plikach przestrzeni roboczej',
    command_go_to_file: 'Przejdź do pliku przestrzeni roboczej',
    action_open_in_editor: 'Otwórz w edytorze',
    action_save: 'Zapisz',
    tool_workspace_files_title: 'Pliki przestrzeni roboczej',
    adapter_workspace_files: 'Adapter wykonawcy Plików przestrzeni roboczej',
    perm_sessions_read_reason:
      'Identyfikacja aktywnej sesji i jej kopii roboczej.',
    perm_files_read_reason:
      'Wyświetlanie drzewa plików przestrzeni roboczej sesji, otwieranie plików i przeszukiwanie ich treści.',
    perm_files_write_reason:
      'Zapisywanie pliku w przestrzeni roboczej sesji, gdy jego rewizja nadal się zgadza.',
    'setting_excluded-directories_label': 'Wykluczone katalogi',
    'setting_show-hidden_label': 'Pokazuj pliki z kropką',
    label_editor_buffer: 'Zawartość pliku',
    state_no_open_file:
      'Wybierz plik z drzewa przestrzeni roboczej, aby go otworzyć.',
    conflict_title: 'Plik zmienił się na dysku',
    conflict_body: 'Ktoś zmienił ten plik po jego otwarciu.',
    conflict_reload: 'Przeładuj',
    conflict_overwrite: 'Nadpisz',
    error_path_escape: 'Ta ścieżka wykracza poza przestrzeń roboczą.',
    error_too_large:
      'Pliki powyżej 4 MB otwierają się w trybie tylko do odczytu.',
    error_search_truncated:
      'Wyszukiwanie zatrzymało się przy 2000 trafieniach.',
    error_regex_timeout:
      'Ten wzorzec wykonywał się zbyt długo i został zatrzymany.',
  },
  extensionHost: {
    off: 'To rozszerzenie jest wyłączone',
    failed: 'Awaria rozszerzenia',
    textVersionShow: 'Pokaż wersję tekstową',
    textVersionHide: 'Ukryj wersję tekstową',
  },
  extensions: {
    title: 'Rozszerzenia',
    tabBrowse: 'Przeglądaj',
    tabInstalled: 'Zainstalowane',
    tabUpdates: 'Aktualizacje',
    tabProfiles: 'Profile',
    tabsLabel: 'Sekcje Rozszerzeń',
    back: 'Wstecz',
    searchPlaceholder: 'Szukaj według nazwy lub zadania',
    searchLabel: 'Szukaj rozszerzeń',
    collectionsLabel: 'Kolekcje',
    collectionAll: 'Wszystkie rozszerzenia',
    collectionAgents: 'Praca z agentami',
    collectionDocsAndTasks: 'Dokumenty i zadania',
    collectionDevAndDiagnostics: 'Programowanie i diagnostyka',
    resultsCount: {
      one: '{{count}} rozszerzenie',
      few: '{{count}} rozszerzenia',
      many: '{{count}} rozszerzeń',
      other: '{{count}} rozszerzenia',
    },
    cardActions: 'Akcje dla {{name}}',
    stateRevoked: 'Cofnięto',
    stateNoAccess: 'Brak dostępu',
    stateUnsupported: 'Nieobsługiwane na tym urządzeniu',
    stateNotInstalled: 'Niezainstalowane',
    stateFaulty: 'Nie działa',
    stateRestartPending: 'Wymagane ponowne uruchomienie',
    stateNeedsConnection: 'Wymaga połączenia',
    stateUpdateAvailable: 'Dostępna aktualizacja',
    stateInstalledOff: 'Wyłączone',
    stateActive: 'Aktywne',
    install: 'Zainstaluj',
    installNamed: 'Zainstaluj {{name}}',
    enable: 'Włącz',
    enableNamed: 'Włącz {{name}}',
    disable: 'Wyłącz',
    enabledToggle: 'Rozszerzenie {{name}} jest włączone w tym profilu',
    connect: 'Połącz',
    connectNamed: 'Połącz {{name}}',
    update: 'Aktualizuj',
    updateNamed: 'Aktualizuj {{name}}',
    restart: 'Uruchom ponownie Rox',
    open: 'Otwórz',
    openNamed: 'Otwórz {{name}}',
    remove: 'Usuń',
    removeNamed: 'Usuń {{name}}',
    rollback: 'Przywróć poprzednią wersję',
    rollbackTo: 'Przywróć wersję {{version}}',
    recheck: 'Sprawdź ponownie',
    recheckNamed: 'Sprawdź ponownie {{name}}',
    retry: 'Ponów',
    cancel: 'Anuluj',
    close: 'Zamknij',
    requestAccess: 'Poproś administratora o dostęp',
    sectionWhat: 'Co robi',
    task: 'Zadanie, które rozwiązuje',
    example: 'Przykład',
    sectionCapabilities: 'Możliwości i ograniczenia platform',
    platformsCaption: 'Gdzie działa',
    columnPlatform: 'Platforma',
    columnSupport: 'Obsługa',
    supportFull: 'Działa w pełni',
    supportPartial: 'Działa z ograniczeniami',
    supportNone: 'Nie działa',
    platformWeb: 'Przeglądarka',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Uprawnienia',
    sectionSettings: 'Ustawienia',
    permissionsHint:
      'Uprawnienia pozwalają rozszerzeniu działać w granicach Twoich praw. Nigdy nie otrzymuje praw, których nie masz.',
    permissionReason: 'Dlaczego: {{reason}}',
    permissionScope: 'Zakres: {{scope}}',
    permissionRequired: 'Wymagane',
    permissionOptional: 'Opcjonalne',
    permissionGranted: 'Przyznano',
    permissionNotGranted: 'Nie przyznano',
    permissionRevoked: 'Cofnięto',
    permissionDenied: 'Odmówiono',
    permissionPending: 'Oczekuje na zgodę',
    permissionRevoke: 'Cofnij',
    permissionRevokeNamed: 'Cofnij „{{permission}}” rozszerzeniu {{name}}',
    noPermissions: 'Nie wymaga uprawnień',
    sectionDependencies: 'Zależności i połączenia',
    noDependencies: 'Brak zależności i połączeń',
    connectionRequired: '{{name}}: wymagane połączenie',
    dependencyOptional: '{{name}} (opcjonalne)',
    sectionVersions: 'Wersje i zmiany',
    versionCurrent: 'Zainstalowana',
    versionRevoked: 'Cofnięta',
    firstRelease: 'Pierwsze wydanie',
    publishedOn: 'Opublikowano {{date}}',
    sectionSource: 'Źródło',
    publisher: 'Wydawca adaptacji',
    publisherVerified: 'Zweryfikowany wydawca',
    origin: 'Na podstawie',
    originCleanRoom: 'Napisane na podstawie opisu funkcjonalnego',
    originOriginal: 'Napisane dla Rox',
    license: 'Licencja',
    version: 'Wersja',
    contentHash: 'Skrót wydania',
    signatureVerified: 'Podpis zweryfikowany',
    signatureUnverified:
      'Podpis niezweryfikowany. Instalacja jest zablokowana.',
    sectionHealth: 'Status i diagnostyka',
    healthOk: 'Działa',
    healthDegraded: 'Działa z problemami',
    healthFailed: 'Nie działa',
    healthLastCheck: 'Ostatnie sprawdzenie: {{time}}',
    healthErrorCode: 'Kod błędu {{code}}',
    lastOperation: 'Ostatnia operacja {{id}}: {{status}}',
    unsupportedBanner:
      'To rozszerzenie nie działa na tym urządzeniu: {{reason}}',
    unsupportedNoReason: 'To rozszerzenie nie działa na tym urządzeniu.',
    revokedBanner: 'To wydanie zostało cofnięte: {{reason}}',
    policyBlocked: 'Twoja organizacja nie zezwala na to rozszerzenie',
    planInstallTitle: 'Zainstaluj {{name}} w profilu {{profile}}',
    planEnableTitle: 'Włącz {{name}} w profilu {{profile}}',
    planDisableTitle: 'Wyłącz {{name}} w profilu {{profile}}',
    planUpdateTitle: 'Aktualizuj {{name}} w profilu {{profile}}',
    planRollbackTitle: 'Przywróć poprzednią wersję {{name}}',
    planRemoveTitle: 'Usuń {{name}} z profilu {{profile}}',
    planLoading: 'Przygotowywanie planu zmian…',
    planNewDependencies: 'Zainstaluje również',
    planPermissionsAdded: 'Nowe uprawnienia',
    planPermissionsRemoved: 'Uprawnienia już nieużywane',
    planWidens: 'Szersze uprawnienia. Wymagana jest ponowna Twoja zgoda.',
    planConsent: 'Zezwalam na te uprawnienia w profilu {{profile}}',
    planAffectsSessions: 'Dotyczy każdej sesji w tym profilu',
    planAffectsAgents: {
      one: '{{count}} agent korzysta z tego profilu',
      few: '{{count}} agentów korzysta z tego profilu',
      many: '{{count}} agentów korzysta z tego profilu',
      other: '{{count}} agenta korzysta z tego profilu',
    },
    planRestartRequired: 'Rox musi uruchomić się ponownie, aby dokończyć',
    planNoRestart: 'Ponowne uruchomienie nie jest wymagane',
    planDataKept:
      'Twoje dokumenty, sesje i układ pozostają bez zmian. Dane rozszerzenia usuwa się wyłącznie osobną akcją.',
    planBlocked: 'Nie można zastosować tej zmiany: {{reason}}',
    confirmInstall: 'Zainstaluj',
    confirmEnable: 'Włącz',
    confirmDisable: 'Wyłącz',
    confirmUpdate: 'Aktualizuj',
    confirmRollback: 'Przywróć',
    confirmRemove: 'Usuń',
    progressApplying: 'Stosowanie zmiany…',
    resultInstalled: 'Zainstalowano {{name}}',
    resultEnabled: 'Włączono {{name}}',
    resultDisabled: 'Wyłączono {{name}}. Nie odbiera już zdarzeń.',
    resultUpdated: 'Zaktualizowano {{name}} do wersji {{version}}',
    resultRolledBack: 'Przywrócono {{name}} do wersji {{version}}',
    resultRemoved:
      'Usunięto {{name}}. Jego dane pozostają, dopóki ich nie skasujesz.',
    resultRestartPending: 'Zapisano. Uruchom ponownie Rox, aby dokończyć.',
    resultRestored: 'Zmiana nie powiodła się. Przywrócono wersję {{version}}.',
    resultFailed: 'Zmiana nie powiodła się: {{reason}}',
    resultRefused: 'Zmiana została odrzucona: {{reason}}',
    resultCancelled: 'Zmiana została anulowana',
    resultUnknown: 'Wynik jest nieznany. Usługa nie odpowiedziała.',
    checkStatus: 'Sprawdź status',
    confirmRevokeTitle: 'Cofnąć to uprawnienie?',
    confirmRevokeBody:
      'Rozszerzenie {{name}} natychmiast utraci ten dostęp. Funkcje, które go wymagają, przestaną działać.',
    revokeDone: 'Uprawnienie cofnięte. Nowe żądania są odrzucane.',
    revokeFailed: 'Nie udało się cofnąć uprawnienia: {{reason}}',
    profileLabel: 'Profil',
    profileInUse: 'Używany przez Twoje sesje',
    profilePersonal: 'Osobisty',
    profileTeam: 'Zespołowy',
    profileExtensionsCount: {
      one: '{{count}} włączone rozszerzenie',
      few: '{{count}} włączone rozszerzenia',
      many: '{{count}} włączonych rozszerzeń',
      other: '{{count}} włączonego rozszerzenia',
    },
    profileManage: 'Zarządzaj tym profilem',
    profilesEmpty: 'Brak profili',
    loading: 'Ładowanie rozszerzeń…',
    emptyBrowseTitle: 'Katalog jest pusty',
    emptyInstalledTitle: 'Brak rozszerzeń w tym profilu',
    emptyInstalledBody: 'Przejrzyj katalog, aby coś dodać.',
    emptyUpdatesTitle: 'Wszystko jest aktualne',
    emptySearchTitle: 'Brak rozszerzeń pasujących do „{{query}}”',
    loadFailed: 'Nie udało się załadować katalogu.',
    refreshFailed:
      'Nie udało się odświeżyć. Wyświetlane są wcześniejsze wyniki.',
    detailLoadFailed: 'Nie udało się załadować tego rozszerzenia.',
    detailNotFound: 'Tego rozszerzenia nie ma w katalogu',
    error_forbidden: 'Nie masz uprawnień do zmiany tego profilu',
    error_not_found: 'Nie znaleziono',
    error_policy_denied: 'Twoja organizacja na to nie zezwala',
    error_consent_missing: 'Brak zgody lub plan uległ zmianie',
    error_program_cannot_consent: 'Zgodę może wyrazić wyłącznie człowiek',
    error_plan_stale: 'Profil uległ zmianie. Przejrzyj plan ponownie.',
    error_plan_expired: 'Plan wygasł. Przejrzyj go ponownie.',
    error_release_revoked: 'To wydanie zostało cofnięte',
    error_release_not_bundled:
      'Ta wersja nie znajduje się w tej kompilacji Rox',
    error_platform_unsupported: 'Nieobsługiwane na tym urządzeniu',
    error_rox_too_old: 'Wymaga nowszej wersji Rox',
    error_has_dependents: 'Inne rozszerzenia od niego zależą',
    error_no_previous_version: 'Brak poprzedniej wersji do przywrócenia',
    error_operation_in_progress: 'Trwa już inna zmiana. Spróbuj za chwilę.',
    error_not_installed: 'Niezainstalowane w tym profilu',
    error_unknown_package: 'Nieznane rozszerzenie',
    error_activation_failed: 'Rozszerzenie nie uruchomiło się',
    error_health_check_failed: 'Sprawdzenie kondycji nie powiodło się',
    error_restore_failed: 'Nie udało się przywrócić poprzedniej wersji',
    error_idempotency_key_reused:
      'To żądanie zostało już użyte do innej zmiany',
    error_unreachable: 'Brak odpowiedzi z Rox',
    error_invalid_response: 'Nieoczekiwana odpowiedź z Rox',
    error_unknown: 'Coś poszło nie tak',
  },
} as const;
