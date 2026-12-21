// Localized extension namespaces for `nb` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Utvidelser',
  persistListFilters: 'Behold listefiltre',
  persistListFiltersDescription:
    'Behold listefiltre og den sist valgte fanen etter ny innlasting på denne enheten.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Diagram for {{series}}',
    choiceReadOnly: 'Svar i meldingen din.',
    choiceSend: 'Send',
    choiceSending: 'Sender…',
    choiceSent: 'Sendt',
    choiceTooLate: 'Agenten venter ikke lenger på dette svaret.',
    choiceFailed: 'Kunne ikke sende. Prøv igjen.',
    textVersionShow: 'Vis tekstversjon',
    textVersionHide: 'Skjul tekstversjon',
  },
  extActionReview: {
    card_name: 'Handlingsgjennomgang',
    card_summary: 'Modellbasert risikovurdering før et verktøykall.',
    card_description:
      'Før en agent kjører et verktøy, sammenligner en modell kallet med forespørselen din og vurderer risikoen. Et risikabelt kall venter på bekreftelsen din. Vertsreglene avgjør alltid: en positiv anbefaling åpner aldri en forbudt handling.',
    help_overview:
      'Hver gjennomgang gjør én ekstra modellforespørsel. Vertsregler overstyrer alltid vurdereren: en forbudt skriving forblir blokkert selv om modellen anbefaler å tillate den.',
    listing_task: 'Gjennomgå risikable verktøykall før kjøring',
    listing_example:
      'Hold tilbake risikable skrivinger for eiergodkjenning samtidig som avslag fra vertsregler aldri kan omgås.',
    listing_cap_advise:
      'Rådgivende risikoklassifisering (lav, middels, høy) før verktøykjøring',
    listing_cap_hold:
      'Valgfri tilbakeholding gjør risikable kall om til eierbekreftelse',
    listing_cap_host_wins:
      'Vertsregler vinner alltid: modellens godkjenning omgår aldri vertens avslag',
    listing_first_run: 'Åpne panelet for handlingsgjennomgang',
    kw_review: 'gjennomgang',
    kw_safety: 'sikkerhet',
    kw_approval: 'godkjenning',
    tool_review_status_title: 'Status for handlingsgjennomgang',
    panel_review: 'Handlingsgjennomgang',
    panel_settings: 'Handlingsgjennomgang',
    perm_sessions_read_reason:
      'Inspiser ventende verktøykall og øktkontekst for risikovurdering.',
    perm_model_call_reason:
      'Be en modell om en rådgivende risikovurdering før verktøykjøring.',
    setting_mode_label: 'Hva som skal skje med et risikabelt kall',
    setting_mode_help:
      'Velg om en avvisningsanbefaling bare skal vise et notat, eller holde kallet tilbake for bekreftelse.',
    setting_mode_recommend: 'Vis bare anbefaling',
    setting_mode_hold: 'Vis anbefaling og spør meg',
    'setting_reviewed-tools_label': 'Verktøy som skal gjennomgås',
    'setting_reviewed-tools_help':
      'Begrens gjennomgangen til skrive- og eksterne kall, eller gjennomgå hvert verktøykall.',
    'setting_reviewed-tools_write': 'Bare skrive- og eksterne verktøy',
    'setting_reviewed-tools_all': 'Alle verktøykall',
    'setting_fail-closed_label': 'Spør eieren hvis vurdereren feiler',
    'setting_fail-closed_help':
      'Når dette er på, holdes kallet tilbake for eierbekreftelse ved ugyldige eller tidsavbrutte vurderingssvar.',
    ui_no_reviews: 'Ingen gjennomgåtte verktøykall i denne økten ennå.',
    ui_host_wins_note:
      'Vertens sikkerhetsregler gjelder alltid. En modellgodkjenning åpner aldri en forbudt handling.',
    ui_effective_run: 'Tillatt',
    ui_effective_prompt: 'Holdt tilbake for bekreftelse',
    ui_effective_refuse: 'Blokkert av vertsregler',
    aria_review_card: 'Oppsummering av handlingsgjennomgang',
    aria_review_panel: 'Sidepanel for handlingsgjennomgang',
    aria_settings_page: 'Innstillinger for handlingsgjennomgang',
    diag_sessions_read_missing: 'Tillatelsen sessions.read er tilbakekalt.',
    diag_model_call_missing:
      'Tillatelsen model.call er tilbakekalt; handlingsgjennomgang kan ikke vurdere kall.',
    error_failed:
      'Gjennomgangen ble ikke fullført. Kallet venter på bekreftelsen din.',
    error_denied: 'Gjennomgangen frarådet dette kallet: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Aktivitetstavle',
    card_summary:
      'Pågående arbeid på tvers av prosjekter, med utførerstatus, fullføring og dataferskhet.',
    card_description:
      'Se agentarbeid på tvers av prosjektene dine på én tavle. Hvert kort viser øktstatus, kjøremiljøets helsetilstand, punkter som krever oppmerksomhet og fullføringsresultater. Når datakilden faller ut, viser kortene tydelig når de sist ble bekreftet, uten falske suksessmeldinger.',
    help_overview:
      'Et utdatert kort viser siste bekreftede tilstand før kildebruddet. Ved gjentilkobling samkjøres alle økter uten duplikater.',
    listing_first_run: 'Åpne aktivitetstavle',
    panel_board: 'Aktivitetstavle',
    panel_session_board: 'Øktaktivitet',
    panel_settings: 'Aktivitetstavle',
    action_dismiss_attention: 'Avvis oppmerksomhetsvarsel',
    command_open_board: 'Åpne aktivitetstavle',
    keyword_board: 'tavle',
    keyword_status: 'status',
    tool_show_title: 'Vis øyeblikksbilde av aktivitetstavlen',
    perm_sessions_read_reason:
      'Les status og fullføringsresultater for økter du kan se.',
    perm_tasks_read_reason:
      'Les tilknyttede oppgaver og prosjektgrupperinger for aktive økter.',
    perm_profile_read_reason:
      'Les helsetilstanden til utførerens kjøremiljø for økter i profilen din.',
    'setting_stale-after-seconds_label':
      'Merk data som utdaterte etter (sekunder)',
    'setting_stale-after-seconds_help':
      'Sekunder uten bekreftelse fra kilden før kort vises som utdaterte (15 til 900).',
    'setting_group-by_label': 'Grupper etter',
    'setting_group-by_project': 'Prosjekt',
    'setting_group-by_executor': 'Utfører',
    'setting_group-by_status': 'Status',
    'setting_recent-completed-limit_label': 'Nylig fullførte kort',
    'setting_show-offline-executors_label': 'Vis frakoblede utførere på kort',
    column_working: 'Jobber',
    column_attention: 'Krever oppmerksomhet',
    column_completed: 'Fullført',
    column_failed: 'Mislyktes',
    freshness_live: 'Sanntid',
    freshness_stale: 'Utdatert siden {{time}}',
    freshness_recovering: 'Oppdaterer',
    executor_connected: 'Tilkoblet',
    executor_offline: 'Frakoblet',
    executor_reconnecting: 'Kobler til på nytt',
    ui_empty: 'Ingen aktive eller nylige agentøkter.',
    error_source_lost:
      'Tilkoblingen ble brutt. Viser siste bekreftede tilstand.',
    error_permission_denied: 'Utvidelsen har ikke tillatelse til å lese økter.',
  },
  extAgentBrowser: {
    card_name: 'Agentnettleser',
    card_summary:
      'La en agent styre en isolert nettleser og vise en direkte forhåndsvisning i samtalen.',
    card_description:
      'Agenten åpner en isolert nettleser på et kjøremiljø du velger, utfører sidehandlinger, tar skjermbilder og viser et direkte forhåndsvisningskort. Du kan ta over eller tilbakekalle kontrollen når som helst. Økter lukkes etter 30 minutters inaktivitet.',
    help_overview:
      'Be agenten om å åpne en tillatt side. Et direkte forhåndsvisningskort vises i samtalen med valgene Ta over og Tilbakekall kontroll.',
    listing_first_run: 'Tilbakekall alle aktive nettleserøkter',
    tool_open_title: 'Åpne isolert nettleser',
    tool_run_title: 'Kjør nettleserhandling',
    tool_preview_title: 'Ta forhåndsvisningsbilde',
    tool_close_title: 'Lukk nettleserøkt',
    action_revoke: 'Tilbakekall kontroll',
    action_take_over: 'Ta over',
    command_revoke_all: 'Tilbakekall all nettleserkontroll',
    panel_settings: 'Agentnettleser',
    adapter_browser_host: 'Utfører for isolert nettleser',
    perm_sessions_read_reason:
      'Knytt hver nettleserøkt til agentøkten som eier den.',
    perm_computer_control_reason:
      'Start og styr en isolert nettleser på valgt kjøremiljø.',
    perm_process_launch_reason:
      'Start den isolerte Chromium-prosessen på valgt kjøremiljø.',
    perm_network_connect_reason: 'Åpne bare vertene du tillater.',
    perm_files_write_reason:
      'Lagre midlertidige skjermbilder til nettleserøkten lukkes.',
    setting_allowed_hosts_label: 'Tillatte verter',
    setting_allowed_hosts_help:
      'Kommadelte vertsnavn nettleseren kan besøke (for eksempel 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Tidsavbrudd ved inaktivitet (minutter)',
    setting_run_timeout_label: 'Tidsavbrudd for handling (sekunder)',
    setting_preview_enabled_label:
      'Vis direkte forhåndsvisningsbilder i chatten',
    state_live: 'Direkte',
    state_ended: 'Avsluttet',
    state_revoked: 'Tilbakekalt',
    state_unavailable: 'Utilgjengelig',
    ui_frame_sequence: 'Bilde #{{seq}}',
    ui_no_frame: 'Forhåndsvisningsbilde er utilgjengelig',
    ui_revoked_notice:
      'Kontrollen ble tilbakekalt. Ingen flere nettleserhandlinger kjøres.',
    ui_takeover_notice: 'Du tok over denne nettleserøkten.',
    diag_missing_control: 'Tillatelse til nettleserkontroll er ikke gitt.',
    diag_missing_hosts: 'Ingen tillatte verter er konfigurert.',
    error_control_revoked:
      'Kontrollen ble tilbakekalt. Åpne en ny økt for å fortsette.',
    error_host_not_allowed: 'Denne verten står ikke på tillatelseslisten.',
    error_browser_missing:
      'Ingen Chromium-nettleser ble funnet på dette kjøremiljøet.',
    error_session_not_owned: 'Denne nettleserøkten tilhører en annen agentøkt.',
  },
  extAgentGraph: {
    card_name: 'Agentgraf',
    card_summary:
      'Sanntidskart over oppgaver, økter, verktøykall og underagenter.',
    card_description:
      'Viser direkte koblinger mellom oppgaver, økter, verktøykall og underagenter. Åpne hvilken som helst node for å hoppe til kilden. Økter og grener du ikke har tilgang til, vises aldri.',
    help_overview:
      'Åpne Agentgraf ved siden av en oppgave eller økt for å følge underagenter og verktøykjøringer i sanntid. Klikk på en node for å inspisere detaljer og hoppe til kilden.',
    listing_task:
      'Følg hvordan oppgaver, agentøkter, verktøykall og underagenter henger sammen i sanntid.',
    listing_example:
      'Åpne en oppgavekjøring for å se økten, verktøykallene og delegerte underagentkjøringer i ett tre.',
    listing_first_run: 'Åpne Agentgraf',
    cap_live_graph:
      'Sanntidsgraf for oppgaver, økter, verktøykall og underagenter',
    cap_jump_source: 'Hopp fra enhver node til kildeøkten eller oppgaven',
    cap_visibility_filter:
      'Streng synlighetsfiltrering for private økter og grener',
    keyword_graph: 'graf',
    keyword_subagents: 'underagenter',
    keyword_lineage: 'avstamning',
    panel_graph: 'Agentgraf',
    panel_overview: 'Oversikt over agentgraf',
    panel_settings: 'Agentgraf',
    action_open_graph: 'Åpne i Agentgraf',
    action_open_source: 'Åpne kilde',
    command_open_graph: 'Åpne Agentgraf',
    perm_sessions_read_reason:
      'Les synlige økter, verktøykall og underagenter for å tegne grafen.',
    perm_tasks_read_reason: 'Vis hvilken oppgave som startet en økt.',
    'setting_window-hours_label': 'Oversiktsvindu (timer)',
    'setting_window-hours_help':
      'Hvor mange timer med nylige økter som skal inkluderes i oversikten (1 til 168).',
    'setting_max-sessions_label': 'Økter i oversikten',
    'setting_max-sessions_help':
      'Maksimalt antall økter som vises i oversiktsgrafen (1 til 100).',
    'setting_turns-per-session_label': 'Turer per økt',
    'setting_turns-per-session_help':
      'Hvor mange nylige turer som skal vises per økt (1 til 20).',
    'setting_color-by_label': 'Fargelegg etter',
    'setting_color-by_help':
      'Velg om noder fargelegges etter type eller sanntidsstatus.',
    'setting_color-by_type': 'Nodetype',
    'setting_color-by_status': 'Sanntidsstatus',
    kind_task: 'Oppgave',
    kind_session: 'Økt',
    kind_turn: 'Tur',
    kind_tool: 'Verktøykall',
    kind_subagent: 'Underagent',
    kind_more: 'Tidligere steg',
    status_running: 'Kjører',
    status_waiting: 'Venter',
    status_queued: 'I kø',
    status_done: 'Ferdig',
    status_failed: 'Mislyktes',
    status_cancelled: 'Avbrutt',
    status_idle: 'Inaktiv',
    ui_empty: 'Ingen synlig agentaktivitet ennå.',
    ui_filter_all: 'Alle noder',
    ui_filter_active: 'Bare aktive',
    ui_zoom_in: 'Zoom inn',
    ui_zoom_out: 'Zoom ut',
    ui_node_count: '{{count}} noder',
    ui_earlier_steps: 'Tidligere steg: +{{count}}',
    ui_click_to_show: 'Klikk for å utvide',
    state_truncated: 'Grafen er avkortet (nodegrense: {{count}}).',
    help_collapsed:
      'Fullførte turer starter sammenslått. Utvid en node for å inspisere stegene.',
    error_no_permission: 'Grafen trenger tillatelse til å lese agentøkter.',
    error_no_task_permission: 'Grafen trenger tillatelse til å lese oppgaver.',
    error_load_failed: 'Grafen kunne ikke åpne kilden. Prøv igjen.',
    error_source_unavailable: 'Kildeobjektet er utilgjengelig.',
    aria_graph_region: 'Agentgrafpanel',
    aria_graph_canvas: 'Agentgrafdiagram',
    aria_toggle_active: 'Slå filter for aktive noder av eller på',
    aria_toggle_color: 'Bytt fargeleggingsmodus for noder',
    aria_zoom_in: 'Zoom inn i grafen',
    aria_zoom_out: 'Zoom ut av grafen',
    aria_select_node: 'Inspiser noden {{label}}',
    aria_node_details: 'Detaljer for valgt node',
    aria_open_source: 'Åpne kildeobjekt',
    aria_settings_region: 'Innstillinger for agentgraf',
  },
  extAgentSessionInspector: {
    card_name: 'Inspektør',
    card_summary:
      'Øktstatistikk og diagnostikk med streng sladding av hemmeligheter.',
    card_description:
      'Viser hva Rox har registrert for en agentøkt: hendelser gruppert etter tur og steg, feilplassering per hendelse samt statistikk per tur for tokens, hurtigbuffer, latenstid, modelltid og verktøytid. Hemmeligheter skjules i grensesnittet og i eksport. Fremmede økter forblir utilgjengelige.',
    help_overview:
      'Åpne Inspektør ved siden av en agentøkt du har tilgang til. Bytt mellom Hendelser og Statistikk, filtrer etter hendelsestype for å finne feil, eller eksporter sladdet diagnostikk i JSON.',
    listing_task:
      'Feilsøk problemer og inspiser token- og latenstidsstatistikk per tur for en agentøkt.',
    listing_example:
      'Filtrer en økt med 3 turer på «tool» for å finne et feilet kall og inspisere tur- og steghierarkiet.',
    listing_first_run: 'Åpne Inspektør',
    cap_events_log:
      'Hendelser gruppert etter tur og steg med typefilter og feilfinner',
    cap_statistics:
      'Statistikk per tur: tokens, treffrate i hurtigbuffer, tid til første token, modell- og verktøytid',
    cap_redacted_export:
      'Flerlags sladding av hemmeligheter i grensesnittet og JSON-diagnostikkeksport',
    keyword_inspector: 'inspektør',
    keyword_diagnostics: 'diagnostikk',
    keyword_statistics: 'statistikk',
    panel_inspector: 'Inspektør',
    panel_settings: 'Inspektør',
    action_open_inspector: 'Åpne i Inspektør',
    action_export: 'Eksporter diagnostikk',
    action_locate_failure: 'Finn feil',
    command_export_diagnostics: 'Eksporter øktdiagnostikk',
    tool_inspect_session_title: 'Inspiser øktdiagnostikk',
    perm_sessions_read_reason:
      'Vis sladdede hendelser og statistikk for økter du allerede kan åpne.',
    'setting_default-view_label': 'Standardfane',
    'setting_default-view_help':
      'Velg om Inspektør skal åpnes på Hendelser eller Statistikk.',
    'setting_extra-redaction-patterns_label': 'Ekstra sladdingsmønstre',
    'setting_extra-redaction-patterns_help':
      'Ekstra regulære uttrykk som legges på toppen av vertens sladdingsregler; kan ikke slå av innebygde regler.',
    view_events: 'Hendelser',
    view_statistics: 'Statistikk',
    filter_type: 'Filtrer etter type',
    filter_failures_only: 'Bare feil',
    status_ok: 'OK',
    status_running: 'Kjører',
    status_failed: 'Mislyktes',
    status_cancelled: 'Avbrutt',
    ui_turn_step: 'Tur {{turn}} · Steg {{step}}',
    ui_ancestry: 'Tur {{turn}} / Steg {{step}}',
    ui_open_session_first:
      'Åpne en agentøkt for å inspisere hendelser og statistikk.',
    ui_no_events: 'Ingen samsvarende hendelser registrert for denne økten.',
    col_turn: 'Tur',
    col_steps: 'Steg',
    col_tokens: 'Tokens',
    col_cache: 'Hurtigbuffer',
    col_first_token: 'Første token',
    col_model_ms: 'Modell',
    col_tool_ms: 'Verktøy',
    col_errors: 'Feil',
    toast_export_ready:
      'Åpne Inspektør på en økt for å laste ned sladdet diagnostikk i JSON.',
    redacted: '[skjult]',
    help_redaction:
      'Hemmeligheter, hoder, rå verktøyargumenter og metadata skjules i visningen og i eksporter.',
    error_no_access: 'Du har ikke tilgang til denne økten.',
    error_no_permission: 'Inspektør trenger tillatelse til å lese agentøkter.',
    aria_inspector_region: 'Inspektørpanel for økt',
    aria_settings_region: 'Innstillinger for øktinspektør',
    aria_view_tabs: 'Inspektørvisninger',
    aria_tab_events: 'Vis økthendelser',
    aria_tab_statistics: 'Vis øktstatistikk',
    aria_locate_failure: 'Hopp til første feilede hendelse',
    aria_export_diagnostics: 'Eksporter sladdet diagnostikk i JSON',
    aria_failures_only: 'Vis bare feilede hendelser',
    aria_select_event: 'Velg hendelsen {{type}} i tur {{turn}} steg {{step}}',
    aria_event_detail: 'Detaljer og hierarki for valgt hendelse',
    aria_stats_table: 'Øktstatistikk per tur',
  },
  extAgentTerminals: {
    card_name: 'Agentterminaler',
    card_summary: 'Følg med på agentens terminaler og ta over kontrollen.',
    card_description:
      'Gir agenten terminaler som forblir åpne mellom verktøykall og vises som faner ved siden av økten. Du kan følge utdataene, ta over kontrollen og stoppe kommandoen. Andre profiler ser ikke strømmen.',
    help_passwords: 'La aldri agenten skrive passord. Skriv dem inn selv.',
    listing_first_run: 'Åpne agentterminaler',
    panel_terminals: 'Agentterminaler',
    panel_settings: 'Innstillinger for agentterminaler',
    action_take_over: 'Ta kontroll',
    action_stop: 'Stopp',
    adapter_terminal: 'PTY-utføreradapter for agentterminal',
    tool_open_title: 'Åpne terminal',
    tool_send_title: 'Send til terminal',
    tool_read_title: 'Les terminalutdata',
    tool_signal_title: 'Send signal til terminal',
    tool_close_title: 'Lukk terminal',
    tool_list_title: 'Vis terminaler',
    perm_sessions_read_reason:
      'Knytt terminaler til den aktive økten og eierprofilen.',
    perm_process_launch_reason: 'Start et skall på øktens maskin.',
    'setting_max-agent-terminals_label': 'Maks antall åpne terminaler',
    'setting_max-read-bytes_label': 'Maksimal lesebuffer (byte)',
    'setting_idle-silence-ms_label': 'Stillevindu ved inaktivitet (ms)',
    'setting_timeout-ms_label': 'Ventetidsavbrudd for kommando (ms)',
    setting_cols_label: 'Terminalkolonner',
    setting_rows_label: 'Terminalrader',
    badge_agent_control: 'Agentkontroll',
    badge_user_control: 'Brukerkontroll',
    label_terminal_output: 'Terminalutdata',
    state_no_terminals: 'Ingen aktive terminaler for denne økten.',
    toast_stopped: 'Terminalen ble stoppet.',
    error_taken_over:
      'Du kontrollerer denne terminalen. Agenten kan bare lese den.',
    error_limit: 'Terminalgrense nådd. Lukk én først.',
    error_not_found: 'Terminalen ble ikke funnet.',
  },
  extAgentTraces: {
    card_name: 'Agentsporing',
    card_summary:
      'Tidslinje over verktøykall, venting, feil og underagenter med fjerning av hemmeligheter.',
    card_description:
      'Se hvor en agent bruker tid i hver tur: verktøykall, venting på deg, feil og underagenter. Filtrer spenn, finn det lengste overlappende kallet, sammenlign turer og eksporter sladdet OTLP JSON eller HTML.',
    help_overview:
      'Åpne Sporing-panelet på en synlig agentøkt for å se tidsbruk per fase, finne det tregeste overlappende kallet og eksportere sladdede tidslinjer.',
    listing_task:
      'Undersøk hvor en agenttur brukte tid på tvers av verktøy, venting, feil og underagenter.',
    listing_example:
      'Finn det tregeste av tre overlappende verktøykall og eksporter et sladdet øyeblikksbilde av sporingen.',
    listing_first_run: 'Åpne Agentsporing',
    cap_waterfall: 'Tur-fossefall med fasefordeling og intervallunion',
    cap_slowest_call: 'Automatisk utheving av det lengste overlappende kallet',
    cap_redacted_export:
      'Fjerning av hemmeligheter i grensesnitt, OTLP JSON- og HTML-eksport',
    keyword_traces: 'sporing',
    keyword_waterfall: 'fossefall',
    keyword_otlp: 'otlp',
    panel_trace: 'Sporing',
    panel_overview: 'Sporinger',
    panel_settings: 'Agentsporing',
    action_trace_session: 'Spor denne økten',
    action_export_otlp: 'Eksporter OTLP JSON',
    action_export_html: 'Eksporter HTML-øyeblikksbilde',
    command_open_traces: 'Åpne Agentsporing',
    tool_agent_traces_title: 'Inspiser agentsporing',
    perm_sessions_read_reason:
      'Les sladdede loggdata for økter du kan åpne, for å bygge tidslinjen.',
    perm_network_connect_reason:
      'Valgfritt: send sladdede OTLP-sporinger til en innsamlingsvert du konfigurerer.',
    'setting_redaction-patterns_label': 'Ekstra sladdingsmønstre',
    'setting_redaction-patterns_help':
      'Komma- eller linjeskilte regulære uttrykk i tillegg til de innebygde hemmelighetsreglene.',
    'setting_export-includes-arguments_label':
      'Ta med sladdede argumenter i eksport',
    'setting_export-includes-arguments_help':
      'Av som standard. Selv når dette er på, erstattes alle oppdagede hemmeligheter med [redacted].',
    'setting_otlp-endpoint_label': 'OTLP/HTTP-endepunkt for sporing',
    'setting_otlp-endpoint_help':
      'Valgfri innsamlings-URL for automatisk tureksport.',
    'setting_auto-export_label': 'Eksporter fullførte turer automatisk',
    'setting_auto-export_help':
      'Av som standard. Krever den valgfrie tillatelsen network.connect.',
    phase_waiting: 'Venter på deg',
    phase_startup: 'Starter',
    phase_compaction: 'Komprimering',
    phase_tools: 'Verktøy',
    phase_subagents: 'Underagenter',
    phase_writing: 'Skriver',
    phase_thinking: 'Tenker',
    phase_model: 'Modell',
    filter_all: 'Alle',
    filter_tools: 'Verktøy',
    filter_subagents: 'Underagenter',
    filter_waits: 'Venting',
    filter_errors: 'Feil',
    label_slowest: 'Tregeste kall',
    ui_turn_label: 'Tur #{{index}}',
    ui_compare_none: 'Ingen sammenligning',
    ui_compare_heading: 'Tursammenligning',
    ui_filter_placeholder: 'Filtrer spenn…',
    ui_open_session_first: 'Åpne en agentøkt for å inspisere sporingen.',
    ui_no_turns: 'Ingen registrerte turer for denne økten ennå.',
    ui_timing_unavailable:
      'Avspilt historikk oppdaget: tidsmåling per spenn kan være omtrentlig.',
    help_redaction:
      'Visninger og eksporter erstatter nøkler, tokens og passord med [redacted].',
    error_no_permission:
      'Agentsporing trenger tillatelse til å lese agentøkter.',
    error_no_turn: 'Denne økten har ingen slik tur.',
    error_export_blocked:
      'Automatisk eksport krever den valgfrie tillatelsen network.connect.',
    error_collector_failed: 'OTLP-innsamleren godtok ikke sporingen.',
    aria_traces_region: 'Agentsporingspanel',
    aria_overview_region: 'Oversikt over agentsporing',
    aria_settings_region: 'Innstillinger for agentsporing',
    aria_select_turn: 'Velg tur',
    aria_compare_turn: 'Velg tur å sammenligne med',
    aria_filter_query: 'Filtrer spenn etter tekst',
    aria_filter_kind: 'Filtrer spenn etter kategori',
    aria_export_otlp: 'Eksporter sladdet OTLP JSON',
    aria_export_html: 'Eksporter sladdet HTML-øyeblikksbilde',
  },
  extCatalogSources: {
    card_name: 'Katalogkilder',
    card_summary:
      'Importer signerte eksterne utvidelsesindekser til køen for kuratorutkast.',
    card_description:
      'Legger til signerte tredjeparts utvidelsesindekser for kuratorer. Hver verifiserte oppføring klargjøres strengt som et utkast for kuratorgjennomgang – ingenting publiseres automatisk eller kan installeres direkte. Hvis du slår av denne utvidelsen, fortsetter hovedkatalogen i Rox Marketplace å fungere.',
    help_overview:
      'Konfigurer hver kilde-URL med den festede offentlige Ed25519-nøkkelen. Ugyldige eller manglende signaturer avvises før noe utkast opprettes.',
    listing_first_run: 'Åpne kø for kuratorutkast',
    panel_settings: 'Katalogkilder',
    panel_drafts: 'Kuratorutkast (eksterne)',
    command_import: 'Importer signert indeks til kuratorutkast',
    tool_read_title: 'Vis katalogkilder og utkast',
    perm_network_connect_reason:
      'Last ned den signerte indeksfilen og den tilhørende Ed25519-signaturen.',
    perm_profile_read_reason:
      'Les konfigurerte eksterne katalogkilder og klargjorte utkast.',
    perm_profile_write_reason:
      'Lagre eksterne katalogkildedefinisjoner og festede offentlige nøkler.',
    perm_catalog_propose_reason:
      'Send inn verifiserte eksterne utvidelsesoppføringer som kuratorutkast uten å publisere eller installere dem.',
    setting_sources_label: 'Signerte indekskilder',
    setting_sources_help:
      'Liste over HTTPS-indeks-URL-er paret med festede offentlige Ed25519-nøkler.',
    setting_max_bytes_label: 'Maksimal indeksstørrelse (byte)',
    setting_timeout_label: 'Tidsavbrudd for henting (ms)',
    ui_draft_badge: 'Utkast (krever kuratorgjennomgang)',
    ui_no_drafts: 'Ingen eksterne indeksutkast klargjort ennå',
    ui_source_hash: 'Innholdshash: {{hash}}',
    ui_import_requested: 'Import av signert indeks klargjort i kuratorutkast',
    error_signature_invalid:
      'Indekssignaturen samsvarer ikke med den festede nøkkelen. Ingenting ble importert.',
    error_signature_missing:
      'Indeksen mangler frittstående signatur. Ingenting ble importert.',
    error_not_curator: 'Bare en kurator kan importere en ekstern indeks.',
    error_fetch_failed: 'Indeksen kunne ikke lastes ned.',
    error_too_large: 'Indeksen overskrider maksimal tillatt størrelse.',
    diag_no_network:
      'Nettverkstillatelse er ikke gitt; import av eksterne indekser er slått av.',
    diag_invalid_source_url:
      'Én eller flere konfigurerte kilde-URL-er er ikke gyldige HTTPS-endepunkter.',
  },
  extChatStyling: {
    card_name: 'Samtalestil',
    card_summary:
      'Tilbakestillbar stil for meldinger, skrivefelt og aktivitet ved bruk av Rox-designtokens i lyse og mørke temaer.',
    card_description:
      'Tilbyr alternativ utforming for brukermeldinger, meldingsfelt, verktøyrader og arbeidsindikatorer bygget strengt på semantiske Rox-designtokens. Fungerer i både lyse og mørke temaer, bevarer utkast og fokus ved bytte og gjenoppretter standardutseendet umiddelbart når den slås av.',
    help_overview:
      'Animasjoner slås av automatisk når systemet ditt ber om redusert bevegelse. Når utvidelsen slås av, gjenopprettes standardstilen uten gjenværende attributter.',
    listing_first_run: 'Forhåndsvis Samtalestil',
    panel_style_preview: 'Forhåndsvisning av samtalestil',
    panel_settings: 'Samtalestil',
    command_toggle_styling: 'Slå samtalestil av eller på',
    'setting_user-bubbles_label': 'Bobler for brukermeldinger',
    setting_composer_label: 'Stil på meldingsfelt',
    setting_composer_default: 'Standard',
    setting_composer_raised: 'Hevet',
    'setting_tool-rows_label': 'Verktøykallrader',
    'setting_tool-rows_surface': 'Fylt overflate',
    'setting_tool-rows_outline': 'Omriss',
    'setting_tool-rows_plain': 'Enkel',
    'setting_compact-work-rows_label': 'Kompakte arbeidsrader',
    'setting_work-indicator_label': 'Arbeidsindikator',
    'setting_work-indicator_rox': 'Standard',
    'setting_work-indicator_grid': 'Rutenett',
    'setting_work-indicator_dots': 'Prikker',
    'setting_label-shimmer_label': 'Skimmer på aktive arbeidsetiketter',
    'setting_code-chips_label': 'Innebygde kodebrikker med omriss',
    ui_preview_user_msg: 'Forhåndsvisning av meldingsutkast',
    ui_preview_tool_row: 'Kjører kontroll på arbeidsområde',
    error_variant_invalid:
      'Ugyldig stilvariant avvist; standard samtaleutseende beholdes.',
    diag_variant_unmounted:
      'Samtalestil er slått på, men ingen chat-rot er tilknyttet for øyeblikket.',
  },
  extComputerControl: {
    card_name: 'Datamaskinkontroll',
    card_summary:
      'La en agent jobbe i ett vindu du velger på macOS eller Windows.',
    card_description:
      'Agenten kan bare se og styre det ene vinduet du velger. Passord, innloggingsskjermer, tillatelsesdialoger og alle andre vinduer forblir utilgjengelige. Tilbakekalling av tilgang stopper all inndata umiddelbart.',
    tool_act_title: 'Styr valgt vindu',
    adapter_desktop_title: 'Adapter for skrivebordsvindukontroll',
    panel_settings: 'Datamaskinkontroll',
    perm_computer_control_reason:
      'Observer og send klikk eller skriving bare til det ene vinduet du velger.',
    perm_sessions_read_reason:
      'Knytt vindustilganger til den aktive agentøkten.',
    perm_process_launch_reason:
      'Start det signerte Rox-skrivebordshjelpeprogrammet på macOS eller Windows.',
    setting_system_input_label:
      'Tillat forespørsler om å bruke systemmus og tastatur',
    setting_lease_label: 'Tilgangen utløper etter (minutter)',
    setting_max_hold_label:
      'Maksimal varighet for å holde museknappen inne (ms)',
    setting_protected_apps_label:
      'Ekstra apper agenten aldri kan berøre (kommadelt)',
    setting_screenshot_edge_label:
      'Maksimal lengde på skjermbildets lengste side (px)',
    picker_title: 'Velg et vindu for agenten',
    picker_empty: 'Ingen vinduer kan deles akkurat nå.',
    action_grant_window: 'Del valgt vindu',
    action_revoke: 'Tilbakekall tilgang',
    action_stop: 'Stopp datamaskinkontroll',
    status_ready: 'Klar for vindusvalg',
    error_protected_surface: 'Dette vinduet er beskyttet og kan ikke styres.',
    error_window_not_selected: 'Agenten kan bare jobbe i vinduet du har valgt.',
    error_secure_field_focused:
      'Inndata er satt på pause mens et passordfelt er aktivt.',
    error_lease_revoked: 'Tilgangen ble tilbakekalt. Velg vinduet på nytt.',
    error_lease_expired: 'Tilgangen har utløpt. Velg vinduet på nytt.',
    error_session_locked:
      'Skjermen er låst. Datamaskinkontroll er satt på pause.',
    error_helper_unavailable:
      'Hjelpeprogrammet kjører ikke. Åpne utvidelsesinnstillingene.',
    error_os_permission_missing:
      'Gi Rox-hjelpeprogrammet tilgang til Tilgjengelighet og Skjermopptak i systeminnstillingene.',
    error_unsupported_platform:
      'Datamaskinkontroll fungerer bare på macOS- og Windows-datamaskiner.',
    help_undo:
      'Inndata som allerede er sendt, kan ikke angres. Kontroller vinduet før neste steg.',
  },
  extConnectionsManager: {
    card_name: 'Tilkoblinger',
    card_summary: 'Administrer koblinger og eksterne MCP-servere.',
    card_description:
      'Én side for tilkoblede apper og egendefinerte MCP-servere. Legg til en server, test den, slå den av eller på, og fjern den. En server som er slått av, gir ingen verktøy til agenten.',
    help_overview:
      'Hvis du slår av utvidelsen, beholdes de lagrede MCP-serverne dine i Innstillinger. Fjerner du en server, slettes OAuth-tillatelsen dens.',
    listing_first_run: 'Legg til en MCP-server',
    page_connections_title: 'Tilkoblinger',
    action_add: 'Legg til MCP-server',
    action_test: 'Test tilkobling',
    action_enable: 'Slå på',
    action_disable: 'Slå av',
    action_remove: 'Fjern',
    tool_probe_title: 'Test tilkobling til MCP-server',
    tool_invoke_title: 'Kall administrert MCP-verktøy',
    perm_connections_manage_reason:
      'Vis, legg til, slå på, slå av, test og fjern MCP-serverne dine.',
    perm_sessions_read_reason: 'Oppdater tilkoblingsstatus for åpne økter.',
    perm_network_connect_reason:
      'Test lagrede servere som passerer adressebeskyttelsen og organisasjonens tillatelsesliste.',
    setting_allowed_hosts_label: 'Tillatte serververter',
    setting_allowed_hosts_help:
      'Kommadelte vertsmønstre (f.eks. mcp.example.com, *.example.com). Tomt felt bruker bare Rox-adressebeskyttelsen.',
    setting_confirm_before_enable_label: 'Bekreft før en server slås på',
    form_name_label: 'Servernavn',
    form_url_label: 'Server-URL',
    status_enabled: 'På',
    status_disabled: 'Av',
    test_ok: 'Tilkoblet. Verktøy: {{count}}',
    test_failed: 'Kunne ikke koble til: {{reason}}',
    ui_empty: 'Ingen egendefinerte MCP-servere lagt til ennå.',
    ui_server_added: 'La til serveren {{name}}.',
    error_host_not_allowed: 'Organisasjonen din tillater ikke denne adressen.',
    error_name_taken: 'Det finnes allerede en server med dette navnet.',
    error_conflict: 'Listen ble endret. Se over den og prøv igjen.',
    error_invalid_draft: 'Kontroller servernavn, URL og hoder.',
    confirm_enable:
      'Denne serveren vil motta forespørsler fra agentene dine. Vil du slå den på?',
    diag_missing_permission:
      'Gi tillatelsen connections.manage for å administrere MCP-servere.',
  },
  extConnectorDingtalk: {
    card_name: 'DingTalk-arbeidsdata',
    card_summary: 'Les DingTalk-timeplanen din fra Rox gjennom dws.',
    card_description:
      'Koble til DingTalk-kontoen som dws bruker på datamaskinen din. Agenten leser timeplanen kontoen din kan se. En avslått autorisasjon stopper handlingen: Rox prøver ikke på nytt og starter ingen ny innlogging. Rox installerer ikke dws.',
    tool_run_title: 'Les DingTalk-timeplan',
    adapter_cli_title: 'Leverandøradapter for dws',
    setting_bin_dir_label: 'Mappe med dws',
    setting_allow_changes_label: 'Tillat endringer',
    setting_timeout_label: 'Tidsgrense for kommando (ms)',
    help_admin:
      'Organisasjonsadministratoren din må tillate CLI-tilgang i DingTalk-utviklerkonsollen.',
    detail_connected_as: 'Logget inn som {{name}}, {{corp}}',
    account_title: 'DingTalk-konto',
    status_connected: 'Tilkoblet',
    status_disconnected: 'Ikke tilkoblet',
    status_checking: 'Kontrollerer',
    status_unavailable: 'Utilgjengelig',
    action_connect: 'Koble til DingTalk',
    action_sign_out: 'Logg ut',
    action_retry: 'Prøv igjen',
    action_cancel: 'Avbryt',
    action_open: 'Åpne autorisasjonsside',
    sign_out_body:
      'Dette logger også ut CLI-et i din egen terminal på den datamaskinen.',
    perm_launch: 'Kjør leverandør-CLI-et dws på valgt datamaskin.',
    perm_read: 'Les data kontoen din har tilgang til.',
    perm_write: 'Endre data etter at du tillater det.',
    perm_connect: 'Logg kontoen inn og ut.',
    help_shared:
      'CLI-et har én innlogging per datamaskin. Rox og terminalen din deler den.',
    help_disable:
      'Når utvidelsen slås av, fjernes verktøyet, veiledningen og kontodelen. Rox-dokumentene og øktene dine beholdes.',
    error_cli_missing:
      'dws er ikke installert på denne datamaskinen. Rox installerer den ikke. Installer den selv eller angi mappen i Innstillinger.',
    error_cli_not_executable:
      'dws ble funnet, men kan ikke kjøres. Kontroller filtillatelsene.',
    error_platform: 'DingTalk støttes ikke på denne datamaskinplattformen.',
    error_no_runtime: 'Velg en datamaskin for denne utvidelsen først.',
    error_signed_out:
      'DingTalk er ikke tilkoblet. Koble den til på utvidelsessiden.',
    error_unverified: 'Kunne ikke bekrefte DingTalk-innloggingen. Prøv igjen.',
    error_auth_denied:
      'Autorisasjonen ble avslått. Ingenting ble lagret, og ingen ny innlogging ble startet.',
    error_change_not_allowed:
      'Denne handlingen endrer data. Endringer er ikke tillatt for denne utvidelsen.',
    error_command_failed: 'Kommandoen mislyktes.',
    error_timeout: 'Kommandoen ble ikke ferdig i tide.',
    error_output_too_large: 'Kommandoen returnerte mer enn 1 MiB.',
    error_revoked: 'Tilgangen ble tilbakekalt. Kommandoen ble ikke kjørt.',
  },
  extConnectorFeishu: {
    card_name: 'Feishu- / Lark-dokumenter',
    card_summary: 'Les og rediger Feishu-dokumenter fra Rox gjennom lark-cli.',
    card_description:
      'Koble til Feishu- eller Lark-kontoen som lark-cli allerede bruker på datamaskinen din. Agenten åpner dokumenter du har tilgang til, og redigerer dem etter at du tillater endringer. Rox installerer ikke lark-cli.',
    tool_run_title: 'Kjør Feishu-dokumenthandling',
    adapter_cli_title: 'Leverandøradapter for lark-cli',
    setting_bin_dir_label: 'Mappe med lark-cli',
    setting_allow_changes_label: 'Tillat endringer',
    setting_timeout_label: 'Tidsgrense for kommando (ms)',
    settings_link_app: 'Knytt app',
    error_no_app: 'Ingen Feishu-app er knyttet i lark-cli. Knytt en app først.',
    confirm_replace_app:
      'Å knytte en annen app erstatter gjeldende lark-cli-konfigurasjon og tilhørende innlogginger.',
    account_title: 'Feishu-konto',
    status_connected: 'Tilkoblet',
    status_disconnected: 'Ikke tilkoblet',
    status_checking: 'Kontrollerer',
    status_unavailable: 'Utilgjengelig',
    action_connect: 'Koble til Feishu',
    action_sign_out: 'Logg ut',
    action_retry: 'Prøv igjen',
    action_cancel: 'Avbryt',
    action_open: 'Åpne autorisasjonsside',
    sign_out_body:
      'Dette logger også ut CLI-et i din egen terminal på den datamaskinen.',
    perm_launch: 'Kjør leverandør-CLI-et lark-cli på valgt datamaskin.',
    perm_read: 'Les data kontoen din har tilgang til.',
    perm_write: 'Endre data etter at du tillater det.',
    perm_connect: 'Logg kontoen inn og ut.',
    help_shared:
      'CLI-et har én innlogging per datamaskin. Rox og terminalen din deler den.',
    help_disable:
      'Når utvidelsen slås av, fjernes verktøyet, veiledningen og kontodelen. Rox-dokumentene og øktene dine beholdes.',
    error_cli_missing:
      'lark-cli er ikke installert på denne datamaskinen. Rox installerer den ikke. Installer den selv eller angi mappen i Innstillinger.',
    error_cli_not_executable:
      'lark-cli ble funnet, men kan ikke kjøres. Kontroller filtillatelsene.',
    error_platform: 'Feishu støttes ikke på denne datamaskinplattformen.',
    error_no_runtime: 'Velg en datamaskin for denne utvidelsen først.',
    error_signed_out:
      'Feishu er ikke tilkoblet. Koble den til på utvidelsessiden.',
    error_unverified: 'Kunne ikke bekrefte Feishu-innloggingen. Prøv igjen.',
    error_auth_denied:
      'Autorisasjonen ble avslått. Ingenting ble lagret, og ingen ny innlogging ble startet.',
    error_change_not_allowed:
      'Denne handlingen endrer data. Endringer er ikke tillatt for denne utvidelsen.',
    error_command_failed: 'Kommandoen mislyktes.',
    error_timeout: 'Kommandoen ble ikke ferdig i tide.',
    error_output_too_large: 'Kommandoen returnerte mer enn 1 MiB.',
    error_revoked: 'Tilgangen ble tilbakekalt. Kommandoen ble ikke kjørt.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary: 'Se Tencent Meeting-timeplanen din i Rox gjennom tmeet.',
    card_description:
      'Koble til Tencent Meeting-kontoen som tmeet bruker på datamaskinen din. Agenten viser dagens møter i tidssonen din. Endring av et møte krever egen tillatelse. Rox installerer ikke tmeet.',
    tool_run_title: 'Vis eller oppdater timeplan i Tencent Meeting',
    adapter_cli_title: 'Leverandøradapter for tmeet',
    setting_bin_dir_label: 'Mappe med tmeet',
    setting_allow_changes_label: 'Tillat endringer',
    setting_timeout_label: 'Tidsgrense for kommando (ms)',
    setting_time_zone_label: 'Tidssone for møtelister',
    detail_connected_as: 'Logget inn som {{name}}',
    help_tz: 'Klokkeslett vises i tidssonen til Rox-profilen din.',
    account_title: 'Tencent Meeting-konto',
    status_connected: 'Tilkoblet',
    status_disconnected: 'Ikke tilkoblet',
    status_checking: 'Kontrollerer',
    status_unavailable: 'Utilgjengelig',
    action_connect: 'Koble til Tencent Meeting',
    action_sign_out: 'Logg ut',
    action_retry: 'Prøv igjen',
    action_cancel: 'Avbryt',
    action_open: 'Åpne autorisasjonsside',
    sign_out_body:
      'Dette logger også ut CLI-et i din egen terminal på den datamaskinen.',
    perm_launch: 'Kjør leverandør-CLI-et tmeet på valgt datamaskin.',
    perm_read: 'Les data kontoen din har tilgang til.',
    perm_write: 'Endre data etter at du tillater det.',
    perm_connect: 'Logg kontoen inn og ut.',
    help_shared:
      'CLI-et har én innlogging per datamaskin. Rox og terminalen din deler den.',
    help_disable:
      'Når utvidelsen slås av, fjernes verktøyet, veiledningen og kontodelen. Rox-dokumentene og øktene dine beholdes.',
    error_cli_missing:
      'tmeet er ikke installert på denne datamaskinen. Rox installerer den ikke. Installer den selv eller angi mappen i Innstillinger.',
    error_cli_not_executable:
      'tmeet ble funnet, men kan ikke kjøres. Kontroller filtillatelsene.',
    error_platform:
      'Tencent Meeting støttes ikke på denne datamaskinplattformen.',
    error_no_runtime: 'Velg en datamaskin for denne utvidelsen først.',
    error_signed_out:
      'Tencent Meeting er ikke tilkoblet. Koble den til på utvidelsessiden.',
    error_unverified:
      'Kunne ikke bekrefte Tencent Meeting-innloggingen. Prøv igjen.',
    error_auth_denied:
      'Autorisasjonen ble avslått. Ingenting ble lagret, og ingen ny innlogging ble startet.',
    error_change_not_allowed:
      'Denne handlingen endrer data. Endringer er ikke tillatt for denne utvidelsen.',
    error_command_failed: 'Kommandoen mislyktes.',
    error_timeout: 'Kommandoen ble ikke ferdig i tide.',
    error_output_too_large: 'Kommandoen returnerte mer enn 1 MiB.',
    error_revoked: 'Tilgangen ble tilbakekalt. Kommandoen ble ikke kjørt.',
  },
  extConnectorWecom: {
    card_name: 'WeCom-katalog',
    card_summary: 'Finn kolleger i WeCom-katalogen fra Rox gjennom wecom-cli.',
    card_description:
      'Koble til WeCom-boten som wecom-cli bruker på datamaskinen din. Agenten søker i katalogen etter navn og viser personens avdeling og tittel. Rox installerer ikke wecom-cli.',
    tool_run_title: 'Søk i WeCom-katalogen',
    adapter_cli_title: 'Leverandøradapter for wecom-cli',
    setting_bin_dir_label: 'Mappe med wecom-cli',
    setting_allow_changes_label: 'Tillat endringer',
    setting_timeout_label: 'Tidsgrense for kommando (ms)',
    help_no_revoke:
      'wecom-cli kan ikke tilbakekalle autorisasjonen sin. Frakobling blokkerer alle kommandoer i Rox umiddelbart. CLI-innloggingen på datamaskinen blir værende til du fjerner den selv.',
    action_disconnect: 'Koble fra',
    action_change_bot: 'Bytt bot',
    account_title: 'WeCom-konto',
    status_connected: 'Tilkoblet',
    status_disconnected: 'Ikke tilkoblet',
    status_checking: 'Kontrollerer',
    status_unavailable: 'Utilgjengelig',
    action_connect: 'Koble til WeCom',
    action_sign_out: 'Logg ut',
    action_retry: 'Prøv igjen',
    action_cancel: 'Avbryt',
    action_open: 'Åpne autorisasjonsside',
    sign_out_body:
      'Dette logger også ut CLI-et i din egen terminal på den datamaskinen.',
    perm_launch: 'Kjør leverandør-CLI-et wecom-cli på valgt datamaskin.',
    perm_read: 'Les data kontoen din har tilgang til.',
    perm_write: 'Endre data etter at du tillater det.',
    perm_connect: 'Koble WeCom-kontoen til og fra.',
    help_shared:
      'CLI-et har én innlogging per datamaskin. Rox og terminalen din deler den.',
    help_disable:
      'Når utvidelsen slås av, fjernes verktøyet, veiledningen og kontodelen. Rox-dokumentene og øktene dine beholdes.',
    error_cli_missing:
      'wecom-cli er ikke installert på denne datamaskinen. Rox installerer den ikke. Installer den selv eller angi mappen i Innstillinger.',
    error_cli_not_executable:
      'wecom-cli ble funnet, men kan ikke kjøres. Kontroller filtillatelsene.',
    error_platform: 'WeCom støttes ikke på denne datamaskinplattformen.',
    error_no_runtime: 'Velg en datamaskin for denne utvidelsen først.',
    error_signed_out:
      'WeCom er ikke tilkoblet. Koble den til på utvidelsessiden.',
    error_unverified: 'Kunne ikke bekrefte WeCom-innloggingen. Prøv igjen.',
    error_auth_denied:
      'Autorisasjonen ble avslått. Ingenting ble lagret, og ingen ny innlogging ble startet.',
    error_change_not_allowed:
      'Denne handlingen endrer data. Endringer er ikke tillatt for denne utvidelsen.',
    error_command_failed: 'Kommandoen mislyktes.',
    error_timeout: 'Kommandoen ble ikke ferdig i tide.',
    error_output_too_large: 'Kommandoen returnerte mer enn 1 MiB.',
    error_revoked: 'Tilgangen ble tilbakekalt. Kommandoen ble ikke kjørt.',
  },
  extControlPackage: {
    card_name: 'Kontrollpakke for godkjenning',
    card_summary:
      'Ren testpakke med kommando, sidepanel og hendelseshåndterer for å verifisere vertens utvidbarhet.',
    card_description:
      'Kobler seg til gjennom standard Rox Extension SDK uten spesialbehandling i verten. Ekskludert fra de 50 kuraterte katalogtilpasningene.',
    listing_task:
      'Verifiser registrering av kommandoer, paneler og hendelser, tillatelseskontroller og ren nedstengning.',
    listing_example:
      'Kjør kontroll-ping-kommandoen, inspiser sidepanelet, lever en hendelse to ganger og slå av pakken.',
    listing_first_run: 'Kjør kontroll-ping',
    cap_command: 'Registrerer én handling i kommandopaletten',
    cap_panel: 'Viser ett sidepanel på dokumenter og oppgaver',
    cap_event: 'Håndterer object.opened og notification.received idempotent',
    command_ping: 'Kontroll: kjør ping-sjekk',
    command_ping_keyword: 'kontroll ping godkjenning',
    panel_title: 'Status for kontrollpakke',
    panel_no_target: 'Intet aktivt objekt',
    panel_target_label: 'Mål',
    panel_ping_count_label: 'Fullførte pings',
    panel_last_marker_label: 'Siste markør',
    panel_event_count_label: 'Unike hendelser',
    panel_none: 'Ingen',
    perm_tasks_read_reason:
      'Leser en avgrenset oppgaveliste under kontroll-ping-kommandoen for å bekrefte vertens tillatelseshåndheving.',
    setting_marker_prefix_label: 'Markørprefiks',
    setting_marker_prefix_help:
      'Prefiks som skrives til ping-markøren i utvidelsens lagring.',
    toast_ping_done: 'Kontroll-ping {{marker}} ({{count}} oppgaver)',
    diag_not_active: 'Kontrollpakken er ikke aktiv.',
    diag_permission_missing: 'Påkrevd tillatelse tasks.read er ikke gitt.',
  },
  extConversationGroups: {
    card_name: 'Samtalegrupper',
    card_summary:
      'Sorter og grupper samtaler i sammenleggbare seksjoner med tillatte massehandlinger.',
    card_description:
      'Organiserer samtaler med manuell rekkefølge, sorteringsmoduser og sammenleggbare seksjoner. Kjører massehandlinger på valgte samtaler mens tillatelser kontrolleres per element og delvise resultater rapporteres. Rekkefølgen beholdes mellom omstarter per profil.',
    help_overview:
      'Bytt sorteringsrekkefølge til Manuell for å dra samtaler i ønsket rekkefølge, eller velg flere samtaler for massehandlinger.',
    listing_first_run: 'Åpne Samtalegrupper',
    panel_groups: 'Samtalegrupper',
    panel_settings: 'Samtalegrupper',
    action_bulk: 'Massehandling for samtaler',
    command_collapse_all: 'Slå sammen alle samtaleseksjoner',
    perm_sessions_read_reason:
      'Vis samtaler du kan åpne, for å sortere og gruppere dem.',
    perm_sessions_write_reason:
      'Arkiver, gjenopprett eller merk valgte samtaler der du har tillatelse.',
    perm_profile_read_reason:
      'Knytt lagret rekkefølge, egendefinerte grupper og sammenslåtte seksjoner til aktiv profil.',
    'setting_sort-mode_label': 'Sorteringsrekkefølge',
    'setting_sort-mode_manual': 'Manuell',
    'setting_sort-mode_recent': 'Nyeste først',
    'setting_sort-mode_waiting': 'Ventet lengst',
    'setting_sort-mode_created': 'Opprettelsesdato',
    'setting_group-by_label': 'Grupper etter',
    'setting_group-by_none': 'Ingen',
    'setting_group-by_status': 'Status',
    'setting_group-by_type': 'Type',
    'setting_group-by_custom': 'Egendefinerte grupper',
    'setting_confirm-bulk_label': 'Spør før massehandlinger kjøres',
    ui_result_partial:
      '{{done}} fullført, {{refused}} avvist, {{unchanged}} uendret',
    ui_ungrouped: 'Ugruppert',
    ui_empty: 'Ingen samtaler i denne seksjonen',
    error_no_permission: 'Du kan ikke endre denne samtalen.',
    error_order_not_saved: 'Kunne ikke lagre samtalerekkefølgen.',
    diag_missing_sessions_read:
      'Samtalegrupper krever sessions.read for å vise samtaler.',
    diag_missing_sessions_write:
      'Massehandlinger er utilgjengelige fordi sessions.write er tilbakekalt.',
  },
  extConversationTitles: {
    card_name: 'Samtalefølgende titler',
    card_summary:
      'Oppdater automatiske titler ved temaskifte samtidig som manuelle titler beholdes.',
    card_description:
      'Når temaet i en samtale endres, oppdateres den automatiske tittelen ut fra meldingene dine ved hjelp av model.call og sessions.rename. En treffende tittel beholdes ordrett, og en manuelt redigert tittel overskrives aldri.',
    help_overview:
      'Når utvidelsen slås av, beholdes alle gjeldende titler, og innebygd navngiving fra første melding forblir aktiv. Bruk «Behold denne tittelen» for å låse en tittel mot automatiske oppdateringer.',
    listing_first_run: 'Oppdater samtaletittelen nå',
    command_refresh_title: 'Oppdater tittel nå',
    keyword_title: 'tittel',
    keyword_rename: 'gi nytt navn',
    action_pin_title: 'Behold denne tittelen',
    panel_settings: 'Samtalefølgende titler',
    perm_sessions_read_reason:
      'Les ledetekstmeldingene dine for å avgjøre om tittelen bør oppdateres.',
    perm_sessions_write_reason:
      'Gi nytt navn til samtaler der tittelen ble generert automatisk.',
    perm_model_call_reason:
      'Be en rask modell om en konsis tittel når temaet endres.',
    'setting_target-words_label': 'Ønsket tittellengde (ord)',
    'setting_target-words_help':
      'Målantall ord for ikke-CJK-titler, fra 1 til 20.',
    'setting_target-cjk-characters_label': 'Ønsket tittellengde (CJK-tegn)',
    'setting_target-cjk-characters_help':
      'Målantall tegn for CJK-titler, fra 2 til 40.',
    'setting_max-input-bytes_label': 'Maksimal ledetekststørrelse (byte)',
    'setting_max-input-bytes_help':
      'Samtaler som overskrider denne JSON-bytegrensen, hoppes over uten avkorting.',
    'setting_max-output-tokens_label': 'Maks antall utdata-tokens',
    'setting_max-output-tokens_help':
      'Tokengrense for svaret fra tittelmodellen, fra 8 til 128.',
    'setting_timeout-ms_label': 'Modelltidsavbrudd (ms)',
    'setting_timeout-ms_help':
      'Maksimal ventetid for ett kall for tittelgenerering, fra 1 000 til 60 000 ms.',
    setting_scope_label: 'Hvor titler oppdateres',
    setting_scope_help:
      'Velg bare klassiske chatter eller både klassiske chatter og agentøkter.',
    setting_scope_classic: 'Bare klassiske AI-chatter',
    setting_scope_all: 'Klassiske AI-chatter og agentøkter',
    'setting_min-prompts-before-retitle_label':
      'Minimum antall meldinger før automatisk oppdatering',
    'setting_min-prompts-before-retitle_help':
      'Antall brukermeldinger som kreves før automatisk kontroll av temaskifte kjøres.',
    ui_pinned_badge: 'Tittel låst (manuell)',
    ui_generated_badge: 'Automatisk tittel',
    ui_title_updated: 'Oppdaterte tittelen til «{{title}}»',
    ui_title_unchanged: 'Gjeldende tittel passer fortsatt til temaet.',
    ui_title_pinned_toast: 'Tittelen er låst mot automatiske oppdateringer.',
    ui_diag_ok: 'Samtalefølgende titler fungerer som normalt.',
    error_title_pinned:
      'Denne tittelen ble redigert manuelt og overskrives aldri automatisk.',
    error_input_too_large:
      'Meldingene overskrider bytegrensen. Tittelen forblir uendret.',
    error_not_admitted:
      'Automatiske titler er satt på pause: AI-brukskvoten er nådd.',
    error_empty_title: 'Modellen returnerte en tom eller ugyldig tittel.',
    error_permission_denied:
      'Nødvendige tillatelser (sessions.read, sessions.write, model.call) mangler.',
    error_invalid_settings:
      'Innstillingene for tittelgenerering er utenfor tillatte grenser.',
  },
  extDeepseekChatImport: {
    card_name: 'Import av DeepSeek-chatter',
    card_summary:
      'Last opp en eksportert ZIP-fil fra DeepSeek til et arbeidsområde du velger.',
    card_description:
      'Importer chattene du eksporterte fra DeepSeek-nettstedet. Hver samtale blir en Rox-chat med opprinnelig tittel, spørsmål, resonnement, lenker og svar. Hvis du importerer det samme arkivet på nytt, opprettes ingen duplikater.',
    help_overview:
      'Hvis du slår av utvidelsen, beholdes de importerte chattene.',
    listing_first_run: 'Importer DeepSeek-chatter',
    command_open_import: 'Importer DeepSeek-chatter',
    panel_import_title: 'Importer DeepSeek-chatter',
    page_settings_title: 'Import av DeepSeek-chatter',
    tool_import_status_title: 'Importstatus for DeepSeek',
    perm_files_read_reason: 'Les ZIP-eksportarkivet du velger.',
    perm_documents_write_reason:
      'Opprett én chat for hver importerte samtale i arbeidsområdet du velger.',
    setting_max_sessions_label: 'Maks antall samtaler per import',
    setting_max_upload_bytes_label: 'Maksimal arkivstørrelse (byte)',
    setting_max_entry_bytes_label: 'Maksimal oppføringsstørrelse (byte)',
    setting_max_zip_entries_label: 'Maks antall ZIP-oppføringer',
    setting_max_title_chars_label: 'Maksimal lengde på chattittel',
    dialog_file: 'Eksportfil',
    dialog_target: 'Arbeidsområde',
    dialog_import: 'Importer',
    dialog_progress: 'Importerer {{done}}/{{total}}',
    dialog_result:
      'Importerte {{imported}}. Allerede importert: {{existing}}. Hoppet over: {{skipped}}.',
    error_too_large: 'Arkivet overskrider størrelsesgrensen.',
    error_unsafe_path:
      'Arkivet inneholder en filsti utenfor arkivet. Ingenting ble importert.',
    error_unreadable_archive: 'Filen er ikke et lesbart ZIP-arkiv.',
    error_missing_manifest: 'Arkivet mangler manifest.json.',
    error_missing_index: 'Arkivet mangler chat_session_index.json.',
    error_unsupported_version: 'Denne eksportversjonen støttes ikke.',
    error_no_conversations: 'Eksporten inneholder ingen samtaler.',
    error_target_not_found: 'Det valgte arbeidsområdet finnes ikke lenger.',
    error_busy: 'En annen import pågår allerede.',
    error_cancelled: 'Importen ble avbrutt.',
  },
  extExternalTaskboard: {
    card_name: 'Ekstern oppgavetavle',
    card_summary:
      'Saker fra GitHub, GitLab, Gitea, Linear og Jira for et prosjekt som liste og kanban-tavle.',
    card_description:
      'Knytt én ekstern sporingstjeneste til et prosjekt og vis sakene i liste- eller kanban-visning med sideinndeling, hurtigbufring og synkroniseringsstatus. Bytter du tilkoblet konto, slettes alle gamle hurtigbufrede rader umiddelbart. Skrivebeskyttet i v0.1.',
    help_overview:
      'Denne versjonen leser eksterne saker uten å endre dem. Ved kontobytte slettes hurtigbufrede data fra forrige konto.',
    listing_first_run: 'Åpne ekstern oppgavetavle',
    panel_board: 'Eksterne oppgaver',
    panel_settings: 'Ekstern oppgavetavle',
    action_link_source: 'Knytt ekstern sporingstjeneste',
    command_refresh: 'Oppdater ekstern oppgavetavle',
    keyword_taskboard: 'oppgavetavle',
    keyword_kanban: 'kanban',
    tool_list_title: 'Vis hurtigbufrede saker fra ekstern sporingstjeneste',
    adapter_source_title: 'HTTP-adapter for ekstern sporingstjeneste',
    perm_tasks_read_reason:
      'Les oppgavemetadata for prosjektet for å knytte en ekstern sporingstjeneste.',
    perm_sessions_read_reason:
      'Gi agentøkter i prosjektet tilgang til hurtigbufrede eksterne oppgaver.',
    perm_connections_use_reason:
      'Les eksterne saker via den valgte tilkoblingen til sporingstjenesten.',
    perm_network_connect_reason:
      'Kall offisielle API-er for godkjente verter (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Sporingstjeneste',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'GitHub-repositorium (owner/repo)',
    'setting_gitlab-project_label': 'GitLab-prosjekt (host/group/project)',
    'setting_gitea-repo_label': 'Gitea-repositorium (host/owner/repo)',
    'setting_linear-team-key_label': 'Teamnøkkel i Linear',
    'setting_jira-base-url_label':
      'Nettadresse til Jira (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Prosjektnøkkel i Jira',
    'setting_default-layout_label': 'Standard oppsett',
    layout_list: 'Liste',
    layout_board: 'Kanban-tavle',
    'setting_cache-ttl-minutes_label': 'Hurtigbufferens levetid (minutter)',
    'setting_max-pages-per-sync_label': 'Maks antall sider per synkronisering',
    category_backlog: 'Etterslep',
    category_todo: 'Gjøremål',
    category_in_progress: 'Pågår',
    category_in_review: 'Til gjennomgang',
    category_done: 'Ferdig',
    status_idle: 'Inaktiv',
    status_syncing: 'Synkroniserer side {{page}}',
    status_ok: 'Synkronisert ({{count}} saker, {{pages}} sider)',
    status_partial: 'Delvis synkronisert ({{count}} saker)',
    status_stale: 'Viser hurtigbufrede data (utdatert)',
    status_error: 'Synkronisering mislyktes',
    error_AUTH_REQUIRED: 'Koble til kontoen for sporingstjenesten på nytt.',
    error_HOST_NOT_GRANTED: 'Tilgang til denne verten er ikke gitt.',
    error_RATE_LIMITED:
      'Forespørselsgrensen for sporingstjenesten er nådd. Prøv igjen om {{seconds}} s.',
    error_PAGINATION_LOOP:
      'Sporingstjenesten gjentok en sidemarkør. Innlastingen ble stoppet.',
    error_JIRA_URL_INVALID:
      'Jira-URL må være en HTTPS-adresse under atlassian.net.',
    error_permission_denied:
      'Utvidelsen har ikke tillatelse til å få tilgang til oppgaver.',
    ui_empty: 'Ingen hurtigbufrede eksterne saker ennå.',
  },
  extGitWorktrees: {
    card_name: 'Git-arbeidstrær',
    card_summary: 'Opprett og bytt Git-arbeidstrær fra en økt.',
    card_description:
      'Be om arbeid på en ny gren. Agenten oppretter et separat Git-arbeidstre, fortsetter der og kan gå tilbake til den opprinnelige utsjekkingen. Din nåværende utsjekking forblir urørt.',
    help_overview:
      'Når utvidelsen slås av, fjernes verktøyene. Eksisterende arbeidstrær og grener beholdes.',
    panel_settings: 'Innstillinger for Git-arbeidstrær',
    adapter_worktree: 'Delt utføreradapter for Git-arbeidstre',
    tool_enter_title: 'Gå inn i Git-arbeidstre',
    tool_exit_title: 'Forlat Git-arbeidstre',
    card_worktree_result: 'Status for Git-arbeidstre',
    badge_worktree_created: 'Arbeidstre opprettet',
    badge_worktree_entered: 'Gikk inn i arbeidstre',
    label_path: 'Sti',
    label_branch: 'Gren',
    label_base_commit: 'Grunncommit',
    perm_sessions_read_reason:
      'Les rotmappen for øktens repositorium og status for arbeidstrær.',
    perm_sessions_write_reason:
      'Flytt denne økten inn i arbeidstreet og tilbake igjen.',
    perm_process_launch_reason:
      'Kjører Git på maskinen din for å opprette og liste opp arbeidstrær.',
    perm_files_write_reason:
      'Skriver den nye utsjekkingen under .agents/worktrees i repositoriet.',
    setting_directory_label: 'Mappe for arbeidstrær i repositoriet',
    'setting_name-prefix_label': 'Prefiks for genererte navn',
    'setting_retain-on-archive_label':
      'Behold arbeidstrær når en økt arkiveres',
    'setting_timeout-ms_label': 'Tidsavbrudd for Git-kommando (ms)',
    'setting_max-output-bytes_label': 'Maksimal Git-utdata (byte)',
    error_already_exists:
      'En gren eller mappe med dette navnet finnes allerede. Velg et annet navn eller gå inn i det eksisterende arbeidstreet.',
    error_not_found:
      'Fant ikke noe arbeidstre med dette navnet i repositoriet.',
    error_not_entered: 'Denne økten er ikke inne i et arbeidstre.',
    error_invalid_argument:
      'Navnet på arbeidstreet eller startrevisjonen er ikke gyldig.',
    error_command_failed:
      'Git rapporterte en feil. Grenen og mappen som ble opprettet så langt, beholdes.',
    error_timeout:
      'Git ble ikke ferdig i tide. Kontroller repositoriet før du prøver igjen.',
    error_executor_unavailable:
      'Denne økten har ingen tilkoblet maskin. Par en maskin i Innstillinger for å bruke arbeidstrær.',
  },
  extGithubAgent: {
    card_name: 'GitHub for Agenter',
    card_summary:
      'Koble til tillatte repositorier, velg en sak eller pull request og send konteksten til en agent.',
    card_description:
      'Viser saker og pull requester fra repositoriene du tillater. Velg én i meldingsfeltet eller legg ved et merket diff-utdrag i en agentøkt. Tilbakekaller du et repositorium, fjernes det fra søk og hurtigbuffer umiddelbart.',
    help_overview:
      'Tillat minst ett repositorium i Innstillinger. Hurtigbufrede saker og pull requester synkroniseres hvert 15. minutt og holdes innenfor listen over tillatte repositorier.',
    listing_first_run: 'Åpne GitHub-elementer',
    panel_items: 'GitHub',
    panel_settings: 'GitHub for Agenter',
    action_attach_selection: 'Legg ved diff-utdrag',
    command_pick_item: 'Velg GitHub-sak eller pull request',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Vis GitHub-saker og pull requester',
    tool_get_item_title: 'Åpne GitHub-sak eller pull request',
    tool_send_diff_title: 'Send diff-utdrag til agent',
    perm_sessions_read_reason:
      'Les aktiv agentøkt for å knytte saker og pull requester.',
    perm_sessions_start_reason:
      'Start en agentkjøring med valgt sak, pull request eller diff-utdrag.',
    perm_connections_use_reason:
      'Les saker og pull requester gjennom din tilkoblede GitHub-konto.',
    perm_network_connect_reason: 'Kall GitHub REST API på api.github.com.',
    'setting_allowed-repos_label': 'Tillatte repositorier',
    'setting_allowed-repos_help':
      'Eksplisitt liste over owner/repo-oppføringer. Tom liste synkroniserer ingenting.',
    'setting_sync-issues_label': 'Synkroniser saker',
    'setting_sync-pull-requests_label': 'Synkroniser pull requester',
    'setting_max-diff-lines_label': 'Maks antall linjer i diff-utdrag',
    'setting_max-diff-lines_help':
      'Maksimalt antall linjer som tas med i ett vedlagt diff-utdrag (20 til 500).',
    ui_empty_allowlist:
      'Ingen repositorier er tillatt ennå. Legg til et repositorium i Innstillinger.',
    ui_empty_items:
      'Ingen hurtigbufrede saker eller pull requester for de tillatte repositoriene.',
    ui_revoke_repo: 'Tilbakekall repositorium',
    ui_send_to_agent: 'Send til agent',
    ui_refresh: 'Oppdater',
    ui_diff_attached:
      'La ved {{file}}:{{start}}-{{end}} fra {{repo}}#{{number}}',
    error_github_not_linked:
      'Koble til GitHub-kontoen din i Innstillinger først.',
    error_repository_not_allowed:
      'Dette repositoriet står ikke på listen over tillatte repositorier.',
    error_rate_limited:
      'Forespørselsgrensen hos GitHub er nådd. Synkroniseringen fortsetter automatisk.',
    error_permission_denied:
      'Utvidelsen har ikke tillatelse til denne handlingen.',
    diag_no_repos_allowed:
      'Ingen repositorier er tillatt. Legg til minst én owner/repo-oppføring.',
    diag_connection_missing:
      'GitHub-tilkobling eller nettverkstilgang er ikke gitt.',
  },
  extGitlabMergeRequests: {
    card_name: 'GitLab-panel',
    card_summary:
      'Endringer og kontroller for merge requests ved siden av økten.',
    card_description:
      'Ha en GitLab merge request ved siden av samtalen din. Se status, pipeline-jobber og diff ved gjeldende head. Start en økt i et eget arbeidstre for å isolere en oppgave.',
    help_readonly:
      'Versjon 1 er skrivebeskyttet. Kommenter, godkjenn og flett i GitLab.',
    listing_first_run: 'Åpne panel for GitLab merge request',
    panel_gitlab_mr: 'GitLab merge request',
    panel_settings: 'Innstillinger for GitLab-panel',
    action_open_mr: 'Åpne merge request',
    action_start_worktree: 'Start økt i arbeidstre',
    action_connect_gitlab: 'Koble til GitLab',
    perm_sessions_read_reason:
      'Finner lenker til merge requests i verktøyresultatene fra denne økten.',
    perm_network_connect_reason:
      'Leser merge requests, differ og pipeline-jobber fra GitLab-vertene du oppgir.',
    perm_secrets_use_reason:
      'Bruker en skjult legitimasjonsreferanse for GitLab-innlogging. Tokenet lagres kryptert og vises aldri.',
    setting_hosts_label: 'GitLab-verter',
    setting_hosts_help:
      'Legg til en selvdriftet vert med navn, for eksempel gitlab.example.com.',
    'setting_timeout-ms_label': 'Tidsavbrudd for forespørsel (ms)',
    'setting_max-output-bytes_label': 'Maksimal svarstørrelse (byte)',
    'setting_status-batch-size_label': 'Gruppestørrelse for statusspørringer',
    'setting_max-concurrent-requests_label':
      'Maks antall samtidige forespørsler',
    label_ci_checks: 'CI-kontroller',
    label_changed_files: 'Endrede filer',
    state_no_mr_linked:
      'Ingen GitLab merge request er knyttet til denne økten ennå.',
    error_unauthenticated:
      'GitLab avviste innloggingen for {{host}}. Koble til GitLab på nytt.',
    error_unavailable: 'GitLab på {{host}} svarte ikke.',
    error_worktree_unavailable:
      'Worktree-leverandøren er utilgjengelig. Aktiver Git-worktrees eller prøv igjen.',
    error_not_found:
      'Denne merge requesten finnes ikke eller er ikke synlig for kontoen din.',
    error_stale:
      'Merge requesten ble endret. Oppdater for å laste den nye revisjonen.',
    error_too_large:
      'Denne diffen er for stor til å vises her. Åpne den i GitLab.',
    error_host_not_configured:
      '{{host}} står ikke på listen over GitLab-verter. Legg den til i utvidelsesinnstillingene.',
    error_host_conflict: '{{host}} håndteres allerede av GitHub-integrasjonen.',
  },
  extImBots: {
    card_name: 'Feishu-/Lark- og QQ-boter',
    card_summary:
      'Koble meldingsboter til Rox-agenter. Hver chat får sin egen økt.',
    card_description:
      'Opprett så mange Feishu-, Lark- og QQ-boter du vil. Hver bot har sin egen skjulte hemmelighetsreferanse, egen tilgangsregel og egen agent. Hver chat i hver bot har egen historikk, og en gjentatt levering gir aldri et nytt svar.',
    tool_im_reply_title: 'Send botsvar',
    adapter_platform_title: 'Plattformadapter for meldingsboter',
    perm_external_connect_reason:
      'Hold en tilkobling til meldingsplattformen for hver bot.',
    perm_secret_store_reason:
      'Bruk hver bot-hemmelighet via en skjult referanse uten å lese verdien.',
    perm_sessions_read_reason: 'Inspiser økter knyttet til hver bot-chat.',
    perm_sessions_start_reason:
      'La den valgte agenten håndtere innkommende meldinger for hver bot.',
    setting_dedup_hours_label: 'Lagringstid for duplikatfilter (timer)',
    setting_live_channels_label: 'Slå på aktive Feishu-/Lark- og QQ-kanaler',
    page_title: 'Boter',
    action_add: 'Legg til bot',
    action_check: 'Kontroller oppsett',
    action_remove: 'Fjern bot',
    field_platform: 'Plattform',
    field_app_id: 'Applikasjons-ID',
    field_secret: 'Applikasjonshemmelighet',
    field_access: 'Hvem som kan snakke med boten',
    field_access_owner: 'Bare meg',
    field_access_everyone: 'Alle som kan nå den',
    field_agent: 'Agent',
    state_running: 'Tilkoblet',
    state_stopped: 'Stoppet',
    state_failed: 'Tilkobling mislyktes',
    state_simulator: 'Lokal simulator',
    error_conflict: 'Det finnes allerede en bot med denne applikasjons-ID-en.',
    error_configuration: 'Botinnstillingene er ufullstendige.',
    error_unavailable: 'Denne plattformen er ikke tilgjengelig.',
    error_live_disabled:
      'Aktive kanaler er av. Bare lokale simulatorer kjører.',
    error_uncertain:
      'Svaret ble kanskje ikke levert. Sjekk chatten før du sender på nytt.',
    error_permission: 'Sending er slått av for denne boten.',
    help_sessions:
      'Hver chat i hver bot har sin egen økt. Send /new i chatten for å starte på nytt.',
  },
  extInteractiveAnswers: {
    card_name: 'Interaktive svar',
    card_summary: 'Diagrammer og spørsmål med svaralternativer i agentsvar.',
    card_description:
      'Agenter svarer med et diagram eller et spørsmål med alternativer fra en kontrollert visning. Valget ditt sendes tilbake til agenten én gang. Hvert kort har en tekstversjon, også når denne utvidelsen er slått av.',
    help_text_version:
      'Åpne tekstversjonen under et kort for å lese det samme innholdet uten kortet.',
    tool_present_title: 'Vis et interaktivt svar',
    perm_sessions_read_reason: 'Les agentøkten som inneholder kortet.',
    perm_sessions_write_reason:
      'Send det valgte svaret ditt tilbake til agenten.',
    'setting_allow-charts_label': 'Tillat diagrammer',
    'setting_allow-charts_help':
      'Når dette er av, svarer agenter med tekst og tabeller i stedet for diagrammer.',
    'setting_allow-choices_label': 'Tillat spørsmål med alternativer',
    'setting_allow-choices_help':
      'Når dette er av, spør agenter i tekst og du svarer i meldingen din.',
    error_invalid_input:
      'Dette kortet ble avvist fordi innholdet ikke er gyldig.',
    error_policy_denied:
      'Denne korttypen er slått av i utvidelsesinnstillingene.',
    error_too_late: 'Agenten venter ikke lenger på dette svaret.',
    error_permission_revoked:
      'Svar kan ikke sendes fordi utvidelsen mistet tillatelsen til å skrive til økter.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'Finn Linear-saker etter nøkkel og åpne dem som kort.',
    card_description:
      'Bruker Linear-kontoen din gjennom Linears offisielle MCP-server. Be om en sak med nøkkelen og få et kort med tittel, status og ansvarlig. Skrivebeskyttet i denne versjonen.',
    help_overview:
      'Hvis du slår av utvidelsen, beholdes Linear-tilkoblingen din. Koble den fra i Innstillinger → Integrasjoner.',
    listing_first_run: 'Åpne en Linear-sak',
    tool_find_issue_title: 'Finn Linear-sak etter nøkkel',
    page_settings_title: 'Linear',
    action_open_issue: 'Åpne Linear-sak',
    action_open_in_linear: 'Åpne i Linear',
    perm_connections_use_reason:
      'Kall Linear gjennom den offisielle MCP-tilkoblingen du godkjente.',
    perm_sessions_read_reason:
      'Forkast hurtigbufret saksstatus når en økt lukkes eller oppdateres.',
    perm_network_connect_reason:
      'Koble til Linears vertsbaserte MCP-endepunkt på mcp.linear.app.',
    setting_issue_card_fields_label: 'Felter på sakskortet',
    setting_issue_card_fields_help:
      'Kommadelt liste over felter som skal vises: state, assignee, priority, labels.',
    field_state: 'Status',
    field_assignee: 'Ansvarlig',
    field_priority: 'Prioritet',
    status_connected: 'Tilkoblet',
    error_not_connected:
      'Linear er ikke tilkoblet. Koble til i Innstillinger → Integrasjoner.',
    error_consent_revoked:
      'Tilgangen til Linear ble tilbakekalt for denne utvidelsen.',
    error_issue_not_found:
      'Ingen sak med denne nøkkelen er synlig for kontoen din.',
    error_invalid_key: 'Skriv inn en nøkkel som ENG-123.',
    error_admin_approval_required:
      'Linear-arbeidsområdet ditt krever administratorgodkjenning for denne appen.',
    error_upstream_unavailable:
      'Linears MCP-server er utilgjengelig akkurat nå.',
  },
  extMachineFiles: {
    card_name: 'Maskinfiler',
    card_summary:
      'Bla gjennom, last opp og gi nytt navn til filer i en mappe du gir tilgang til på en maskin.',
    card_description:
      'Arbeid med filer på en Rox-datamaskin eller en paret maskin innenfor én mappe du gir tilgang til. Last opp filer i gjenopptakbare deler, gi dem nytt navn, åpne dem og send en fil til agenten i en økt.',
    help_grant:
      'Velg én mappe. Utvidelsen kan ikke lese eller endre noe utenfor den.',
    listing_first_run: 'Åpne Maskinfiler',
    panel_machine_files: 'Maskinfiler',
    panel_session_files: 'Øktfiler',
    panel_settings: 'Innstillinger for Maskinfiler',
    action_open: 'Åpne fil',
    action_rename: 'Gi nytt navn',
    action_send_to_agent: 'Send til agent',
    action_upload: 'Last opp',
    command_open: 'Åpne Maskinfiler',
    adapter_files: 'Utføreradapter for Maskinfiler',
    perm_sessions_read_reason:
      'Kontroller hvilken økt som mottar et filvedlegg.',
    perm_sessions_write_reason:
      'Legg ved en fil du velger i en ledetekst i en økt du kan redigere.',
    perm_files_read_reason:
      'Vis innholdet i den godkjente mappen og åpne filene du velger.',
    perm_files_write_reason:
      'Last opp filer, gi oppføringer nytt navn og opprett mapper i den godkjente mappen.',
    'setting_show-hidden_label': 'Vis skjulte filer',
    'setting_chunk-size-bytes_label': 'Delstørrelse ved opplasting',
    'setting_start-in-session-workspace_label':
      'Åpne øktfanen i øktens arbeidsområde',
    state_empty_directory: 'Denne mappen er tom.',
    toast_renamed: 'Filen fikk nytt navn.',
    toast_attached_to_agent: 'Filen ble lagt ved agentøkten.',
    error_path_escape: 'Denne stien ligger utenfor den godkjente mappen.',
    error_grant_revoked: 'Tilgangen til denne mappen ble tilbakekalt.',
    error_name_exists: 'Det finnes allerede en oppføring med dette navnet.',
    error_invalid_name: 'Dette navnet er ikke tillatt.',
    error_machine_offline: 'Maskinen er frakoblet.',
    error_permission_denied: 'Tillatelse kreves for å utføre denne handlingen.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Legg ved Notion-sider og les blokkene deres i chatten.',
    card_description:
      'Bruker Notion-kontoen din gjennom Notions offisielle MCP-server. Legg ved en side og spør om blokkene i den. Rox leser bare sider du har lagt ved og lagrer ikke sideinnhold.',
    help_overview:
      'For å kopiere Notion-sider til Rox-dokumenter, bruk Import i Innstillinger → Integrasjoner.',
    listing_first_run: 'Legg ved en Notion-side',
    action_attach_page: 'Legg ved Notion-side',
    action_open_in_notion: 'Åpne i Notion',
    action_remove: 'Fjern',
    tool_read_block_title: 'Les Notion-blokk',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Vedlagte sider',
    ui_no_attached_pages: 'Ingen Notion-sider lagt ved ennå.',
    perm_connections_use_reason:
      'Kall Notion gjennom den offisielle MCP-tilkoblingen du godkjente.',
    perm_sessions_read_reason:
      'Forkast hurtigbufrede øktreferanser når en økt lukkes.',
    perm_network_connect_reason:
      'Koble til Notions vertsbaserte MCP-endepunkt på mcp.notion.com.',
    setting_max_block_bytes_label: 'Maksimal blokkstørrelse (byte)',
    setting_max_block_bytes_help:
      'Øvre grense for tekst som returneres ved lesing av én blokk (1 024 til 65 536).',
    error_not_connected:
      'Notion er ikke tilkoblet. Koble til i Innstillinger → Integrasjoner.',
    error_consent_revoked:
      'Tilgangen til Notion ble tilbakekalt for denne utvidelsen.',
    error_page_not_found:
      'Denne siden ble ikke funnet eller er ikke delt med tilkoblingen din.',
    error_page_not_attached: 'Legg ved siden før du leser den.',
    error_block_too_large: 'Denne blokken er større enn grensen.',
    error_upstream_unavailable:
      'Notions MCP-server er utilgjengelig akkurat nå.',
  },
  extOfficeReadonly: {
    card_name: 'Office-dokumenter (skrivebeskyttet)',
    card_summary:
      'Forhåndsvis DOCX-, XLSX- og PPTX-filer uten å endre kildefilen.',
    card_description:
      'Legger til en skrivebeskyttet visning for Word- (DOCX), Excel- (XLSX) og PowerPoint-dokumenter (PPTX) uten redigering eller synkroniseringsøkt. Kildefilene forblir helt uendret. På plattformer uten støtte åpnes PDF- eller nedlastingsreserve.',
    help_overview:
      'Skrivebeskyttet modus skriver aldri tilbake til kildefilen og starter ingen samarbeidsøkt for redigering.',
    listing_first_run: 'Forhåndsvis en lokal Office-fil skrivebeskyttet',
    action_open: 'Åpne skrivebeskyttet',
    panel_viewer: 'Skrivebeskyttet Office-visning',
    command_open_file: 'Vis en Office-fil fra denne datamaskinen',
    panel_settings: 'Office-dokumenter',
    tool_inspect_title: 'Inspiser Office-fil skrivebeskyttet',
    perm_documents_read_reason:
      'Les bytene i Office-dokumentet du åpner for forhåndsvisning.',
    perm_files_read_reason:
      'Les en lokalt valgt Office-fil uten å importere eller endre den.',
    setting_default_open_label: 'Standard åpningsmodus for Office-filer',
    setting_fallback_label: 'Reservemodus på plattformer uten støtte',
    open_ask: 'Spør hver gang',
    open_readonly: 'Skrivebeskyttet forhåndsvisning',
    open_editor: 'Full Rox-redigering',
    fallback_pdf: 'Vis PDF-reserve',
    fallback_download: 'Tilby filnedlasting',
    badge_readonly: 'Skrivebeskyttet',
    ui_fallback_banner: 'Viser reservemodus ({{mode}}): {{reason}}',
    ui_source_hash: 'Kilde SHA-256: {{hash}}',
    ui_no_document:
      'Velg en DOCX-, XLSX- eller PPTX-fil for skrivebeskyttet forhåndsvisning.',
    error_unsupported_platform:
      'Denne plattformen kan ikke kjøre den innebygde Office-visningen. Reservemodus er aktiv.',
    error_unsupported_format: 'Bare DOCX-, XLSX- og PPTX-filer støttes.',
    error_render_failed:
      'Visningen kunne ikke gjengi dette dokumentet. Reservemodus er aktiv.',
    error_permission: 'Lesetilgang til denne filen er ikke gitt.',
    diag_no_read_permission: 'Verken documents.read eller files.read er gitt.',
  },
  extProjectMemory: {
    card_name: 'Prosjektminne',
    card_summary:
      'Ta vare på langsiktig prosjektkunnskap med kilde, delt mellom alle agenter i prosjektet.',
    card_description:
      'Agenter lagrer fakta, beslutninger og prosedyrer i minnet til gjeldende prosjekt. Hver oppføring beholder kilden og forfatteren. Alle agenter i samme prosjekt kan hente den, mens naboprosjekter aldri ser den. Slettede oppføringer ekskluderes fra all fremtidig henting.',
    help_overview:
      'Be en agent om å huske et faktum eller bruk Husk i prosjektet på en melding. Minnet er strengt isolert per prosjekt.',
    listing_first_run: 'Åpne prosjektminne',
    panel_memory: 'Prosjektminne',
    panel_settings: 'Prosjektminne',
    action_remember: 'Husk i prosjektet',
    tool_search_title: 'Søk i prosjektminne',
    tool_add_title: 'Lagre i prosjektminne',
    tool_get_title: 'Les oppføring i prosjektminne',
    tool_forget_title: 'Slett oppføring i prosjektminne',
    perm_sessions_read_reason:
      'Finn prosjektet for gjeldende økt og legg ved katalogen for prosjektminne.',
    perm_documents_read_reason:
      'Les prosjektmetadata for å vise minne i et prosjekt.',
    perm_messages_read_reason:
      'Lagre referansen til den valgte meldingen som kilde for oppføringen.',
    'setting_inject-catalog_label':
      'Legg til en minneoversikt i agentinstruksjonene',
    'setting_catalog-max-chars_label':
      'Størrelsesgrense for katalogoversikt (tegn)',
    'setting_catalog-max-chars_help':
      'Maksimalt antall tegn som legges inn i agentinstruksjonene (500 til 3 900).',
    'setting_agents-may-write_label': 'Agenter kan lagre oppføringer',
    'setting_max-results_label': 'Standardgrense for søkeresultater',
    'setting_max-results_help':
      'Maksimalt antall oppføringer som returneres per søkekall som standard (5 til 100).',
    kind_fact: 'Faktum',
    kind_preference: 'Preferanse',
    kind_decision: 'Beslutning',
    kind_procedure: 'Prosedyre',
    kind_episode: 'Hendelse',
    kind_reference: 'Referanse',
    ui_empty: 'Ingen oppføringer i prosjektminnet ennå.',
    ui_open_project_first: 'Åpne et prosjekt for å se minnet.',
    ui_delete_record: 'Slett oppføring',
    ui_source_label: 'Kilde: {{source}}',
    error_project_context_required:
      'Åpne et prosjekt for å bruke prosjektminne.',
    error_name_exists:
      'Det finnes allerede en oppføring med dette navnet i prosjektet.',
    error_not_found_in_scope:
      'Minneoppføringen ble ikke funnet i dette prosjektet.',
    error_secret_detected:
      'Teksten ligner en hemmelighet. Ingenting ble lagret.',
    error_unsafe_content:
      'Teksten ligner en ledetekstinjeksjon. Ingenting ble lagret.',
    error_version_conflict:
      'Oppføringen ble endret samtidig. Les den på nytt og prøv igjen.',
    error_permission_denied:
      'Utvidelsen har ikke tillatelse til denne handlingen.',
  },
  extProviderLimits: {
    card_name: 'Leverandørgrenser',
    card_summary:
      'Gjenværende kvote, kilde og tilbakestillingstid per leverandør.',
    card_description:
      'Viser kvoten for hver tilkoblede leverandør side om side i en kompakt linje med gjenværende prosent, målekilde og tilbakestillingstid. Når en leverandør ikke har noen måling, vises ukjent verdi og siste oppdateringstid i stedet for å finne opp null.',
    help_overview:
      'En leverandør viser Ukjent frem til en måling mottas. API-legitimasjon refereres bare via en skjult hemmelighetsreferanse hos verten.',
    listing_first_run: 'Åpne oversikt over leverandørgrenser',
    panel_limits: 'Leverandørgrenser',
    panel_settings: 'Leverandørgrenser',
    command_refresh: 'Oppdater leverandørgrenser',
    perm_connections_use_reason:
      'Vis tilkoblede leverandører og les kvotestatusen deres.',
    perm_network_connect_reason:
      'Les DeepSeek-kontosaldo fra api.deepseek.com.',
    perm_secrets_use_reason:
      'Autoriser saldoforespørselen med en skjult hemmelighetsreferanse fra verten. Utvidelsen ser aldri hemmeligheten.',
    setting_compact_window_label: 'Tidsvindu i kompakt visning',
    setting_warn_at_label: 'Advarselsgrense (%)',
    setting_deepseek_ref_label: 'DeepSeek-hemmelighetsreferanse',
    setting_deepseek_ref_help:
      'Skjult hemmelighetsreferanse-ID administrert av Rox; rå nøkler avvises.',
    setting_deepseek_budget_label: 'DeepSeek-påfyllingsbudsjett (USD)',
    window_weekly: 'Ukentlig',
    window_five_hour: 'Fem timer',
    value_unknown: 'Ukjent',
    value_left: '{{percent}} % igjen',
    value_resets: 'Tilbakestilles {{time}}',
    value_last_update: 'Sist oppdatert: {{time}}',
    value_never: 'aldri',
    value_source: 'Kilde: {{source}}',
    level_normal: 'Normal',
    level_warn: 'Advarsel',
    level_critical: 'Kritisk',
    level_unknown: 'Ukjent',
    error_key_rejected: 'Leverandøren avviste legitimasjonen.',
    error_no_permission:
      'Nettverks- eller hemmelighetstilgang for denne leverandøren er ikke gitt.',
    error_unreachable: 'Leverandøren svarte ikke. Viser siste kjente måling.',
    diag_no_permissions: 'Ingen lesetillatelser for leverandører er gitt.',
    diag_raw_secret_rejected:
      'Den konfigurerte referansen ser ut som en rå API-nøkkel i stedet for en skjult hemmelighetsreferanse.',
    ui_refresh_done: 'Leverandørgrenser oppdatert',
    ui_no_providers: 'Ingen tilkoblede leverandører konfigurert',
  },
  extRalphLoops: {
    card_name: 'Ralph-løkker',
    card_summary: 'En ny underagent for hver iterasjon.',
    card_description:
      'Be om en Ralph-løkke med et mål. Rox starter en ny agent for hver runde med bare målet og den forrige avgrensede rapporten. Løkken avsluttes ved fullføring, blokkering, rundegrense eller tidlig stopp.',
    help_overview:
      'Fullføring baseres på arbeidsrapporten. Hver runde starter en isolert agentøkt og teller mot det globale rundebudsjettet.',
    listing_task: 'Kjør Ralph-iterasjoner med ny agent for hver runde',
    listing_example:
      'Kjør to eksplisitte runder med egne underagentøkter, globalt budsjett og tidlig stopp.',
    listing_cap_fresh_agent: 'Ny isolert underagentøkt i hver runde',
    listing_cap_budget: 'Globalt rundetak og avgrensede overleveringsrapporter',
    listing_cap_stop:
      'Tidlig stopp stanser aktiv runde og hindrer flere runder',
    listing_first_run: 'Stopp aktiv Ralph-løkke',
    kw_ralph: 'ralph',
    kw_loop: 'løkke',
    kw_iteration: 'iterasjon',
    kw_stop: 'stopp',
    tool_ralph_title: 'Kjør Ralph-løkke',
    tool_ralph_report_title: 'Send Ralph-runderapport',
    command_stop_ralph: 'Stopp Ralph-løkke',
    panel_settings: 'Ralph-løkker',
    perm_sessions_read_reason:
      'Les informasjon om kallende økt og runderapporter.',
    perm_sessions_start_reason:
      'Start én ny agentøkt per runde opp til den konfigurerte grensen.',
    perm_sessions_write_reason:
      'Stopp aktive rundeøkter startet av denne løkken.',
    perm_agents_delegate_reason:
      'Deleger isolerte iterasjonsrunder fra gjeldende økt.',
    'setting_max-rounds_label': 'Rundegrense',
    'setting_max-rounds_help':
      'Standard antall runder og øvre grense én enkelt forespørsel kan be om (1–256).',
    'setting_max-handoff-chars_label':
      'Maksimal lengde på overleveringsrapport (tegn)',
    'setting_max-handoff-chars_help':
      'Største strukturerte rapport som sendes mellom påfølgende runder.',
    'setting_max-result-chars_label': 'Maksimal lengde på sluttresultat (tegn)',
    'setting_max-result-chars_help':
      'Øvre grense for det endelige serialiserte Ralph-resultatet.',
    'setting_agent-id_label': 'Rundeagent',
    'setting_agent-id_help':
      'La stå tomt for å bruke agenten fra kallende økt.',
    ui_status_running: 'Kjører (runde {{rounds}})',
    ui_status_complete: 'Fullført (runder: {{rounds}})',
    ui_status_blocked: 'Blokkert (runder: {{rounds}})',
    'ui_status_budget-limited': 'Rundegrense nådd: {{rounds}}',
    ui_status_aborted: 'Stoppet på runde {{rounds}}',
    'ui_status_round-failed': 'Runde {{rounds}} feilet uten rapport',
    ui_agents_started: 'Nye økter startet: {{count}}',
    ui_stop: 'Stopp',
    ui_stop_requested: 'Stopp forespurt for den aktive Ralph-løkken.',
    ui_no_active_run: 'Ingen aktiv Ralph-løkke å stoppe.',
    aria_ralph_card: 'Kjøringsstatus for Ralph-løkke',
    aria_stop_ralph: 'Stopp denne Ralph-løkken',
    aria_settings_page: 'Innstillinger for Ralph-løkker',
    diag_sessions_read_missing: 'Tillatelsen sessions.read er tilbakekalt.',
    diag_sessions_start_missing: 'Tillatelsen sessions.start er tilbakekalt.',
    diag_sessions_write_missing: 'Tillatelsen sessions.write er tilbakekalt.',
    diag_max_rounds_invalid: 'Rundegrensen må være et heltall mellom 1 og 256.',
    error_round_failed: 'Runde {{round}} avsluttet uten rapport.',
    error_invalid_result:
      'En runde returnerte en rapport som ikke samsvarer med skjemaet.',
    error_args_invalid:
      'Målet er tomt eller rundegrensen er utenfor 1..{{max}}.',
    error_aborted: 'Ralph-løkken ble stoppet.',
  },
  extReadAloud: {
    card_name: 'Les opp',
    card_summary:
      'Lytt til ett enkelt assistentsvar og stopp avspillingen når som helst.',
    card_description:
      'Legger til kontrollene Les opp og Stopp opplesing for ferdige assistentsvar. Bare synlig tekst fra det ene valgte svaret sendes til talesyntesen – nabomeldinger, kodeblokker, tabeller, verktøykall, resonnement og skjulte felter sendes aldri.',
    help_overview:
      'Enhetsstemmer holder talesyntesen lokalt på maskinen din. Stemmer fra Rox-skyen krever eksplisitt tillatelse.',
    listing_first_run: 'Stopp pågående opplesing',
    action_read: 'Les opp',
    action_stop: 'Stopp opplesing',
    panel_settings: 'Les opp',
    tool_plan_title: 'Planlegg talesegmenter for én melding',
    perm_messages_read_reason:
      'Les synlig tekst i det ene assistentsvaret du valgte.',
    perm_connections_use_reason:
      'Generer tale med stemmer fra Rox-skyen når dette er slått på.',
    setting_synthesizer_label: 'Stemmekilde',
    setting_voice_label: 'Stemme',
    setting_segment_seconds_label: 'Ønsket segmentlengde (sekunder)',
    synth_device: 'Denne enheten',
    synth_cloud: 'Rox-skyen',
    error_permission: 'Opplesing er av. Tillat tilgang til det valgte svaret.',
    error_unavailable: 'Ingen talestemme er tilgjengelig på denne enheten.',
    error_synthesis: 'Talesyntesen mislyktes. Klikk igjen for å prøve på nytt.',
    diag_missing_message_read:
      'Tillatelsen messages.read er ikke gitt; Les opp kan ikke lese svar.',
    ui_stopped: 'Opplesing stoppet',
    ui_started: 'Leser opp svaret',
  },
  extRussianGlossary: {
    card_name: 'Russiske forklaringer',
    card_summary:
      'Lokal russisk ordliste for kommandoer og tips i tredjepartsutvidelser med sammenligning av original og russisk.',
    card_description:
      'Viser en lokal russisk forklaring ved siden av den opprinnelige engelske formuleringen for beskrivelser, kommandoer og tips i tredjepartsutvidelser. Kommandoer, flagg, stier og produktnavn forblir uendret. Innebygd russisk i Rox er ikke avhengig av denne utvidelsen, og ingen logger, felter, meldinger eller kode sendes noen gang til noen oversetter.',
    help_overview:
      'Denne utvidelsen ber om null nettverkstillatelser. Alle oppslag i ordlisten skjer lokalt i profilen din.',
    listing_first_run: 'Åpne Russisk ordliste',
    panel_glossary: 'Russiske forklaringer',
    panel_settings: 'Russiske forklaringer',
    command_lookup: 'Slå opp russisk forklaring',
    tool_glossary_lookup_title: 'Slå opp i russisk ordliste',
    setting_enabled_label: 'Vis russiske forklaringer på tredjepartskort',
    'setting_show-original-first_label':
      'Vis originaltekst før russisk formulering',
    setting_preserve_label: 'Ekstra navn som skal beholdes uendret',
    setting_preserve_help:
      'Én identifikator eller ett merkenavn per linje (maks 2 000 tegn).',
    ui_original_label: 'Original',
    ui_russian_label: 'Russisk forklaring',
    ui_no_translation: 'Ingen lokal russisk forklaring ennå',
    ui_privacy_note:
      'Kun lokal ordliste: ingen nettverkstilgang; logger, skjemafelter, meldinger og kode er ekskludert.',
    error_not_eligible:
      'Ekskludert kilde: logger, skjemafelter, chatmeldinger og kode oversettes aldri.',
    error_fragment_lost:
      'Den russiske formuleringen utelot en beskyttet kommando eller et navn og ble avvist.',
    error_entry_too_long: 'Ordlisteteksten er begrenset til 2 400 tegn.',
    diag_disabled_by_setting:
      'Russiske forklaringer er satt på pause i utvidelsesinnstillingene.',
  },
  extSessionCollab: {
    card_name: 'Delte økter',
    card_summary:
      'Deling av agentøkter med kun visning, begrenset skrivetilgang og forgrening.',
    card_description:
      'Del en agentøkt med en kollega med kun visning eller begrenset skrivetilgang, og styr separat om de kan opprette sin egen kopi. Når du tilbakekaller tilgangen, lukkes strømmen deres og ny tilkobling blokkeres umiddelbart.',
    help_overview:
      'Åpne «Samarbeid» i en økt du eier for å styre tilgangsnivåer, kopitillatelse og revisjonslogg. Slår du av utvidelsen, fjernes samarbeidskontrollene, mens vanlig deling og eksisterende kopier beholdes.',
    listing_first_run: 'Opprett min kopi av en delt økt',
    action_collaborate: 'Samarbeid',
    panel_collab: 'Øktsamarbeid',
    panel_settings: 'Delte økter',
    command_fork_session: 'Opprett min kopi (forgren økt)',
    keyword_fork: 'forgren',
    keyword_share: 'del',
    tool_collab_status_title: 'Kontroller samarbeidsstatus',
    perm_sessions_read_reason: 'Les økten og vis hvem som har tilgang til den.',
    perm_sessions_write_reason:
      'Oppdater delingsnivåer, tilbakekall tilgang eller send meldinger med begrenset skrivetilgang.',
    perm_sessions_start_reason:
      'Opprett din egen kopi av en delt økt når forgrening er tillatt.',
    'setting_default-tier_label': 'Standard tilgangsnivå',
    'setting_default-tier_help': 'Første tilgangsnivå når en økt deles.',
    'setting_allow-fork-by-default_label':
      'Tillat oppretting av kopi som standard',
    'setting_allow-fork-by-default_help':
      'Om nye delinger lar kolleger forgrene fullført historikk.',
    'setting_share-ttl-hours_label': 'Standard utløpstid for deling (timer)',
    'setting_share-ttl-hours_help':
      'Timer til en deling utløper automatisk (0 betyr ingen utløpstid, maks 720).',
    'setting_max-active-shares_label': 'Maks antall aktive delinger per økt',
    'setting_max-active-shares_help':
      'Øvre grense for aktive samarbeidspartnere per økt, fra 1 til 100.',
    tier_view: 'Kun visning',
    tier_write: 'Begrenset skrivetilgang',
    switch_fork: 'Tillat oppretting av kopi',
    action_grant: 'Del tilgang',
    action_fork: 'Opprett min kopi',
    action_revoke: 'Tilbakekall tilgang',
    ui_user_placeholder: 'Bruker-ID for samarbeidspartner…',
    ui_user_aria: 'Bruker-ID for samarbeidspartner',
    ui_shares_heading: 'Aktive samarbeidspartnere',
    ui_no_shares: 'Ingen aktive delinger for denne økten.',
    ui_audit_heading: 'Revisjonslogg for tilgang',
    ui_no_audit: 'Ingen revisjonshendelser registrert ennå.',
    ui_open_session_first: 'Åpne en agentøkt for å administrere samarbeid.',
    ui_fork_allowed_badge: 'Forgrening tillatt',
    ui_fork_blocked_badge: 'Forgrening av',
    ui_diag_ok: 'Delte økter fungerer som normalt.',
    error_write_refused: 'Denne delingen har bare visningstilgang.',
    error_fork_refused: 'Eieren tillot ikke kopier.',
    error_revoked: 'Tilgangen til denne økten ble tilbakekalt.',
    error_expired: 'Denne delingen har utløpt.',
    error_permission_denied: 'Nødvendige økttillatelser mangler for samarbeid.',
    error_invalid_settings:
      'Samarbeidsinnstillingene er utenfor tillatte grenser.',
  },
  extSessionEnvironment: {
    card_name: 'Øktmiljø',
    card_summary:
      'Kjør en økts verktøykall på en godkjent SSH-vert i en valgt mappe.',
    card_description:
      'Legger til velger for SSH-vert og arbeidsmappe i agentøkter. Vertsaliaser må stå eksplisitt på tillatelseslisten og ha festede SSH-nøkler. Ved brudd feiler verktøykall rent, og ingenting faller noen gang tilbake til lokal kjøring.',
    help_overview:
      'Legg til SSH-vertsaliaser og SHA256-fingeravtrykk i Innstillinger. Hvis SSH-forbindelsen brytes, forblir økten låst til den verten og nekter kjøring til den er koblet til igjen eller fjernet av deg.',
    listing_first_run: 'Inspiser panelet for øktmiljø',
    adapter_ssh_env: 'SSH-utfører for øktmiljø',
    action_choose_env: 'Velg SSH-miljø',
    panel_environment: 'Øktmiljø',
    panel_settings: 'SSH-verter',
    perm_sessions_read_reason: 'Les aktiv agentøkt og tilhørende miljøvalg.',
    perm_sessions_write_reason: 'Lagre valgt SSH-vert og mappe på økten.',
    perm_process_launch_reason:
      'Start den lokale OpenSSH-klienten på den parede skrivebordsmaskinen.',
    perm_network_connect_reason:
      'Åpne en SSH-tilkobling bare til verter på tillatelseslisten.',
    perm_files_read_reason:
      'Les vertsaliaser fra SSH-konfigurasjonen din på forespørsel.',
    setting_hosts_label: 'Tillatte SSH-vertsaliaser',
    setting_hosts_help:
      'Kommadelte SSH-aliaser som kan velges. Tomt felt betyr ingen.',
    setting_host_keys_label: 'Festede SSH-vertsnøkler',
    setting_host_keys_help:
      'Semikolonskilte oppføringer på formen host=SHA256:...',
    setting_connect_timeout_label: 'Tidsavbrudd for tilkobling (ms)',
    label_local_machine: 'Lokal maskin',
    ui_host: 'Vert: {{host}}',
    ui_cwd: 'Mappe: {{cwd}}',
    ui_status_connected: 'Tilkoblet',
    ui_status_disconnected: 'Frakoblet (ingen lokal reservekjøring)',
    ui_status_revoked: 'Tilgang tilbakekalt',
    error_unreachable: 'Kan ikke nå {{host}}. Ingenting ble kjørt lokalt.',
    error_host_key:
      'SSH-nøkkelen til {{host}} er ukjent eller endret. Bekreft fingeravtrykket først.',
    error_not_directory: '{{host}} har ingen slik mappe.',
    error_unknown_host: 'Verten {{host}} står ikke på tillatelseslisten.',
    diag_no_hosts: 'Ingen SSH-verter er lagt på tillatelseslisten ennå.',
    diag_missing_ssh_perms:
      'SSH-kjøringstillatelser (process.launch / network.connect) er ikke gitt.',
    ui_selected_toast: 'Øktmiljø oppdatert',
  },
  extSessionHandoff: {
    card_name: 'Øktoverlevering',
    card_summary:
      'Overfør en valgt del av en økt til en annen agent eller maskin, med lenke til originalen.',
    card_description:
      'Fortsett arbeidet i en ny økt hos en annen leverandør eller på en annen maskin. Velg turområdet, gå gjennom hva som inkluderes og ekskluderes, og bekreft. Gjentar du overleveringen, opprettes ingen duplikater, og legitimasjon eller filer uten tilgang ekskluderes alltid.',
    help_overview:
      'Forhåndsvisningen viser all ekskludert legitimasjon og utilgjengelige vedlegg før du bekrefter overføringen.',
    listing_first_run: 'Start øktoverlevering',
    panel_handoff: 'Overlever',
    panel_settings: 'Øktoverlevering',
    action_handoff_up_to_here: 'Overlever frem til hit',
    command_start_handoff: 'Overlever øktutvalg',
    keyword_handoff: 'overlevering',
    keyword_transfer: 'overføring',
    tool_preview_title: 'Forhåndsvis øktoverlevering',
    tool_start_title: 'Start bekreftet øktoverlevering',
    perm_sessions_read_reason:
      'Les det valgte turområdet i kildeøkten for å lage overleveringsdokumentet.',
    perm_sessions_start_reason:
      'Åpne mottakerøkten på den valgte agenten eller maskinen.',
    perm_files_read_reason:
      'Legg ved filer fra det valgte området som du har tilgang til å åpne.',
    'setting_default-target-agent_label': 'Standard målagent',
    'setting_include-tool-output_label':
      'Ta med verktøyutdata i overleveringsdokumentet',
    'setting_max-document-chars_label':
      'Maksimal størrelse på overleveringsdokument (tegn)',
    'setting_require-explicit-confirmation_label':
      'Krev eksplisitt bekreftelse før måløkten opprettes',
    preview_title: 'Gjennomgå overleveringen',
    preview_excluded: 'Ekskludert',
    preview_confirm: 'Bekreft overlevering',
    status_created: 'Overlevert',
    status_picked_up: 'Plukket opp',
    status_failed: 'Ikke plukket opp',
    card_from: 'Videreført fra {{session}}',
    card_to: 'Videreført i {{session}}',
    excluded_credential: 'Ligner legitimasjon',
    excluded_no_access: 'Ingen tilgang til denne filen',
    excluded_too_large: 'Avkortet for å passe dokumentets størrelsesgrense',
    error_confirmation_required:
      'Eksplisitt brukerbekreftelse kreves før overlevering.',
    error_permission_denied:
      'Utvidelsen har ikke tillatelse til denne overleveringen.',
  },
  extSessionResume: {
    card_name: 'Øktgjenopptakelse',
    card_summary: 'Fortsetter en tur som ble avbrutt av en omstart.',
    card_description:
      'Når en omstart avbryter en agent midt i en tur, fortsetter Rox den turen én gang automatisk. Hvis den samme turen feiler en gang til, ber Rox om eksplisitt manuell bekreftelse slik at en uendelig løkke ikke kan oppstå.',
    help_overview:
      'Automatisk gjenopptakelse kjører høyst én gang per avbruddskjede. Etter en ny feil velger du hvilke økter som skal fortsettes eller avvises.',
    listing_task: 'Gjenopprett avbrutte turer etter omstart',
    listing_example:
      'Gjenoppta en avbrutt tur automatisk én gang og be om bekreftelse etter en ny feil.',
    listing_cap_auto_once:
      'Automatisk idempotent gjenoppretting én gang etter en omstart',
    listing_cap_no_loop:
      'Andre feil krever eksplisitt manuell bekreftelse (ingen uendelig løkke)',
    listing_cap_recovery_card:
      'Gjenopprettingskort for å fortsette eller avvise valgte økter',
    listing_first_run: 'Fortsett avbrutte økter',
    kw_resume: 'gjenoppta',
    kw_recovery: 'gjenoppretting',
    kw_restart: 'omstart',
    tool_resume_status_title: 'Status for øktgjenopptakelse',
    panel_recovery: 'Avbrutte økter',
    panel_settings: 'Øktgjenopptakelse',
    command_continue_interrupted: 'Fortsett avbrutte økter',
    perm_sessions_read_reason:
      'Finn økter der siste tur ble avbrutt av en omstart.',
    perm_sessions_write_reason:
      'Send én fortsettelsesmelding for å gjenoppta en avbrutt økt.',
    setting_policy_label: 'Etter en omstart',
    setting_policy_help:
      'Hva som skal gjøres når en økttur avbrytes for første gang.',
    setting_policy_resume: 'Fortsett automatisk én gang',
    setting_policy_ask: 'Spør meg før fortsettelse',
    setting_policy_off: 'Gjør ingenting',
    'setting_repeat-policy_label': 'Etter en ny feil',
    'setting_repeat-policy_help':
      'Hva som skal gjøres hvis en gjenopptatt tur avbrytes igjen.',
    'setting_repeat-policy_ask': 'Krev eksplisitt bekreftelse',
    'setting_repeat-policy_off': 'Stopp og fjern markør',
    setting_concurrency_label: 'Samtidige gjenopprettinger',
    setting_concurrency_help:
      'Maksimalt antall avbrutte økter som gjenopptas samtidig (1–4).',
    'setting_selection-limit_label': 'Grense for enkeltvalg',
    'setting_selection-limit_help':
      'Maksimalt antall økter som vises enkeltvis i gjenopprettingskortet (1–50).',
    ui_card_title: 'Fortsette avbrutte økter?',
    ui_card_continue: 'Fortsett valgte',
    ui_card_dismiss: 'Ikke fortsett',
    ui_no_interrupted: 'Ingen avbrutte økter venter på gjenoppretting.',
    ui_resume_confirmed: 'Valgte økter lagt i kø for fortsettelse.',
    ui_resume_dismissed: 'Avbrutte økter avvist.',
    'ui_status_awaiting-decision': 'Venter på bekreftelse',
    ui_status_queued: 'I kø',
    ui_status_resuming: 'Fortsetter',
    ui_status_resumed: 'Fortsatt',
    ui_status_failed: 'Kunne ikke fortsette',
    aria_recovery_card: 'Beslutningskort for øktgjenoppretting',
    aria_recovery_panel: 'Sidepanel for avbrutte økter',
    aria_settings_page: 'Innstillinger for øktgjenopptakelse',
    aria_select_session: 'Velg økten {{title}} for å fortsette',
    aria_continue_selected: 'Fortsett valgte avbrutte økter',
    aria_dismiss_all: 'Ikke fortsett avbrutte økter',
    diag_sessions_read_missing: 'Tillatelsen sessions.read er tilbakekalt.',
    diag_sessions_write_missing:
      'Tillatelsen sessions.write er tilbakekalt; økter kan ikke gjenopptas.',
    diag_concurrency_invalid:
      'Samtidige gjenopprettinger må være et heltall mellom 1 og 4.',
    error_busy: 'Økten kjører allerede.',
    error_failed: 'Kunne ikke fortsette: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Øktsøk',
    card_summary:
      'Finn tidligere agentøkter etter frase, innenfor din tilgang.',
    card_description:
      'Lar deg og agenten søke i tidligere økter etter frase og hoppe rett til meldingen med treff. Resultater og autofullføringsforslag kommer bare fra økter du allerede kan åpne.',
    help_overview:
      'Bruk søkekommandoen eller la agenten kalle verktøy for øktsøk. Fremmede økter vises aldri i resultater eller forslag, og det innebygde Rox-søket fungerer fortsatt om utvidelsen slås av.',
    listing_first_run: 'Åpne øktsøk',
    panel_results: 'Øktsøk',
    panel_settings: 'Øktsøk',
    command_open_search: 'Søk i tidligere økter',
    keyword_search: 'søk',
    keyword_history: 'historikk',
    tool_session_search_title: 'Søk i tidligere økter',
    tool_session_event_search_title: 'Søk i øktmeldinger',
    tool_session_event_read_title: 'Les melding med treff',
    perm_sessions_read_reason:
      'Finn tidligere meldinger etter frase i økter du allerede kan åpne.',
    'setting_max-search-results_label': 'Maks antall resultater',
    'setting_max-search-results_help':
      'Øvre grense for returnerte treff per søk, fra 1 til 100.',
    'setting_search-timeout-ms_label': 'Tidsavbrudd for søk (ms)',
    'setting_search-timeout-ms_help':
      'Maksimal ventetid på søkeresultater, fra 1 000 til 30 000 ms.',
    setting_scope_label: 'Søkeområde',
    setting_scope_help:
      'Begrens treff til gjeldende prosjekt eller søk i alle økter du kan åpne.',
    setting_scope_same_project: 'Bare samme prosjekt',
    setting_scope_all_accessible: 'Alle tilgjengelige økter',
    'setting_highlight-context-lines_label': 'Kontekstlinjer rundt treff',
    'setting_highlight-context-lines_help':
      'Antall omkringliggende linjer som vises i forhåndsvisninger, fra 1 til 10.',
    ui_query_placeholder: 'Søk i meldinger i tidligere økter…',
    ui_query_aria: 'Søk i tidligere økter etter frase',
    ui_search_button: 'Søk',
    ui_suggestions_label: 'Forslag',
    ui_results_count: '{{count}} treff',
    ui_jump_to_message: 'Hopp til melding',
    ui_selected_message: 'Valgte meldingen {{messageId}} i {{sessionId}}',
    ui_empty_results:
      'Ingenting funnet. Presiser frasen eller utvid søkeområdet.',
    ui_capped_results: 'For mange resultater. Presiser frasen.',
    ui_recent_queries: 'Nylige søk',
    ui_clear_recent: 'Tøm nylige søk',
    ui_scope_badge: 'Område: {{scope}}',
    ui_diag_ok: 'Øktsøk fungerer som normalt.',
    error_not_found: 'Ingenting funnet eller økten er utilgjengelig.',
    error_permission_denied:
      'Lesetillatelse for økter kreves for å søke i tidligere økter.',
    error_invalid_settings: 'Søkeinnstillingene er utenfor tillatte grenser.',
  },
  extSharedNotes: {
    card_name: 'Delte notater',
    card_summary:
      'Rediger Markdown-notater i samtaler og gjennomgå agentens forslag før de brukes.',
    card_description:
      'Legger til et redigerbart Markdown-notatkort i samtaler og et sidepanel for endringsforslag. Agenter foreslår blokkbaserte endringer i stedet for å overskrive direkte. Flere deltakere kan godta uavhengige forslag og angre siste endring uten å miste andre.',
    help_overview:
      'Åpne et notat eller be en agent om å foreslå endringer. Godta, avvis, angre eller gjør om hver blokkendring uavhengig.',
    listing_first_run: 'Åpne delte notater',
    panel_proposals: 'Endringsforslag',
    panel_settings: 'Delte notater',
    action_review_proposals: 'Gjennomgå endringsforslag',
    command_open_notes: 'Åpne delte notater',
    tool_notes_read_title: 'Les delt notat',
    tool_notes_propose_title: 'Foreslå notatendring',
    tool_notes_resolve_title: 'Avgjør notatforslag',
    perm_sessions_read_reason:
      'Les aktiv øktkontekst for å knytte notatkort og kontrollere tilgang.',
    perm_messages_write_reason:
      'Sett inn eller oppdater det delte notatkortet i samtalen.',
    perm_documents_read_reason:
      'Les Markdown-dokumenter for å beregne blokkforskjeller for forslag.',
    perm_documents_write_reason:
      'Bruk en foreslått endring i et dokument først etter at du har godtatt den.',
    'setting_agent-edits-require-review_label':
      'Agentendringer krever gjennomgang',
    'setting_agent-edits-require-review_help':
      'Behold agentendringer som forslag til en deltaker godtar dem.',
    'setting_autosave-delay-ms_label': 'Forsinkelse for autolagring (ms)',
    'setting_max-proposal-bytes_label': 'Maksimal forslagsstørrelse (byte)',
    ui_accept: 'Godta',
    ui_reject: 'Avvis',
    ui_undo: 'Angre',
    ui_redo: 'Gjør om',
    ui_status_pending: 'Foreslått',
    ui_status_accepted: 'Godtatt',
    ui_status_rejected: 'Avvist',
    ui_status_undone: 'Angret',
    ui_empty: 'Ingen endringsforslag for dette notatet ennå',
    ui_resolved_by: 'Avgjort av {{actor}}',
    error_proposal_stale:
      'Notatet ble endret etter at dette forslaget ble opprettet.',
    error_proposal_not_pending:
      'Dette forslaget venter ikke lenger på avgjørelse.',
    error_version_conflict:
      'Forslaget ble endret. Last det på nytt før du fortsetter.',
    error_nothing_to_undo: 'Dette forslaget har ingen godtatt endring å angre.',
    error_undo_conflict:
      'En senere endring berørte samme blokk. Selektiv angring er blokkert.',
    error_forbidden: 'Du har ikke redigeringstillatelse for dette notatet.',
    error_proposal_too_large:
      'Forslaget overskrider den konfigurerte størrelsesgrensen.',
    diag_missing_sessions_read:
      'Delte notater krever sessions.read for å finne notatkonteksten.',
  },
  extSideChat: {
    card_name: 'Sidesamtale',
    card_summary:
      'Forgren samtalen ved gjeldende melding og fortsett ved siden av den.',
    card_description:
      'Kommandoen /side kopierer samtalen frem til gjeldende melding inn i en sidesamtale ved siden av hoveddialogen. Svar i sidegrenen og vend tilbake når som helst uten å endre hoveddialogen.',
    help_overview:
      'Kjør /side eller velg «Forgren her» på en melding. Sidesamtalen beholder en lenke til kildemeldingen; slår du av utvidelsen, lukkes sideruten mens opprettede samtaler forblir intakte.',
    listing_first_run: 'Start en sidesamtale (/side)',
    command_side: 'Sidesamtale (/side)',
    keyword_side: 'side',
    keyword_branch: 'gren',
    action_branch_here: 'Forgren her til sidesamtale',
    panel_side_pane: 'Sidesamtale',
    panel_side_list: 'Sidesamtaler',
    panel_settings: 'Sidesamtale',
    tool_side_branch_title: 'Forgren til sidesamtale',
    perm_sessions_read_reason:
      'Les kildesamtalens historikk frem til forgreningsmeldingen.',
    perm_sessions_start_reason: 'Opprett en ny sidesamtale eid av deg.',
    perm_sessions_write_reason:
      'Send svar i sidesamtalen uten å endre hoveddialogen.',
    'setting_list-visible-rows_label': 'Synlige rader i sidelisten',
    'setting_list-visible-rows_help':
      'Hvor mange sidesamtaler som vises før rulling, fra 1 til 25.',
    'setting_auto-focus-side_label': 'Fokuser på sideruten etter /side',
    'setting_auto-focus-side_help':
      'Flytt markørfokus automatisk til meldingsfeltet i sidesamtalen.',
    'setting_max-links-per-source_label': 'Maks antall sidegrener per samtale',
    'setting_max-links-per-source_help':
      'Grense for lagrede sidelenker per kildesamtale, fra 1 til 100.',
    ui_backlink: 'Forgrenet fra {{sourceId}} ved melding {{messageId}}',
    ui_return_main: 'Tilbake til hoveddialogen',
    ui_reply_placeholder: 'Svar i sidesamtale…',
    ui_reply_aria: 'Svarmelding i sidesamtale',
    ui_send_reply: 'Send',
    ui_empty_list: 'Ingen sidesamtaler forgrenet fra denne dialogen ennå.',
    ui_open_side: 'Åpne',
    ui_no_active_side:
      'Kjør /side på en samtalemelding for å åpne en sidegren.',
    ui_diag_ok: 'Sidesamtale fungerer som normalt.',
    error_no_turn: 'Denne samtalen har ingen meldinger å forgrene fra.',
    error_side_source: 'En sidesamtale kan ikke starte en ny sidesamtale.',
    error_subagent_source:
      'En underagentsamtale kan ikke starte en sidesamtale.',
    error_create_failed: 'Kunne ikke opprette sidesamtalen. Prøv igjen.',
    error_permission_denied:
      'Nødvendige økttillatelser mangler for sidesamtaler.',
    error_invalid_settings:
      'Innstillingene for sidesamtale er utenfor tillatte grenser.',
  },
  extSpecialists: {
    card_name: 'Spesialister',
    card_summary:
      'Egen katalog med spesialistassistenter med isolerte samtaler, prosjektroller og personlig minne.',
    card_description:
      'Opprett egne spesialister for faste arbeidsområder. Hver spesialist har isolerte instruksjoner, privat minne, tilknyttede prosjekter og egen samtaleliste. Hvis du slår av utvidelsen, gjenopprettes standardnavigasjonen for Agenter mens alle samtaler og lagrede data beholdes.',
    help_overview:
      'Når du slår av Spesialister, gjenopprettes standardnavigasjonen uten å miste samtaler eller spesialistminner. Sletting av utvidelsesdata fjerner lagrede spesialistoppføringer separat.',
    listing_first_run: 'Åpne Spesialister',
    panel_specialists: 'Spesialister',
    panel_settings: 'Spesialister',
    action_assign_specialist: 'Tildel til spesialist',
    command_new_specialist: 'Opprett spesialist',
    tool_read_state_title: 'Les spesialiststatus',
    tool_update_state_title: 'Oppdater spesialiststatus',
    perm_sessions_read_reason: 'Vis og avgrens agentsamtaler per spesialist.',
    perm_sessions_write_reason:
      'Knytt og arkiver samtaler som tilhører en spesialist.',
    perm_sessions_start_reason:
      'Start nye samtaler med instruksjonene til den valgte spesialisten.',
    perm_profile_read_reason:
      'Hold spesialistkataloger og minner knyttet til aktiv profil.',
    'setting_auto-complete-days_label':
      'Merk inaktive spesialistsamtaler som fullført etter (dager)',
    'setting_auto-archive-enabled_label':
      'Arkiver fullførte samtaler automatisk',
    'setting_auto-archive-days_label':
      'Arkiver fullførte samtaler etter (dager)',
    ui_empty: 'Ingen spesialister opprettet i denne profilen ennå',
    ui_projects: 'Tilknyttede prosjekter',
    ui_conversations: 'Samtaler',
    error_project_already_owned:
      'Dette prosjektet har allerede en ansvarlig spesialist.',
    error_state_conflict:
      'Spesialiststatusen ble endret samtidig. Last inn på nytt og prøv igjen.',
    error_memory_full: 'Spesialistminnet er begrenset til 3 000 tegn.',
    error_settings_invalid_json:
      'Spesialistinnstillingene må være et gyldig JSON-objekt.',
    error_session_unbound:
      'Denne samtalen er ikke knyttet til noen spesialist.',
    diag_missing_sessions_read:
      'Spesialister krever sessions.read for å isolere samtaler per spesialist.',
  },
  extSubagentClaudeCode: {
    card_name: 'Claude Code-underagent',
    card_summary: 'Deleger én oppgave til Claude Code.',
    card_description:
      'Overlat én avgrenset oppgave til en ny, ikke-lagret Claude Code-kjøring i øktmappen. Delegeringer deler ingen historikk, og stderr kommer aldri inn i økten.',
    help_overview:
      'Hver oppgave kjører én gang i en ny prosess uten øktlagring. Oppgaver deler ingen historikk. Filer som ble endret før en avbryting, gjenopprettes ikke.',
    listing_task: 'Deleger én oppgave til Claude Code',
    listing_example:
      'Kjør to isolerte Claude Code-delegeringer uten delt historikk og uten lekkasje av stderr.',
    listing_cap_one_shot: 'Ny, ikke-lagret prosess per delegert oppgave',
    listing_cap_no_history: 'Ingen delt historikk og ingen lekkasje av stderr',
    listing_cap_isolation:
      'Tydelig avvisning ved manglende innlogging; ingen Rox-tokens eller ekstra datatilgang',
    listing_first_run: 'Avbryt aktiv Claude Code-delegering',
    kw_claude: 'claude',
    kw_subagent: 'underagent',
    kw_delegate: 'deleger',
    kw_cancel: 'avbryt',
    tool_subagent_claude_code_title: 'Claude Code-underagent',
    adapter_claude_title: 'Hodeløs CLI-adapter for Claude Code',
    command_cancel_delegation: 'Avbryt Claude Code-delegering',
    panel_settings: 'Claude Code-underagent',
    perm_sessions_read_reason:
      'Kontroller tilgang til kallende økt og registrer delegeringshistorikk.',
    perm_process_launch_reason:
      'Start den godkjente Claude Code CLI-en på maskinen din for hver delegerte oppgave.',
    perm_agents_delegate_reason:
      'Deleger én avgrenset oppgave fra den gjeldende agentøkten.',
    'setting_executable-path_label': 'Sti til Claude Code CLI',
    'setting_executable-path_help':
      'Må peke på en godkjent claude-binærfil på øktmaskinen.',
    setting_model_label: 'Modell',
    setting_model_help:
      'La stå tomt for å bruke Claude Code sine egne modellinnstillinger.',
    'setting_permission-mode_label': 'Tillatelsesmodus',
    'setting_permission-mode_help':
      'Ikke-interaktiv tillatelsesmodus for hodeløse kjøringer av Claude Code.',
    'setting_permission-mode_dont-ask':
      'Avvis alt som ikke allerede er tillatt',
    'setting_permission-mode_accept-edits':
      'Godta filredigeringer, avvis andre forespørsler',
    'setting_permission-mode_auto': 'La Claude Code-klassifisereren avgjøre',
    'setting_permission-mode_plan': 'Bare planlegg og returner planen',
    'setting_permission-mode_bypass':
      'Hopp over tillatelseskontroller (krever forbikobling av maskintillatelser)',
    'setting_dispose-grace-ms_label': 'Avslutningsfrist (ms)',
    'setting_dispose-grace-ms_help':
      'Ventetid før en avbrutt Claude Code-prosess tvangsavsluttes (500–30 000).',
    ui_status_running: 'Kjører',
    ui_status_completed: 'Fullført',
    ui_status_error: 'Mislyktes',
    ui_status_aborted: 'Avbrutt',
    ui_cancel: 'Avbryt',
    ui_cancel_requested:
      'Avbryting forespurt for den delegerte Claude Code-oppgaven.',
    ui_no_active_delegation: 'Ingen aktiv Claude Code-delegering å avbryte.',
    aria_delegation_card: 'Resultat fra Claude Code-underagentdelegering',
    aria_cancel_delegation: 'Avbryt denne delegerte Claude Code-oppgaven',
    aria_settings_page: 'Innstillinger for Claude Code-underagent',
    diag_sessions_read_missing: 'Tillatelsen sessions.read er tilbakekalt.',
    diag_process_launch_missing:
      'Tillatelsen process.launch er ikke gitt på denne maskinen.',
    diag_executable_invalid:
      'Programfilstien må peke på den godkjente claude-CLI-en.',
    diag_grace_invalid: 'Avslutningsfristen må være mellom 500 og 30 000 ms.',
    error_executable_missing: 'Claude Code CLI ble ikke funnet på {{path}}.',
    error_not_signed_in:
      'Claude Code er ikke logget inn på denne maskinen. Logg inn og prøv igjen.',
    error_failed:
      'Claude Code stoppet før et svar ble gitt ({{stage}}, {{category}}).',
    error_aborted: 'Den delegerte Claude Code-oppgaven ble avbrutt.',
    error_executor_unavailable: 'Denne økten har ingen tilkoblet maskin.',
  },
  extSubagentCodex: {
    card_name: 'Codex-underagent',
    card_summary: 'Deleger én oppgave til Codex gjennom app-serveren.',
    card_description:
      'Overlat én avgrenset oppgave til en ny Codex-kjøring i øktmappen. Økten får bare tilbake det endelige svaret eller en kort feilmelding. Codex bruker sin egen innlogging og egne innstillinger.',
    help_overview:
      'Hver oppgave kjører én gang i en midlertidig Codex-tråd. Det er ingen oppfølging og ingen gjenopptakelse. Avbryting stopper bare den delegerte oppgaven.',
    listing_task: 'Deleger én oppgave til Codex',
    listing_example:
      'Kjør en avgrenset oppgave i en midlertidig Codex-tråd og returner bare det endelige svaret.',
    listing_cap_one_shot: 'Midlertidig engangstråd i app-serveren per oppgave',
    listing_cap_cancel: 'Avbryting stopper bare den delegerte kjøringen',
    listing_cap_isolation:
      'Ingen Rox-tokens eller ekstra datatilgang sendes til underprosessen',
    listing_first_run: 'Avbryt aktiv Codex-delegering',
    kw_codex: 'codex',
    kw_subagent: 'underagent',
    kw_delegate: 'deleger',
    kw_cancel: 'avbryt',
    tool_subagent_codex_title: 'Codex-underagent',
    adapter_codex_title: 'App-server-adapter for Codex CLI',
    command_cancel_delegation: 'Avbryt Codex-delegering',
    panel_settings: 'Codex-underagent',
    perm_sessions_read_reason:
      'Kontroller tilgang til kallende økt og registrer delegeringshistorikk.',
    perm_process_launch_reason:
      'Start den godkjente Codex CLI-en på maskinen din for hver delegerte oppgave.',
    perm_agents_delegate_reason:
      'Deleger én avgrenset oppgave fra den gjeldende agentøkten.',
    'setting_executable-path_label': 'Sti til Codex CLI',
    'setting_executable-path_help':
      'Må peke på en godkjent codex-binærfil på øktmaskinen.',
    setting_model_label: 'Modell',
    setting_model_help:
      'La stå tomt for å bruke Codex sine egne modellinnstillinger.',
    'setting_permission-mode_label': 'Godkjenningsmodus',
    'setting_permission-mode_help':
      'Ikke-interaktiv godkjenningspolicy som sendes til Codex thread/start.',
    'setting_permission-mode_never':
      'Spør aldri (blokkerte handlinger feiler i Codex)',
    'setting_permission-mode_approve': 'La Codex vurdere egne forespørsler',
    'setting_permission-mode_bypass':
      'Hopp over godkjenninger og sandkasse (krever forbikobling av maskintillatelser)',
    'setting_dispose-grace-ms_label': 'Avslutningsfrist (ms)',
    'setting_dispose-grace-ms_help':
      'Ventetid før en avbrutt Codex-prosess tvangsavsluttes (500–30 000).',
    ui_status_running: 'Kjører',
    ui_status_completed: 'Fullført',
    ui_status_error: 'Mislyktes',
    ui_status_aborted: 'Avbrutt',
    ui_cancel: 'Avbryt',
    ui_cancel_requested:
      'Avbryting forespurt for den delegerte Codex-oppgaven.',
    ui_no_active_delegation: 'Ingen aktiv Codex-delegering å avbryte.',
    aria_delegation_card: 'Resultat fra Codex-underagentdelegering',
    aria_cancel_delegation: 'Avbryt denne delegerte Codex-oppgaven',
    aria_settings_page: 'Innstillinger for Codex-underagent',
    diag_sessions_read_missing: 'Tillatelsen sessions.read er tilbakekalt.',
    diag_process_launch_missing:
      'Tillatelsen process.launch er ikke gitt på denne maskinen.',
    diag_executable_invalid:
      'Programfilstien må peke på den godkjente codex-CLI-en.',
    diag_grace_invalid: 'Avslutningsfristen må være mellom 500 og 30 000 ms.',
    error_executable_missing: 'Codex CLI ble ikke funnet på {{path}}.',
    error_not_signed_in:
      'Codex er ikke logget inn på denne maskinen. Kjør codex login og prøv igjen.',
    error_failed:
      'Codex stoppet før et svar ble gitt ({{stage}}, {{category}}).',
    error_aborted: 'Den delegerte Codex-oppgaven ble avbrutt.',
    error_executor_unavailable: 'Denne økten har ingen tilkoblet maskin.',
  },
  extTeamTasks: {
    card_name: 'Teamoppgaver',
    card_summary:
      'Deleger en oppgave til en agent fra en forhåndsinnstilling og følg kjøringen på oppgaven.',
    card_description:
      'Legger til en Deleger-handling med gjenbrukbare forhåndsinnstillinger, et panel med tilknyttede agentkjøringer på hver oppgave, og en handling som åpner kjøringsresultatet ved siden av oppgaven. Én delegering starter én kjøring.',
    listing_task: 'Deleger oppgaver til agenter',
    listing_first_run: 'Deleger gjeldende oppgave',
    action_delegate_task: 'Deleger til agent',
    action_attach_to_task: 'Knytt til den åpne oppgaven',
    action_open_result_beside: 'Åpne resultat ved siden av',
    action_detach: 'Koble fra',
    panel_task_runs: 'Agentkjøringer',
    panel_empty: 'Ingen agentkjøringer på denne oppgaven ennå.',
    panel_presets: 'Forhåndsinnstillinger for delegering',
    presets_empty: 'Ingen forhåndsinnstillinger ennå.',
    command_delegate_current_task: 'Deleger gjeldende oppgave til agent',
    setting_delegation_presets_label: 'Forhåndsinnstillinger for delegering',
    setting_delegation_presets_help:
      'Hver forhåndsinnstilling angir en agentkollega og valgfrie instruksjoner. Deleger bruker den første forhåndsinnstillingen.',
    setting_advance_status_label: 'Flytt oppgaven til Pågår ved delegering',
    perm_tasks_read_reason: 'Vis oppgaven og dens tilknyttede agentkjøringer.',
    perm_tasks_write_reason:
      'Endre oppgavestatusen og knytt kjøringer til oppgaven.',
    perm_sessions_read_reason: 'Vis sanntidsstatus for kjøringen på oppgaven.',
    perm_sessions_start_reason:
      'Start én agentkjøring for en delegert oppgave.',
    status_starting: 'Starter',
    status_working: 'Jobber',
    status_idle: 'Inaktiv',
    status_completed: 'Fullført',
    status_failed: 'Mislyktes',
    toast_delegated: 'Delegert med forhåndsinnstillingen {{preset}}',
    toast_attached: 'Økten ble knyttet til oppgaven',
    error_preset_not_found:
      'Opprett en forhåndsinnstilling for delegering i Innstillinger først.',
    error_no_current_task: 'Åpne en oppgave først.',
    error_session_not_attached: 'Denne oppgaven har ingen agentkjøring ennå.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Les dokumenter og tabeller i Tencent Docs fra Rox gjennom den offisielle MCP-serveren.',
    card_description:
      'Koble til Tencent Docs-kontoen din. Agenten leser dokumentene og tabellene du kan åpne. Redigering forblir slått av til du endrer tilgangsmodus til lese og skrive.',
    listing_first_run: 'Koble til Tencent Docs',
    account_title: 'Tencent Docs-konto',
    tool_read_table_title: 'Les tabell i Tencent Docs',
    tool_call_tool_title: 'Kall MCP-verktøy for Tencent Docs',
    action_connect: 'Koble til Tencent Docs',
    action_reconnect: 'Koble til på nytt',
    action_sign_out: 'Logg ut',
    action_retry: 'Prøv igjen',
    action_cancel: 'Avbryt',
    action_open: 'Åpne autorisasjonsside',
    status_connected: 'Tilkoblet',
    status_disconnected: 'Ikke tilkoblet',
    status_connecting: 'Kobler til',
    status_reconnect: 'Koble til på nytt',
    status_unavailable: 'Utilgjengelig',
    mode_read_only: 'Skrivebeskyttet',
    mode_read_write: 'Lese og skrive',
    setting_access_mode_label: 'Tilgangsmodus',
    setting_access_mode_help:
      'Skrivebeskyttet blokkerer alle redigeringsverktøy før noe API-kall forlater Rox.',
    perm_network_reason:
      'Koble til den offisielle Tencent Docs MCP-serveren på docs.qq.com.',
    perm_read_reason: 'Les dokumenter og tabeller kontoen din kan åpne.',
    perm_connect_reason:
      'Logg inn på Tencent Docs gjennom Rox MCP-tilkoblingen din.',
    error_read_only:
      'Skrivebeskyttet modus er på. Redigeringen ble stoppet før noen forespørsel ble sendt til Tencent Docs.',
    error_unknown_tool:
      'Dette verktøyet er ikke klassifisert som skrivebeskyttet, og blokkeres derfor i skrivebeskyttet modus.',
    error_auth_incomplete: 'Autorisasjonen ble ikke fullført. Prøv igjen.',
    error_unavailable: 'Tencent Docs kan ikke nås akkurat nå.',
    help_sign_out:
      'Utlogging sletter tillatelsen som er lagret i Rox. Tencent Docs tilbyr ikke noe tilbakekallingsendepunkt, så fjern appen i Tencent Docs-innstillingene dine også.',
    help_browser:
      'Fullfør autorisasjonen i en nettleser på denne datamaskinen.',
  },
  extThemeCheck: {
    card_name: 'Temasjekk',
    card_summary:
      'Forhåndsvis Rox-designtokens, overflater, tilstander og WCAG-kontrast uten å endre hovedtemaet ditt.',
    card_description:
      'Viser Rox sine semantiske tokens, eksempeloverflater og interaktive tilstander sammen med WCAG-kontrastforhold for hvert par. Den aktive temainnstillingen din endres aldri; når du lukker forhåndsvisningen, gjenopprettes alle opprinnelige tokens.',
    help_overview:
      'Lukk forhåndsvisningspanelet eller slå av utvidelsen for å gjenopprette det opprinnelige temaet ditt umiddelbart.',
    listing_first_run: 'Åpne Temasjekk',
    panel_theme_check: 'Temasjekk',
    panel_settings: 'Temasjekk',
    command_open_theme_check: 'Åpne Temasjekk',
    perm_profile_read_reason:
      'Les profilens temakatalog for å forhåndsvise tokens og beregne kontrast.',
    setting_threshold_label: 'Kontrastterskel',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label': 'Forhåndsvis i hele gjeldende vindu',
    'setting_apply-preview-to-app_help':
      'Forhåndsvis tokens midlertidig på vinduets rotnivå til panelet lukkes.',
    'setting_include-large-text_label':
      'Kontroller også par med stor tekst (3.0:1)',
    ui_surfaces: 'Overflater og tilstander',
    ui_token_sheet: 'Kontrastoversikt for tokens',
    ui_problems: 'Kontrastproblemer',
    ui_no_problems: 'Alle kontrollerte tokenpar oppfyller terskelen',
    ui_low_contrast: 'Lav kontrast: {{ratio}} av påkrevd {{threshold}}',
    ui_close_preview: 'Lukk forhåndsvisning',
    error_theme_invalid:
      'Dette temaet besto ikke ThemeV3-valideringen og kan ikke forhåndsvises.',
    error_color_unparsed: 'Denne fargeverdien kunne ikke tolkes.',
    error_owner_conflict:
      'En annen forhåndsvisningsøkt eier for øyeblikket vindusforhåndsvisningen.',
    diag_preview_stuck:
      'En aktiv forhåndsvisning var fortsatt åpen og kan gjenopprettes trygt.',
  },
  extVoiceInput: {
    card_name: 'Taleinndata',
    card_summary:
      'Dikter inn i et hvilket som helst utkast med lokal gjenkjenning eller samtykket transkribering i Rox-skyen.',
    card_description:
      'Legger til leverandørvalg (lokal skrivebordsgjenkjenner eller Rox-skyen /dictation/transcribe), mikrofonvelger og transkribering av lydfiler rett inn i det aktive utkastet ditt. Uten tillatelsen din forblir mikrofonen av, og ingen lyd forlater enheten din.',
    help_overview:
      'Leverandøren velges før opptaket starter og bytter aldri stille over til skyen hvis lokal gjenkjenning feiler.',
    listing_first_run: 'Transkriber en lydfil til utkast',
    panel_settings: 'Taleinndata',
    command_transcribe_file: 'Transkriber lydfil til utkast',
    action_dictate: 'Dikter til utkast',
    adapter_local_recognizer: 'Lokal talegjenkjenner',
    perm_files_read_reason: 'Les en brukervalgt lydfil for transkribering.',
    perm_network_connect_reason:
      'Send lyd til /dictation/transcribe bare med ditt eksplisitte skysamtykke.',
    perm_connections_use_reason:
      'Bruk det godkjente endepunktet for diktering i Rox-skyen.',
    perm_profile_read_reason: 'Les profilens innstillinger for taleinndata.',
    setting_provider_label: 'Gjenkjenningsleverandør',
    setting_language_label: 'Språk (ISO 639-1 eller auto)',
    setting_device_label: 'Mikrofonenhet',
    setting_cloud_consent_label:
      'Tillat opplasting av lyd til Rox-skyen (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Av som standard. Uten samtykke forlater lyd aldri enheten din.',
    provider_auto: 'Automatisk (lokal først)',
    provider_local: 'På denne datamaskinen',
    provider_cloud: 'Rox-skyen',
    error_permission_microphone:
      'Mikrofontilgang er av. Tillat den for å diktere.',
    error_permission_upload:
      'Opplasting av lyd til skyen er av. Gi samtykke eller bytt til lokal gjenkjenning.',
    error_recording_too_long: 'Opptaket overskrider grensen på 299 sekunder.',
    error_recording_too_large: 'Opptaket overskrider grensen på 8 MiB.',
    error_model_missing: 'Lokal talemodell er ikke klargjort ennå.',
    diag_no_provider_ready:
      'Verken lokal modell eller samtykket opplasting til skyen er slått på.',
    ui_transcript_inserted: 'Transkripsjon satt inn i utkastet',
  },
  extWorkCost: {
    card_name: 'Arbeidskostnad',
    card_summary: 'Kostnad for ett steg, en hel økt og underoppgavene dens.',
    card_description:
      'Viser hva hvert steg i en agentøkt kostet, økttotalen og totalen med underoppgaver. Hvert beløp oppgir prislisteversjon og valuta og skiller ut hurtigbufrede tokens. En delt underoppgave telles bare én gang. Modeller uten kjent pris merkes tydelig som upriset.',
    help_overview:
      'Tallene kommer utelukkende fra forbruks- og prisoppføringer i Rox. De er ikke en faktura.',
    listing_first_run: 'Åpne arbeidskostnad',
    panel_cost: 'Arbeidskostnad',
    panel_settings: 'Arbeidskostnad',
    action_show_cost: 'Vis arbeidskostnad',
    tool_cost_status_title: 'Inspiser arbeidskostnad for økt',
    perm_sessions_read_reason:
      'Les forbruksdata, gjeldende prislisteversjon og lenker til underøkter for agentøkten din.',
    perm_profile_read_reason:
      'Les prismetadata og foretrukket visningsvaluta for profilen.',
    'setting_show-chip_label': 'Vis kostnadsetiketten',
    'setting_chip-shows_label': 'Etiketten viser',
    'setting_chip-shows_total_step': 'Total og siste steg',
    'setting_chip-shows_total': 'Bare total',
    'setting_display-currency_label': 'Visningsvaluta',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Valutakurs mot USD (manuell)',
    'setting_session-budget-usd_label': 'Øktbudsjett (USD)',
    'setting_budget-includes-children_label':
      'Ta med underoppgaver i budsjettet',
    'setting_budget-alerts_label': 'Budsjettvarsler ved 80 % og 100 %',
    'setting_show-cache-split_label':
      'Vis kostnadsfordeling for hurtigbufrede tokens',
    label_unpriced: 'Ukjent pris',
    label_partial: 'Delvis: enkelte kall mangler pris',
    label_tariff_version: 'Prislisteversjon {{version}}',
    label_session_total: 'Økt: {{amount}} {{currency}}',
    label_family_total: 'Med underoppgaver: {{amount}} {{currency}}',
    label_cache_split:
      'Hurtigbuffer lesing {{read}} / skriving {{write}} {{currency}}',
    error_permission_denied: 'Tilgang til forbruksdata er ikke gitt.',
    error_pricing_unavailable:
      'Prislisten kunne ikke leses. Viser tokens uten kostnad.',
  },
  extWorkProgress: {
    card_name: 'Arbeidsfremdrift',
    card_summary: 'Oppgavetre og tidsstyrte rapporter for agentarbeid.',
    card_description:
      'Viser hva en agent jobber med og hva den har fullført. Oppgavetreet og fremdriftslinjen følger økten. Tidsstyrte rapporter registrerer hva som endret seg i hver periode.',
    help_overview:
      'Agenten publiserer oppgavetreet sitt med et verktøy og merker oppgaver som ferdige underveis. Øktplanen til en kodeagent vises i samme tre. Rapporter er av til du slår på delen Tidsstyrte rapporter.',
    listing_first_run: 'Åpne fremdriftspanelet',
    part_reports: 'Tidsstyrte rapporter',
    panel_progress: 'Fremdrift',
    panel_settings: 'Arbeidsfremdrift',
    command_open_panel: 'Åpne arbeidsfremdrift',
    tool_progress_plan_title: 'Publiser oppgavetre',
    tool_progress_update_title: 'Oppdater oppgavestatus',
    tool_progress_read_title: 'Les oppgavetre',
    perm_sessions_read_reason:
      'Kontroller at du kan åpne økten og lese planen dens.',
    perm_model_call_reason:
      'Skriv en kort rapport per periode med øktens modell. Faktureres økteieren. Brukes bare når Tidsstyrte rapporter er på.',
    'setting_report-intervals_label': 'Rapportintervaller (minutter)',
    'setting_report-intervals_help':
      'Én til fem stigende verdier, fra 15 til 10 080.',
    'setting_max-tasks_label': 'Oppgaver per økt',
    'setting_max-tasks_help':
      'Øvre grense for oppgaver i ett økttre, fra 1 til 1 000.',
    'setting_auto-open_label': 'Åpne panelet når en økt får et oppgavetre',
    ui_empty: 'Intet oppgavetre for denne økten ennå',
    ui_progress: '{{done}} av {{total}} ferdig',
    ui_percent: '{{percent}}%',
    ui_reports: 'Rapporter',
    ui_no_reports: 'Ingen rapporter ennå',
    ui_report_period: '{{level}}: {{start}} til {{end}}',
    ui_status_pending: 'Venter',
    ui_status_active: 'Pågår',
    ui_status_done: 'Ferdig',
    ui_status_blocked: 'Blokkert',
    ui_status_retired: 'Avviklet',
    ui_intervals_invalid: 'Bruk én til fem stigende verdier fra 15 til 10 080',
    ui_save: 'Lagre',
    ui_saved: 'Lagret',
    ui_open_session_first: 'Åpne en agentøkt for å se fremdriften',
    error_not_found: 'Økten ble ikke funnet eller er ikke tilgjengelig for deg',
    error_permission_denied: 'Utvidelsen mangler tillatelse til dette',
  },
  extWorkspaceEditor: {
    card_name: 'Arbeidsområderedigering',
    card_summary:
      'Filstruktur, søk, faner og trygg lagring for arbeidskopien til en økt.',
    card_description:
      'Åpne arbeidskopien bak en agentøkt. Bla i filstrukturen, søk etter tekst på tvers av filer, hold filer åpne i faner og rediger dem. Hver lagring kontrollerer filrevisjonen og stopper hvis noen andre har endret filen.',
    help_revision: 'Hver lagring sammenligner filen med versjonen du åpnet.',
    listing_first_run: 'Søk i arbeidsområdefiler',
    panel_workspace_files: 'Arbeidsområdefiler',
    panel_workspace_browser: 'Arbeidsområdeutforsker',
    panel_settings: 'Innstillinger for arbeidsområderedigering',
    command_search_in_files: 'Søk i arbeidsområdefiler',
    command_go_to_file: 'Gå til arbeidsområdefil',
    action_open_in_editor: 'Åpne i redigeringsprogram',
    action_save: 'Lagre',
    tool_workspace_files_title: 'Arbeidsområdefiler',
    adapter_workspace_files: 'Utføreradapter for arbeidsområdefiler',
    perm_sessions_read_reason:
      'Identifiser aktiv økt og tilhørende arbeidskopi.',
    perm_files_read_reason:
      'Vis filstrukturen for øktens arbeidsområde, åpne filer og søk i teksten deres.',
    perm_files_write_reason:
      'Lagre en fil i øktens arbeidsområde når revisjonen fortsatt samsvarer.',
    'setting_excluded-directories_label': 'Ekskluderte mapper',
    'setting_show-hidden_label': 'Vis punktfiler',
    label_editor_buffer: 'Filinnhold',
    state_no_open_file: 'Velg en fil fra arbeidsområdetreet for å åpne den.',
    conflict_title: 'Filen ble endret på disken',
    conflict_body: 'Noen endret denne filen etter at du åpnet den.',
    conflict_reload: 'Last inn på nytt',
    conflict_overwrite: 'Overskriv',
    error_path_escape: 'Denne stien ligger utenfor arbeidsområdet.',
    error_too_large: 'Filer over 4 MB åpnes skrivebeskyttet.',
    error_search_truncated: 'Søket stoppet ved 2 000 treff.',
    error_regex_timeout: 'Dette mønsteret tok for lang tid og ble stoppet.',
  },
  extensionHost: {
    off: 'Denne utvidelsen er av',
    failed: 'Utvidelsen feilet',
    textVersionShow: 'Vis tekstversjon',
    textVersionHide: 'Skjul tekstversjon',
  },
  extensions: {
    title: 'Utvidelser',
    tabBrowse: 'Utforsk',
    tabInstalled: 'Installert',
    tabUpdates: 'Oppdateringer',
    tabProfiles: 'Profiler',
    tabsLabel: 'Seksjoner for Utvidelser',
    back: 'Tilbake',
    searchPlaceholder: 'Søk etter navn eller oppgave',
    searchLabel: 'Søk i utvidelser',
    collectionsLabel: 'Samlinger',
    collectionAll: 'Alle utvidelser',
    collectionAgents: 'Arbeid med agenter',
    collectionDocsAndTasks: 'Dokumenter og oppgaver',
    collectionDevAndDiagnostics: 'Utvikling og diagnostikk',
    resultsCount: {
      one: '{{count}} utvidelse',
      other: '{{count}} utvidelser',
    },
    cardActions: 'Handlinger for {{name}}',
    stateRevoked: 'Tilbakekalt',
    stateNoAccess: 'Ingen tilgang',
    stateUnsupported: 'Støttes ikke på denne enheten',
    stateNotInstalled: 'Ikke installert',
    stateFaulty: 'Fungerer ikke',
    stateRestartPending: 'Venter på omstart',
    stateNeedsConnection: 'Trenger tilkobling',
    stateUpdateAvailable: 'Oppdatering tilgjengelig',
    stateInstalledOff: 'Av',
    stateActive: 'Aktiv',
    install: 'Installer',
    installNamed: 'Installer {{name}}',
    enable: 'Slå på',
    enableNamed: 'Slå på {{name}}',
    disable: 'Slå av',
    enabledToggle: '{{name}} er på i denne profilen',
    connect: 'Koble til',
    connectNamed: 'Koble til {{name}}',
    update: 'Oppdater',
    updateNamed: 'Oppdater {{name}}',
    restart: 'Start Rox på nytt',
    open: 'Åpne',
    openNamed: 'Åpne {{name}}',
    remove: 'Fjern',
    removeNamed: 'Fjern {{name}}',
    rollback: 'Gjenopprett forrige versjon',
    rollbackTo: 'Tilbakestill til {{version}}',
    recheck: 'Kontroller på nytt',
    recheckNamed: 'Kontroller {{name}} på nytt',
    retry: 'Prøv igjen',
    cancel: 'Avbryt',
    close: 'Lukk',
    requestAccess: 'Be en administrator om tilgang',
    sectionWhat: 'Hva den gjør',
    task: 'Oppgave den løser',
    example: 'Eksempel',
    sectionCapabilities: 'Egenskaper og plattformbegrensninger',
    platformsCaption: 'Hvor den fungerer',
    columnPlatform: 'Plattform',
    columnSupport: 'Støtte',
    supportFull: 'Fungerer fullt ut',
    supportPartial: 'Fungerer med begrensninger',
    supportNone: 'Fungerer ikke',
    platformWeb: 'Nett',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Tillatelser',
    sectionSettings: 'Innstillinger',
    permissionsHint:
      'Tillatelser lar utvidelsen handle med dine rettigheter. Den får aldri rettigheter du ikke har selv.',
    permissionReason: 'Hvorfor: {{reason}}',
    permissionScope: 'Omfang: {{scope}}',
    permissionRequired: 'Påkrevd',
    permissionOptional: 'Valgfri',
    permissionGranted: 'Gitt',
    permissionNotGranted: 'Ikke gitt',
    permissionRevoked: 'Tilbakekalt',
    permissionDenied: 'Avslått',
    permissionPending: 'Venter på samtykke',
    permissionRevoke: 'Tilbakekall',
    permissionRevokeNamed: 'Tilbakekall «{{permission}}» fra {{name}}',
    noPermissions: 'Ingen tillatelser kreves',
    sectionDependencies: 'Avhengigheter og tilkoblinger',
    noDependencies: 'Ingen avhengigheter eller tilkoblinger',
    connectionRequired: '{{name}}: påkrevd tilkobling',
    dependencyOptional: '{{name}} (valgfri)',
    sectionVersions: 'Versjoner og endringer',
    versionCurrent: 'Installert',
    versionRevoked: 'Tilbakekalt',
    firstRelease: 'Første utgivelse',
    publishedOn: 'Publisert {{date}}',
    sectionSource: 'Kilde',
    publisher: 'Utgiver av tilpasning',
    publisherVerified: 'Verifisert utgiver',
    origin: 'Basert på',
    originCleanRoom: 'Skrevet ut fra funksjonsbeskrivelse',
    originOriginal: 'Skrevet for Rox',
    license: 'Lisens',
    version: 'Versjon',
    contentHash: 'Utgivelseshash',
    signatureVerified: 'Signatur verifisert',
    signatureUnverified:
      'Signaturen er ikke verifisert. Installasjon er blokkert.',
    sectionHealth: 'Status og diagnostikk',
    healthOk: 'Fungerer',
    healthDegraded: 'Fungerer med problemer',
    healthFailed: 'Fungerer ikke',
    healthLastCheck: 'Sist kontrollert {{time}}',
    healthErrorCode: 'Feilkode {{code}}',
    lastOperation: 'Siste operasjon {{id}}: {{status}}',
    unsupportedBanner:
      'Denne utvidelsen fungerer ikke på denne enheten: {{reason}}',
    unsupportedNoReason: 'Denne utvidelsen fungerer ikke på denne enheten.',
    revokedBanner: 'Denne utgivelsen ble tilbakekalt: {{reason}}',
    policyBlocked: 'Organisasjonen din tillater ikke denne utvidelsen',
    planInstallTitle: 'Installer {{name}} i profilen {{profile}}',
    planEnableTitle: 'Slå på {{name}} i profilen {{profile}}',
    planDisableTitle: 'Slå av {{name}} i profilen {{profile}}',
    planUpdateTitle: 'Oppdater {{name}} i profilen {{profile}}',
    planRollbackTitle: 'Gjenopprett forrige versjon av {{name}}',
    planRemoveTitle: 'Fjern {{name}} fra profilen {{profile}}',
    planLoading: 'Forbereder endringsplanen…',
    planNewDependencies: 'Installerer også',
    planPermissionsAdded: 'Nye tillatelser',
    planPermissionsRemoved: 'Tillatelser som ikke lenger brukes',
    planWidens: 'Utvidede tillatelser. Samtykket ditt kreves på nytt.',
    planConsent: 'Jeg godtar disse tillatelsene i profilen {{profile}}',
    planAffectsSessions: 'Gjelder alle økter i denne profilen',
    planAffectsAgents: {
      one: '{{count}} agent bruker denne profilen',
      other: '{{count}} agenter bruker denne profilen',
    },
    planRestartRequired: 'Rox må startes på nytt for å fullføre',
    planNoRestart: 'Ingen omstart nødvendig',
    planDataKept:
      'Dokumentene, øktene og oppsettet ditt beholdes. Utvidelsesdata slettes bare ved en egen handling.',
    planBlocked: 'Denne endringen kan ikke brukes: {{reason}}',
    confirmInstall: 'Installer',
    confirmEnable: 'Slå på',
    confirmDisable: 'Slå av',
    confirmUpdate: 'Oppdater',
    confirmRollback: 'Gjenopprett',
    confirmRemove: 'Fjern',
    progressApplying: 'Utfører endringen…',
    resultInstalled: '{{name}} er installert',
    resultEnabled: '{{name}} er på',
    resultDisabled: '{{name}} er av. Den mottar ikke lenger hendelser.',
    resultUpdated: '{{name}} er oppdatert til {{version}}',
    resultRolledBack: '{{name}} er tilbake på versjon {{version}}',
    resultRemoved: '{{name}} er fjernet. Dataene beholdes til du sletter dem.',
    resultRestartPending: 'Lagret. Start Rox på nytt for å fullføre.',
    resultRestored:
      'Endringen mislyktes. Versjon {{version}} ble gjenopprettet.',
    resultFailed: 'Endringen mislyktes: {{reason}}',
    resultRefused: 'Endringen ble avvist: {{reason}}',
    resultCancelled: 'Endringen ble avbrutt',
    resultUnknown: 'Resultatet er ukjent. Tjenesten svarte ikke.',
    checkStatus: 'Sjekk status',
    confirmRevokeTitle: 'Tilbakekalle denne tillatelsen?',
    confirmRevokeBody:
      '{{name}} mister denne tilgangen umiddelbart. Funksjoner som trenger den, slutter å fungere.',
    revokeDone: 'Tillatelsen er tilbakekalt. Nye forespørsler avvises.',
    revokeFailed: 'Kunne ikke tilbakekalle tillatelsen: {{reason}}',
    profileLabel: 'Profil',
    profileInUse: 'Brukes av øktene dine',
    profilePersonal: 'Personlig',
    profileTeam: 'Team',
    profileExtensionsCount: {
      one: '{{count}} utvidelse på',
      other: '{{count}} utvidelser på',
    },
    profileManage: 'Administrer denne profilen',
    profilesEmpty: 'Ingen profiler',
    loading: 'Laster utvidelser…',
    emptyBrowseTitle: 'Katalogen er tom',
    emptyInstalledTitle: 'Ingen utvidelser i denne profilen',
    emptyInstalledBody: 'Utforsk katalogen for å legge til en.',
    emptyUpdatesTitle: 'Alt er oppdatert',
    emptySearchTitle: 'Ingen utvidelser samsvarer med «{{query}}»',
    loadFailed: 'Kunne ikke laste katalogen.',
    refreshFailed: 'Kunne ikke oppdatere. Viser tidligere resultater.',
    detailLoadFailed: 'Kunne ikke laste denne utvidelsen.',
    detailNotFound: 'Denne utvidelsen finnes ikke i katalogen',
    error_forbidden: 'Du har ikke tillatelse til å endre denne profilen',
    error_not_found: 'Ikke funnet',
    error_policy_denied: 'Organisasjonen din tillater ikke dette',
    error_consent_missing: 'Samtykke mangler eller planen ble endret',
    error_program_cannot_consent: 'Bare en person kan gi samtykke',
    error_plan_stale: 'Profilen ble endret. Gjennomgå planen på nytt.',
    error_plan_expired: 'Planen har utløpt. Gjennomgå den på nytt.',
    error_release_revoked: 'Denne utgivelsen ble tilbakekalt',
    error_release_not_bundled:
      'Denne versjonen følger ikke med i denne versjonen av Rox',
    error_platform_unsupported: 'Støttes ikke på denne enheten',
    error_rox_too_old: 'Krever en nyere versjon av Rox',
    error_has_dependents: 'Andre utvidelser er avhengige av den',
    error_no_previous_version:
      'Det finnes ingen tidligere versjon å gjenopprette',
    error_operation_in_progress:
      'En annen endring pågår. Prøv igjen om et øyeblikk.',
    error_not_installed: 'Ikke installert i denne profilen',
    error_unknown_package: 'Ukjent utvidelse',
    error_activation_failed: 'Utvidelsen startet ikke',
    error_health_check_failed: 'Helsesjekken mislyktes',
    error_restore_failed: 'Kunne ikke gjenopprette forrige versjon',
    error_idempotency_key_reused:
      'Denne forespørselen er allerede brukt for en annen endring',
    error_unreachable: 'Ingen svar fra Rox',
    error_invalid_response: 'Uventet svar fra Rox',
    error_unknown: 'Noe gikk galt',
  },
} as const;
