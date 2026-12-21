// Localized extension namespaces for `nl` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Extensies',
  persistListFilters: 'Lijstfilters behouden',
  persistListFiltersDescription:
    'Behoud lijstfilters en het laatst geselecteerde tabblad na herladen op dit apparaat.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Grafiek van {{series}}',
    choiceReadOnly: 'Antwoord in je reactie.',
    choiceSend: 'Verzenden',
    choiceSending: 'Verzenden…',
    choiceSent: 'Verzonden',
    choiceTooLate: 'De agent wacht niet meer op dit antwoord.',
    choiceFailed: 'Kon niet verzenden. Probeer het opnieuw.',
    textVersionShow: 'Tekstversie tonen',
    textVersionHide: 'Tekstversie verbergen',
  },
  extActionReview: {
    card_name: 'Actiebeoordeling',
    card_summary: 'Risico-advies van een model vóór een toolaanroep.',
    card_description:
      'Voordat een agent een tool uitvoert, vergelijkt een model de aanroep met je verzoek en beoordeelt het risico. Een risicovolle aanroep wacht op je bevestiging. Het hostbeleid beslist altijd: een positief advies heft nooit een verboden actie op.',
    help_overview:
      'Elke beoordeling doet één extra modelverzoek. Hostregels gaan altijd voor de beoordelaar: een verboden schrijfactie blijft geblokkeerd, zelfs als het model toestaan adviseert.',
    listing_task: 'Risicovolle toolaanroepen beoordelen vóór uitvoering',
    listing_example:
      'Houd risicovolle schrijfacties tegen voor goedkeuring door de eigenaar en garandeer dat weigeringen door hostbeleid nooit kunnen worden omzeild.',
    listing_cap_advise:
      'Adviserende risicoclassificatie (laag, gemiddeld, hoog) vóór tooluitvoering',
    listing_cap_hold:
      'Optionele pauze zet risicovolle aanroepen om in bevestiging door de eigenaar',
    listing_cap_host_wins:
      'Hostbeleid wint altijd: toestaan door het model omzeilt nooit een weigering van de host',
    listing_first_run: 'Paneel Actiebeoordeling openen',
    kw_review: 'beoordeling',
    kw_safety: 'veiligheid',
    kw_approval: 'goedkeuring',
    tool_review_status_title: 'Status Actiebeoordeling',
    panel_review: 'Actiebeoordeling',
    panel_settings: 'Actiebeoordeling',
    perm_sessions_read_reason:
      'Openstaande toolaanroepen en sessiecontext inspecteren voor risicobeoordeling.',
    perm_model_call_reason:
      'Een model om een adviserend risico-advies vragen vóór tooluitvoering.',
    setting_mode_label: 'Wat te doen bij een risicovolle aanroep',
    setting_mode_help:
      'Kies of een afwijzend advies alleen een melding toont of de aanroep pauzeert voor bevestiging.',
    setting_mode_recommend: 'Alleen advies tonen',
    setting_mode_hold: 'Advies tonen en mij vragen',
    'setting_reviewed-tools_label': 'Te beoordelen tools',
    'setting_reviewed-tools_help':
      'Beperk beoordelingen tot schrijf- en externe aanroepen of beoordeel elke toolaanroep.',
    'setting_reviewed-tools_write': 'Alleen schrijf- en externe tools',
    'setting_reviewed-tools_all': 'Alle toolaanroepen',
    'setting_fail-closed_label': 'Eigenaar vragen als beoordelaar mislukt',
    'setting_fail-closed_help':
      'Wanneer ingeschakeld houden ongeldige of verlopen antwoorden van de beoordelaar de aanroep tegen voor bevestiging door de eigenaar.',
    ui_no_reviews: 'Nog geen beoordeelde toolaanroepen in deze sessie.',
    ui_host_wins_note:
      'Beveiligingsregels van de host gelden altijd. Toestaan door een model heft nooit een verboden actie op.',
    ui_effective_run: 'Toegestaan',
    ui_effective_prompt: 'Gepauzeerd voor bevestiging',
    ui_effective_refuse: 'Geblokkeerd door hostbeleid',
    aria_review_card: 'Samenvatting oordeel Actiebeoordeling',
    aria_review_panel: 'Zijpaneel Actiebeoordeling',
    aria_settings_page: 'Instellingen Actiebeoordeling',
    diag_sessions_read_missing: 'Machtiging sessions.read is ingetrokken.',
    diag_model_call_missing:
      'Machtiging model.call is ingetrokken; Actiebeoordeling kan aanroepen niet beoordelen.',
    error_failed:
      'De beoordeling is niet afgerond. De aanroep wacht op je bevestiging.',
    error_denied: 'De beoordeling raadde deze aanroep af: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Activiteitenbord',
    card_summary:
      'Lopend werk over projecten heen, met uitvoerderstatus, voltooiing en gegevensactualiteit.',
    card_description:
      'Bekijk het agentwerk over al je projecten op één bord. Elke kaart toont sessiestatus, runtime-gezondheid, aandachtspunten en voltooiingsresultaten. Wanneer de gegevensbron wegvalt, tonen kaarten duidelijk wanneer ze voor het laatst zijn bevestigd zonder vals succes.',
    help_overview:
      'Een verouderde kaart toont de laatst bevestigde status vóór het wegvallen van de bron. Opnieuw verbinden stemt elke sessie af zonder duplicaten.',
    listing_first_run: 'Activiteitenbord openen',
    panel_board: 'Activiteitenbord',
    panel_session_board: 'Sessieactiviteit',
    panel_settings: 'Activiteitenbord',
    action_dismiss_attention: 'Aandachtsmelding sluiten',
    command_open_board: 'Activiteitenbord openen',
    keyword_board: 'bord',
    keyword_status: 'status',
    tool_show_title: 'Momentopname van activiteitenbord tonen',
    perm_sessions_read_reason:
      'De status en voltooiingsresultaten lezen van sessies die je kunt bekijken.',
    perm_tasks_read_reason:
      'Gekoppelde taken en projectgroeperingen voor actieve sessies lezen.',
    perm_profile_read_reason:
      'De runtime-gezondheid van uitvoerders voor sessies in je profiel lezen.',
    'setting_stale-after-seconds_label':
      'Gegevens als verouderd markeren na (seconden)',
    'setting_stale-after-seconds_help':
      'Aantal seconden zonder bronbevestiging voordat kaarten als verouderd worden gemarkeerd (15 tot 900).',
    'setting_group-by_label': 'Groeperen op',
    'setting_group-by_project': 'Project',
    'setting_group-by_executor': 'Uitvoerder',
    'setting_group-by_status': 'Status',
    'setting_recent-completed-limit_label': 'Recent voltooide kaarten',
    'setting_show-offline-executors_label':
      'Offline uitvoerders op kaarten tonen',
    column_working: 'Bezig',
    column_attention: 'Vereist aandacht',
    column_completed: 'Voltooid',
    column_failed: 'Mislukt',
    freshness_live: 'Live',
    freshness_stale: 'Verouderd sinds {{time}}',
    freshness_recovering: 'Bijwerken',
    executor_connected: 'Verbonden',
    executor_offline: 'Offline',
    executor_reconnecting: 'Opnieuw verbinden',
    ui_empty: 'Geen actieve of recente agentsessies.',
    error_source_lost:
      'Verbinding verbroken. Laatst bevestigde status wordt getoond.',
    error_permission_denied:
      'De extensie heeft geen toestemming om sessies te lezen.',
  },
  extAgentBrowser: {
    card_name: 'Agentbrowser',
    card_summary:
      'Laat een agent een geïsoleerde browser aansturen en toon een live voorvertoning in het gesprek.',
    card_description:
      'De agent opent een geïsoleerde browser op een runtime naar keuze, voert pagina-acties uit, maakt schermopnamen en toont een live voorvertoningskaart. Je kunt op elk moment overnemen of de besturing intrekken. Sessies sluiten na 30 minuten inactiviteit.',
    help_overview:
      'Vraag de agent om een toegestane pagina te openen. Er verschijnt een live voorvertoningskaart in het gesprek met de acties Overnemen en Besturing intrekken.',
    listing_first_run: 'Alle actieve browsersessies intrekken',
    tool_open_title: 'Geïsoleerde browser openen',
    tool_run_title: 'Browseractie uitvoeren',
    tool_preview_title: 'Voorvertoningsframe vastleggen',
    tool_close_title: 'Browsersessie sluiten',
    action_revoke: 'Besturing intrekken',
    action_take_over: 'Overnemen',
    command_revoke_all: 'Alle browserbesturing intrekken',
    panel_settings: 'Agentbrowser',
    adapter_browser_host: 'Uitvoerder voor geïsoleerde browser',
    perm_sessions_read_reason:
      'Elke browsersessie koppelen aan de bijbehorende agentsessie.',
    perm_computer_control_reason:
      'Een geïsoleerde browser starten en aansturen op de geselecteerde runtime.',
    perm_process_launch_reason:
      'Het geïsoleerde Chromium-proces starten op de geselecteerde runtime.',
    perm_network_connect_reason: 'Alleen de hosts openen die je toestaat.',
    perm_files_write_reason:
      'Tijdelijke schermopnamen bewaren totdat de browsersessie sluit.',
    setting_allowed_hosts_label: 'Toegestane hosts',
    setting_allowed_hosts_help:
      "Door komma's gescheiden hostnamen die de browser mag bezoeken (bijvoorbeeld 127.0.0.1, localhost).",
    setting_idle_timeout_label: 'Inactiviteitstime-out (minuten)',
    setting_run_timeout_label: 'Actietime-out (seconden)',
    setting_preview_enabled_label: 'Live voorvertoningsframes in de chat tonen',
    state_live: 'Live',
    state_ended: 'Beëindigd',
    state_revoked: 'Ingetrokken',
    state_unavailable: 'Niet beschikbaar',
    ui_frame_sequence: 'Frame #{{seq}}',
    ui_no_frame: 'Voorvertoningsframe niet beschikbaar',
    ui_revoked_notice:
      'Besturing is ingetrokken. Er worden geen verdere browseracties uitgevoerd.',
    ui_takeover_notice: 'Je hebt deze browsersessie overgenomen.',
    diag_missing_control: 'Toestemming voor browserbesturing is niet verleend.',
    diag_missing_hosts: 'Er zijn geen toegestane hosts geconfigureerd.',
    error_control_revoked:
      'Besturing is ingetrokken. Open een nieuwe sessie om verder te gaan.',
    error_host_not_allowed: 'Deze host staat niet op de toegestane lijst.',
    error_browser_missing:
      'Er is geen Chromium-browser gevonden op deze runtime.',
    error_session_not_owned:
      'Deze browsersessie hoort bij een andere agentsessie.',
  },
  extAgentGraph: {
    card_name: 'Agentgrafiek',
    card_summary:
      'Live overzicht van taken, sessies, toolaanroepen en subagents.',
    card_description:
      'Toont live verbindingen tussen taken, sessies, toolaanroepen en subagents. Open een knooppunt om naar de bron te gaan. Sessies en branches die je niet kunt openen, worden nooit getoond.',
    help_overview:
      'Open de Agentgrafiek naast een taak of sessie om live subagents en tooluitvoeringen te volgen. Klik op een knooppunt om details te bekijken en naar de bron te gaan.',
    listing_task:
      'Volg in realtime hoe taken, agentsessies, toolaanroepen en subagents met elkaar samenhangen.',
    listing_example:
      'Open een taakuitvoering om de sessie, toolaanroepen en gedelegeerde subagent-uitvoeringen in één boom te zien.',
    listing_first_run: 'Agentgrafiek openen',
    cap_live_graph:
      'Live grafiek van taken, sessies, toolaanroepen en subagents',
    cap_jump_source: 'Spring vanaf elk knooppunt naar de bronsessie of -taak',
    cap_visibility_filter:
      'Strikte zichtbaarheidsfiltering voor privésessies en -branches',
    keyword_graph: 'grafiek',
    keyword_subagents: 'subagents',
    keyword_lineage: 'herkomst',
    panel_graph: 'Agentgrafiek',
    panel_overview: 'Overzicht Agentgrafiek',
    panel_settings: 'Agentgrafiek',
    action_open_graph: 'Openen in Agentgrafiek',
    action_open_source: 'Bron openen',
    command_open_graph: 'Agentgrafiek openen',
    perm_sessions_read_reason:
      'Zichtbare sessies, toolaanroepen en subagents lezen om de grafiek te tekenen.',
    perm_tasks_read_reason: 'Tonen welke taak een sessie heeft gestart.',
    'setting_window-hours_label': 'Overzichtsvenster (uren)',
    'setting_window-hours_help':
      'Hoeveel uur aan recente sessies in het overzicht worden opgenomen (1 tot 168).',
    'setting_max-sessions_label': 'Sessies in het overzicht',
    'setting_max-sessions_help':
      'Maximaal aantal sessies in de overzichtsgrafiek (1 tot 100).',
    'setting_turns-per-session_label': 'Beurten per sessie',
    'setting_turns-per-session_help':
      'Hoeveel recente beurten per sessie worden getoond (1 tot 20).',
    'setting_color-by_label': 'Kleuren op',
    'setting_color-by_help':
      'Kies of knooppunten worden gekleurd op type of op live status.',
    'setting_color-by_type': 'Type knooppunt',
    'setting_color-by_status': 'Live status',
    kind_task: 'Taak',
    kind_session: 'Sessie',
    kind_turn: 'Beurt',
    kind_tool: 'Toolaanroep',
    kind_subagent: 'Subagent',
    kind_more: 'Eerdere stappen',
    status_running: 'Actief',
    status_waiting: 'Wachtend',
    status_queued: 'In wachtrij',
    status_done: 'Klaar',
    status_failed: 'Mislukt',
    status_cancelled: 'Geannuleerd',
    status_idle: 'Inactief',
    ui_empty: 'Nog geen zichtbare agentactiviteit.',
    ui_filter_all: 'Alle knooppunten',
    ui_filter_active: 'Alleen actief',
    ui_zoom_in: 'Inzoomen',
    ui_zoom_out: 'Uitzoomen',
    ui_node_count: '{{count}} knooppunten',
    ui_earlier_steps: 'Eerdere stappen: +{{count}}',
    ui_click_to_show: 'Klik om uit te klappen',
    state_truncated: 'De grafiek is ingekort (knooppuntlimiet: {{count}}).',
    help_collapsed:
      'Voltooide beurten zijn standaard ingeklapt. Klap een knooppunt uit om de stappen te bekijken.',
    error_no_permission:
      'De grafiek heeft toestemming nodig om agentsessies te lezen.',
    error_no_task_permission:
      'De grafiek heeft toestemming nodig om taken te lezen.',
    error_load_failed:
      'De grafiek kon de bron niet openen. Probeer het opnieuw.',
    error_source_unavailable: 'Bronobject is niet beschikbaar.',
    aria_graph_region: 'Paneel Agentgrafiek',
    aria_graph_canvas: 'Diagram Agentgrafiek',
    aria_toggle_active: 'Filter voor actieve knooppunten in- of uitschakelen',
    aria_toggle_color: 'Kleurmodus voor knooppunten wisselen',
    aria_zoom_in: 'Inzoomen op grafiek',
    aria_zoom_out: 'Uitzoomen op grafiek',
    aria_select_node: 'Knooppunt {{label}} inspecteren',
    aria_node_details: 'Details van geselecteerd knooppunt',
    aria_open_source: 'Bronobject openen',
    aria_settings_region: 'Instellingen Agentgrafiek',
  },
  extAgentSessionInspector: {
    card_name: 'Inspector',
    card_summary:
      'Sessiestatistieken en diagnostiek met strikte geheimenfiltering.',
    card_description:
      'Toont wat Rox voor een agentsessie heeft vastgelegd: gebeurtenissen gegroepeerd per beurt en stap, foutlocatie per gebeurtenis en statistieken per beurt voor tokens, cache, latentie, modeltijd en tooltijd. Geheimen worden verborgen in de interface en bij export. Sessies van anderen blijven ontoegankelijk.',
    help_overview:
      'Open Inspector naast elke agentsessie waartoe je toegang hebt. Wissel tussen Gebeurtenissen en Statistieken, filter op gebeurtenistype om fouten op te sporen of exporteer geanonimiseerde diagnostiek in JSON.',
    listing_task:
      'Spoor fouten op en inspecteer token- en latentiestatistieken per beurt voor een agentsessie.',
    listing_example:
      'Filter een sessie van 3 beurten op "tool" om een mislukte aanroep te vinden en de herkomst van beurt en stap te inspecteren.',
    listing_first_run: 'Inspector openen',
    cap_events_log:
      'Gebeurtenissen gegroepeerd per beurt en stap met typefilter en foutzoeker',
    cap_statistics:
      'Statistieken per beurt: tokens, cache-hitratio, latentie tot eerste token, model- en tooltijd',
    cap_redacted_export:
      'Meerlaagse geheimenfiltering in de interface en JSON-diagnostiekexport',
    keyword_inspector: 'inspector',
    keyword_diagnostics: 'diagnostiek',
    keyword_statistics: 'statistieken',
    panel_inspector: 'Inspector',
    panel_settings: 'Inspector',
    action_open_inspector: 'Openen in Inspector',
    action_export: 'Diagnostiek exporteren',
    action_locate_failure: 'Fout opsporen',
    command_export_diagnostics: 'Sessiediagnostiek exporteren',
    tool_inspect_session_title: 'Sessiediagnostiek inspecteren',
    perm_sessions_read_reason:
      'Geanonimiseerde gebeurtenissen en statistieken tonen voor sessies die je al kunt openen.',
    'setting_default-view_label': 'Standaardtabblad',
    'setting_default-view_help':
      'Kies of Inspector opent op Gebeurtenissen of Statistieken.',
    'setting_extra-redaction-patterns_label': 'Extra anonimiseringspatronen',
    'setting_extra-redaction-patterns_help':
      'Aanvullende regex-patronen boven op de anonimiseringsregels van de host; ingebouwde regels kunnen niet worden uitgeschakeld.',
    view_events: 'Gebeurtenissen',
    view_statistics: 'Statistieken',
    filter_type: 'Filteren op type',
    filter_failures_only: 'Alleen fouten',
    status_ok: 'OK',
    status_running: 'Actief',
    status_failed: 'Mislukt',
    status_cancelled: 'Geannuleerd',
    ui_turn_step: 'Beurt {{turn}} · Stap {{step}}',
    ui_ancestry: 'Beurt {{turn}} / Stap {{step}}',
    ui_open_session_first:
      'Open een agentsessie om gebeurtenissen en statistieken te inspecteren.',
    ui_no_events:
      'Geen overeenkomende gebeurtenissen vastgelegd voor deze sessie.',
    col_turn: 'Beurt',
    col_steps: 'Stappen',
    col_tokens: 'Tokens',
    col_cache: 'Cache',
    col_first_token: 'Eerste token',
    col_model_ms: 'Model',
    col_tool_ms: 'Tools',
    col_errors: 'Fouten',
    toast_export_ready:
      'Open Inspector bij een sessie om geanonimiseerde diagnostiek in JSON te downloaden.',
    redacted: '[verborgen]',
    help_redaction:
      'Geheimen, headers, onbewerkte toolargumenten en metadata worden verborgen in de weergave en in exports.',
    error_no_access: 'Je hebt geen toegang tot deze sessie.',
    error_no_permission:
      'Inspector heeft toestemming nodig om agentsessies te lezen.',
    aria_inspector_region: 'Paneel Sessie-inspector',
    aria_settings_region: 'Instellingen Sessie-inspector',
    aria_view_tabs: 'Inspector-weergaven',
    aria_tab_events: 'Sessiegebeurtenissen tonen',
    aria_tab_statistics: 'Sessiestatistieken tonen',
    aria_locate_failure: 'Naar eerste mislukte gebeurtenis springen',
    aria_export_diagnostics: 'Geanonimiseerde diagnostiek in JSON exporteren',
    aria_failures_only: 'Alleen mislukte gebeurtenissen tonen',
    aria_select_event:
      'Gebeurtenis {{type}} bij beurt {{turn}} stap {{step}} selecteren',
    aria_event_detail: 'Details en herkomst van geselecteerde gebeurtenis',
    aria_stats_table: 'Sessiestatistieken per beurt',
  },
  extAgentTerminals: {
    card_name: 'Agentterminals',
    card_summary: 'Volg de terminals van de agent en neem de controle over.',
    card_description:
      'Geeft de agent terminals die open blijven tussen toolaanroepen en als tabbladen naast de sessie verschijnen. Je kunt de uitvoer volgen, de controle overnemen en de opdracht stoppen. Andere profielen zien de stream niet.',
    help_passwords: 'Laat de agent nooit wachtwoorden typen. Voer ze zelf in.',
    listing_first_run: 'Agentterminals openen',
    panel_terminals: 'Agentterminals',
    panel_settings: 'Instellingen Agentterminals',
    action_take_over: 'Controle overnemen',
    action_stop: 'Stoppen',
    adapter_terminal: 'PTY-uitvoeradapter voor Agentterminal',
    tool_open_title: 'Terminal openen',
    tool_send_title: 'Naar terminal sturen',
    tool_read_title: 'Terminaluitvoer lezen',
    tool_signal_title: 'Signaal naar terminal sturen',
    tool_close_title: 'Terminal sluiten',
    tool_list_title: 'Terminals weergeven',
    perm_sessions_read_reason:
      'Terminals koppelen aan de actieve sessie en het eigenaarsprofiel.',
    perm_process_launch_reason:
      'Een shell starten op de machine van de sessie.',
    'setting_max-agent-terminals_label': 'Maximaal aantal open terminals',
    'setting_max-read-bytes_label': 'Maximale leesbuffer (bytes)',
    'setting_idle-silence-ms_label': 'Stiltevenster bij inactiviteit (ms)',
    'setting_timeout-ms_label': 'Wachttijd voor opdracht (ms)',
    setting_cols_label: 'Terminalkolommen',
    setting_rows_label: 'Terminalrijen',
    badge_agent_control: 'Agentbesturing',
    badge_user_control: 'Gebruikersbesturing',
    label_terminal_output: 'Terminaluitvoer',
    state_no_terminals: 'Geen actieve terminals voor deze sessie.',
    toast_stopped: 'Terminal gestopt.',
    error_taken_over:
      'Jij bestuurt deze terminal. De agent kan deze alleen lezen.',
    error_limit: 'Terminallimiet bereikt. Sluit er eerst een.',
    error_not_found: 'Terminal niet gevonden.',
  },
  extAgentTraces: {
    card_name: 'Agenttraces',
    card_summary:
      'Tijdlijn van toolaanroepen, wachttijden, fouten en subagents met geheimenfiltering.',
    card_description:
      'Zie waar een agent bij elke beurt tijd aan besteedt: toolaanroepen, wachten op jou, fouten en subagents. Filter spans, spoor de langste overlappende aanroep op, vergelijk beurten en exporteer geanonimiseerde OTLP JSON of HTML.',
    help_overview:
      'Open het paneel Trace op een zichtbare agentsessie om fasetotalen te inspecteren, de traagste overlappende aanroep te vinden en opgeschoonde tijdlijnen te exporteren.',
    listing_task:
      'Inspecteer waar een agentbeurt tijd aan besteedde bij tools, wachttijden, fouten en subagents.',
    listing_example:
      'Vind de traagste van drie overlappende toolaanroepen en exporteer een geanonimiseerde trace-momentopname.',
    listing_first_run: 'Agenttraces openen',
    cap_waterfall:
      'Watervalweergave per beurt met fase-uitsplitsing en interval-unie',
    cap_slowest_call:
      'Automatische markering van de langste overlappende aanroep',
    cap_redacted_export:
      'Geheimenfiltering in de interface, OTLP JSON- en HTML-exports',
    keyword_traces: 'traces',
    keyword_waterfall: 'waterval',
    keyword_otlp: 'otlp',
    panel_trace: 'Trace',
    panel_overview: 'Traces',
    panel_settings: 'Agenttraces',
    action_trace_session: 'Deze sessie tracen',
    action_export_otlp: 'OTLP JSON exporteren',
    action_export_html: 'HTML-momentopname exporteren',
    command_open_traces: 'Agenttraces openen',
    tool_agent_traces_title: 'Agenttraces inspecteren',
    perm_sessions_read_reason:
      'De geanonimiseerde logprojectie lezen van sessies die je kunt openen om de tijdlijn op te bouwen.',
    perm_network_connect_reason:
      'Optioneel: geanonimiseerde OTLP-traces verzenden naar een door jou geconfigureerde collectorhost.',
    'setting_redaction-patterns_label': 'Extra anonimiseringspatronen',
    'setting_redaction-patterns_help':
      "Door komma's of nieuwe regels gescheiden regex-patronen boven op de ingebouwde geheimenregels.",
    'setting_export-includes-arguments_label':
      'Geanonimiseerde argumenten opnemen in exports',
    'setting_export-includes-arguments_help':
      'Standaard uitgeschakeld. Ook wanneer ingeschakeld worden alle gedetecteerde geheimen vervangen door [redacted].',
    'setting_otlp-endpoint_label': 'OTLP/HTTP-traces-eindpunt',
    'setting_otlp-endpoint_help':
      'Optionele collector-URL voor automatische export van beurten.',
    'setting_auto-export_label': 'Voltooide beurten automatisch exporteren',
    'setting_auto-export_help':
      'Standaard uitgeschakeld. Vereist de optionele machtiging network.connect.',
    phase_waiting: 'Wacht op jou',
    phase_startup: 'Starten',
    phase_compaction: 'Comprimeren',
    phase_tools: 'Tools',
    phase_subagents: 'Subagents',
    phase_writing: 'Schrijven',
    phase_thinking: 'Nadenken',
    phase_model: 'Model',
    filter_all: 'Alles',
    filter_tools: 'Tools',
    filter_subagents: 'Subagents',
    filter_waits: 'Wachttijden',
    filter_errors: 'Fouten',
    label_slowest: 'Traagste aanroep',
    ui_turn_label: 'Beurt #{{index}}',
    ui_compare_none: 'Geen vergelijking',
    ui_compare_heading: 'Beurtvergelijking',
    ui_filter_placeholder: 'Spans filteren…',
    ui_open_session_first: 'Open een agentsessie om de trace te inspecteren.',
    ui_no_turns: 'Nog geen vastgelegde beurten voor deze sessie.',
    ui_timing_unavailable:
      'Afgespeelde geschiedenis gedetecteerd: timing per span kan bij benadering zijn.',
    help_redaction:
      'Weergaven en exports vervangen sleutels, tokens en wachtwoorden door [redacted].',
    error_no_permission:
      'Agenttraces heeft toestemming nodig om agentsessies te lezen.',
    error_no_turn: 'Deze sessie heeft geen dergelijke beurt.',
    error_export_blocked:
      'Automatisch exporteren vereist de optionele machtiging network.connect.',
    error_collector_failed:
      'De OTLP-collector heeft de trace niet geaccepteerd.',
    aria_traces_region: 'Paneel Agenttraces',
    aria_overview_region: 'Overzicht Agenttraces',
    aria_settings_region: 'Instellingen Agenttraces',
    aria_select_turn: 'Beurt selecteren',
    aria_compare_turn: 'Beurt selecteren om te vergelijken',
    aria_filter_query: 'Spans filteren op tekst',
    aria_filter_kind: 'Spans filteren op categorie',
    aria_export_otlp: 'Geanonimiseerde OTLP JSON exporteren',
    aria_export_html: 'Geanonimiseerde HTML-momentopname exporteren',
  },
  extCatalogSources: {
    card_name: 'Catalogusbronnen',
    card_summary:
      'Importeer ondertekende externe extensie-indexen in de wachtrij voor curatorconcepten.',
    card_description:
      'Voegt ondertekende extensie-indexbronnen van derden toe voor curators. Elk geverifieerd item wordt uitsluitend als concept klaargezet voor beoordeling door een curator — niets wordt automatisch gepubliceerd of direct installeerbaar. Als je deze extensie uitschakelt, blijft de hoofd-Marketplace van Rox gewoon werken.',
    help_overview:
      'Configureer elke bron-URL met de bijbehorende vastgezette Ed25519-publieke sleutel. Ongeldige of ontbrekende handtekeningen worden geweigerd voordat er een concept wordt aangemaakt.',
    listing_first_run: 'Wachtrij curatorconcepten openen',
    panel_settings: 'Catalogusbronnen',
    panel_drafts: 'Curatorconcepten (extern)',
    command_import: 'Ondertekende index importeren in curatorconcepten',
    tool_read_title: 'Catalogusbronnen en concepten weergeven',
    perm_network_connect_reason:
      'Het ondertekende indexbestand en de bijbehorende losse Ed25519-handtekening downloaden.',
    perm_profile_read_reason:
      'Geconfigureerde externe catalogusbronnen en klaargezette concepten lezen.',
    perm_profile_write_reason:
      'Definities van externe catalogusbronnen en vastgezette publieke sleutels opslaan.',
    perm_catalog_propose_reason:
      'Dien geverifieerde externe extensievermeldingen in als curatorconcepten zonder ze te publiceren of installeren.',
    setting_sources_label: 'Ondertekende indexbronnen',
    setting_sources_help:
      "Lijst van HTTPS-index-URL's gekoppeld aan vastgezette Ed25519-publieke sleutels.",
    setting_max_bytes_label: 'Maximale indexgrootte (bytes)',
    setting_timeout_label: 'Ophaaltime-out (ms)',
    ui_draft_badge: 'Concept (beoordeling door curator vereist)',
    ui_no_drafts: 'Nog geen externe indexconcepten klaargezet',
    ui_source_hash: 'Inhoudshash: {{hash}}',
    ui_import_requested:
      'Import van ondertekende index klaargezet in curatorconcepten',
    error_signature_invalid:
      'De indexhandtekening komt niet overeen met de vastgezette sleutel. Er is niets geïmporteerd.',
    error_signature_missing:
      'De index heeft geen losse handtekening. Er is niets geïmporteerd.',
    error_not_curator: 'Alleen een curator kan een externe index importeren.',
    error_fetch_failed: 'De index kon niet worden gedownload.',
    error_too_large: 'De index overschrijdt de maximaal toegestane grootte.',
    diag_no_network:
      'Netwerktoestemming is niet verleend; het importeren van externe indexen is uitgeschakeld.',
    diag_invalid_source_url:
      "Een of meer geconfigureerde bron-URL's zijn geen geldige HTTPS-eindpunten.",
  },
  extChatStyling: {
    card_name: 'Gespreksstijl',
    card_summary:
      "Omkeerbare stijl voor berichten, invoerveld en activiteit met Rox-designtokens in lichte en donkere thema's.",
    card_description:
      "Biedt alternatieve opmaak voor gebruikersberichten, het invoerveld, toolrijen en werkindicatoren, volledig gebouwd op semantische Rox-designtokens. Werkt in lichte en donkere thema's, behoudt conceptinvoer en focus bij wisselen en herstelt de standaardweergave direct bij uitschakelen.",
    help_overview:
      'Animaties worden automatisch uitgeschakeld wanneer je systeem om minder beweging vraagt. Uitschakelen herstelt de standaardopmaak zonder achterblijvende attributen.',
    listing_first_run: 'Voorvertoning Gespreksstijl',
    panel_style_preview: 'Voorvertoning Gespreksstijl',
    panel_settings: 'Gespreksstijl',
    command_toggle_styling: 'Gespreksstijl in- of uitschakelen',
    'setting_user-bubbles_label': 'Tekstballonnen voor gebruikersberichten',
    setting_composer_label: 'Stijl van invoerveld',
    setting_composer_default: 'Standaard',
    setting_composer_raised: 'Verhoogd',
    'setting_tool-rows_label': 'Rijen met toolaanroepen',
    'setting_tool-rows_surface': 'Gevuld vlak',
    'setting_tool-rows_outline': 'Omlijnd',
    'setting_tool-rows_plain': 'Eenvoudig',
    'setting_compact-work-rows_label': 'Compacte werkrijen',
    'setting_work-indicator_label': 'Werkindicator',
    'setting_work-indicator_rox': 'Standaard',
    'setting_work-indicator_grid': 'Raster',
    'setting_work-indicator_dots': 'Stippen',
    'setting_label-shimmer_label': 'Gloed op actieve werklabels',
    'setting_code-chips_label': 'Omlijnde inline codechips',
    ui_preview_user_msg: 'Voorvertoning conceptbericht',
    ui_preview_tool_row: 'Controle op werkruimte uitvoeren',
    error_variant_invalid:
      'Ongeldige stijlvariant geweigerd; standaard gespreksweergave behouden.',
    diag_variant_unmounted:
      'Gespreksstijl is ingeschakeld maar er is momenteel geen chatroot gekoppeld.',
  },
  extComputerControl: {
    card_name: 'Computerbesturing',
    card_summary:
      'Laat een agent werken in één venster dat je kiest op macOS of Windows.',
    card_description:
      'De agent kan alleen het venster zien en bedienen dat jij kiest. Wachtwoorden, inlogschermen, toestemmingsvensters en alle andere vensters blijven buiten bereik. Toegang intrekken stopt de invoer onmiddellijk.',
    tool_act_title: 'Geselecteerd venster bedienen',
    adapter_desktop_title: 'Adapter voor desktopvensterbesturing',
    panel_settings: 'Computerbesturing',
    perm_computer_control_reason:
      'Alleen het ene venster dat je kiest bekijken en klikken of typen sturen.',
    perm_sessions_read_reason:
      'Venstermachtigingen koppelen aan de actieve agentsessie.',
    perm_process_launch_reason:
      'De ondertekende Rox desktop-helper starten op macOS of Windows.',
    setting_system_input_label:
      'Verzoeken toestaan om muis en toetsenbord van het systeem te gebruiken',
    setting_lease_label: 'Toegang eindigt na (minuten)',
    setting_max_hold_label: 'Maximale muisklikduur (ms)',
    setting_protected_apps_label:
      "Extra apps die de agent nooit mag aanraken (door komma's gescheiden)",
    setting_screenshot_edge_label: 'Maximale lange zijde van schermopname (px)',
    picker_title: 'Kies een venster voor de agent',
    picker_empty: 'Er kan momenteel geen venster worden gedeeld.',
    action_grant_window: 'Geselecteerd venster delen',
    action_revoke: 'Toegang intrekken',
    action_stop: 'Computerbesturing stoppen',
    status_ready: 'Klaar voor vensterselectie',
    error_protected_surface:
      'Dit venster is beveiligd en kan niet worden bestuurd.',
    error_window_not_selected:
      'De agent mag alleen werken in het venster dat je hebt geselecteerd.',
    error_secure_field_focused:
      'Invoer is gepauzeerd zolang een wachtwoordveld actief is.',
    error_lease_revoked: 'Toegang is ingetrokken. Kies het venster opnieuw.',
    error_lease_expired: 'Toegang is verlopen. Kies het venster opnieuw.',
    error_session_locked:
      'Het scherm is vergrendeld. Computerbesturing is gepauzeerd.',
    error_helper_unavailable:
      'De helper draait niet. Open de extensie-instellingen.',
    error_os_permission_missing:
      'Verleen Toegankelijkheid en Schermopname aan de Rox-helper in de systeeminstellingen.',
    error_unsupported_platform:
      'Computerbesturing werkt alleen op macOS- en Windows-desktop.',
    help_undo:
      'Invoer die al is uitgevoerd kan niet ongedaan worden gemaakt. Controleer het venster vóór de volgende stap.',
  },
  extConnectionsManager: {
    card_name: 'Verbindingen',
    card_summary: 'Beheer connectors en externe MCP-servers.',
    card_description:
      'Eén pagina voor je gekoppelde apps en aangepaste MCP-servers. Voeg een server toe, test deze, schakel deze in of uit en verwijder deze. Een uitgeschakelde server geeft de agent geen tools.',
    help_overview:
      'Als je de extensie uitschakelt, blijven je opgeslagen MCP-servers bewaard in Instellingen. Als je een server verwijdert, wordt ook de OAuth-machtiging verwijderd.',
    listing_first_run: 'Een MCP-server toevoegen',
    page_connections_title: 'Verbindingen',
    action_add: 'MCP-server toevoegen',
    action_test: 'Verbinding testen',
    action_enable: 'Inschakelen',
    action_disable: 'Uitschakelen',
    action_remove: 'Verwijderen',
    tool_probe_title: 'MCP-serververbinding testen',
    tool_invoke_title: 'Beheerde MCP-tool aanroepen',
    perm_connections_manage_reason:
      'Je MCP-servers weergeven, toevoegen, inschakelen, uitschakelen, testen en verwijderen.',
    perm_sessions_read_reason:
      'Verbindingsstatus voor open sessies vernieuwen.',
    perm_network_connect_reason:
      'Opgeslagen servers controleren die door de adresbeveiliging en de allowlist van de organisatie komen.',
    setting_allowed_hosts_label: 'Toegestane serverhosts',
    setting_allowed_hosts_help:
      "Door komma's gescheiden hostpatronen (bijv. mcp.example.com, *.example.com). Leeg gebruikt alleen de Rox-adresbeveiliging.",
    setting_confirm_before_enable_label:
      'Bevestigen vóór het inschakelen van een server',
    form_name_label: 'Servernaam',
    form_url_label: 'Server-URL',
    status_enabled: 'Ingeschakeld',
    status_disabled: 'Uitgeschakeld',
    test_ok: 'Verbonden. Tools: {{count}}',
    test_failed: 'Kan geen verbinding maken: {{reason}}',
    ui_empty: 'Nog geen aangepaste MCP-servers toegevoegd.',
    ui_server_added: 'Server {{name}} toegevoegd.',
    error_host_not_allowed: 'Je organisatie staat dit adres niet toe.',
    error_name_taken: 'Er bestaat al een server met deze naam.',
    error_conflict:
      'De lijst is gewijzigd. Controleer de lijst en probeer het opnieuw.',
    error_invalid_draft: 'Controleer de servernaam, URL en headers.',
    confirm_enable:
      'Deze server ontvangt verzoeken van je agents. Wil je deze inschakelen?',
    diag_missing_permission:
      'Verleen de machtiging connections.manage om MCP-servers te beheren.',
  },
  extConnectorDingtalk: {
    card_name: 'DingTalk-werkgegevens',
    card_summary: 'Lees je DingTalk-agenda vanuit Rox via dws.',
    card_description:
      'Koppel het DingTalk-account dat dws op je computer gebruikt. De agent leest de agenda die je account kan zien. Een geweigerde autorisatie stopt de actie: Rox probeert niet opnieuw en start geen nieuwe aanmelding. Rox installeert dws niet.',
    tool_run_title: 'DingTalk-agenda lezen',
    adapter_cli_title: 'dws-provideradapter',
    setting_bin_dir_label: 'Map met dws',
    setting_allow_changes_label: 'Wijzigingen toestaan',
    setting_timeout_label: 'Tijdslimiet voor opdracht (ms)',
    help_admin:
      'Je organisatiebeheerder moet CLI-toegang toestaan in de DingTalk-ontwikkelaarsconsole.',
    detail_connected_as: 'Ingelogd als {{name}}, {{corp}}',
    account_title: 'DingTalk-account',
    status_connected: 'Verbonden',
    status_disconnected: 'Niet verbonden',
    status_checking: 'Controleren',
    status_unavailable: 'Niet beschikbaar',
    action_connect: 'DingTalk koppelen',
    action_sign_out: 'Uitloggen',
    action_retry: 'Opnieuw proberen',
    action_cancel: 'Annuleren',
    action_open: 'Autorisatiepagina openen',
    sign_out_body:
      'Hiermee log je de CLI ook uit in je eigen terminal op die computer.',
    perm_launch: 'De leveranciers-CLI dws uitvoeren op de gekozen computer.',
    perm_read: 'Gegevens lezen die je account kan zien.',
    perm_write: 'Gegevens wijzigen nadat je toestemming hebt gegeven.',
    perm_connect: 'Het account in- en uitloggen.',
    help_shared:
      'De CLI bewaart één aanmelding per computer. Rox en je terminal delen deze.',
    help_disable:
      'Als je de extensie uitschakelt, verdwijnen de tool, handleiding en accountsectie. Je Rox-documenten en -sessies blijven behouden.',
    error_cli_missing:
      'dws is niet geïnstalleerd op deze computer. Rox installeert het niet. Installeer het zelf of stel de map in bij Instellingen.',
    error_cli_not_executable:
      'dws is gevonden maar kan niet worden uitgevoerd. Controleer de bestandsrechten.',
    error_platform: 'DingTalk wordt niet ondersteund op dit computerplatform.',
    error_no_runtime: 'Kies eerst een computer voor deze extensie.',
    error_signed_out:
      'DingTalk is niet gekoppeld. Koppel het op de extensiepagina.',
    error_unverified:
      'De aanmelding bij DingTalk kon niet worden bevestigd. Probeer het opnieuw.',
    error_auth_denied:
      'Autorisatie is geweigerd. Er is niets geschreven en geen nieuwe aanmelding gestart.',
    error_change_not_allowed:
      'Deze actie wijzigt gegevens. Wijzigingen zijn niet toegestaan voor deze extensie.',
    error_command_failed: 'De opdracht is mislukt.',
    error_timeout: 'De opdracht is niet op tijd voltooid.',
    error_output_too_large: 'De opdracht gaf meer dan 1 MiB terug.',
    error_revoked: 'De toegang is ingetrokken. De opdracht is niet uitgevoerd.',
  },
  extConnectorFeishu: {
    card_name: 'Feishu / Lark-documenten',
    card_summary: 'Lees en bewerk Feishu-documenten vanuit Rox via lark-cli.',
    card_description:
      'Koppel het Feishu- of Lark-account dat lark-cli al op je computer gebruikt. De agent opent documenten waartoe je toegang hebt en bewerkt ze nadat je wijzigingen toestaat. Rox installeert lark-cli niet.',
    tool_run_title: 'Feishu-documentactie uitvoeren',
    adapter_cli_title: 'lark-cli-provideradapter',
    setting_bin_dir_label: 'Map met lark-cli',
    setting_allow_changes_label: 'Wijzigingen toestaan',
    setting_timeout_label: 'Tijdslimiet voor opdracht (ms)',
    settings_link_app: 'App koppelen',
    error_no_app:
      'Er is geen Feishu-app gekoppeld in lark-cli. Koppel eerst een app.',
    confirm_replace_app:
      'Als je een andere app koppelt, worden de huidige lark-cli-configuratie en aanmeldingen vervangen.',
    account_title: 'Feishu-account',
    status_connected: 'Verbonden',
    status_disconnected: 'Niet verbonden',
    status_checking: 'Controleren',
    status_unavailable: 'Niet beschikbaar',
    action_connect: 'Feishu koppelen',
    action_sign_out: 'Uitloggen',
    action_retry: 'Opnieuw proberen',
    action_cancel: 'Annuleren',
    action_open: 'Autorisatiepagina openen',
    sign_out_body:
      'Hiermee log je de CLI ook uit in je eigen terminal op die computer.',
    perm_launch:
      'De leveranciers-CLI lark-cli uitvoeren op de gekozen computer.',
    perm_read: 'Gegevens lezen die je account kan zien.',
    perm_write: 'Gegevens wijzigen nadat je toestemming hebt gegeven.',
    perm_connect: 'Het account in- en uitloggen.',
    help_shared:
      'De CLI bewaart één aanmelding per computer. Rox en je terminal delen deze.',
    help_disable:
      'Als je de extensie uitschakelt, verdwijnen de tool, handleiding en accountsectie. Je Rox-documenten en -sessies blijven behouden.',
    error_cli_missing:
      'lark-cli is niet geïnstalleerd op deze computer. Rox installeert het niet. Installeer het zelf of stel de map in bij Instellingen.',
    error_cli_not_executable:
      'lark-cli is gevonden maar kan niet worden uitgevoerd. Controleer de bestandsrechten.',
    error_platform: 'Feishu wordt niet ondersteund op dit computerplatform.',
    error_no_runtime: 'Kies eerst een computer voor deze extensie.',
    error_signed_out:
      'Feishu is niet gekoppeld. Koppel het op de extensiepagina.',
    error_unverified:
      'De aanmelding bij Feishu kon niet worden bevestigd. Probeer het opnieuw.',
    error_auth_denied:
      'Autorisatie is geweigerd. Er is niets geschreven en geen nieuwe aanmelding gestart.',
    error_change_not_allowed:
      'Deze actie wijzigt gegevens. Wijzigingen zijn niet toegestaan voor deze extensie.',
    error_command_failed: 'De opdracht is mislukt.',
    error_timeout: 'De opdracht is niet op tijd voltooid.',
    error_output_too_large: 'De opdracht gaf meer dan 1 MiB terug.',
    error_revoked: 'De toegang is ingetrokken. De opdracht is niet uitgevoerd.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary: 'Bekijk je Tencent Meeting-agenda in Rox via tmeet.',
    card_description:
      'Koppel het Tencent Meeting-account dat tmeet op je computer gebruikt. De agent geeft de vergaderingen van de dag weer in jouw tijdzone. Voor het wijzigen van een vergadering is je afzonderlijke toestemming nodig. Rox installeert tmeet niet.',
    tool_run_title: 'Tencent Meeting-agenda weergeven of bijwerken',
    adapter_cli_title: 'tmeet-provideradapter',
    setting_bin_dir_label: 'Map met tmeet',
    setting_allow_changes_label: 'Wijzigingen toestaan',
    setting_timeout_label: 'Tijdslimiet voor opdracht (ms)',
    setting_time_zone_label: 'Tijdzone voor vergaderlijsten',
    detail_connected_as: 'Ingelogd als {{name}}',
    help_tz: 'Tijden worden getoond in de tijdzone van je Rox-profiel.',
    account_title: 'Tencent Meeting-account',
    status_connected: 'Verbonden',
    status_disconnected: 'Niet verbonden',
    status_checking: 'Controleren',
    status_unavailable: 'Niet beschikbaar',
    action_connect: 'Tencent Meeting koppelen',
    action_sign_out: 'Uitloggen',
    action_retry: 'Opnieuw proberen',
    action_cancel: 'Annuleren',
    action_open: 'Autorisatiepagina openen',
    sign_out_body:
      'Hiermee log je de CLI ook uit in je eigen terminal op die computer.',
    perm_launch: 'De leveranciers-CLI tmeet uitvoeren op de gekozen computer.',
    perm_read: 'Gegevens lezen die je account kan zien.',
    perm_write: 'Gegevens wijzigen nadat je toestemming hebt gegeven.',
    perm_connect: 'Het account in- en uitloggen.',
    help_shared:
      'De CLI bewaart één aanmelding per computer. Rox en je terminal delen deze.',
    help_disable:
      'Als je de extensie uitschakelt, verdwijnen de tool, handleiding en accountsectie. Je Rox-documenten en -sessies blijven behouden.',
    error_cli_missing:
      'tmeet is niet geïnstalleerd op deze computer. Rox installeert het niet. Installeer het zelf of stel de map in bij Instellingen.',
    error_cli_not_executable:
      'tmeet is gevonden maar kan niet worden uitgevoerd. Controleer de bestandsrechten.',
    error_platform:
      'Tencent Meeting wordt niet ondersteund op dit computerplatform.',
    error_no_runtime: 'Kies eerst een computer voor deze extensie.',
    error_signed_out:
      'Tencent Meeting is niet gekoppeld. Koppel het op de extensiepagina.',
    error_unverified:
      'De aanmelding bij Tencent Meeting kon niet worden bevestigd. Probeer het opnieuw.',
    error_auth_denied:
      'Autorisatie is geweigerd. Er is niets geschreven en geen nieuwe aanmelding gestart.',
    error_change_not_allowed:
      'Deze actie wijzigt gegevens. Wijzigingen zijn niet toegestaan voor deze extensie.',
    error_command_failed: 'De opdracht is mislukt.',
    error_timeout: 'De opdracht is niet op tijd voltooid.',
    error_output_too_large: 'De opdracht gaf meer dan 1 MiB terug.',
    error_revoked: 'De toegang is ingetrokken. De opdracht is niet uitgevoerd.',
  },
  extConnectorWecom: {
    card_name: 'WeCom-adresboek',
    card_summary:
      "Zoek collega's in het WeCom-adresboek vanuit Rox via wecom-cli.",
    card_description:
      'Koppel de WeCom-bot die wecom-cli op je computer gebruikt. De agent zoekt op naam in het adresboek en toont de afdeling en functie van de persoon. Rox installeert wecom-cli niet.',
    tool_run_title: 'Zoeken in WeCom-adresboek',
    adapter_cli_title: 'wecom-cli-provideradapter',
    setting_bin_dir_label: 'Map met wecom-cli',
    setting_allow_changes_label: 'Wijzigingen toestaan',
    setting_timeout_label: 'Tijdslimiet voor opdracht (ms)',
    help_no_revoke:
      'wecom-cli kan zijn autorisatie niet intrekken. Ontkoppelen blokkeert elke opdracht in Rox onmiddellijk. De CLI-aanmelding op de computer blijft bestaan totdat je deze zelf verwijdert.',
    action_disconnect: 'Ontkoppelen',
    action_change_bot: 'Bot wijzigen',
    account_title: 'WeCom-account',
    status_connected: 'Verbonden',
    status_disconnected: 'Niet verbonden',
    status_checking: 'Controleren',
    status_unavailable: 'Niet beschikbaar',
    action_connect: 'WeCom koppelen',
    action_sign_out: 'Uitloggen',
    action_retry: 'Opnieuw proberen',
    action_cancel: 'Annuleren',
    action_open: 'Autorisatiepagina openen',
    sign_out_body:
      'Hiermee log je de CLI ook uit in je eigen terminal op die computer.',
    perm_launch:
      'De leveranciers-CLI wecom-cli uitvoeren op de gekozen computer.',
    perm_read: 'Gegevens lezen die je account kan zien.',
    perm_write: 'Gegevens wijzigen nadat je toestemming hebt gegeven.',
    perm_connect: 'Het WeCom-account koppelen en ontkoppelen.',
    help_shared:
      'De CLI bewaart één aanmelding per computer. Rox en je terminal delen deze.',
    help_disable:
      'Als je de extensie uitschakelt, verdwijnen de tool, handleiding en accountsectie. Je Rox-documenten en -sessies blijven behouden.',
    error_cli_missing:
      'wecom-cli is niet geïnstalleerd op deze computer. Rox installeert het niet. Installeer het zelf of stel de map in bij Instellingen.',
    error_cli_not_executable:
      'wecom-cli is gevonden maar kan niet worden uitgevoerd. Controleer de bestandsrechten.',
    error_platform: 'WeCom wordt niet ondersteund op dit computerplatform.',
    error_no_runtime: 'Kies eerst een computer voor deze extensie.',
    error_signed_out:
      'WeCom is niet gekoppeld. Koppel het op de extensiepagina.',
    error_unverified:
      'De aanmelding bij WeCom kon niet worden bevestigd. Probeer het opnieuw.',
    error_auth_denied:
      'Autorisatie is geweigerd. Er is niets geschreven en geen nieuwe aanmelding gestart.',
    error_change_not_allowed:
      'Deze actie wijzigt gegevens. Wijzigingen zijn niet toegestaan voor deze extensie.',
    error_command_failed: 'De opdracht is mislukt.',
    error_timeout: 'De opdracht is niet op tijd voltooid.',
    error_output_too_large: 'De opdracht gaf meer dan 1 MiB terug.',
    error_revoked: 'De toegang is ingetrokken. De opdracht is niet uitgevoerd.',
  },
  extControlPackage: {
    card_name: 'Acceptatie-controlepakket',
    card_summary:
      'Pakket uitsluitend voor tests met een opdracht, zijpaneel en eventhandler om host-uitbreidbaarheid te verifiëren.',
    card_description:
      'Koppelt via de standaard Rox Extension SDK zonder uitzonderingen aan de hostkant. Uitgesloten van de 50 gecureerde catalogusaanpassingen.',
    listing_task:
      'Registratie van opdrachten, panelen en gebeurtenissen, machtigingscontroles en schone afsluiting verifiëren.',
    listing_example:
      'Voer de controle-pingopdracht uit, inspecteer het zijpaneel, lever een gebeurtenis tweemaal af en schakel het pakket uit.',
    listing_first_run: 'Controle-ping uitvoeren',
    cap_command: 'Registreert één actie in het opdrachtenpalet',
    cap_panel: 'Toont één zijpaneel bij documenten en taken',
    cap_event: 'Verwerkt object.opened en notification.received idempotent',
    command_ping: 'Controle: pingcontrole uitvoeren',
    command_ping_keyword: 'controle ping acceptatie',
    panel_title: 'Status controlepakket',
    panel_no_target: 'Geen actief object',
    panel_target_label: 'Doel',
    panel_ping_count_label: 'Voltooide pings',
    panel_last_marker_label: 'Laatste markering',
    panel_event_count_label: 'Unieke gebeurtenissen',
    panel_none: 'Geen',
    perm_tasks_read_reason:
      'Leest een begrensde takenlijst tijdens de controle-pingopdracht om machtigingshandhaving door de host aan te tonen.',
    setting_marker_prefix_label: 'Markeringsvoorvoegsel',
    setting_marker_prefix_help:
      'Voorvoegsel dat bij de pingmarkering in de extensieopslag wordt geschreven.',
    toast_ping_done: 'Controle-ping {{marker}} ({{count}} taken)',
    diag_not_active: 'Controlepakket is niet actief.',
    diag_permission_missing: 'Vereiste machtiging tasks.read is niet verleend.',
  },
  extConversationGroups: {
    card_name: 'Gespreksgroepen',
    card_summary:
      'Sorteer en groepeer gesprekken in inklapbare secties met toegestane bulkacties.',
    card_description:
      'Ordent gesprekken met handmatige volgorde, sorteermodi en inklapbare secties. Voert bulkacties uit op geselecteerde gesprekken met machtigingscontrole per item en meldt deelresultaten. De volgorde blijft per profiel behouden na herstart.',
    help_overview:
      'Zet de sorteervolgorde op Handmatig om gesprekken naar je eigen volgorde te slepen, of selecteer meerdere gesprekken voor bulkacties.',
    listing_first_run: 'Gespreksgroepen openen',
    panel_groups: 'Gespreksgroepen',
    panel_settings: 'Gespreksgroepen',
    action_bulk: 'Bulkactie op gesprekken',
    command_collapse_all: 'Alle gesprekssecties inklappen',
    perm_sessions_read_reason:
      'Gesprekken weergeven die je kunt openen om ze te sorteren en groeperen.',
    perm_sessions_write_reason:
      'Geselecteerde gesprekken archiveren, herstellen of markeren waar je toestemming hebt.',
    perm_profile_read_reason:
      'Opgeslagen volgorde, aangepaste groepen en ingeklapte secties koppelen aan het actieve profiel.',
    'setting_sort-mode_label': 'Sorteervolgorde',
    'setting_sort-mode_manual': 'Handmatig',
    'setting_sort-mode_recent': 'Meest recent',
    'setting_sort-mode_waiting': 'Langst wachtend',
    'setting_sort-mode_created': 'Aanmaakdatum',
    'setting_group-by_label': 'Groeperen op',
    'setting_group-by_none': 'Geen',
    'setting_group-by_status': 'Status',
    'setting_group-by_type': 'Type',
    'setting_group-by_custom': 'Aangepaste groepen',
    'setting_confirm-bulk_label': 'Vragen vóór uitvoeren van bulkacties',
    ui_result_partial:
      '{{done}} klaar, {{refused}} geweigerd, {{unchanged}} ongewijzigd',
    ui_ungrouped: 'Ongegroepeerd',
    ui_empty: 'Geen gesprekken in deze sectie',
    error_no_permission: 'Je kunt dit gesprek niet wijzigen.',
    error_order_not_saved: 'De gespreksvolgorde kon niet worden opgeslagen.',
    diag_missing_sessions_read:
      'Gespreksgroepen heeft sessions.read nodig om gesprekken weer te geven.',
    diag_missing_sessions_write:
      'Bulkacties zijn niet beschikbaar omdat sessions.write is ingetrokken.',
  },
  extConversationTitles: {
    card_name: 'Meebewegende gesprekstitels',
    card_summary:
      'Vernieuw automatische titels bij onderwerpwisseling met behoud van handmatige titels.',
    card_description:
      'Wanneer het onderwerp van een gesprek verandert, wordt de automatische titel bijgewerkt op basis van je prompts met model.call en sessions.rename. Een passende titel blijft woord voor woord behouden en een handmatig bewerkte titel wordt nooit overschreven.',
    help_overview:
      'Als je de extensie uitschakelt, blijven alle huidige titels intact en blijft de ingebouwde naamgeving op basis van het eerste bericht actief. Gebruik "Deze titel behouden" om een titel tegen automatische updates te vergrendelen.',
    listing_first_run: 'Gesprekstitel nu vernieuwen',
    command_refresh_title: 'Titel nu vernieuwen',
    keyword_title: 'titel',
    keyword_rename: 'hernoemen',
    action_pin_title: 'Deze titel behouden',
    panel_settings: 'Meebewegende gesprekstitels',
    perm_sessions_read_reason:
      'Je promptberichten lezen om te bepalen of de titel moet worden bijgewerkt.',
    perm_sessions_write_reason:
      'Gesprekken hernoemen waarvan de titel automatisch is gegenereerd.',
    perm_model_call_reason:
      'Een snel model om een beknopte titel vragen wanneer het onderwerp verandert.',
    'setting_target-words_label': 'Streeflengte titel (woorden)',
    'setting_target-words_help':
      'Streefaantal woorden voor niet-CJK-titels, van 1 tot 20.',
    'setting_target-cjk-characters_label': 'Streeflengte titel (CJK-tekens)',
    'setting_target-cjk-characters_help':
      'Streefaantal tekens voor CJK-titels, van 2 tot 40.',
    'setting_max-input-bytes_label': 'Maximale promptinvoer (bytes)',
    'setting_max-input-bytes_help':
      'Gesprekken die deze JSON-bytelimiet overschrijden worden overgeslagen zonder afkappen.',
    'setting_max-output-tokens_label': 'Maximaal aantal uitvoertokens',
    'setting_max-output-tokens_help':
      'Tokenlimiet voor het antwoord van het titelmodel, van 8 tot 128.',
    'setting_timeout-ms_label': 'Modeltime-out (ms)',
    'setting_timeout-ms_help':
      'Maximale wachttijd voor één titelgeneratie-aanroep, van 1000 tot 60000 ms.',
    setting_scope_label: 'Waar titels worden vernieuwd',
    setting_scope_help:
      'Kies alleen klassieke chats of zowel klassieke chats als agentsessies.',
    setting_scope_classic: 'Alleen klassieke AI-chats',
    setting_scope_all: 'Klassieke AI-chats en agentsessies',
    'setting_min-prompts-before-retitle_label':
      'Minimaal aantal prompts vóór automatisch vernieuwen',
    'setting_min-prompts-before-retitle_help':
      'Aantal gebruikersprompts dat nodig is voordat automatische controles op onderwerpwisseling draaien.',
    ui_pinned_badge: 'Titel vastgezet (handmatig)',
    ui_generated_badge: 'Titel automatisch',
    ui_title_updated: 'Titel bijgewerkt naar "{{title}}"',
    ui_title_unchanged: 'De huidige titel past nog steeds bij het onderwerp.',
    ui_title_pinned_toast: 'Titel vergrendeld tegen automatische updates.',
    ui_diag_ok: 'Meebewegende gesprekstitels werkt naar behoren.',
    error_title_pinned:
      'Deze titel is handmatig bewerkt en wordt nooit automatisch overschreven.',
    error_input_too_large:
      'De prompts overschrijden de bytelimiet. De titel blijft ongewijzigd.',
    error_not_admitted:
      'Automatische titels zijn gepauzeerd: AI-gebruiksquotum bereikt.',
    error_empty_title: 'Het model gaf een lege of ongeldige titel terug.',
    error_permission_denied:
      'Vereiste machtigingen (sessions.read, sessions.write, model.call) ontbreken.',
    error_invalid_settings:
      'Instellingen voor titelgeneratie vallen buiten de toegestane grenzen.',
  },
  extDeepseekChatImport: {
    card_name: 'DeepSeek-chatimport',
    card_summary:
      'Upload een DeepSeek-export-ZIP naar een werkruimte naar keuze.',
    card_description:
      'Importeer de chats die je van de DeepSeek-website hebt geëxporteerd. Elk gesprek wordt een Rox-chat met de oorspronkelijke titel, vragen, redenering, links en antwoorden. Hetzelfde archief nogmaals importeren voegt geen duplicaten toe.',
    help_overview:
      'Als je de extensie uitschakelt, blijven de geïmporteerde chats behouden.',
    listing_first_run: 'DeepSeek-chats importeren',
    command_open_import: 'DeepSeek-chats importeren',
    panel_import_title: 'DeepSeek-chats importeren',
    page_settings_title: 'DeepSeek-chatimport',
    tool_import_status_title: 'Status DeepSeek-import',
    perm_files_read_reason: 'Het gekozen ZIP-exportarchief lezen.',
    perm_documents_write_reason:
      'Eén chat aanmaken voor elk geïmporteerd gesprek in de gekozen werkruimte.',
    setting_max_sessions_label: 'Maximaal aantal gesprekken per import',
    setting_max_upload_bytes_label: 'Maximale archiefgrootte (bytes)',
    setting_max_entry_bytes_label: 'Maximale itemgrootte (bytes)',
    setting_max_zip_entries_label: 'Maximaal aantal ZIP-items',
    setting_max_title_chars_label: 'Maximale lengte van chattitel',
    dialog_file: 'Exportbestand',
    dialog_target: 'Werkruimte',
    dialog_import: 'Importeren',
    dialog_progress: 'Importeren {{done}}/{{total}}',
    dialog_result:
      'Geïmporteerd: {{imported}}. Al geïmporteerd: {{existing}}. Overgeslagen: {{skipped}}.',
    error_too_large: 'Het archief overschrijdt de groottelimiet.',
    error_unsafe_path:
      'Het archief bevat een bestandspad buiten het archief. Er is niets geïmporteerd.',
    error_unreadable_archive: 'Het bestand is geen leesbaar ZIP-archief.',
    error_missing_manifest: 'Het archief bevat geen manifest.json.',
    error_missing_index: 'Het archief bevat geen chat_session_index.json.',
    error_unsupported_version: 'Deze exportversie wordt niet ondersteund.',
    error_no_conversations: 'De export bevat geen gesprekken.',
    error_target_not_found: 'De gekozen werkruimte bestaat niet meer.',
    error_busy: 'Er loopt al een andere import.',
    error_cancelled: 'De import is geannuleerd.',
  },
  extExternalTaskboard: {
    card_name: 'Extern takenbord',
    card_summary:
      'GitHub-, GitLab-, Gitea-, Linear- en Jira-issues van een project als lijst en kanbanbord.',
    card_description:
      'Koppel één externe tracker aan een project en bekijk de issues in een lijst- of kanbanbordweergave met paginering, caching en synchronisatiestatus. Bij het wisselen van gekoppeld account worden alle oude gecachete rijen direct gewist. Alleen-lezen in v0.1.',
    help_overview:
      'Deze versie leest externe issues zonder ze te wijzigen. Bij het wisselen van account worden gecachete gegevens van het vorige account gewist.',
    listing_first_run: 'Extern takenbord openen',
    panel_board: 'Externe taken',
    panel_settings: 'Extern takenbord',
    action_link_source: 'Externe tracker koppelen',
    command_refresh: 'Extern takenbord vernieuwen',
    keyword_taskboard: 'takenbord',
    keyword_kanban: 'kanban',
    tool_list_title: 'Gecachete issues van externe tracker weergeven',
    adapter_source_title: 'HTTP-adapter voor externe tracker',
    perm_tasks_read_reason:
      'Taakmetadata van het project lezen om een externe tracker te koppelen.',
    perm_sessions_read_reason:
      'Gecachete externe taken beschikbaar maken voor agentsessies in het project.',
    perm_connections_use_reason:
      'Externe issues lezen via de door jou gekozen trackerverbinding.',
    perm_network_connect_reason:
      "Officiële API's aanroepen van toegestane trackerhosts (GitHub, GitLab, Gitea, Linear, Jira).",
    setting_source_label: 'Tracker',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'GitHub-repository (owner/repo)',
    'setting_gitlab-project_label': 'GitLab-project (host/group/project)',
    'setting_gitea-repo_label': 'Gitea-repository (host/owner/repo)',
    'setting_linear-team-key_label': 'Linear-teamsleutel',
    'setting_jira-base-url_label':
      'Jira-site-URL (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Jira-projectsleutel',
    'setting_default-layout_label': 'Standaardindeling',
    layout_list: 'Lijst',
    layout_board: 'Kanbanbord',
    'setting_cache-ttl-minutes_label': 'Cache-TTL (minuten)',
    'setting_max-pages-per-sync_label':
      "Maximaal aantal pagina's per synchronisatie",
    category_backlog: 'Backlog',
    category_todo: 'Te doen',
    category_in_progress: 'Bezig',
    category_in_review: 'In beoordeling',
    category_done: 'Klaar',
    status_idle: 'Inactief',
    status_syncing: 'Pagina {{page}} synchroniseren',
    status_ok: "Gesynchroniseerd ({{count}} issues, {{pages}} pagina's)",
    status_partial: 'Gedeeltelijk gesynchroniseerd ({{count}} issues)',
    status_stale: 'Gecachete gegevens worden getoond (verouderd)',
    status_error: 'Synchronisatie mislukt',
    error_AUTH_REQUIRED: 'Koppel het trackeraccount opnieuw.',
    error_HOST_NOT_GRANTED: 'Toegang tot deze host is niet verleend.',
    error_RATE_LIMITED:
      'Verzoeklimiet van tracker bereikt. Probeer het over {{seconds}} s opnieuw.',
    error_PAGINATION_LOOP:
      'Tracker herhaalde een pagineringscursor. Laden gestopt.',
    error_JIRA_URL_INVALID:
      'De Jira-URL moet een HTTPS-adres op atlassian.net zijn.',
    error_permission_denied:
      'De extensie heeft geen toestemming voor toegang tot taken.',
    ui_empty: 'Nog geen gecachete externe issues.',
  },
  extGitWorktrees: {
    card_name: 'Git-worktrees',
    card_summary: 'Maak en wissel Git-worktrees vanuit een sessie.',
    card_description:
      'Vraag om werk op een nieuwe branch. De agent maakt een aparte Git-worktree aan, gaat daar verder en kan terugkeren naar de oorspronkelijke checkout. Je huidige checkout blijft onaangeroerd.',
    help_overview:
      'Als je de extensie uitschakelt, verdwijnen de tools. Bestaande worktrees en branches blijven behouden.',
    panel_settings: 'Instellingen Git-worktrees',
    adapter_worktree: 'Gedeelde uitvoeradapter voor Git-worktrees',
    tool_enter_title: 'Git-worktree binnengaan',
    tool_exit_title: 'Git-worktree verlaten',
    card_worktree_result: 'Status Git-worktree',
    badge_worktree_created: 'Worktree aangemaakt',
    badge_worktree_entered: 'Worktree binnengegaan',
    label_path: 'Pad',
    label_branch: 'Branch',
    label_base_commit: 'Basiscommit',
    perm_sessions_read_reason:
      'De hoofdmap van de sessierepository en de worktreestatus lezen.',
    perm_sessions_write_reason:
      'Deze sessie verplaatsen naar de worktree en weer terug.',
    perm_process_launch_reason:
      'Voert Git uit op je machine om worktrees aan te maken en weer te geven.',
    perm_files_write_reason:
      'Schrijft de nieuwe checkout onder .agents/worktrees in de repository.',
    setting_directory_label: 'Worktree-map binnen de repository',
    'setting_name-prefix_label': 'Voorvoegsel voor gegenereerde namen',
    'setting_retain-on-archive_label':
      'Worktrees behouden wanneer een sessie wordt gearchiveerd',
    'setting_timeout-ms_label': 'Time-out Git-opdracht (ms)',
    'setting_max-output-bytes_label': 'Maximale Git-uitvoer (bytes)',
    error_already_exists:
      'Er bestaat al een branch of map met deze naam. Kies een andere naam of ga de bestaande worktree binnen.',
    error_not_found:
      'Er bestaat geen worktree met deze naam in deze repository.',
    error_not_entered: 'Deze sessie bevindt zich niet in een worktree.',
    error_invalid_argument: 'De worktreenaam of startrevisie is ongeldig.',
    error_command_failed:
      'Git meldde een fout. De tot nu toe aangemaakte branch en map blijven behouden.',
    error_timeout:
      'Git is niet op tijd voltooid. Controleer de repository voordat je het opnieuw probeert.',
    error_executor_unavailable:
      'Deze sessie heeft geen verbonden machine. Koppel een machine in Instellingen om worktrees te gebruiken.',
  },
  extGithubAgent: {
    card_name: 'GitHub voor Agents',
    card_summary:
      "Koppel toegestane repository's, kies een issue of pull request en geef de context door aan een agent.",
    card_description:
      "Toont issues en pull requests uit de repository's die je toestaat. Kies er een in het invoerveld of voeg een geselecteerd diff-fragment toe aan een agentsessie. Een repository intrekken wist deze direct uit zoekresultaten en cache.",
    help_overview:
      'Sta minstens één repository toe in Instellingen. Gecachete issues en pull requests synchroniseren elke 15 minuten en blijven beperkt tot de toegestane lijst.',
    listing_first_run: 'GitHub-items openen',
    panel_items: 'GitHub',
    panel_settings: 'GitHub voor Agents',
    action_attach_selection: 'Diff-fragment bijvoegen',
    command_pick_item: 'GitHub-issue of pull request kiezen',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'GitHub-issues en pull requests weergeven',
    tool_get_item_title: 'GitHub-issue of pull request openen',
    tool_send_diff_title: 'Diff-fragment naar agent sturen',
    perm_sessions_read_reason:
      'De actieve agentsessie lezen om issues en pull requests te koppelen.',
    perm_sessions_start_reason:
      'Een agentuitvoering starten met het geselecteerde issue, pull request of diff-fragment.',
    perm_connections_use_reason:
      'Issues en pull requests lezen via je gekoppelde GitHub-account.',
    perm_network_connect_reason:
      'De GitHub REST API aanroepen op api.github.com.',
    'setting_allowed-repos_label': "Toegestane repository's",
    'setting_allowed-repos_help':
      'Expliciete lijst van owner/repo-items. Een lege lijst synchroniseert niets.',
    'setting_sync-issues_label': 'Issues synchroniseren',
    'setting_sync-pull-requests_label': 'Pull requests synchroniseren',
    'setting_max-diff-lines_label': 'Maximaal aantal regels per diff-fragment',
    'setting_max-diff-lines_help':
      'Maximaal aantal regels in één bijgevoegd diff-fragment (20 tot 500).',
    ui_empty_allowlist:
      "Er zijn nog geen repository's toegestaan. Voeg een repository toe in Instellingen.",
    ui_empty_items:
      "Geen gecachete issues of pull requests voor de toegestane repository's.",
    ui_revoke_repo: 'Repository intrekken',
    ui_send_to_agent: 'Naar agent sturen',
    ui_refresh: 'Vernieuwen',
    ui_diff_attached:
      '{{file}}:{{start}}-{{end}} uit {{repo}}#{{number}} bijgevoegd',
    error_github_not_linked: 'Koppel eerst je GitHub-account in Instellingen.',
    error_repository_not_allowed:
      'Deze repository staat niet op de toegestane lijst.',
    error_rate_limited:
      'GitHub-verzoeklimiet bereikt. Synchronisatie wordt automatisch hervat.',
    error_permission_denied:
      'De extensie heeft geen toestemming voor deze actie.',
    diag_no_repos_allowed:
      "Er zijn geen repository's toegestaan. Voeg minstens één owner/repo-item toe.",
    diag_connection_missing:
      'GitHub-verbinding of netwerktoegang is niet verleend.',
  },
  extGitlabMergeRequests: {
    card_name: 'GitLab-paneel',
    card_summary:
      'Wijzigingen en controles van merge requests naast de sessie.',
    card_description:
      'Houd een GitLab merge request naast je gesprek. Bekijk de status, pipeline-jobs en de diff van de huidige head. Start een sessie in een aparte worktree om een taak te isoleren.',
    help_readonly:
      'Versie 1 is alleen-lezen. Reageer, keur goed en merge in GitLab.',
    listing_first_run: 'Paneel GitLab merge request openen',
    panel_gitlab_mr: 'GitLab merge request',
    panel_settings: 'Instellingen GitLab-paneel',
    action_open_mr: 'Merge request openen',
    action_start_worktree: 'Sessie starten in worktree',
    action_connect_gitlab: 'GitLab koppelen',
    perm_sessions_read_reason:
      'Zoekt merge request-links in de toolresultaten van deze sessie.',
    perm_network_connect_reason:
      'Leest merge requests, diffs en pipeline-jobs van de opgegeven GitLab-hosts.',
    perm_secrets_use_reason:
      'Gebruikt een ondoorzichtige inlogverwijzing voor aanmelding bij GitLab. Het token wordt versleuteld opgeslagen en nooit blootgesteld.',
    setting_hosts_label: 'GitLab-hosts',
    setting_hosts_help:
      'Voeg een zelfgehoste host op naam toe, bijvoorbeeld gitlab.example.com.',
    'setting_timeout-ms_label': 'Verzoektime-out (ms)',
    'setting_max-output-bytes_label': 'Maximale antwoordgrootte (bytes)',
    'setting_status-batch-size_label': 'Batchgrootte voor statusopvraging',
    'setting_max-concurrent-requests_label':
      'Maximaal aantal gelijktijdige verzoeken',
    label_ci_checks: 'CI-controles',
    label_changed_files: 'Gewijzigde bestanden',
    state_no_mr_linked:
      'Nog geen GitLab merge request gekoppeld aan deze sessie.',
    error_unauthenticated:
      'GitLab heeft de aanmelding voor {{host}} geweigerd. Koppel GitLab opnieuw.',
    error_unavailable: 'GitLab op {{host}} antwoordde niet.',
    error_worktree_unavailable:
      'De worktree-provider is niet beschikbaar. Schakel Git-worktrees in of probeer het opnieuw.',
    error_not_found:
      'Deze merge request bestaat niet of je account kan deze niet zien.',
    error_stale:
      'De merge request is gewijzigd. Vernieuw om de nieuwe head te laden.',
    error_too_large:
      'Deze diff is te groot om hier te tonen. Open deze in GitLab.',
    error_host_not_configured:
      '{{host}} staat niet in de lijst met GitLab-hosts. Voeg deze toe in de extensie-instellingen.',
    error_host_conflict: '{{host}} wordt al bediend door de GitHub-integratie.',
  },
  extImBots: {
    card_name: 'Feishu/Lark- en QQ-bots',
    card_summary:
      'Koppel chatbots aan Rox-agents. Elke chat krijgt een eigen sessie.',
    card_description:
      'Maak zoveel Feishu-, Lark- en QQ-bots aan als je wilt. Elke bot heeft een eigen ondoorzichtige geheimverwijzing, een eigen toegangsregel en een eigen agent. Elke chat van elke bot heeft een aparte geschiedenis en herhaalde bezorging levert nooit een tweede antwoord op.',
    tool_im_reply_title: 'Botreactie verzenden',
    adapter_platform_title: 'IM-bot-platformadapter',
    perm_external_connect_reason:
      'Voor elke bot een verbinding met het berichtenplatform onderhouden.',
    perm_secret_store_reason:
      'Elk botgeheim toepassen via een ondoorzichtige verwijzing zonder de waarde te lezen.',
    perm_sessions_read_reason:
      'Sessies inspecteren die aan elke botchat zijn gekoppeld.',
    perm_sessions_start_reason:
      'De gekozen agent inkomende berichten voor elke bot laten afhandelen.',
    setting_dedup_hours_label: 'Bewaartijd gebeurtenis-deduplicatie (uren)',
    setting_live_channels_label: 'Live Feishu/Lark- en QQ-kanalen inschakelen',
    page_title: 'Bots',
    action_add: 'Bot toevoegen',
    action_check: 'Configuratie controleren',
    action_remove: 'Bot verwijderen',
    field_platform: 'Platform',
    field_app_id: 'Applicatie-ID',
    field_secret: 'Applicatiegeheim',
    field_access: 'Wie met de bot mag praten',
    field_access_owner: 'Alleen ik',
    field_access_everyone: 'Iedereen die de bot kan bereiken',
    field_agent: 'Agent',
    state_running: 'Verbonden',
    state_stopped: 'Gestopt',
    state_failed: 'Verbinding mislukt',
    state_simulator: 'Lokale simulator',
    error_conflict: 'Er bestaat al een bot met deze applicatie-ID.',
    error_configuration: 'De botinstellingen zijn onvolledig.',
    error_unavailable: 'Dit platform is niet beschikbaar.',
    error_live_disabled:
      'Live kanalen staan uit. Alleen lokale simulators draaien.',
    error_uncertain:
      'Het antwoord is mogelijk niet bezorgd. Controleer de chat voordat je opnieuw verzendt.',
    error_permission: 'Verzenden staat uit voor deze bot.',
    help_sessions:
      'Elke chat van elke bot heeft een eigen sessie. Stuur /new in de chat om opnieuw te beginnen.',
  },
  extInteractiveAnswers: {
    card_name: 'Interactieve antwoorden',
    card_summary:
      'Grafieken en vragen met keuzemogelijkheden in agentreacties.',
    card_description:
      'Agents antwoorden met een grafiek of een vraag met opties, opgebouwd uit een gecontroleerde weergave. Je keuze wordt eenmalig teruggestuurd naar de agent. Elke kaart heeft een tekstversie, ook wanneer deze extensie uitstaat.',
    help_text_version:
      'Open de tekstversie onder een kaart om dezelfde inhoud zonder kaart te lezen.',
    tool_present_title: 'Een interactief antwoord tonen',
    perm_sessions_read_reason: 'De agentsessie lezen die de kaart bevat.',
    perm_sessions_write_reason:
      'Je gekozen antwoord terugsturen naar de agent.',
    'setting_allow-charts_label': 'Grafieken toestaan',
    'setting_allow-charts_help':
      'Wanneer uitgeschakeld antwoorden agents met tekst en tabellen in plaats van grafieken.',
    'setting_allow-choices_label': 'Vragen met opties toestaan',
    'setting_allow-choices_help':
      'Wanneer uitgeschakeld stellen agents vragen in tekst en antwoord je in je reactie.',
    error_invalid_input: 'Deze kaart is afgewezen: de inhoud is ongeldig.',
    error_policy_denied: 'Dit kaarttype staat uit in de extensie-instellingen.',
    error_too_late: 'De agent wacht niet meer op dit antwoord.',
    error_permission_revoked:
      'Antwoorden kunnen niet worden verzonden: de extensie heeft geen toestemming meer om naar sessies te schrijven.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'Zoek Linear-issues op sleutel en open ze als kaarten.',
    card_description:
      'Gebruikt je Linear-account via de officiële MCP-server van Linear. Vraag een issue op met de sleutel en ontvang een kaart met titel, status en toegewezen persoon. Alleen-lezen in deze versie.',
    help_overview:
      'Als je de extensie uitschakelt, blijft je Linear-verbinding behouden. Ontkoppel deze via Instellingen → Integraties.',
    listing_first_run: 'Een Linear-issue openen',
    tool_find_issue_title: 'Linear-issue op sleutel zoeken',
    page_settings_title: 'Linear',
    action_open_issue: 'Linear-issue openen',
    action_open_in_linear: 'Openen in Linear',
    perm_connections_use_reason:
      'Linear aanroepen via de officiële MCP-verbinding die je hebt geautoriseerd.',
    perm_sessions_read_reason:
      'Gecachete issuestatus wissen wanneer een sessie sluit of vernieuwt.',
    perm_network_connect_reason:
      'Het gehoste MCP-eindpunt van Linear bereiken op mcp.linear.app.',
    setting_issue_card_fields_label: 'Velden op de issuekaart',
    setting_issue_card_fields_help:
      "Door komma's gescheiden lijst van te tonen velden: state, assignee, priority, labels.",
    field_state: 'Status',
    field_assignee: 'Toegewezen aan',
    field_priority: 'Prioriteit',
    status_connected: 'Verbonden',
    error_not_connected:
      'Linear is niet gekoppeld. Koppel het via Instellingen → Integraties.',
    error_consent_revoked:
      'Toegang tot Linear is ingetrokken voor deze extensie.',
    error_issue_not_found:
      'Er is geen issue met deze sleutel zichtbaar voor je account.',
    error_invalid_key: 'Voer een sleutel in zoals ENG-123.',
    error_admin_approval_required:
      'Je Linear-werkruimte vereist goedkeuring van een beheerder voor deze app.',
    error_upstream_unavailable:
      'De MCP-server van Linear is momenteel niet beschikbaar.',
  },
  extMachineFiles: {
    card_name: 'Machinebestanden',
    card_summary:
      'Blader door bestanden, upload ze en wijzig namen in een map die je op een machine vrijgeeft.',
    card_description:
      'Werk met bestanden op een Rox-computer of gekoppelde machine binnen één map die je vrijgeeft. Upload bestanden in hervatbare delen, hernoem ze, open ze en geef een bestand door aan de agent van een sessie.',
    help_grant:
      'Kies één map. De extensie kan niets buiten deze map lezen of wijzigen.',
    listing_first_run: 'Machinebestanden openen',
    panel_machine_files: 'Machinebestanden',
    panel_session_files: 'Sessiebestanden',
    panel_settings: 'Instellingen Machinebestanden',
    action_open: 'Bestand openen',
    action_rename: 'Hernoemen',
    action_send_to_agent: 'Naar agent sturen',
    action_upload: 'Uploaden',
    command_open: 'Machinebestanden openen',
    adapter_files: 'Uitvoeradapter voor Machinebestanden',
    perm_sessions_read_reason:
      'Controleren welke sessie een bestandsbijlage ontvangt.',
    perm_sessions_write_reason:
      'Een geselecteerd bestand bijvoegen aan een prompt van een sessie die je kunt bewerken.',
    perm_files_read_reason:
      'De vrijgegeven map weergeven en de bestanden openen die je selecteert.',
    perm_files_write_reason:
      'Bestanden uploaden, items hernoemen en mappen aanmaken in de vrijgegeven map.',
    'setting_show-hidden_label': 'Verborgen bestanden tonen',
    'setting_chunk-size-bytes_label': 'Grootte van uploadblokken',
    'setting_start-in-session-workspace_label':
      'Het sessietabblad openen in de sessiewerkruimte',
    state_empty_directory: 'Deze map is leeg.',
    toast_renamed: 'Bestand hernoemd.',
    toast_attached_to_agent: 'Bestand bijgevoegd aan de agentsessie.',
    error_path_escape: 'Dit pad ligt buiten de vrijgegeven map.',
    error_grant_revoked: 'De toegang tot deze map is ingetrokken.',
    error_name_exists: 'Er bestaat al een item met deze naam.',
    error_invalid_name: 'Deze naam is niet toegestaan.',
    error_machine_offline: 'De machine is offline.',
    error_permission_denied: 'Toestemming vereist om deze actie uit te voeren.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: "Koppel Notion-pagina's en lees hun blokken in de chat.",
    card_description:
      "Gebruikt je Notion-account via de officiële MCP-server van Notion. Koppel een pagina en stel vragen over de blokken. Rox leest alleen pagina's die je hebt gekoppeld en slaat geen pagina-inhoud op.",
    help_overview:
      "Gebruik Importeren in Instellingen → Integraties om Notion-pagina's naar Rox-documenten te kopiëren.",
    listing_first_run: 'Een Notion-pagina koppelen',
    action_attach_page: 'Notion-pagina koppelen',
    action_open_in_notion: 'Openen in Notion',
    action_remove: 'Verwijderen',
    tool_read_block_title: 'Notion-blok lezen',
    page_settings_title: 'Notion',
    settings_attached_pages: "Gekoppelde pagina's",
    ui_no_attached_pages: "Nog geen Notion-pagina's gekoppeld.",
    perm_connections_use_reason:
      'Notion aanroepen via de officiële MCP-verbinding die je hebt geautoriseerd.',
    perm_sessions_read_reason:
      'Gecachete sessieverwijzingen wissen wanneer een sessie sluit.',
    perm_network_connect_reason:
      'Het gehoste MCP-eindpunt van Notion bereiken op mcp.notion.com.',
    setting_max_block_bytes_label: 'Maximale blokgrootte (bytes)',
    setting_max_block_bytes_help:
      'Bovengrens voor tekst die bij één bloklezing wordt teruggegeven (1024 tot 65536).',
    error_not_connected:
      'Notion is niet gekoppeld. Koppel het via Instellingen → Integraties.',
    error_consent_revoked:
      'Toegang tot Notion is ingetrokken voor deze extensie.',
    error_page_not_found:
      'Deze pagina is niet gevonden of is niet gedeeld met je verbinding.',
    error_page_not_attached: 'Koppel de pagina voordat je deze leest.',
    error_block_too_large: 'Dit blok is groter dan de limiet.',
    error_upstream_unavailable:
      'De MCP-server van Notion is momenteel niet beschikbaar.',
  },
  extOfficeReadonly: {
    card_name: 'Office-documenten (alleen-lezen)',
    card_summary:
      'Bekijk DOCX-, XLSX- en PPTX-bestanden zonder het bronbestand te wijzigen.',
    card_description:
      'Voegt een alleen-lezen viewer toe voor Word- (DOCX), Excel- (XLSX) en PowerPoint-documenten (PPTX) met bewerken uitgeschakeld en zonder synchronisatiesessie. Bronbestanden blijven strikt ongewijzigd. Niet-ondersteunde platformen openen een PDF- of downloadterugval.',
    help_overview:
      'De alleen-lezenmodus schrijft nooit terug naar het bronbestand en start geen gezamenlijke bewerkingssessie.',
    listing_first_run: 'Een lokaal Office-bestand alleen-lezen bekijken',
    action_open: 'Alleen-lezen openen',
    panel_viewer: 'Alleen-lezen Office-viewer',
    command_open_file: 'Een Office-bestand van deze computer bekijken',
    panel_settings: 'Office-documenten',
    tool_inspect_title: 'Office-bestand alleen-lezen inspecteren',
    perm_documents_read_reason:
      'De bytes lezen van het Office-document dat je voor voorvertoning opent.',
    perm_files_read_reason:
      'Een door jou gekozen lokaal Office-bestand lezen zonder het te importeren of wijzigen.',
    setting_default_open_label: 'Standaard openmodus voor Office-bestanden',
    setting_fallback_label: 'Terugvalmodus op niet-ondersteunde platformen',
    open_ask: 'Elke keer vragen',
    open_readonly: 'Alleen-lezen voorvertoning',
    open_editor: 'Volledige Rox-editor',
    fallback_pdf: 'PDF-terugval tonen',
    fallback_download: 'Bestandsdownload aanbieden',
    badge_readonly: 'Alleen-lezen',
    ui_fallback_banner: 'Terugvalmodus actief ({{mode}}): {{reason}}',
    ui_source_hash: 'Bron SHA-256: {{hash}}',
    ui_no_document:
      'Selecteer een DOCX-, XLSX- of PPTX-bestand voor een alleen-lezen voorvertoning.',
    error_unsupported_platform:
      'Dit platform kan de ingebouwde Office-viewer niet uitvoeren. Terugvalmodus is actief.',
    error_unsupported_format:
      'Alleen DOCX-, XLSX- en PPTX-bestanden worden ondersteund.',
    error_render_failed:
      'De viewer kon dit document niet weergeven. Terugvalmodus is actief.',
    error_permission: 'Leestoegang tot dit bestand is niet verleend.',
    diag_no_read_permission:
      'Zowel documents.read als files.read is niet verleend.',
  },
  extProjectMemory: {
    card_name: 'Projectgeheugen',
    card_summary:
      'Bewaar langetermijnkennis van een project met bronvermelding, gedeeld door elke agent in het project.',
    card_description:
      'Agents slaan feiten, beslissingen en procedures op in het geheugen van het huidige project. Elk item bewaart de bron en auteur. Elke agent binnen hetzelfde project kan het ophalen; andere projecten zien het nooit. Verwijderde items worden bij alle toekomstige zoekopdrachten uitgesloten.',
    help_overview:
      "Vraag een agent om een feit te onthouden of gebruik 'Onthouden in project' op een bericht. Het geheugen is strikt per project gescheiden.",
    listing_first_run: 'Projectgeheugen openen',
    panel_memory: 'Projectgeheugen',
    panel_settings: 'Projectgeheugen',
    action_remember: 'Onthouden in project',
    tool_search_title: 'Projectgeheugen doorzoeken',
    tool_add_title: 'Opslaan in projectgeheugen',
    tool_get_title: 'Item uit projectgeheugen lezen',
    tool_forget_title: 'Item uit projectgeheugen verwijderen',
    perm_sessions_read_reason:
      'Het project van de huidige sessie bepalen en de catalogus van het projectgeheugen koppelen.',
    perm_documents_read_reason:
      'Projectmetadata lezen om geheugen binnen een project weer te geven.',
    perm_messages_read_reason:
      'De geselecteerde berichtverwijzing vastleggen als herkomst van het item.',
    'setting_inject-catalog_label':
      'Geheugensamenvatting toevoegen aan agentinstructies',
    'setting_catalog-max-chars_label':
      'Maximale lengte catalogussamenvatting (tekens)',
    'setting_catalog-max-chars_help':
      'Maximaal aantal tekens dat in agentinstructies wordt ingevoegd (500 tot 3900).',
    'setting_agents-may-write_label': 'Agents mogen items opslaan',
    'setting_max-results_label': 'Standaardlimiet voor zoekresultaten',
    'setting_max-results_help':
      'Maximaal aantal items dat standaard per zoekopdracht wordt teruggegeven (5 tot 100).',
    kind_fact: 'Feit',
    kind_preference: 'Voorkeur',
    kind_decision: 'Beslissing',
    kind_procedure: 'Procedure',
    kind_episode: 'Gebeurtenis',
    kind_reference: 'Referentie',
    ui_empty: 'Nog geen items in het projectgeheugen.',
    ui_open_project_first: 'Open een project om het geheugen te bekijken.',
    ui_delete_record: 'Item verwijderen',
    ui_source_label: 'Bron: {{source}}',
    error_project_context_required:
      'Open een project om projectgeheugen te gebruiken.',
    error_name_exists: 'Er bestaat al een item met deze naam in het project.',
    error_not_found_in_scope: 'Geheugenitem niet gevonden in dit project.',
    error_secret_detected:
      'De tekst lijkt op een geheim. Er is niets opgeslagen.',
    error_unsafe_content:
      'De tekst lijkt op een prompt-injectie. Er is niets opgeslagen.',
    error_version_conflict:
      'Het item is tegelijkertijd gewijzigd. Lees het opnieuw en probeer het nog eens.',
    error_permission_denied:
      'De extensie heeft geen toestemming voor deze actie.',
  },
  extProviderLimits: {
    card_name: 'Providerlimieten',
    card_summary: 'Resterend quotum, bron en resettijd per provider.',
    card_description:
      'Toont het quotum van elke gekoppelde provider naast elkaar in een compacte balk met resterend percentage, meetbron en resettijd. Wanneer een provider geen meting heeft, wordt een onbekende waarde met het tijdstip van de laatste update getoond in plaats van nul te verzinnen.',
    help_overview:
      'Een provider toont Onbekend totdat een meting is ontvangen. API-gegevens worden uitsluitend gerefereerd via een ondoorzichtige host-geheimverwijzing.',
    listing_first_run: 'Balk Providerlimieten openen',
    panel_limits: 'Providerlimieten',
    panel_settings: 'Providerlimieten',
    command_refresh: 'Providerlimieten vernieuwen',
    perm_connections_use_reason:
      'Gekoppelde providers weergeven en hun quotumoverzichten lezen.',
    perm_network_connect_reason:
      'Het DeepSeek-accountsaldo ophalen van api.deepseek.com.',
    perm_secrets_use_reason:
      'Het saldoverzoek autoriseren met een ondoorzichtige geheimverwijzing die door de host wordt toegepast. De extensie ziet het geheim nooit.',
    setting_compact_window_label: 'Venster in compacte weergave',
    setting_warn_at_label: 'Waarschuwingsdrempel (%)',
    setting_deepseek_ref_label: 'DeepSeek-geheimverwijzing',
    setting_deepseek_ref_help:
      'Ondoorzichtige geheimverwijzings-ID beheerd door Rox; onbewerkte sleutels worden geweigerd.',
    setting_deepseek_budget_label: 'DeepSeek-opwaardeerbudget (USD)',
    window_weekly: 'Wekelijks',
    window_five_hour: 'Vijf uur',
    value_unknown: 'Onbekend',
    value_left: '{{percent}}% over',
    value_resets: 'Reset {{time}}',
    value_last_update: 'Laatste update: {{time}}',
    value_never: 'nooit',
    value_source: 'Bron: {{source}}',
    level_normal: 'Normaal',
    level_warn: 'Waarschuwing',
    level_critical: 'Kritiek',
    level_unknown: 'Onbekend',
    error_key_rejected: 'De provider heeft de inloggegevens geweigerd.',
    error_no_permission:
      'Netwerk- of geheimtoegang voor deze provider is niet verleend.',
    error_unreachable:
      'De provider reageerde niet. De laatst bekende meting wordt getoond.',
    diag_no_permissions:
      'Er zijn geen machtigingen verleend om providers uit te lezen.',
    diag_raw_secret_rejected:
      'De geconfigureerde verwijzing lijkt op een onbewerkte API-sleutel in plaats van een ondoorzichtige geheimverwijzing.',
    ui_refresh_done: 'Providerlimieten vernieuwd',
    ui_no_providers: 'Geen gekoppelde providers geconfigureerd',
  },
  extRalphLoops: {
    card_name: 'Ralph-lussen',
    card_summary: 'Een nieuwe subagent voor elke iteratie.',
    card_description:
      'Vraag om een Ralph-lus met een doel. Rox start voor elke ronde een nieuwe agent met alleen het doel en het vorige begrensde rapport. De lus eindigt bij voltooiing, een blokkade, de rondelimiet of voortijdig stoppen.',
    help_overview:
      'Voltooiing is gebaseerd op het rapport van de worker. Elke ronde start een geïsoleerde agentsessie en telt mee voor het globale rondebudget.',
    listing_task: 'Ralph-iteraties met nieuwe agents uitvoeren',
    listing_example:
      'Voer twee expliciete rondes uit met afzonderlijke subagentsessies, handhaving van het globale budget en voortijdig stoppen.',
    listing_cap_fresh_agent: 'Nieuwe geïsoleerde subagentsessie bij elke ronde',
    listing_cap_budget:
      'Globaal rondeplafond en begrensde overdrachtsrapporten',
    listing_cap_stop:
      'Voortijdig stoppen beëindigt de actieve ronde en voorkomt verdere rondes',
    listing_first_run: 'Actieve Ralph-lus stoppen',
    kw_ralph: 'ralph',
    kw_loop: 'lus',
    kw_iteration: 'iteratie',
    kw_stop: 'stoppen',
    tool_ralph_title: 'Ralph-lus uitvoeren',
    tool_ralph_report_title: 'Ralph-ronderapport indienen',
    command_stop_ralph: 'Ralph-lus stoppen',
    panel_settings: 'Ralph-lussen',
    perm_sessions_read_reason:
      'Informatie van de aanroepende sessie en ronderapporten lezen.',
    perm_sessions_start_reason:
      'Per ronde één nieuwe agentsessie starten tot de ingestelde limiet.',
    perm_sessions_write_reason:
      'Actieve rondesessies stoppen die door deze lus zijn gestart.',
    perm_agents_delegate_reason:
      'Geïsoleerde iteratierondes delegeren vanuit de huidige sessie.',
    'setting_max-rounds_label': 'Rondelimiet',
    'setting_max-rounds_help':
      'Standaard aantal rondes en maximum dat één verzoek mag vragen (1-256).',
    'setting_max-handoff-chars_label':
      'Maximale lengte overdrachtsrapport (tekens)',
    'setting_max-handoff-chars_help':
      'Grootste gestructureerde rapport dat tussen opeenvolgende rondes wordt doorgegeven.',
    'setting_max-result-chars_label': 'Maximale lengte eindresultaat (tekens)',
    'setting_max-result-chars_help':
      'Bovengrens voor het uiteindelijke geserialiseerde Ralph-resultaat.',
    'setting_agent-id_label': 'Ronde-agent',
    'setting_agent-id_help':
      'Laat leeg om de agent van de aanroepende sessie te gebruiken.',
    ui_status_running: 'Actief (ronde {{rounds}})',
    ui_status_complete: 'Voltooid (rondes: {{rounds}})',
    ui_status_blocked: 'Geblokkeerd (rondes: {{rounds}})',
    'ui_status_budget-limited': 'Rondelimiet bereikt: {{rounds}}',
    ui_status_aborted: 'Gestopt bij ronde {{rounds}}',
    'ui_status_round-failed': 'Ronde {{rounds}} mislukt zonder rapport',
    ui_agents_started: 'Nieuwe sessies gestart: {{count}}',
    ui_stop: 'Stoppen',
    ui_stop_requested: 'Stop aangevraagd voor de actieve Ralph-lus.',
    ui_no_active_run: 'Geen actieve Ralph-lus om te stoppen.',
    aria_ralph_card: 'Uitvoeringsstatus Ralph-lus',
    aria_stop_ralph: 'Deze Ralph-lus stoppen',
    aria_settings_page: 'Instellingen Ralph-lussen',
    diag_sessions_read_missing: 'Machtiging sessions.read is ingetrokken.',
    diag_sessions_start_missing: 'Machtiging sessions.start is ingetrokken.',
    diag_sessions_write_missing: 'Machtiging sessions.write is ingetrokken.',
    diag_max_rounds_invalid:
      'De rondelimiet moet een geheel getal tussen 1 en 256 zijn.',
    error_round_failed: 'Ronde {{round}} is geëindigd zonder rapport.',
    error_invalid_result:
      'Een ronde gaf een rapport terug dat niet aan het schema voldoet.',
    error_args_invalid:
      'Doel is leeg of de rondelimiet valt buiten 1..{{max}}.',
    error_aborted: 'De Ralph-lus is gestopt.',
  },
  extReadAloud: {
    card_name: 'Voorlezen',
    card_summary:
      'Luister naar één antwoord van de assistent en stop het afspelen op elk moment.',
    card_description:
      'Voegt bediening voor Voorlezen en Stoppen met lezen toe aan voltooide assistentantwoorden. Alleen zichtbare tekst van het ene geselecteerde antwoord wordt naar de spraaksynthesizer gestuurd — omliggende berichten, codeblokken, tabellen, toolaanroepen, redeneringen en verborgen velden worden nooit verstuurd.',
    help_overview:
      'Apparaatstemmen houden spraaksynthese lokaal op je machine. Rox-cloudstemmen vereisen expliciete toestemming.',
    listing_first_run: 'Huidig voorlezen stoppen',
    action_read: 'Voorlezen',
    action_stop: 'Stoppen met lezen',
    panel_settings: 'Voorlezen',
    tool_plan_title: 'Spraaksegmenten plannen voor één bericht',
    perm_messages_read_reason:
      'Zichtbare tekst lezen van het ene geselecteerde assistentantwoord.',
    perm_connections_use_reason:
      'Spraak genereren met Rox-cloudstemmen wanneer ingeschakeld.',
    setting_synthesizer_label: 'Stembron',
    setting_voice_label: 'Stem',
    setting_segment_seconds_label: 'Streeflengte per segment (seconden)',
    synth_device: 'Dit apparaat',
    synth_cloud: 'Rox-cloud',
    error_permission:
      'Voorlezen staat uit. Sta toegang tot het geselecteerde antwoord toe.',
    error_unavailable: 'Er is geen spraakstem beschikbaar op dit apparaat.',
    error_synthesis:
      'Spraaksynthese mislukt. Klik opnieuw om het nog eens te proberen.',
    diag_missing_message_read:
      'Machtiging messages.read is niet verleend; Voorlezen kan geen antwoorden lezen.',
    ui_stopped: 'Voorlezen gestopt',
    ui_started: 'Antwoord wordt voorgelezen',
  },
  extRussianGlossary: {
    card_name: 'Russische toelichtingen',
    card_summary:
      'Lokale Russische woordenlijst voor opdrachten en hints van externe extensies met vergelijking tussen origineel en Russisch.',
    card_description:
      'Toont een lokale Russische uitleg naast de oorspronkelijke Engelse tekst voor beschrijvingen, opdrachten en hints van externe extensies. Opdrachten, vlaggen, paden en productnamen blijven ongewijzigd. Het ingebouwde Russisch van Rox hangt niet af van deze extensie en er worden nooit logs, velden, berichten of code naar een vertaler gestuurd.',
    help_overview:
      'Deze extensie vraagt nul netwerkmachtigingen aan. Alle opzoekacties in de woordenlijst blijven lokaal in je profiel.',
    listing_first_run: 'Russische woordenlijst openen',
    panel_glossary: 'Russische toelichtingen',
    panel_settings: 'Russische toelichtingen',
    command_lookup: 'Russische toelichting opzoeken',
    tool_glossary_lookup_title: 'Item in Russische woordenlijst opzoeken',
    setting_enabled_label:
      'Russische toelichtingen tonen op kaarten van externe extensies',
    'setting_show-original-first_label':
      'Oorspronkelijke tekst vóór Russische formulering tonen',
    setting_preserve_label: 'Extra namen die ongewijzigd blijven',
    setting_preserve_help:
      'Eén identifier of merknaam per regel (max. 2.000 tekens).',
    ui_original_label: 'Origineel',
    ui_russian_label: 'Russische toelichting',
    ui_no_translation: 'Nog geen lokale Russische toelichting',
    ui_privacy_note:
      'Alleen lokale woordenlijst: geen netwerktoegang; logs, velden, berichten en code zijn uitgesloten.',
    error_not_eligible:
      'Uitgesloten bron: logs, formuliervelden, chatberichten en code worden nooit vertaald.',
    error_fragment_lost:
      'De Russische formulering liet een beschermde opdracht of naam weg en is geweigerd.',
    error_entry_too_long: 'Woordenlijsttekst is beperkt tot 2.400 tekens.',
    diag_disabled_by_setting:
      'Russische toelichtingen zijn gepauzeerd in de extensie-instellingen.',
  },
  extSessionCollab: {
    card_name: 'Gedeelde sessies',
    card_summary:
      'Alleen-lezen, beperkt schrijven en fork-deling voor agentsessies.',
    card_description:
      'Deel een agentsessie met een teamgenoot met alleen-lezen of beperkte schrijftoegang en bepaal afzonderlijk of die een eigen kopie mag maken. Toegang intrekken sluit de stream direct en blokkeert opnieuw openen onmiddellijk.',
    help_overview:
      'Open "Samenwerken" op een sessie waarvan je eigenaar bent om toegangsniveaus, fork-rechten en de auditgeschiedenis te beheren. Als je de extensie uitschakelt, verdwijnen de samenwerkingsopties terwijl basisdeling en bestaande kopieën behouden blijven.',
    listing_first_run: 'Mijn kopie maken van een gedeelde sessie',
    action_collaborate: 'Samenwerken',
    panel_collab: 'Sessiesamenwerking',
    panel_settings: 'Gedeelde sessies',
    command_fork_session: 'Mijn kopie maken (sessie forken)',
    keyword_fork: 'fork',
    keyword_share: 'delen',
    tool_collab_status_title: 'Samenwerkingsstatus controleren',
    perm_sessions_read_reason:
      'De sessie lezen en weergeven wie er toegang toe heeft.',
    perm_sessions_write_reason:
      'Deelniveaus bijwerken, toegang intrekken of prompts met beperkte schrijftoegang versturen.',
    perm_sessions_start_reason:
      'Je eigen kopie van een gedeelde sessie maken wanneer forken is toegestaan.',
    'setting_default-tier_label': 'Standaard toegangsniveau',
    'setting_default-tier_help':
      'Initieel toegangsniveau bij het delen van een sessie.',
    'setting_allow-fork-by-default_label':
      'Standaard toestaan om een kopie te maken',
    'setting_allow-fork-by-default_help':
      'Of nieuwe delingen teamgenoten toestaan om afgeronde geschiedenis te forken.',
    'setting_share-ttl-hours_label': 'Standaard vervaltijd voor delen (uren)',
    'setting_share-ttl-hours_help':
      'Uren tot een deling automatisch verloopt (0 betekent geen vervaltijd, max. 720).',
    'setting_max-active-shares_label':
      'Maximaal aantal actieve delingen per sessie',
    'setting_max-active-shares_help':
      'Bovengrens voor actieve samenwerkers per sessie, van 1 tot 100.',
    tier_view: 'Alleen lezen',
    tier_write: 'Beperkt schrijven',
    switch_fork: 'Kopie maken toestaan',
    action_grant: 'Toegang delen',
    action_fork: 'Mijn kopie maken',
    action_revoke: 'Toegang intrekken',
    ui_user_placeholder: 'Gebruikers-ID van samenwerker…',
    ui_user_aria: 'Gebruikers-ID van samenwerker',
    ui_shares_heading: 'Actieve samenwerkers',
    ui_no_shares: 'Geen actieve delingen voor deze sessie.',
    ui_audit_heading: 'Toegangslogboek',
    ui_no_audit: 'Nog geen auditgebeurtenissen vastgelegd.',
    ui_open_session_first: 'Open een agentsessie om samenwerking te beheren.',
    ui_fork_allowed_badge: 'Fork toegestaan',
    ui_fork_blocked_badge: 'Fork uitgeschakeld',
    ui_diag_ok: 'Gedeelde sessies werkt naar behoren.',
    error_write_refused: 'Deze deling is alleen-lezen.',
    error_fork_refused: 'De eigenaar heeft kopieën niet toegestaan.',
    error_revoked: 'De toegang tot deze sessie is ingetrokken.',
    error_expired: 'Deze deling is verlopen.',
    error_permission_denied:
      'Vereiste sessiemachtigingen voor samenwerking ontbreken.',
    error_invalid_settings:
      'Samenwerkingsinstellingen vallen buiten de toegestane grenzen.',
  },
  extSessionEnvironment: {
    card_name: 'Sessieomgeving',
    card_summary:
      'Voer toolaanroepen van een sessie uit op een toegestane SSH-host in een gekozen map.',
    card_description:
      'Voegt een selectie voor SSH-host en werkmap toe aan agentsessies. Hostaliassen moeten expliciet op de allowlist staan en hun SSH-sleutels moeten zijn vastgezet. Bij verbreking mislukken toolaanroepen netjes en valt niets ooit terug op lokale uitvoering.',
    help_overview:
      'Voeg SSH-hostaliassen en SHA256-vingerafdrukken toe in Instellingen. Als de SSH-verbinding wegvalt, blijft de sessie aan die host gekoppeld en weigert uitvoering totdat opnieuw verbinding is gemaakt of je de keuze wist.',
    listing_first_run: 'Paneel Sessieomgeving inspecteren',
    adapter_ssh_env: 'Uitvoerder voor SSH-sessieomgeving',
    action_choose_env: 'SSH-omgeving kiezen',
    panel_environment: 'Sessieomgeving',
    panel_settings: 'SSH-hosts',
    perm_sessions_read_reason:
      'De actieve agentsessie en de geselecteerde omgeving lezen.',
    perm_sessions_write_reason:
      'De gekozen SSH-host en map vastleggen op de sessie.',
    perm_process_launch_reason:
      'De lokale OpenSSH-client aanroepen op de gekoppelde desktopmachine.',
    perm_network_connect_reason:
      'Alleen een SSH-verbinding openen naar hosts op de allowlist.',
    perm_files_read_reason:
      'Hostaliassen op verzoek lezen uit je SSH-configuratie.',
    setting_hosts_label: 'Toegestane SSH-hostaliassen',
    setting_hosts_help:
      "Door komma's gescheiden SSH-aliassen die gekozen mogen worden. Leeg betekent geen.",
    setting_host_keys_label: 'Vastgezette SSH-hostsleutels',
    setting_host_keys_help:
      "Door puntkomma's gescheiden items in de vorm host=SHA256:...",
    setting_connect_timeout_label: 'Verbindingstime-out (ms)',
    label_local_machine: 'Lokale machine',
    ui_host: 'Host: {{host}}',
    ui_cwd: 'Map: {{cwd}}',
    ui_status_connected: 'Verbonden',
    ui_status_disconnected: 'Verbinding verbroken (geen lokale terugval)',
    ui_status_revoked: 'Toegang ingetrokken',
    error_unreachable:
      'Kan {{host}} niet bereiken. Er is niets lokaal uitgevoerd.',
    error_host_key:
      'De SSH-sleutel van {{host}} is onbekend of gewijzigd. Controleer eerst de vingerafdruk.',
    error_not_directory: '{{host}} heeft geen dergelijke map.',
    error_unknown_host: 'Host {{host}} staat niet op de allowlist.',
    diag_no_hosts: 'Er staan nog geen SSH-hosts op de allowlist.',
    diag_missing_ssh_perms:
      'Machtigingen voor SSH-uitvoering (process.launch / network.connect) zijn niet verleend.',
    ui_selected_toast: 'Sessieomgeving bijgewerkt',
  },
  extSessionHandoff: {
    card_name: 'Sessieoverdracht',
    card_summary:
      'Draag een geselecteerd deel van een sessie over aan een andere agent of machine, met een link naar het origineel.',
    card_description:
      'Ga verder in een nieuwe sessie op een andere provider of machine. Kies het beurtbereik, bekijk wat wordt meegenomen en uitgesloten en bevestig daarna. Opnieuw afspelen maakt geen duplicaten en inloggegevens of ongeautoriseerde bestanden worden altijd uitgesloten.',
    help_overview:
      'De voorvertoning toont elk uitgesloten inloggegeven en elke ontoegankelijke bijlage voordat je de overdracht bevestigt.',
    listing_first_run: 'Sessieoverdracht starten',
    panel_handoff: 'Overdragen',
    panel_settings: 'Sessieoverdracht',
    action_handoff_up_to_here: 'Overdragen tot hier',
    command_start_handoff: 'Sessiebereik overdragen',
    keyword_handoff: 'overdracht',
    keyword_transfer: 'overdragen',
    tool_preview_title: 'Voorvertoning sessieoverdracht',
    tool_start_title: 'Bevestigde sessieoverdracht starten',
    perm_sessions_read_reason:
      'Het geselecteerde beurtbereik van de bronsessie lezen om het overdrachtsdocument op te stellen.',
    perm_sessions_start_reason:
      'De ontvangende sessie openen op de gekozen agent of machine.',
    perm_files_read_reason:
      'Bestanden uit het geselecteerde bereik bijvoegen die je mag openen.',
    'setting_default-target-agent_label': 'Standaard doelagent',
    'setting_include-tool-output_label':
      'Tooluitvoer opnemen in overdrachtsdocument',
    'setting_max-document-chars_label':
      'Maximale grootte overdrachtsdocument (tekens)',
    'setting_require-explicit-confirmation_label':
      'Expliciete bevestiging vereisen vóór aanmaken van doelsessie',
    preview_title: 'Overdracht controleren',
    preview_excluded: 'Uitgesloten',
    preview_confirm: 'Overdracht bevestigen',
    status_created: 'Overgedragen',
    status_picked_up: 'Opgepakt',
    status_failed: 'Niet opgepakt',
    card_from: 'Voortgezet vanuit {{session}}',
    card_to: 'Voortgezet in {{session}}',
    excluded_credential: 'Lijkt op inloggegevens',
    excluded_no_access: 'Geen toegang tot dit bestand',
    excluded_too_large: 'Ingekort om binnen de documentlimiet te passen',
    error_confirmation_required:
      'Expliciete gebruikersbevestiging is vereist vóór overdracht.',
    error_permission_denied:
      'De extensie heeft geen toestemming voor deze overdracht.',
  },
  extSessionResume: {
    card_name: 'Sessie hervatten',
    card_summary: 'Zet een beurt voort die door een herstart werd onderbroken.',
    card_description:
      'Wanneer een herstart een agent midden in een beurt onderbreekt, zet Rox die beurt één keer automatisch voort. Als dezelfde beurt een tweede keer mislukt, vraagt Rox om expliciete handmatige bevestiging zodat er geen oneindige lus kan ontstaan.',
    help_overview:
      'Automatisch hervatten draait hooguit één keer per onderbrekingsreeks. Na een tweede fout kies je zelf welke sessies je wilt voortzetten of negeren.',
    listing_task: 'Onderbroken beurten herstellen na een herstart',
    listing_example:
      'Hervat een onderbroken beurt één keer automatisch en vraag om bevestiging na een tweede fout.',
    listing_cap_auto_once:
      'Automatisch idempotent herstel één keer na een herstart',
    listing_cap_no_loop:
      'Tweede fout vereist expliciete handmatige bevestiging (geen oneindige lus)',
    listing_cap_recovery_card:
      'Herstelkaart om geselecteerde sessies voort te zetten of te negeren',
    listing_first_run: 'Onderbroken sessies voortzetten',
    kw_resume: 'hervatten',
    kw_recovery: 'herstel',
    kw_restart: 'herstart',
    tool_resume_status_title: 'Status Sessie hervatten',
    panel_recovery: 'Onderbroken sessies',
    panel_settings: 'Sessie hervatten',
    command_continue_interrupted: 'Onderbroken sessies voortzetten',
    perm_sessions_read_reason:
      'Sessies vinden waarvan de laatste beurt door een herstart werd onderbroken.',
    perm_sessions_write_reason:
      'Eén vervolgprompt sturen om een onderbroken sessie te hervatten.',
    setting_policy_label: 'Na een herstart',
    setting_policy_help:
      'Wat er moet gebeuren wanneer een sessiebeurt voor het eerst wordt onderbroken.',
    setting_policy_resume: 'Eén keer automatisch voortzetten',
    setting_policy_ask: 'Mij vragen vóór voortzetten',
    setting_policy_off: 'Niets doen',
    'setting_repeat-policy_label': 'Na een tweede fout',
    'setting_repeat-policy_help':
      'Wat er moet gebeuren als een hervatte beurt opnieuw wordt onderbroken.',
    'setting_repeat-policy_ask': 'Expliciete bevestiging vereisen',
    'setting_repeat-policy_off': 'Stoppen en markering wissen',
    setting_concurrency_label: 'Gelijktijdige herstellingen',
    setting_concurrency_help:
      'Maximaal aantal onderbroken sessies dat tegelijk wordt hervat (1-4).',
    'setting_selection-limit_label': 'Limiet voor afzonderlijke selectie',
    'setting_selection-limit_help':
      'Maximaal aantal sessies dat afzonderlijk op de herstelkaart staat (1-50).',
    ui_card_title: 'Onderbroken sessies voortzetten?',
    ui_card_continue: 'Geselecteerde voortzetten',
    ui_card_dismiss: 'Niet voortzetten',
    ui_no_interrupted: 'Geen onderbroken sessies die op herstel wachten.',
    ui_resume_confirmed:
      'Geselecteerde sessies in de wachtrij gezet om voort te zetten.',
    ui_resume_dismissed: 'Onderbroken sessies genegeerd.',
    'ui_status_awaiting-decision': 'Wacht op bevestiging',
    ui_status_queued: 'In wachtrij',
    ui_status_resuming: 'Bezig met voortzetten',
    ui_status_resumed: 'Voortgezet',
    ui_status_failed: 'Kon niet voortzetten',
    aria_recovery_card: 'Keuzekaart voor sessieherstel',
    aria_recovery_panel: 'Zijpaneel onderbroken sessies',
    aria_settings_page: 'Instellingen Sessie hervatten',
    aria_select_session: 'Sessie {{title}} selecteren om voort te zetten',
    aria_continue_selected: 'Geselecteerde onderbroken sessies voortzetten',
    aria_dismiss_all: 'Onderbroken sessies niet voortzetten',
    diag_sessions_read_missing: 'Machtiging sessions.read is ingetrokken.',
    diag_sessions_write_missing:
      'Machtiging sessions.write is ingetrokken; sessies kunnen niet worden hervat.',
    diag_concurrency_invalid:
      'Gelijktijdige herstellingen moet een geheel getal tussen 1 en 4 zijn.',
    error_busy: 'De sessie is al actief.',
    error_failed: 'Kon niet voortzetten: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Sessie zoeken',
    card_summary:
      'Zoek eerdere agentsessies op tekstfragment, binnen je eigen toegang.',
    card_description:
      'Laat jou en de agent eerdere sessies doorzoeken op tekstfragment en direct naar het gevonden bericht springen. Resultaten en aanvulsuggesties komen uitsluitend uit sessies die je al kunt openen.',
    help_overview:
      'Gebruik de zoekopdracht of laat de agent de zoektools voor sessies aanroepen. Sessies van anderen verschijnen nooit in resultaten of suggesties, en de ingebouwde zoekfunctie van Rox blijft beschikbaar als deze extensie uitstaat.',
    listing_first_run: 'Sessie zoeken openen',
    panel_results: 'Sessie zoeken',
    panel_settings: 'Sessie zoeken',
    command_open_search: 'Eerdere sessies doorzoeken',
    keyword_search: 'zoeken',
    keyword_history: 'geschiedenis',
    tool_session_search_title: 'Eerdere sessies doorzoeken',
    tool_session_event_search_title: 'Sessieberichten doorzoeken',
    tool_session_event_read_title: 'Gevonden bericht lezen',
    perm_sessions_read_reason:
      'Eerdere berichten op tekstfragment zoeken in sessies die je al kunt openen.',
    'setting_max-search-results_label': 'Maximaal aantal resultaten',
    'setting_max-search-results_help':
      'Bovengrens voor teruggegeven treffers per zoekopdracht, van 1 tot 100.',
    'setting_search-timeout-ms_label': 'Zoektime-out (ms)',
    'setting_search-timeout-ms_help':
      'Maximale wachttijd voor zoekresultaten, van 1000 tot 30000 ms.',
    setting_scope_label: 'Zoekbereik',
    setting_scope_help:
      'Beperk treffers tot het huidige project of doorzoek alle sessies die je kunt openen.',
    setting_scope_same_project: 'Alleen hetzelfde project',
    setting_scope_all_accessible: 'Alle toegankelijke sessies',
    'setting_highlight-context-lines_label': 'Contextregels rondom treffer',
    'setting_highlight-context-lines_help':
      'Aantal omliggende regels in voorvertoningen, van 1 tot 10.',
    ui_query_placeholder: 'Zoek berichten in eerdere sessies…',
    ui_query_aria: 'Eerdere sessies doorzoeken op tekstfragment',
    ui_search_button: 'Zoeken',
    ui_suggestions_label: 'Suggesties',
    ui_results_count: '{{count}} treffers',
    ui_jump_to_message: 'Naar bericht gaan',
    ui_selected_message: 'Bericht {{messageId}} geselecteerd in {{sessionId}}',
    ui_empty_results:
      'Niets gevonden. Verfijn de zoekterm of verruim het bereik.',
    ui_capped_results: 'Te veel resultaten. Verfijn de zoekterm.',
    ui_recent_queries: 'Recente zoekopdrachten',
    ui_clear_recent: 'Recente zoekopdrachten wissen',
    ui_scope_badge: 'Bereik: {{scope}}',
    ui_diag_ok: 'Sessie zoeken werkt naar behoren.',
    error_not_found: 'Niets gevonden of sessie niet beschikbaar.',
    error_permission_denied:
      'Leestoestemming voor sessies is vereist om eerdere sessies te doorzoeken.',
    error_invalid_settings:
      'Zoekinstellingen vallen buiten de toegestane grenzen.',
  },
  extSharedNotes: {
    card_name: 'Gedeelde notities',
    card_summary:
      'Bewerk Markdown-notities in gesprekken en beoordeel agentbewerkingen voordat ze worden toegepast.',
    card_description:
      'Voegt een bewerkbare Markdown-notitiekaart toe aan gesprekken en een zijpaneel met voorstellen. Agents stellen blokgerichte bewerkingen voor in plaats van direct te overschrijven. Meerdere deelnemers kunnen onafhankelijke voorstellen accepteren en de laatste bewerking ongedaan maken zonder andere wijzigingen te verliezen.',
    help_overview:
      'Open een notitie of vraag een agent om wijzigingen voor te stellen. Accepteer, weiger, maak ongedaan of herhaal elke blokbewerking afzonderlijk.',
    listing_first_run: 'Gedeelde notities openen',
    panel_proposals: 'Bewerkingsvoorstellen',
    panel_settings: 'Gedeelde notities',
    action_review_proposals: 'Bewerkingsvoorstellen beoordelen',
    command_open_notes: 'Gedeelde notities openen',
    tool_notes_read_title: 'Gedeelde notitie lezen',
    tool_notes_propose_title: 'Notitiebewerking voorstellen',
    tool_notes_resolve_title: 'Notitievoorstel afhandelen',
    perm_sessions_read_reason:
      'De context van de actieve sessie lezen om notitiekaarten te koppelen en toegang te controleren.',
    perm_messages_write_reason:
      'De gedeelde notitiekaart in het gesprek invoegen of bijwerken.',
    perm_documents_read_reason:
      'Markdown-documenten lezen om blokverschillen voor voorstellen te berekenen.',
    perm_documents_write_reason:
      'Een voorgestelde bewerking pas op een document toepassen nadat je deze hebt geaccepteerd.',
    'setting_agent-edits-require-review_label':
      'Agentbewerkingen vereisen beoordeling',
    'setting_agent-edits-require-review_help':
      'Bewaar agentwijzigingen als voorstellen totdat een deelnemer ze accepteert.',
    'setting_autosave-delay-ms_label': 'Vertraging automatisch opslaan (ms)',
    'setting_max-proposal-bytes_label': 'Maximale voorstelgrootte (bytes)',
    ui_accept: 'Accepteren',
    ui_reject: 'Weigeren',
    ui_undo: 'Ongedaan maken',
    ui_redo: 'Opnieuw uitvoeren',
    ui_status_pending: 'Voorgesteld',
    ui_status_accepted: 'Geaccepteerd',
    ui_status_rejected: 'Geweigerd',
    ui_status_undone: 'Ongedaan gemaakt',
    ui_empty: 'Nog geen bewerkingsvoorstellen voor deze notitie',
    ui_resolved_by: 'Afgehandeld door {{actor}}',
    error_proposal_stale:
      'De notitie is gewijzigd nadat dit voorstel is gemaakt.',
    error_proposal_not_pending: 'Dit voorstel staat niet meer open.',
    error_version_conflict:
      'Het voorstel is gewijzigd. Laad het opnieuw voordat je doorgaat.',
    error_nothing_to_undo:
      'Dit voorstel heeft geen geaccepteerde wijziging om ongedaan te maken.',
    error_undo_conflict:
      'Een latere bewerking heeft hetzelfde blok gewijzigd. Selectief ongedaan maken is geblokkeerd.',
    error_forbidden: 'Je hebt geen bewerkingsrechten voor deze notitie.',
    error_proposal_too_large:
      'Het voorstel overschrijdt de ingestelde groottelimiet.',
    diag_missing_sessions_read:
      'Gedeelde notities heeft sessions.read nodig om de notitiecontext te bepalen.',
  },
  extSideChat: {
    card_name: 'Zijgesprek',
    card_summary:
      'Splits het gesprek bij het huidige bericht en ga ernaast verder.',
    card_description:
      'De opdracht /side kopieert het gesprek tot aan het huidige bericht naar een zijgesprek naast het hoofdgesprek. Reageer in de zijtak en keer op elk moment terug zonder het hoofdgesprek te wijzigen.',
    help_overview:
      'Voer /side uit of kies "Hier aftakken" op een bericht. Het zijgesprek houdt een link naar het bronbericht; als je de extensie uitschakelt, sluit het zijpaneel terwijl aangemaakte gesprekken behouden blijven.',
    listing_first_run: 'Een zijgesprek starten (/side)',
    command_side: 'Zijgesprek (/side)',
    keyword_side: 'zijgesprek',
    keyword_branch: 'aftakken',
    action_branch_here: 'Hier aftakken naar zijgesprek',
    panel_side_pane: 'Zijgesprek',
    panel_side_list: 'Zijgesprekken',
    panel_settings: 'Zijgesprek',
    tool_side_branch_title: 'Aftakken naar zijgesprek',
    perm_sessions_read_reason:
      'De geschiedenis van het brongesprek lezen tot aan het aftakbericht.',
    perm_sessions_start_reason:
      'Een nieuw zijgesprek aanmaken waarvan jij eigenaar bent.',
    perm_sessions_write_reason:
      'Reacties sturen in het zijgesprek zonder het hoofdgesprek te wijzigen.',
    'setting_list-visible-rows_label': 'Zichtbare rijen in zijlijst',
    'setting_list-visible-rows_help':
      'Hoeveel zijgesprekken worden getoond voordat je moet scrollen, van 1 tot 25.',
    'setting_auto-focus-side_label': 'Focus op het zijpaneel zetten na /side',
    'setting_auto-focus-side_help':
      'De cursor automatisch in het invoerveld van het zijgesprek plaatsen.',
    'setting_max-links-per-source_label':
      'Maximaal aantal zijtakken per gesprek',
    'setting_max-links-per-source_help':
      'Limiet op opgeslagen zijkoppelingen per brongesprek, van 1 tot 100.',
    ui_backlink: 'Afgetakt van {{sourceId}} bij bericht {{messageId}}',
    ui_return_main: 'Terug naar hoofdgesprek',
    ui_reply_placeholder: 'Reageer in zijgesprek…',
    ui_reply_aria: 'Antwoordbericht in zijgesprek',
    ui_send_reply: 'Verzenden',
    ui_empty_list: 'Nog geen zijgesprekken afgetakt van dit gesprek.',
    ui_open_side: 'Openen',
    ui_no_active_side:
      'Voer /side uit op een gespreksbericht om een zijtak te openen.',
    ui_diag_ok: 'Zijgesprek werkt naar behoren.',
    error_no_turn: 'Dit gesprek heeft geen berichten om van af te takken.',
    error_side_source: 'Een zijgesprek kan geen ander zijgesprek starten.',
    error_subagent_source: 'Een subagentgesprek kan geen zijgesprek starten.',
    error_create_failed:
      'Het zijgesprek kon niet worden aangemaakt. Probeer het opnieuw.',
    error_permission_denied:
      'Vereiste sessiemachtigingen voor zijgesprekken ontbreken.',
    error_invalid_settings:
      'Instellingen voor zijgesprekken vallen buiten de toegestane grenzen.',
  },
  extSpecialists: {
    card_name: 'Specialisten',
    card_summary:
      'Onafhankelijke catalogus van gespecialiseerde assistenten met gescheiden gesprekken, projectrollen en persoonlijk geheugen.',
    card_description:
      'Maak toegewijde specialisten aan voor terugkerende werkgebieden. Elke specialist behoudt eigen instructies, privégeheugen, gekoppelde projecten en een eigen gesprekslijst. Als je de extensie uitschakelt, keert de standaard Agents-navigatie terug terwijl alle gesprekken en opgeslagen gegevens behouden blijven.',
    help_overview:
      'Het uitschakelen van Specialisten herstelt de standaardnavigatie zonder gesprekken of specialistgeheugen te verliezen. Het verwijderen van extensiegegevens wist opgeslagen specialistgegevens afzonderlijk.',
    listing_first_run: 'Specialisten openen',
    panel_specialists: 'Specialisten',
    panel_settings: 'Specialisten',
    action_assign_specialist: 'Toewijzen aan specialist',
    command_new_specialist: 'Specialist aanmaken',
    tool_read_state_title: 'Specialiststatus lezen',
    tool_update_state_title: 'Specialiststatus bijwerken',
    perm_sessions_read_reason:
      'Agentgesprekken per specialist weergeven en afbakenen.',
    perm_sessions_write_reason:
      'Gesprekken van een specialist koppelen en archiveren.',
    perm_sessions_start_reason:
      'Nieuwe gesprekken starten met de instructies van de geselecteerde specialist.',
    perm_profile_read_reason:
      'Specialistcatalogi en -geheugens koppelen aan het actieve profiel.',
    'setting_auto-complete-days_label':
      'Inactieve specialistgesprekken als voltooid markeren na (dagen)',
    'setting_auto-archive-enabled_label':
      'Voltooide gesprekken automatisch archiveren',
    'setting_auto-archive-days_label':
      'Voltooide gesprekken archiveren na (dagen)',
    ui_empty: 'Nog geen specialisten aangemaakt in dit profiel',
    ui_projects: 'Gekoppelde projecten',
    ui_conversations: 'Gesprekken',
    error_project_already_owned: 'Dit project heeft al een eigenaarspecialist.',
    error_state_conflict:
      'De specialiststatus is tegelijkertijd gewijzigd. Laad opnieuw en probeer het nog eens.',
    error_memory_full:
      'Het geheugen van een specialist is beperkt tot 3.000 tekens.',
    error_settings_invalid_json:
      'Specialistinstellingen moeten een geldig JSON-object zijn.',
    error_session_unbound: 'Dit gesprek is niet gekoppeld aan een specialist.',
    diag_missing_sessions_read:
      'Specialisten heeft sessions.read nodig om gesprekken per specialist te scheiden.',
  },
  extSubagentClaudeCode: {
    card_name: 'Claude Code-subagent',
    card_summary: 'Delegeer één taak aan Claude Code.',
    card_description:
      'Geef één op zichzelf staande taak door aan een nieuwe, niet-opgeslagen Claude Code-uitvoering in de sessiemap. Delegaties delen geen geschiedenis en stderr komt nooit in de sessie terecht.',
    help_overview:
      'Elke taak draait eenmalig in een nieuw proces zonder sessie-opslag. Taken delen geen geschiedenis. Bestanden die vóór annulering zijn gewijzigd worden niet hersteld.',
    listing_task: 'Eén taak delegeren aan Claude Code',
    listing_example:
      'Voer twee geïsoleerde Claude Code-delegaties uit zonder gedeelde geschiedenis en zonder stderr-lek.',
    listing_cap_one_shot: 'Nieuw niet-opgeslagen proces per gedelegeerde taak',
    listing_cap_no_history: 'Geen gedeelde geschiedenis en geen stderr-lek',
    listing_cap_isolation:
      'Duidelijke autorisatieweigering; geen Rox-tokens of extra gegevenstoegang',
    listing_first_run: 'Actieve Claude Code-delegatie annuleren',
    kw_claude: 'claude',
    kw_subagent: 'subagent',
    kw_delegate: 'delegeren',
    kw_cancel: 'annuleren',
    tool_subagent_claude_code_title: 'Claude Code-subagent',
    adapter_claude_title: 'Headless CLI-adapter voor Claude Code',
    command_cancel_delegation: 'Claude Code-delegatie annuleren',
    panel_settings: 'Claude Code-subagent',
    perm_sessions_read_reason:
      'Toegang tot de aanroepende sessie controleren en delegatieherkomst vastleggen.',
    perm_process_launch_reason:
      'De toegestane Claude Code CLI op je machine starten voor elke gedelegeerde taak.',
    perm_agents_delegate_reason:
      'Eén op zichzelf staande taak delegeren vanuit de huidige agentsessie.',
    'setting_executable-path_label': 'Pad naar de Claude Code CLI',
    'setting_executable-path_help':
      'Moet verwijzen naar een toegestane claude-binary op de sessiemachine.',
    setting_model_label: 'Model',
    setting_model_help:
      'Laat leeg om de eigen modelinstellingen van Claude Code te gebruiken.',
    'setting_permission-mode_label': 'Machtigingsmodus',
    'setting_permission-mode_help':
      'Niet-interactieve machtigingsmodus voor headless Claude Code-uitvoeringen.',
    'setting_permission-mode_dont-ask':
      'Alles weigeren wat niet al is toegestaan',
    'setting_permission-mode_accept-edits':
      'Bestandsbewerkingen accepteren, andere verzoeken weigeren',
    'setting_permission-mode_auto': 'Laat de Claude Code-classifier beslissen',
    'setting_permission-mode_plan': 'Alleen plannen en het plan teruggeven',
    'setting_permission-mode_bypass':
      'Machtigingscontroles overslaan (vereist machine-machtigingsomzeiling)',
    'setting_dispose-grace-ms_label': 'Wachttijd bij afsluiten (ms)',
    'setting_dispose-grace-ms_help':
      'Wachttijd voordat een geannuleerd Claude Code-proces geforceerd wordt beëindigd (500-30000).',
    ui_status_running: 'Actief',
    ui_status_completed: 'Voltooid',
    ui_status_error: 'Mislukt',
    ui_status_aborted: 'Geannuleerd',
    ui_cancel: 'Annuleren',
    ui_cancel_requested:
      'Annulering aangevraagd voor de gedelegeerde Claude Code-taak.',
    ui_no_active_delegation:
      'Geen actieve Claude Code-delegatie om te annuleren.',
    aria_delegation_card: 'Resultaat van Claude Code-subagentdelegatie',
    aria_cancel_delegation: 'Deze gedelegeerde Claude Code-taak annuleren',
    aria_settings_page: 'Instellingen Claude Code-subagent',
    diag_sessions_read_missing: 'Machtiging sessions.read is ingetrokken.',
    diag_process_launch_missing:
      'Machtiging process.launch is niet verleend op deze machine.',
    diag_executable_invalid:
      'Het uitvoerbare pad moet verwijzen naar de toegestane claude CLI.',
    diag_grace_invalid:
      'De wachttijd bij afsluiten moet tussen 500 en 30000 ms liggen.',
    error_executable_missing: 'Claude Code CLI is niet gevonden op {{path}}.',
    error_not_signed_in:
      'Claude Code is niet aangemeld op deze machine. Meld je aan en probeer het opnieuw.',
    error_failed:
      'Claude Code is gestopt voordat een antwoord werd gegeven ({{stage}}, {{category}}).',
    error_aborted: 'De gedelegeerde Claude Code-taak is geannuleerd.',
    error_executor_unavailable: 'Deze sessie heeft geen verbonden machine.',
  },
  extSubagentCodex: {
    card_name: 'Codex-subagent',
    card_summary: 'Delegeer één taak aan Codex via zijn app-server.',
    card_description:
      'Geef één op zichzelf staande taak door aan een nieuwe Codex-uitvoering in de sessiemap. De sessie ontvangt alleen het eindantwoord of een korte foutmelding. Codex gebruikt zijn eigen aanmelding en instellingen.',
    help_overview:
      'Elke taak draait eenmalig in een tijdelijke Codex-thread. Er is geen vervolgvraag en geen hervatting. Annuleren stopt alleen de gedelegeerde taak.',
    listing_task: 'Eén taak delegeren aan Codex',
    listing_example:
      'Voer een afgebakende taak uit in een tijdelijke Codex-thread en geef alleen het eindantwoord terug.',
    listing_cap_one_shot: 'Eenmalige tijdelijke app-server-thread per taak',
    listing_cap_cancel: 'Annuleren stopt alleen de gedelegeerde uitvoering',
    listing_cap_isolation:
      'Geen Rox-tokens of extra gegevenstoegang doorgegeven aan het onderliggende proces',
    listing_first_run: 'Actieve Codex-delegatie annuleren',
    kw_codex: 'codex',
    kw_subagent: 'subagent',
    kw_delegate: 'delegeren',
    kw_cancel: 'annuleren',
    tool_subagent_codex_title: 'Codex-subagent',
    adapter_codex_title: 'Codex CLI app-serveradapter',
    command_cancel_delegation: 'Codex-delegatie annuleren',
    panel_settings: 'Codex-subagent',
    perm_sessions_read_reason:
      'Toegang tot de aanroepende sessie controleren en delegatieherkomst vastleggen.',
    perm_process_launch_reason:
      'De toegestane Codex CLI op je machine starten voor elke gedelegeerde taak.',
    perm_agents_delegate_reason:
      'Eén op zichzelf staande taak delegeren vanuit de huidige agentsessie.',
    'setting_executable-path_label': 'Pad naar de Codex CLI',
    'setting_executable-path_help':
      'Moet verwijzen naar een toegestane codex-binary op de sessiemachine.',
    setting_model_label: 'Model',
    setting_model_help:
      'Laat leeg om de eigen modelinstellingen van Codex te gebruiken.',
    'setting_permission-mode_label': 'Goedkeuringsmodus',
    'setting_permission-mode_help':
      'Niet-interactief goedkeuringsbeleid doorgegeven aan Codex thread/start.',
    'setting_permission-mode_never':
      'Nooit vragen (geblokkeerde acties mislukken binnen Codex)',
    'setting_permission-mode_approve':
      'Laat Codex zijn eigen verzoeken beoordelen',
    'setting_permission-mode_bypass':
      'Goedkeuringen en sandbox overslaan (vereist machine-machtigingsomzeiling)',
    'setting_dispose-grace-ms_label': 'Wachttijd bij afsluiten (ms)',
    'setting_dispose-grace-ms_help':
      'Wachttijd voordat een geannuleerd Codex-proces geforceerd wordt beëindigd (500-30000).',
    ui_status_running: 'Actief',
    ui_status_completed: 'Voltooid',
    ui_status_error: 'Mislukt',
    ui_status_aborted: 'Geannuleerd',
    ui_cancel: 'Annuleren',
    ui_cancel_requested:
      'Annulering aangevraagd voor de gedelegeerde Codex-taak.',
    ui_no_active_delegation: 'Geen actieve Codex-delegatie om te annuleren.',
    aria_delegation_card: 'Resultaat van Codex-subagentdelegatie',
    aria_cancel_delegation: 'Deze gedelegeerde Codex-taak annuleren',
    aria_settings_page: 'Instellingen Codex-subagent',
    diag_sessions_read_missing: 'Machtiging sessions.read is ingetrokken.',
    diag_process_launch_missing:
      'Machtiging process.launch is niet verleend op deze machine.',
    diag_executable_invalid:
      'Het uitvoerbare pad moet verwijzen naar de toegestane codex CLI.',
    diag_grace_invalid:
      'De wachttijd bij afsluiten moet tussen 500 en 30000 ms liggen.',
    error_executable_missing: 'Codex CLI is niet gevonden op {{path}}.',
    error_not_signed_in:
      'Codex is niet aangemeld op deze machine. Voer codex login uit en probeer het opnieuw.',
    error_failed:
      'Codex is gestopt voordat een antwoord werd gegeven ({{stage}}, {{category}}).',
    error_aborted: 'De gedelegeerde Codex-taak is geannuleerd.',
    error_executor_unavailable: 'Deze sessie heeft geen verbonden machine.',
  },
  extTeamTasks: {
    card_name: 'Teamtaken',
    card_summary:
      'Delegeer een taak aan een agent vanuit een voorinstelling en volg de uitvoering bij de taak.',
    card_description:
      'Voegt een actie Delegeren met herbruikbare voorinstellingen toe, een paneel met gekoppelde agentuitvoeringen bij elke taak en een actie om het uitvoeringsresultaat naast de taak te openen. Eén delegatie start één uitvoering.',
    listing_task: 'Taken delegeren aan agents',
    listing_first_run: 'De huidige taak delegeren',
    action_delegate_task: 'Delegeren aan agent',
    action_attach_to_task: 'Koppelen aan de open taak',
    action_open_result_beside: 'Resultaat ernaast openen',
    action_detach: 'Ontkoppelen',
    panel_task_runs: 'Agentuitvoeringen',
    panel_empty: 'Nog geen agentuitvoeringen bij deze taak.',
    panel_presets: 'Delegatie-voorinstellingen',
    presets_empty: 'Nog geen voorinstellingen.',
    command_delegate_current_task: 'Huidige taak delegeren aan agent',
    setting_delegation_presets_label: 'Delegatie-voorinstellingen',
    setting_delegation_presets_help:
      'Elke voorinstelling noemt een agent-teamgenoot en optionele instructies. Delegeren gebruikt de eerste voorinstelling.',
    setting_advance_status_label: 'De taak op Bezig zetten bij delegatie',
    perm_tasks_read_reason: 'De taak en de gekoppelde agentuitvoeringen tonen.',
    perm_tasks_write_reason:
      'De taakstatus wijzigen en uitvoeringen aan de taak koppelen.',
    perm_sessions_read_reason: 'Live uitvoeringsstatus bij de taak tonen.',
    perm_sessions_start_reason:
      'Eén agentuitvoering starten voor een gedelegeerde taak.',
    status_starting: 'Starten',
    status_working: 'Bezig',
    status_idle: 'Inactief',
    status_completed: 'Voltooid',
    status_failed: 'Mislukt',
    toast_delegated: 'Gedelegeerd met voorinstelling {{preset}}',
    toast_attached: 'Sessie gekoppeld aan de taak',
    error_preset_not_found:
      'Maak eerst een delegatie-voorinstelling aan in Instellingen.',
    error_no_current_task: 'Open eerst een taak.',
    error_session_not_attached: 'Deze taak heeft nog geen agentuitvoering.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Lees documenten en tabellen uit Tencent Docs in Rox via de officiële MCP-server.',
    card_description:
      'Koppel je Tencent Docs-account. De agent leest de documenten en tabellen die je kunt openen. Bewerken blijft uitstaan totdat je de toegangsmodus op lezen en schrijven zet.',
    listing_first_run: 'Tencent Docs koppelen',
    account_title: 'Tencent Docs-account',
    tool_read_table_title: 'Tencent Docs-tabel lezen',
    tool_call_tool_title: 'MCP-tool van Tencent Docs aanroepen',
    action_connect: 'Tencent Docs koppelen',
    action_reconnect: 'Opnieuw koppelen',
    action_sign_out: 'Uitloggen',
    action_retry: 'Opnieuw proberen',
    action_cancel: 'Annuleren',
    action_open: 'Autorisatiepagina openen',
    status_connected: 'Verbonden',
    status_disconnected: 'Niet verbonden',
    status_connecting: 'Verbinden',
    status_reconnect: 'Opnieuw verbinden',
    status_unavailable: 'Niet beschikbaar',
    mode_read_only: 'Alleen lezen',
    mode_read_write: 'Lezen en schrijven',
    setting_access_mode_label: 'Toegangsmodus',
    setting_access_mode_help:
      'Alleen-lezen blokkeert alle bewerkingstools voordat een API-aanroep Rox verlaat.',
    perm_network_reason:
      'De officiële MCP-server van Tencent Docs bereiken op docs.qq.com.',
    perm_read_reason: 'Documenten en tabellen lezen die je account kan openen.',
    perm_connect_reason:
      'Aanmelden bij Tencent Docs via je Rox MCP-verbinding.',
    error_read_only:
      'Alleen-lezenmodus staat aan. De bewerking is gestopt vóór een verzoek naar Tencent Docs.',
    error_unknown_tool:
      'Deze tool is niet geclassificeerd als alleen-lezen en wordt daarom geblokkeerd in de alleen-lezenmodus.',
    error_auth_incomplete:
      'De autorisatie is niet voltooid. Probeer het opnieuw.',
    error_unavailable: 'Tencent Docs is op dit moment niet bereikbaar.',
    help_sign_out:
      'Uitloggen verwijdert de machtiging die in Rox is opgeslagen. Tencent Docs biedt geen intrekkings-eindpunt, dus verwijder de app ook in je Tencent Docs-instellingen.',
    help_browser: 'Voltooi de autorisatie in een browser op deze computer.',
  },
  extThemeCheck: {
    card_name: 'Themacontrole',
    card_summary:
      'Bekijk Rox-designtokens, oppervlakken, statussen en WCAG-contrast zonder je hoofdthema te wijzigen.',
    card_description:
      'Toont semantische Rox-tokens, voorbeeldoppervlakken en interactieve statussen naast WCAG-contrastverhoudingen voor elk paar. Je actieve thema-instelling wordt nooit gewijzigd; het sluiten van de voorvertoning herstelt alle oorspronkelijke tokens.',
    help_overview:
      'Sluit het voorvertoningspaneel of schakel de extensie uit om je oorspronkelijke thema direct te herstellen.',
    listing_first_run: 'Themacontrole openen',
    panel_theme_check: 'Themacontrole',
    panel_settings: 'Themacontrole',
    command_open_theme_check: 'Themacontrole openen',
    perm_profile_read_reason:
      'De themacatalogus van het profiel lezen om tokens te tonen en contrast te berekenen.',
    setting_threshold_label: 'Contrastdrempel',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label':
      'Voorvertoning over het huidige venster toepassen',
    'setting_apply-preview-to-app_help':
      'Tokens tijdelijk op het hoofdvenster toepassen totdat het paneel sluit.',
    'setting_include-large-text_label':
      'Ook paren voor grote tekst controleren (3.0:1)',
    ui_surfaces: 'Oppervlakken en statussen',
    ui_token_sheet: 'Contrastoverzicht tokens',
    ui_problems: 'Contrastproblemen',
    ui_no_problems: 'Alle gecontroleerde tokenparen voldoen aan de drempel',
    ui_low_contrast: 'Laag contrast: {{ratio}} van vereiste {{threshold}}',
    ui_close_preview: 'Voorvertoning sluiten',
    error_theme_invalid:
      'Dit thema slaagde niet voor de ThemeV3-validatie en kan niet worden getoond.',
    error_color_unparsed: 'Deze kleurwaarde kon niet worden verwerkt.',
    error_owner_conflict:
      'Een andere voorvertoningssessie gebruikt momenteel de venstervoorvertoning.',
    diag_preview_stuck:
      'Een actieve voorvertoning stond nog open en kan veilig worden hersteld.',
  },
  extVoiceInput: {
    card_name: 'Spraakinvoer',
    card_summary:
      'Dicteer in elk concept met lokale spraakherkenning of Rox-cloudtranscriptie met toestemming.',
    card_description:
      'Voegt providerkeuze (lokale desktopherkenner of Rox-cloud /dictation/transcribe), microfoonkeuze en transcriptie van audiobestanden naar je actieve concept toe. Zonder jouw toestemming blijft de microfoon uit en verlaat geen audio je apparaat.',
    help_overview:
      'De provider wordt gekozen voordat de opname start en schakelt nooit stilletjes over naar de cloud als lokale herkenning mislukt.',
    listing_first_run: 'Een audiobestand transcriberen naar concept',
    panel_settings: 'Spraakinvoer',
    command_transcribe_file: 'Audiobestand transcriberen naar concept',
    action_dictate: 'Dicteren in concept',
    adapter_local_recognizer: 'Lokale spraakherkenner',
    perm_files_read_reason:
      'Een door jou gekozen audiobestand lezen voor transcriptie.',
    perm_network_connect_reason:
      'Alleen audio naar /dictation/transcribe sturen met jouw expliciete cloudtoestemming.',
    perm_connections_use_reason:
      'Het geautoriseerde Rox-cloud-dicteereindpunt gebruiken.',
    perm_profile_read_reason: 'Profielvoorkeuren voor spraakinvoer lezen.',
    setting_provider_label: 'Herkenningsprovider',
    setting_language_label: 'Taal (ISO 639-1 of auto)',
    setting_device_label: 'Microfoonapparaat',
    setting_cloud_consent_label:
      'Uploaden van audio naar Rox-cloud toestaan (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Standaard uitgeschakeld. Zonder toestemming verlaat audio je apparaat nooit.',
    provider_auto: 'Automatisch (lokaal eerst)',
    provider_local: 'Op deze computer',
    provider_cloud: 'Rox-cloud',
    error_permission_microphone:
      'Microfoontoegang staat uit. Sta deze toe om te dicteren.',
    error_permission_upload:
      'Audio-upload naar de cloud staat uit. Geef toestemming of schakel over naar lokale herkenning.',
    error_recording_too_long:
      'De opname overschrijdt de limiet van 299 seconden.',
    error_recording_too_large: 'De opname overschrijdt de limiet van 8 MiB.',
    error_model_missing: 'Het lokale spraakmodel is nog niet klaar.',
    diag_no_provider_ready:
      'Noch het lokale model, noch cloud-upload met toestemming is ingeschakeld.',
    ui_transcript_inserted: 'Transcriptie ingevoegd in concept',
  },
  extWorkCost: {
    card_name: 'Werkkosten',
    card_summary:
      'Kosten van een stap, een hele sessie en de onderliggende taken.',
    card_description:
      'Toont wat elke stap van een agentsessie heeft gekost, het sessietotaal en het totaal inclusief onderliggende taken. Elk bedrag vermeldt de tariefversie en valuta en splitst gecachete tokens uit. Een gedeelde onderliggende taak wordt één keer geteld. Modellen zonder bekende prijs worden expliciet als zonder prijs gemarkeerd.',
    help_overview:
      'Cijfers zijn uitsluitend gebaseerd op gebruiks- en geldende tariefgegevens van Rox. Ze vormen geen factuur.',
    listing_first_run: 'Werkkosten openen',
    panel_cost: 'Werkkosten',
    panel_settings: 'Werkkosten',
    action_show_cost: 'Werkkosten tonen',
    tool_cost_status_title: 'Werkkosten van sessie inspecteren',
    perm_sessions_read_reason:
      'Gebruiksgegevens van je agentsessies, geldende tariefversie en koppelingen met onderliggende sessies lezen.',
    perm_profile_read_reason:
      'Tariefmetadata van je profiel en voorkeuren voor weergavevaluta lezen.',
    'setting_show-chip_label': 'Kostenchip tonen',
    'setting_chip-shows_label': 'Chip toont',
    'setting_chip-shows_total_step': 'Totaal en laatste stap',
    'setting_chip-shows_total': 'Alleen totaal',
    'setting_display-currency_label': 'Weergavevaluta',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Wisselkoers naar USD (handmatig)',
    'setting_session-budget-usd_label': 'Sessiebudget (USD)',
    'setting_budget-includes-children_label':
      'Onderliggende taken meetellen in het budget',
    'setting_budget-alerts_label': 'Budgetmeldingen bij 80% en 100%',
    'setting_show-cache-split_label':
      'Kostensplitsing voor gecachete tokens tonen',
    label_unpriced: 'Prijs onbekend',
    label_partial: 'Gedeeltelijk: sommige aanroepen hebben geen prijs',
    label_tariff_version: 'Tariefversie {{version}}',
    label_session_total: 'Sessie: {{amount}} {{currency}}',
    label_family_total: 'Met subtaken: {{amount}} {{currency}}',
    label_cache_split:
      'Cache lezen {{read}} / schrijven {{write}} {{currency}}',
    error_permission_denied: 'Toegang tot gebruiksgegevens is niet verleend.',
    error_pricing_unavailable:
      'Tarief kon niet worden gelezen. Tokens worden zonder kosten getoond.',
  },
  extWorkProgress: {
    card_name: 'Werkvoortgang',
    card_summary: 'Taakboom en getimede rapporten voor agentwerk.',
    card_description:
      'Toont waar een agent aan werkt en wat is afgerond. De taakboom en voortgangsbalk volgen de sessie. Getimede rapporten leggen vast wat er in elke periode is veranderd.',
    help_overview:
      'De agent publiceert zijn taakboom met een tool en markeert taken als klaar tijdens het werk. Het sessieplan van een programmeeragent verschijnt in dezelfde boom. Rapporten staan uit totdat je het onderdeel Rapporten inschakelt.',
    listing_first_run: 'Voortgangspaneel openen',
    part_reports: 'Getimede rapporten',
    panel_progress: 'Voortgang',
    panel_settings: 'Werkvoortgang',
    command_open_panel: 'Werkvoortgang openen',
    tool_progress_plan_title: 'Taakboom publiceren',
    tool_progress_update_title: 'Taakstatus bijwerken',
    tool_progress_read_title: 'Taakboom lezen',
    perm_sessions_read_reason:
      'Controleren of je de sessie kunt openen en het plan lezen.',
    perm_model_call_reason:
      'Een kort rapport per periode schrijven met het model van de sessie. Wordt in rekening gebracht bij de sessie-eigenaar. Alleen gebruikt wanneer Getimede rapporten aanstaat.',
    'setting_report-intervals_label': 'Rapportintervallen (minuten)',
    'setting_report-intervals_help':
      'Eén tot vijf oplopende waarden, van 15 tot 10080.',
    'setting_max-tasks_label': 'Taken per sessie',
    'setting_max-tasks_help':
      'Bovengrens voor taken in één sessieboom, van 1 tot 1000.',
    'setting_auto-open_label':
      'Het paneel openen wanneer een sessie een taakboom krijgt',
    ui_empty: 'Nog geen taakboom voor deze sessie',
    ui_progress: '{{done}} van {{total}} klaar',
    ui_percent: '{{percent}}%',
    ui_reports: 'Rapporten',
    ui_no_reports: 'Nog geen rapporten',
    ui_report_period: '{{level}}: {{start}} tot {{end}}',
    ui_status_pending: 'In afwachting',
    ui_status_active: 'Bezig',
    ui_status_done: 'Klaar',
    ui_status_blocked: 'Geblokkeerd',
    ui_status_retired: 'Vervallen',
    ui_intervals_invalid:
      'Gebruik één tot vijf oplopende waarden van 15 tot 10080',
    ui_save: 'Opslaan',
    ui_saved: 'Opgeslagen',
    ui_open_session_first: 'Open een agentsessie om de voortgang te zien',
    error_not_found: 'Sessie niet gevonden of niet beschikbaar voor jou',
    error_permission_denied: 'De extensie mist hiervoor een machtiging',
  },
  extWorkspaceEditor: {
    card_name: 'Werkruimte-editor',
    card_summary:
      'Bestandsboom, zoeken, tabbladen en veilig opslaan voor de werkkopie van een sessie.',
    card_description:
      'Open de werkkopie achter een agentsessie. Blader door de bestandsboom, zoek tekst in bestanden, houd bestanden open in tabbladen en bewerk ze. Bij opslaan wordt de bestandsrevisie gecontroleerd en gestopt als iemand anders het bestand heeft gewijzigd.',
    help_revision:
      'Elke keer dat je opslaat, wordt het bestand vergeleken met de versie die je hebt geopend.',
    listing_first_run: 'Zoeken in werkruimtebestanden',
    panel_workspace_files: 'Werkruimtebestanden',
    panel_workspace_browser: 'Werkruimtebrowser',
    panel_settings: 'Instellingen Werkruimte-editor',
    command_search_in_files: 'Zoeken in werkruimtebestanden',
    command_go_to_file: 'Ga naar werkruimtebestand',
    action_open_in_editor: 'Openen in editor',
    action_save: 'Opslaan',
    tool_workspace_files_title: 'Werkruimtebestanden',
    adapter_workspace_files: 'Uitvoeradapter voor Werkruimtebestanden',
    perm_sessions_read_reason:
      'De actieve sessie en de bijbehorende werkkopie identificeren.',
    perm_files_read_reason:
      'De bestandsboom van de sessiewerkruimte tonen, bestanden openen en tekst doorzoeken.',
    perm_files_write_reason:
      'Een bestand in de sessiewerkruimte opslaan wanneer de revisie nog overeenkomt.',
    'setting_excluded-directories_label': 'Uitgesloten mappen',
    'setting_show-hidden_label': 'Dotfiles tonen',
    label_editor_buffer: 'Bestandsinhoud',
    state_no_open_file:
      'Selecteer een bestand uit de werkruimteboom om het te openen.',
    conflict_title: 'Het bestand is op schijf gewijzigd',
    conflict_body:
      'Iemand heeft dit bestand gewijzigd nadat je het hebt geopend.',
    conflict_reload: 'Opnieuw laden',
    conflict_overwrite: 'Overschrijven',
    error_path_escape: 'Dit pad ligt buiten de werkruimte.',
    error_too_large: 'Bestanden groter dan 4 MB worden alleen-lezen geopend.',
    error_search_truncated: 'Zoeken gestopt bij 2.000 treffers.',
    error_regex_timeout: 'Dit patroon duurde te lang en is gestopt.',
  },
  extensionHost: {
    off: 'Deze extensie staat uit',
    failed: 'Extensie mislukt',
    textVersionShow: 'Tekstversie tonen',
    textVersionHide: 'Tekstversie verbergen',
  },
  extensions: {
    title: 'Extensies',
    tabBrowse: 'Bladeren',
    tabInstalled: 'Geïnstalleerd',
    tabUpdates: 'Updates',
    tabProfiles: 'Profielen',
    tabsLabel: 'Secties voor Extensies',
    back: 'Terug',
    searchPlaceholder: 'Zoeken op naam of taak',
    searchLabel: 'Extensies zoeken',
    collectionsLabel: 'Collecties',
    collectionAll: 'Alle extensies',
    collectionAgents: 'Werken met agents',
    collectionDocsAndTasks: 'Documenten en taken',
    collectionDevAndDiagnostics: 'Ontwikkeling en diagnostiek',
    resultsCount: {
      one: '{{count}} extensie',
      other: '{{count}} extensies',
    },
    cardActions: 'Acties voor {{name}}',
    stateRevoked: 'Ingetrokken',
    stateNoAccess: 'Geen toegang',
    stateUnsupported: 'Niet ondersteund op dit apparaat',
    stateNotInstalled: 'Niet geïnstalleerd',
    stateFaulty: 'Werkt niet',
    stateRestartPending: 'Herstart vereist',
    stateNeedsConnection: 'Verbinding vereist',
    stateUpdateAvailable: 'Update beschikbaar',
    stateInstalledOff: 'Uit',
    stateActive: 'Actief',
    install: 'Installeren',
    installNamed: '{{name}} installeren',
    enable: 'Inschakelen',
    enableNamed: '{{name}} inschakelen',
    disable: 'Uitschakelen',
    enabledToggle: '{{name}} staat aan in dit profiel',
    connect: 'Koppelen',
    connectNamed: '{{name}} koppelen',
    update: 'Bijwerken',
    updateNamed: '{{name}} bijwerken',
    restart: 'Rox herstarten',
    open: 'Openen',
    openNamed: '{{name}} openen',
    remove: 'Verwijderen',
    removeNamed: '{{name}} verwijderen',
    rollback: 'Vorige versie herstellen',
    rollbackTo: 'Terugzetten naar {{version}}',
    recheck: 'Opnieuw controleren',
    recheckNamed: '{{name}} opnieuw controleren',
    retry: 'Opnieuw proberen',
    cancel: 'Annuleren',
    close: 'Sluiten',
    requestAccess: 'Vraag een beheerder om toegang',
    sectionWhat: 'Wat het doet',
    task: 'Taak die het oplost',
    example: 'Voorbeeld',
    sectionCapabilities: 'Mogelijkheden en platformbeperkingen',
    platformsCaption: 'Waar het werkt',
    columnPlatform: 'Platform',
    columnSupport: 'Ondersteuning',
    supportFull: 'Werkt volledig',
    supportPartial: 'Werkt met beperkingen',
    supportNone: 'Werkt niet',
    platformWeb: 'Web',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Machtigingen',
    sectionSettings: 'Instellingen',
    permissionsHint:
      'Machtigingen laten de extensie handelen met jouw rechten. Ze krijgt nooit rechten die jij niet hebt.',
    permissionReason: 'Waarom: {{reason}}',
    permissionScope: 'Bereik: {{scope}}',
    permissionRequired: 'Vereist',
    permissionOptional: 'Optioneel',
    permissionGranted: 'Verleend',
    permissionNotGranted: 'Niet verleend',
    permissionRevoked: 'Ingetrokken',
    permissionDenied: 'Geweigerd',
    permissionPending: 'Wacht op toestemming',
    permissionRevoke: 'Intrekken',
    permissionRevokeNamed: '“{{permission}}” intrekken van {{name}}',
    noPermissions: 'Geen machtigingen nodig',
    sectionDependencies: 'Afhankelijkheden en verbindingen',
    noDependencies: 'Geen afhankelijkheden of verbindingen',
    connectionRequired: '{{name}}: vereiste verbinding',
    dependencyOptional: '{{name}} (optioneel)',
    sectionVersions: 'Versies en wijzigingen',
    versionCurrent: 'Geïnstalleerd',
    versionRevoked: 'Ingetrokken',
    firstRelease: 'Eerste release',
    publishedOn: 'Gepubliceerd op {{date}}',
    sectionSource: 'Bron',
    publisher: 'Uitgever van aanpassing',
    publisherVerified: 'Geverifieerde uitgever',
    origin: 'Gebaseerd op',
    originCleanRoom: 'Geschreven op basis van een functionele beschrijving',
    originOriginal: 'Geschreven voor Rox',
    license: 'Licentie',
    version: 'Versie',
    contentHash: 'Release-hash',
    signatureVerified: 'Handtekening geverifieerd',
    signatureUnverified:
      'Handtekening niet geverifieerd. Installatie is geblokkeerd.',
    sectionHealth: 'Status en diagnostiek',
    healthOk: 'Werkt',
    healthDegraded: 'Werkt met problemen',
    healthFailed: 'Werkt niet',
    healthLastCheck: 'Laatst gecontroleerd {{time}}',
    healthErrorCode: 'Foutcode {{code}}',
    lastOperation: 'Laatste bewerking {{id}}: {{status}}',
    unsupportedBanner: 'Deze extensie werkt niet op dit apparaat: {{reason}}',
    unsupportedNoReason: 'Deze extensie werkt niet op dit apparaat.',
    revokedBanner: 'Deze release is ingetrokken: {{reason}}',
    policyBlocked: 'Je organisatie staat deze extensie niet toe',
    planInstallTitle: '{{name}} installeren in profiel {{profile}}',
    planEnableTitle: '{{name}} inschakelen in profiel {{profile}}',
    planDisableTitle: '{{name}} uitschakelen in profiel {{profile}}',
    planUpdateTitle: '{{name}} bijwerken in profiel {{profile}}',
    planRollbackTitle: 'De vorige versie van {{name}} herstellen',
    planRemoveTitle: '{{name}} verwijderen uit profiel {{profile}}',
    planLoading: 'Wijzigingsplan voorbereiden…',
    planNewDependencies: 'Installeert ook',
    planPermissionsAdded: 'Nieuwe machtigingen',
    planPermissionsRemoved: 'Machtigingen niet meer gebruikt',
    planWidens: 'Ruimere machtigingen. Je toestemming is opnieuw vereist.',
    planConsent: 'Ik sta deze machtigingen toe in profiel {{profile}}',
    planAffectsSessions: 'Geldt voor elke sessie van dit profiel',
    planAffectsAgents: {
      one: '{{count}} agent gebruikt dit profiel',
      other: '{{count}} agents gebruiken dit profiel',
    },
    planRestartRequired: 'Rox moet herstarten om te voltooien',
    planNoRestart: 'Geen herstart nodig',
    planDataKept:
      'Je documenten, sessies en indeling blijven behouden. Extensiegegevens worden alleen via een aparte actie verwijderd.',
    planBlocked: 'Deze wijziging kan niet worden toegepast: {{reason}}',
    confirmInstall: 'Installeren',
    confirmEnable: 'Inschakelen',
    confirmDisable: 'Uitschakelen',
    confirmUpdate: 'Bijwerken',
    confirmRollback: 'Herstellen',
    confirmRemove: 'Verwijderen',
    progressApplying: 'Wijziging toepassen…',
    resultInstalled: '{{name}} is geïnstalleerd',
    resultEnabled: '{{name}} staat aan',
    resultDisabled:
      '{{name}} staat uit. De extensie ontvangt geen gebeurtenissen meer.',
    resultUpdated: '{{name}} bijgewerkt naar {{version}}',
    resultRolledBack: '{{name}} is terug op versie {{version}}',
    resultRemoved:
      '{{name}} verwijderd. De gegevens blijven bewaard totdat je ze verwijdert.',
    resultRestartPending: 'Opgeslagen. Herstart Rox om te voltooien.',
    resultRestored: 'De wijziging is mislukt. Versie {{version}} is hersteld.',
    resultFailed: 'De wijziging is mislukt: {{reason}}',
    resultRefused: 'De wijziging is geweigerd: {{reason}}',
    resultCancelled: 'De wijziging is geannuleerd',
    resultUnknown: 'Het resultaat is onbekend. De service antwoordde niet.',
    checkStatus: 'Status controleren',
    confirmRevokeTitle: 'Deze machtiging intrekken?',
    confirmRevokeBody:
      '{{name}} verliest deze toegang onmiddellijk. Functies die deze nodig hebben stoppen met werken.',
    revokeDone: 'Machtiging ingetrokken. Nieuwe verzoeken worden geweigerd.',
    revokeFailed: 'Kon de machtiging niet intrekken: {{reason}}',
    profileLabel: 'Profiel',
    profileInUse: 'Gebruikt door je sessies',
    profilePersonal: 'Persoonlijk',
    profileTeam: 'Team',
    profileExtensionsCount: {
      one: '{{count}} extensie aan',
      other: '{{count}} extensies aan',
    },
    profileManage: 'Dit profiel beheren',
    profilesEmpty: 'Geen profielen',
    loading: 'Extensies laden…',
    emptyBrowseTitle: 'De catalogus is leeg',
    emptyInstalledTitle: 'Geen extensies in dit profiel',
    emptyInstalledBody: 'Blader door de catalogus om er een toe te voegen.',
    emptyUpdatesTitle: 'Alles is up-to-date',
    emptySearchTitle: 'Geen extensies komen overeen met “{{query}}”',
    loadFailed: 'Kon de catalogus niet laden.',
    refreshFailed: 'Kon niet vernieuwen. Eerdere resultaten worden getoond.',
    detailLoadFailed: 'Kon deze extensie niet laden.',
    detailNotFound: 'Deze extensie staat niet in de catalogus',
    error_forbidden: 'Je mag dit profiel niet wijzigen',
    error_not_found: 'Niet gevonden',
    error_policy_denied: 'Je organisatie staat dit niet toe',
    error_consent_missing: 'Toestemming ontbreekt of het plan is gewijzigd',
    error_program_cannot_consent: 'Alleen een persoon kan toestemming geven',
    error_plan_stale: 'Het profiel is gewijzigd. Bekijk het plan opnieuw.',
    error_plan_expired: 'Het plan is verlopen. Bekijk het opnieuw.',
    error_release_revoked: 'Deze release is ingetrokken',
    error_release_not_bundled: 'Deze versie zit niet in deze build van Rox',
    error_platform_unsupported: 'Niet ondersteund op dit apparaat',
    error_rox_too_old: 'Vereist een nieuwere versie van Rox',
    error_has_dependents: 'Andere extensies zijn hiervan afhankelijk',
    error_no_previous_version: 'Er is geen vorige versie om te herstellen',
    error_operation_in_progress:
      'Er loopt al een andere wijziging. Probeer het zo opnieuw.',
    error_not_installed: 'Niet geïnstalleerd in dit profiel',
    error_unknown_package: 'Onbekende extensie',
    error_activation_failed: 'De extensie kon niet starten',
    error_health_check_failed: 'De gezondheidscontrole is mislukt',
    error_restore_failed: 'De vorige versie kon niet worden hersteld',
    error_idempotency_key_reused:
      'Dit verzoek is al gebruikt voor een andere wijziging',
    error_unreachable: 'Geen antwoord van Rox',
    error_invalid_response: 'Onverwacht antwoord van Rox',
    error_unknown: 'Er is iets misgegaan',
  },
} as const;
