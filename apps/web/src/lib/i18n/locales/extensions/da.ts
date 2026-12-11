// Localized extension namespaces for `da` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Udvidelser',
  persistListFilters: 'Bevar listefiltre',
  persistListFiltersDescription:
    'Behold listefiltre og den senest valgte fane efter genindlæsning på denne enhed.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Diagram over {{series}}',
    choiceReadOnly: 'Svar i dit eget svar.',
    choiceSend: 'Send',
    choiceSending: 'Sender…',
    choiceSent: 'Sendt',
    choiceTooLate: 'Agenten venter ikke længere på dette svar.',
    choiceFailed: 'Kunne ikke sendes. Prøv igen.',
    textVersionShow: 'Vis tekstversion',
    textVersionHide: 'Skjul tekstversion',
  },
  extActionReview: {
    card_name: 'Handlingsgennemgang',
    card_summary: 'Risikovurdering fra en model før et værktøjskald.',
    card_description:
      'Før en agent kører et værktøj, sammenligner en model kaldet med din anmodning og vurderer risikoen. Et risikabelt kald afventer din bekræftelse. Værtens politik afgør altid udfaldet: en positiv anbefaling låser aldrig op for en forbudt handling.',
    help_overview:
      'Hver gennemgang foretager én ekstra modelforespørgsel. Værtsregler har altid forrang for gennemgangen: en forbudt skrivning forbliver blokeret, selvom modellen anbefaler at tillade den.',
    listing_task: 'Gennemgå risikable værktøjskald før udførelse',
    listing_example:
      'Tilbagehold risikable skrivninger til ejergodkendelse, mens værtspolitikkens afvisninger aldrig kan omgås.',
    listing_cap_advise:
      'Vejledende risikoklassificering (lav, mellem, høj) før værktøjskørsel',
    listing_cap_hold:
      'Valgfri tilbageholdelse gør risikable kald til ejergodkendelse',
    listing_cap_host_wins:
      'Værtspolitik vinder altid: modelgodkendelse omgår aldrig en værtsafvisning',
    listing_first_run: 'Åbn panelet Handlingsgennemgang',
    kw_review: 'gennemgang',
    kw_safety: 'sikkerhed',
    kw_approval: 'godkendelse',
    tool_review_status_title: 'Status for handlingsgennemgang',
    panel_review: 'Handlingsgennemgang',
    panel_settings: 'Handlingsgennemgang',
    perm_sessions_read_reason:
      'Gennemse afventende værktøjskald og sessionskontekst til risikovurdering.',
    perm_model_call_reason:
      'Bed en model om en vejledende risikovurdering før værktøjskørsel.',
    setting_mode_label: 'Hvad der skal ske ved et risikabelt kald',
    setting_mode_help:
      'Vælg, om en afvisningsanbefaling blot viser en bemærkning eller tilbageholder kaldet til bekræftelse.',
    setting_mode_recommend: 'Vis kun anbefaling',
    setting_mode_hold: 'Vis anbefaling og spørg mig',
    'setting_reviewed-tools_label': 'Værktøjer til gennemgang',
    'setting_reviewed-tools_help':
      'Begræns gennemgang til skrive-/eksterne kald, eller gennemgå alle værktøjskald.',
    'setting_reviewed-tools_write': 'Kun skrive- og eksterne værktøjer',
    'setting_reviewed-tools_all': 'Alle værktøjskald',
    'setting_fail-closed_label': 'Spørg ejer, hvis gennemgangen fejler',
    'setting_fail-closed_help':
      'Når aktiveret, tilbageholder fejlbehæftede svar eller timeout fra gennemgangen kaldet til ejergodkendelse.',
    ui_no_reviews: 'Ingen gennemgåede værktøjskald i denne session endnu.',
    ui_host_wins_note:
      'Værtens sikkerhedsregler gælder altid. En modeltilladelse låser aldrig op for en forbudt handling.',
    ui_effective_run: 'Tilladt',
    ui_effective_prompt: 'Tilbageholdt til bekræftelse',
    ui_effective_refuse: 'Blokeret af værtspolitik',
    aria_review_card: 'Oversigt over vurdering fra handlingsgennemgang',
    aria_review_panel: 'Sidepanel for handlingsgennemgang',
    aria_settings_page: 'Indstillinger for handlingsgennemgang',
    diag_sessions_read_missing: 'Tilladelsen sessions.read er tilbagekaldt.',
    diag_model_call_missing:
      'Tilladelsen model.call er tilbagekaldt; handlingsgennemgang kan ikke vurdere kald.',
    error_failed:
      'Gennemgangen blev ikke færdig. Kaldet afventer din bekræftelse.',
    error_denied: 'Gennemgangen frarådede dette kald: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Aktivitetstavle',
    card_summary:
      'Igangværende arbejde på tværs af projekter med eksekveringsstatus, fuldførelse og dataaktualitet.',
    card_description:
      'Se agentarbejde på tværs af dine projekter på én tavle. Hvert kort viser sessionsstatus, kørselsmiljøets tilstand, punkter der kræver opmærksomhed og resultater. Når datakilden falder ud, viser kortene tydeligt, hvornår de senest blev bekræftet, uden falsk succes.',
    help_overview:
      'Et forældet kort viser den senest bekræftede tilstand før kildeudfald. Genoprettelse af forbindelsen afstemmer hver session uden dubletter.',
    listing_first_run: 'Åbn aktivitetstavle',
    panel_board: 'Aktivitetstavle',
    panel_session_board: 'Sessionsaktivitet',
    panel_settings: 'Aktivitetstavle',
    action_dismiss_attention: 'Afvis opmærksomhedsmeddelelse',
    command_open_board: 'Åbn aktivitetstavle',
    keyword_board: 'tavle',
    keyword_status: 'status',
    tool_show_title: 'Vis øjebliksbillede af aktivitetstavle',
    perm_sessions_read_reason:
      'Læs tilstand og fuldførelsesresultater for sessioner, du kan se.',
    perm_tasks_read_reason:
      'Læs tilknyttede opgaver og projektgrupperinger for aktive sessioner.',
    perm_profile_read_reason:
      'Læs kørselsmiljøets tilstand for eksekverere i din profil.',
    'setting_stale-after-seconds_label':
      'Markér data som forældede efter (sekunder)',
    'setting_stale-after-seconds_help':
      'Sekunder uden kildebekræftelse, før kort vises som forældede (15 til 900).',
    'setting_group-by_label': 'Gruppér efter',
    'setting_group-by_project': 'Projekt',
    'setting_group-by_executor': 'Eksekverer',
    'setting_group-by_status': 'Status',
    'setting_recent-completed-limit_label': 'Nyligt fuldførte kort',
    'setting_show-offline-executors_label': 'Vis offline-eksekverere på kort',
    column_working: 'Arbejder',
    column_attention: 'Kræver opmærksomhed',
    column_completed: 'Fuldført',
    column_failed: 'Mislykkedes',
    freshness_live: 'Live',
    freshness_stale: 'Forældet siden {{time}}',
    freshness_recovering: 'Opdaterer',
    executor_connected: 'Forbundet',
    executor_offline: 'Offline',
    executor_reconnecting: 'Genopretter forbindelse',
    ui_empty: 'Ingen aktive eller nylige agentsessioner.',
    error_source_lost:
      'Forbindelsen blev afbrudt. Viser senest bekræftede tilstand.',
    error_permission_denied:
      'Udvidelsen har ikke tilladelse til at læse sessioner.',
  },
  extAgentBrowser: {
    card_name: 'Agentbrowser',
    card_summary:
      'Lad en agent styre en isoleret browser og vise en liveforhåndsvisning i samtalen.',
    card_description:
      'Agenten åbner en isoleret browser på et kørselsmiljø efter dit valg, udfører sidehandlinger, tager skærmbilleder og viser et liveforhåndsvisningskort. Du kan overtage eller tilbagekalde kontrollen når som helst. Sessioner lukkes efter 30 minutters inaktivitet.',
    help_overview:
      'Bed agenten om at åbne en tilladt side. Et liveforhåndsvisningskort vises i samtalen med handlingerne Overtag og Tilbagekald kontrol.',
    listing_first_run: 'Tilbagekald alle aktive browsersessioner',
    tool_open_title: 'Åbn isoleret browser',
    tool_run_title: 'Kør browserhandling',
    tool_preview_title: 'Optag forhåndsvisningsbillede',
    tool_close_title: 'Luk browsersession',
    action_revoke: 'Tilbagekald kontrol',
    action_take_over: 'Overtag',
    command_revoke_all: 'Tilbagekald al browserkontrol',
    panel_settings: 'Agentbrowser',
    adapter_browser_host: 'Eksekverer til isoleret browser',
    perm_sessions_read_reason:
      'Bind hver browsersession til den ejende agentsession.',
    perm_computer_control_reason:
      'Start og styr en isoleret browser på det valgte kørselsmiljø.',
    perm_process_launch_reason:
      'Start den isolerede Chromium-proces på det valgte kørselsmiljø.',
    perm_network_connect_reason: 'Åbn kun de værter, du tillader.',
    perm_files_write_reason:
      'Gem midlertidige skærmbilleder, indtil browsersessionen lukkes.',
    setting_allowed_hosts_label: 'Tilladte værter',
    setting_allowed_hosts_help:
      'Kommaseparerede værtsnavne, som browseren må besøge (for eksempel 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Inaktivitetstimeout (minutter)',
    setting_run_timeout_label: 'Handlingstimeout (sekunder)',
    setting_preview_enabled_label: 'Vis liveforhåndsvisningsbilleder i chatten',
    state_live: 'Live',
    state_ended: 'Afsluttet',
    state_revoked: 'Tilbagekaldt',
    state_unavailable: 'Utilgængelig',
    ui_frame_sequence: 'Billede #{{seq}}',
    ui_no_frame: 'Forhåndsvisningsbillede utilgængeligt',
    ui_revoked_notice:
      'Kontrollen blev tilbagekaldt. Ingen yderligere browserhandlinger køres.',
    ui_takeover_notice: 'Du overtog denne browsersession.',
    diag_missing_control: 'Tilladelse til browserkontrol er ikke givet.',
    diag_missing_hosts: 'Ingen tilladte værter er konfigureret.',
    error_control_revoked:
      'Kontrollen blev tilbagekaldt. Åbn en ny session for at fortsætte.',
    error_host_not_allowed: 'Denne vært står ikke på den tilladte liste.',
    error_browser_missing:
      'Der blev ikke fundet nogen Chromium-browser på dette kørselsmiljø.',
    error_session_not_owned:
      'Denne browsersession tilhører en anden agentsession.',
  },
  extAgentGraph: {
    card_name: 'Agentgraf',
    card_summary:
      'Livekort over opgaver, sessioner, værktøjskald og underagenter.',
    card_description:
      'Viser liveforbindelser mellem opgaver, sessioner, værktøjskald og underagenter. Åbn en knude for at hoppe direkte til dens kilde. Sessioner og grene, du ikke kan åbne, vises aldrig.',
    help_overview:
      'Åbn Agentgraf ved siden af en opgave eller session for at følge live underagenter og værktøjskørsler. Klik på en knude for at se detaljer og hoppe til dens kilde.',
    listing_task:
      'Følg i realtid, hvordan opgaver, agentsessioner, værktøjskald og underagenter hænger sammen.',
    listing_example:
      'Åbn en opgavekørsel for at se dens session, værktøjskald og delegerede underagentkørsler i ét træ.',
    listing_first_run: 'Åbn Agentgraf',
    cap_live_graph:
      'Livegraf over opgaver, sessioner, værktøjskald og underagenter',
    cap_jump_source: 'Hop fra enhver knude til dens kildesession eller opgave',
    cap_visibility_filter:
      'Streng synlighedsfiltrering for private sessioner og grene',
    keyword_graph: 'graf',
    keyword_subagents: 'underagenter',
    keyword_lineage: 'afstamning',
    panel_graph: 'Agentgraf',
    panel_overview: 'Oversigt over Agentgraf',
    panel_settings: 'Agentgraf',
    action_open_graph: 'Åbn i Agentgraf',
    action_open_source: 'Åbn kilde',
    command_open_graph: 'Åbn Agentgraf',
    perm_sessions_read_reason:
      'Læs synlige sessioner, værktøjskald og underagenter for at tegne grafen.',
    perm_tasks_read_reason: 'Vis, hvilken opgave der startede en session.',
    'setting_window-hours_label': 'Oversigtsvindue (timer)',
    'setting_window-hours_help':
      'Hvor mange timers seneste sessioner der skal medtages i oversigten (1 til 168).',
    'setting_max-sessions_label': 'Sessioner i oversigten',
    'setting_max-sessions_help':
      'Maksimalt antal sessioner vist i oversigtsgrafen (1 til 100).',
    'setting_turns-per-session_label': 'Ture pr. session',
    'setting_turns-per-session_help':
      'Hvor mange seneste ture der skal vises pr. session (1 til 20).',
    'setting_color-by_label': 'Farv efter',
    'setting_color-by_help':
      'Vælg, om knuder skal farves efter type eller livestatus.',
    'setting_color-by_type': 'Knudetype',
    'setting_color-by_status': 'Livestatus',
    kind_task: 'Opgave',
    kind_session: 'Session',
    kind_turn: 'Tur',
    kind_tool: 'Værktøjskald',
    kind_subagent: 'Underagent',
    kind_more: 'Tidligere trin',
    status_running: 'Kører',
    status_waiting: 'Venter',
    status_queued: 'I kø',
    status_done: 'Færdig',
    status_failed: 'Mislykkedes',
    status_cancelled: 'Annulleret',
    status_idle: 'Inaktiv',
    ui_empty: 'Ingen synlig agentaktivitet endnu.',
    ui_filter_all: 'Alle knuder',
    ui_filter_active: 'Kun aktive',
    ui_zoom_in: 'Zoom ind',
    ui_zoom_out: 'Zoom ud',
    ui_node_count: '{{count}} knuder',
    ui_earlier_steps: 'Tidligere trin: +{{count}}',
    ui_click_to_show: 'Klik for at udvide',
    state_truncated: 'Grafen er afkortet (knudegrænse: {{count}}).',
    help_collapsed:
      'Afsluttede ture starter sammenfoldet. Udvid en knude for at gennemse dens trin.',
    error_no_permission: 'Grafen kræver tilladelse til at læse agentsessioner.',
    error_no_task_permission: 'Grafen kræver tilladelse til at læse opgaver.',
    error_load_failed: 'Grafen kunne ikke åbne kilden. Prøv igen.',
    error_source_unavailable: 'Kildeobjektet er utilgængeligt.',
    aria_graph_region: 'Agentgraf-panel',
    aria_graph_canvas: 'Agentgraf-diagram',
    aria_toggle_active: 'Slå filter for aktive knuder til eller fra',
    aria_toggle_color: 'Skift knudernes farvetilstand',
    aria_zoom_in: 'Zoom ind i grafen',
    aria_zoom_out: 'Zoom ud af grafen',
    aria_select_node: 'Gennemse knuden {{label}}',
    aria_node_details: 'Detaljer for valgt knude',
    aria_open_source: 'Åbn kildeobjekt',
    aria_settings_region: 'Indstillinger for Agentgraf',
  },
  extAgentSessionInspector: {
    card_name: 'Inspektør',
    card_summary:
      'Sessionsstatistik og diagnostik med streng sløring af hemmeligheder.',
    card_description:
      'Viser, hvad Rox har registreret for en agentsession: hændelser grupperet efter tur og trin, fejlplacering efter hændelse samt statistik pr. tur for tokens, cache, latenstid, modeltid og værktøjstid. Hemmeligheder skjules i brugergrænsefladen og ved eksport. Fremmede sessioner forbliver utilgængelige.',
    help_overview:
      'Åbn Inspektør ved siden af enhver agentsession, du har adgang til. Skift mellem Hændelser og Statistik, filtrér efter hændelsestype for at finde fejl, eller eksportér sløret diagnostik-JSON.',
    listing_task:
      'Diagnosticér fejl og gennemse token- og latenstidsstatistik pr. tur for en agentsession.',
    listing_example:
      'Filtrér en session med 3 ture efter "tool" for at finde et mislykket kald og gennemse dets tur- og trinhistorik.',
    listing_first_run: 'Åbn Inspektør',
    cap_events_log:
      'Hændelser grupperet efter tur og trin med typefilter og fejlfinder',
    cap_statistics:
      'Statistik pr. tur: tokens, cache-træfrate, latenstid til første token samt model- og værktøjstid',
    cap_redacted_export:
      'Flerlags-sløring af hemmeligheder i brugergrænseflade og JSON-diagnostikeksport',
    keyword_inspector: 'inspektør',
    keyword_diagnostics: 'diagnostik',
    keyword_statistics: 'statistik',
    panel_inspector: 'Inspektør',
    panel_settings: 'Inspektør',
    action_open_inspector: 'Åbn i Inspektør',
    action_export: 'Eksportér diagnostik',
    action_locate_failure: 'Find fejl',
    command_export_diagnostics: 'Eksportér sessionsdiagnostik',
    tool_inspect_session_title: 'Gennemse sessionsdiagnostik',
    perm_sessions_read_reason:
      'Vis slørede hændelser og statistik for sessioner, du allerede kan åbne.',
    'setting_default-view_label': 'Standardfane',
    'setting_default-view_help':
      'Vælg, om Inspektør åbner på Hændelser eller Statistik.',
    'setting_extra-redaction-patterns_label': 'Ekstra sløringsmønstre',
    'setting_extra-redaction-patterns_help':
      'Supplerende regex-mønstre anvendt oven i værtens sløringsregler; kan ikke deaktivere indbyggede regler.',
    view_events: 'Hændelser',
    view_statistics: 'Statistik',
    filter_type: 'Filtrér efter type',
    filter_failures_only: 'Kun fejl',
    status_ok: 'OK',
    status_running: 'Kører',
    status_failed: 'Mislykkedes',
    status_cancelled: 'Annulleret',
    ui_turn_step: 'Tur {{turn}} · Trin {{step}}',
    ui_ancestry: 'Tur {{turn}} / Trin {{step}}',
    ui_open_session_first:
      'Åbn en agentsession for at gennemse dens hændelser og statistik.',
    ui_no_events: 'Ingen matchende hændelser registreret for denne session.',
    col_turn: 'Tur',
    col_steps: 'Trin',
    col_tokens: 'Tokens',
    col_cache: 'Cache',
    col_first_token: 'Første token',
    col_model_ms: 'Model',
    col_tool_ms: 'Værktøjer',
    col_errors: 'Fejl',
    toast_export_ready:
      'Åbn Inspektør på en session for at downloade sløret diagnostik-JSON.',
    redacted: '[skjult]',
    help_redaction:
      'Hemmeligheder, headere, rå værktøjsargumenter og metadata skjules i visningen og ved eksport.',
    error_no_access: 'Du har ikke adgang til denne session.',
    error_no_permission:
      'Inspektør kræver tilladelse til at læse agentsessioner.',
    aria_inspector_region: 'Sessionsinspektør-panel',
    aria_settings_region: 'Indstillinger for sessionsinspektør',
    aria_view_tabs: 'Inspektørvisninger',
    aria_tab_events: 'Vis sessionshændelser',
    aria_tab_statistics: 'Vis sessionsstatistik',
    aria_locate_failure: 'Hop til første fejlbehæftede hændelse',
    aria_export_diagnostics: 'Eksportér sløret diagnostik-JSON',
    aria_failures_only: 'Vis kun fejlbehæftede hændelser',
    aria_select_event: 'Vælg hændelsen {{type}} ved tur {{turn}} trin {{step}}',
    aria_event_detail: 'Detaljer og oprindelse for valgt hændelse',
    aria_stats_table: 'Sessionsstatistik pr. tur',
  },
  extAgentTerminals: {
    card_name: 'Agentterminaler',
    card_summary: 'Følg agentens terminaler og overtag kontrollen.',
    card_description:
      'Giver agenten terminaler, der forbliver åbne mellem værktøjskald og vises som faner ved siden af sessionen. Du kan følge outputtet, overtage kontrollen og stoppe kommandoen. Andre profiler kan ikke se strømmen.',
    help_passwords:
      'Lad aldrig agenten indtaste adgangskoder. Indtast dem selv.',
    listing_first_run: 'Åbn agentterminaler',
    panel_terminals: 'Agentterminaler',
    panel_settings: 'Indstillinger for agentterminaler',
    action_take_over: 'Overtag kontrol',
    action_stop: 'Stop',
    adapter_terminal: 'PTY-eksekveringsadapter til agentterminal',
    tool_open_title: 'Åbn terminal',
    tool_send_title: 'Send til terminal',
    tool_read_title: 'Læs terminaloutput',
    tool_signal_title: 'Send signal til terminal',
    tool_close_title: 'Luk terminal',
    tool_list_title: 'Vis terminaler',
    perm_sessions_read_reason:
      'Tilknyt terminaler til den aktive session og dens ejerprofil.',
    perm_process_launch_reason: 'Start en shell på sessionens maskine.',
    'setting_max-agent-terminals_label': 'Maks. åbne terminaler',
    'setting_max-read-bytes_label': 'Maks. læsebuffer (bytes)',
    'setting_idle-silence-ms_label': 'Stilhedsvindue ved inaktivitet (ms)',
    'setting_timeout-ms_label': 'Ventetimeout for kommando (ms)',
    setting_cols_label: 'Terminalkolonner',
    setting_rows_label: 'Terminalrækker',
    badge_agent_control: 'Agentkontrol',
    badge_user_control: 'Brugerkontrol',
    label_terminal_output: 'Terminaloutput',
    state_no_terminals: 'Ingen aktive terminaler for denne session.',
    toast_stopped: 'Terminal stoppet.',
    error_taken_over: 'Du styrer denne terminal. Agenten kan kun læse den.',
    error_limit: 'Terminalgrænsen er nået. Luk en først.',
    error_not_found: 'Terminal ikke fundet.',
  },
  extAgentTraces: {
    card_name: 'Agentsporinger',
    card_summary:
      'Tidslinje over værktøjskald, ventetider, fejl og underagenter med fjernelse af hemmeligheder.',
    card_description:
      'Se, hvor en agent bruger tid i hver tur: værktøjskald, venten på dig, fejl og underagenter. Filtrér spans, udpeg det længste overlappende kald, sammenlign ture og eksportér sløret OTLP JSON eller HTML.',
    help_overview:
      'Åbn panelet Sporing på enhver synlig agentsession for at gennemse fasetotaler, finde det langsomste overlappende kald og eksportere rensede tidslinjer.',
    listing_task:
      'Undersøg, hvor en agenttur brugte tid på tværs af værktøjer, ventetider, fejl og underagenter.',
    listing_example:
      'Find det langsomste af tre overlappende værktøjskald, og eksportér et sløret sporingsøjebliksbillede.',
    listing_first_run: 'Åbn Agentsporinger',
    cap_waterfall: 'Tur-vandfaldsdiagram med faseopdeling og intervalforening',
    cap_slowest_call: 'Automatisk fremhævning af det længste overlappende kald',
    cap_redacted_export:
      'Rensning af hemmeligheder i brugergrænseflade samt OTLP JSON- og HTML-eksport',
    keyword_traces: 'sporinger',
    keyword_waterfall: 'vandfald',
    keyword_otlp: 'otlp',
    panel_trace: 'Sporing',
    panel_overview: 'Sporinger',
    panel_settings: 'Agentsporinger',
    action_trace_session: 'Spor denne session',
    action_export_otlp: 'Eksportér OTLP JSON',
    action_export_html: 'Eksportér HTML-øjebliksbillede',
    command_open_traces: 'Åbn Agentsporinger',
    tool_agent_traces_title: 'Gennemse agentsporinger',
    perm_sessions_read_reason:
      'Læs den slørede logprojektion for sessioner, du kan åbne, for at opbygge tidslinjen.',
    perm_network_connect_reason:
      'Valgfrit: send slørede OTLP-sporinger til en opsamlervært, du konfigurerer.',
    'setting_redaction-patterns_label': 'Ekstra sløringsmønstre',
    'setting_redaction-patterns_help':
      'Komma- eller linjeskiftsseparerede regex-mønstre tilføjet oven i indbyggede hemmelighedsregler.',
    'setting_export-includes-arguments_label':
      'Medtag slørede argumenter i eksport',
    'setting_export-includes-arguments_help':
      'Slået fra som standard. Selv når slået til, erstattes alle registrerede hemmeligheder med [redacted].',
    'setting_otlp-endpoint_label': 'OTLP/HTTP-sporingsslutpunkt',
    'setting_otlp-endpoint_help':
      'Valgfri opsamler-URL til automatisk eksport af ture.',
    'setting_auto-export_label': 'Eksportér automatisk afsluttede ture',
    'setting_auto-export_help':
      'Slået fra som standard. Kræver den valgfri tilladelse network.connect.',
    phase_waiting: 'Venter på dig',
    phase_startup: 'Starter',
    phase_compaction: 'Komprimering',
    phase_tools: 'Værktøjer',
    phase_subagents: 'Underagenter',
    phase_writing: 'Skriver',
    phase_thinking: 'Tænker',
    phase_model: 'Model',
    filter_all: 'Alle',
    filter_tools: 'Værktøjer',
    filter_subagents: 'Underagenter',
    filter_waits: 'Ventetider',
    filter_errors: 'Fejl',
    label_slowest: 'Langsomste kald',
    ui_turn_label: 'Tur #{{index}}',
    ui_compare_none: 'Ingen sammenligning',
    ui_compare_heading: 'Tursammenligning',
    ui_filter_placeholder: 'Filtrér spans…',
    ui_open_session_first: 'Åbn en agentsession for at gennemse dens sporing.',
    ui_no_turns: 'Ingen registrerede ture for denne session endnu.',
    ui_timing_unavailable:
      'Genafspillet historik fundet: tidsmålinger pr. span kan være omtrentlige.',
    help_redaction:
      'Visninger og eksport erstatter nøgler, tokens og adgangskoder med [redacted].',
    error_no_permission:
      'Agentsporinger kræver tilladelse til at læse agentsessioner.',
    error_no_turn: 'Denne session har ingen sådan tur.',
    error_export_blocked:
      'Automatisk eksport kræver den valgfri tilladelse network.connect.',
    error_collector_failed: 'OTLP-opsamleren accepterede ikke sporingen.',
    aria_traces_region: 'Agentsporinger-panel',
    aria_overview_region: 'Oversigt over agentsporinger',
    aria_settings_region: 'Indstillinger for agentsporinger',
    aria_select_turn: 'Vælg tur',
    aria_compare_turn: 'Vælg tur til sammenligning',
    aria_filter_query: 'Filtrér spans efter tekst',
    aria_filter_kind: 'Filtrér spans efter kategori',
    aria_export_otlp: 'Eksportér sløret OTLP JSON',
    aria_export_html: 'Eksportér sløret HTML-øjebliksbillede',
  },
  extCatalogSources: {
    card_name: 'Katalogkilder',
    card_summary:
      'Importér signerede eksterne udvidelsesindeks til kuratorens kladdekø.',
    card_description:
      'Tilføjer signerede tredjepartsindekskilder til udvidelser for kuratorer. Hver verificeret post lægges udelukkende som kladde til kuratorgennemgang — intet udgives automatisk eller kan installeres direkte. Hvis denne udvidelse deaktiveres, fungerer den primære Rox Marketplace fortsat.',
    help_overview:
      'Konfigurér hver kilde-URL med dens fastgjorte offentlige Ed25519-nøgle. Ugyldige eller manglende signaturer afvises, før en kladde oprettes.',
    listing_first_run: 'Åbn kuratorens kladdekø',
    panel_settings: 'Katalogkilder',
    panel_drafts: 'Kuratorkladder (eksterne)',
    command_import: 'Importér signeret indeks til kuratorkladder',
    tool_read_title: 'Vis katalogkilder og kladder',
    perm_network_connect_reason:
      'Download den signerede indeksfil og dens tilhørende fritstående Ed25519-signatur.',
    perm_profile_read_reason:
      'Læs konfigurerede eksterne katalogkilder og klargjorte kladder.',
    perm_profile_write_reason:
      'Gem definitioner for eksterne katalogkilder og fastgjorte offentlige nøgler.',
    perm_catalog_propose_reason:
      'Indsend verificerede eksterne udvidelsesposter som kuratorkladder uden at udgive eller installere dem.',
    setting_sources_label: 'Signerede indekskilder',
    setting_sources_help:
      "Liste over HTTPS-indeks-URL'er parret med fastgjorte offentlige Ed25519-nøgler.",
    setting_max_bytes_label: 'Maksimal indeksstørrelse (bytes)',
    setting_timeout_label: 'Timeout for hentning (ms)',
    ui_draft_badge: 'Kladde (kræver kuratorgennemgang)',
    ui_no_drafts: 'Ingen kladder fra eksterne indeks klargjort endnu',
    ui_source_hash: 'Indholdshash: {{hash}}',
    ui_import_requested:
      'Import af signeret indeks er klargjort i kuratorkladder',
    error_signature_invalid:
      'Indekssignaturen matcher ikke den fastgjorte nøgle. Intet blev importeret.',
    error_signature_missing:
      'Indekset har ingen fritstående signatur. Intet blev importeret.',
    error_not_curator: 'Kun en kurator kan importere et eksternt indeks.',
    error_fetch_failed: 'Indekset kunne ikke downloades.',
    error_too_large: 'Indekset overskrider den maksimalt tilladte størrelse.',
    diag_no_network:
      'Netværkstilladelse er ikke givet; import af eksterne indeks er deaktiveret.',
    diag_invalid_source_url:
      "En eller flere konfigurerede kilde-URL'er er ikke gyldige HTTPS-slutpunkter.",
  },
  extChatStyling: {
    card_name: 'Samtalestil',
    card_summary:
      'Vendbar stil til beskeder, skrivefelt og aktivitet med Rox-designtokens i lyst og mørkt tema.',
    card_description:
      'Tilbyder alternativ stil til brugerbeskeder, skrivefeltet, værktøjsrækker og arbejdsindikatorer bygget udelukkende på semantiske Rox-designtokens. Fungerer i både lyst og mørkt tema, bevarer kladdeinput og fokus ved skift og gendanner straks standardudseendet, når udvidelsen deaktiveres.',
    help_overview:
      'Animationer slås automatisk fra, når dit system beder om reduceret bevægelse. Deaktivering gendanner standardstilen uden efterladte attributter.',
    listing_first_run: 'Forhåndsvis Samtalestil',
    panel_style_preview: 'Forhåndsvisning af Samtalestil',
    panel_settings: 'Samtalestil',
    command_toggle_styling: 'Slå samtalestil til eller fra',
    'setting_user-bubbles_label': 'Bobler til brugerbeskeder',
    setting_composer_label: 'Skrivefeltstil',
    setting_composer_default: 'Standard',
    setting_composer_raised: 'Hævet',
    'setting_tool-rows_label': 'Værktøjskaldsrækker',
    'setting_tool-rows_surface': 'Udfyldt flade',
    'setting_tool-rows_outline': 'Kontur',
    'setting_tool-rows_plain': 'Enkel',
    'setting_compact-work-rows_label': 'Kompakte arbejdsrækker',
    'setting_work-indicator_label': 'Arbejdsindikator',
    'setting_work-indicator_rox': 'Standard',
    'setting_work-indicator_grid': 'Gitter',
    'setting_work-indicator_dots': 'Prikker',
    'setting_label-shimmer_label': 'Glimt på aktive arbejdsetiketter',
    'setting_code-chips_label': 'Indrammede inline-kodechips',
    ui_preview_user_msg: 'Forhåndsvisning af kladdebesked',
    ui_preview_tool_row: 'Kører tjek på arbejdsområde',
    error_variant_invalid:
      'Ugyldig stilvariant afvist; standardudseendet for samtaler beholdes.',
    diag_variant_unmounted:
      'Samtalestil er aktiveret, men der er i øjeblikket ikke tilknyttet nogen chatrod.',
  },
  extComputerControl: {
    card_name: 'Computerstyring',
    card_summary:
      'Lad en agent arbejde i ét vindue, du vælger på macOS eller Windows.',
    card_description:
      'Agenten kan kun se og betjene det vindue, du vælger. Adgangskoder, loginskærme, tilladelsesdialoger og alle andre vinduer er uden for rækkevidde. Tilbagekaldelse af adgang stopper øjeblikkeligt al input.',
    tool_act_title: 'Betjen valgt vindue',
    adapter_desktop_title: 'Adapter til skrivebordsvinduesstyring',
    panel_settings: 'Computerstyring',
    perm_computer_control_reason:
      'Observér og send kun klik eller tastetryk til det ene vindue, du vælger.',
    perm_sessions_read_reason:
      'Bind vinduesadgange til den aktive agentsession.',
    perm_process_launch_reason:
      'Start det signerede Rox-skrivebordshjælpeprogram på macOS eller Windows.',
    setting_system_input_label:
      'Tillad anmodninger om at bruge systemets mus og tastatur',
    setting_lease_label: 'Adgang udløber efter (minutter)',
    setting_max_hold_label: 'Maksimal varighed for musehold (ms)',
    setting_protected_apps_label:
      'Ekstra apps, som agenten aldrig må røre (kommasepareret)',
    setting_screenshot_edge_label: 'Maksimal langside på skærmbillede (px)',
    picker_title: 'Vælg et vindue til agenten',
    picker_empty: 'Intet vindue kan deles lige nu.',
    action_grant_window: 'Del valgt vindue',
    action_revoke: 'Tilbagekald adgang',
    action_stop: 'Stop computerstyring',
    status_ready: 'Klar til valg af vindue',
    error_protected_surface: 'Dette vindue er beskyttet og kan ikke styres.',
    error_window_not_selected:
      'Agenten kan kun arbejde i det vindue, du har valgt.',
    error_secure_field_focused:
      'Input er sat på pause, mens et adgangskodefelt er aktivt.',
    error_lease_revoked: 'Adgangen blev tilbagekaldt. Vælg vinduet igen.',
    error_lease_expired: 'Adgangen udløb. Vælg vinduet igen.',
    error_session_locked: 'Skærmen er låst. Computerstyring er sat på pause.',
    error_helper_unavailable:
      'Hjælpeprogrammet kører ikke. Åbn udvidelsens indstillinger.',
    error_os_permission_missing:
      'Giv Rox-hjælpeprogrammet tilladelse til Tilgængelighed og Skærmoptagelse i systemindstillingerne.',
    error_unsupported_platform:
      'Computerstyring fungerer kun på macOS- og Windows-skrivebord.',
    help_undo:
      'Input, der allerede er sendt, kan ikke fortrydes. Tjek vinduet før næste trin.',
  },
  extConnectionsManager: {
    card_name: 'Forbindelser',
    card_summary: 'Administrér forbindelser og eksterne MCP-servere.',
    card_description:
      'Én side til dine tilknyttede apps og brugerdefinerede MCP-servere. Tilføj en server, test den, slå den til eller fra, og fjern den. En server, der er slået fra, giver ikke agenten nogen værktøjer.',
    help_overview:
      'Deaktivering af udvidelsen bevarer dine gemte MCP-servere under Indstillinger. Fjernelse af en server sletter dens OAuth-tilladelse.',
    listing_first_run: 'Tilføj en MCP-server',
    page_connections_title: 'Forbindelser',
    action_add: 'Tilføj MCP-server',
    action_test: 'Test forbindelse',
    action_enable: 'Aktivér',
    action_disable: 'Deaktivér',
    action_remove: 'Fjern',
    tool_probe_title: 'Test forbindelse til MCP-server',
    tool_invoke_title: 'Kald administreret MCP-værktøj',
    perm_connections_manage_reason:
      'Vis, tilføj, aktivér, deaktivér, test og fjern dine MCP-servere.',
    perm_sessions_read_reason: 'Opdatér forbindelsesstatus for åbne sessioner.',
    perm_network_connect_reason:
      'Tjek gemte servere, der passerer adressebeskyttelsen og organisationens tilladelsesliste.',
    setting_allowed_hosts_label: 'Tilladte serverværter',
    setting_allowed_hosts_help:
      'Kommaseparerede værtsmønstre (f.eks. mcp.example.com, *.example.com). Tom bruger kun Rox-adressebeskyttelsen.',
    setting_confirm_before_enable_label: 'Bekræft før aktivering af en server',
    form_name_label: 'Servernavn',
    form_url_label: 'Server-URL',
    status_enabled: 'Aktiveret',
    status_disabled: 'Deaktiveret',
    test_ok: 'Forbundet. Værktøjer: {{count}}',
    test_failed: 'Kunne ikke oprette forbindelse: {{reason}}',
    ui_empty: 'Ingen brugerdefinerede MCP-servere tilføjet endnu.',
    ui_server_added: 'Tilføjede serveren {{name}}.',
    error_host_not_allowed: 'Din organisation tillader ikke denne adresse.',
    error_name_taken: 'Der findes allerede en server med dette navn.',
    error_conflict: 'Listen er blevet ændret. Gennemse den, og prøv igen.',
    error_invalid_draft: 'Kontrollér servernavn, URL og headere.',
    confirm_enable:
      'Denne server vil modtage forespørgsler fra dine agenter. Vil du slå den til?',
    diag_missing_permission:
      'Giv tilladelsen connections.manage for at administrere MCP-servere.',
  },
  extConnectorDingtalk: {
    card_name: 'DingTalk-arbejdsdata',
    card_summary: 'Læs din DingTalk-tidsplan fra Rox via dws.',
    card_description:
      'Forbind den DingTalk-konto, som dws bruger på din computer. Agenten læser den tidsplan, din konto har adgang til. En afvist godkendelse stopper handlingen: Rox prøver ikke igen og starter ikke et nyt login. Rox installerer ikke dws.',
    tool_run_title: 'Læs DingTalk-tidsplan',
    adapter_cli_title: 'dws-udbyderadapter',
    setting_bin_dir_label: 'Mappe med dws',
    setting_allow_changes_label: 'Tillad ændringer',
    setting_timeout_label: 'Tidsgrænse for kommando (ms)',
    help_admin:
      'Din organisationsadministrator skal tillade CLI-adgang i DingTalk-udviklerkonsollen.',
    detail_connected_as: 'Logget ind som {{name}}, {{corp}}',
    account_title: 'DingTalk-konto',
    status_connected: 'Forbundet',
    status_disconnected: 'Ikke forbundet',
    status_checking: 'Tjekker',
    status_unavailable: 'Utilgængelig',
    action_connect: 'Forbind DingTalk',
    action_sign_out: 'Log ud',
    action_retry: 'Prøv igen',
    action_cancel: 'Annuller',
    action_open: 'Åbn godkendelsesside',
    sign_out_body:
      "Dette logger også CLI'en ud i din egen terminal på den computer.",
    perm_launch: 'Kør leverandørens CLI dws på den valgte computer.',
    perm_read: 'Læs data, som din konto har adgang til.',
    perm_write: 'Redigér data, efter du har givet tilladelse.',
    perm_connect: 'Log kontoen ind og ud.',
    help_shared:
      "CLI'en gemmer ét login pr. computer. Rox og din terminal deler det.",
    help_disable:
      'Hvis udvidelsen slås fra, fjernes dens værktøj, vejledning og kontosektion. Dine Rox-dokumenter og sessioner bevares.',
    error_cli_missing:
      'dws er ikke installeret på denne computer. Rox installerer den ikke. Installér den selv, eller angiv mappen i Indstillinger.',
    error_cli_not_executable:
      'dws blev fundet, men kan ikke køres. Kontrollér filrettighederne.',
    error_platform: 'DingTalk understøttes ikke på denne computerplatform.',
    error_no_runtime: 'Vælg først en computer til denne udvidelse.',
    error_signed_out:
      'DingTalk er ikke forbundet. Forbind den på udvidelsessiden.',
    error_unverified: 'DingTalk-login kunne ikke bekræftes. Prøv igen.',
    error_auth_denied:
      'Godkendelsen blev afvist. Intet blev skrevet, og der blev ikke startet et nyt login.',
    error_change_not_allowed:
      'Denne handling ændrer data. Ændringer er ikke tilladt for denne udvidelse.',
    error_command_failed: 'Kommandoen mislykkedes.',
    error_timeout: 'Kommandoen blev ikke færdig i tide.',
    error_output_too_large: 'Kommandoen returnerede mere end 1 MiB.',
    error_revoked: 'Adgangen blev tilbagekaldt. Kommandoen blev ikke kørt.',
  },
  extConnectorFeishu: {
    card_name: 'Feishu / Lark-dokumenter',
    card_summary: 'Læs og redigér Feishu-dokumenter fra Rox via lark-cli.',
    card_description:
      'Forbind den Feishu- eller Lark-konto, som lark-cli allerede bruger på din computer. Agenten åbner dokumenter, du har adgang til, og redigerer dem, når du tillader ændringer. Rox installerer ikke lark-cli.',
    tool_run_title: 'Kør Feishu-dokumenthandling',
    adapter_cli_title: 'lark-cli-udbyderadapter',
    setting_bin_dir_label: 'Mappe med lark-cli',
    setting_allow_changes_label: 'Tillad ændringer',
    setting_timeout_label: 'Tidsgrænse for kommando (ms)',
    settings_link_app: 'Tilknyt app',
    error_no_app:
      'Ingen Feishu-app er tilknyttet i lark-cli. Tilknyt en app først.',
    confirm_replace_app:
      'Tilknytning af en anden app erstatter den aktuelle lark-cli-konfiguration og dens logins.',
    account_title: 'Feishu-konto',
    status_connected: 'Forbundet',
    status_disconnected: 'Ikke forbundet',
    status_checking: 'Tjekker',
    status_unavailable: 'Utilgængelig',
    action_connect: 'Forbind Feishu',
    action_sign_out: 'Log ud',
    action_retry: 'Prøv igen',
    action_cancel: 'Annuller',
    action_open: 'Åbn godkendelsesside',
    sign_out_body:
      "Dette logger også CLI'en ud i din egen terminal på den computer.",
    perm_launch: 'Kør leverandørens CLI lark-cli på den valgte computer.',
    perm_read: 'Læs data, som din konto har adgang til.',
    perm_write: 'Redigér data, efter du har givet tilladelse.',
    perm_connect: 'Log kontoen ind og ud.',
    help_shared:
      "CLI'en gemmer ét login pr. computer. Rox og din terminal deler det.",
    help_disable:
      'Hvis udvidelsen slås fra, fjernes dens værktøj, vejledning og kontosektion. Dine Rox-dokumenter og sessioner bevares.',
    error_cli_missing:
      'lark-cli er ikke installeret på denne computer. Rox installerer den ikke. Installér den selv, eller angiv mappen i Indstillinger.',
    error_cli_not_executable:
      'lark-cli blev fundet, men kan ikke køres. Kontrollér filrettighederne.',
    error_platform: 'Feishu understøttes ikke på denne computerplatform.',
    error_no_runtime: 'Vælg først en computer til denne udvidelse.',
    error_signed_out:
      'Feishu er ikke forbundet. Forbind den på udvidelsessiden.',
    error_unverified: 'Feishu-login kunne ikke bekræftes. Prøv igen.',
    error_auth_denied:
      'Godkendelsen blev afvist. Intet blev skrevet, og der blev ikke startet et nyt login.',
    error_change_not_allowed:
      'Denne handling ændrer data. Ændringer er ikke tilladt for denne udvidelse.',
    error_command_failed: 'Kommandoen mislykkedes.',
    error_timeout: 'Kommandoen blev ikke færdig i tide.',
    error_output_too_large: 'Kommandoen returnerede mere end 1 MiB.',
    error_revoked: 'Adgangen blev tilbagekaldt. Kommandoen blev ikke kørt.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary: 'Se din Tencent Meeting-tidsplan i Rox via tmeet.',
    card_description:
      'Forbind den Tencent Meeting-konto, som tmeet bruger på din computer. Agenten viser dagens møder i din tidszone. Ændring af et møde kræver din særskilte tilladelse. Rox installerer ikke tmeet.',
    tool_run_title: 'Vis eller opdatér Tencent Meeting-tidsplan',
    adapter_cli_title: 'tmeet-udbyderadapter',
    setting_bin_dir_label: 'Mappe med tmeet',
    setting_allow_changes_label: 'Tillad ændringer',
    setting_timeout_label: 'Tidsgrænse for kommando (ms)',
    setting_time_zone_label: 'Tidszone til mødelister',
    detail_connected_as: 'Logget ind som {{name}}',
    help_tz: 'Tidspunkter vises i din Rox-profils tidszone.',
    account_title: 'Tencent Meeting-konto',
    status_connected: 'Forbundet',
    status_disconnected: 'Ikke forbundet',
    status_checking: 'Tjekker',
    status_unavailable: 'Utilgængelig',
    action_connect: 'Forbind Tencent Meeting',
    action_sign_out: 'Log ud',
    action_retry: 'Prøv igen',
    action_cancel: 'Annuller',
    action_open: 'Åbn godkendelsesside',
    sign_out_body:
      "Dette logger også CLI'en ud i din egen terminal på den computer.",
    perm_launch: 'Kør leverandørens CLI tmeet på den valgte computer.',
    perm_read: 'Læs data, som din konto har adgang til.',
    perm_write: 'Redigér data, efter du har givet tilladelse.',
    perm_connect: 'Log kontoen ind og ud.',
    help_shared:
      "CLI'en gemmer ét login pr. computer. Rox og din terminal deler det.",
    help_disable:
      'Hvis udvidelsen slås fra, fjernes dens værktøj, vejledning og kontosektion. Dine Rox-dokumenter og sessioner bevares.',
    error_cli_missing:
      'tmeet er ikke installeret på denne computer. Rox installerer den ikke. Installér den selv, eller angiv mappen i Indstillinger.',
    error_cli_not_executable:
      'tmeet blev fundet, men kan ikke køres. Kontrollér filrettighederne.',
    error_platform:
      'Tencent Meeting understøttes ikke på denne computerplatform.',
    error_no_runtime: 'Vælg først en computer til denne udvidelse.',
    error_signed_out:
      'Tencent Meeting er ikke forbundet. Forbind den på udvidelsessiden.',
    error_unverified: 'Tencent Meeting-login kunne ikke bekræftes. Prøv igen.',
    error_auth_denied:
      'Godkendelsen blev afvist. Intet blev skrevet, og der blev ikke startet et nyt login.',
    error_change_not_allowed:
      'Denne handling ændrer data. Ændringer er ikke tilladt for denne udvidelse.',
    error_command_failed: 'Kommandoen mislykkedes.',
    error_timeout: 'Kommandoen blev ikke færdig i tide.',
    error_output_too_large: 'Kommandoen returnerede mere end 1 MiB.',
    error_revoked: 'Adgangen blev tilbagekaldt. Kommandoen blev ikke kørt.',
  },
  extConnectorWecom: {
    card_name: 'WeCom-katalog',
    card_summary: 'Find kolleger i WeCom-kataloget fra Rox via wecom-cli.',
    card_description:
      'Forbind den WeCom-bot, som wecom-cli bruger på din computer. Agenten søger i kataloget efter navn og viser personens afdeling og titel. Rox installerer ikke wecom-cli.',
    tool_run_title: 'Søg i WeCom-kataloget',
    adapter_cli_title: 'wecom-cli-udbyderadapter',
    setting_bin_dir_label: 'Mappe med wecom-cli',
    setting_allow_changes_label: 'Tillad ændringer',
    setting_timeout_label: 'Tidsgrænse for kommando (ms)',
    help_no_revoke:
      'wecom-cli kan ikke tilbagekalde sin godkendelse. Afbrydelse blokerer straks alle kommandoer i Rox. CLI-login på computeren forbliver aktivt, indtil du selv fjerner det.',
    action_disconnect: 'Afbryd',
    action_change_bot: 'Skift bot',
    account_title: 'WeCom-konto',
    status_connected: 'Forbundet',
    status_disconnected: 'Ikke forbundet',
    status_checking: 'Tjekker',
    status_unavailable: 'Utilgængelig',
    action_connect: 'Forbind WeCom',
    action_sign_out: 'Log ud',
    action_retry: 'Prøv igen',
    action_cancel: 'Annuller',
    action_open: 'Åbn godkendelsesside',
    sign_out_body:
      "Dette logger også CLI'en ud i din egen terminal på den computer.",
    perm_launch: 'Kør leverandørens CLI wecom-cli på den valgte computer.',
    perm_read: 'Læs data, som din konto har adgang til.',
    perm_write: 'Redigér data, efter du har givet tilladelse.',
    perm_connect: 'Forbind og afbryd WeCom-kontoen.',
    help_shared:
      "CLI'en gemmer ét login pr. computer. Rox og din terminal deler det.",
    help_disable:
      'Hvis udvidelsen slås fra, fjernes dens værktøj, vejledning og kontosektion. Dine Rox-dokumenter og sessioner bevares.',
    error_cli_missing:
      'wecom-cli er ikke installeret på denne computer. Rox installerer den ikke. Installér den selv, eller angiv mappen i Indstillinger.',
    error_cli_not_executable:
      'wecom-cli blev fundet, men kan ikke køres. Kontrollér filrettighederne.',
    error_platform: 'WeCom understøttes ikke på denne computerplatform.',
    error_no_runtime: 'Vælg først en computer til denne udvidelse.',
    error_signed_out:
      'WeCom er ikke forbundet. Forbind den på udvidelsessiden.',
    error_unverified: 'WeCom-login kunne ikke bekræftes. Prøv igen.',
    error_auth_denied:
      'Godkendelsen blev afvist. Intet blev skrevet, og der blev ikke startet et nyt login.',
    error_change_not_allowed:
      'Denne handling ændrer data. Ændringer er ikke tilladt for denne udvidelse.',
    error_command_failed: 'Kommandoen mislykkedes.',
    error_timeout: 'Kommandoen blev ikke færdig i tide.',
    error_output_too_large: 'Kommandoen returnerede mere end 1 MiB.',
    error_revoked: 'Adgangen blev tilbagekaldt. Kommandoen blev ikke kørt.',
  },
  extControlPackage: {
    card_name: 'Kontrolpakke til accepttest',
    card_summary:
      'Ren testpakke med kommando, sidepanel og hændelseshåndterer til verificering af værtens udvidelsesmuligheder.',
    card_description:
      'Forbinder via den almindelige Rox Extension SDK uden specialtilfælde på værtssiden. Udeladt fra de 50 kuraterede katalogtilpasninger.',
    listing_task:
      'Verificér registrering af kommando, panel og hændelser, tilladelsestjek og ren nedlukning.',
    listing_example:
      'Kør kontrolping-kommandoen, gennemse sidepanelet, lever en hændelse to gange, og deaktivér pakken.',
    listing_first_run: 'Kør kontrolping',
    cap_command: 'Registrerer én handling i kommandopaletten',
    cap_panel: 'Viser ét sidepanel på dokumenter og opgaver',
    cap_event: 'Håndterer object.opened og notification.received idempotent',
    command_ping: 'Kontrol: kør pingtjek',
    command_ping_keyword: 'kontrol ping accepttest',
    panel_title: 'Status for kontrolpakke',
    panel_no_target: 'Intet aktivt objekt',
    panel_target_label: 'Mål',
    panel_ping_count_label: 'Fuldførte pings',
    panel_last_marker_label: 'Seneste markør',
    panel_event_count_label: 'Unikke hændelser',
    panel_none: 'Ingen',
    perm_tasks_read_reason:
      'Læser en afgrænset opgaveliste under kontrolping-kommandoen for at bevise værtens håndhævelse af tilladelser.',
    setting_marker_prefix_label: 'Markørpræfiks',
    setting_marker_prefix_help:
      'Præfiks skrevet til pingmarkøren i udvidelsens lager.',
    toast_ping_done: 'Kontrolping {{marker}} ({{count}} opgaver)',
    diag_not_active: 'Kontrolpakken er ikke aktiv.',
    diag_permission_missing:
      'Den påkrævede tilladelse tasks.read er ikke givet.',
  },
  extConversationGroups: {
    card_name: 'Samtalegrupper',
    card_summary:
      'Sortér og gruppér samtaler i sammenfoldelige sektioner med tilladte massehandlinger.',
    card_description:
      'Organiserer samtaler med manuel rækkefølge, sorteringstilstande og sammenfoldelige sektioner. Kører massehandlinger på tværs af valgte samtaler, mens tilladelser kontrolleres pr. element og delvise resultater rapporteres. Rækkefølgen bevares ved genstart pr. profil.',
    help_overview:
      'Skift sorteringsrækkefølge til Manuel for at trække samtaler i brugerdefineret rækkefølge, eller vælg flere samtaler for massehandlinger.',
    listing_first_run: 'Åbn Samtalegrupper',
    panel_groups: 'Samtalegrupper',
    panel_settings: 'Samtalegrupper',
    action_bulk: 'Massehandling på samtaler',
    command_collapse_all: 'Fold alle samtalesektioner sammen',
    perm_sessions_read_reason:
      'Vis samtaler, du kan åbne, for at sortere og gruppere dem.',
    perm_sessions_write_reason:
      'Arkivér, gendan eller markér valgte samtaler, hvor du har tilladelse.',
    perm_profile_read_reason:
      'Begræns gemt rækkefølge, brugerdefinerede grupper og sammenfoldede sektioner til den aktive profil.',
    'setting_sort-mode_label': 'Sorteringsrækkefølge',
    'setting_sort-mode_manual': 'Manuel',
    'setting_sort-mode_recent': 'Nyeste',
    'setting_sort-mode_waiting': 'Ventet længst',
    'setting_sort-mode_created': 'Oprettelsesdato',
    'setting_group-by_label': 'Gruppér efter',
    'setting_group-by_none': 'Ingen',
    'setting_group-by_status': 'Status',
    'setting_group-by_type': 'Type',
    'setting_group-by_custom': 'Brugerdefinerede grupper',
    'setting_confirm-bulk_label': 'Spørg før kørsel af massehandlinger',
    ui_result_partial:
      '{{done}} færdige, {{refused}} afvist, {{unchanged}} uændrede',
    ui_ungrouped: 'Ugrupperede',
    ui_empty: 'Ingen samtaler i denne sektion',
    error_no_permission: 'Du kan ikke ændre denne samtale.',
    error_order_not_saved: 'Kunne ikke gemme samtalerækkefølgen.',
    diag_missing_sessions_read:
      'Samtalegrupper kræver sessions.read for at vise samtaler.',
    diag_missing_sessions_write:
      'Massehandlinger er utilgængelige, fordi sessions.write er tilbagekaldt.',
  },
  extConversationTitles: {
    card_name: 'Samtalefølgende titler',
    card_summary:
      'Opdatér automatiske titler ved emneskift, mens manuelle titler bevares.',
    card_description:
      'Når emnet i en samtale skifter, opdateres den automatiske titel ud fra dine prompts ved hjælp af model.call og sessions.rename. En dækkende titel bevares ord for ord, og en manuelt redigeret titel overskrives aldrig.',
    help_overview:
      'Deaktivering af udvidelsen bevarer alle nuværende titler intakte og lader indbygget navngivning fra første besked forblive aktiv. Brug "Behold denne titel" til at låse enhver titel mod automatiske opdateringer.',
    listing_first_run: 'Opdatér samtaletitel nu',
    command_refresh_title: 'Opdatér titel nu',
    keyword_title: 'titel',
    keyword_rename: 'omdøb',
    action_pin_title: 'Behold denne titel',
    panel_settings: 'Samtalefølgende titler',
    perm_sessions_read_reason:
      'Læs dine promptbeskeder for at afgøre, om titlen bør opdateres.',
    perm_sessions_write_reason:
      'Omdøb samtaler, hvis titel blev genereret automatisk.',
    perm_model_call_reason:
      'Bed en hurtig model om en kortfattet titel, når emnet skifter.',
    'setting_target-words_label': 'Ønsket titellængde (ord)',
    'setting_target-words_help':
      'Ønsket antal ord for ikke-CJK-titler, fra 1 til 20.',
    'setting_target-cjk-characters_label': 'Ønsket titellængde (CJK-tegn)',
    'setting_target-cjk-characters_help':
      'Ønsket antal tegn for CJK-titler, fra 2 til 40.',
    'setting_max-input-bytes_label': 'Maks. prompt-input (bytes)',
    'setting_max-input-bytes_help':
      'Samtaler, der overskrider denne JSON-bytegrænse, springes over uden afkortning.',
    'setting_max-output-tokens_label': 'Maks. output-tokens',
    'setting_max-output-tokens_help':
      'Tokengrænse for titelmodellens svar, fra 8 til 128.',
    'setting_timeout-ms_label': 'Modeltimeout (ms)',
    'setting_timeout-ms_help':
      'Maksimal ventetid for ét titelgenereringskald, fra 1000 til 60000 ms.',
    setting_scope_label: 'Hvor titler opdateres',
    setting_scope_help:
      'Vælg kun klassiske chats eller både klassiske chats og agentsessioner.',
    setting_scope_classic: 'Kun klassiske AI-chats',
    setting_scope_all: 'Klassiske AI-chats og agentsessioner',
    'setting_min-prompts-before-retitle_label':
      'Minimum antal prompts før automatisk opdatering',
    'setting_min-prompts-before-retitle_help':
      'Antal brugerprompts, der kræves, før automatiske tjek for emneskift kører.',
    ui_pinned_badge: 'Titel fastgjort (manuel)',
    ui_generated_badge: 'Titel automatisk',
    ui_title_updated: 'Opdaterede titlen til "{{title}}"',
    ui_title_unchanged: 'Den aktuelle titel passer stadig til emnet.',
    ui_title_pinned_toast: 'Titlen er låst mod automatiske opdateringer.',
    ui_diag_ok: 'Samtalefølgende titler fungerer korrekt.',
    error_title_pinned:
      'Denne titel blev redigeret manuelt og overskrives aldrig automatisk.',
    error_input_too_large:
      'Promptene overskrider bytegrænsen. Titlen forbliver uændret.',
    error_not_admitted:
      'Automatiske titler er sat på pause: AI-forbrugskvoten er nået.',
    error_empty_title: 'Modellen returnerede en tom eller ugyldig titel.',
    error_permission_denied:
      'Nødvendige tilladelser (sessions.read, sessions.write, model.call) mangler.',
    error_invalid_settings:
      'Indstillingerne for titelgenerering er uden for de tilladte grænser.',
  },
  extDeepseekChatImport: {
    card_name: 'Import af DeepSeek-chats',
    card_summary:
      'Upload en DeepSeek-eksport-ZIP til et arbejdsområde efter eget valg.',
    card_description:
      'Importér de chats, du har eksporteret fra DeepSeek-webstedet. Hver samtale bliver til en Rox-chat med sin oprindelige titel, spørgsmål, ræsonnementer, links og svar. Genimport af det samme arkiv tilføjer ingen dubletter.',
    help_overview: 'Deaktivering af udvidelsen bevarer de importerede chats.',
    listing_first_run: 'Importér DeepSeek-chats',
    command_open_import: 'Importér DeepSeek-chats',
    panel_import_title: 'Importér DeepSeek-chats',
    page_settings_title: 'Import af DeepSeek-chats',
    tool_import_status_title: 'Status for DeepSeek-import',
    perm_files_read_reason: 'Læs det valgte ZIP-eksportarkiv.',
    perm_documents_write_reason:
      'Opret én chat for hver importeret samtale i det arbejdsområde, du vælger.',
    setting_max_sessions_label: 'Maks. samtaler pr. import',
    setting_max_upload_bytes_label: 'Maks. arkivstørrelse (bytes)',
    setting_max_entry_bytes_label: 'Maks. poststørrelse (bytes)',
    setting_max_zip_entries_label: 'Maks. ZIP-poster',
    setting_max_title_chars_label: 'Maks. længde på chattitel',
    dialog_file: 'Eksportfil',
    dialog_target: 'Arbejdsområde',
    dialog_import: 'Importér',
    dialog_progress: 'Importerer {{done}}/{{total}}',
    dialog_result:
      'Importerede {{imported}}. Allerede importeret: {{existing}}. Sprunget over: {{skipped}}.',
    error_too_large: 'Arkivet overskrider størrelsesgrænsen.',
    error_unsafe_path:
      'Arkivet indeholder en filsti uden for arkivet. Intet blev importeret.',
    error_unreadable_archive: 'Filen er ikke et læsbart ZIP-arkiv.',
    error_missing_manifest: 'Arkivet har ingen manifest.json.',
    error_missing_index: 'Arkivet har ingen chat_session_index.json.',
    error_unsupported_version: 'Denne eksportversion understøttes ikke.',
    error_no_conversations: 'Eksporten indeholder ingen samtaler.',
    error_target_not_found: 'Det valgte arbejdsområde findes ikke længere.',
    error_busy: 'En anden import kører allerede.',
    error_cancelled: 'Importen blev annulleret.',
  },
  extExternalTaskboard: {
    card_name: 'Ekstern opgavetavle',
    card_summary:
      'GitHub-, GitLab-, Gitea-, Linear- og Jira-sager i et projekt som liste og kanban-tavle.',
    card_description:
      'Tilknyt én ekstern opgavestyring til et projekt, og se dens sager i liste- eller kanban-tavlevisning med sideinddeling, caching og synkroniseringsstatus. Skift af forbundet konto rydder straks alle gamle cachede rækker. Skrivebeskyttet i v0.1.',
    help_overview:
      'Denne version læser eksterne sager uden at ændre dem. Skift af konto rydder cachede data fra den tidligere konto.',
    listing_first_run: 'Åbn ekstern opgavetavle',
    panel_board: 'Eksterne opgaver',
    panel_settings: 'Ekstern opgavetavle',
    action_link_source: 'Tilknyt ekstern opgavestyring',
    command_refresh: 'Opdatér ekstern opgavetavle',
    keyword_taskboard: 'opgavetavle',
    keyword_kanban: 'kanban',
    tool_list_title: 'Vis cachede eksterne sager',
    adapter_source_title: 'HTTP-adapter til ekstern opgavestyring',
    perm_tasks_read_reason:
      'Læs projektets opgavemetadata for at tilknytte en ekstern opgavestyring.',
    perm_sessions_read_reason:
      'Gør cachede eksterne opgaver tilgængelige for agentsessioner i projektet.',
    perm_connections_use_reason:
      'Læs eksterne sager via den brugervalgte forbindelse til opgavestyringen.',
    perm_network_connect_reason:
      "Kald officielle API'er for godkendte opgavestyringsværter (GitHub, GitLab, Gitea, Linear, Jira).",
    setting_source_label: 'Opgavestyring',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'GitHub-arkiv (owner/repo)',
    'setting_gitlab-project_label': 'GitLab-projekt (host/group/project)',
    'setting_gitea-repo_label': 'Gitea-arkiv (host/owner/repo)',
    'setting_linear-team-key_label': 'Linear-teamnøgle',
    'setting_jira-base-url_label':
      'Jira-websteds-URL (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Jira-projektnøgle',
    'setting_default-layout_label': 'Standardlayout',
    layout_list: 'Liste',
    layout_board: 'Kanban-tavle',
    'setting_cache-ttl-minutes_label': 'Cache-TTL (minutter)',
    'setting_max-pages-per-sync_label': 'Maks. sider pr. synkronisering',
    category_backlog: 'Backlog',
    category_todo: 'At gøre',
    category_in_progress: 'I gang',
    category_in_review: 'Til gennemsyn',
    category_done: 'Færdig',
    status_idle: 'Inaktiv',
    status_syncing: 'Synkroniserer side {{page}}',
    status_ok: 'Synkroniseret ({{count}} sager, {{pages}} sider)',
    status_partial: 'Delvist synkroniseret ({{count}} sager)',
    status_stale: 'Viser cachede data (forældede)',
    status_error: 'Synkronisering mislykkedes',
    error_AUTH_REQUIRED: 'Forbind kontoen til opgavestyringen igen.',
    error_HOST_NOT_GRANTED: 'Adgang til denne vært er ikke givet.',
    error_RATE_LIMITED:
      'Hastighedsgrænsen for opgavestyringen er nået. Prøv igen om {{seconds}} s.',
    error_PAGINATION_LOOP:
      'Opgavestyringen gentog en sideinddelingsmarkør. Indlæsning stoppet.',
    error_JIRA_URL_INVALID:
      'Jira-URL skal være en HTTPS atlassian.net-adresse.',
    error_permission_denied:
      'Udvidelsen har ikke tilladelse til at tilgå opgaver.',
    ui_empty: 'Ingen cachede eksterne sager endnu.',
  },
  extGitWorktrees: {
    card_name: 'Git-worktrees',
    card_summary: 'Opret og skift Git-worktrees fra en session.',
    card_description:
      "Bed om arbejde på en ny gren. Agenten opretter et separat Git-worktree, fortsætter der og kan vende tilbage til kildecheck-out'en. Din nuværende check-out forbliver uændret.",
    help_overview:
      'Deaktivering af udvidelsen fjerner værktøjerne. Eksisterende worktrees og grene bevares.',
    panel_settings: 'Indstillinger for Git-worktrees',
    adapter_worktree: 'Delt eksekveringsadapter til Git-worktree',
    tool_enter_title: 'Skift til Git-worktree',
    tool_exit_title: 'Forlad Git-worktree',
    card_worktree_result: 'Status for Git-worktree',
    badge_worktree_created: 'Worktree oprettet',
    badge_worktree_entered: 'Skiftede til worktree',
    label_path: 'Sti',
    label_branch: 'Gren',
    label_base_commit: 'Basiscommit',
    perm_sessions_read_reason: 'Læs sessionens arkivrod og worktree-status.',
    perm_sessions_write_reason:
      "Flyt denne session ind i worktree'et og tilbage igen.",
    perm_process_launch_reason:
      'Kører Git på din maskine for at oprette og vise worktrees.',
    perm_files_write_reason:
      'Skriver den nye check-out under .agents/worktrees i arkivet.',
    setting_directory_label: 'Worktree-mappe i arkivet',
    'setting_name-prefix_label': 'Præfiks til genererede navne',
    'setting_retain-on-archive_label':
      'Behold worktrees, når en session arkiveres',
    'setting_timeout-ms_label': 'Timeout for Git-kommando (ms)',
    'setting_max-output-bytes_label': 'Maks. Git-output (bytes)',
    error_already_exists:
      'Der findes allerede en gren eller mappe med dette navn. Vælg et andet navn, eller gå ind i det eksisterende worktree.',
    error_not_found: 'Der findes intet worktree med dette navn i dette arkiv.',
    error_not_entered: 'Denne session er ikke inde i et worktree.',
    error_invalid_argument:
      'Worktree-navnet eller startrevisionen er ikke gyldig.',
    error_command_failed:
      'Git rapporterede en fejl. Den gren og mappe, der er oprettet indtil nu, bevares.',
    error_timeout:
      'Git blev ikke færdig i tide. Kontrollér arkivet, før du prøver igen.',
    error_executor_unavailable:
      'Denne session har ingen tilsluttet maskine. Par en maskine under Indstillinger for at bruge worktrees.',
  },
  extGithubAgent: {
    card_name: 'GitHub til agenter',
    card_summary:
      'Forbind tilladte arkiver, vælg en sag eller pull request, og giv dens kontekst til en agent.',
    card_description:
      'Viser sager og pull requests fra de arkiver, du tillader. Vælg en i skrivefeltet, eller vedhæft et markeret diff-udsnit til en agentsession. Tilbagekaldelse af et arkiv fjerner det straks fra søgning og cache.',
    help_overview:
      'Tillad mindst ét arkiv i Indstillinger. Cachede sager og pull requests synkroniseres hvert 15. minut og forbliver begrænset til den tilladte liste.',
    listing_first_run: 'Åbn GitHub-elementer',
    panel_items: 'GitHub',
    panel_settings: 'GitHub til agenter',
    action_attach_selection: 'Vedhæft diff-udsnit',
    command_pick_item: 'Vælg GitHub-sag eller pull request',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Vis GitHub-sager og pull requests',
    tool_get_item_title: 'Åbn GitHub-sag eller pull request',
    tool_send_diff_title: 'Send diff-udsnit til agent',
    perm_sessions_read_reason:
      'Læs den aktive agentsession for at tilknytte sager og pull requests.',
    perm_sessions_start_reason:
      'Start en agentkørsel med den valgte sag, pull request eller det valgte diff-udsnit.',
    perm_connections_use_reason:
      'Læs sager og pull requests via din tilknyttede GitHub-konto.',
    perm_network_connect_reason: 'Kald GitHub REST API på api.github.com.',
    'setting_allowed-repos_label': 'Tilladte arkiver',
    'setting_allowed-repos_help':
      'Eksplicit liste over owner/repo-poster. En tom liste synkroniserer intet.',
    'setting_sync-issues_label': 'Synkronisér sager',
    'setting_sync-pull-requests_label': 'Synkronisér pull requests',
    'setting_max-diff-lines_label': 'Maks. linjer i diff-udsnit',
    'setting_max-diff-lines_help':
      'Maksimalt antal linjer inkluderet i ét vedhæftet diff-udsnit (20 til 500).',
    ui_empty_allowlist:
      'Ingen arkiver er tilladt endnu. Tilføj et arkiv i Indstillinger.',
    ui_empty_items:
      'Ingen cachede sager eller pull requests for de tilladte arkiver.',
    ui_revoke_repo: 'Tilbagekald arkiv',
    ui_send_to_agent: 'Send til agent',
    ui_refresh: 'Opdatér',
    ui_diff_attached:
      'Vedhæftede {{file}}:{{start}}-{{end}} fra {{repo}}#{{number}}',
    error_github_not_linked: 'Forbind først din GitHub-konto i Indstillinger.',
    error_repository_not_allowed:
      'Dette arkiv står ikke på den tilladte liste.',
    error_rate_limited:
      'GitHub-hastighedsgrænsen er nået. Synkronisering genoptages automatisk.',
    error_permission_denied:
      'Udvidelsen har ikke tilladelse til denne handling.',
    diag_no_repos_allowed:
      'Ingen arkiver er tilladt. Tilføj mindst én owner/repo-post.',
    diag_connection_missing:
      'GitHub-forbindelse eller netværksadgang er ikke givet.',
  },
  extGitlabMergeRequests: {
    card_name: 'GitLab-panel',
    card_summary:
      'Ændringer og tjek for merge requests ved siden af sessionen.',
    card_description:
      'Hav en GitLab merge request åben ved siden af din samtale. Se dens status, pipeline-jobs og diff ved det aktuelle head. Start en session i et separat worktree for at isolere en opgave.',
    help_readonly:
      'Version 1 er skrivebeskyttet. Kommentér, godkend og flet i GitLab.',
    listing_first_run: 'Åbn GitLab merge request-panel',
    panel_gitlab_mr: 'GitLab merge request',
    panel_settings: 'Indstillinger for GitLab-panel',
    action_open_mr: 'Åbn merge request',
    action_start_worktree: 'Start session i worktree',
    action_connect_gitlab: 'Forbind GitLab',
    perm_sessions_read_reason:
      'Finder links til merge requests i denne sessions værktøjsresultater.',
    perm_network_connect_reason:
      'Læser merge requests, diffs og pipeline-jobs fra de GitLab-værter, du angiver.',
    perm_secrets_use_reason:
      'Bruger en uigennemsigtig legitimationsreference til GitLab-login. Tokenet gemmes krypteret og eksponeres aldrig.',
    setting_hosts_label: 'GitLab-værter',
    setting_hosts_help:
      'Tilføj en selvhostet vært efter navn, for eksempel gitlab.example.com.',
    'setting_timeout-ms_label': 'Anmodningstimeout (ms)',
    'setting_max-output-bytes_label': 'Maks. svarstørrelse (bytes)',
    'setting_status-batch-size_label': 'Batchstørrelse for statusforespørgsler',
    'setting_max-concurrent-requests_label': 'Maks. samtidige anmodninger',
    label_ci_checks: 'CI-tjek',
    label_changed_files: 'Ændrede filer',
    state_no_mr_linked:
      'Ingen GitLab merge request er tilknyttet denne session endnu.',
    error_unauthenticated:
      'GitLab afviste login for {{host}}. Forbind GitLab igen.',
    error_unavailable: 'GitLab på {{host}} svarede ikke.',
    error_worktree_unavailable:
      'Worktree-udbyderen er utilgængelig. Aktivér Git-worktrees eller prøv igen.',
    error_not_found:
      'Denne merge request findes ikke, eller din konto kan ikke se den.',
    error_stale:
      'Merge requesten blev ændret. Opdatér for at indlæse det nye head.',
    error_too_large:
      'Denne diff er for stor til at blive vist her. Åbn den i GitLab.',
    error_host_not_configured:
      '{{host}} står ikke på listen over GitLab-værter. Tilføj den i udvidelsens indstillinger.',
    error_host_conflict: '{{host}} betjenes allerede af GitHub-integrationen.',
  },
  extImBots: {
    card_name: 'Feishu/Lark- og QQ-bots',
    card_summary:
      'Forbind beskedbots til Rox-agenter. Hver chat får sin egen session.',
    card_description:
      'Opret et vilkårligt antal Feishu-, Lark- og QQ-bots. Hver bot har sin egen uigennemsigtige hemmelighedsreference, sin egen adgangsregel og sin egen agent. Hver chat hos hver bot har sin egen historik, og gentagen levering giver aldrig et ekstra svar.',
    tool_im_reply_title: 'Send botsvar',
    adapter_platform_title: 'IM-bot-platformsadapter',
    perm_external_connect_reason:
      'Hold en forbindelse åben til beskedplatformen for hver bot.',
    perm_secret_store_reason:
      'Brug hver bots hemmelighed via en uigennemsigtig reference uden at læse dens værdi.',
    perm_sessions_read_reason: 'Gennemse sessioner tilknyttet hver bot-chat.',
    perm_sessions_start_reason:
      'Lad den valgte agent håndtere indkommende beskeder for hver bot.',
    setting_dedup_hours_label:
      'Opbevaringstid for hændelsesdeduplikering (timer)',
    setting_live_channels_label: 'Aktivér live Feishu/Lark- og QQ-kanaler',
    page_title: 'Bots',
    action_add: 'Tilføj bot',
    action_check: 'Tjek opsætning',
    action_remove: 'Fjern bot',
    field_platform: 'Platform',
    field_app_id: 'Applikations-ID',
    field_secret: 'Applikationshemmelighed',
    field_access: 'Hvem der kan tale med botten',
    field_access_owner: 'Kun mig',
    field_access_everyone: 'Alle, der kan nå den',
    field_agent: 'Agent',
    state_running: 'Forbundet',
    state_stopped: 'Stoppet',
    state_failed: 'Forbindelse mislykkedes',
    state_simulator: 'Lokal simulator',
    error_conflict: 'Der findes allerede en bot med dette applikations-ID.',
    error_configuration: 'Bottens indstillinger er ufuldstændige.',
    error_unavailable: 'Denne platform er ikke tilgængelig.',
    error_live_disabled:
      'Live-kanaler er slået fra. Kun lokale simulatorer kører.',
    error_uncertain:
      'Svaret er muligvis ikke leveret. Tjek chatten, før du sender igen.',
    error_permission: 'Afsendelse er slået fra for denne bot.',
    help_sessions:
      'Hver chat hos hver bot har sin egen session. Send /new i chatten for at starte forfra.',
  },
  extInteractiveAnswers: {
    card_name: 'Interaktive svar',
    card_summary:
      'Diagrammer og spørgsmål med valgmuligheder direkte i agentsvar.',
    card_description:
      'Agenter svarer med et diagram eller et spørgsmål med valgmuligheder, vist i en kontrolleret visning. Dit valg sendes tilbage til agenten én gang. Hvert kort har en tekstversion, også når denne udvidelse er slået fra.',
    help_text_version:
      'Åbn tekstversionen under et kort for at læse det samme indhold uden kortet.',
    tool_present_title: 'Vis et interaktivt svar',
    perm_sessions_read_reason: 'Læs agentsessionen, som indeholder kortet.',
    perm_sessions_write_reason: 'Send dit valgte svar tilbage til agenten.',
    'setting_allow-charts_label': 'Tillad diagrammer',
    'setting_allow-charts_help':
      'Når slået fra, svarer agenter med tekst og tabeller i stedet for diagrammer.',
    'setting_allow-choices_label': 'Tillad spørgsmål med valgmuligheder',
    'setting_allow-choices_help':
      'Når slået fra, spørger agenter i tekst, og du svarer i dit eget svar.',
    error_invalid_input: 'Dette kort blev afvist: indholdet er ikke gyldigt.',
    error_policy_denied:
      'Denne korttype er slået fra i udvidelsens indstillinger.',
    error_too_late: 'Agenten venter ikke længere på dette svar.',
    error_permission_revoked:
      'Svar kan ikke sendes: udvidelsen har mistet tilladelsen til at skrive til sessioner.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'Find Linear-sager via nøgle og åbn dem som kort.',
    card_description:
      'Bruger din Linear-konto via Linears officielle MCP-server. Bed om en sag ved hjælp af dens nøgle og få et kort med titel, status og ansvarlig. Skrivebeskyttet i denne version.',
    help_overview:
      'Deaktivering af udvidelsen bevarer din Linear-forbindelse. Afbryd den under Indstillinger → Integrationer.',
    listing_first_run: 'Åbn en Linear-sag',
    tool_find_issue_title: 'Find Linear-sag via nøgle',
    page_settings_title: 'Linear',
    action_open_issue: 'Åbn Linear-sag',
    action_open_in_linear: 'Åbn i Linear',
    perm_connections_use_reason:
      'Kald Linear via den officielle MCP-forbindelse, du har godkendt.',
    perm_sessions_read_reason:
      'Ryd cachet sagsstatus, når en session lukkes eller opdateres.',
    perm_network_connect_reason:
      'Opret forbindelse til Linears hostede MCP-slutpunkt på mcp.linear.app.',
    setting_issue_card_fields_label: 'Felter på sagskortet',
    setting_issue_card_fields_help:
      'Kommasepareret liste over felter, der skal vises: state, assignee, priority, labels.',
    field_state: 'Status',
    field_assignee: 'Ansvarlig',
    field_priority: 'Prioritet',
    status_connected: 'Forbundet',
    error_not_connected:
      'Linear er ikke forbundet. Forbind den under Indstillinger → Integrationer.',
    error_consent_revoked:
      'Adgang til Linear blev tilbagekaldt for denne udvidelse.',
    error_issue_not_found: 'Ingen sag med denne nøgle er synlig for din konto.',
    error_invalid_key: 'Indtast en nøgle såsom ENG-123.',
    error_admin_approval_required:
      'Dit Linear-arbejdsområde kræver administratorgodkendelse til denne app.',
    error_upstream_unavailable:
      'Linear MCP-serveren er i øjeblikket utilgængelig.',
  },
  extMachineFiles: {
    card_name: 'Maskinfiler',
    card_summary:
      'Gennemse, upload og omdøb filer i en mappe, du giver adgang til på en maskine.',
    card_description:
      'Arbejd med filer på en Rox-computer eller en parret maskine i én mappe, du giver adgang til. Upload filer i genoptagelige blokke, omdøb dem, åbn dem og send en fil videre til sessionens agent.',
    help_grant:
      'Vælg én mappe. Udvidelsen kan ikke læse eller ændre noget uden for den.',
    listing_first_run: 'Åbn Maskinfiler',
    panel_machine_files: 'Maskinfiler',
    panel_session_files: 'Sessionsfiler',
    panel_settings: 'Indstillinger for Maskinfiler',
    action_open: 'Åbn fil',
    action_rename: 'Omdøb',
    action_send_to_agent: 'Send til agent',
    action_upload: 'Upload',
    command_open: 'Åbn Maskinfiler',
    adapter_files: 'Eksekveringsadapter til Maskinfiler',
    perm_sessions_read_reason:
      'Kontrollér, hvilken session der modtager en filvedhæftning.',
    perm_sessions_write_reason:
      'Vedhæft en fil, du vælger, til en prompt i en session, du kan redigere.',
    perm_files_read_reason:
      'Vis den godkendte mappe og åbn de filer, du vælger.',
    perm_files_write_reason:
      'Upload filer, omdøb elementer og opret mapper i den godkendte mappe.',
    'setting_show-hidden_label': 'Vis skjulte filer',
    'setting_chunk-size-bytes_label': 'Blokstørrelse ved upload',
    'setting_start-in-session-workspace_label':
      'Åbn sessionsfanen i sessionens arbejdsområde',
    state_empty_directory: 'Denne mappe er tom.',
    toast_renamed: 'Filen blev omdøbt.',
    toast_attached_to_agent: 'Filen blev vedhæftet agentsessionen.',
    error_path_escape: 'Denne sti ligger uden for den godkendte mappe.',
    error_grant_revoked: 'Adgangen til denne mappe blev tilbagekaldt.',
    error_name_exists: 'Der findes allerede et element med dette navn.',
    error_invalid_name: 'Dette navn er ikke tilladt.',
    error_machine_offline: 'Maskinen er offline.',
    error_permission_denied: 'Tilladelse kræves for at udføre denne handling.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Vedhæft Notion-sider og læs deres blokke i chatten.',
    card_description:
      'Bruger din Notion-konto via Notions officielle MCP-server. Vedhæft en side, og spørg derefter om dens blokke. Rox læser kun sider, du har vedhæftet, og gemmer intet sideindhold.',
    help_overview:
      'For at kopiere Notion-sider til Rox-dokumenter skal du bruge Import under Indstillinger → Integrationer.',
    listing_first_run: 'Vedhæft en Notion-side',
    action_attach_page: 'Vedhæft Notion-side',
    action_open_in_notion: 'Åbn i Notion',
    action_remove: 'Fjern',
    tool_read_block_title: 'Læs Notion-blok',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Vedhæftede sider',
    ui_no_attached_pages: 'Ingen Notion-sider vedhæftet endnu.',
    perm_connections_use_reason:
      'Kald Notion via den officielle MCP-forbindelse, du har godkendt.',
    perm_sessions_read_reason:
      'Ryd cachede sessionshåndtag, når en session lukkes.',
    perm_network_connect_reason:
      'Opret forbindelse til Notions hostede MCP-slutpunkt på mcp.notion.com.',
    setting_max_block_bytes_label: 'Maksimal blokstørrelse (bytes)',
    setting_max_block_bytes_help:
      'Øvre grænse for tekst returneret ved en enkelt bloklæsning (1024 til 65536).',
    error_not_connected:
      'Notion er ikke forbundet. Forbind den under Indstillinger → Integrationer.',
    error_consent_revoked:
      'Adgang til Notion blev tilbagekaldt for denne udvidelse.',
    error_page_not_found:
      'Denne side blev ikke fundet eller er ikke delt med din forbindelse.',
    error_page_not_attached: 'Vedhæft siden, før du læser den.',
    error_block_too_large: 'Denne blok er større end grænsen.',
    error_upstream_unavailable:
      'Notion MCP-serveren er i øjeblikket utilgængelig.',
  },
  extOfficeReadonly: {
    card_name: 'Office-dokumenter (skrivebeskyttet)',
    card_summary:
      'Forhåndsvis DOCX-, XLSX- og PPTX-filer uden at ændre kildefilen.',
    card_description:
      'Tilføjer en skrivebeskyttet fremviser til Word- (DOCX), Excel- (XLSX) og PowerPoint-dokumenter (PPTX) med redigering deaktiveret og uden synkroniseringssession. Kildefiler forbliver helt uændrede. Ikke-understøttede platforme åbner en PDF eller download som reserve.',
    help_overview:
      'Skrivebeskyttet tilstand skriver aldrig tilbage til kildefilen og starter ikke en redigeringssession i fællesskab.',
    listing_first_run: 'Forhåndsvis en lokal Office-fil skrivebeskyttet',
    action_open: 'Åbn skrivebeskyttet',
    panel_viewer: 'Skrivebeskyttet Office-fremviser',
    command_open_file: 'Vis en Office-fil fra denne computer',
    panel_settings: 'Office-dokumenter',
    tool_inspect_title: 'Gennemse Office-fil skrivebeskyttet',
    perm_documents_read_reason:
      'Læs bytes fra det Office-dokument, du åbner til forhåndsvisning.',
    perm_files_read_reason:
      'Læs en brugervalgt lokal Office-fil uden at importere eller ændre den.',
    setting_default_open_label: 'Standard åbningstilstand for Office-filer',
    setting_fallback_label: 'Reservetilstand på ikke-understøttede platforme',
    open_ask: 'Spørg hver gang',
    open_readonly: 'Skrivebeskyttet forhåndsvisning',
    open_editor: 'Fuld Rox-redigering',
    fallback_pdf: 'Vis PDF som reserve',
    fallback_download: 'Tilbyd fildownload',
    badge_readonly: 'Skrivebeskyttet',
    ui_fallback_banner: 'Viser reservetilstand ({{mode}}): {{reason}}',
    ui_source_hash: 'Kilde SHA-256: {{hash}}',
    ui_no_document:
      'Vælg en DOCX-, XLSX- eller PPTX-fil for skrivebeskyttet forhåndsvisning.',
    error_unsupported_platform:
      'Denne platform kan ikke køre den indbyggede Office-fremviser. Reservetilstand er aktiv.',
    error_unsupported_format: 'Kun DOCX-, XLSX- og PPTX-filer understøttes.',
    error_render_failed:
      'Fremviseren kunne ikke gengive dette dokument. Reservetilstand er aktiv.',
    error_permission: 'Læseadgang til denne fil er ikke givet.',
    diag_no_read_permission:
      'Hverken documents.read eller files.read er givet.',
  },
  extProjectMemory: {
    card_name: 'Projekthukommelse',
    card_summary:
      'Gem langsigtet projektviden med kildeangivelse, delt af alle agenter i projektet.',
    card_description:
      'Agenter gemmer fakta, beslutninger og procedurer i det aktuelle projekts hukommelse. Hver post bevarer sin kilde og forfatter. Enhver agent i samme projekt kan hente den; tilstødende projekter ser den aldrig. Slettede poster udelukkes fra al fremtidig hentning.',
    help_overview:
      'Bed en agent om at huske et faktum, eller brug Husk i projektet på en besked. Hukommelsen er strengt isoleret pr. projekt.',
    listing_first_run: 'Åbn projekthukommelse',
    panel_memory: 'Projekthukommelse',
    panel_settings: 'Projekthukommelse',
    action_remember: 'Husk i projektet',
    tool_search_title: 'Søg i projekthukommelse',
    tool_add_title: 'Gem i projekthukommelse',
    tool_get_title: 'Læs post i projekthukommelse',
    tool_forget_title: 'Slet post i projekthukommelse',
    perm_sessions_read_reason:
      'Find den aktuelle sessions projekt og vedhæft projekthukommelseskataloget.',
    perm_documents_read_reason:
      'Læs projektmetadata for at vise hukommelse i et projekt.',
    perm_messages_read_reason:
      'Registrér den valgte beskedreference som postens oprindelse.',
    'setting_inject-catalog_label':
      'Tilføj en hukommelsesoversigt til agentinstruktioner',
    'setting_catalog-max-chars_label':
      'Størrelsesgrænse for katalogoversigt (tegn)',
    'setting_catalog-max-chars_help':
      'Maksimalt antal tegn indsat i agentinstruktioner (500 til 3900).',
    'setting_agents-may-write_label': 'Agenter må gemme poster',
    'setting_max-results_label': 'Standardgrænse for søgeresultater',
    'setting_max-results_help':
      'Maksimalt antal poster returneret pr. søgekald som standard (5 til 100).',
    kind_fact: 'Faktum',
    kind_preference: 'Præference',
    kind_decision: 'Beslutning',
    kind_procedure: 'Procedure',
    kind_episode: 'Hændelse',
    kind_reference: 'Reference',
    ui_empty: 'Ingen poster i projekthukommelsen endnu.',
    ui_open_project_first: 'Åbn et projekt for at se dets hukommelse.',
    ui_delete_record: 'Slet post',
    ui_source_label: 'Kilde: {{source}}',
    error_project_context_required:
      'Åbn et projekt for at bruge projekthukommelse.',
    error_name_exists:
      'Der findes allerede en post med dette navn i projektet.',
    error_not_found_in_scope:
      'Hukommelsesposten blev ikke fundet i dette projekt.',
    error_secret_detected: 'Teksten ligner en hemmelighed. Intet blev gemt.',
    error_unsafe_content:
      'Teksten ligner en prompt-injektion. Intet blev gemt.',
    error_version_conflict:
      'Posten blev ændret samtidigt. Læs den igen, og prøv igen.',
    error_permission_denied:
      'Udvidelsen har ikke tilladelse til denne handling.',
  },
  extProviderLimits: {
    card_name: 'Udbydergrænser',
    card_summary:
      'Resterende kvote, kilde og nulstillingstidspunkt pr. udbyder.',
    card_description:
      'Viser kvoten for hver forbundet udbyder side om side i en kompakt bjælke med resterende procent, læsekilde og nulstillingstidspunkt. Når en udbyder ikke har nogen aflæsning, vises en ukendt værdi og tidspunktet for seneste opdatering i stedet for at opfinde nul.',
    help_overview:
      'En udbyder viser Ukendt, indtil en aflæsning modtages. API-legitimationsoplysninger refereres kun via en uigennemsigtig værtshemmelighedsreference.',
    listing_first_run: 'Åbn bjælken Udbydergrænser',
    panel_limits: 'Udbydergrænser',
    panel_settings: 'Udbydergrænser',
    command_refresh: 'Opdatér udbydergrænser',
    perm_connections_use_reason:
      'Vis forbundne udbydere og læs deres kvoteøjebliksbilleder.',
    perm_network_connect_reason:
      'Læs DeepSeek-kontosaldo fra api.deepseek.com.',
    perm_secrets_use_reason:
      'Godkend saldoforespørgslen med en uigennemsigtig hemmelighedsreference anvendt af værten. Udvidelsen ser aldrig hemmeligheden.',
    setting_compact_window_label: 'Vindue i kompakt visning',
    setting_warn_at_label: 'Advarselsgrænse (%)',
    setting_deepseek_ref_label: 'DeepSeek-hemmelighedsreference',
    setting_deepseek_ref_help:
      'Uigennemsigtigt hemmelighedsreference-ID administreret af Rox; rå nøgler afvises.',
    setting_deepseek_budget_label: 'DeepSeek-optankningsbudget (USD)',
    window_weekly: 'Ugentlig',
    window_five_hour: 'Fem timer',
    value_unknown: 'Ukendt',
    value_left: '{{percent}}% tilbage',
    value_resets: 'Nulstilles {{time}}',
    value_last_update: 'Senest opdateret: {{time}}',
    value_never: 'aldrig',
    value_source: 'Kilde: {{source}}',
    level_normal: 'Normal',
    level_warn: 'Advarsel',
    level_critical: 'Kritisk',
    level_unknown: 'Ukendt',
    error_key_rejected: 'Udbyderen afviste legitimationsoplysningerne.',
    error_no_permission:
      'Netværks- eller hemmelighedsadgang for denne udbyder er ikke givet.',
    error_unreachable:
      'Udbyderen svarede ikke. Viser den senest kendte aflæsning.',
    diag_no_permissions: 'Ingen tilladelser til udbyderaflæsning er givet.',
    diag_raw_secret_rejected:
      'Den konfigurerede reference ligner en rå API-nøgle i stedet for en uigennemsigtig hemmelighedsreference.',
    ui_refresh_done: 'Udbydergrænser opdateret',
    ui_no_providers: 'Ingen forbundne udbydere konfigureret',
  },
  extRalphLoops: {
    card_name: 'Ralph-løkker',
    card_summary: 'En ny underagent til hver iteration.',
    card_description:
      'Bed om en Ralph-løkke med et mål. Rox starter en ny agent til hver runde med kun målet og den forrige afgrænsede rapport. Løkken slutter ved fuldførelse, blokering, rundegrænse eller tidligt stop.',
    help_overview:
      'Fuldførelse baseres på arbejderens rapport. Hver runde starter en isoleret agentsession og tæller med i det globale rundebudget.',
    listing_task: 'Kør Ralph-iterationer med en ny agent hver gang',
    listing_example:
      'Kør to eksplicitte gennemløb med separate underagentsessioner, globalt budget og tidligt stop.',
    listing_cap_fresh_agent: 'Ny isoleret underagentsession i hver runde',
    listing_cap_budget:
      'Globalt rundeloft og afgrænsede overdragelsesrapporter',
    listing_cap_stop:
      'Tidligt stop standser den aktive runde og forhindrer flere gennemløb',
    listing_first_run: 'Stop aktiv Ralph-løkke',
    kw_ralph: 'ralph',
    kw_loop: 'løkke',
    kw_iteration: 'iteration',
    kw_stop: 'stop',
    tool_ralph_title: 'Kør Ralph-løkke',
    tool_ralph_report_title: 'Indsend Ralph-runderapport',
    command_stop_ralph: 'Stop Ralph-løkke',
    panel_settings: 'Ralph-løkker',
    perm_sessions_read_reason:
      'Læs oplysninger om den kaldende session samt runderapporter.',
    perm_sessions_start_reason:
      'Start én ny agentsession pr. runde op til den konfigurerede grænse.',
    perm_sessions_write_reason:
      'Stop aktive rundesessioner startet af denne løkke.',
    perm_agents_delegate_reason:
      'Delegér isolerede iterationsrunder fra den aktuelle session.',
    'setting_max-rounds_label': 'Rundegrænse',
    'setting_max-rounds_help':
      'Standardantal runder og højeste grænse, som en enkelt anmodning må bede om (1-256).',
    'setting_max-handoff-chars_label':
      'Maks. længde på overdragelsesrapport (tegn)',
    'setting_max-handoff-chars_help':
      'Største strukturerede rapport videregivet mellem på hinanden følgende runder.',
    'setting_max-result-chars_label':
      'Maks. længde på endeligt resultat (tegn)',
    'setting_max-result-chars_help':
      'Øvre grænse for det endelige serialiserede Ralph-resultat.',
    'setting_agent-id_label': 'Rundeagent',
    'setting_agent-id_help':
      'Lad feltet stå tomt for at bruge den kaldende sessions agent.',
    ui_status_running: 'Kører (runde {{rounds}})',
    ui_status_complete: 'Fuldført (runder: {{rounds}})',
    ui_status_blocked: 'Blokeret (runder: {{rounds}})',
    'ui_status_budget-limited': 'Rundegrænse nået: {{rounds}}',
    ui_status_aborted: 'Stoppet ved runde {{rounds}}',
    'ui_status_round-failed': 'Runde {{rounds}} mislykkedes uden rapport',
    ui_agents_started: 'Nye sessioner startet: {{count}}',
    ui_stop: 'Stop',
    ui_stop_requested: 'Der er anmodet om stop af den aktive Ralph-løkke.',
    ui_no_active_run: 'Ingen aktiv Ralph-løkke at stoppe.',
    aria_ralph_card: 'Kørselsstatus for Ralph-løkke',
    aria_stop_ralph: 'Stop denne Ralph-løkke',
    aria_settings_page: 'Indstillinger for Ralph-løkker',
    diag_sessions_read_missing: 'Tilladelsen sessions.read er tilbagekaldt.',
    diag_sessions_start_missing: 'Tilladelsen sessions.start er tilbagekaldt.',
    diag_sessions_write_missing: 'Tilladelsen sessions.write er tilbagekaldt.',
    diag_max_rounds_invalid:
      'Rundegrænsen skal være et heltal mellem 1 og 256.',
    error_round_failed: 'Runde {{round}} sluttede uden rapport.',
    error_invalid_result:
      'En runde returnerede en rapport, der ikke matcher skemaet.',
    error_args_invalid:
      'Målet er tomt, eller rundegrænsen er uden for 1..{{max}}.',
    error_aborted: 'Ralph-løkken blev stoppet.',
  },
  extReadAloud: {
    card_name: 'Oplæsning',
    card_summary:
      'Lyt til et enkelt assistentsvar, og stop afspilningen når som helst.',
    card_description:
      'Tilføjer knapperne Læs op og Stop oplæsning til færdige assistentsvar. Kun synlig tekst fra det ene valgte svar sendes til talesyntesen — omkringliggende beskeder, kodeblokke, tabeller, værktøjskald, ræsonnementer og skjulte felter sendes aldrig.',
    help_overview:
      'Enhedsstemmer holder talesyntesen på din maskine. Stemmer i Rox-skyen kræver udtrykkelig tilladelse.',
    listing_first_run: 'Stop aktuel oplæsning',
    action_read: 'Læs op',
    action_stop: 'Stop oplæsning',
    panel_settings: 'Oplæsning',
    tool_plan_title: 'Planlæg talesegmenter for én besked',
    perm_messages_read_reason:
      'Læs synlig tekst i det ene assistentsvar, du har valgt.',
    perm_connections_use_reason:
      'Syntetisér tale med stemmer i Rox-skyen, når dette er aktiveret.',
    setting_synthesizer_label: 'Stemmekilde',
    setting_voice_label: 'Stemme',
    setting_segment_seconds_label: 'Ønsket segmentlængde (sekunder)',
    synth_device: 'Denne enhed',
    synth_cloud: 'Rox-skyen',
    error_permission:
      'Oplæsning er slået fra. Tillad adgang til det valgte svar.',
    error_unavailable: 'Ingen talestemme er tilgængelig på denne enhed.',
    error_synthesis: 'Talesyntesen mislykkedes. Klik igen for at prøve igen.',
    diag_missing_message_read:
      'Tilladelsen messages.read er ikke givet; oplæsning kan ikke læse svar.',
    ui_stopped: 'Oplæsning stoppet',
    ui_started: 'Læser svar op',
  },
  extRussianGlossary: {
    card_name: 'Russiske forklaringer',
    card_summary:
      'Lokal russisk ordliste til kommandoer og tips i tredjepartsudvidelser med sammenligning af original og russisk.',
    card_description:
      'Viser en lokal russisk forklaring ved siden af den oprindelige engelske formulering for beskrivelser, kommandoer og tips i tredjepartsudvidelser. Kommandoer, flag, stier og produktnavne forbliver uændrede. Indbygget russisk i Rox afhænger ikke af denne udvidelse, og ingen logs, felter, beskeder eller kode sendes nogensinde til nogen oversætter.',
    help_overview:
      'Denne udvidelse anmoder om nul netværkstilladelser. Alle opslag i ordlisten forbliver lokalt i din profil.',
    listing_first_run: 'Åbn Russisk ordliste',
    panel_glossary: 'Russiske forklaringer',
    panel_settings: 'Russiske forklaringer',
    command_lookup: 'Slå russisk forklaring op',
    tool_glossary_lookup_title: 'Slå post op i russisk ordliste',
    setting_enabled_label: 'Vis russiske forklaringer på tredjepartskort',
    'setting_show-original-first_label':
      'Vis originaltekst før russisk formulering',
    setting_preserve_label: 'Ekstra navne, der skal forblive uændrede',
    setting_preserve_help:
      'Én identifikator eller ét brandnavn pr. linje (maks. 2.000 tegn).',
    ui_original_label: 'Original',
    ui_russian_label: 'Russisk forklaring',
    ui_no_translation: 'Ingen lokal russisk forklaring endnu',
    ui_privacy_note:
      'Kun lokal ordliste: ingen netværksadgang; logs, felter, beskeder og kode er udelukket.',
    error_not_eligible:
      'Udelukket kilde: logs, formularfelter, chatbeskeder og kode oversættes aldrig.',
    error_fragment_lost:
      'Den russiske formulering udelod en beskyttet kommando eller et beskyttet navn og blev afvist.',
    error_entry_too_long: 'Ordlistetekst er begrænset til 2.400 tegn.',
    diag_disabled_by_setting:
      'Russiske forklaringer er sat på pause i udvidelsens indstillinger.',
  },
  extSessionCollab: {
    card_name: 'Delte sessioner',
    card_summary:
      'Skrivebeskyttet deling, begrænset skriveadgang og forgrening af agentsessioner.',
    card_description:
      'Del en agentsession med en kollega med skrivebeskyttet adgang eller begrænset skriveadgang, og styr særskilt, om de må oprette deres egen kopi. Tilbagekaldelse af adgang lukker straks deres stream og blokerer fornyet adgang.',
    help_overview:
      'Åbn "Samarbejd" på en session, du ejer, for at administrere adgangsniveauer, tilladelse til kopiering og revisionshistorik. Deaktivering af udvidelsen fjerner samarbejdsknapperne, mens grundlæggende deling og eksisterende kopier forbliver intakte.',
    listing_first_run: 'Opret min kopi af en delt session',
    action_collaborate: 'Samarbejd',
    panel_collab: 'Sessionssamarbejde',
    panel_settings: 'Delte sessioner',
    command_fork_session: 'Opret min kopi (forgren session)',
    keyword_fork: 'forgren',
    keyword_share: 'del',
    tool_collab_status_title: 'Tjek samarbejdsstatus',
    perm_sessions_read_reason:
      'Læs sessionen og vis, hvem der har adgang til den.',
    perm_sessions_write_reason:
      'Opdatér delingsniveauer, tilbagekald adgang, eller indsend prompts med begrænset skriveadgang.',
    perm_sessions_start_reason:
      'Opret din egen kopi af en delt session, når forgrening er tilladt.',
    'setting_default-tier_label': 'Standard adgangsniveau',
    'setting_default-tier_help':
      'Indledende adgangsniveau ved deling af en session.',
    'setting_allow-fork-by-default_label':
      'Tillad oprettelse af kopi som standard',
    'setting_allow-fork-by-default_help':
      'Om nye delinger tillader kolleger at forgrene afsluttet historik.',
    'setting_share-ttl-hours_label': 'Standard udløbstid for deling (timer)',
    'setting_share-ttl-hours_help':
      'Antal timer indtil en deling udløber automatisk (0 betyder intet udløb, maks. 720).',
    'setting_max-active-shares_label': 'Maks. aktive delinger pr. session',
    'setting_max-active-shares_help':
      'Øvre grænse for aktive samarbejdspartnere pr. session, fra 1 til 100.',
    tier_view: 'Kun visning',
    tier_write: 'Begrænset skrivning',
    switch_fork: 'Tillad oprettelse af kopi',
    action_grant: 'Del adgang',
    action_fork: 'Opret min kopi',
    action_revoke: 'Tilbagekald adgang',
    ui_user_placeholder: 'Samarbejdspartners bruger-id…',
    ui_user_aria: 'Samarbejdspartners bruger-id',
    ui_shares_heading: 'Aktive samarbejdspartnere',
    ui_no_shares: 'Ingen aktive delinger for denne session.',
    ui_audit_heading: 'Adgangsrevisionslog',
    ui_no_audit: 'Ingen revisionshændelser registreret endnu.',
    ui_open_session_first:
      'Åbn en agentsession for at administrere samarbejde.',
    ui_fork_allowed_badge: 'Kopi tilladt',
    ui_fork_blocked_badge: 'Kopi deaktiveret',
    ui_diag_ok: 'Delte sessioner fungerer korrekt.',
    error_write_refused: 'Denne deling er kun til visning.',
    error_fork_refused: 'Ejeren har ikke tilladt kopier.',
    error_revoked: 'Adgangen til denne session blev tilbagekaldt.',
    error_expired: 'Denne deling er udløbet.',
    error_permission_denied:
      'Nødvendige sessionstilladelser mangler til samarbejde.',
    error_invalid_settings:
      'Indstillingerne for samarbejde er uden for de tilladte grænser.',
  },
  extSessionEnvironment: {
    card_name: 'Sessionsmiljø',
    card_summary:
      'Kør en sessions værktøjskald på en tilladt SSH-vært i en valgt mappe.',
    card_description:
      'Tilføjer en vælger til SSH-vært og arbejdsmappe i agentsessioner. Værtsaliaser skal udtrykkeligt stå på tilladelseslisten, og deres SSH-nøgler skal være fastgjort. Ved afbrydelse fejler værktøjskald rent, og intet falder nogensinde tilbage til lokal kørsel.',
    help_overview:
      'Tilføj SSH-værtsaliaser og SHA256-fingeraftryk i Indstillinger. Hvis SSH-forbindelsen falder ud, forbliver sessionen låst til den vært og afviser kørsel, indtil forbindelsen genoprettes eller ryddes af dig.',
    listing_first_run: 'Gennemse panelet Sessionsmiljø',
    adapter_ssh_env: 'Eksekverer til SSH-sessionsmiljø',
    action_choose_env: 'Vælg SSH-miljø',
    panel_environment: 'Sessionsmiljø',
    panel_settings: 'SSH-værter',
    perm_sessions_read_reason:
      'Læs den aktive agentsession og dens valg af miljø.',
    perm_sessions_write_reason:
      'Gem den valgte SSH-vært og mappe på sessionen.',
    perm_process_launch_reason:
      'Start den lokale OpenSSH-klient på den parrede skrivebordsmaskine.',
    perm_network_connect_reason:
      'Åbn kun en SSH-forbindelse til værter på tilladelseslisten.',
    perm_files_read_reason:
      'Læs værtsaliaser fra din SSH-konfiguration efter anmodning.',
    setting_hosts_label: 'Tilladte SSH-værtsaliaser',
    setting_hosts_help:
      'Kommaseparerede SSH-aliaser, der må vælges. Tom betyder ingen.',
    setting_host_keys_label: 'Fastgjorte SSH-værtsnøgler',
    setting_host_keys_help: 'Semikolonseparerede host=SHA256:... poster.',
    setting_connect_timeout_label: 'Forbindelsestimeout (ms)',
    label_local_machine: 'Lokal maskine',
    ui_host: 'Vært: {{host}}',
    ui_cwd: 'Mappe: {{cwd}}',
    ui_status_connected: 'Forbundet',
    ui_status_disconnected: 'Afbrudt (ingen lokal reservekørsel)',
    ui_status_revoked: 'Adgangsperiode tilbagekaldt',
    error_unreachable: 'Kan ikke nå {{host}}. Intet blev kørt lokalt.',
    error_host_key:
      'SSH-nøglen for {{host}} er ukendt eller ændret. Verificér fingeraftrykket først.',
    error_not_directory: '{{host}} har ingen sådan mappe.',
    error_unknown_host: 'Værten {{host}} står ikke på tilladelseslisten.',
    diag_no_hosts: 'Ingen SSH-værter står på tilladelseslisten endnu.',
    diag_missing_ssh_perms:
      'SSH-kørselstilladelser (process.launch / network.connect) er ikke givet.',
    ui_selected_toast: 'Sessionsmiljø opdateret',
  },
  extSessionHandoff: {
    card_name: 'Sessionsoverdragelse',
    card_summary:
      'Overdrag en valgt del af en session til en anden agent eller maskine med et link til originalen.',
    card_description:
      'Fortsæt arbejdet i en ny session hos en anden udbyder eller på en anden maskine. Vælg turintervallet, gennemgå hvad der medtages og udelades, og bekræft derefter. Gentagelse opretter ingen dubletter, og legitimationsoplysninger eller uautoriserede filer udelades altid.',
    help_overview:
      'Forhåndsvisningen viser alle udeladte legitimationsoplysninger og utilgængelige vedhæftninger, før du bekræfter overførslen.',
    listing_first_run: 'Start sessionsoverdragelse',
    panel_handoff: 'Overdrag',
    panel_settings: 'Sessionsoverdragelse',
    action_handoff_up_to_here: 'Overdrag hertil',
    command_start_handoff: 'Overdrag sessionsinterval',
    keyword_handoff: 'overdragelse',
    keyword_transfer: 'overførsel',
    tool_preview_title: 'Forhåndsvis sessionsoverdragelse',
    tool_start_title: 'Start bekræftet sessionsoverdragelse',
    perm_sessions_read_reason:
      'Læs det valgte turinterval i kildesessionen for at opbygge overdragelsesdokumentet.',
    perm_sessions_start_reason:
      'Åbn den modtagende session på den valgte agent eller maskine.',
    perm_files_read_reason:
      'Vedhæft filer fra det valgte interval, som du har tilladelse til at åbne.',
    'setting_default-target-agent_label': 'Standard målagent',
    'setting_include-tool-output_label':
      'Medtag værktøjsoutput i overdragelsesdokumentet',
    'setting_max-document-chars_label':
      'Maks. størrelse på overdragelsesdokument (tegn)',
    'setting_require-explicit-confirmation_label':
      'Kræv udtrykkelig bekræftelse før oprettelse af målsession',
    preview_title: 'Gennemgå overdragelsen',
    preview_excluded: 'Udeladt',
    preview_confirm: 'Bekræft overdragelse',
    status_created: 'Overdraget',
    status_picked_up: 'Modtaget',
    status_failed: 'Ikke modtaget',
    card_from: 'Fortsat fra {{session}}',
    card_to: 'Fortsat i {{session}}',
    excluded_credential: 'Ligner legitimationsoplysninger',
    excluded_no_access: 'Ingen adgang til denne fil',
    excluded_too_large:
      'Afkortet for at passe inden for dokumentets størrelsesgrænse',
    error_confirmation_required:
      'Udtrykkelig brugerbekræftelse kræves før overdragelse.',
    error_permission_denied:
      'Udvidelsen har ikke tilladelse til denne overdragelse.',
  },
  extSessionResume: {
    card_name: 'Sessionsgenoptagelse',
    card_summary: 'Fortsætter en tur, der blev afbrudt af en genstart.',
    card_description:
      'Når en genstart afbryder en agent midt i en tur, fortsætter Rox den tur én gang automatisk. Hvis den samme tur fejler anden gang, beder Rox om udtrykkelig manuel bekræftelse, så der ikke kan opstå en uendelig løkke.',
    help_overview:
      'Automatisk genoptagelse kører højst én gang pr. afbrydelseskæde. Efter en anden fejl vælger du selv, hvilke sessioner der skal fortsættes eller afvises.',
    listing_task: 'Gendan afbrudte ture efter genstart',
    listing_example:
      'Genoptag automatisk en afbrudt tur én gang, og bed om bekræftelse efter en anden fejl.',
    listing_cap_auto_once:
      'Automatisk idempotent gendannelse én gang efter en genstart',
    listing_cap_no_loop:
      'Anden fejl kræver udtrykkelig manuel bekræftelse (ingen uendelig løkke)',
    listing_cap_recovery_card:
      'Gendannelseskort til at fortsætte valgte sessioner eller afvise dem',
    listing_first_run: 'Fortsæt afbrudte sessioner',
    kw_resume: 'genoptag',
    kw_recovery: 'gendannelse',
    kw_restart: 'genstart',
    tool_resume_status_title: 'Status for sessionsgenoptagelse',
    panel_recovery: 'Afbrudte sessioner',
    panel_settings: 'Sessionsgenoptagelse',
    command_continue_interrupted: 'Fortsæt afbrudte sessioner',
    perm_sessions_read_reason:
      'Find sessioner, hvis seneste tur blev afbrudt af en genstart.',
    perm_sessions_write_reason:
      'Send én fortsættelsesprompt for at genoptage en afbrudt session.',
    setting_policy_label: 'Efter en genstart',
    setting_policy_help:
      'Hvad der skal ske, når en sessionstur afbrydes for første gang.',
    setting_policy_resume: 'Fortsæt automatisk én gang',
    setting_policy_ask: 'Spørg mig, før der fortsættes',
    setting_policy_off: 'Gør intet',
    'setting_repeat-policy_label': 'Efter en anden fejl',
    'setting_repeat-policy_help':
      'Hvad der skal ske, hvis en genoptaget tur afbrydes igen.',
    'setting_repeat-policy_ask': 'Kræv udtrykkelig bekræftelse',
    'setting_repeat-policy_off': 'Stop og ryd markør',
    setting_concurrency_label: 'Samtidige gendannelser',
    setting_concurrency_help:
      'Maksimalt antal afbrudte sessioner, der genoptages samtidig (1-4).',
    'setting_selection-limit_label': 'Grænse for individuelt valg',
    'setting_selection-limit_help':
      'Maksimalt antal sessioner vist enkeltvis på gendannelseskortet (1-50).',
    ui_card_title: 'Fortsæt afbrudte sessioner?',
    ui_card_continue: 'Fortsæt valgte',
    ui_card_dismiss: 'Fortsæt ikke',
    ui_no_interrupted: 'Ingen afbrudte sessioner afventer gendannelse.',
    ui_resume_confirmed: 'Valgte sessioner er sat i kø til fortsættelse.',
    ui_resume_dismissed: 'Afbrudte sessioner blev afvist.',
    'ui_status_awaiting-decision': 'Afventer bekræftelse',
    ui_status_queued: 'I kø',
    ui_status_resuming: 'Fortsætter',
    ui_status_resumed: 'Fortsat',
    ui_status_failed: 'Kunne ikke fortsætte',
    aria_recovery_card: 'Beslutningskort for sessionsgendannelse',
    aria_recovery_panel: 'Sidepanel for afbrudte sessioner',
    aria_settings_page: 'Indstillinger for sessionsgenoptagelse',
    aria_select_session: 'Vælg sessionen {{title}} for at fortsætte',
    aria_continue_selected: 'Fortsæt valgte afbrudte sessioner',
    aria_dismiss_all: 'Fortsæt ikke afbrudte sessioner',
    diag_sessions_read_missing: 'Tilladelsen sessions.read er tilbagekaldt.',
    diag_sessions_write_missing:
      'Tilladelsen sessions.write er tilbagekaldt; sessioner kan ikke genoptages.',
    diag_concurrency_invalid:
      'Samtidige gendannelser skal være et heltal mellem 1 og 4.',
    error_busy: 'Sessionen kører allerede.',
    error_failed: 'Kunne ikke fortsætte: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Sessionssøgning',
    card_summary:
      'Find tidligere agentsessioner efter frase inden for din adgang.',
    card_description:
      'Lader dig og agenten søge i tidligere sessioner efter frase og hoppe direkte til den fundne besked. Resultater og forslag til autofuldførelse kommer kun fra sessioner, du allerede kan åbne.',
    help_overview:
      'Brug søgekommandoen, eller lad agenten kalde værktøjer til sessionssøgning. Fremmede sessioner vises aldrig i resultater eller forslag, og indbygget Rox-søgning forbliver tilgængelig, hvis udvidelsen deaktiveres.',
    listing_first_run: 'Åbn sessionssøgning',
    panel_results: 'Sessionssøgning',
    panel_settings: 'Sessionssøgning',
    command_open_search: 'Søg i tidligere sessioner',
    keyword_search: 'søg',
    keyword_history: 'historik',
    tool_session_search_title: 'Søg i tidligere sessioner',
    tool_session_event_search_title: 'Søg i sessionsbeskeder',
    tool_session_event_read_title: 'Læs funden besked',
    perm_sessions_read_reason:
      'Find tidligere beskeder efter frase i sessioner, du allerede kan åbne.',
    'setting_max-search-results_label': 'Maks. resultater',
    'setting_max-search-results_help':
      'Øvre grænse for returnerede træffere pr. forespørgsel, fra 1 til 100.',
    'setting_search-timeout-ms_label': 'Søgningstimeout (ms)',
    'setting_search-timeout-ms_help':
      'Maksimal ventetid på søgeresultater, fra 1000 til 30000 ms.',
    setting_scope_label: 'Søgeområde',
    setting_scope_help:
      'Begræns træffere til det aktuelle projekt, eller søg på tværs af alle sessioner, du kan åbne.',
    setting_scope_same_project: 'Kun samme projekt',
    setting_scope_all_accessible: 'Alle tilgængelige sessioner',
    'setting_highlight-context-lines_label': 'Kontekstlinjer omkring træffer',
    'setting_highlight-context-lines_help':
      'Antal omkringliggende linjer vist i forhåndsvisninger, fra 1 til 10.',
    ui_query_placeholder: 'Søg i beskeder fra tidligere sessioner…',
    ui_query_aria: 'Søg i tidligere sessioner efter frase',
    ui_search_button: 'Søg',
    ui_suggestions_label: 'Forslag',
    ui_results_count: '{{count}} træffere',
    ui_jump_to_message: 'Hop til besked',
    ui_selected_message: 'Valgte besked {{messageId}} i {{sessionId}}',
    ui_empty_results: 'Intet fundet. Indsnævr frasen, eller udvid søgeområdet.',
    ui_capped_results: 'For mange resultater. Indsnævr frasen.',
    ui_recent_queries: 'Seneste søgninger',
    ui_clear_recent: 'Ryd seneste søgninger',
    ui_scope_badge: 'Område: {{scope}}',
    ui_diag_ok: 'Sessionssøgning fungerer korrekt.',
    error_not_found: 'Intet fundet, eller sessionen er utilgængelig.',
    error_permission_denied:
      'Læsetilladelse til sessioner kræves for at søge i tidligere sessioner.',
    error_invalid_settings:
      'Søgeindstillingerne er uden for de tilladte grænser.',
  },
  extSharedNotes: {
    card_name: 'Delte noter',
    card_summary:
      'Redigér Markdown-noter i samtaler, og gennemgå agentens ændringer, før de anvendes.',
    card_description:
      'Tilføjer et redigerbart Markdown-notekort i samtaler samt et sidepanel til forslag. Agenter foreslår blokopdelte redigeringer i stedet for at overskrive direkte. Flere deltagere kan acceptere uafhængige forslag og fortryde den seneste redigering uden at miste andre.',
    help_overview:
      'Åbn en note, eller bed en agent om at foreslå ændringer. Acceptér, afvis, fortryd eller gendan hver blokredigering uafhængigt.',
    listing_first_run: 'Åbn delte noter',
    panel_proposals: 'Redigeringsforslag',
    panel_settings: 'Delte noter',
    action_review_proposals: 'Gennemgå redigeringsforslag',
    command_open_notes: 'Åbn delte noter',
    tool_notes_read_title: 'Læs delt note',
    tool_notes_propose_title: 'Foreslå noteredigering',
    tool_notes_resolve_title: 'Afslut noteforslag',
    perm_sessions_read_reason:
      'Læs den aktive sessions kontekst for at tilknytte notekort og kontrollere adgang.',
    perm_messages_write_reason:
      'Indsæt eller opdatér det delte notekort i samtalen.',
    perm_documents_read_reason:
      'Læs Markdown-dokumenter for at beregne blokforskelle til forslag.',
    perm_documents_write_reason:
      'Anvend en foreslået redigering på et dokument, først når du accepterer den.',
    'setting_agent-edits-require-review_label':
      'Agentredigeringer kræver gennemsyn',
    'setting_agent-edits-require-review_help':
      'Behold agentændringer som forslag, indtil en deltager accepterer dem.',
    'setting_autosave-delay-ms_label':
      'Forsinkelse for automatisk lagring (ms)',
    'setting_max-proposal-bytes_label': 'Maksimal forslagsstørrelse (bytes)',
    ui_accept: 'Acceptér',
    ui_reject: 'Afvis',
    ui_undo: 'Fortryd',
    ui_redo: 'Gentag',
    ui_status_pending: 'Foreslået',
    ui_status_accepted: 'Accepteret',
    ui_status_rejected: 'Afvist',
    ui_status_undone: 'Fortrudt',
    ui_empty: 'Ingen redigeringsforslag til denne note endnu',
    ui_resolved_by: 'Behandlet af {{actor}}',
    error_proposal_stale:
      'Noten blev ændret, efter dette forslag blev oprettet.',
    error_proposal_not_pending: 'Dette forslag afventer ikke længere.',
    error_version_conflict:
      'Forslaget er blevet ændret. Genindlæs det, før du fortsætter.',
    error_nothing_to_undo:
      'Dette forslag har ingen accepteret ændring at fortryde.',
    error_undo_conflict:
      'En senere redigering har ændret samme blok. Selektiv fortrydelse er blokeret.',
    error_forbidden: 'Du har ikke redigeringstilladelse til denne note.',
    error_proposal_too_large:
      'Forslaget overskrider den konfigurerede størrelsesgrænse.',
    diag_missing_sessions_read:
      'Delte noter kræver sessions.read for at bestemme notekonteksten.',
  },
  extSideChat: {
    card_name: 'Sidesamtale',
    card_summary:
      'Forgren samtalen ved den aktuelle besked og fortsæt ved siden af den.',
    card_description:
      'Kommandoen /side kopierer samtalen op til den aktuelle besked ind i en sidesamtale ved siden af hoveddialogen. Svar i sidegrenen, og vend tilbage når som helst uden at ændre hoveddialogen.',
    help_overview:
      'Kør /side, eller vælg "Forgren her" på en besked. Sidesamtalen bevarer et link til kildebeskeden; deaktivering af udvidelsen lukker sidepanelet, mens oprettede samtaler bevares.',
    listing_first_run: 'Start en sidesamtale (/side)',
    command_side: 'Sidesamtale (/side)',
    keyword_side: 'side',
    keyword_branch: 'forgren',
    action_branch_here: 'Forgren her til sidesamtale',
    panel_side_pane: 'Sidesamtale',
    panel_side_list: 'Sidesamtaler',
    panel_settings: 'Sidesamtale',
    tool_side_branch_title: 'Forgren til sidesamtale',
    perm_sessions_read_reason:
      'Læs kildesamtalens historik frem til forgreningsbeskeden.',
    perm_sessions_start_reason: 'Opret en ny sidesamtale ejet af dig.',
    perm_sessions_write_reason:
      'Send svar i sidesamtalen uden at ændre hoveddialogen.',
    'setting_list-visible-rows_label': 'Synlige rækker i sideliste',
    'setting_list-visible-rows_help':
      'Hvor mange sidesamtaler der vises før rulning, fra 1 til 25.',
    'setting_auto-focus-side_label': 'Fokusér sidepanelet efter /side',
    'setting_auto-focus-side_help':
      'Flyt automatisk markørfokus ind i sidesamtalens skrivefelt.',
    'setting_max-links-per-source_label': 'Maks. sidegrene pr. samtale',
    'setting_max-links-per-source_help':
      'Grænse for gemte sidelinks pr. kildesamtale, fra 1 til 100.',
    ui_backlink: 'Forgrenet fra {{sourceId}} ved besked {{messageId}}',
    ui_return_main: 'Tilbage til hoveddialog',
    ui_reply_placeholder: 'Svar i sidesamtale…',
    ui_reply_aria: 'Svarbesked i sidesamtale',
    ui_send_reply: 'Send',
    ui_empty_list: 'Ingen sidesamtaler forgrenet fra denne dialog endnu.',
    ui_open_side: 'Åbn',
    ui_no_active_side: 'Kør /side på en samtalebesked for at åbne en sidegren.',
    ui_diag_ok: 'Sidesamtale fungerer korrekt.',
    error_no_turn: 'Denne samtale har ingen beskeder at forgrene fra.',
    error_side_source: 'En sidesamtale kan ikke starte en ny sidesamtale.',
    error_subagent_source:
      'En underagentsamtale kan ikke starte en sidesamtale.',
    error_create_failed: 'Kunne ikke oprette sidesamtalen. Prøv igen.',
    error_permission_denied:
      'Nødvendige sessionstilladelser mangler til sidesamtaler.',
    error_invalid_settings:
      'Indstillingerne for sidesamtaler er uden for de tilladte grænser.',
  },
  extSpecialists: {
    card_name: 'Specialister',
    card_summary:
      'Selvstændigt katalog over specialistassistenter med isolerede samtaler, projektroller og personlig hukommelse.',
    card_description:
      'Opret dedikerede specialister til tilbagevendende arbejdsområder. Hver specialist har isolerede instruktioner, privat hukommelse, tilknyttede projekter og sin egen samtaleliste. Deaktivering af udvidelsen gendanner standardnavigationen for Agenter og bevarer alle samtaler og gemte data.',
    help_overview:
      'Deaktivering af Specialister gendanner standardnavigationen uden at miste samtaler eller specialisthukommelse. Sletning af udvidelsesdata rydder gemte specialistposter særskilt.',
    listing_first_run: 'Åbn Specialister',
    panel_specialists: 'Specialister',
    panel_settings: 'Specialister',
    action_assign_specialist: 'Tildel til specialist',
    command_new_specialist: 'Opret specialist',
    tool_read_state_title: 'Læs specialiststatus',
    tool_update_state_title: 'Opdatér specialiststatus',
    perm_sessions_read_reason: 'Vis og afgræns agentsamtaler pr. specialist.',
    perm_sessions_write_reason:
      'Tilknyt og arkivér samtaler, der tilhører en specialist.',
    perm_sessions_start_reason:
      'Start nye samtaler med den valgte specialists instruktioner.',
    perm_profile_read_reason:
      'Hold specialistkataloger og hukommelse afgrænset til den aktive profil.',
    'setting_auto-complete-days_label':
      'Markér inaktive specialistsamtaler som fuldførte efter (dage)',
    'setting_auto-archive-enabled_label':
      'Arkivér fuldførte samtaler automatisk',
    'setting_auto-archive-days_label':
      'Arkivér fuldførte samtaler efter (dage)',
    ui_empty: 'Ingen specialister oprettet i denne profil endnu',
    ui_projects: 'Tilknyttede projekter',
    ui_conversations: 'Samtaler',
    error_project_already_owned:
      'Dette projekt har allerede en ejerspecialist.',
    error_state_conflict:
      'Specialiststatus blev ændret samtidigt. Genindlæs, og prøv igen.',
    error_memory_full: 'Specialisthukommelsen er begrænset til 3.000 tegn.',
    error_settings_invalid_json:
      'Specialistindstillinger skal være et gyldigt JSON-objekt.',
    error_session_unbound: 'Denne samtale er ikke tilknyttet nogen specialist.',
    diag_missing_sessions_read:
      'Specialister kræver sessions.read for at isolere samtaler pr. specialist.',
  },
  extSubagentClaudeCode: {
    card_name: 'Claude Code-underagent',
    card_summary: 'Delegér én opgave til Claude Code.',
    card_description:
      'Overdrag én selvstændig opgave til en ny, ikke-vedvarende Claude Code-kørsel i sessionsmappen. Delegeringer deler ingen historik, og stderr kommer aldrig ind i sessionen.',
    help_overview:
      'Hver opgave kører én gang i en ny proces uden gemt session. Opgaver deler ingen historik. Filer ændret før en annullering gendannes ikke.',
    listing_task: 'Delegér én opgave til Claude Code',
    listing_example:
      'Kør to isolerede Claude Code-delegeringer uden delt historik og uden lækage fra stderr.',
    listing_cap_one_shot: 'Ny ikke-vedvarende proces pr. delegeret opgave',
    listing_cap_no_history: 'Ingen delt historik og ingen lækage fra stderr',
    listing_cap_isolation:
      'Klar godkendelsesafvisning; ingen Rox-tokens eller ekstra dataadgang',
    listing_first_run: 'Annuller aktiv Claude Code-delegering',
    kw_claude: 'claude',
    kw_subagent: 'underagent',
    kw_delegate: 'delegér',
    kw_cancel: 'annuller',
    tool_subagent_claude_code_title: 'Claude Code-underagent',
    adapter_claude_title: 'Headless CLI-adapter til Claude Code',
    command_cancel_delegation: 'Annuller Claude Code-delegering',
    panel_settings: 'Claude Code-underagent',
    perm_sessions_read_reason:
      'Kontrollér adgang til den kaldende session og registrér delegeringshistorik.',
    perm_process_launch_reason:
      'Start den tilladte Claude Code CLI på din maskine for hver delegeret opgave.',
    perm_agents_delegate_reason:
      'Delegér én selvstændig opgave fra den aktuelle agentsession.',
    'setting_executable-path_label': 'Sti til Claude Code CLI',
    'setting_executable-path_help':
      'Skal pege på en tilladt claude-binærfil på sessionsmaskinen.',
    setting_model_label: 'Model',
    setting_model_help:
      'Lad feltet stå tomt for at bruge Claude Codes egne modelindstillinger.',
    'setting_permission-mode_label': 'Tilladelsestilstand',
    'setting_permission-mode_help':
      'Ikke-interaktiv tilladelsestilstand for headless-kørsler i Claude Code.',
    'setting_permission-mode_dont-ask':
      'Afvis alt, der ikke allerede er tilladt',
    'setting_permission-mode_accept-edits':
      'Acceptér filredigeringer, afvis andre anmodninger',
    'setting_permission-mode_auto': 'Lad Claude Codes klassifikator beslutte',
    'setting_permission-mode_plan': 'Planlæg kun og returnér planen',
    'setting_permission-mode_bypass':
      'Spring tilladelsestjek over (kræver maskintilladelse til omgåelse)',
    'setting_dispose-grace-ms_label': 'Afslutningsfrist (ms)',
    'setting_dispose-grace-ms_help':
      'Ventetid før en annulleret Claude Code-proces tvangslukkes (500-30000).',
    ui_status_running: 'Kører',
    ui_status_completed: 'Fuldført',
    ui_status_error: 'Mislykkedes',
    ui_status_aborted: 'Annulleret',
    ui_cancel: 'Annuller',
    ui_cancel_requested:
      'Annullering anmodet for den delegerede Claude Code-opgave.',
    ui_no_active_delegation: 'Ingen aktiv Claude Code-delegering at annullere.',
    aria_delegation_card: 'Resultat af Claude Code-underagentdelegering',
    aria_cancel_delegation: 'Annuller denne delegerede Claude Code-opgave',
    aria_settings_page: 'Indstillinger for Claude Code-underagent',
    diag_sessions_read_missing: 'Tilladelsen sessions.read er tilbagekaldt.',
    diag_process_launch_missing:
      'Tilladelsen process.launch er ikke givet på denne maskine.',
    diag_executable_invalid:
      'Den eksekverbare sti skal pege på den tilladte claude CLI.',
    diag_grace_invalid: 'Afslutningsfristen skal være mellem 500 og 30000 ms.',
    error_executable_missing: 'Claude Code CLI blev ikke fundet på {{path}}.',
    error_not_signed_in:
      'Claude Code er ikke logget ind på denne maskine. Log ind, og prøv igen.',
    error_failed:
      'Claude Code stoppede, før der blev givet et svar ({{stage}}, {{category}}).',
    error_aborted: 'Den delegerede Claude Code-opgave blev annulleret.',
    error_executor_unavailable: 'Denne session har ingen tilsluttet maskine.',
  },
  extSubagentCodex: {
    card_name: 'Codex-underagent',
    card_summary: 'Delegér én opgave til Codex via dets app-server.',
    card_description:
      'Overdrag én selvstændig opgave til en ny Codex-kørsel i sessionsmappen. Sessionen modtager kun det endelige svar eller en kort fejlmeddelelse. Codex bruger sit eget login og sine egne indstillinger.',
    help_overview:
      'Hver opgave kører én gang i en midlertidig Codex-tråd. Der er ingen opfølgning og ingen genoptagelse. Annullering stopper kun den delegerede opgave.',
    listing_task: 'Delegér én opgave til Codex',
    listing_example:
      'Kør en fokuseret opgave i en midlertidig Codex-tråd og returnér kun det endelige svar.',
    listing_cap_one_shot: 'Midlertidig engangstråd i app-server pr. opgave',
    listing_cap_cancel: 'Annullering stopper kun den delegerede kørsel',
    listing_cap_isolation:
      'Ingen Rox-tokens eller ekstra dataadgang sendes til underkørslen',
    listing_first_run: 'Annuller aktiv Codex-delegering',
    kw_codex: 'codex',
    kw_subagent: 'underagent',
    kw_delegate: 'delegér',
    kw_cancel: 'annuller',
    tool_subagent_codex_title: 'Codex-underagent',
    adapter_codex_title: 'Codex CLI app-server-adapter',
    command_cancel_delegation: 'Annuller Codex-delegering',
    panel_settings: 'Codex-underagent',
    perm_sessions_read_reason:
      'Kontrollér adgang til den kaldende session og registrér delegeringshistorik.',
    perm_process_launch_reason:
      'Start den tilladte Codex CLI på din maskine for hver delegeret opgave.',
    perm_agents_delegate_reason:
      'Delegér én selvstændig opgave fra den aktuelle agentsession.',
    'setting_executable-path_label': 'Sti til Codex CLI',
    'setting_executable-path_help':
      'Skal pege på en tilladt codex-binærfil på sessionsmaskinen.',
    setting_model_label: 'Model',
    setting_model_help:
      "Lad feltet stå tomt for at bruge Codex' egne modelindstillinger.",
    'setting_permission-mode_label': 'Godkendelsestilstand',
    'setting_permission-mode_help':
      'Ikke-interaktiv godkendelsespolitik sendt til Codex thread/start.',
    'setting_permission-mode_never':
      'Spørg aldrig (blokerede handlinger fejler i Codex)',
    'setting_permission-mode_approve':
      'Lad Codex gennemgå sine egne anmodninger',
    'setting_permission-mode_bypass':
      'Spring godkendelser og sandkasse over (kræver maskintilladelse til omgåelse)',
    'setting_dispose-grace-ms_label': 'Afslutningsfrist (ms)',
    'setting_dispose-grace-ms_help':
      'Ventetid før en annulleret Codex-proces tvangslukkes (500-30000).',
    ui_status_running: 'Kører',
    ui_status_completed: 'Fuldført',
    ui_status_error: 'Mislykkedes',
    ui_status_aborted: 'Annulleret',
    ui_cancel: 'Annuller',
    ui_cancel_requested: 'Annullering anmodet for den delegerede Codex-opgave.',
    ui_no_active_delegation: 'Ingen aktiv Codex-delegering at annullere.',
    aria_delegation_card: 'Resultat af Codex-underagentdelegering',
    aria_cancel_delegation: 'Annuller denne delegerede Codex-opgave',
    aria_settings_page: 'Indstillinger for Codex-underagent',
    diag_sessions_read_missing: 'Tilladelsen sessions.read er tilbagekaldt.',
    diag_process_launch_missing:
      'Tilladelsen process.launch er ikke givet på denne maskine.',
    diag_executable_invalid:
      'Den eksekverbare sti skal pege på den tilladte codex CLI.',
    diag_grace_invalid: 'Afslutningsfristen skal være mellem 500 og 30000 ms.',
    error_executable_missing: 'Codex CLI blev ikke fundet på {{path}}.',
    error_not_signed_in:
      'Codex er ikke logget ind på denne maskine. Kør codex login og prøv igen.',
    error_failed:
      'Codex stoppede, før der blev givet et svar ({{stage}}, {{category}}).',
    error_aborted: 'Den delegerede Codex-opgave blev annulleret.',
    error_executor_unavailable: 'Denne session har ingen tilsluttet maskine.',
  },
  extTeamTasks: {
    card_name: 'Teamopgaver',
    card_summary:
      'Delegér en opgave til en agent fra en forudindstilling og følg kørslen på opgaven.',
    card_description:
      'Tilføjer handlingen Delegér med genanvendelige forudindstillinger, et panel med tilknyttede agentkørsler på hver opgave og en handling, der åbner kørselsresultatet ved siden af opgaven. Én delegering starter én kørsel.',
    listing_task: 'Delegér opgaver til agenter',
    listing_first_run: 'Delegér den aktuelle opgave',
    action_delegate_task: 'Delegér til agent',
    action_attach_to_task: 'Vedhæft til den åbne opgave',
    action_open_result_beside: 'Åbn resultat ved siden af',
    action_detach: 'Frigør',
    panel_task_runs: 'Agentkørsler',
    panel_empty: 'Ingen agentkørsler på denne opgave endnu.',
    panel_presets: 'Forudindstillinger for delegering',
    presets_empty: 'Ingen forudindstillinger endnu.',
    command_delegate_current_task: 'Delegér aktuel opgave til agent',
    setting_delegation_presets_label: 'Forudindstillinger for delegering',
    setting_delegation_presets_help:
      'Hver forudindstilling angiver en agentkollega og valgfrie instruktioner. Delegér bruger den første forudindstilling.',
    setting_advance_status_label: 'Flyt opgaven til I gang ved delegering',
    perm_tasks_read_reason: 'Vis opgaven og dens tilknyttede agentkørsler.',
    perm_tasks_write_reason:
      'Skift opgavestatus og tilknyt kørsler til opgaven.',
    perm_sessions_read_reason: 'Vis live kørselsstatus på opgaven.',
    perm_sessions_start_reason: 'Start én agentkørsel til en delegeret opgave.',
    status_starting: 'Starter',
    status_working: 'Arbejder',
    status_idle: 'Inaktiv',
    status_completed: 'Fuldført',
    status_failed: 'Mislykkedes',
    toast_delegated: 'Delegeret med forudindstillingen {{preset}}',
    toast_attached: 'Session tilknyttet opgaven',
    error_preset_not_found:
      'Opret først en forudindstilling for delegering i Indstillinger.',
    error_no_current_task: 'Åbn en opgave først.',
    error_session_not_attached: 'Denne opgave har ingen agentkørsel endnu.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Læs dokumenter og tabeller i Tencent Docs fra Rox via den officielle MCP-server.',
    card_description:
      'Forbind din Tencent Docs-konto. Agenten læser de dokumenter og tabeller, du kan åbne. Redigering forbliver slået fra, indtil du skifter adgangstilstand til læse og skrive.',
    listing_first_run: 'Forbind Tencent Docs',
    account_title: 'Tencent Docs-konto',
    tool_read_table_title: 'Læs Tencent Docs-tabel',
    tool_call_tool_title: 'Kald Tencent Docs MCP-værktøj',
    action_connect: 'Forbind Tencent Docs',
    action_reconnect: 'Forbind igen',
    action_sign_out: 'Log ud',
    action_retry: 'Prøv igen',
    action_cancel: 'Annuller',
    action_open: 'Åbn godkendelsesside',
    status_connected: 'Forbundet',
    status_disconnected: 'Ikke forbundet',
    status_connecting: 'Forbinder',
    status_reconnect: 'Forbind igen',
    status_unavailable: 'Utilgængelig',
    mode_read_only: 'Skrivebeskyttet',
    mode_read_write: 'Læs og skriv',
    setting_access_mode_label: 'Adgangstilstand',
    setting_access_mode_help:
      'Skrivebeskyttet blokerer alle redigeringsværktøjer, før noget API-kald forlader Rox.',
    perm_network_reason:
      'Opret forbindelse til den officielle Tencent Docs MCP-server på docs.qq.com.',
    perm_read_reason: 'Læs dokumenter og tabeller, som din konto kan åbne.',
    perm_connect_reason: 'Log ind på Tencent Docs via din Rox MCP-forbindelse.',
    error_read_only:
      'Skrivebeskyttet tilstand er slået til. Redigeringen blev stoppet før nogen forespørgsel til Tencent Docs.',
    error_unknown_tool:
      'Dette værktøj er ikke klassificeret som skrivebeskyttet, så skrivebeskyttet tilstand blokerer det.',
    error_auth_incomplete: 'Godkendelsen blev ikke fuldført. Prøv igen.',
    error_unavailable: 'Tencent Docs kan ikke nås lige nu.',
    help_sign_out:
      'Log ud sletter tilladelsen gemt i Rox. Tencent Docs har intet tilbagekaldelsesslutpunkt, så fjern også appen i dine Tencent Docs-indstillinger.',
    help_browser: 'Fuldfør godkendelsen i en browser på denne computer.',
  },
  extThemeCheck: {
    card_name: 'Tematjek',
    card_summary:
      'Forhåndsvis Rox-designtokens, overflader, tilstande og WCAG-kontrast uden at ændre dit hovedtema.',
    card_description:
      'Viser semantiske Rox-tokens, eksempeloverflader og interaktive tilstande side om side med WCAG-kontrastforhold for hvert par. Din aktive temaindstilling ændres aldrig; lukning af forhåndsvisningen gendanner alle oprindelige tokens.',
    help_overview:
      'Luk forhåndsvisningspanelet eller deaktivér udvidelsen for straks at gendanne dit oprindelige tema.',
    listing_first_run: 'Åbn Tematjek',
    panel_theme_check: 'Tematjek',
    panel_settings: 'Tematjek',
    command_open_theme_check: 'Åbn Tematjek',
    perm_profile_read_reason:
      'Læs profilens temakatalog for at forhåndsvise tokens og beregne kontrast.',
    setting_threshold_label: 'Kontrastgrænse',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label':
      'Forhåndsvis på tværs af det aktuelle vindue',
    'setting_apply-preview-to-app_help':
      'Forhåndsvis midlertidigt tokens på vinduesroden, indtil panelet lukkes.',
    'setting_include-large-text_label': 'Tjek også par til stor tekst (3.0:1)',
    ui_surfaces: 'Overflader og tilstande',
    ui_token_sheet: 'Kontrastoversigt for tokens',
    ui_problems: 'Kontrastproblemer',
    ui_no_problems: 'Alle tjekkede tokenpar opfylder grænsen',
    ui_low_contrast: 'Lav kontrast: {{ratio}} ud af krævede {{threshold}}',
    ui_close_preview: 'Luk forhåndsvisning',
    error_theme_invalid:
      'Dette tema bestod ikke ThemeV3-valideringen og kan ikke forhåndsvises.',
    error_color_unparsed: 'Denne farveværdi kunne ikke fortolkes.',
    error_owner_conflict:
      'En anden forhåndsvisningssession ejer i øjeblikket vinduesforhåndsvisningen.',
    diag_preview_stuck:
      'En aktiv forhåndsvisning var stadig åben og kan gendannes sikkert.',
  },
  extVoiceInput: {
    card_name: 'Stemmeinput',
    card_summary:
      'Diktér til enhver kladde med lokal talegenkendelse eller godkendt transskribering i Rox-skyen.',
    card_description:
      'Tilføjer udbydervalg (lokal skrivebordsgenkender eller Rox-skyen /dictation/transcribe), mikrofonvælger og transskribering af lydfiler direkte til din aktive kladde. Uden din tilladelse forbliver mikrofonen slukket, og ingen lyd forlader din enhed.',
    help_overview:
      'Udbyderen vælges, før optagelsen starter, og skifter aldrig lydløst til skyen, hvis lokal genkendelse fejler.',
    listing_first_run: 'Transskribér en lydfil til kladde',
    panel_settings: 'Stemmeinput',
    command_transcribe_file: 'Transskribér lydfil til kladde',
    action_dictate: 'Diktér til kladde',
    adapter_local_recognizer: 'Lokal talegenkender',
    perm_files_read_reason: 'Læs en brugervalgt lydfil til transskribering.',
    perm_network_connect_reason:
      'Send kun lyd til /dictation/transcribe med dit udtrykkelige samtykke til skyen.',
    perm_connections_use_reason:
      'Brug det godkendte dikteringsslutpunkt i Rox-skyen.',
    perm_profile_read_reason: 'Læs profilens præferencer for stemmeinput.',
    setting_provider_label: 'Genkendelsesudbyder',
    setting_language_label: 'Sprog (ISO 639-1 eller auto)',
    setting_device_label: 'Mikrofonenhed',
    setting_cloud_consent_label:
      'Tillad upload af lyd til Rox-skyen (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Slået fra som standard. Uden samtykke forlader lyd aldrig din enhed.',
    provider_auto: 'Automatisk (lokal først)',
    provider_local: 'På denne computer',
    provider_cloud: 'Rox-skyen',
    error_permission_microphone:
      'Mikrofonadgang er slået fra. Tillad den for at diktere.',
    error_permission_upload:
      'Upload af lyd til skyen er slået fra. Giv samtykke, eller skift til lokal genkendelse.',
    error_recording_too_long: 'Optagelsen overskrider grænsen på 299 sekunder.',
    error_recording_too_large: 'Optagelsen overskrider grænsen på 8 MiB.',
    error_model_missing: 'Den lokale talemodel er ikke klargjort endnu.',
    diag_no_provider_ready:
      'Hverken lokal model eller godkendt upload til skyen er aktiveret.',
    ui_transcript_inserted: 'Transskription indsat i kladde',
  },
  extWorkCost: {
    card_name: 'Arbejdsomkostninger',
    card_summary:
      'Omkostning for et trin, en hel session og dens underopgaver.',
    card_description:
      'Viser, hvad hvert trin i en agentsession kostede, sessionens total og totalen inkl. underopgaver. Hvert tal angiver takstversion og valuta samt opdeler cachede tokens. En delt underopgave tælles kun én gang. Modeller uden kendt pris markeres tydeligt som uden pris.',
    help_overview:
      'Tallene stammer udelukkende fra Rox-forbrugsdata og gældende prisregistre. De udgør ikke en faktura.',
    listing_first_run: 'Åbn arbejdsomkostninger',
    panel_cost: 'Arbejdsomkostninger',
    panel_settings: 'Arbejdsomkostninger',
    action_show_cost: 'Vis arbejdsomkostninger',
    tool_cost_status_title: 'Gennemse sessionens arbejdsomkostninger',
    perm_sessions_read_reason:
      'Læs forbrugsdata for din agentsession, gældende takstversion og links til undersessioner.',
    perm_profile_read_reason:
      'Læs profilens prismetadata og præferencer for visningsvaluta.',
    'setting_show-chip_label': 'Vis omkostningsmærke',
    'setting_chip-shows_label': 'Mærket viser',
    'setting_chip-shows_total_step': 'Total og seneste trin',
    'setting_chip-shows_total': 'Kun total',
    'setting_display-currency_label': 'Visningsvaluta',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Valutakurs mod USD (manuel)',
    'setting_session-budget-usd_label': 'Sessionsbudget (USD)',
    'setting_budget-includes-children_label':
      'Medregn underopgaver i budgettet',
    'setting_budget-alerts_label': 'Budgetadvarsler ved 80% og 100%',
    'setting_show-cache-split_label':
      'Vis opdeling af omkostninger til cachede tokens',
    label_unpriced: 'Ukendt pris',
    label_partial: 'Delvis: nogle kald har ingen pris',
    label_tariff_version: 'Takstversion {{version}}',
    label_session_total: 'Session: {{amount}} {{currency}}',
    label_family_total: 'Med underopgaver: {{amount}} {{currency}}',
    label_cache_split:
      'Cache-læsning {{read}} / skrivning {{write}} {{currency}}',
    error_permission_denied: 'Adgang til forbrugsdata er ikke givet.',
    error_pricing_unavailable:
      'Taksten kunne ikke læses. Viser tokens uden omkostning.',
  },
  extWorkProgress: {
    card_name: 'Arbejdsfremgang',
    card_summary: 'Opgavetræ og tidsindstillede rapporter til agentarbejde.',
    card_description:
      'Viser, hvad en agent arbejder på, og hvad den har afsluttet. Opgavetræet og fremgangslinjen følger sessionen. Tidsindstillede rapporter registrerer, hvad der ændrede sig i hver periode.',
    help_overview:
      'Agenten udgiver sit opgavetræ med et værktøj og markerer opgaver som færdige undervejs. En kodeagents sessionsplan vises i samme træ. Rapporter er slået fra, indtil du slår delen Rapporter til.',
    listing_first_run: 'Åbn fremgangspanelet',
    part_reports: 'Tidsindstillede rapporter',
    panel_progress: 'Fremgang',
    panel_settings: 'Arbejdsfremgang',
    command_open_panel: 'Åbn arbejdsfremgang',
    tool_progress_plan_title: 'Udgiv opgavetræ',
    tool_progress_update_title: 'Opdatér opgavestatus',
    tool_progress_read_title: 'Læs opgavetræ',
    perm_sessions_read_reason:
      'Kontrollér, at du kan åbne sessionen og læse dens plan.',
    perm_model_call_reason:
      'Skriv en kort rapport pr. periode med sessionens model. Faktureres sessionens ejer. Bruges kun, når Tidsindstillede rapporter er slået til.',
    'setting_report-intervals_label': 'Rapportintervaller (minutter)',
    'setting_report-intervals_help':
      'Én til fem værdier i stigende rækkefølge, fra 15 til 10080.',
    'setting_max-tasks_label': 'Opgaver pr. session',
    'setting_max-tasks_help':
      'Øvre grænse for opgaver i ét sessionstræ, 1 til 1000.',
    'setting_auto-open_label': 'Åbn panelet, når en session får et opgavetræ',
    ui_empty: 'Intet opgavetræ for denne session endnu',
    ui_progress: '{{done}} af {{total}} færdige',
    ui_percent: '{{percent}}%',
    ui_reports: 'Rapporter',
    ui_no_reports: 'Ingen rapporter endnu',
    ui_report_period: '{{level}}: {{start}} til {{end}}',
    ui_status_pending: 'Afventer',
    ui_status_active: 'I gang',
    ui_status_done: 'Færdig',
    ui_status_blocked: 'Blokeret',
    ui_status_retired: 'Udfaset',
    ui_intervals_invalid: 'Brug én til fem stigende værdier fra 15 til 10080',
    ui_save: 'Gem',
    ui_saved: 'Gemt',
    ui_open_session_first: 'Åbn en agentsession for at se dens fremgang',
    error_not_found:
      'Sessionen blev ikke fundet eller er ikke tilgængelig for dig',
    error_permission_denied: 'Udvidelsen mangler en tilladelse til dette',
  },
  extWorkspaceEditor: {
    card_name: 'Arbejdsområderedigering',
    card_summary:
      'Filtræ, søgning, faner og sikker lagring for en sessions arbejdskopi.',
    card_description:
      'Åbn arbejdskopien bag en agentsession. Gennemse filtræet, søg i tekst på tværs af filer, hav filer åbne i faner og redigér dem. En lagring kontrollerer filrevisionen og stopper, hvis en anden har ændret filen.',
    help_revision:
      'Hver lagring sammenligner filen med den version, du åbnede.',
    listing_first_run: 'Søg i arbejdsområdets filer',
    panel_workspace_files: 'Arbejdsområdets filer',
    panel_workspace_browser: 'Arbejdsområdebrowser',
    panel_settings: 'Indstillinger for arbejdsområderedigering',
    command_search_in_files: 'Søg i arbejdsområdets filer',
    command_go_to_file: 'Gå til fil i arbejdsområde',
    action_open_in_editor: 'Åbn i redigering',
    action_save: 'Gem',
    tool_workspace_files_title: 'Arbejdsområdets filer',
    adapter_workspace_files: 'Eksekveringsadapter til arbejdsområdets filer',
    perm_sessions_read_reason:
      'Identificér den aktive session og dens arbejdskopi.',
    perm_files_read_reason:
      'Vis filtræet for sessionens arbejdsområde, åbn filer og søg i deres tekst.',
    perm_files_write_reason:
      'Gem en fil i sessionens arbejdsområde, når dens revision stadig matcher.',
    'setting_excluded-directories_label': 'Udeladte mapper',
    'setting_show-hidden_label': 'Vis punktfiler',
    label_editor_buffer: 'Filindhold',
    state_no_open_file: 'Vælg en fil i arbejdsområdets filtræ for at åbne den.',
    conflict_title: 'Filen blev ændret på disken',
    conflict_body: 'Nogen har ændret denne fil, efter du åbnede den.',
    conflict_reload: 'Genindlæs',
    conflict_overwrite: 'Overskriv',
    error_path_escape: 'Denne sti ligger uden for arbejdsområdet.',
    error_too_large: 'Filer over 4 MB åbnes skrivebeskyttet.',
    error_search_truncated: 'Søgningen stoppede ved 2.000 træffere.',
    error_regex_timeout: 'Dette mønster tog for lang tid og blev stoppet.',
  },
  extensionHost: {
    off: 'Denne udvidelse er slået fra',
    failed: 'Udvidelsen fejlede',
    textVersionShow: 'Vis tekstversion',
    textVersionHide: 'Skjul tekstversion',
  },
  extensions: {
    title: 'Udvidelser',
    tabBrowse: 'Gennemse',
    tabInstalled: 'Installeret',
    tabUpdates: 'Opdateringer',
    tabProfiles: 'Profiler',
    tabsLabel: 'Sektioner under Udvidelser',
    back: 'Tilbage',
    searchPlaceholder: 'Søg efter navn eller opgave',
    searchLabel: 'Søg i udvidelser',
    collectionsLabel: 'Samlinger',
    collectionAll: 'Alle udvidelser',
    collectionAgents: 'Arbejde med agenter',
    collectionDocsAndTasks: 'Dokumenter og opgaver',
    collectionDevAndDiagnostics: 'Udvikling og diagnostik',
    resultsCount: {
      one: '{{count}} udvidelse',
      other: '{{count}} udvidelser',
    },
    cardActions: 'Handlinger for {{name}}',
    stateRevoked: 'Tilbagekaldt',
    stateNoAccess: 'Ingen adgang',
    stateUnsupported: 'Understøttes ikke på denne enhed',
    stateNotInstalled: 'Ikke installeret',
    stateFaulty: 'Virker ikke',
    stateRestartPending: 'Afventer genstart',
    stateNeedsConnection: 'Kræver forbindelse',
    stateUpdateAvailable: 'Opdatering tilgængelig',
    stateInstalledOff: 'Slået fra',
    stateActive: 'Aktiv',
    install: 'Installér',
    installNamed: 'Installér {{name}}',
    enable: 'Slå til',
    enableNamed: 'Slå {{name}} til',
    disable: 'Slå fra',
    enabledToggle: '{{name}} er slået til i denne profil',
    connect: 'Forbind',
    connectNamed: 'Forbind {{name}}',
    update: 'Opdatér',
    updateNamed: 'Opdatér {{name}}',
    restart: 'Genstart Rox',
    open: 'Åbn',
    openNamed: 'Åbn {{name}}',
    remove: 'Fjern',
    removeNamed: 'Fjern {{name}}',
    rollback: 'Gendan forrige version',
    rollbackTo: 'Rul tilbage til {{version}}',
    recheck: 'Tjek igen',
    recheckNamed: 'Tjek {{name}} igen',
    retry: 'Prøv igen',
    cancel: 'Annuller',
    close: 'Luk',
    requestAccess: 'Bed en administrator om adgang',
    sectionWhat: 'Hvad den gør',
    task: 'Opgave den løser',
    example: 'Eksempel',
    sectionCapabilities: 'Funktioner og platformsbegrænsninger',
    platformsCaption: 'Hvor den virker',
    columnPlatform: 'Platform',
    columnSupport: 'Understøttelse',
    supportFull: 'Virker fuldt ud',
    supportPartial: 'Virker med begrænsninger',
    supportNone: 'Virker ikke',
    platformWeb: 'Web',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Tilladelser',
    sectionSettings: 'Indstillinger',
    permissionsHint:
      'Tilladelser lader udvidelsen handle med dine rettigheder. Den får aldrig rettigheder, som du ikke har.',
    permissionReason: 'Hvorfor: {{reason}}',
    permissionScope: 'Område: {{scope}}',
    permissionRequired: 'Påkrævet',
    permissionOptional: 'Valgfri',
    permissionGranted: 'Givet',
    permissionNotGranted: 'Ikke givet',
    permissionRevoked: 'Tilbagekaldt',
    permissionDenied: 'Afvist',
    permissionPending: 'Afventer samtykke',
    permissionRevoke: 'Tilbagekald',
    permissionRevokeNamed: 'Tilbagekald “{{permission}}” fra {{name}}',
    noPermissions: 'Ingen tilladelser nødvendige',
    sectionDependencies: 'Afhængigheder og forbindelser',
    noDependencies: 'Ingen afhængigheder eller forbindelser',
    connectionRequired: '{{name}}: påkrævet forbindelse',
    dependencyOptional: '{{name}} (valgfri)',
    sectionVersions: 'Versioner og ændringer',
    versionCurrent: 'Installeret',
    versionRevoked: 'Tilbagekaldt',
    firstRelease: 'Første udgivelse',
    publishedOn: 'Udgivet {{date}}',
    sectionSource: 'Kilde',
    publisher: 'Udgiver af tilpasning',
    publisherVerified: 'Verificeret udgiver',
    origin: 'Baseret på',
    originCleanRoom: 'Skrevet ud fra en funktionsbeskrivelse',
    originOriginal: 'Skrevet til Rox',
    license: 'Licens',
    version: 'Version',
    contentHash: 'Udgivelseshash',
    signatureVerified: 'Signatur verificeret',
    signatureUnverified: 'Signatur ikke verificeret. Installation er blokeret.',
    sectionHealth: 'Status og diagnostik',
    healthOk: 'Fungerer',
    healthDegraded: 'Fungerer med problemer',
    healthFailed: 'Virker ikke',
    healthLastCheck: 'Senest tjekket {{time}}',
    healthErrorCode: 'Fejlkode {{code}}',
    lastOperation: 'Seneste handling {{id}}: {{status}}',
    unsupportedBanner: 'Denne udvidelse virker ikke på denne enhed: {{reason}}',
    unsupportedNoReason: 'Denne udvidelse virker ikke på denne enhed.',
    revokedBanner: 'Denne udgivelse blev tilbagekaldt: {{reason}}',
    policyBlocked: 'Din organisation tillader ikke denne udvidelse',
    planInstallTitle: 'Installér {{name}} i profilen {{profile}}',
    planEnableTitle: 'Slå {{name}} til i profilen {{profile}}',
    planDisableTitle: 'Slå {{name}} fra i profilen {{profile}}',
    planUpdateTitle: 'Opdatér {{name}} i profilen {{profile}}',
    planRollbackTitle: 'Gendan den forrige version af {{name}}',
    planRemoveTitle: 'Fjern {{name}} fra profilen {{profile}}',
    planLoading: 'Forbereder ændringsplanen…',
    planNewDependencies: 'Installerer også',
    planPermissionsAdded: 'Nye tilladelser',
    planPermissionsRemoved: 'Tilladelser, der ikke længere bruges',
    planWidens: 'Bredere tilladelser. Dit samtykke kræves igen.',
    planConsent: 'Jeg tillader disse tilladelser i profilen {{profile}}',
    planAffectsSessions: 'Gælder for alle sessioner i denne profil',
    planAffectsAgents: {
      one: '{{count}} agent bruger denne profil',
      other: '{{count}} agenter bruger denne profil',
    },
    planRestartRequired: 'Rox skal genstarte for at fuldføre',
    planNoRestart: 'Ingen genstart nødvendig',
    planDataKept:
      'Dine dokumenter, sessioner og dit layout bevares. Udvidelsesdata slettes kun ved en særskilt handling.',
    planBlocked: 'Denne ændring kan ikke anvendes: {{reason}}',
    confirmInstall: 'Installér',
    confirmEnable: 'Slå til',
    confirmDisable: 'Slå fra',
    confirmUpdate: 'Opdatér',
    confirmRollback: 'Gendan',
    confirmRemove: 'Fjern',
    progressApplying: 'Anvender ændringen…',
    resultInstalled: '{{name}} er installeret',
    resultEnabled: '{{name}} er slået til',
    resultDisabled:
      '{{name}} er slået fra. Den modtager ikke længere hændelser.',
    resultUpdated: '{{name}} opdateret til {{version}}',
    resultRolledBack: '{{name}} er tilbage på version {{version}}',
    resultRemoved:
      '{{name}} fjernet. Dens data bevares, indtil du sletter dem.',
    resultRestartPending: 'Gemt. Genstart Rox for at fuldføre.',
    resultRestored:
      'Ændringen mislykkedes. Version {{version}} blev gendannet.',
    resultFailed: 'Ændringen mislykkedes: {{reason}}',
    resultRefused: 'Ændringen blev afvist: {{reason}}',
    resultCancelled: 'Ændringen blev annulleret',
    resultUnknown: 'Resultatet er ukendt. Tjenesten svarede ikke.',
    checkStatus: 'Tjek status',
    confirmRevokeTitle: 'Tilbagekald denne tilladelse?',
    confirmRevokeBody:
      '{{name}} mister denne adgang med det samme. Funktioner, der kræver den, stopper med at virke.',
    revokeDone: 'Tilladelsen er tilbagekaldt. Nye anmodninger afvises.',
    revokeFailed: 'Kunne ikke tilbagekalde tilladelsen: {{reason}}',
    profileLabel: 'Profil',
    profileInUse: 'Bruges af dine sessioner',
    profilePersonal: 'Personlig',
    profileTeam: 'Team',
    profileExtensionsCount: {
      one: '{{count}} udvidelse slået til',
      other: '{{count}} udvidelser slået til',
    },
    profileManage: 'Administrér denne profil',
    profilesEmpty: 'Ingen profiler',
    loading: 'Indlæser udvidelser…',
    emptyBrowseTitle: 'Kataloget er tomt',
    emptyInstalledTitle: 'Ingen udvidelser i denne profil',
    emptyInstalledBody: 'Gennemse kataloget for at tilføje en.',
    emptyUpdatesTitle: 'Alt er opdateret',
    emptySearchTitle: 'Ingen udvidelser matcher “{{query}}”',
    loadFailed: 'Kunne ikke indlæse kataloget.',
    refreshFailed: 'Kunne ikke opdatere. Viser tidligere resultater.',
    detailLoadFailed: 'Kunne ikke indlæse denne udvidelse.',
    detailNotFound: 'Denne udvidelse findes ikke i kataloget',
    error_forbidden: 'Du har ikke tilladelse til at ændre denne profil',
    error_not_found: 'Ikke fundet',
    error_policy_denied: 'Din organisation tillader ikke dette',
    error_consent_missing: 'Samtykke mangler, eller planen er ændret',
    error_program_cannot_consent: 'Kun en person kan give samtykke',
    error_plan_stale: 'Profilen blev ændret. Gennemgå planen igen.',
    error_plan_expired: 'Planen er udløbet. Gennemgå den igen.',
    error_release_revoked: 'Denne udgivelse blev tilbagekaldt',
    error_release_not_bundled:
      'Denne version indgår ikke i denne version af Rox',
    error_platform_unsupported: 'Understøttes ikke på denne enhed',
    error_rox_too_old: 'Kræver en nyere version af Rox',
    error_has_dependents: 'Andre udvidelser er afhængige af den',
    error_no_previous_version: 'Der findes ingen tidligere version at gendanne',
    error_operation_in_progress:
      'En anden ændring kører allerede. Prøv igen om lidt.',
    error_not_installed: 'Ikke installeret i denne profil',
    error_unknown_package: 'Ukendt udvidelse',
    error_activation_failed: 'Udvidelsen startede ikke',
    error_health_check_failed: 'Sundhedstjekket mislykkedes',
    error_restore_failed: 'Den tidligere version kunne ikke gendannes',
    error_idempotency_key_reused:
      'Denne anmodning blev allerede brugt til en anden ændring',
    error_unreachable: 'Intet svar fra Rox',
    error_invalid_response: 'Uventet svar fra Rox',
    error_unknown: 'Noget gik galt',
  },
} as const;
