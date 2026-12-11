// Localized extension namespaces for `de` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Erweiterungen',
  persistListFilters: 'Listenfilter beibehalten',
  persistListFiltersDescription:
    'Listenfilter und den zuletzt gewählten Tab nach dem Neuladen auf diesem Gerät beibehalten.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Diagramm von {{series}}',
    choiceReadOnly: 'Antworten Sie in Ihrer Nachricht.',
    choiceSend: 'Senden',
    choiceSending: 'Wird gesendet…',
    choiceSent: 'Gesendet',
    choiceTooLate: 'Der Agent wartet nicht mehr auf diese Antwort.',
    choiceFailed: 'Konnte nicht gesendet werden. Versuchen Sie es erneut.',
    textVersionShow: 'Textversion anzeigen',
    textVersionHide: 'Textversion ausblenden',
  },
  extActionReview: {
    card_name: 'Aktionsprüfung',
    card_summary: 'Risikoempfehlung eines Modells vor einem Tool-Aufruf.',
    card_description:
      'Bevor ein Agent ein Tool ausführt, vergleicht ein Modell den Aufruf mit Ihrer Anfrage und bewertet das Risiko. Ein riskanter Aufruf wartet auf Ihre Bestätigung. Die Host-Richtlinie entscheidet immer: Eine positive Empfehlung schaltet niemals eine verbotene Aktion frei.',
    help_overview:
      'Jede Prüfung sendet eine zusätzliche Modellanfrage. Host-Regeln haben immer Vorrang vor dem Prüfer: Ein verbotener Schreibvorgang bleibt blockiert, selbst wenn das Modell „Zulassen“ empfiehlt.',
    listing_task: 'Riskante Tool-Aufrufe vor der Ausführung prüfen',
    listing_example:
      'Riskante Schreibvorgänge zur Bestätigung durch die Eigentümerin oder den Eigentümer anhalten und dabei garantieren, dass Ablehnungen durch Host-Richtlinien niemals umgangen werden können.',
    listing_cap_advise:
      'Beratende Risikoeinstufung (niedrig, mittel, hoch) vor der Tool-Ausführung',
    listing_cap_hold:
      'Optionales Anhalten wandelt riskante Aufrufe in eine Bestätigungsabfrage um',
    listing_cap_host_wins:
      'Host-Richtlinie gewinnt immer: Eine Modellfreigabe umgeht niemals eine Host-Ablehnung',
    listing_first_run: 'Aktionsprüfungs-Panel öffnen',
    kw_review: 'Prüfung',
    kw_safety: 'Sicherheit',
    kw_approval: 'Genehmigung',
    tool_review_status_title: 'Status der Aktionsprüfung',
    panel_review: 'Aktionsprüfung',
    panel_settings: 'Aktionsprüfung',
    perm_sessions_read_reason:
      'Ausstehende Tool-Aufrufe und Sitzungskontext zur Risikobewertung prüfen.',
    perm_model_call_reason:
      'Vor der Tool-Ausführung ein Modell um eine beratende Risikoempfehlung bitten.',
    setting_mode_label: 'Vorgehen bei riskantem Aufruf',
    setting_mode_help:
      'Wählen Sie, ob eine Ablehnungsempfehlung nur einen Hinweis anzeigt oder den Aufruf zur Bestätigung anhält.',
    setting_mode_recommend: 'Nur Empfehlung anzeigen',
    setting_mode_hold: 'Empfehlung anzeigen und mich fragen',
    'setting_reviewed-tools_label': 'Zu prüfende Tools',
    'setting_reviewed-tools_help':
      'Prüfungen auf schreibende/externe Aufrufe beschränken oder jeden Tool-Aufruf prüfen.',
    'setting_reviewed-tools_write': 'Nur schreibende und externe Tools',
    'setting_reviewed-tools_all': 'Alle Tool-Aufrufe',
    'setting_fail-closed_label': 'Bei Prüferfehler nachfragen',
    'setting_fail-closed_help':
      'Wenn aktiviert, halten fehlerhafte oder abgelaufene Prüferantworten den Aufruf zur Bestätigung an.',
    ui_no_reviews: 'Noch keine geprüften Tool-Aufrufe in dieser Sitzung.',
    ui_host_wins_note:
      'Host-Sicherheitsregeln gelten immer. Eine Modellfreigabe schaltet niemals eine verbotene Aktion frei.',
    ui_effective_run: 'Zugelassen',
    ui_effective_prompt: 'Zur Bestätigung angehalten',
    ui_effective_refuse: 'Durch Host-Richtlinie blockiert',
    aria_review_card: 'Zusammenfassung des Urteils der Aktionsprüfung',
    aria_review_panel: 'Seitenpanel der Aktionsprüfung',
    aria_settings_page: 'Einstellungen für Aktionsprüfung',
    diag_sessions_read_missing:
      'Die Berechtigung sessions.read wurde widerrufen.',
    diag_model_call_missing:
      'Die Berechtigung model.call wurde widerrufen; die Aktionsprüfung kann Aufrufe nicht bewerten.',
    error_failed:
      'Die Prüfung wurde nicht abgeschlossen. Der Aufruf wartet auf Ihre Bestätigung.',
    error_denied: 'Die Prüfung hat von diesem Aufruf abgeraten: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Aktivitätsboard',
    card_summary:
      'Laufende Arbeiten projektübergreifend im Blick, mit Executor-Status, Abschluss und Datenaktualität.',
    card_description:
      'Sehen Sie Agentenarbeit über alle Ihre Projekte hinweg auf einem Board. Jede Karte zeigt Sitzungsstatus, Laufzeitzustand, Punkte mit Handlungsbedarf und Abschlussergebnisse. Fällt die Datenquelle aus, zeigen Karten deutlich an, wann sie zuletzt bestätigt wurden, ohne falschen Erfolg vorzutäuschen.',
    help_overview:
      'Eine veraltete Karte zeigt den zuletzt bestätigten Zustand vor dem Quellenverlust. Nach dem Wiederverbinden wird jede Sitzung ohne Duplikate abgeglichen.',
    listing_first_run: 'Aktivitätsboard öffnen',
    panel_board: 'Aktivitätsboard',
    panel_session_board: 'Sitzungsaktivität',
    panel_settings: 'Aktivitätsboard',
    action_dismiss_attention: 'Hinweis schließen',
    command_open_board: 'Aktivitätsboard öffnen',
    keyword_board: 'Board',
    keyword_status: 'Status',
    tool_show_title: 'Snapshot des Aktivitätsboards anzeigen',
    perm_sessions_read_reason:
      'Status und Abschlussergebnisse von Sitzungen lesen, die Sie ansehen dürfen.',
    perm_tasks_read_reason:
      'Verknüpfte Aufgaben und Projektgruppierungen für aktive Sitzungen lesen.',
    perm_profile_read_reason:
      'Zustand der Executor-Laufzeitumgebung für Sitzungen in Ihrem Profil lesen.',
    'setting_stale-after-seconds_label':
      'Daten als veraltet markieren nach (Sekunden)',
    'setting_stale-after-seconds_help':
      'Sekunden ohne Quellenbestätigung, bevor Karten als veraltet angezeigt werden (15 bis 900).',
    'setting_group-by_label': 'Gruppieren nach',
    'setting_group-by_project': 'Projekt',
    'setting_group-by_executor': 'Executor',
    'setting_group-by_status': 'Status',
    'setting_recent-completed-limit_label': 'Kürzlich abgeschlossene Karten',
    'setting_show-offline-executors_label':
      'Offline-Executoren auf Karten anzeigen',
    column_working: 'In Arbeit',
    column_attention: 'Handlungsbedarf',
    column_completed: 'Abgeschlossen',
    column_failed: 'Fehlgeschlagen',
    freshness_live: 'Live',
    freshness_stale: 'Veraltet seit {{time}}',
    freshness_recovering: 'Wird aktualisiert',
    executor_connected: 'Verbunden',
    executor_offline: 'Offline',
    executor_reconnecting: 'Verbindung wird wiederhergestellt',
    ui_empty: 'Keine aktiven oder kürzlichen Agentensitzungen.',
    error_source_lost:
      'Verbindung verloren. Zuletzt bestätigter Zustand wird angezeigt.',
    error_permission_denied:
      'Die Erweiterung hat keine Berechtigung zum Lesen von Sitzungen.',
  },
  extAgentBrowser: {
    card_name: 'Agenten-Browser',
    card_summary:
      'Einen Agenten einen isolierten Browser steuern lassen und eine Live-Vorschau in der Unterhaltung anzeigen.',
    card_description:
      'Der Agent öffnet einen isolierten Browser auf einer von Ihnen gewählten Laufzeitumgebung, führt Seitenaktionen aus, erstellt Screenshots und zeigt eine Live-Vorschaukarte an. Sie können jederzeit die Steuerung übernehmen oder widerrufen. Sitzungen werden nach 30 Minuten Inaktivität geschlossen.',
    help_overview:
      'Bitten Sie den Agenten, eine zugelassene Seite zu öffnen. In der Unterhaltung erscheint eine Live-Vorschaukarte mit den Aktionen „Übernehmen“ und „Steuerung widerrufen“.',
    listing_first_run: 'Alle aktiven Browsersitzungen widerrufen',
    tool_open_title: 'Isolierten Browser öffnen',
    tool_run_title: 'Browseraktion ausführen',
    tool_preview_title: 'Vorschaubild aufnehmen',
    tool_close_title: 'Browsersitzung schließen',
    action_revoke: 'Steuerung widerrufen',
    action_take_over: 'Übernehmen',
    command_revoke_all: 'Gesamte Browsersteuerung widerrufen',
    panel_settings: 'Agenten-Browser',
    adapter_browser_host: 'Executor für isolierten Browser',
    perm_sessions_read_reason:
      'Jede Browsersitzung an ihre zugehörige Agentensitzung binden.',
    perm_computer_control_reason:
      'Einen isolierten Browser auf der ausgewählten Laufzeitumgebung starten und steuern.',
    perm_process_launch_reason:
      'Den isolierten Chromium-Prozess auf der ausgewählten Laufzeitumgebung starten.',
    perm_network_connect_reason: 'Nur die von Ihnen zugelassenen Hosts öffnen.',
    perm_files_write_reason:
      'Temporäre Screenshots speichern, bis die Browsersitzung geschlossen wird.',
    setting_allowed_hosts_label: 'Zugelassene Hosts',
    setting_allowed_hosts_help:
      'Kommagetrennte Hostnamen, die der Browser besuchen darf (zum Beispiel 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Inaktivitäts-Zeitlimit (Minuten)',
    setting_run_timeout_label: 'Aktions-Zeitlimit (Sekunden)',
    setting_preview_enabled_label: 'Live-Vorschaubilder im Chat anzeigen',
    state_live: 'Live',
    state_ended: 'Beendet',
    state_revoked: 'Widerrufen',
    state_unavailable: 'Nicht verfügbar',
    ui_frame_sequence: 'Bild #{{seq}}',
    ui_no_frame: 'Vorschaubild nicht verfügbar',
    ui_revoked_notice:
      'Die Steuerung wurde widerrufen. Es werden keine weiteren Browseraktionen ausgeführt.',
    ui_takeover_notice: 'Sie haben diese Browsersitzung übernommen.',
    diag_missing_control:
      'Die Berechtigung zur Browsersteuerung ist nicht erteilt.',
    diag_missing_hosts: 'Es sind keine zugelassenen Hosts konfiguriert.',
    error_control_revoked:
      'Die Steuerung wurde widerrufen. Öffnen Sie eine neue Sitzung, um fortzufahren.',
    error_host_not_allowed: 'Dieser Host steht nicht auf der Zulassungsliste.',
    error_browser_missing:
      'Auf dieser Laufzeitumgebung wurde kein Chromium-Browser gefunden.',
    error_session_not_owned:
      'Diese Browsersitzung gehört zu einer anderen Agentensitzung.',
  },
  extAgentGraph: {
    card_name: 'Agentengraph',
    card_summary:
      'Live-Übersicht über Aufgaben, Sitzungen, Tool-Aufrufe und Subagenten.',
    card_description:
      'Zeigt Live-Verknüpfungen zwischen Aufgaben, Sitzungen, Tool-Aufrufen und Subagenten. Öffnen Sie einen beliebigen Knoten, um zu seiner Quelle zu springen. Sitzungen und Zweige, die Sie nicht öffnen dürfen, werden niemals angezeigt.',
    help_overview:
      'Öffnen Sie den Agentengraphen neben einer Aufgabe oder Sitzung, um Subagenten und Tool-Läufe live zu verfolgen. Klicken Sie auf einen Knoten, um Details anzuzeigen und zur Quelle zu springen.',
    listing_task:
      'Verfolgen Sie in Echtzeit, wie Aufgaben, Agentensitzungen, Tool-Aufrufe und Subagenten zusammenhängen.',
    listing_example:
      'Öffnen Sie einen Aufgabenlauf, um seine Sitzung, Tool-Aufrufe und delegierte Subagenten-Läufe in einem Baum zu sehen.',
    listing_first_run: 'Agentengraph öffnen',
    cap_live_graph:
      'Live-Graph für Aufgaben, Sitzungen, Tool-Aufrufe und Subagenten',
    cap_jump_source: 'Von jedem Knoten zur Quellsitzung oder -aufgabe springen',
    cap_visibility_filter:
      'Strenge Sichtbarkeitsfilterung für private Sitzungen und Zweige',
    keyword_graph: 'Graph',
    keyword_subagents: 'Subagenten',
    keyword_lineage: 'Verlauf',
    panel_graph: 'Agentengraph',
    panel_overview: 'Agentengraph-Übersicht',
    panel_settings: 'Agentengraph',
    action_open_graph: 'Im Agentengraphen öffnen',
    action_open_source: 'Quelle öffnen',
    command_open_graph: 'Agentengraph öffnen',
    perm_sessions_read_reason:
      'Sichtbare Sitzungen, Tool-Aufrufe und Subagenten lesen, um den Graphen zu zeichnen.',
    perm_tasks_read_reason:
      'Anzeigen, welche Aufgabe eine Sitzung gestartet hat.',
    'setting_window-hours_label': 'Übersichtszeitraum (Stunden)',
    'setting_window-hours_help':
      'Wie viele Stunden an kürzlichen Sitzungen in die Übersicht einbezogen werden (1 bis 168).',
    'setting_max-sessions_label': 'Sitzungen in der Übersicht',
    'setting_max-sessions_help':
      'Maximale Anzahl der im Übersichtsgraphen angezeigten Sitzungen (1 bis 100).',
    'setting_turns-per-session_label': 'Durchgänge pro Sitzung',
    'setting_turns-per-session_help':
      'Wie viele kürzliche Durchgänge pro Sitzung angezeigt werden (1 bis 20).',
    'setting_color-by_label': 'Einfärben nach',
    'setting_color-by_help':
      'Wählen Sie, ob Knoten nach Typ oder nach Live-Status eingefärbt werden.',
    'setting_color-by_type': 'Knotentyp',
    'setting_color-by_status': 'Live-Status',
    kind_task: 'Aufgabe',
    kind_session: 'Sitzung',
    kind_turn: 'Durchgang',
    kind_tool: 'Tool-Aufruf',
    kind_subagent: 'Subagent',
    kind_more: 'Frühere Schritte',
    status_running: 'Läuft',
    status_waiting: 'Wartet',
    status_queued: 'In Warteschlange',
    status_done: 'Erledigt',
    status_failed: 'Fehlgeschlagen',
    status_cancelled: 'Abgebrochen',
    status_idle: 'Inaktiv',
    ui_empty: 'Noch keine sichtbare Agentenaktivität.',
    ui_filter_all: 'Alle Knoten',
    ui_filter_active: 'Nur aktive',
    ui_zoom_in: 'Vergrößern',
    ui_zoom_out: 'Verkleinern',
    ui_node_count: '{{count}} Knoten',
    ui_earlier_steps: 'Frühere Schritte: +{{count}}',
    ui_click_to_show: 'Zum Aufklappen klicken',
    state_truncated: 'Der Graph wurde gekürzt (Knotenlimit: {{count}}).',
    help_collapsed:
      'Abgeschlossene Durchgänge werden eingeklappt angezeigt. Klappen Sie einen Knoten auf, um seine Schritte zu prüfen.',
    error_no_permission:
      'Der Graph benötigt die Berechtigung zum Lesen von Agentensitzungen.',
    error_no_task_permission:
      'Der Graph benötigt die Berechtigung zum Lesen von Aufgaben.',
    error_load_failed:
      'Der Graph konnte die Quelle nicht öffnen. Versuchen Sie es erneut.',
    error_source_unavailable: 'Quellobjekt ist nicht verfügbar.',
    aria_graph_region: 'Agentengraph-Panel',
    aria_graph_canvas: 'Agentengraph-Diagramm',
    aria_toggle_active: 'Filter für aktive Knoten umschalten',
    aria_toggle_color: 'Knotenfärbungsmodus wechseln',
    aria_zoom_in: 'Graph vergrößern',
    aria_zoom_out: 'Graph verkleinern',
    aria_select_node: 'Knoten {{label}} untersuchen',
    aria_node_details: 'Details zum ausgewählten Knoten',
    aria_open_source: 'Quellobjekt öffnen',
    aria_settings_region: 'Einstellungen für Agentengraph',
  },
  extAgentSessionInspector: {
    card_name: 'Inspektor',
    card_summary:
      'Sitzungsstatistiken und Diagnose mit strenger Schwärzung von Geheimnissen.',
    card_description:
      'Zeigt, was Rox für eine Agentensitzung aufgezeichnet hat: Ereignisse gruppiert nach Durchgang und Schritt, Fehlerlokalisierung nach Ereignis sowie Statistiken pro Durchgang zu Tokens, Cache, Latenz, Modellzeit und Tool-Zeit. Geheimnisse werden in der Oberfläche und im Export ausgeblendet. Fremde Sitzungen bleiben unzugänglich.',
    help_overview:
      'Öffnen Sie den Inspektor neben jeder Agentensitzung, auf die Sie Zugriff haben. Wechseln Sie zwischen „Ereignisse“ und „Statistiken“, filtern Sie nach Ereignistyp, um Fehler zu finden, oder exportieren Sie geschwärztes Diagnose-JSON.',
    listing_task:
      'Fehler diagnostizieren sowie Token- und Latenzstatistiken pro Durchgang für eine Agentensitzung prüfen.',
    listing_example:
      'Eine Sitzung mit 3 Durchgängen nach „tool“ filtern, um einen fehlgeschlagenen Aufruf zu finden und seine Durchgangs- und Schrittherkunft zu prüfen.',
    listing_first_run: 'Inspektor öffnen',
    cap_events_log:
      'Ereignisse gruppiert nach Durchgang und Schritt mit Typfilter und Fehlerlokalisierung',
    cap_statistics:
      'Statistiken pro Durchgang: Tokens, Cache-Trefferquote, Latenz bis zum ersten Token, Modell- und Tool-Zeit',
    cap_redacted_export:
      'Mehrstufige Geheimnisschwärzung in der Oberfläche und im JSON-Diagnoseexport',
    keyword_inspector: 'Inspektor',
    keyword_diagnostics: 'Diagnose',
    keyword_statistics: 'Statistiken',
    panel_inspector: 'Inspektor',
    panel_settings: 'Inspektor',
    action_open_inspector: 'Im Inspektor öffnen',
    action_export: 'Diagnose exportieren',
    action_locate_failure: 'Fehler finden',
    command_export_diagnostics: 'Sitzungsdiagnose exportieren',
    tool_inspect_session_title: 'Sitzungsdiagnose prüfen',
    perm_sessions_read_reason:
      'Geschwärzte Ereignisse und Statistiken für Sitzungen anzeigen, die Sie bereits öffnen können.',
    'setting_default-view_label': 'Standard-Tab',
    'setting_default-view_help':
      'Wählen Sie, ob der Inspektor mit „Ereignisse“ oder „Statistiken“ startet.',
    'setting_extra-redaction-patterns_label': 'Zusätzliche Schwärzungsmuster',
    'setting_extra-redaction-patterns_help':
      'Zusätzliche Regex-Muster auf Basis der Host-Schwärzungsregeln; integrierte Regeln können nicht deaktiviert werden.',
    view_events: 'Ereignisse',
    view_statistics: 'Statistiken',
    filter_type: 'Nach Typ filtern',
    filter_failures_only: 'Nur Fehler',
    status_ok: 'OK',
    status_running: 'Läuft',
    status_failed: 'Fehlgeschlagen',
    status_cancelled: 'Abgebrochen',
    ui_turn_step: 'Durchgang {{turn}} · Schritt {{step}}',
    ui_ancestry: 'Durchgang {{turn}} / Schritt {{step}}',
    ui_open_session_first:
      'Öffnen Sie eine Agentensitzung, um ihre Ereignisse und Statistiken zu prüfen.',
    ui_no_events: 'Keine passenden Ereignisse für diese Sitzung aufgezeichnet.',
    col_turn: 'Durchgang',
    col_steps: 'Schritte',
    col_tokens: 'Tokens',
    col_cache: 'Cache',
    col_first_token: 'Erstes Token',
    col_model_ms: 'Modell',
    col_tool_ms: 'Tools',
    col_errors: 'Fehler',
    toast_export_ready:
      'Öffnen Sie den Inspektor in einer Sitzung, um geschwärztes Diagnose-JSON herunterzuladen.',
    redacted: '[ausgeblendet]',
    help_redaction:
      'Geheimnisse, Header, rohe Tool-Argumente und Metadaten werden in der Ansicht und in Exporten ausgeblendet.',
    error_no_access: 'Sie haben keinen Zugriff auf diese Sitzung.',
    error_no_permission:
      'Der Inspektor benötigt die Berechtigung zum Lesen von Agentensitzungen.',
    aria_inspector_region: 'Sitzungsinspektor-Panel',
    aria_settings_region: 'Einstellungen für Sitzungsinspektor',
    aria_view_tabs: 'Inspektor-Ansichten',
    aria_tab_events: 'Sitzungsereignisse anzeigen',
    aria_tab_statistics: 'Sitzungsstatistiken anzeigen',
    aria_locate_failure: 'Zum ersten fehlgeschlagenen Ereignis springen',
    aria_export_diagnostics: 'Geschwärztes Diagnose-JSON exportieren',
    aria_failures_only: 'Nur fehlgeschlagene Ereignisse anzeigen',
    aria_select_event:
      'Ereignis {{type}} in Durchgang {{turn}} Schritt {{step}} auswählen',
    aria_event_detail: 'Details und Herkunft des ausgewählten Ereignisses',
    aria_stats_table: 'Sitzungsstatistiken pro Durchgang',
  },
  extAgentTerminals: {
    card_name: 'Agenten-Terminals',
    card_summary:
      'Die Terminals des Agenten beobachten und die Steuerung übernehmen.',
    card_description:
      'Stellt dem Agenten Terminals bereit, die zwischen Tool-Aufrufen geöffnet bleiben und als Tabs neben der Sitzung erscheinen. Sie können die Ausgabe beobachten, die Steuerung übernehmen und den Befehl stoppen. Andere Profile sehen den Stream nicht.',
    help_passwords:
      'Lassen Sie den Agenten niemals Passwörter eintippen. Geben Sie sie selbst ein.',
    listing_first_run: 'Agenten-Terminals öffnen',
    panel_terminals: 'Agenten-Terminals',
    panel_settings: 'Einstellungen für Agenten-Terminals',
    action_take_over: 'Steuerung übernehmen',
    action_stop: 'Stoppen',
    adapter_terminal: 'PTY-Executor-Adapter für Agenten-Terminals',
    tool_open_title: 'Terminal öffnen',
    tool_send_title: 'An Terminal senden',
    tool_read_title: 'Terminalausgabe lesen',
    tool_signal_title: 'Signal an Terminal senden',
    tool_close_title: 'Terminal schließen',
    tool_list_title: 'Terminals auflisten',
    perm_sessions_read_reason:
      'Terminals der aktiven Sitzung und ihrem Eigentümerprofil zuordnen.',
    perm_process_launch_reason:
      'Eine Shell auf dem Computer der Sitzung starten.',
    'setting_max-agent-terminals_label': 'Maximale geöffnete Terminals',
    'setting_max-read-bytes_label': 'Maximaler Lesepuffer (Bytes)',
    'setting_idle-silence-ms_label': 'Inaktivitätsfenster ohne Ausgabe (ms)',
    'setting_timeout-ms_label': 'Wartezeitlimit für Befehle (ms)',
    setting_cols_label: 'Terminalspalten',
    setting_rows_label: 'Terminalzeilen',
    badge_agent_control: 'Agentensteuerung',
    badge_user_control: 'Benutzersteuerung',
    label_terminal_output: 'Terminalausgabe',
    state_no_terminals: 'Keine aktiven Terminals für diese Sitzung.',
    toast_stopped: 'Terminal gestoppt.',
    error_taken_over:
      'Sie steuern dieses Terminal. Der Agent kann es nur lesen.',
    error_limit: 'Terminallimit erreicht. Schließen Sie zuerst eines.',
    error_not_found: 'Terminal nicht gefunden.',
  },
  extAgentTraces: {
    card_name: 'Agenten-Traces',
    card_summary:
      'Zeitachse für Tool-Aufrufe, Wartezeiten, Fehler und Subagenten mit Geheimnisbereinigung.',
    card_description:
      'Sehen Sie, wofür ein Agent in jedem Durchgang Zeit aufwendet: Tool-Aufrufe, Warten auf Sie, Fehler und Subagenten. Filtern Sie Spans, finden Sie den längsten überlappenden Aufruf, vergleichen Sie Durchgänge und exportieren Sie geschwärztes OTLP JSON oder HTML.',
    help_overview:
      'Öffnen Sie das Trace-Panel in einer beliebigen sichtbaren Agentensitzung, um Phasensummen zu prüfen, den langsamsten überlappenden Aufruf zu finden und bereinigte Zeitachsen zu exportieren.',
    listing_task:
      'Prüfen Sie, wofür ein Agentendurchgang Zeit über Tools, Wartezeiten, Fehler und Subagenten verbraucht hat.',
    listing_example:
      'Finden Sie den langsamsten von drei überlappenden Tool-Aufrufen und exportieren Sie einen geschwärzten Trace-Snapshot.',
    listing_first_run: 'Agenten-Traces öffnen',
    cap_waterfall:
      'Durchgangs-Wasserfall mit Phasenaufschlüsselung und Intervallvereinigung',
    cap_slowest_call:
      'Automatische Hervorhebung des längsten überlappenden Aufrufs',
    cap_redacted_export:
      'Geheimnisbereinigung in UI, OTLP JSON und HTML-Exporten',
    keyword_traces: 'Traces',
    keyword_waterfall: 'Wasserfall',
    keyword_otlp: 'OTLP',
    panel_trace: 'Trace',
    panel_overview: 'Traces',
    panel_settings: 'Agenten-Traces',
    action_trace_session: 'Diese Sitzung tracen',
    action_export_otlp: 'OTLP JSON exportieren',
    action_export_html: 'HTML-Snapshot exportieren',
    command_open_traces: 'Agenten-Traces öffnen',
    tool_agent_traces_title: 'Agenten-Traces untersuchen',
    perm_sessions_read_reason:
      'Die geschwärzte Protokollprojektion von Sitzungen lesen, die Sie öffnen dürfen, um die Zeitachse zu erstellen.',
    perm_network_connect_reason:
      'Optional: Geschwärzte OTLP-Traces an einen von Ihnen konfigurierten Collector-Host senden.',
    'setting_redaction-patterns_label': 'Zusätzliche Schwärzungsmuster',
    'setting_redaction-patterns_help':
      'Komma- oder zeilengetrennte Regex-Muster, die zusätzlich zu den integrierten Geheimnisregeln gelten.',
    'setting_export-includes-arguments_label':
      'Geschwärzte Argumente in Exporte aufnehmen',
    'setting_export-includes-arguments_help':
      'Standardmäßig ausgeschaltet. Auch wenn eingeschaltet, werden alle erkannten Geheimnisse durch [redacted] ersetzt.',
    'setting_otlp-endpoint_label': 'OTLP/HTTP-Traces-Endpunkt',
    'setting_otlp-endpoint_help':
      'Optionale Collector-URL für den automatischen Durchgangsexport.',
    'setting_auto-export_label':
      'Abgeschlossene Durchgänge automatisch exportieren',
    'setting_auto-export_help':
      'Standardmäßig ausgeschaltet. Erfordert die optionale Berechtigung network.connect.',
    phase_waiting: 'Wartet auf Sie',
    phase_startup: 'Startet',
    phase_compaction: 'Verdichtung',
    phase_tools: 'Tools',
    phase_subagents: 'Subagenten',
    phase_writing: 'Schreibt',
    phase_thinking: 'Denkt nach',
    phase_model: 'Modell',
    filter_all: 'Alle',
    filter_tools: 'Tools',
    filter_subagents: 'Subagenten',
    filter_waits: 'Wartezeiten',
    filter_errors: 'Fehler',
    label_slowest: 'Langsamster Aufruf',
    ui_turn_label: 'Durchgang #{{index}}',
    ui_compare_none: 'Kein Vergleich',
    ui_compare_heading: 'Durchgangsvergleich',
    ui_filter_placeholder: 'Spans filtern…',
    ui_open_session_first:
      'Öffnen Sie eine Agentensitzung, um ihren Trace zu prüfen.',
    ui_no_turns: 'Noch keine aufgezeichneten Durchgänge für diese Sitzung.',
    ui_timing_unavailable:
      'Wiedergegebener Verlauf erkannt: Zeitangaben pro Span können ungenau sein.',
    help_redaction:
      'UI-Ansichten und Exporte ersetzen Schlüssel, Tokens und Passwörter durch [redacted].',
    error_no_permission:
      'Agenten-Traces benötigt die Berechtigung zum Lesen von Agentensitzungen.',
    error_no_turn: 'Diese Sitzung hat keinen solchen Durchgang.',
    error_export_blocked:
      'Der automatische Export benötigt die optionale Berechtigung network.connect.',
    error_collector_failed:
      'Der OTLP-Collector hat den Trace nicht angenommen.',
    aria_traces_region: 'Agenten-Traces-Panel',
    aria_overview_region: 'Agenten-Traces-Übersicht',
    aria_settings_region: 'Einstellungen für Agenten-Traces',
    aria_select_turn: 'Durchgang auswählen',
    aria_compare_turn: 'Durchgang zum Vergleichen auswählen',
    aria_filter_query: 'Spans nach Text filtern',
    aria_filter_kind: 'Spans nach Kategorie filtern',
    aria_export_otlp: 'Geschwärztes OTLP JSON exportieren',
    aria_export_html: 'Geschwärzten HTML-Snapshot exportieren',
  },
  extCatalogSources: {
    card_name: 'Katalogquellen',
    card_summary:
      'Signierte externe Erweiterungsindizes in die Entwurfswarteschlange für Kuratoren importieren.',
    card_description:
      'Fügt signierte Erweiterungsindex-Quellen von Drittanbietern für Kuratoren hinzu. Jeder geprüfte Eintrag wird ausschließlich als Entwurf zur Prüfung durch Kuratoren bereitgestellt — nichts wird automatisch veröffentlicht oder direkt installierbar. Beim Deaktivieren dieser Erweiterung bleibt der Haupt-Rox Marketplace funktionsfähig.',
    help_overview:
      'Konfigurieren Sie jede Quell-URL mit ihrem hinterlegten Ed25519-Public-Key. Ungültige oder fehlende Signaturen werden abgelehnt, bevor ein Entwurf erstellt wird.',
    listing_first_run: 'Entwurfswarteschlange für Kuratoren öffnen',
    panel_settings: 'Katalogquellen',
    panel_drafts: 'Kuratorenentwürfe (extern)',
    command_import: 'Signierten Index in Kuratorenentwürfe importieren',
    tool_read_title: 'Katalogquellen und Entwürfe auflisten',
    perm_network_connect_reason:
      'Die signierte Indexdatei und ihre abgetrennte Ed25519-Signatur herunterladen.',
    perm_profile_read_reason:
      'Konfigurierte externe Katalogquellen und bereitgestellte Entwürfe lesen.',
    perm_profile_write_reason:
      'Definitionen externer Katalogquellen und hinterlegte Public Keys speichern.',
    perm_catalog_propose_reason:
      'Verifizierte externe Erweiterungseinträge als Kuratorentwürfe einreichen, ohne sie zu veröffentlichen oder zu installieren.',
    setting_sources_label: 'Signierte Indexquellen',
    setting_sources_help:
      'Liste von HTTPS-Index-URLs mit zugehörigen hinterlegten Ed25519-Public-Keys.',
    setting_max_bytes_label: 'Maximale Indexgröße (Bytes)',
    setting_timeout_label: 'Abruf-Zeitlimit (ms)',
    ui_draft_badge: 'Entwurf (Kuratorenprüfung erforderlich)',
    ui_no_drafts: 'Noch keine externen Indexentwürfe bereitgestellt',
    ui_source_hash: 'Inhalts-Hash: {{hash}}',
    ui_import_requested:
      'Import des signierten Index als Kuratorenentwurf bereitgestellt',
    error_signature_invalid:
      'Die Indexsignatur stimmt nicht mit dem hinterlegten Schlüssel überein. Es wurde nichts importiert.',
    error_signature_missing:
      'Der Index hat keine abgetrennte Signatur. Es wurde nichts importiert.',
    error_not_curator: 'Nur ein Kurator kann einen externen Index importieren.',
    error_fetch_failed: 'Der Index konnte nicht heruntergeladen werden.',
    error_too_large: 'Der Index überschreitet die maximal zulässige Größe.',
    diag_no_network:
      'Netzwerkberechtigung ist nicht erteilt; externe Indeximporte sind deaktiviert.',
    diag_invalid_source_url:
      'Mindestens eine konfigurierte Quell-URL ist kein gültiger HTTPS-Endpunkt.',
  },
  extChatStyling: {
    card_name: 'Unterhaltungs-Styling',
    card_summary:
      'Umkehrbares Styling für Nachrichten, Eingabefeld und Aktivität mit Rox-Design-Tokens im hellen und dunklen Design.',
    card_description:
      'Bietet alternatives Styling für Benutzernachrichten, Eingabefeld, Tool-Zeilen und Arbeitsindikatoren ausschließlich auf Basis semantischer Rox-Design-Tokens. Funktioniert im hellen und dunklen Design, erhält Entwurfstext und Fokus beim Umschalten und stellt das Standardaussehen beim Deaktivieren sofort wieder her.',
    help_overview:
      'Animationen werden automatisch ausgeschaltet, wenn Ihr System reduzierte Bewegung anfordert. Beim Deaktivieren wird das Standard-Styling rückstandsfrei wiederhergestellt.',
    listing_first_run: 'Vorschau für Unterhaltungs-Styling',
    panel_style_preview: 'Vorschau für Unterhaltungs-Styling',
    panel_settings: 'Unterhaltungs-Styling',
    command_toggle_styling: 'Unterhaltungs-Styling umschalten',
    'setting_user-bubbles_label': 'Sprechblasen für Benutzernachrichten',
    setting_composer_label: 'Stil des Eingabefelds',
    setting_composer_default: 'Standard',
    setting_composer_raised: 'Erhöht',
    'setting_tool-rows_label': 'Tool-Aufrufzeilen',
    'setting_tool-rows_surface': 'Ausgefüllte Fläche',
    'setting_tool-rows_outline': 'Umriss',
    'setting_tool-rows_plain': 'Schlicht',
    'setting_compact-work-rows_label': 'Kompakte Arbeitszeilen',
    'setting_work-indicator_label': 'Arbeitsindikator',
    'setting_work-indicator_rox': 'Standard',
    'setting_work-indicator_grid': 'Raster',
    'setting_work-indicator_dots': 'Punkte',
    'setting_label-shimmer_label': 'Schimmer auf aktiven Arbeitsbezeichnungen',
    'setting_code-chips_label': 'Umrandete Inline-Code-Chips',
    ui_preview_user_msg: 'Vorschau der Entwurfsnachricht',
    ui_preview_tool_row: 'Prüfung im Arbeitsbereich läuft',
    error_variant_invalid:
      'Ungültige Styling-Variante abgelehnt; Standardaussehen der Unterhaltung beibehalten.',
    diag_variant_unmounted:
      'Chat-Styling ist aktiviert, aber derzeit ist kein Chat-Stammknoten eingebunden.',
  },
  extComputerControl: {
    card_name: 'Computersteuerung',
    card_summary:
      'Einen Agenten in genau einem von Ihnen gewählten Fenster unter macOS oder Windows arbeiten lassen.',
    card_description:
      'Der Agent kann nur das von Ihnen gewählte Fenster sehen und bedienen. Passwörter, Anmeldebildschirme, Berechtigungsabfragen und alle anderen Fenster bleiben unerreichbar. Das Widerrufen des Zugriffs stoppt Eingaben sofort.',
    tool_act_title: 'Ausgewähltes Fenster bedienen',
    adapter_desktop_title: 'Desktop-Fenstersteuerungs-Adapter',
    panel_settings: 'Computersteuerung',
    perm_computer_control_reason:
      'Nur das eine von Ihnen ausgewählte Fenster beobachten sowie Klicks oder Tastatureingaben dorthin senden.',
    perm_sessions_read_reason:
      'Fensterfreigaben an die aktive Agentensitzung binden.',
    perm_process_launch_reason:
      'Den signierten Rox-Desktop-Helfer unter macOS oder Windows starten.',
    setting_system_input_label:
      'Anfragen zur Nutzung von Systemmaus und -tastatur zulassen',
    setting_lease_label: 'Zugriff endet nach (Minuten)',
    setting_max_hold_label: 'Maximale Maushaltedauer (ms)',
    setting_protected_apps_label:
      'Zusätzliche Apps, die der Agent niemals berühren darf (kommagetrennt)',
    setting_screenshot_edge_label: 'Maximale lange Screenshot-Kante (px)',
    picker_title: 'Fenster für den Agenten auswählen',
    picker_empty: 'Derzeit kann kein Fenster freigegeben werden.',
    action_grant_window: 'Ausgewähltes Fenster freigeben',
    action_revoke: 'Zugriff widerrufen',
    action_stop: 'Computersteuerung stoppen',
    status_ready: 'Bereit für die Fensterauswahl',
    error_protected_surface:
      'Dieses Fenster ist geschützt und kann nicht gesteuert werden.',
    error_window_not_selected:
      'Der Agent kann nur in dem von Ihnen ausgewählten Fenster arbeiten.',
    error_secure_field_focused:
      'Die Eingabe wird pausiert, solange ein Passwortfeld aktiv ist.',
    error_lease_revoked:
      'Der Zugriff wurde widerrufen. Wählen Sie das Fenster erneut aus.',
    error_lease_expired:
      'Der Zugriff ist abgelaufen. Wählen Sie das Fenster erneut aus.',
    error_session_locked:
      'Der Bildschirm ist gesperrt. Die Computersteuerung ist pausiert.',
    error_helper_unavailable:
      'Der Helfer läuft nicht. Öffnen Sie die Erweiterungseinstellungen.',
    error_os_permission_missing:
      'Erteilen Sie dem Rox-Helfer in den Systemeinstellungen die Rechte für Bedienungshilfen und Bildschirmaufnahme.',
    error_unsupported_platform:
      'Die Computersteuerung funktioniert nur auf macOS- und Windows-Desktops.',
    help_undo:
      'Bereits übermittelte Eingaben können nicht rückgängig gemacht werden. Prüfen Sie das Fenster vor dem nächsten Schritt.',
  },
  extConnectionsManager: {
    card_name: 'Verbindungen',
    card_summary: 'Konnektoren und externe MCP-Server verwalten.',
    card_description:
      'Eine zentrale Seite für Ihre verbundenen Apps und eigenen MCP-Server. Fügen Sie einen Server hinzu, testen Sie ihn, schalten Sie ihn ein oder aus und entfernen Sie ihn. Ein ausgeschalteter Server stellt dem Agenten keine Tools bereit.',
    help_overview:
      'Beim Deaktivieren der Erweiterung bleiben Ihre gespeicherten MCP-Server in den Einstellungen erhalten. Das Entfernen eines Servers löscht dessen OAuth-Freigabe.',
    listing_first_run: 'MCP-Server hinzufügen',
    page_connections_title: 'Verbindungen',
    action_add: 'MCP-Server hinzufügen',
    action_test: 'Verbindung testen',
    action_enable: 'Aktivieren',
    action_disable: 'Deaktivieren',
    action_remove: 'Entfernen',
    tool_probe_title: 'MCP-Serververbindung testen',
    tool_invoke_title: 'Verwaltetes MCP-Tool aufrufen',
    perm_connections_manage_reason:
      'Ihre MCP-Server auflisten, hinzufügen, aktivieren, deaktivieren, testen und entfernen.',
    perm_sessions_read_reason:
      'Verbindungsstatus für offene Sitzungen aktualisieren.',
    perm_network_connect_reason:
      'Gespeicherte Server prüfen, die den Adressschutz und die Zulassungsliste der Organisation bestehen.',
    setting_allowed_hosts_label: 'Zulässige Server-Hosts',
    setting_allowed_hosts_help:
      'Kommagetrennte Host-Muster (z. B. mcp.example.com, *.example.com). Leer nutzt nur den Rox-Adressschutz.',
    setting_confirm_before_enable_label:
      'Vor dem Aktivieren eines Servers bestätigen',
    form_name_label: 'Servername',
    form_url_label: 'Server-URL',
    status_enabled: 'Aktiviert',
    status_disabled: 'Deaktiviert',
    test_ok: 'Verbunden. Tools: {{count}}',
    test_failed: 'Verbindung fehlgeschlagen: {{reason}}',
    ui_empty: 'Noch keine eigenen MCP-Server hinzugefügt.',
    ui_server_added: 'Server {{name}} hinzugefügt.',
    error_host_not_allowed: 'Ihre Organisation erlaubt diese Adresse nicht.',
    error_name_taken: 'Ein Server mit diesem Namen existiert bereits.',
    error_conflict:
      'Die Liste hat sich geändert. Prüfen Sie sie und versuchen Sie es erneut.',
    error_invalid_draft: 'Prüfen Sie Servername, URL und Header.',
    confirm_enable: 'Dieser Server erhält Anfragen Ihrer Agenten. Einschalten?',
    diag_missing_permission:
      'Erteilen Sie die Berechtigung connections.manage, um MCP-Server zu verwalten.',
  },
  extConnectorDingtalk: {
    card_name: 'DingTalk-Arbeitsdaten',
    card_summary: 'Ihren DingTalk-Zeitplan aus Rox über dws lesen.',
    card_description:
      'Verbinden Sie das DingTalk-Konto, das dws auf Ihrem Computer verwendet. Der Agent liest den Zeitplan, den Ihr Konto sehen kann. Eine abgelehnte Autorisierung stoppt die Aktion: Rox versucht es nicht erneut und startet keine neue Anmeldung. Rox installiert dws nicht.',
    tool_run_title: 'DingTalk-Zeitplan lesen',
    adapter_cli_title: 'dws-Anbieteradapter',
    setting_bin_dir_label: 'Ordner mit dws',
    setting_allow_changes_label: 'Änderungen zulassen',
    setting_timeout_label: 'Befehls-Zeitlimit (ms)',
    help_admin:
      'Die Administration Ihrer Organisation muss den CLI-Zugriff in der DingTalk-Entwicklerkonsole erlauben.',
    detail_connected_as: 'Angemeldet als {{name}}, {{corp}}',
    account_title: 'DingTalk-Konto',
    status_connected: 'Verbunden',
    status_disconnected: 'Nicht verbunden',
    status_checking: 'Wird geprüft',
    status_unavailable: 'Nicht verfügbar',
    action_connect: 'DingTalk verbinden',
    action_sign_out: 'Abmelden',
    action_retry: 'Erneut versuchen',
    action_cancel: 'Abbrechen',
    action_open: 'Autorisierungsseite öffnen',
    sign_out_body:
      'Dadurch wird die CLI auch in Ihrem eigenen Terminal auf diesem Computer abgemeldet.',
    perm_launch: 'Die Hersteller-CLI dws auf dem gewählten Computer ausführen.',
    perm_read: 'Daten lesen, die Ihr Konto sehen kann.',
    perm_write: 'Daten ändern, nachdem Sie es erlaubt haben.',
    perm_connect: 'Das Konto an- und abmelden.',
    help_shared:
      'Die CLI speichert eine Anmeldung pro Computer. Rox und Ihr Terminal teilen sich diese.',
    help_disable:
      'Beim Ausschalten der Erweiterung werden ihr Tool, ihre Anleitung und ihr Kontobereich entfernt. Ihre Rox-Dokumente und Sitzungen bleiben erhalten.',
    error_cli_missing:
      'dws ist auf diesem Computer nicht installiert. Rox installiert es nicht. Installieren Sie es selbst oder legen Sie den Ordner in den Einstellungen fest.',
    error_cli_not_executable:
      'dws wurde gefunden, kann aber nicht ausgeführt werden. Prüfen Sie die Dateiberechtigungen.',
    error_platform:
      'DingTalk wird auf dieser Computerplattform nicht unterstützt.',
    error_no_runtime:
      'Wählen Sie zuerst einen Computer für diese Erweiterung aus.',
    error_signed_out:
      'DingTalk ist nicht verbunden. Verbinden Sie es auf der Erweiterungsseite.',
    error_unverified:
      'Die DingTalk-Anmeldung konnte nicht bestätigt werden. Versuchen Sie es erneut.',
    error_auth_denied:
      'Die Autorisierung wurde abgelehnt. Es wurde nichts geschrieben und keine neue Anmeldung gestartet.',
    error_change_not_allowed:
      'Diese Aktion ändert Daten. Änderungen sind für diese Erweiterung nicht erlaubt.',
    error_command_failed: 'Der Befehl ist fehlgeschlagen.',
    error_timeout: 'Der Befehl wurde nicht rechtzeitig abgeschlossen.',
    error_output_too_large: 'Der Befehl hat mehr als 1 MiB zurückgegeben.',
    error_revoked:
      'Der Zugriff wurde widerrufen. Der Befehl wurde nicht ausgeführt.',
  },
  extConnectorFeishu: {
    card_name: 'Feishu- / Lark-Dokumente',
    card_summary:
      'Feishu-Dokumente aus Rox über lark-cli lesen und bearbeiten.',
    card_description:
      'Verbinden Sie das Feishu- oder Lark-Konto, das lark-cli bereits auf Ihrem Computer verwendet. Der Agent öffnet Dokumente, auf die Sie Zugriff haben, und bearbeitet sie, nachdem Sie Änderungen erlaubt haben. Rox installiert lark-cli nicht.',
    tool_run_title: 'Feishu-Dokumentaktion ausführen',
    adapter_cli_title: 'lark-cli-Anbieteradapter',
    setting_bin_dir_label: 'Ordner mit lark-cli',
    setting_allow_changes_label: 'Änderungen zulassen',
    setting_timeout_label: 'Befehls-Zeitlimit (ms)',
    settings_link_app: 'App verknüpfen',
    error_no_app:
      'In lark-cli ist keine Feishu-App verknüpft. Verknüpfen Sie zuerst eine App.',
    confirm_replace_app:
      'Das Verknüpfen einer anderen App ersetzt die aktuelle lark-cli-Konfiguration und deren Anmeldungen.',
    account_title: 'Feishu-Konto',
    status_connected: 'Verbunden',
    status_disconnected: 'Nicht verbunden',
    status_checking: 'Wird geprüft',
    status_unavailable: 'Nicht verfügbar',
    action_connect: 'Feishu verbinden',
    action_sign_out: 'Abmelden',
    action_retry: 'Erneut versuchen',
    action_cancel: 'Abbrechen',
    action_open: 'Autorisierungsseite öffnen',
    sign_out_body:
      'Dadurch wird die CLI auch in Ihrem eigenen Terminal auf diesem Computer abgemeldet.',
    perm_launch:
      'Die Hersteller-CLI lark-cli auf dem gewählten Computer ausführen.',
    perm_read: 'Daten lesen, die Ihr Konto sehen kann.',
    perm_write: 'Daten ändern, nachdem Sie es erlaubt haben.',
    perm_connect: 'Das Konto an- und abmelden.',
    help_shared:
      'Die CLI speichert eine Anmeldung pro Computer. Rox und Ihr Terminal teilen sich diese.',
    help_disable:
      'Beim Ausschalten der Erweiterung werden ihr Tool, ihre Anleitung und ihr Kontobereich entfernt. Ihre Rox-Dokumente und Sitzungen bleiben erhalten.',
    error_cli_missing:
      'lark-cli ist auf diesem Computer nicht installiert. Rox installiert es nicht. Installieren Sie es selbst oder legen Sie den Ordner in den Einstellungen fest.',
    error_cli_not_executable:
      'lark-cli wurde gefunden, kann aber nicht ausgeführt werden. Prüfen Sie die Dateiberechtigungen.',
    error_platform:
      'Feishu wird auf dieser Computerplattform nicht unterstützt.',
    error_no_runtime:
      'Wählen Sie zuerst einen Computer für diese Erweiterung aus.',
    error_signed_out:
      'Feishu ist nicht verbunden. Verbinden Sie es auf der Erweiterungsseite.',
    error_unverified:
      'Die Feishu-Anmeldung konnte nicht bestätigt werden. Versuchen Sie es erneut.',
    error_auth_denied:
      'Die Autorisierung wurde abgelehnt. Es wurde nichts geschrieben und keine neue Anmeldung gestartet.',
    error_change_not_allowed:
      'Diese Aktion ändert Daten. Änderungen sind für diese Erweiterung nicht erlaubt.',
    error_command_failed: 'Der Befehl ist fehlgeschlagen.',
    error_timeout: 'Der Befehl wurde nicht rechtzeitig abgeschlossen.',
    error_output_too_large: 'Der Befehl hat mehr als 1 MiB zurückgegeben.',
    error_revoked:
      'Der Zugriff wurde widerrufen. Der Befehl wurde nicht ausgeführt.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary: 'Ihren Tencent Meeting-Zeitplan über tmeet in Rox ansehen.',
    card_description:
      'Verbinden Sie das Tencent Meeting-Konto, das tmeet auf Ihrem Computer verwendet. Der Agent listet die Termine des Tages in Ihrer Zeitzone auf. Das Ändern eines Meetings erfordert Ihre gesonderte Erlaubnis. Rox installiert tmeet nicht.',
    tool_run_title: 'Tencent Meeting-Zeitplan auflisten oder aktualisieren',
    adapter_cli_title: 'tmeet-Anbieteradapter',
    setting_bin_dir_label: 'Ordner mit tmeet',
    setting_allow_changes_label: 'Änderungen zulassen',
    setting_timeout_label: 'Befehls-Zeitlimit (ms)',
    setting_time_zone_label: 'Zeitzone für Meeting-Listen',
    detail_connected_as: 'Angemeldet als {{name}}',
    help_tz: 'Zeiten werden in der Zeitzone Ihres Rox-Profils angezeigt.',
    account_title: 'Tencent Meeting-Konto',
    status_connected: 'Verbunden',
    status_disconnected: 'Nicht verbunden',
    status_checking: 'Wird geprüft',
    status_unavailable: 'Nicht verfügbar',
    action_connect: 'Tencent Meeting verbinden',
    action_sign_out: 'Abmelden',
    action_retry: 'Erneut versuchen',
    action_cancel: 'Abbrechen',
    action_open: 'Autorisierungsseite öffnen',
    sign_out_body:
      'Dadurch wird die CLI auch in Ihrem eigenen Terminal auf diesem Computer abgemeldet.',
    perm_launch:
      'Die Hersteller-CLI tmeet auf dem gewählten Computer ausführen.',
    perm_read: 'Daten lesen, die Ihr Konto sehen kann.',
    perm_write: 'Daten ändern, nachdem Sie es erlaubt haben.',
    perm_connect: 'Das Konto an- und abmelden.',
    help_shared:
      'Die CLI speichert eine Anmeldung pro Computer. Rox und Ihr Terminal teilen sich diese.',
    help_disable:
      'Beim Ausschalten der Erweiterung werden ihr Tool, ihre Anleitung und ihr Kontobereich entfernt. Ihre Rox-Dokumente und Sitzungen bleiben erhalten.',
    error_cli_missing:
      'tmeet ist auf diesem Computer nicht installiert. Rox installiert es nicht. Installieren Sie es selbst oder legen Sie den Ordner in den Einstellungen fest.',
    error_cli_not_executable:
      'tmeet wurde gefunden, kann aber nicht ausgeführt werden. Prüfen Sie die Dateiberechtigungen.',
    error_platform:
      'Tencent Meeting wird auf dieser Computerplattform nicht unterstützt.',
    error_no_runtime:
      'Wählen Sie zuerst einen Computer für diese Erweiterung aus.',
    error_signed_out:
      'Tencent Meeting ist nicht verbunden. Verbinden Sie es auf der Erweiterungsseite.',
    error_unverified:
      'Die Tencent Meeting-Anmeldung konnte nicht bestätigt werden. Versuchen Sie es erneut.',
    error_auth_denied:
      'Die Autorisierung wurde abgelehnt. Es wurde nichts geschrieben und keine neue Anmeldung gestartet.',
    error_change_not_allowed:
      'Diese Aktion ändert Daten. Änderungen sind für diese Erweiterung nicht erlaubt.',
    error_command_failed: 'Der Befehl ist fehlgeschlagen.',
    error_timeout: 'Der Befehl wurde nicht rechtzeitig abgeschlossen.',
    error_output_too_large: 'Der Befehl hat mehr als 1 MiB zurückgegeben.',
    error_revoked:
      'Der Zugriff wurde widerrufen. Der Befehl wurde nicht ausgeführt.',
  },
  extConnectorWecom: {
    card_name: 'WeCom-Verzeichnis',
    card_summary:
      'Kollegen im WeCom-Verzeichnis aus Rox über wecom-cli finden.',
    card_description:
      'Verbinden Sie den WeCom-Bot, den wecom-cli auf Ihrem Computer verwendet. Der Agent durchsucht das Verzeichnis nach Namen und zeigt Abteilung und Position der Person an. Rox installiert wecom-cli nicht.',
    tool_run_title: 'WeCom-Verzeichnis durchsuchen',
    adapter_cli_title: 'wecom-cli-Anbieteradapter',
    setting_bin_dir_label: 'Ordner mit wecom-cli',
    setting_allow_changes_label: 'Änderungen zulassen',
    setting_timeout_label: 'Befehls-Zeitlimit (ms)',
    help_no_revoke:
      'wecom-cli kann seine Autorisierung nicht widerrufen. Durch Trennen werden alle Befehle in Rox sofort blockiert. Die CLI-Anmeldung auf dem Computer bleibt bestehen, bis Sie sie selbst entfernen.',
    action_disconnect: 'Trennen',
    action_change_bot: 'Bot wechseln',
    account_title: 'WeCom-Konto',
    status_connected: 'Verbunden',
    status_disconnected: 'Nicht verbunden',
    status_checking: 'Wird geprüft',
    status_unavailable: 'Nicht verfügbar',
    action_connect: 'WeCom verbinden',
    action_sign_out: 'Abmelden',
    action_retry: 'Erneut versuchen',
    action_cancel: 'Abbrechen',
    action_open: 'Autorisierungsseite öffnen',
    sign_out_body:
      'Dadurch wird die CLI auch in Ihrem eigenen Terminal auf diesem Computer abgemeldet.',
    perm_launch:
      'Die Hersteller-CLI wecom-cli auf dem gewählten Computer ausführen.',
    perm_read: 'Daten lesen, die Ihr Konto sehen kann.',
    perm_write: 'Daten ändern, nachdem Sie es erlaubt haben.',
    perm_connect: 'Das WeCom-Konto verbinden und trennen.',
    help_shared:
      'Die CLI speichert eine Anmeldung pro Computer. Rox und Ihr Terminal teilen sich diese.',
    help_disable:
      'Beim Ausschalten der Erweiterung werden ihr Tool, ihre Anleitung und ihr Kontobereich entfernt. Ihre Rox-Dokumente und Sitzungen bleiben erhalten.',
    error_cli_missing:
      'wecom-cli ist auf diesem Computer nicht installiert. Rox installiert es nicht. Installieren Sie es selbst oder legen Sie den Ordner in den Einstellungen fest.',
    error_cli_not_executable:
      'wecom-cli wurde gefunden, kann aber nicht ausgeführt werden. Prüfen Sie die Dateiberechtigungen.',
    error_platform:
      'WeCom wird auf dieser Computerplattform nicht unterstützt.',
    error_no_runtime:
      'Wählen Sie zuerst einen Computer für diese Erweiterung aus.',
    error_signed_out:
      'WeCom ist nicht verbunden. Verbinden Sie es auf der Erweiterungsseite.',
    error_unverified:
      'Die WeCom-Anmeldung konnte nicht bestätigt werden. Versuchen Sie es erneut.',
    error_auth_denied:
      'Die Autorisierung wurde abgelehnt. Es wurde nichts geschrieben und keine neue Anmeldung gestartet.',
    error_change_not_allowed:
      'Diese Aktion ändert Daten. Änderungen sind für diese Erweiterung nicht erlaubt.',
    error_command_failed: 'Der Befehl ist fehlgeschlagen.',
    error_timeout: 'Der Befehl wurde nicht rechtzeitig abgeschlossen.',
    error_output_too_large: 'Der Befehl hat mehr als 1 MiB zurückgegeben.',
    error_revoked:
      'Der Zugriff wurde widerrufen. Der Befehl wurde nicht ausgeführt.',
  },
  extControlPackage: {
    card_name: 'Kontroll-Abnahmepaket',
    card_summary:
      'Reines Testpaket mit Befehl, Seitenpanel und Ereignishandler zur Prüfung der Host-Erweiterbarkeit.',
    card_description:
      'Bindet sich über das reguläre Rox Extension SDK ohne Host-Sonderfälle ein. Von den 50 kuratierten Katalog-Adaptionen ausgenommen.',
    listing_task:
      'Registrierung von Befehlen, Panels und Ereignissen sowie Berechtigungsprüfungen und sauberen Abbau verifizieren.',
    listing_example:
      'Den Kontroll-Ping-Befehl ausführen, das Seitenpanel prüfen, ein Ereignis zweimal zustellen und das Paket deaktivieren.',
    listing_first_run: 'Kontroll-Ping ausführen',
    cap_command: 'Registriert eine Aktion in der Befehlspalette',
    cap_panel: 'Zeigt ein Seitenpanel bei Dokumenten und Aufgaben an',
    cap_event: 'Verarbeitet object.opened und notification.received idempotent',
    command_ping: 'Kontrolle: Ping-Prüfung ausführen',
    command_ping_keyword: 'Kontrolle Ping Abnahme',
    panel_title: 'Status des Kontrollpakets',
    panel_no_target: 'Kein aktives Objekt',
    panel_target_label: 'Ziel',
    panel_ping_count_label: 'Abgeschlossene Pings',
    panel_last_marker_label: 'Letzte Markierung',
    panel_event_count_label: 'Eindeutige Ereignisse',
    panel_none: 'Keine',
    perm_tasks_read_reason:
      'Liest während des Kontroll-Ping-Befehls eine begrenzte Aufgabenliste, um die Durchsetzung von Host-Berechtigungen nachzuweisen.',
    setting_marker_prefix_label: 'Markierungspräfix',
    setting_marker_prefix_help:
      'Präfix, das im Erweiterungsspeicher vor die Ping-Markierung geschrieben wird.',
    toast_ping_done: 'Kontroll-Ping {{marker}} ({{count}} Aufgaben)',
    diag_not_active: 'Das Kontrollpaket ist nicht aktiv.',
    diag_permission_missing:
      'Die erforderliche Berechtigung tasks.read ist nicht erteilt.',
  },
  extConversationGroups: {
    card_name: 'Unterhaltungsgruppen',
    card_summary:
      'Unterhaltungen in einklappbare Abschnitte sortieren und gruppieren, mit zulässigen Sammelaktionen.',
    card_description:
      'Organisiert Unterhaltungen mit manueller Reihenfolge, Sortiermodi und einklappbaren Abschnitten. Führt Sammelaktionen für ausgewählte Unterhaltungen aus, prüft dabei Berechtigungen pro Element und meldet Teilergebnisse. Die Reihenfolge bleibt pro Profil über Neustarts hinweg erhalten.',
    help_overview:
      'Wechseln Sie die Sortierreihenfolge auf „Manuell“, um Unterhaltungen per Ziehen anzuordnen, oder wählen Sie mehrere Unterhaltungen für Sammelaktionen aus.',
    listing_first_run: 'Unterhaltungsgruppen öffnen',
    panel_groups: 'Unterhaltungsgruppen',
    panel_settings: 'Unterhaltungsgruppen',
    action_bulk: 'Sammelaktion für Unterhaltungen',
    command_collapse_all: 'Alle Unterhaltungsabschnitte einklappen',
    perm_sessions_read_reason:
      'Unterhaltungen auflisten, die Sie öffnen können, um sie zu sortieren und zu gruppieren.',
    perm_sessions_write_reason:
      'Ausgewählte Unterhaltungen archivieren, wiederherstellen oder markieren, sofern Sie dazu berechtigt sind.',
    perm_profile_read_reason:
      'Gespeicherte Reihenfolge, eigene Gruppen und eingeklappte Abschnitte auf das aktive Profil beschränken.',
    'setting_sort-mode_label': 'Sortierreihenfolge',
    'setting_sort-mode_manual': 'Manuell',
    'setting_sort-mode_recent': 'Neueste zuerst',
    'setting_sort-mode_waiting': 'Am längsten wartend',
    'setting_sort-mode_created': 'Erstellungsdatum',
    'setting_group-by_label': 'Gruppieren nach',
    'setting_group-by_none': 'Keine',
    'setting_group-by_status': 'Status',
    'setting_group-by_type': 'Typ',
    'setting_group-by_custom': 'Eigene Gruppen',
    'setting_confirm-bulk_label': 'Vor Sammelaktionen nachfragen',
    ui_result_partial:
      '{{done}} erledigt, {{refused}} abgelehnt, {{unchanged}} unverändert',
    ui_ungrouped: 'Nicht gruppiert',
    ui_empty: 'Keine Unterhaltungen in diesem Abschnitt',
    error_no_permission: 'Sie können diese Unterhaltung nicht ändern.',
    error_order_not_saved:
      'Die Reihenfolge der Unterhaltungen konnte nicht gespeichert werden.',
    diag_missing_sessions_read:
      'Unterhaltungsgruppen benötigt sessions.read, um Unterhaltungen aufzulisten.',
    diag_missing_sessions_write:
      'Sammelaktionen sind nicht verfügbar, da sessions.write widerrufen wurde.',
  },
  extConversationTitles: {
    card_name: 'Themenfolgende Titel',
    card_summary:
      'Automatische Titel bei Themenwechsel aktualisieren und manuelle Titel bewahren.',
    card_description:
      'Wechselt das Thema einer Unterhaltung, wird ihr automatischer Titel anhand Ihrer Prompts mittels model.call und sessions.rename aktualisiert. Ein passender Titel bleibt Wort für Wort erhalten, und ein manuell bearbeiteter Titel wird niemals überschrieben.',
    help_overview:
      'Beim Deaktivieren der Erweiterung bleiben alle aktuellen Titel erhalten und die integrierte Benennung anhand der ersten Nachricht bleibt aktiv. Nutzen Sie „Diesen Titel behalten“, um einen beliebigen Titel gegen automatische Aktualisierungen zu sperren.',
    listing_first_run: 'Unterhaltungstitel jetzt aktualisieren',
    command_refresh_title: 'Titel jetzt aktualisieren',
    keyword_title: 'Titel',
    keyword_rename: 'umbenennen',
    action_pin_title: 'Diesen Titel behalten',
    panel_settings: 'Themenfolgende Titel',
    perm_sessions_read_reason:
      'Ihre Prompt-Nachrichten lesen, um zu entscheiden, ob der Titel aktualisiert werden soll.',
    perm_sessions_write_reason:
      'Unterhaltungen umbenennen, deren Titel automatisch erstellt wurde.',
    perm_model_call_reason:
      'Bei Themenwechsel ein schnelles Modell um einen prägnanten Titel bitten.',
    'setting_target-words_label': 'Ziel-Titellänge (Wörter)',
    'setting_target-words_help':
      'Ziel-Wortanzahl für Nicht-CJK-Titel, von 1 bis 20.',
    'setting_target-cjk-characters_label': 'Ziel-Titellänge (CJK-Zeichen)',
    'setting_target-cjk-characters_help':
      'Ziel-Zeichenanzahl für CJK-Titel, von 2 bis 40.',
    'setting_max-input-bytes_label': 'Maximale Prompt-Eingabe (Bytes)',
    'setting_max-input-bytes_help':
      'Unterhaltungen oberhalb dieses JSON-Byte-Limits werden ohne Kürzung übersprungen.',
    'setting_max-output-tokens_label': 'Maximale Ausgabe-Tokens',
    'setting_max-output-tokens_help':
      'Token-Obergrenze für die Antwort des Titelmodells, von 8 bis 128.',
    'setting_timeout-ms_label': 'Modell-Zeitlimit (ms)',
    'setting_timeout-ms_help':
      'Maximale Wartezeit für einen Titelgenerierungsaufruf, von 1000 bis 60000 ms.',
    setting_scope_label: 'Wo Titel aktualisiert werden',
    setting_scope_help:
      'Wählen Sie nur klassische Chats oder sowohl klassische Chats als auch Agentensitzungen.',
    setting_scope_classic: 'Nur klassische KI-Chats',
    setting_scope_all: 'Klassische KI-Chats und Agentensitzungen',
    'setting_min-prompts-before-retitle_label':
      'Mindestanzahl Prompts vor automatischer Aktualisierung',
    'setting_min-prompts-before-retitle_help':
      'Erforderliche Anzahl an Benutzer-Prompts, bevor automatische Themenwechsel-Prüfungen laufen.',
    ui_pinned_badge: 'Titel fixiert (manuell)',
    ui_generated_badge: 'Titel automatisch',
    ui_title_updated: 'Titel aktualisiert auf „{{title}}“',
    ui_title_unchanged: 'Der aktuelle Titel passt weiterhin zum Thema.',
    ui_title_pinned_toast:
      'Titel gegen automatische Aktualisierungen gesperrt.',
    ui_diag_ok: 'Themenfolgende Titel funktioniert ordnungsgemäß.',
    error_title_pinned:
      'Dieser Titel wurde manuell bearbeitet und wird niemals automatisch überschrieben.',
    error_input_too_large:
      'Die Prompts überschreiten das Byte-Limit. Der Titel bleibt unverändert.',
    error_not_admitted:
      'Automatische Titel sind pausiert: KI-Nutzungskontingent erreicht.',
    error_empty_title:
      'Das Modell hat einen leeren oder ungültigen Titel zurückgegeben.',
    error_permission_denied:
      'Erforderliche Berechtigungen (sessions.read, sessions.write, model.call) fehlen.',
    error_invalid_settings:
      'Die Einstellungen für die Titelgenerierung liegen außerhalb der zulässigen Grenzen.',
  },
  extDeepseekChatImport: {
    card_name: 'DeepSeek-Chat-Import',
    card_summary:
      'Ein DeepSeek-Export-ZIP in einen Arbeitsbereich Ihrer Wahl hochladen.',
    card_description:
      'Importieren Sie Chats, die Sie von der DeepSeek-Website exportiert haben. Jede Unterhaltung wird zu einem Rox-Chat mit Originaltitel, Fragen, Gedankengängen, Links und Antworten. Das erneute Importieren desselben Archivs erzeugt keine Duplikate.',
    help_overview:
      'Beim Deaktivieren der Erweiterung bleiben die importierten Chats erhalten.',
    listing_first_run: 'DeepSeek-Chats importieren',
    command_open_import: 'DeepSeek-Chats importieren',
    panel_import_title: 'DeepSeek-Chats importieren',
    page_settings_title: 'DeepSeek-Chat-Import',
    tool_import_status_title: 'DeepSeek-Importstatus',
    perm_files_read_reason:
      'Das von Ihnen ausgewählte Export-ZIP-Archiv lesen.',
    perm_documents_write_reason:
      'Für jede importierte Unterhaltung einen Chat im gewählten Arbeitsbereich erstellen.',
    setting_max_sessions_label: 'Maximale Unterhaltungen pro Import',
    setting_max_upload_bytes_label: 'Maximale Archivgröße (Bytes)',
    setting_max_entry_bytes_label: 'Maximale Eintragsgröße (Bytes)',
    setting_max_zip_entries_label: 'Maximale ZIP-Einträge',
    setting_max_title_chars_label: 'Maximale Länge von Chat-Titeln',
    dialog_file: 'Exportdatei',
    dialog_target: 'Arbeitsbereich',
    dialog_import: 'Importieren',
    dialog_progress: 'Importiere {{done}}/{{total}}',
    dialog_result:
      '{{imported}} importiert. Bereits importiert: {{existing}}. Übersprungen: {{skipped}}.',
    error_too_large: 'Das Archiv überschreitet das Größenlimit.',
    error_unsafe_path:
      'Das Archiv enthält einen Dateipfad außerhalb des Archivs. Es wurde nichts importiert.',
    error_unreadable_archive: 'Die Datei ist kein lesbares ZIP-Archiv.',
    error_missing_manifest: 'Das Archiv enthält keine manifest.json.',
    error_missing_index: 'Das Archiv enthält keine chat_session_index.json.',
    error_unsupported_version: 'Diese Exportversion wird nicht unterstützt.',
    error_no_conversations: 'Der Export listet keine Unterhaltungen auf.',
    error_target_not_found: 'Der gewählte Arbeitsbereich existiert nicht mehr.',
    error_busy: 'Ein anderer Import läuft bereits.',
    error_cancelled: 'Der Import wurde abgebrochen.',
  },
  extExternalTaskboard: {
    card_name: 'Externes Aufgabenboard',
    card_summary:
      'Issues aus GitHub, GitLab, Gitea, Linear und Jira eines Projekts als Liste und Kanban-Board.',
    card_description:
      'Verknüpfen Sie einen externen Tracker mit einem Projekt und zeigen Sie dessen Issues als Liste oder Kanban-Board mit Seitenumbruch, Cache und Synchronisierungsstatus an. Beim Wechseln des verbundenen Kontos werden alle alten zwischengespeicherten Einträge sofort gelöscht. In v0.1 schreibgeschützt.',
    help_overview:
      'Diese Version liest externe Issues, ohne sie zu verändern. Beim Kontowechsel werden zwischengespeicherte Daten des vorherigen Kontos gelöscht.',
    listing_first_run: 'Externes Aufgabenboard öffnen',
    panel_board: 'Externe Aufgaben',
    panel_settings: 'Externes Aufgabenboard',
    action_link_source: 'Externen Tracker verknüpfen',
    command_refresh: 'Externes Aufgabenboard aktualisieren',
    keyword_taskboard: 'Aufgabenboard',
    keyword_kanban: 'Kanban',
    tool_list_title: 'Zwischengespeicherte Issues externer Tracker auflisten',
    adapter_source_title: 'HTTP-Adapter für externe Tracker',
    perm_tasks_read_reason:
      'Aufgaben-Metadaten des Projekts lesen, um einen externen Tracker zu verknüpfen.',
    perm_sessions_read_reason:
      'Zwischengespeicherte externe Aufgaben für Agentensitzungen im Projekt bereitstellen.',
    perm_connections_use_reason:
      'Externe Issues über die von Ihnen gewählte Tracker-Verbindung lesen.',
    perm_network_connect_reason:
      'Offizielle APIs freigegebener Tracker-Hosts aufrufen (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Tracker',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'GitHub-Repository (owner/repo)',
    'setting_gitlab-project_label': 'GitLab-Projekt (host/group/project)',
    'setting_gitea-repo_label': 'Gitea-Repository (host/owner/repo)',
    'setting_linear-team-key_label': 'Linear-Teamschlüssel',
    'setting_jira-base-url_label':
      'Jira-Website-URL (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Jira-Projektschlüssel',
    'setting_default-layout_label': 'Standardlayout',
    layout_list: 'Liste',
    layout_board: 'Kanban-Board',
    'setting_cache-ttl-minutes_label': 'Cache-Gültigkeitsdauer (Minuten)',
    'setting_max-pages-per-sync_label': 'Maximale Seiten pro Synchronisierung',
    category_backlog: 'Backlog',
    category_todo: 'Zu erledigen',
    category_in_progress: 'In Bearbeitung',
    category_in_review: 'In Prüfung',
    category_done: 'Erledigt',
    status_idle: 'Inaktiv',
    status_syncing: 'Seite {{page}} wird synchronisiert',
    status_ok: 'Synchronisiert ({{count}} Issues, {{pages}} Seiten)',
    status_partial: 'Teilweise synchronisiert ({{count}} Issues)',
    status_stale: 'Zwischengespeicherte Daten angezeigt (veraltet)',
    status_error: 'Synchronisierung fehlgeschlagen',
    error_AUTH_REQUIRED: 'Verbinden Sie das Tracker-Konto erneut.',
    error_HOST_NOT_GRANTED:
      'Der Zugriff auf diesen Host ist nicht freigegeben.',
    error_RATE_LIMITED:
      'Ratenlimit des Trackers erreicht. Nach {{seconds}} s erneut versuchen.',
    error_PAGINATION_LOOP:
      'Der Tracker hat einen Seitenumbruch-Cursor wiederholt. Laden gestoppt.',
    error_JIRA_URL_INVALID:
      'Die Jira-URL muss eine HTTPS-Adresse auf atlassian.net sein.',
    error_permission_denied:
      'Die Erweiterung hat keine Berechtigung für den Zugriff auf Aufgaben.',
    ui_empty: 'Noch keine zwischengespeicherten externen Issues.',
  },
  extGitWorktrees: {
    card_name: 'Git-Worktrees',
    card_summary:
      'Git-Worktrees direkt aus einer Sitzung erstellen und wechseln.',
    card_description:
      'Bitten Sie um Arbeit in einem neuen Branch. Der Agent erstellt einen separaten Git-Worktree, arbeitet dort weiter und kann zum ursprünglichen Checkout zurückkehren. Ihr aktueller Checkout bleibt unverändert.',
    help_overview:
      'Beim Deaktivieren der Erweiterung werden die Tools entfernt. Vorhandene Worktrees und Branches bleiben erhalten.',
    panel_settings: 'Einstellungen für Git-Worktrees',
    adapter_worktree: 'Gemeinsamer Git-Worktree-Executor-Adapter',
    tool_enter_title: 'Git-Worktree betreten',
    tool_exit_title: 'Git-Worktree verlassen',
    card_worktree_result: 'Git-Worktree-Status',
    badge_worktree_created: 'Worktree erstellt',
    badge_worktree_entered: 'Worktree betreten',
    label_path: 'Pfad',
    label_branch: 'Branch',
    label_base_commit: 'Basis-Commit',
    perm_sessions_read_reason:
      'Das Repository-Wurzelverzeichnis und den Worktree-Status der Sitzung lesen.',
    perm_sessions_write_reason:
      'Diese Sitzung in den Worktree und wieder zurück verschieben.',
    perm_process_launch_reason:
      'Führt Git auf Ihrem Computer aus, um Worktrees zu erstellen und aufzulisten.',
    perm_files_write_reason:
      'Schreibt den neuen Checkout unter .agents/worktrees im Repository.',
    setting_directory_label: 'Worktree-Ordner im Repository',
    'setting_name-prefix_label': 'Präfix für generierte Namen',
    'setting_retain-on-archive_label':
      'Worktrees beim Archivieren einer Sitzung behalten',
    'setting_timeout-ms_label': 'Git-Befehls-Zeitlimit (ms)',
    'setting_max-output-bytes_label': 'Maximale Git-Ausgabe (Bytes)',
    error_already_exists:
      'Ein Branch oder Ordner mit diesem Namen existiert bereits. Wählen Sie einen anderen Namen oder betreten Sie den bestehenden Worktree.',
    error_not_found:
      'In diesem Repository existiert kein Worktree mit diesem Namen.',
    error_not_entered: 'Diese Sitzung befindet sich nicht in einem Worktree.',
    error_invalid_argument:
      'Der Worktree-Name oder die Startrevision ist ungültig.',
    error_command_failed:
      'Git hat einen Fehler gemeldet. Der bisher erstellte Branch und Ordner bleiben erhalten.',
    error_timeout:
      'Git wurde nicht rechtzeitig abgeschlossen. Prüfen Sie das Repository, bevor Sie es erneut versuchen.',
    error_executor_unavailable:
      'Diese Sitzung hat keinen verbundenen Computer. Koppeln Sie einen Computer in den Einstellungen, um Worktrees zu nutzen.',
  },
  extGithubAgent: {
    card_name: 'GitHub für Agenten',
    card_summary:
      'Zugelassene Repositories verbinden, ein Issue oder einen Pull Request wählen und den Kontext an einen Agenten übergeben.',
    card_description:
      'Zeigt Issues und Pull Requests aus den von Ihnen erlaubten Repositories. Wählen Sie einen Eintrag im Eingabefeld aus oder hängen Sie ein ausgewähltes Diff-Fragment an eine Agentensitzung an. Das Widerrufen eines Repositorys entfernt es sofort aus Suche und Cache.',
    help_overview:
      'Erlauben Sie mindestens ein Repository in den Einstellungen. Zwischengespeicherte Issues und Pull Requests werden alle 15 Minuten synchronisiert und bleiben auf die Zulassungsliste beschränkt.',
    listing_first_run: 'GitHub-Einträge öffnen',
    panel_items: 'GitHub',
    panel_settings: 'GitHub für Agenten',
    action_attach_selection: 'Diff-Fragment anhängen',
    command_pick_item: 'GitHub-Issue oder Pull Request auswählen',
    keyword_github: 'github',
    keyword_pr: 'Pull Request',
    tool_list_items_title: 'GitHub-Issues und Pull Requests auflisten',
    tool_get_item_title: 'GitHub-Issue oder Pull Request öffnen',
    tool_send_diff_title: 'Diff-Fragment an Agenten senden',
    perm_sessions_read_reason:
      'Die aktive Agentensitzung lesen, um Issues und Pull Requests zu verknüpfen.',
    perm_sessions_start_reason:
      'Einen Agentenlauf mit dem ausgewählten Issue, Pull Request oder Diff-Fragment starten.',
    perm_connections_use_reason:
      'Issues und Pull Requests über Ihr verknüpftes GitHub-Konto lesen.',
    perm_network_connect_reason:
      'Die GitHub-REST-API unter api.github.com aufrufen.',
    'setting_allowed-repos_label': 'Zugelassene Repositories',
    'setting_allowed-repos_help':
      'Ausdrückliche Liste von owner/repo-Einträgen. Eine leere Liste synchronisiert nichts.',
    'setting_sync-issues_label': 'Issues synchronisieren',
    'setting_sync-pull-requests_label': 'Pull Requests synchronisieren',
    'setting_max-diff-lines_label': 'Maximale Zeilen pro Diff-Fragment',
    'setting_max-diff-lines_help':
      'Maximale Zeilenanzahl in einem angehängten Diff-Fragment (20 bis 500).',
    ui_empty_allowlist:
      'Noch keine Repositories zugelassen. Fügen Sie ein Repository in den Einstellungen hinzu.',
    ui_empty_items:
      'Keine zwischengespeicherten Issues oder Pull Requests für die zugelassenen Repositories.',
    ui_revoke_repo: 'Repository widerrufen',
    ui_send_to_agent: 'An Agenten senden',
    ui_refresh: 'Aktualisieren',
    ui_diff_attached:
      '{{file}}:{{start}}-{{end}} aus {{repo}}#{{number}} angehängt',
    error_github_not_linked:
      'Verbinden Sie zuerst Ihr GitHub-Konto in den Einstellungen.',
    error_repository_not_allowed:
      'Dieses Repository steht nicht auf der Zulassungsliste.',
    error_rate_limited:
      'GitHub-Ratenlimit erreicht. Die Synchronisierung wird automatisch fortgesetzt.',
    error_permission_denied:
      'Die Erweiterung hat keine Berechtigung für diese Aktion.',
    diag_no_repos_allowed:
      'Keine Repositories zugelassen. Fügen Sie mindestens einen owner/repo-Eintrag hinzu.',
    diag_connection_missing:
      'GitHub-Verbindung oder Netzwerkzugriff ist nicht erteilt.',
  },
  extGitlabMergeRequests: {
    card_name: 'GitLab-Panel',
    card_summary: 'Merge-Request-Änderungen und -Prüfungen neben der Sitzung.',
    card_description:
      'Halten Sie einen GitLab-Merge-Request neben Ihrer Unterhaltung im Blick. Sehen Sie seinen Status, Pipeline-Jobs und den Diff am aktuellen Head. Starten Sie eine Sitzung in einem separaten Worktree, um eine Aufgabe zu isolieren.',
    help_readonly:
      'Version 1 ist schreibgeschützt. Kommentieren, genehmigen und mergen Sie in GitLab.',
    listing_first_run: 'GitLab-Merge-Request-Panel öffnen',
    panel_gitlab_mr: 'GitLab-Merge-Request',
    panel_settings: 'Einstellungen für GitLab-Panel',
    action_open_mr: 'Merge Request öffnen',
    action_start_worktree: 'Sitzung im Worktree starten',
    action_connect_gitlab: 'GitLab verbinden',
    perm_sessions_read_reason:
      'Findet Merge-Request-Links in den Tool-Ergebnissen dieser Sitzung.',
    perm_network_connect_reason:
      'Liest Merge Requests, Diffs und Pipeline-Jobs von den von Ihnen aufgeführten GitLab-Hosts.',
    perm_secrets_use_reason:
      'Verwendet eine intransparente Zugangsdaten-Referenz für die GitLab-Anmeldung. Das Token wird verschlüsselt gespeichert und niemals offengelegt.',
    setting_hosts_label: 'GitLab-Hosts',
    setting_hosts_help:
      'Fügen Sie einen selbst gehosteten Host per Namen hinzu, zum Beispiel gitlab.example.com.',
    'setting_timeout-ms_label': 'Anfrage-Zeitlimit (ms)',
    'setting_max-output-bytes_label': 'Maximale Antwortgröße (Bytes)',
    'setting_status-batch-size_label': 'Batchgröße für Statusabfragen',
    'setting_max-concurrent-requests_label': 'Maximale gleichzeitige Anfragen',
    label_ci_checks: 'CI-Prüfungen',
    label_changed_files: 'Geänderte Dateien',
    state_no_mr_linked:
      'Noch kein GitLab-Merge-Request mit dieser Sitzung verknüpft.',
    error_unauthenticated:
      'GitLab hat die Anmeldung für {{host}} abgelehnt. Verbinden Sie GitLab erneut.',
    error_unavailable: 'GitLab unter {{host}} hat nicht geantwortet.',
    error_worktree_unavailable:
      'Der Worktree-Anbieter ist nicht verfügbar. Aktivieren Sie Git-Worktrees oder versuchen Sie es erneut.',
    error_not_found:
      'Dieser Merge Request existiert nicht oder ist für Ihr Konto nicht sichtbar.',
    error_stale:
      'Der Merge Request hat sich geändert. Aktualisieren Sie, um den neuen Head zu laden.',
    error_too_large:
      'Dieser Diff ist zu groß für die Anzeige hier. Öffnen Sie ihn in GitLab.',
    error_host_not_configured:
      '{{host}} steht nicht in der Liste der GitLab-Hosts. Fügen Sie ihn in den Erweiterungseinstellungen hinzu.',
    error_host_conflict:
      '{{host}} wird bereits von der GitHub-Integration bedient.',
  },
  extImBots: {
    card_name: 'Feishu-/Lark- und QQ-Bots',
    card_summary:
      'Messaging-Bots mit Rox-Agenten verbinden. Jeder Chat erhält seine eigene Sitzung.',
    card_description:
      'Erstellen Sie beliebig viele Feishu-, Lark- und QQ-Bots. Jeder Bot hat eine eigene intransparente Geheimnisreferenz, eine eigene Zugriffsregel und einen eigenen Agenten. Jeder Chat jedes Bots hat einen getrennten Verlauf, und eine wiederholte Zustellung erzeugt niemals eine zweite Antwort.',
    tool_im_reply_title: 'Bot-Antwort senden',
    adapter_platform_title: 'IM-Bot-Plattformadapter',
    perm_external_connect_reason:
      'Für jeden Bot eine Verbindung zur Messaging-Plattform aufrechterhalten.',
    perm_secret_store_reason:
      'Jedes Bot-Geheimnis über eine intransparente Referenz anwenden, ohne dessen Wert zu lesen.',
    perm_sessions_read_reason:
      'Sitzungen prüfen, die an die jeweiligen Bot-Chats gebunden sind.',
    perm_sessions_start_reason:
      'Den gewählten Agenten eingehende Nachrichten für jeden Bot bearbeiten lassen.',
    setting_dedup_hours_label:
      'Aufbewahrungsdauer für Ereignis-Deduplizierung (Stunden)',
    setting_live_channels_label:
      'Live-Kanäle für Feishu/Lark und QQ aktivieren',
    page_title: 'Bots',
    action_add: 'Bot hinzufügen',
    action_check: 'Einrichtung prüfen',
    action_remove: 'Bot entfernen',
    field_platform: 'Plattform',
    field_app_id: 'Anwendungs-ID',
    field_secret: 'Anwendungsgeheimnis',
    field_access: 'Wer mit dem Bot sprechen darf',
    field_access_owner: 'Nur ich',
    field_access_everyone: 'Alle, die ihn erreichen können',
    field_agent: 'Agent',
    state_running: 'Verbunden',
    state_stopped: 'Gestoppt',
    state_failed: 'Verbindung fehlgeschlagen',
    state_simulator: 'Lokaler Simulator',
    error_conflict: 'Ein Bot mit dieser Anwendungs-ID existiert bereits.',
    error_configuration: 'Die Bot-Einstellungen sind unvollständig.',
    error_unavailable: 'Diese Plattform ist nicht verfügbar.',
    error_live_disabled:
      'Live-Kanäle sind ausgeschaltet. Es laufen nur lokale Simulatoren.',
    error_uncertain:
      'Die Antwort wurde möglicherweise nicht zugestellt. Prüfen Sie den Chat, bevor Sie erneut senden.',
    error_permission: 'Das Senden ist für diesen Bot ausgeschaltet.',
    help_sessions:
      'Jeder Chat jedes Bots hat seine eigene Sitzung. Senden Sie /new im Chat, um neu zu beginnen.',
  },
  extInteractiveAnswers: {
    card_name: 'Interaktive Antworten',
    card_summary:
      'Diagramme und Fragen mit Auswahloptionen direkt in Agentenantworten.',
    card_description:
      'Agenten antworten mit einem Diagramm oder einer Frage mit Auswahloptionen aus einer geprüften Ansicht. Ihre Auswahl wird einmalig an den Agenten zurückgegeben. Jede Karte besitzt eine Textversion, auch wenn diese Erweiterung ausgeschaltet ist.',
    help_text_version:
      'Öffnen Sie die Textversion unter einer Karte, um denselben Inhalt ohne Karte zu lesen.',
    tool_present_title: 'Interaktive Antwort anzeigen',
    perm_sessions_read_reason:
      'Die Agentensitzung lesen, die die Karte enthält.',
    perm_sessions_write_reason:
      'Ihre gewählte Antwort an den Agenten zurücksenden.',
    'setting_allow-charts_label': 'Diagramme zulassen',
    'setting_allow-charts_help':
      'Wenn ausgeschaltet, antworten Agenten mit Text und Tabellen statt mit Diagrammen.',
    'setting_allow-choices_label': 'Fragen mit Auswahloptionen zulassen',
    'setting_allow-choices_help':
      'Wenn ausgeschaltet, fragen Agenten in Textform und Sie antworten in Ihrer Nachricht.',
    error_invalid_input:
      'Diese Karte wurde abgelehnt: Ihr Inhalt ist ungültig.',
    error_policy_denied:
      'Dieser Kartentyp ist in den Erweiterungseinstellungen ausgeschaltet.',
    error_too_late: 'Der Agent wartet nicht mehr auf diese Antwort.',
    error_permission_revoked:
      'Antworten können nicht gesendet werden: Die Erweiterung hat die Berechtigung zum Schreiben in Sitzungen verloren.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'Linear-Issues per Schlüssel finden und als Karten öffnen.',
    card_description:
      'Nutzt Ihr Linear-Konto über den offiziellen MCP-Server von Linear. Fragen Sie ein Issue anhand seines Schlüssels ab und erhalten Sie eine Karte mit Titel, Status und zuständiger Person. In dieser Version schreibgeschützt.',
    help_overview:
      'Beim Deaktivieren der Erweiterung bleibt Ihre Linear-Verbindung erhalten. Trennen Sie sie unter Einstellungen → Integrationen.',
    listing_first_run: 'Linear-Issue öffnen',
    tool_find_issue_title: 'Linear-Issue per Schlüssel finden',
    page_settings_title: 'Linear',
    action_open_issue: 'Linear-Issue öffnen',
    action_open_in_linear: 'In Linear öffnen',
    perm_connections_use_reason:
      'Linear über die von Ihnen autorisierte offizielle MCP-Verbindung aufrufen.',
    perm_sessions_read_reason:
      'Zwischengespeicherten Issue-Status verwerfen, wenn eine Sitzung geschlossen oder aktualisiert wird.',
    perm_network_connect_reason:
      'Den gehosteten MCP-Endpunkt von Linear unter mcp.linear.app erreichen.',
    setting_issue_card_fields_label: 'Felder auf der Issue-Karte',
    setting_issue_card_fields_help:
      'Kommagetrennte Liste der anzuzeigenden Felder: state, assignee, priority, labels.',
    field_state: 'Status',
    field_assignee: 'Zuständig',
    field_priority: 'Priorität',
    status_connected: 'Verbunden',
    error_not_connected:
      'Linear ist nicht verbunden. Verbinden Sie es unter Einstellungen → Integrationen.',
    error_consent_revoked:
      'Der Zugriff auf Linear wurde für diese Erweiterung widerrufen.',
    error_issue_not_found:
      'Für Ihr Konto ist kein Issue mit diesem Schlüssel sichtbar.',
    error_invalid_key: 'Geben Sie einen Schlüssel wie ENG-123 ein.',
    error_admin_approval_required:
      'Ihr Linear-Arbeitsbereich erfordert eine Admin-Genehmigung für diese App.',
    error_upstream_unavailable:
      'Der Linear-MCP-Server ist derzeit nicht verfügbar.',
  },
  extMachineFiles: {
    card_name: 'Computerdateien',
    card_summary:
      'Dateien in einem freigegebenen Verzeichnis auf einem Computer durchsuchen, hochladen und umbenennen.',
    card_description:
      'Arbeiten Sie mit Dateien auf einem Rox-Computer oder einem gekoppelten Computer innerhalb genau eines von Ihnen freigegebenen Verzeichnisses. Laden Sie Dateien in fortsetzbaren Blöcken hoch, benennen Sie sie um, öffnen Sie sie und übergeben Sie eine Datei an den Agenten einer Sitzung.',
    help_grant:
      'Wählen Sie ein Verzeichnis aus. Die Erweiterung kann außerhalb davon nichts lesen oder ändern.',
    listing_first_run: 'Computerdateien öffnen',
    panel_machine_files: 'Computerdateien',
    panel_session_files: 'Sitzungsdateien',
    panel_settings: 'Einstellungen für Computerdateien',
    action_open: 'Datei öffnen',
    action_rename: 'Umbenennen',
    action_send_to_agent: 'An Agenten senden',
    action_upload: 'Hochladen',
    command_open: 'Computerdateien öffnen',
    adapter_files: 'Executor-Adapter für Computerdateien',
    perm_sessions_read_reason:
      'Prüfen, welche Sitzung einen Dateianhang erhält.',
    perm_sessions_write_reason:
      'Eine von Ihnen ausgewählte Datei an einen Prompt einer bearbeitbaren Sitzung anhängen.',
    perm_files_read_reason:
      'Das freigegebene Verzeichnis auflisten und die ausgewählten Dateien öffnen.',
    perm_files_write_reason:
      'Dateien hochladen, Einträge umbenennen und Ordner im freigegebenen Verzeichnis erstellen.',
    'setting_show-hidden_label': 'Versteckte Dateien anzeigen',
    'setting_chunk-size-bytes_label': 'Upload-Blockgröße',
    'setting_start-in-session-workspace_label':
      'Sitzungs-Tab im Sitzungs-Arbeitsbereich öffnen',
    state_empty_directory: 'Dieses Verzeichnis ist leer.',
    toast_renamed: 'Datei umbenannt.',
    toast_attached_to_agent: 'Datei an die Agentensitzung angehängt.',
    error_path_escape:
      'Dieser Pfad liegt außerhalb des freigegebenen Verzeichnisses.',
    error_grant_revoked: 'Der Zugriff auf dieses Verzeichnis wurde widerrufen.',
    error_name_exists: 'Ein Eintrag mit diesem Namen existiert bereits.',
    error_invalid_name: 'Dieser Name ist nicht zulässig.',
    error_machine_offline: 'Der Computer ist offline.',
    error_permission_denied:
      'Für diese Aktion ist eine Berechtigung erforderlich.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Notion-Seiten anhängen und ihre Blöcke im Chat lesen.',
    card_description:
      'Nutzt Ihr Notion-Konto über den offiziellen MCP-Server von Notion. Hängen Sie eine Seite an und stellen Sie Fragen zu ihren Blöcken. Rox liest nur Seiten, die Sie angehängt haben, und speichert keine Seiteninhalte.',
    help_overview:
      'Um Notion-Seiten in Rox-Dokumente zu kopieren, nutzen Sie „Importieren“ unter Einstellungen → Integrationen.',
    listing_first_run: 'Notion-Seite anhängen',
    action_attach_page: 'Notion-Seite anhängen',
    action_open_in_notion: 'In Notion öffnen',
    action_remove: 'Entfernen',
    tool_read_block_title: 'Notion-Block lesen',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Angehängte Seiten',
    ui_no_attached_pages: 'Noch keine Notion-Seiten angehängt.',
    perm_connections_use_reason:
      'Notion über die von Ihnen autorisierte offizielle MCP-Verbindung aufrufen.',
    perm_sessions_read_reason:
      'Zwischengespeicherte Sitzungs-Handles verwerfen, wenn eine Sitzung geschlossen wird.',
    perm_network_connect_reason:
      'Den gehosteten MCP-Endpunkt von Notion unter mcp.notion.com erreichen.',
    setting_max_block_bytes_label: 'Maximale Blockgröße (Bytes)',
    setting_max_block_bytes_help:
      'Obergrenze für den Text, der bei einem einzelnen Block-Lesevorgang zurückgegeben wird (1024 bis 65536).',
    error_not_connected:
      'Notion ist nicht verbunden. Verbinden Sie es unter Einstellungen → Integrationen.',
    error_consent_revoked:
      'Der Zugriff auf Notion wurde für diese Erweiterung widerrufen.',
    error_page_not_found:
      'Diese Seite wurde nicht gefunden oder ist nicht für Ihre Verbindung freigegeben.',
    error_page_not_attached: 'Hängen Sie die Seite an, bevor Sie sie lesen.',
    error_block_too_large: 'Dieser Block ist größer als das Limit.',
    error_upstream_unavailable:
      'Der Notion-MCP-Server ist derzeit nicht verfügbar.',
  },
  extOfficeReadonly: {
    card_name: 'Office-Dokumente (schreibgeschützt)',
    card_summary:
      'Vorschau für DOCX-, XLSX- und PPTX-Dateien ohne Änderung der Quelldatei.',
    card_description:
      'Fügt einen schreibgeschützten Viewer für Word- (DOCX), Excel- (XLSX) und PowerPoint-Dokumente (PPTX) mit deaktivierter Bearbeitung und ohne Synchronisierungssitzung hinzu. Quelldateien bleiben strikt unverändert. Auf nicht unterstützten Plattformen wird ein PDF- oder Download-Fallback geöffnet.',
    help_overview:
      'Der schreibgeschützte Modus schreibt niemals in die Quelldatei zurück und startet keine gemeinsame Bearbeitungssitzung.',
    listing_first_run: 'Lokale Office-Datei schreibgeschützt anzeigen',
    action_open: 'Schreibgeschützt öffnen',
    panel_viewer: 'Schreibgeschützter Office-Viewer',
    command_open_file: 'Eine Office-Datei von diesem Computer ansehen',
    panel_settings: 'Office-Dokumente',
    tool_inspect_title: 'Office-Datei schreibgeschützt prüfen',
    perm_documents_read_reason:
      'Die Bytes des zur Vorschau geöffneten Office-Dokuments lesen.',
    perm_files_read_reason:
      'Eine ausgewählte lokale Office-Datei lesen, ohne sie zu importieren oder zu verändern.',
    setting_default_open_label: 'Standard-Öffnungsmodus für Office-Dateien',
    setting_fallback_label:
      'Fallback-Modus auf nicht unterstützten Plattformen',
    open_ask: 'Jedes Mal fragen',
    open_readonly: 'Schreibgeschützte Vorschau',
    open_editor: 'Vollständiger Rox-Editor',
    fallback_pdf: 'PDF-Fallback anzeigen',
    fallback_download: 'Dateidownload anbieten',
    badge_readonly: 'Schreibgeschützt',
    ui_fallback_banner: 'Fallback-Modus aktiv ({{mode}}): {{reason}}',
    ui_source_hash: 'Quell-SHA-256: {{hash}}',
    ui_no_document:
      'Wählen Sie eine DOCX-, XLSX- oder PPTX-Datei für die schreibgeschützte Vorschau aus.',
    error_unsupported_platform:
      'Diese Plattform kann den nativen Office-Viewer nicht ausführen. Der Fallback-Modus ist aktiv.',
    error_unsupported_format:
      'Nur DOCX-, XLSX- und PPTX-Dateien werden unterstützt.',
    error_render_failed:
      'Der Viewer konnte dieses Dokument nicht darstellen. Der Fallback-Modus ist aktiv.',
    error_permission: 'Lesezugriff auf diese Datei ist nicht erteilt.',
    diag_no_read_permission:
      'Weder documents.read noch files.read ist erteilt.',
  },
  extProjectMemory: {
    card_name: 'Projektspeicher',
    card_summary:
      'Langfristiges Projektwissen samt Quelle speichern, gemeinsam genutzt von allen Agenten des Projekts.',
    card_description:
      'Agenten speichern Fakten, Entscheidungen und Abläufe im Speicher des aktuellen Projekts. Jeder Eintrag behält Quelle und Autor. Jeder Agent desselben Projekts kann ihn abrufen; benachbarte Projekte sehen ihn nie. Gelöschte Einträge sind von jedem künftigen Abruf ausgeschlossen.',
    help_overview:
      'Bitten Sie einen Agenten, sich einen Fakt zu merken, oder nutzen Sie „Im Projekt merken“ bei einer Nachricht. Der Speicher ist strikt pro Projekt isoliert.',
    listing_first_run: 'Projektspeicher öffnen',
    panel_memory: 'Projektspeicher',
    panel_settings: 'Projektspeicher',
    action_remember: 'Im Projekt merken',
    tool_search_title: 'Projektspeicher durchsuchen',
    tool_add_title: 'Im Projektspeicher sichern',
    tool_get_title: 'Projektspeicher-Eintrag lesen',
    tool_forget_title: 'Projektspeicher-Eintrag löschen',
    perm_sessions_read_reason:
      'Das Projekt der aktuellen Sitzung ermitteln und den Projektspeicher-Katalog anhängen.',
    perm_documents_read_reason:
      'Projekt-Metadaten lesen, um den Speicher in einem Projekt anzuzeigen.',
    perm_messages_read_reason:
      'Die ausgewählte Nachrichtenreferenz als Herkunft des Eintrags erfassen.',
    'setting_inject-catalog_label':
      'Speicherübersicht zu Agentenanweisungen hinzufügen',
    'setting_catalog-max-chars_label':
      'Größenlimit der Katalogübersicht (Zeichen)',
    'setting_catalog-max-chars_help':
      'Maximale Zeichenanzahl, die in Agentenanweisungen eingefügt wird (500 bis 3.900).',
    'setting_agents-may-write_label': 'Agenten dürfen Einträge speichern',
    'setting_max-results_label': 'Standardlimit für Suchergebnisse',
    'setting_max-results_help':
      'Maximale Einträge, die standardmäßig pro Suchaufruf zurückgegeben werden (5 bis 100).',
    kind_fact: 'Fakt',
    kind_preference: 'Präferenz',
    kind_decision: 'Entscheidung',
    kind_procedure: 'Ablauf',
    kind_episode: 'Episode',
    kind_reference: 'Referenz',
    ui_empty: 'Noch keine Einträge im Projektspeicher.',
    ui_open_project_first:
      'Öffnen Sie ein Projekt, um dessen Speicher anzuzeigen.',
    ui_delete_record: 'Eintrag löschen',
    ui_source_label: 'Quelle: {{source}}',
    error_project_context_required:
      'Öffnen Sie ein Projekt, um den Projektspeicher zu verwenden.',
    error_name_exists:
      'Ein Eintrag mit diesem Namen existiert in diesem Projekt bereits.',
    error_not_found_in_scope:
      'Speichereintrag wurde in diesem Projekt nicht gefunden.',
    error_secret_detected:
      'Der Text sieht wie ein Geheimnis aus. Es wurde nichts gespeichert.',
    error_unsafe_content:
      'Der Text sieht wie eine Prompt-Injection aus. Es wurde nichts gespeichert.',
    error_version_conflict:
      'Der Eintrag wurde gleichzeitig geändert. Lesen Sie ihn erneut und versuchen Sie es noch einmal.',
    error_permission_denied:
      'Die Erweiterung hat keine Berechtigung für diese Aktion.',
  },
  extProviderLimits: {
    card_name: 'Anbieterlimits',
    card_summary:
      'Verbleibendes Kontingent, Quelle und Zurücksetzungszeit pro Anbieter.',
    card_description:
      'Zeigt das Kontingent jedes verbundenen Anbieters nebeneinander in einer kompakten Leiste mit verbleibendem Prozentsatz, Datenquelle und Zurücksetzungszeit. Liegt für einen Anbieter kein Messwert vor, wird „Unbekannt“ mit dem Zeitpunkt der letzten Aktualisierung angezeigt, statt null zu erfinden.',
    help_overview:
      'Ein Anbieter zeigt „Unbekannt“, bis ein Messwert empfangen wird. API-Zugangsdaten werden ausschließlich über eine intransparente Host-Geheimnisreferenz referenziert.',
    listing_first_run: 'Anbieterlimits-Leiste öffnen',
    panel_limits: 'Anbieterlimits',
    panel_settings: 'Anbieterlimits',
    command_refresh: 'Anbieterlimits aktualisieren',
    perm_connections_use_reason:
      'Verbundene Anbieter auflisten und ihre Kontingent-Snapshots lesen.',
    perm_network_connect_reason:
      'DeepSeek-Kontostand über api.deepseek.com abrufen.',
    perm_secrets_use_reason:
      'Die Kontostandsabfrage mit einer intransparenten, vom Host angewendeten Geheimnisreferenz autorisieren. Die Erweiterung sieht das Geheimnis nie.',
    setting_compact_window_label: 'Zeitfenster in der Kompaktansicht',
    setting_warn_at_label: 'Warnschwelle (%)',
    setting_deepseek_ref_label: 'DeepSeek-Geheimnisreferenz',
    setting_deepseek_ref_help:
      'Intransparente, von Rox verwaltete Geheimnisreferenz-ID; Klartext-Schlüssel werden abgelehnt.',
    setting_deepseek_budget_label: 'DeepSeek-Aufladebudget (USD)',
    window_weekly: 'Wöchentlich',
    window_five_hour: 'Fünf Stunden',
    value_unknown: 'Unbekannt',
    value_left: '{{percent}} % übrig',
    value_resets: 'Wird zurückgesetzt: {{time}}',
    value_last_update: 'Letzte Aktualisierung: {{time}}',
    value_never: 'nie',
    value_source: 'Quelle: {{source}}',
    level_normal: 'Normal',
    level_warn: 'Warnung',
    level_critical: 'Kritisch',
    level_unknown: 'Unbekannt',
    error_key_rejected: 'Der Anbieter hat die Zugangsdaten abgelehnt.',
    error_no_permission:
      'Netzwerk- oder Geheimniszugriff für diesen Anbieter ist nicht erteilt.',
    error_unreachable:
      'Der Anbieter hat nicht geantwortet. Der letzte bekannte Messwert wird angezeigt.',
    diag_no_permissions:
      'Keine Berechtigungen zum Auslesen von Anbietern erteilt.',
    diag_raw_secret_rejected:
      'Die konfigurierte Referenz sieht wie ein Klartext-API-Schlüssel aus statt einer intransparenten Geheimnisreferenz.',
    ui_refresh_done: 'Anbieterlimits aktualisiert',
    ui_no_providers: 'Keine verbundenen Anbieter konfiguriert',
  },
  extRalphLoops: {
    card_name: 'Ralph-Schleifen',
    card_summary: 'Ein neuer Subagent für jede Iteration.',
    card_description:
      'Starten Sie eine Ralph-Schleife mit einem Ziel. Rox startet für jede Runde einen frischen Agenten, der nur das Ziel und den begrenzten vorherigen Bericht erhält. Die Schleife endet bei Abschluss, Blockade, Rundenlimit oder vorzeitigem Stopp.',
    help_overview:
      'Der Abschluss richtet sich nach dem Bericht des ausführenden Agenten. Jede Runde startet eine isolierte Agentensitzung und zählt gegen das globale Rundenbudget.',
    listing_task: 'Ralph-Iterationen mit jeweils frischem Agenten ausführen',
    listing_example:
      'Zwei explizite Durchläufe mit getrennten Subagenten-Sitzungen, globalem Budgetlimit und vorzeitigem Stopp ausführen.',
    listing_cap_fresh_agent:
      'Frische isolierte Subagenten-Sitzung in jeder Runde',
    listing_cap_budget:
      'Globale Rundenobergrenze und begrenzte Übergabeberichte',
    listing_cap_stop:
      'Vorzeitiger Stopp hält die aktive Runde an und verhindert weitere Durchläufe',
    listing_first_run: 'Aktive Ralph-Schleife stoppen',
    kw_ralph: 'ralph',
    kw_loop: 'Schleife',
    kw_iteration: 'Iteration',
    kw_stop: 'Stopp',
    tool_ralph_title: 'Ralph-Schleife ausführen',
    tool_ralph_report_title: 'Ralph-Rundenbericht übermitteln',
    command_stop_ralph: 'Ralph-Schleife stoppen',
    panel_settings: 'Ralph-Schleifen',
    perm_sessions_read_reason:
      'Informationen der aufrufenden Sitzung und Rundenberichte lesen.',
    perm_sessions_start_reason:
      'Pro Runde eine frische Agentensitzung bis zum konfigurierten Limit starten.',
    perm_sessions_write_reason:
      'Aktive Rundensitzungen stoppen, die von dieser Schleife gestartet wurden.',
    perm_agents_delegate_reason:
      'Isolierte Iterationsrunden aus der aktuellen Sitzung delegieren.',
    'setting_max-rounds_label': 'Rundenlimit',
    'setting_max-rounds_help':
      'Standard-Rundenzahl und Obergrenze, die eine einzelne Anfrage anfordern darf (1–256).',
    'setting_max-handoff-chars_label':
      'Maximale Länge des Übergabeberichts (Zeichen)',
    'setting_max-handoff-chars_help':
      'Größter strukturierter Bericht, der zwischen aufeinanderfolgenden Runden übergeben wird.',
    'setting_max-result-chars_label':
      'Maximale Länge des Endergebnisses (Zeichen)',
    'setting_max-result-chars_help':
      'Obergrenze für das endgültige serialisierte Ralph-Ergebnis.',
    'setting_agent-id_label': 'Rundenagent',
    'setting_agent-id_help':
      'Leer lassen, um den Agenten der aufrufenden Sitzung zu verwenden.',
    ui_status_running: 'Läuft (Runde {{rounds}})',
    ui_status_complete: 'Abgeschlossen (Runden: {{rounds}})',
    ui_status_blocked: 'Blockiert (Runden: {{rounds}})',
    'ui_status_budget-limited': 'Rundenlimit erreicht: {{rounds}}',
    ui_status_aborted: 'In Runde {{rounds}} gestoppt',
    'ui_status_round-failed': 'Runde {{rounds}} ohne Bericht fehlgeschlagen',
    ui_agents_started: 'Frische Sitzungen gestartet: {{count}}',
    ui_stop: 'Stoppen',
    ui_stop_requested: 'Stopp für die aktive Ralph-Schleife angefordert.',
    ui_no_active_run: 'Keine aktive Ralph-Schleife zum Stoppen vorhanden.',
    aria_ralph_card: 'Ausführungsstatus der Ralph-Schleife',
    aria_stop_ralph: 'Diese Ralph-Schleife stoppen',
    aria_settings_page: 'Einstellungen für Ralph-Schleifen',
    diag_sessions_read_missing:
      'Die Berechtigung sessions.read wurde widerrufen.',
    diag_sessions_start_missing:
      'Die Berechtigung sessions.start wurde widerrufen.',
    diag_sessions_write_missing:
      'Die Berechtigung sessions.write wurde widerrufen.',
    diag_max_rounds_invalid:
      'Das Rundenlimit muss eine ganze Zahl zwischen 1 und 256 sein.',
    error_round_failed: 'Runde {{round}} endete ohne Bericht.',
    error_invalid_result:
      'Eine Runde hat einen Bericht zurückgegeben, der nicht dem Schema entspricht.',
    error_args_invalid:
      'Das Ziel ist leer oder das Rundenlimit liegt außerhalb von 1..{{max}}.',
    error_aborted: 'Die Ralph-Schleife wurde gestoppt.',
  },
  extReadAloud: {
    card_name: 'Vorlesen',
    card_summary:
      'Eine einzelne Assistentenantwort anhören und die Wiedergabe jederzeit stoppen.',
    card_description:
      'Fügt die Steuerungen „Vorlesen“ und „Vorlesen stoppen“ für abgeschlossene Assistentenantworten hinzu. Nur sichtbarer Text der einzelnen gewählten Antwort wird an die Sprachsynthese gesendet — benachbarte Nachrichten, Codeblöcke, Tabellen, Tool-Aufrufe, Gedankengänge und verborgene Felder werden niemals gesendet.',
    help_overview:
      'Gerätestimmen halten die Sprachsynthese auf Ihrem Computer. Rox-Cloud-Stimmen erfordern eine ausdrückliche Berechtigung.',
    listing_first_run: 'Aktuelle Vorlesewiedergabe stoppen',
    action_read: 'Vorlesen',
    action_stop: 'Vorlesen stoppen',
    panel_settings: 'Vorlesen',
    tool_plan_title: 'Sprachsegmente für eine Nachricht planen',
    perm_messages_read_reason:
      'Sichtbaren Text der einzelnen von Ihnen ausgewählten Assistentenantwort lesen.',
    perm_connections_use_reason:
      'Sprache über Rox-Cloud-Stimmen synthetisieren, sofern aktiviert.',
    setting_synthesizer_label: 'Stimmenquelle',
    setting_voice_label: 'Stimme',
    setting_segment_seconds_label: 'Ziel-Segmentlänge (Sekunden)',
    synth_device: 'Dieses Gerät',
    synth_cloud: 'Rox-Cloud',
    error_permission:
      'Vorlesen ist ausgeschaltet. Erlauben Sie den Zugriff auf die ausgewählte Antwort.',
    error_unavailable: 'Auf diesem Gerät ist keine Sprachstimme verfügbar.',
    error_synthesis:
      'Sprachsynthese fehlgeschlagen. Klicken Sie erneut, um es noch einmal zu versuchen.',
    diag_missing_message_read:
      'Die Berechtigung messages.read ist nicht erteilt; Vorlesen kann Antworten nicht lesen.',
    ui_stopped: 'Vorlesen gestoppt',
    ui_started: 'Antwort wird vorgelesen',
  },
  extRussianGlossary: {
    card_name: 'Russische Erklärungen',
    card_summary:
      'Lokales russisches Glossar für Befehle und Hinweise von Drittanbieter-Erweiterungen mit Original-gegen-Russisch-Vergleich.',
    card_description:
      'Zeigt eine lokale russische Erklärung neben dem englischen Originaltext für Beschreibungen, Befehle und Hinweise von Drittanbieter-Erweiterungen an. Befehle, Flags, Pfade und Produktnamen bleiben unverändert. Das integrierte Russisch in Rox hängt nicht von dieser Erweiterung ab, und weder Protokolle noch Felder, Nachrichten oder Code werden jemals an einen Übersetzer gesendet.',
    help_overview:
      'Diese Erweiterung deklariert keinerlei Netzwerkberechtigungen. Alle Glossarabfragen bleiben lokal in Ihrem Profil.',
    listing_first_run: 'Russisches Glossar öffnen',
    panel_glossary: 'Russische Erklärungen',
    panel_settings: 'Russische Erklärungen',
    command_lookup: 'Russische Erklärung nachschlagen',
    tool_glossary_lookup_title: 'Eintrag im russischen Glossar nachschlagen',
    setting_enabled_label:
      'Russische Erklärungen auf Drittanbieter-Karten anzeigen',
    'setting_show-original-first_label':
      'Originaltext vor der russischen Formulierung anzeigen',
    setting_preserve_label: 'Zusätzliche Namen unverändert lassen',
    setting_preserve_help:
      'Ein Bezeichner oder Markenname pro Zeile (max. 2.000 Zeichen).',
    ui_original_label: 'Original',
    ui_russian_label: 'Russische Erklärung',
    ui_no_translation: 'Noch keine lokale russische Erklärung',
    ui_privacy_note:
      'Nur lokales Glossar: kein Netzwerkzugriff; Protokolle, Felder, Nachrichten und Code sind ausgeschlossen.',
    error_not_eligible:
      'Ausgeschlossene Quelle: Protokolle, Formularfelder, Chatnachrichten und Code werden niemals übersetzt.',
    error_fragment_lost:
      'In der russischen Formulierung fehlte ein geschützter Befehl oder Name, weshalb sie abgelehnt wurde.',
    error_entry_too_long: 'Glossartext ist auf 2.400 Zeichen begrenzt.',
    diag_disabled_by_setting:
      'Russische Erklärungen sind in den Erweiterungseinstellungen pausiert.',
  },
  extSessionCollab: {
    card_name: 'Geteilte Sitzungen',
    card_summary:
      'Nur-Lesen-, eingeschränkte Schreib- und Fork-Freigaben für Agentensitzungen.',
    card_description:
      'Teilen Sie eine Agentensitzung mit Teammitgliedern per Nur-Lesen- oder eingeschränktem Schreibzugriff und steuern Sie getrennt, ob eine eigene Kopie erstellt werden darf. Das Widerrufen des Zugriffs schließt deren Stream sofort und blockiert den erneuten Beitritt.',
    help_overview:
      'Öffnen Sie „Zusammenarbeiten“ in einer Ihrer Sitzungen, um Zugriffsstufen, Fork-Freigaben und das Prüfprotokoll zu verwalten. Beim Deaktivieren der Erweiterung werden die Zusammenarbeits-Steuerelemente entfernt, während Basisfreigaben und bestehende Kopien erhalten bleiben.',
    listing_first_run: 'Eigene Kopie einer geteilten Sitzung erstellen',
    action_collaborate: 'Zusammenarbeiten',
    panel_collab: 'Sitzungszusammenarbeit',
    panel_settings: 'Geteilte Sitzungen',
    command_fork_session: 'Eigene Kopie erstellen (Sitzung forken)',
    keyword_fork: 'Fork',
    keyword_share: 'Teilen',
    tool_collab_status_title: 'Zusammenarbeitsstatus prüfen',
    perm_sessions_read_reason:
      'Die Sitzung lesen und auflisten, wer Zugriff darauf hat.',
    perm_sessions_write_reason:
      'Freigabestufen aktualisieren, Zugriff widerrufen oder Prompts mit eingeschränktem Schreibzugriff senden.',
    perm_sessions_start_reason:
      'Ihre eigene Kopie einer geteilten Sitzung erstellen, wenn Forken erlaubt ist.',
    'setting_default-tier_label': 'Standard-Zugriffsstufe',
    'setting_default-tier_help':
      'Anfängliche Zugriffsstufe beim Teilen einer Sitzung.',
    'setting_allow-fork-by-default_label':
      'Erstellen einer Kopie standardmäßig erlauben',
    'setting_allow-fork-by-default_help':
      'Ob neue Freigaben Teammitgliedern erlauben, abgeschlossene Verläufe zu forken.',
    'setting_share-ttl-hours_label':
      'Standard-Ablaufzeit für Freigaben (Stunden)',
    'setting_share-ttl-hours_help':
      'Stunden bis zum automatischen Ablauf einer Freigabe (0 bedeutet kein Ablauf, max. 720).',
    'setting_max-active-shares_label': 'Maximale aktive Freigaben pro Sitzung',
    'setting_max-active-shares_help':
      'Obergrenze für aktive Mitwirkende pro Sitzung, von 1 bis 100.',
    tier_view: 'Nur lesen',
    tier_write: 'Eingeschränktes Schreiben',
    switch_fork: 'Erstellen einer Kopie erlauben',
    action_grant: 'Zugriff teilen',
    action_fork: 'Eigene Kopie erstellen',
    action_revoke: 'Zugriff widerrufen',
    ui_user_placeholder: 'Benutzer-ID des Mitwirkenden…',
    ui_user_aria: 'Benutzer-ID des Mitwirkenden',
    ui_shares_heading: 'Aktive Mitwirkende',
    ui_no_shares: 'Keine aktiven Freigaben für diese Sitzung.',
    ui_audit_heading: 'Zugriffs-Prüfprotokoll',
    ui_no_audit: 'Noch keine Prüfereignisse aufgezeichnet.',
    ui_open_session_first:
      'Öffnen Sie eine Agentensitzung, um die Zusammenarbeit zu verwalten.',
    ui_fork_allowed_badge: 'Forken erlaubt',
    ui_fork_blocked_badge: 'Forken deaktiviert',
    ui_diag_ok: 'Geteilte Sitzungen funktioniert ordnungsgemäß.',
    error_write_refused: 'Diese Freigabe ist nur zum Lesen.',
    error_fork_refused:
      'Die Eigentümerin oder der Eigentümer hat Kopien nicht erlaubt.',
    error_revoked: 'Der Zugriff auf diese Sitzung wurde widerrufen.',
    error_expired: 'Diese Freigabe ist abgelaufen.',
    error_permission_denied:
      'Erforderliche Sitzungsberechtigungen für die Zusammenarbeit fehlen.',
    error_invalid_settings:
      'Die Zusammenarbeitseinstellungen liegen außerhalb der zulässigen Grenzen.',
  },
  extSessionEnvironment: {
    card_name: 'Sitzungsumgebung',
    card_summary:
      'Tool-Aufrufe einer Sitzung auf einem freigegebenen SSH-Host in einem gewählten Verzeichnis ausführen.',
    card_description:
      'Fügt Agentensitzungen eine Auswahl für SSH-Host und Arbeitsverzeichnis hinzu. Host-Aliase müssen ausdrücklich freigegeben und ihre SSH-Schlüssel hinterlegt sein. Bei Verbindungsabbruch schlagen Tool-Aufrufe sauber fehl und es erfolgt niemals ein Rückfall auf lokale Ausführung.',
    help_overview:
      'Fügen Sie SSH-Host-Aliase und SHA256-Fingerabdrücke in den Einstellungen hinzu. Bricht die SSH-Verbindung ab, bleibt die Sitzung an diesen Host gebunden und lehnt Ausführungen ab, bis sie wieder verbunden oder von Ihnen zurückgesetzt wird.',
    listing_first_run: 'Panel für Sitzungsumgebung öffnen',
    adapter_ssh_env: 'Executor für SSH-Sitzungsumgebung',
    action_choose_env: 'SSH-Umgebung wählen',
    panel_environment: 'Sitzungsumgebung',
    panel_settings: 'SSH-Hosts',
    perm_sessions_read_reason:
      'Die aktive Agentensitzung und ihre Umgebungsauswahl lesen.',
    perm_sessions_write_reason:
      'Den gewählten SSH-Host und das Verzeichnis in der Sitzung speichern.',
    perm_process_launch_reason:
      'Den lokalen OpenSSH-Client auf dem gekoppelten Desktop-Computer aufrufen.',
    perm_network_connect_reason:
      'Eine SSH-Verbindung ausschließlich zu freigegebenen Hosts öffnen.',
    perm_files_read_reason:
      'Auf Anfrage Host-Aliase aus Ihrer SSH-Konfiguration lesen.',
    setting_hosts_label: 'Zulässige SSH-Host-Aliase',
    setting_hosts_help:
      'Kommagetrennte SSH-Aliase, die zur Auswahl zulässig sind. Leer bedeutet keine.',
    setting_host_keys_label: 'Hinterlegte SSH-Host-Schlüssel',
    setting_host_keys_help:
      'Semikolongetrennte Einträge im Format host=SHA256:...',
    setting_connect_timeout_label: 'Verbindungs-Zeitlimit (ms)',
    label_local_machine: 'Lokaler Computer',
    ui_host: 'Host: {{host}}',
    ui_cwd: 'Verzeichnis: {{cwd}}',
    ui_status_connected: 'Verbunden',
    ui_status_disconnected: 'Getrennt (kein lokaler Rückfall)',
    ui_status_revoked: 'Freigabe widerrufen',
    error_unreachable:
      '{{host}} ist nicht erreichbar. Es wurde nichts lokal ausgeführt.',
    error_host_key:
      'Der SSH-Schlüssel von {{host}} ist unbekannt oder hat sich geändert. Prüfen Sie zuerst den Fingerabdruck.',
    error_not_directory: '{{host}} hat kein solches Verzeichnis.',
    error_unknown_host: 'Host {{host}} steht nicht auf der Zulassungsliste.',
    diag_no_hosts: 'Es sind noch keine SSH-Hosts freigegeben.',
    diag_missing_ssh_perms:
      'SSH-Ausführungsberechtigungen (process.launch / network.connect) sind nicht erteilt.',
    ui_selected_toast: 'Sitzungsumgebung aktualisiert',
  },
  extSessionHandoff: {
    card_name: 'Sitzungsübergabe',
    card_summary:
      'Einen ausgewählten Teil einer Sitzung samt Verweis auf das Original an einen anderen Agenten oder Computer übergeben.',
    card_description:
      'Setzen Sie die Arbeit in einer neuen Sitzung auf einem anderen Anbieter oder Computer fort. Wählen Sie den Durchgangsbereich aus, prüfen Sie, was enthalten und was ausgeschlossen ist, und bestätigen Sie. Ein erneutes Ausführen erzeugt keine Duplikate, und Zugangsdaten oder unberechtigte Dateien werden immer ausgeschlossen.',
    help_overview:
      'Die Vorschau zeigt alle ausgeschlossenen Zugangsdaten und unzugänglichen Anhänge an, bevor Sie die Übergabe bestätigen.',
    listing_first_run: 'Sitzungsübergabe starten',
    panel_handoff: 'Übergeben',
    panel_settings: 'Sitzungsübergabe',
    action_handoff_up_to_here: 'Bis hierhin übergeben',
    command_start_handoff: 'Sitzungsbereich übergeben',
    keyword_handoff: 'Übergabe',
    keyword_transfer: 'Übertragung',
    tool_preview_title: 'Vorschau der Sitzungsübergabe',
    tool_start_title: 'Bestätigte Sitzungsübergabe starten',
    perm_sessions_read_reason:
      'Den ausgewählten Durchgangsbereich der Quellsitzung lesen, um das Übergabedokument zu erstellen.',
    perm_sessions_start_reason:
      'Die empfangende Sitzung auf dem gewählten Agenten oder Computer öffnen.',
    perm_files_read_reason:
      'Dateien aus dem gewählten Bereich anhängen, die Sie öffnen dürfen.',
    'setting_default-target-agent_label': 'Standard-Zielagent',
    'setting_include-tool-output_label':
      'Tool-Ausgaben in das Übergabedokument aufnehmen',
    'setting_max-document-chars_label':
      'Maximale Größe des Übergabedokuments (Zeichen)',
    'setting_require-explicit-confirmation_label':
      'Ausdrückliche Bestätigung vor dem Erstellen der Zielsitzung verlangen',
    preview_title: 'Übergabe prüfen',
    preview_excluded: 'Ausgeschlossen',
    preview_confirm: 'Übergabe bestätigen',
    status_created: 'Übergeben',
    status_picked_up: 'Übernommen',
    status_failed: 'Nicht übernommen',
    card_from: 'Fortgesetzt aus {{session}}',
    card_to: 'Fortgesetzt in {{session}}',
    excluded_credential: 'Sieht wie Zugangsdaten aus',
    excluded_no_access: 'Kein Zugriff auf diese Datei',
    excluded_too_large: 'Gekürzt für das Dokumentgrößenlimit',
    error_confirmation_required:
      'Vor der Übergabe ist eine ausdrückliche Bestätigung erforderlich.',
    error_permission_denied:
      'Die Erweiterung hat keine Berechtigung für diese Übergabe.',
  },
  extSessionResume: {
    card_name: 'Sitzungsfortsetzung',
    card_summary:
      'Setzt einen Durchgang fort, der durch einen Neustart unterbrochen wurde.',
    card_description:
      'Wenn ein Neustart einen Agenten mitten im Durchgang unterbricht, setzt Rox diesen Durchgang einmal automatisch fort. Schlägt derselbe Durchgang ein zweites Mal fehl, bittet Rox um eine ausdrückliche manuelle Bestätigung, damit keine Endlosschleife entstehen kann.',
    help_overview:
      'Die automatische Fortsetzung läuft höchstens einmal pro Unterbrechungskette. Nach einem zweiten Fehlschlag wählen Sie selbst, welche Sitzungen fortgesetzt oder verworfen werden.',
    listing_task:
      'Unterbrochene Durchgänge nach einem Neustart wiederherstellen',
    listing_example:
      'Einen unterbrochenen Durchgang einmal automatisch fortsetzen und nach einem zweiten Fehlschlag um Bestätigung bitten.',
    listing_cap_auto_once:
      'Automatische idempotente Wiederherstellung einmal nach einem Neustart',
    listing_cap_no_loop:
      'Zweiter Fehlschlag erfordert ausdrückliche manuelle Bestätigung (keine Endlosschleife)',
    listing_cap_recovery_card:
      'Wiederherstellungskarte zum Fortsetzen ausgewählter Sitzungen oder Verwerfen',
    listing_first_run: 'Unterbrochene Sitzungen fortsetzen',
    kw_resume: 'fortsetzen',
    kw_recovery: 'Wiederherstellung',
    kw_restart: 'Neustart',
    tool_resume_status_title: 'Status der Sitzungsfortsetzung',
    panel_recovery: 'Unterbrochene Sitzungen',
    panel_settings: 'Sitzungsfortsetzung',
    command_continue_interrupted: 'Unterbrochene Sitzungen fortsetzen',
    perm_sessions_read_reason:
      'Sitzungen finden, deren letzter Durchgang durch einen Neustart unterbrochen wurde.',
    perm_sessions_write_reason:
      'Einen Fortsetzungs-Prompt senden, um eine unterbrochene Sitzung wieder aufzunehmen.',
    setting_policy_label: 'Nach einem Neustart',
    setting_policy_help:
      'Was geschehen soll, wenn ein Sitzungsdurchgang zum ersten Mal unterbrochen wird.',
    setting_policy_resume: 'Einmal automatisch fortsetzen',
    setting_policy_ask: 'Vor dem Fortsetzen fragen',
    setting_policy_off: 'Nichts tun',
    'setting_repeat-policy_label': 'Nach einem zweiten Fehlschlag',
    'setting_repeat-policy_help':
      'Was geschehen soll, wenn ein fortgesetzter Durchgang erneut unterbrochen wird.',
    'setting_repeat-policy_ask': 'Ausdrückliche Bestätigung verlangen',
    'setting_repeat-policy_off': 'Stoppen und Markierung löschen',
    setting_concurrency_label: 'Gleichzeitige Wiederherstellungen',
    setting_concurrency_help:
      'Maximale Anzahl unterbrochener Sitzungen, die gleichzeitig fortgesetzt werden (1–4).',
    'setting_selection-limit_label': 'Limit für Einzelauswahl',
    'setting_selection-limit_help':
      'Maximale Anzahl einzeln aufgelisteter Sitzungen in der Wiederherstellungskarte (1–50).',
    ui_card_title: 'Unterbrochene Sitzungen fortsetzen?',
    ui_card_continue: 'Ausgewählte fortsetzen',
    ui_card_dismiss: 'Nicht fortsetzen',
    ui_no_interrupted:
      'Keine unterbrochenen Sitzungen warten auf Wiederherstellung.',
    ui_resume_confirmed:
      'Ausgewählte Sitzungen wurden zum Fortsetzen eingereiht.',
    ui_resume_dismissed: 'Unterbrochene Sitzungen verworfen.',
    'ui_status_awaiting-decision': 'Wartet auf Bestätigung',
    ui_status_queued: 'In Warteschlange',
    ui_status_resuming: 'Wird fortgesetzt',
    ui_status_resumed: 'Fortgesetzt',
    ui_status_failed: 'Konnte nicht fortgesetzt werden',
    aria_recovery_card: 'Entscheidungskarte zur Sitzungswiederherstellung',
    aria_recovery_panel: 'Seitenpanel für unterbrochene Sitzungen',
    aria_settings_page: 'Einstellungen für Sitzungsfortsetzung',
    aria_select_session: 'Sitzung {{title}} zum Fortsetzen auswählen',
    aria_continue_selected: 'Ausgewählte unterbrochene Sitzungen fortsetzen',
    aria_dismiss_all: 'Unterbrochene Sitzungen nicht fortsetzen',
    diag_sessions_read_missing:
      'Die Berechtigung sessions.read wurde widerrufen.',
    diag_sessions_write_missing:
      'Die Berechtigung sessions.write wurde widerrufen; Sitzungen können nicht fortgesetzt werden.',
    diag_concurrency_invalid:
      'Gleichzeitige Wiederherstellungen müssen eine ganze Zahl zwischen 1 und 4 sein.',
    error_busy: 'Die Sitzung läuft bereits.',
    error_failed: 'Konnte nicht fortgesetzt werden: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Sitzungssuche',
    card_summary:
      'Frühere Agentensitzungen per Suchbegriff im Rahmen Ihrer Zugriffsrechte finden.',
    card_description:
      'Ermöglicht Ihnen und dem Agenten, frühere Sitzungen nach einem Ausdruck zu durchsuchen und direkt zur gefundenen Nachricht zu springen. Ergebnisse und Autovervollständigungs-Vorschläge stammen ausschließlich aus Sitzungen, die Sie bereits öffnen können.',
    help_overview:
      'Nutzen Sie den Suchbefehl oder lassen Sie den Agenten Sitzungssuch-Tools aufrufen. Fremde Sitzungen erscheinen niemals in Ergebnissen oder Vorschlägen, und die integrierte Rox-Suche bleibt bei Deaktivierung verfügbar.',
    listing_first_run: 'Sitzungssuche öffnen',
    panel_results: 'Sitzungssuche',
    panel_settings: 'Sitzungssuche',
    command_open_search: 'Frühere Sitzungen durchsuchen',
    keyword_search: 'Suche',
    keyword_history: 'Verlauf',
    tool_session_search_title: 'Frühere Sitzungen durchsuchen',
    tool_session_event_search_title: 'Sitzungsnachrichten durchsuchen',
    tool_session_event_read_title: 'Gefundene Nachricht lesen',
    perm_sessions_read_reason:
      'Frühere Nachrichten per Ausdruck in Sitzungen finden, die Sie bereits öffnen können.',
    'setting_max-search-results_label': 'Maximale Ergebnisse',
    'setting_max-search-results_help':
      'Obergrenze für zurückgegebene Treffer pro Anfrage, von 1 bis 100.',
    'setting_search-timeout-ms_label': 'Such-Zeitlimit (ms)',
    'setting_search-timeout-ms_help':
      'Maximale Wartezeit auf Suchergebnisse, von 1000 bis 30000 ms.',
    setting_scope_label: 'Suchbereich',
    setting_scope_help:
      'Treffer auf das aktuelle Projekt beschränken oder alle Sitzungen durchsuchen, die Sie öffnen können.',
    setting_scope_same_project: 'Nur aktuelles Projekt',
    setting_scope_all_accessible: 'Alle zugänglichen Sitzungen',
    'setting_highlight-context-lines_label': 'Kontextzeilen rund um Treffer',
    'setting_highlight-context-lines_help':
      'Anzahl der umgebenden Zeilen in Vorschauen, von 1 bis 10.',
    ui_query_placeholder: 'Nachrichten in früheren Sitzungen durchsuchen…',
    ui_query_aria: 'Frühere Sitzungen nach Ausdruck durchsuchen',
    ui_search_button: 'Suchen',
    ui_suggestions_label: 'Vorschläge',
    ui_results_count: '{{count}} Treffer',
    ui_jump_to_message: 'Zur Nachricht springen',
    ui_selected_message: 'Nachricht {{messageId}} in {{sessionId}} ausgewählt',
    ui_empty_results:
      'Nichts gefunden. Grenzen Sie den Suchbegriff ein oder erweitern Sie den Suchbereich.',
    ui_capped_results: 'Zu viele Ergebnisse. Grenzen Sie den Suchbegriff ein.',
    ui_recent_queries: 'Letzte Suchen',
    ui_clear_recent: 'Letzte Suchen löschen',
    ui_scope_badge: 'Bereich: {{scope}}',
    ui_diag_ok: 'Sitzungssuche funktioniert ordnungsgemäß.',
    error_not_found: 'Nichts gefunden oder Sitzung nicht verfügbar.',
    error_permission_denied:
      'Zum Durchsuchen früherer Sitzungen ist die Leseberechtigung für Sitzungen erforderlich.',
    error_invalid_settings:
      'Die Sucheinstellungen liegen außerhalb der zulässigen Grenzen.',
  },
  extSharedNotes: {
    card_name: 'Geteilte Notizen',
    card_summary:
      'Markdown-Notizen in Unterhaltungen bearbeiten und Änderungen von Agenten vor dem Übernehmen prüfen.',
    card_description:
      'Fügt Unterhaltungen eine bearbeitbare Markdown-Notizkarte sowie ein Seitenpanel für Vorschläge hinzu. Agenten schlagen blockbezogene Änderungen vor, statt direkt zu überschreiben. Mehrere Teilnehmende können unabhängige Vorschläge annehmen und die letzte Änderung rückgängig machen, ohne andere zu verlieren.',
    help_overview:
      'Öffnen Sie eine Notiz oder bitten Sie einen Agenten um Änderungsvorschläge. Nehmen Sie jede Blockänderung unabhängig an, lehnen Sie sie ab, machen Sie sie rückgängig oder stellen Sie sie wieder her.',
    listing_first_run: 'Geteilte Notizen öffnen',
    panel_proposals: 'Änderungsvorschläge',
    panel_settings: 'Geteilte Notizen',
    action_review_proposals: 'Änderungsvorschläge prüfen',
    command_open_notes: 'Geteilte Notizen öffnen',
    tool_notes_read_title: 'Geteilte Notiz lesen',
    tool_notes_propose_title: 'Notizänderung vorschlagen',
    tool_notes_resolve_title: 'Notizvorschlag abschließen',
    perm_sessions_read_reason:
      'Den Kontext der aktiven Sitzung lesen, um Notizkarten anzuhängen und den Zugriff zu prüfen.',
    perm_messages_write_reason:
      'Die geteilte Notizkarte in der Unterhaltung einfügen oder aktualisieren.',
    perm_documents_read_reason:
      'Markdown-Dokumente lesen, um Block-Diffs für Vorschläge zu berechnen.',
    perm_documents_write_reason:
      'Eine vorgeschlagene Änderung erst nach Ihrer Annahme auf ein Dokument anwenden.',
    'setting_agent-edits-require-review_label':
      'Agentenänderungen erfordern Prüfung',
    'setting_agent-edits-require-review_help':
      'Änderungen von Agenten als Vorschläge belassen, bis eine teilnehmende Person sie annimmt.',
    'setting_autosave-delay-ms_label':
      'Verzögerung für automatisches Speichern (ms)',
    'setting_max-proposal-bytes_label': 'Maximale Vorschlagsgröße (Bytes)',
    ui_accept: 'Annehmen',
    ui_reject: 'Ablehnen',
    ui_undo: 'Rückgängig',
    ui_redo: 'Wiederholen',
    ui_status_pending: 'Vorgeschlagen',
    ui_status_accepted: 'Angenommen',
    ui_status_rejected: 'Abgelehnt',
    ui_status_undone: 'Rückgängig gemacht',
    ui_empty: 'Noch keine Änderungsvorschläge für diese Notiz',
    ui_resolved_by: 'Entschieden von {{actor}}',
    error_proposal_stale:
      'Die Notiz wurde geändert, nachdem dieser Vorschlag erstellt wurde.',
    error_proposal_not_pending: 'Dieser Vorschlag ist nicht mehr ausstehend.',
    error_version_conflict:
      'Der Vorschlag wurde geändert. Laden Sie ihn neu, bevor Sie fortfahren.',
    error_nothing_to_undo:
      'Dieser Vorschlag hat keine angenommene Änderung, die rückgängig gemacht werden kann.',
    error_undo_conflict:
      'Eine spätere Bearbeitung hat denselben Block geändert. Selektives Rückgängigmachen ist blockiert.',
    error_forbidden:
      'Sie haben keine Bearbeitungsberechtigung für diese Notiz.',
    error_proposal_too_large:
      'Der Vorschlag überschreitet das konfigurierte Größenlimit.',
    diag_missing_sessions_read:
      'Geteilte Notizen benötigt sessions.read, um den Notizkontext aufzulösen.',
  },
  extSideChat: {
    card_name: 'Nebenunterhaltung',
    card_summary:
      'Die Unterhaltung an der aktuellen Nachricht abzweigen und daneben fortsetzen.',
    card_description:
      'Der Befehl /side kopiert die Unterhaltung bis zur aktuellen Nachricht in eine Nebenunterhaltung neben dem Hauptdialog. Antworten Sie im Nebenzweig und kehren Sie jederzeit zurück, ohne den Hauptdialog zu verändern.',
    help_overview:
      'Führen Sie /side aus oder wählen Sie „Hier abzweigen“ an einer Nachricht. Die Nebenunterhaltung behält einen Verweis auf die Quellnachricht; beim Deaktivieren der Erweiterung wird das Nebenpanel geschlossen, während erstellte Unterhaltungen erhalten bleiben.',
    listing_first_run: 'Nebenunterhaltung starten (/side)',
    command_side: 'Nebenunterhaltung (/side)',
    keyword_side: 'Nebenunterhaltung',
    keyword_branch: 'abzweigen',
    action_branch_here: 'Hier in Nebenunterhaltung abzweigen',
    panel_side_pane: 'Nebenunterhaltung',
    panel_side_list: 'Nebenunterhaltungen',
    panel_settings: 'Nebenunterhaltung',
    tool_side_branch_title: 'In Nebenunterhaltung abzweigen',
    perm_sessions_read_reason:
      'Den Verlauf der Quellunterhaltung bis zur Abzweigungsnachricht lesen.',
    perm_sessions_start_reason:
      'Eine neue Nebenunterhaltung in Ihrem Besitz erstellen.',
    perm_sessions_write_reason:
      'Antworten in der Nebenunterhaltung senden, ohne den Hauptdialog zu verändern.',
    'setting_list-visible-rows_label': 'Sichtbare Zeilen in der Nebenliste',
    'setting_list-visible-rows_help':
      'Wie viele Nebenunterhaltungen vor dem Scrollen angezeigt werden, von 1 bis 25.',
    'setting_auto-focus-side_label': 'Nebenpanel nach /side fokussieren',
    'setting_auto-focus-side_help':
      'Den Cursor automatisch in das Eingabefeld der Nebenunterhaltung setzen.',
    'setting_max-links-per-source_label':
      'Maximale Nebenzweige pro Unterhaltung',
    'setting_max-links-per-source_help':
      'Limit gespeicherter Nebenverknüpfungen pro Quellunterhaltung, von 1 bis 100.',
    ui_backlink: 'Abgezweigt von {{sourceId}} bei Nachricht {{messageId}}',
    ui_return_main: 'Zurück zum Hauptdialog',
    ui_reply_placeholder: 'In Nebenunterhaltung antworten…',
    ui_reply_aria: 'Antwortnachricht in Nebenunterhaltung',
    ui_send_reply: 'Senden',
    ui_empty_list:
      'Von diesem Dialog wurden noch keine Nebenunterhaltungen abgezweigt.',
    ui_open_side: 'Öffnen',
    ui_no_active_side:
      'Führen Sie /side bei einer Unterhaltungsnachricht aus, um einen Nebenzweig zu öffnen.',
    ui_diag_ok: 'Nebenunterhaltung funktioniert ordnungsgemäß.',
    error_no_turn:
      'Diese Unterhaltung enthält keine Nachrichten zum Abzweigen.',
    error_side_source:
      'Eine Nebenunterhaltung kann keine weitere Nebenunterhaltung starten.',
    error_subagent_source:
      'Eine Subagenten-Unterhaltung kann keine Nebenunterhaltung starten.',
    error_create_failed:
      'Die Nebenunterhaltung konnte nicht erstellt werden. Versuchen Sie es erneut.',
    error_permission_denied:
      'Erforderliche Sitzungsberechtigungen für Nebenunterhaltungen fehlen.',
    error_invalid_settings:
      'Die Einstellungen für Nebenunterhaltungen liegen außerhalb der zulässigen Grenzen.',
  },
  extSpecialists: {
    card_name: 'Spezialisten',
    card_summary:
      'Eigenständiger Katalog spezialisierter Assistenten mit isolierten Unterhaltungen, Projektrollen und persönlichem Speicher.',
    card_description:
      'Erstellen Sie dedizierte Spezialisten für wiederkehrende Arbeitsbereiche. Jeder Spezialist verfügt über isolierte Anweisungen, privaten Speicher, verknüpfte Projekte und eine eigene Unterhaltungsliste. Beim Deaktivieren der Erweiterung wird die Standard-Agentennavigation wiederhergestellt, während alle Unterhaltungen und gespeicherten Daten erhalten bleiben.',
    help_overview:
      'Beim Deaktivieren von Spezialisten wird die Standardnavigation wiederhergestellt, ohne Unterhaltungen oder Spezialistenspeicher zu verlieren. Das Löschen der Erweiterungsdaten entfernt gespeicherte Spezialisteneinträge separat.',
    listing_first_run: 'Spezialisten öffnen',
    panel_specialists: 'Spezialisten',
    panel_settings: 'Spezialisten',
    action_assign_specialist: 'Spezialisten zuweisen',
    command_new_specialist: 'Spezialist erstellen',
    tool_read_state_title: 'Spezialistenstatus lesen',
    tool_update_state_title: 'Spezialistenstatus aktualisieren',
    perm_sessions_read_reason:
      'Agentenunterhaltungen pro Spezialist auflisten und zuordnen.',
    perm_sessions_write_reason:
      'Unterhaltungen eines Spezialisten zuordnen und archivieren.',
    perm_sessions_start_reason:
      'Neue Unterhaltungen mit den Anweisungen des gewählten Spezialisten starten.',
    perm_profile_read_reason:
      'Spezialistenkataloge und Speicher auf das aktive Profil beschränken.',
    'setting_auto-complete-days_label':
      'Inaktive Spezialisten-Unterhaltungen als abgeschlossen markieren nach (Tagen)',
    'setting_auto-archive-enabled_label':
      'Abgeschlossene Unterhaltungen automatisch archivieren',
    'setting_auto-archive-days_label':
      'Abgeschlossene Unterhaltungen archivieren nach (Tagen)',
    ui_empty: 'In diesem Profil wurden noch keine Spezialisten erstellt',
    ui_projects: 'Verknüpfte Projekte',
    ui_conversations: 'Unterhaltungen',
    error_project_already_owned:
      'Dieses Projekt hat bereits einen zuständigen Spezialisten.',
    error_state_conflict:
      'Der Spezialistenstatus wurde gleichzeitig geändert. Laden Sie neu und versuchen Sie es erneut.',
    error_memory_full:
      'Der Spezialistenspeicher ist auf 3.000 Zeichen begrenzt.',
    error_settings_invalid_json:
      'Spezialisteneinstellungen müssen ein gültiges JSON-Objekt sein.',
    error_session_unbound:
      'Diese Unterhaltung ist keinem Spezialisten zugeordnet.',
    diag_missing_sessions_read:
      'Spezialisten benötigt sessions.read, um Unterhaltungen pro Spezialist zu isolieren.',
  },
  extSubagentClaudeCode: {
    card_name: 'Claude Code-Subagent',
    card_summary: 'Eine Aufgabe an Claude Code delegieren.',
    card_description:
      'Übergeben Sie eine eigenständige Aufgabe an einen frischen, nicht persistenten Claude Code-Lauf im Sitzungsordner. Delegationen teilen keinen Verlauf und stderr gelangt niemals in die Sitzung.',
    help_overview:
      'Jede Aufgabe läuft einmalig in einem neuen Prozess ohne Sitzungspersistenz. Aufgaben teilen keinen Verlauf. Dateien, die vor einem Abbruch geändert wurden, werden nicht wiederhergestellt.',
    listing_task: 'Eine Aufgabe an Claude Code delegieren',
    listing_example:
      'Zwei isolierte Claude Code-Delegationen ohne gemeinsamen Verlauf und ohne stderr-Ausgabe ausführen.',
    listing_cap_one_shot:
      'Frischer, nicht persistenter Prozess pro delegierter Aufgabe',
    listing_cap_no_history:
      'Kein gemeinsamer Verlauf und kein stderr-Durchsickern',
    listing_cap_isolation:
      'Klare Ablehnung bei fehlender Anmeldung; keine Rox-Tokens oder zusätzliche Datenzugriffe',
    listing_first_run: 'Aktive Claude Code-Delegation abbrechen',
    kw_claude: 'claude',
    kw_subagent: 'Subagent',
    kw_delegate: 'delegieren',
    kw_cancel: 'abbrechen',
    tool_subagent_claude_code_title: 'Claude Code-Subagent',
    adapter_claude_title: 'Claude Code-Headless-CLI-Adapter',
    command_cancel_delegation: 'Claude Code-Delegation abbrechen',
    panel_settings: 'Claude Code-Subagent',
    perm_sessions_read_reason:
      'Zugriff auf die aufrufende Sitzung prüfen und die Delegationsherkunft protokollieren.',
    perm_process_launch_reason:
      'Die freigegebene Claude Code-CLI auf Ihrem Computer für jede delegierte Aufgabe starten.',
    perm_agents_delegate_reason:
      'Eine eigenständige Aufgabe aus der aktuellen Agentensitzung delegieren.',
    'setting_executable-path_label': 'Pfad zur Claude Code-CLI',
    'setting_executable-path_help':
      'Muss auf eine freigegebene claude-Binärdatei auf dem Sitzungscomputer zeigen.',
    setting_model_label: 'Modell',
    setting_model_help:
      'Leer lassen, um die nativen Modelleinstellungen von Claude Code zu verwenden.',
    'setting_permission-mode_label': 'Berechtigungsmodus',
    'setting_permission-mode_help':
      'Nicht-interaktiver Berechtigungsmodus für Headless-Läufe von Claude Code.',
    'setting_permission-mode_dont-ask':
      'Alles ablehnen, was nicht bereits erlaubt ist',
    'setting_permission-mode_accept-edits':
      'Dateibearbeitungen annehmen, andere Anfragen ablehnen',
    'setting_permission-mode_auto':
      'Claude Code-Klassifizierer entscheiden lassen',
    'setting_permission-mode_plan': 'Nur planen und den Plan zurückgeben',
    'setting_permission-mode_bypass':
      'Berechtigungsprüfungen überspringen (erfordert Umgehung der Computerberechtigung)',
    'setting_dispose-grace-ms_label': 'Schonfrist beim Beenden (ms)',
    'setting_dispose-grace-ms_help':
      'Wartezeit, bevor ein abgebrochener Claude Code-Prozess zwangsweise beendet wird (500–30000).',
    ui_status_running: 'Läuft',
    ui_status_completed: 'Abgeschlossen',
    ui_status_error: 'Fehlgeschlagen',
    ui_status_aborted: 'Abgebrochen',
    ui_cancel: 'Abbrechen',
    ui_cancel_requested:
      'Abbruch für die delegierte Claude Code-Aufgabe angefordert.',
    ui_no_active_delegation:
      'Keine aktive Claude Code-Delegation zum Abbrechen vorhanden.',
    aria_delegation_card: 'Delegationsergebnis des Claude Code-Subagenten',
    aria_cancel_delegation: 'Diese delegierte Claude Code-Aufgabe abbrechen',
    aria_settings_page: 'Einstellungen für Claude Code-Subagent',
    diag_sessions_read_missing:
      'Die Berechtigung sessions.read wurde widerrufen.',
    diag_process_launch_missing:
      'Die Berechtigung process.launch ist auf diesem Computer nicht erteilt.',
    diag_executable_invalid:
      'Der ausführbare Pfad muss auf die freigegebene claude-CLI zeigen.',
    diag_grace_invalid:
      'Die Schonfrist beim Beenden muss zwischen 500 und 30000 ms liegen.',
    error_executable_missing:
      'Claude Code-CLI wurde unter {{path}} nicht gefunden.',
    error_not_signed_in:
      'Claude Code ist auf diesem Computer nicht angemeldet. Melden Sie sich an und versuchen Sie es erneut.',
    error_failed:
      'Claude Code hat vor einer Antwort abgebrochen ({{stage}}, {{category}}).',
    error_aborted: 'Die delegierte Claude Code-Aufgabe wurde abgebrochen.',
    error_executor_unavailable:
      'Diese Sitzung hat keinen verbundenen Computer.',
  },
  extSubagentCodex: {
    card_name: 'Codex-Subagent',
    card_summary: 'Eine Aufgabe über den app-server an Codex delegieren.',
    card_description:
      'Übergeben Sie eine eigenständige Aufgabe an einen frischen Codex-Lauf im Sitzungsordner. Die Sitzung erhält nur die endgültige Antwort oder einen kurzen Fehlerhinweis zurück. Codex nutzt seine eigene Anmeldung und seine eigenen Einstellungen.',
    help_overview:
      'Jede Aufgabe läuft einmalig in einem flüchtigen Codex-Thread. Es gibt keine Folgeanfragen und keine Fortsetzung. Ein Abbruch stoppt nur die delegierte Aufgabe.',
    listing_task: 'Eine Aufgabe an Codex delegieren',
    listing_example:
      'Eine fokussierte Aufgabe in einem flüchtigen Codex-Thread ausführen und nur die endgültige Antwort zurückgeben.',
    listing_cap_one_shot: 'Einmaliger flüchtiger app-server-Thread pro Aufgabe',
    listing_cap_cancel: 'Abbrechen stoppt nur den delegierten Lauf',
    listing_cap_isolation:
      'Keine Rox-Tokens oder zusätzliche Datenzugriffe an den Subagenten weitergegeben',
    listing_first_run: 'Aktive Codex-Delegation abbrechen',
    kw_codex: 'codex',
    kw_subagent: 'Subagent',
    kw_delegate: 'delegieren',
    kw_cancel: 'abbrechen',
    tool_subagent_codex_title: 'Codex-Subagent',
    adapter_codex_title: 'Codex-CLI-app-server-Adapter',
    command_cancel_delegation: 'Codex-Delegation abbrechen',
    panel_settings: 'Codex-Subagent',
    perm_sessions_read_reason:
      'Zugriff auf die aufrufende Sitzung prüfen und die Delegationsherkunft protokollieren.',
    perm_process_launch_reason:
      'Die freigegebene Codex-CLI auf Ihrem Computer für jede delegierte Aufgabe starten.',
    perm_agents_delegate_reason:
      'Eine eigenständige Aufgabe aus der aktuellen Agentensitzung delegieren.',
    'setting_executable-path_label': 'Pfad zur Codex-CLI',
    'setting_executable-path_help':
      'Muss auf eine freigegebene codex-Binärdatei auf dem Sitzungscomputer zeigen.',
    setting_model_label: 'Modell',
    setting_model_help:
      'Leer lassen, um die nativen Modelleinstellungen von Codex zu verwenden.',
    'setting_permission-mode_label': 'Genehmigungsmodus',
    'setting_permission-mode_help':
      'Nicht-interaktive Genehmigungsrichtlinie, die an Codex thread/start übergeben wird.',
    'setting_permission-mode_never':
      'Nie fragen (blockierte Aktionen schlagen in Codex fehl)',
    'setting_permission-mode_approve': 'Codex eigene Anfragen prüfen lassen',
    'setting_permission-mode_bypass':
      'Genehmigungen und Sandbox überspringen (erfordert Umgehung der Computerberechtigung)',
    'setting_dispose-grace-ms_label': 'Schonfrist beim Beenden (ms)',
    'setting_dispose-grace-ms_help':
      'Wartezeit, bevor ein abgebrochener Codex-Prozess zwangsweise beendet wird (500–30000).',
    ui_status_running: 'Läuft',
    ui_status_completed: 'Abgeschlossen',
    ui_status_error: 'Fehlgeschlagen',
    ui_status_aborted: 'Abgebrochen',
    ui_cancel: 'Abbrechen',
    ui_cancel_requested:
      'Abbruch für die delegierte Codex-Aufgabe angefordert.',
    ui_no_active_delegation:
      'Keine aktive Codex-Delegation zum Abbrechen vorhanden.',
    aria_delegation_card: 'Delegationsergebnis des Codex-Subagenten',
    aria_cancel_delegation: 'Diese delegierte Codex-Aufgabe abbrechen',
    aria_settings_page: 'Einstellungen für Codex-Subagent',
    diag_sessions_read_missing:
      'Die Berechtigung sessions.read wurde widerrufen.',
    diag_process_launch_missing:
      'Die Berechtigung process.launch ist auf diesem Computer nicht erteilt.',
    diag_executable_invalid:
      'Der ausführbare Pfad muss auf die freigegebene codex-CLI zeigen.',
    diag_grace_invalid:
      'Die Schonfrist beim Beenden muss zwischen 500 und 30000 ms liegen.',
    error_executable_missing: 'Codex-CLI wurde unter {{path}} nicht gefunden.',
    error_not_signed_in:
      'Codex ist auf diesem Computer nicht angemeldet. Führen Sie codex login aus und versuchen Sie es erneut.',
    error_failed:
      'Codex hat vor einer Antwort abgebrochen ({{stage}}, {{category}}).',
    error_aborted: 'Die delegierte Codex-Aufgabe wurde abgebrochen.',
    error_executor_unavailable:
      'Diese Sitzung hat keinen verbundenen Computer.',
  },
  extTeamTasks: {
    card_name: 'Team-Aufgaben',
    card_summary:
      'Eine Aufgabe über eine Vorlage an einen Agenten delegieren und den Lauf direkt an der Aufgabe verfolgen.',
    card_description:
      'Fügt eine Delegieren-Aktion mit wiederverwendbaren Vorlagen, ein Panel mit verknüpften Agentenläufen an jeder Aufgabe sowie eine Aktion hinzu, die das Laufergebnis neben der Aufgabe öffnet. Eine Delegation startet genau einen Lauf.',
    listing_task: 'Aufgaben an Agenten delegieren',
    listing_first_run: 'Aktuelle Aufgabe delegieren',
    action_delegate_task: 'An Agenten delegieren',
    action_attach_to_task: 'An die offene Aufgabe anhängen',
    action_open_result_beside: 'Ergebnis daneben öffnen',
    action_detach: 'Lösen',
    panel_task_runs: 'Agentenläufe',
    panel_empty: 'Noch keine Agentenläufe an dieser Aufgabe.',
    panel_presets: 'Delegationsvorlagen',
    presets_empty: 'Noch keine Vorlagen.',
    command_delegate_current_task: 'Aktuelle Aufgabe an Agenten delegieren',
    setting_delegation_presets_label: 'Delegationsvorlagen',
    setting_delegation_presets_help:
      'Jede Vorlage benennt einen Agenten im Team und optionale Anweisungen. „Delegieren“ nutzt die erste Vorlage.',
    setting_advance_status_label:
      'Aufgabe beim Delegieren auf „In Bearbeitung“ setzen',
    perm_tasks_read_reason:
      'Die Aufgabe und ihre verknüpften Agentenläufe anzeigen.',
    perm_tasks_write_reason:
      'Den Aufgabenstatus ändern und Läufe mit der Aufgabe verknüpfen.',
    perm_sessions_read_reason: 'Live-Laufstatus an der Aufgabe anzeigen.',
    perm_sessions_start_reason:
      'Einen Agentenlauf für eine delegierte Aufgabe starten.',
    status_starting: 'Startet',
    status_working: 'In Arbeit',
    status_idle: 'Inaktiv',
    status_completed: 'Abgeschlossen',
    status_failed: 'Fehlgeschlagen',
    toast_delegated: 'Mit Vorlage {{preset}} delegiert',
    toast_attached: 'Sitzung an die Aufgabe angehängt',
    error_preset_not_found:
      'Erstellen Sie zuerst eine Delegationsvorlage in den Einstellungen.',
    error_no_current_task: 'Öffnen Sie zuerst eine Aufgabe.',
    error_session_not_attached: 'Diese Aufgabe hat noch keinen Agentenlauf.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Dokumente und Tabellen aus Tencent Docs über den offiziellen MCP-Server in Rox lesen.',
    card_description:
      'Verbinden Sie Ihr Tencent Docs-Konto. Der Agent liest die Dokumente und Tabellen, die Sie öffnen können. Das Bearbeiten bleibt ausgeschaltet, bis Sie den Zugriffsmodus auf „Lesen und Schreiben“ umstellen.',
    listing_first_run: 'Tencent Docs verbinden',
    account_title: 'Tencent Docs-Konto',
    tool_read_table_title: 'Tencent Docs-Tabelle lesen',
    tool_call_tool_title: 'Tencent Docs-MCP-Tool aufrufen',
    action_connect: 'Tencent Docs verbinden',
    action_reconnect: 'Erneut verbinden',
    action_sign_out: 'Abmelden',
    action_retry: 'Erneut versuchen',
    action_cancel: 'Abbrechen',
    action_open: 'Autorisierungsseite öffnen',
    status_connected: 'Verbunden',
    status_disconnected: 'Nicht verbunden',
    status_connecting: 'Wird verbunden',
    status_reconnect: 'Erneut verbinden',
    status_unavailable: 'Nicht verfügbar',
    mode_read_only: 'Nur lesen',
    mode_read_write: 'Lesen und Schreiben',
    setting_access_mode_label: 'Zugriffsmodus',
    setting_access_mode_help:
      '„Nur lesen“ blockiert alle Bearbeitungstools, bevor ein API-Aufruf Rox verlässt.',
    perm_network_reason:
      'Den offiziellen Tencent Docs-MCP-Server unter docs.qq.com erreichen.',
    perm_read_reason:
      'Dokumente und Tabellen lesen, die Ihr Konto öffnen kann.',
    perm_connect_reason:
      'Bei Tencent Docs über Ihre Rox-MCP-Verbindung anmelden.',
    error_read_only:
      'Der Nur-Lesen-Modus ist aktiv. Die Bearbeitung wurde vor jeder Anfrage an Tencent Docs gestoppt.',
    error_unknown_tool:
      'Dieses Tool ist nicht als schreibgeschützt eingestuft und wird daher im Nur-Lesen-Modus blockiert.',
    error_auth_incomplete:
      'Die Autorisierung wurde nicht abgeschlossen. Versuchen Sie es erneut.',
    error_unavailable: 'Tencent Docs ist derzeit nicht erreichbar.',
    help_sign_out:
      'Beim Abmelden wird die in Rox gespeicherte Freigabe gelöscht. Tencent Docs bietet keinen Widerrufsendpunkt, entfernen Sie die App daher auch in Ihren Tencent Docs-Einstellungen.',
    help_browser:
      'Schließen Sie die Autorisierung in einem Browser auf diesem Computer ab.',
  },
  extThemeCheck: {
    card_name: 'Design-Prüfung',
    card_summary:
      'Rox-Design-Tokens, Oberflächen, Zustände und WCAG-Kontrast testen, ohne Ihr Hauptdesign zu ändern.',
    card_description:
      'Zeigt semantische Rox-Tokens, Beispieloberflächen und interaktive Zustände zusammen mit WCAG-Kontrastverhältnissen für jedes Paar. Ihre aktive Design-Einstellung wird niemals geändert; beim Schließen der Vorschau werden alle ursprünglichen Tokens wiederhergestellt.',
    help_overview:
      'Schließen Sie das Vorschau-Panel oder deaktivieren Sie die Erweiterung, um Ihr ursprüngliches Design sofort wiederherzustellen.',
    listing_first_run: 'Design-Prüfung öffnen',
    panel_theme_check: 'Design-Prüfung',
    panel_settings: 'Design-Prüfung',
    command_open_theme_check: 'Design-Prüfung öffnen',
    perm_profile_read_reason:
      'Den Design-Katalog des Profils lesen, um Tokens vorzuschauen und Kontraste zu berechnen.',
    setting_threshold_label: 'Kontrast-Schwellenwert',
    setting_threshold_aa45: 'WCAG AA (4,5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7,0:1)',
    'setting_apply-preview-to-app_label':
      'Vorschau im gesamten aktuellen Fenster anwenden',
    'setting_apply-preview-to-app_help':
      'Tokens vorübergehend auf das Hauptfenster anwenden, bis das Panel geschlossen wird.',
    'setting_include-large-text_label':
      'Auch Paare für großen Text prüfen (3,0:1)',
    ui_surfaces: 'Oberflächen und Zustände',
    ui_token_sheet: 'Token-Kontrastübersicht',
    ui_problems: 'Kontrastprobleme',
    ui_no_problems: 'Alle geprüften Token-Paare erfüllen den Schwellenwert',
    ui_low_contrast:
      'Geringer Kontrast: {{ratio}} von {{threshold}} erforderlich',
    ui_close_preview: 'Vorschau schließen',
    error_theme_invalid:
      'Dieses Design hat die ThemeV3-Validierung nicht bestanden und kann nicht in der Vorschau angezeigt werden.',
    error_color_unparsed: 'Dieser Farbwert konnte nicht verarbeitet werden.',
    error_owner_conflict:
      'Eine andere Vorschausitzung beansprucht derzeit die Fenstervorschau.',
    diag_preview_stuck:
      'Eine aktive Vorschau war noch geöffnet und kann sicher wiederhergestellt werden.',
  },
  extVoiceInput: {
    card_name: 'Spracheingabe',
    card_summary:
      'Mit lokaler Erkennung oder freigegebener Rox-Cloud-Transkription in jeden Entwurf diktieren.',
    card_description:
      'Fügt Anbieterauswahl (lokale Desktop-Spracherkennung oder Rox-Cloud /dictation/transcribe), Mikrofonauswahl und Transkription von Audiodateien in Ihren aktiven Entwurf hinzu. Ohne Ihre Erlaubnis bleibt das Mikrofon aus und keine Audiodaten verlassen Ihr Gerät.',
    help_overview:
      'Der Anbieter wird vor Beginn der Aufnahme gewählt und wechselt bei einem Fehler der lokalen Erkennung niemals stillschweigend zur Cloud.',
    listing_first_run: 'Audiodatei in Entwurf transkribieren',
    panel_settings: 'Spracheingabe',
    command_transcribe_file: 'Audiodatei in Entwurf transkribieren',
    action_dictate: 'In Entwurf diktieren',
    adapter_local_recognizer: 'Lokale Spracherkennung',
    perm_files_read_reason:
      'Eine ausgewählte Audiodatei zur Transkription lesen.',
    perm_network_connect_reason:
      'Audiodaten nur mit Ihrer ausdrücklichen Cloud-Zustimmung an /dictation/transcribe senden.',
    perm_connections_use_reason:
      'Den freigegebenen Rox-Cloud-Diktatendpunkt verwenden.',
    perm_profile_read_reason:
      'Einstellungen des Profils für die Spracheingabe lesen.',
    setting_provider_label: 'Erkennungsanbieter',
    setting_language_label: 'Sprache (ISO 639-1 oder auto)',
    setting_device_label: 'Mikrofongerät',
    setting_cloud_consent_label:
      'Hochladen von Audiodaten in die Rox-Cloud (/dictation/transcribe) erlauben',
    setting_cloud_consent_help:
      'Standardmäßig ausgeschaltet. Ohne Zustimmung verlassen niemals Audiodaten Ihr Gerät.',
    provider_auto: 'Automatisch (zuerst lokal)',
    provider_local: 'Auf diesem Computer',
    provider_cloud: 'Rox-Cloud',
    error_permission_microphone:
      'Der Mikrofonzugriff ist ausgeschaltet. Erlauben Sie ihn zum Diktieren.',
    error_permission_upload:
      'Der Cloud-Audio-Upload ist ausgeschaltet. Erteilen Sie Ihre Zustimmung oder wechseln Sie zur lokalen Erkennung.',
    error_recording_too_long:
      'Die Aufnahme überschreitet das Limit von 299 Sekunden.',
    error_recording_too_large:
      'Die Aufnahme überschreitet das Limit von 8 MiB.',
    error_model_missing: 'Das lokale Sprachmodell ist noch nicht vorbereitet.',
    diag_no_provider_ready:
      'Weder das lokale Modell noch der freigegebene Cloud-Upload ist aktiviert.',
    ui_transcript_inserted: 'Transkript in den Entwurf eingefügt',
  },
  extWorkCost: {
    card_name: 'Arbeitskosten',
    card_summary:
      'Kosten eines Schritts, einer gesamten Sitzung und ihrer untergeordneten Aufgaben.',
    card_description:
      'Zeigt an, was jeder Schritt einer Agentensitzung gekostet hat, die Sitzungssumme sowie die Gesamtsumme mit untergeordneten Aufgaben. Jeder Wert nennt Tarifversion und Währung und schlüsselt zwischengespeicherte Tokens auf. Eine gemeinsam genutzte untergeordnete Aufgabe wird einmal gezählt. Modelle ohne bekannten Preis sind ausdrücklich als ohne Preisangabe gekennzeichnet.',
    help_overview:
      'Die Werte stammen ausschließlich aus den Rox-Nutzungsdaten und gültigen Tarifdatensätzen. Sie stellen keine Rechnung dar.',
    listing_first_run: 'Arbeitskosten öffnen',
    panel_cost: 'Arbeitskosten',
    panel_settings: 'Arbeitskosten',
    action_show_cost: 'Arbeitskosten anzeigen',
    tool_cost_status_title: 'Arbeitskosten der Sitzung prüfen',
    perm_sessions_read_reason:
      'Nutzungsdatensätze Ihrer Agentensitzung, gültige Tarifversion und Verknüpfungen zu untergeordneten Sitzungen lesen.',
    perm_profile_read_reason:
      'Tarif-Metadaten des Profils und bevorzugte Anzeigewährung lesen.',
    'setting_show-chip_label': 'Kosten-Chip anzeigen',
    'setting_chip-shows_label': 'Chip zeigt',
    'setting_chip-shows_total_step': 'Gesamt und letzter Schritt',
    'setting_chip-shows_total': 'Nur Gesamt',
    'setting_display-currency_label': 'Anzeigewährung',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Wechselkurs zu USD (manuell)',
    'setting_session-budget-usd_label': 'Sitzungsbudget (USD)',
    'setting_budget-includes-children_label':
      'Untergeordnete Aufgaben im Budget mitzählen',
    'setting_budget-alerts_label': 'Budgetwarnungen bei 80 % und 100 %',
    'setting_show-cache-split_label':
      'Kostenaufschlüsselung für Cache-Tokens anzeigen',
    label_unpriced: 'Preis unbekannt',
    label_partial: 'Unvollständig: Einige Aufrufe haben keinen Preis',
    label_tariff_version: 'Tarifversion {{version}}',
    label_session_total: 'Sitzung: {{amount}} {{currency}}',
    label_family_total: 'Mit untergeordneten: {{amount}} {{currency}}',
    label_cache_split:
      'Cache Lesen {{read}} / Schreiben {{write}} {{currency}}',
    error_permission_denied:
      'Der Zugriff auf Nutzungsdatensätze ist nicht erteilt.',
    error_pricing_unavailable:
      'Der Tarif konnte nicht gelesen werden. Tokens werden ohne Kosten angezeigt.',
  },
  extWorkProgress: {
    card_name: 'Arbeitsfortschritt',
    card_summary: 'Aufgabenbaum und zeitgesteuerte Berichte für Agentenarbeit.',
    card_description:
      'Zeigt, woran ein Agent arbeitet und was er abgeschlossen hat. Aufgabenbaum und Fortschrittsbalken folgen der Sitzung. Zeitgesteuerte Berichte halten fest, was sich in jedem Zeitraum geändert hat.',
    help_overview:
      'Der Agent veröffentlicht seinen Aufgabenbaum über ein Tool und markiert erledigte Aufgaben während der Arbeit. Der Sitzungsplan eines Coding-Agenten erscheint im selben Baum. Berichte bleiben ausgeschaltet, bis Sie den Bereich „Zeitgesteuerte Berichte“ aktivieren.',
    listing_first_run: 'Fortschrittspanel öffnen',
    part_reports: 'Zeitgesteuerte Berichte',
    panel_progress: 'Fortschritt',
    panel_settings: 'Arbeitsfortschritt',
    command_open_panel: 'Arbeitsfortschritt öffnen',
    tool_progress_plan_title: 'Aufgabenbaum veröffentlichen',
    tool_progress_update_title: 'Aufgabenstatus aktualisieren',
    tool_progress_read_title: 'Aufgabenbaum lesen',
    perm_sessions_read_reason:
      'Prüfen, ob Sie die Sitzung öffnen können, und ihren Plan lesen.',
    perm_model_call_reason:
      'Einen kurzen Bericht pro Zeitraum mit dem Modell der Sitzung schreiben. Wird der Sitzungseigentümerin oder dem Sitzungseigentümer berechnet. Wird nur verwendet, wenn „Zeitgesteuerte Berichte“ eingeschaltet ist.',
    'setting_report-intervals_label': 'Berichtsintervalle (Minuten)',
    'setting_report-intervals_help':
      'Ein bis fünf aufsteigende Werte von 15 bis 10080.',
    'setting_max-tasks_label': 'Aufgaben pro Sitzung',
    'setting_max-tasks_help':
      'Obergrenze für Aufgaben in einem Sitzungsbaum, 1 bis 1000.',
    'setting_auto-open_label':
      'Panel öffnen, sobald eine Sitzung einen Aufgabenbaum erhält',
    ui_empty: 'Noch kein Aufgabenbaum für diese Sitzung',
    ui_progress: '{{done}} von {{total}} erledigt',
    ui_percent: '{{percent}} %',
    ui_reports: 'Berichte',
    ui_no_reports: 'Noch keine Berichte',
    ui_report_period: '{{level}}: {{start}} bis {{end}}',
    ui_status_pending: 'Ausstehend',
    ui_status_active: 'In Bearbeitung',
    ui_status_done: 'Erledigt',
    ui_status_blocked: 'Blockiert',
    ui_status_retired: 'Veraltet',
    ui_intervals_invalid:
      'Verwenden Sie ein bis fünf aufsteigende Werte von 15 bis 10080',
    ui_save: 'Speichern',
    ui_saved: 'Gespeichert',
    ui_open_session_first:
      'Öffnen Sie eine Agentensitzung, um ihren Fortschritt zu sehen',
    error_not_found: 'Sitzung nicht gefunden oder für Sie nicht verfügbar',
    error_permission_denied: 'Der Erweiterung fehlt eine Berechtigung hierfür',
  },
  extWorkspaceEditor: {
    card_name: 'Arbeitsbereichs-Editor',
    card_summary:
      'Dateibaum, Suche, Tabs und sicheres Speichern für die Arbeitskopie einer Sitzung.',
    card_description:
      'Öffnen Sie die Arbeitskopie hinter einer Agentensitzung. Durchsuchen Sie den Dateibaum, suchen Sie Text dateiübergreifend, halten Sie Dateien in Tabs offen und bearbeiten Sie sie. Beim Speichern wird die Dateirevision geprüft und abgebrochen, wenn jemand anderes die Datei geändert hat.',
    help_revision:
      'Jeder Speichervorgang vergleicht die Datei mit der Version, die Sie geöffnet haben.',
    listing_first_run: 'In Arbeitsbereichsdateien suchen',
    panel_workspace_files: 'Arbeitsbereichsdateien',
    panel_workspace_browser: 'Arbeitsbereichs-Browser',
    panel_settings: 'Einstellungen für Arbeitsbereichs-Editor',
    command_search_in_files: 'In Arbeitsbereichsdateien suchen',
    command_go_to_file: 'Zu Arbeitsbereichsdatei springen',
    action_open_in_editor: 'Im Editor öffnen',
    action_save: 'Speichern',
    tool_workspace_files_title: 'Arbeitsbereichsdateien',
    adapter_workspace_files: 'Executor-Adapter für Arbeitsbereichsdateien',
    perm_sessions_read_reason:
      'Die aktive Sitzung und ihre Arbeitskopie ermitteln.',
    perm_files_read_reason:
      'Den Dateibaum des Sitzungs-Arbeitsbereichs anzeigen, Dateien öffnen und deren Text durchsuchen.',
    perm_files_write_reason:
      'Eine Datei im Sitzungs-Arbeitsbereich speichern, solange ihre Revision noch übereinstimmt.',
    'setting_excluded-directories_label': 'Ausgeschlossene Verzeichnisse',
    'setting_show-hidden_label': 'Punktdateien anzeigen',
    label_editor_buffer: 'Dateiinhalt',
    state_no_open_file:
      'Wählen Sie eine Datei aus dem Arbeitsbereichsbaum, um sie zu öffnen.',
    conflict_title: 'Die Datei wurde auf dem Datenträger geändert',
    conflict_body:
      'Jemand hat diese Datei geändert, nachdem Sie sie geöffnet haben.',
    conflict_reload: 'Neu laden',
    conflict_overwrite: 'Überschreiben',
    error_path_escape: 'Dieser Pfad liegt außerhalb des Arbeitsbereichs.',
    error_too_large: 'Dateien über 4 MB werden schreibgeschützt geöffnet.',
    error_search_truncated: 'Suche bei 2.000 Treffern angehalten.',
    error_regex_timeout: 'Dieses Muster dauerte zu lange und wurde gestoppt.',
  },
  extensionHost: {
    off: 'Diese Erweiterung ist ausgeschaltet',
    failed: 'Erweiterung fehlgeschlagen',
    textVersionShow: 'Textversion anzeigen',
    textVersionHide: 'Textversion ausblenden',
  },
  extensions: {
    title: 'Erweiterungen',
    tabBrowse: 'Durchsuchen',
    tabInstalled: 'Installiert',
    tabUpdates: 'Updates',
    tabProfiles: 'Profile',
    tabsLabel: 'Bereiche der Erweiterungen',
    back: 'Zurück',
    searchPlaceholder: 'Nach Name oder Aufgabe suchen',
    searchLabel: 'Erweiterungen durchsuchen',
    collectionsLabel: 'Sammlungen',
    collectionAll: 'Alle Erweiterungen',
    collectionAgents: 'Arbeit mit Agenten',
    collectionDocsAndTasks: 'Dokumente und Aufgaben',
    collectionDevAndDiagnostics: 'Entwicklung und Diagnose',
    resultsCount: {
      one: '{{count}} Erweiterung',
      other: '{{count}} Erweiterungen',
    },
    cardActions: 'Aktionen für {{name}}',
    stateRevoked: 'Widerrufen',
    stateNoAccess: 'Kein Zugriff',
    stateUnsupported: 'Auf diesem Gerät nicht unterstützt',
    stateNotInstalled: 'Nicht installiert',
    stateFaulty: 'Funktioniert nicht',
    stateRestartPending: 'Neustart ausstehend',
    stateNeedsConnection: 'Verbindung erforderlich',
    stateUpdateAvailable: 'Update verfügbar',
    stateInstalledOff: 'Aus',
    stateActive: 'Aktiv',
    install: 'Installieren',
    installNamed: '{{name}} installieren',
    enable: 'Einschalten',
    enableNamed: '{{name}} einschalten',
    disable: 'Ausschalten',
    enabledToggle: '{{name}} ist in diesem Profil eingeschaltet',
    connect: 'Verbinden',
    connectNamed: '{{name}} verbinden',
    update: 'Aktualisieren',
    updateNamed: '{{name}} aktualisieren',
    restart: 'Rox neu starten',
    open: 'Öffnen',
    openNamed: '{{name}} öffnen',
    remove: 'Entfernen',
    removeNamed: '{{name}} entfernen',
    rollback: 'Vorherige Version wiederherstellen',
    rollbackTo: 'Auf {{version}} zurücksetzen',
    recheck: 'Erneut prüfen',
    recheckNamed: '{{name}} erneut prüfen',
    retry: 'Erneut versuchen',
    cancel: 'Abbrechen',
    close: 'Schließen',
    requestAccess: 'Administration um Zugriff bitten',
    sectionWhat: 'Funktion',
    task: 'Gelöste Aufgabe',
    example: 'Beispiel',
    sectionCapabilities: 'Fähigkeiten und Plattformgrenzen',
    platformsCaption: 'Wo sie funktioniert',
    columnPlatform: 'Plattform',
    columnSupport: 'Unterstützung',
    supportFull: 'Funktioniert vollständig',
    supportPartial: 'Funktioniert eingeschränkt',
    supportNone: 'Funktioniert nicht',
    platformWeb: 'Web',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Berechtigungen',
    sectionSettings: 'Einstellungen',
    permissionsHint:
      'Berechtigungen erlauben der Erweiterung, mit Ihren Rechten zu handeln. Sie erhält niemals Rechte, die Sie nicht besitzen.',
    permissionReason: 'Grund: {{reason}}',
    permissionScope: 'Geltungsbereich: {{scope}}',
    permissionRequired: 'Erforderlich',
    permissionOptional: 'Optional',
    permissionGranted: 'Erteilt',
    permissionNotGranted: 'Nicht erteilt',
    permissionRevoked: 'Widerrufen',
    permissionDenied: 'Abgelehnt',
    permissionPending: 'Wartet auf Zustimmung',
    permissionRevoke: 'Widerrufen',
    permissionRevokeNamed: '„{{permission}}“ für {{name}} widerrufen',
    noPermissions: 'Keine Berechtigungen erforderlich',
    sectionDependencies: 'Abhängigkeiten und Verbindungen',
    noDependencies: 'Keine Abhängigkeiten oder Verbindungen',
    connectionRequired: '{{name}}: erforderliche Verbindung',
    dependencyOptional: '{{name}} (optional)',
    sectionVersions: 'Versionen und Änderungen',
    versionCurrent: 'Installiert',
    versionRevoked: 'Widerrufen',
    firstRelease: 'Erstveröffentlichung',
    publishedOn: 'Veröffentlicht am {{date}}',
    sectionSource: 'Quelle',
    publisher: 'Herausgeber der Adaption',
    publisherVerified: 'Verifizierter Herausgeber',
    origin: 'Basiert auf',
    originCleanRoom: 'Anhand einer Funktionsbeschreibung erstellt',
    originOriginal: 'Für Rox erstellt',
    license: 'Lizenz',
    version: 'Version',
    contentHash: 'Release-Hash',
    signatureVerified: 'Signatur geprüft',
    signatureUnverified: 'Signatur nicht geprüft. Installation ist blockiert.',
    sectionHealth: 'Status und Diagnose',
    healthOk: 'Funktioniert',
    healthDegraded: 'Funktioniert mit Problemen',
    healthFailed: 'Funktioniert nicht',
    healthLastCheck: 'Zuletzt geprüft: {{time}}',
    healthErrorCode: 'Fehlercode {{code}}',
    lastOperation: 'Letzter Vorgang {{id}}: {{status}}',
    unsupportedBanner:
      'Diese Erweiterung funktioniert auf diesem Gerät nicht: {{reason}}',
    unsupportedNoReason:
      'Diese Erweiterung funktioniert auf diesem Gerät nicht.',
    revokedBanner: 'Diese Version wurde widerrufen: {{reason}}',
    policyBlocked: 'Ihre Organisation erlaubt diese Erweiterung nicht',
    planInstallTitle: '{{name}} im Profil {{profile}} installieren',
    planEnableTitle: '{{name}} im Profil {{profile}} einschalten',
    planDisableTitle: '{{name}} im Profil {{profile}} ausschalten',
    planUpdateTitle: '{{name}} im Profil {{profile}} aktualisieren',
    planRollbackTitle: 'Vorherige Version von {{name}} wiederherstellen',
    planRemoveTitle: '{{name}} aus dem Profil {{profile}} entfernen',
    planLoading: 'Änderungsplan wird vorbereitet…',
    planNewDependencies: 'Installiert außerdem',
    planPermissionsAdded: 'Neue Berechtigungen',
    planPermissionsRemoved: 'Nicht mehr genutzte Berechtigungen',
    planWidens:
      'Erweiterte Berechtigungen. Ihre Zustimmung ist erneut erforderlich.',
    planConsent: 'Ich erlaube diese Berechtigungen im Profil {{profile}}',
    planAffectsSessions: 'Gilt für jede Sitzung dieses Profils',
    planAffectsAgents: {
      one: '{{count}} Agent verwendet dieses Profil',
      other: '{{count}} Agenten verwenden dieses Profil',
    },
    planRestartRequired: 'Rox muss zum Abschließen neu gestartet werden',
    planNoRestart: 'Kein Neustart erforderlich',
    planDataKept:
      'Ihre Dokumente, Sitzungen und Ihr Layout bleiben erhalten. Erweiterungsdaten werden nur durch eine gesonderte Aktion gelöscht.',
    planBlocked: 'Diese Änderung kann nicht angewendet werden: {{reason}}',
    confirmInstall: 'Installieren',
    confirmEnable: 'Einschalten',
    confirmDisable: 'Ausschalten',
    confirmUpdate: 'Aktualisieren',
    confirmRollback: 'Wiederherstellen',
    confirmRemove: 'Entfernen',
    progressApplying: 'Änderung wird angewendet…',
    resultInstalled: '{{name}} ist installiert',
    resultEnabled: '{{name}} ist eingeschaltet',
    resultDisabled:
      '{{name}} ist ausgeschaltet. Sie empfängt keine Ereignisse mehr.',
    resultUpdated: '{{name}} auf {{version}} aktualisiert',
    resultRolledBack: '{{name}} ist wieder auf Version {{version}}',
    resultRemoved:
      '{{name}} entfernt. Ihre Daten bleiben erhalten, bis Sie sie löschen.',
    resultRestartPending: 'Gespeichert. Starten Sie Rox zum Abschließen neu.',
    resultRestored:
      'Die Änderung ist fehlgeschlagen. Version {{version}} wurde wiederhergestellt.',
    resultFailed: 'Die Änderung ist fehlgeschlagen: {{reason}}',
    resultRefused: 'Die Änderung wurde abgelehnt: {{reason}}',
    resultCancelled: 'Die Änderung wurde abgebrochen',
    resultUnknown:
      'Das Ergebnis ist unbekannt. Der Dienst hat nicht geantwortet.',
    checkStatus: 'Status prüfen',
    confirmRevokeTitle: 'Diese Berechtigung widerrufen?',
    confirmRevokeBody:
      '{{name}} verliert diesen Zugriff sofort. Funktionen, die ihn benötigen, funktionieren dann nicht mehr.',
    revokeDone: 'Berechtigung widerrufen. Neue Anfragen werden abgelehnt.',
    revokeFailed: 'Die Berechtigung konnte nicht widerrufen werden: {{reason}}',
    profileLabel: 'Profil',
    profileInUse: 'Von Ihren Sitzungen verwendet',
    profilePersonal: 'Persönlich',
    profileTeam: 'Team',
    profileExtensionsCount: {
      one: '{{count}} Erweiterung eingeschaltet',
      other: '{{count}} Erweiterungen eingeschaltet',
    },
    profileManage: 'Dieses Profil verwalten',
    profilesEmpty: 'Keine Profile',
    loading: 'Erweiterungen werden geladen…',
    emptyBrowseTitle: 'Der Katalog ist leer',
    emptyInstalledTitle: 'Keine Erweiterungen in diesem Profil',
    emptyInstalledBody: 'Durchsuchen Sie den Katalog, um eine hinzuzufügen.',
    emptyUpdatesTitle: 'Alles ist auf dem neuesten Stand',
    emptySearchTitle: 'Keine Erweiterungen entsprechen „{{query}}“',
    loadFailed: 'Der Katalog konnte nicht geladen werden.',
    refreshFailed:
      'Aktualisierung fehlgeschlagen. Frühere Ergebnisse werden angezeigt.',
    detailLoadFailed: 'Diese Erweiterung konnte nicht geladen werden.',
    detailNotFound: 'Diese Erweiterung ist nicht im Katalog',
    error_forbidden: 'Sie dürfen dieses Profil nicht ändern',
    error_not_found: 'Nicht gefunden',
    error_policy_denied: 'Ihre Organisation erlaubt dies nicht',
    error_consent_missing:
      'Die Zustimmung fehlt oder der Plan hat sich geändert',
    error_program_cannot_consent: 'Nur eine Person kann Zustimmung erteilen',
    error_plan_stale:
      'Das Profil hat sich geändert. Prüfen Sie den Plan erneut.',
    error_plan_expired: 'Der Plan ist abgelaufen. Prüfen Sie ihn erneut.',
    error_release_revoked: 'Diese Version wurde widerrufen',
    error_release_not_bundled:
      'Diese Version ist in diesem Rox-Build nicht enthalten',
    error_platform_unsupported: 'Auf diesem Gerät nicht unterstützt',
    error_rox_too_old: 'Erfordert eine neuere Rox-Version',
    error_has_dependents: 'Andere Erweiterungen hängen davon ab',
    error_no_previous_version:
      'Es gibt keine vorherige Version zum Wiederherstellen',
    error_operation_in_progress:
      'Eine andere Änderung läuft bereits. Versuchen Sie es in Kürze erneut.',
    error_not_installed: 'In diesem Profil nicht installiert',
    error_unknown_package: 'Unbekannte Erweiterung',
    error_activation_failed: 'Die Erweiterung konnte nicht gestartet werden',
    error_health_check_failed: 'Die Zustandsprüfung ist fehlgeschlagen',
    error_restore_failed:
      'Die vorherige Version konnte nicht wiederhergestellt werden',
    error_idempotency_key_reused:
      'Diese Anfrage wurde bereits für eine andere Änderung verwendet',
    error_unreachable: 'Keine Antwort von Rox',
    error_invalid_response: 'Unerwartete Antwort von Rox',
    error_unknown: 'Etwas ist schiefgelaufen',
  },
} as const;
