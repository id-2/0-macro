// Localized extension namespaces for `sv` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Tillägg',
  persistListFilters: 'Behåll listfilter',
  persistListFiltersDescription:
    'Behåll listfilter och den senast valda fliken vid omladdning på den här enheten.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Diagram över {{series}}',
    choiceReadOnly: 'Svara i ditt meddelande.',
    choiceSend: 'Skicka',
    choiceSending: 'Skickar…',
    choiceSent: 'Skickat',
    choiceTooLate: 'Agenten väntar inte längre på det här svaret.',
    choiceFailed: 'Kunde inte skicka. Försök igen.',
    textVersionShow: 'Visa textversion',
    textVersionHide: 'Dölj textversion',
  },
  extActionReview: {
    card_name: 'Åtgärdsgranskning',
    card_summary: 'Riskrekommendation från en modell före ett verktygsanrop.',
    card_description:
      'Innan en agent kör ett verktyg jämför en modell anropet med din begäran och bedömer risken. Ett riskfyllt anrop väntar på din bekräftelse. Värdpolicyn avgör alltid: en positiv rekommendation låser aldrig upp en förbjuden åtgärd.',
    help_overview:
      'Varje granskning gör ett extra modellanrop. Värdregler går alltid före granskaren: en förbjuden skrivning förblir blockerad även om modellen rekommenderar att tillåta den.',
    listing_task: 'Granska riskfyllda verktygsanrop före körning',
    listing_example:
      'Pausa riskfyllda skrivningar för ägargodkännande samtidigt som avslag från värdpolicyn aldrig kan kringgås.',
    listing_cap_advise:
      'Rådgivande riskklassificering (låg, medel, hög) före verktygskörning',
    listing_cap_hold:
      'Valfri paus omvandlar riskfyllda anrop till ägarbekräftelse',
    listing_cap_host_wins:
      'Värdpolicyn vinner alltid: ett godkännande från modellen kringgår aldrig ett värdavslag',
    listing_first_run: 'Öppna panelen för åtgärdsgranskning',
    kw_review: 'granskning',
    kw_safety: 'säkerhet',
    kw_approval: 'godkännande',
    tool_review_status_title: 'Status för åtgärdsgranskning',
    panel_review: 'Åtgärdsgranskning',
    panel_settings: 'Åtgärdsgranskning',
    perm_sessions_read_reason:
      'Granska väntande verktygsanrop och sessionskontext för riskbedömning.',
    perm_model_call_reason:
      'Be en modell om en rådgivande riskrekommendation före verktygskörning.',
    setting_mode_label: 'Åtgärd vid riskfyllt anrop',
    setting_mode_help:
      'Välj om en avrådan bara visar en notis eller håller kvar anropet för bekräftelse.',
    setting_mode_recommend: 'Visa endast rekommendation',
    setting_mode_hold: 'Visa rekommendation och fråga mig',
    'setting_reviewed-tools_label': 'Verktyg som granskas',
    'setting_reviewed-tools_help':
      'Begränsa granskningen till skrivande/externa anrop eller granska alla verktygsanrop.',
    'setting_reviewed-tools_write': 'Endast skrivande och externa verktyg',
    'setting_reviewed-tools_all': 'Alla verktygsanrop',
    'setting_fail-closed_label': 'Fråga ägaren om granskaren misslyckas',
    'setting_fail-closed_help':
      'När detta är aktiverat hålls anropet kvar för ägarbekräftelse om granskarens svar är ogiltigt eller tar för lång tid.',
    ui_no_reviews: 'Inga granskade verktygsanrop i den här sessionen ännu.',
    ui_host_wins_note:
      'Värdens säkerhetsregler gäller alltid. Ett godkännande från modellen låser aldrig upp en förbjuden åtgärd.',
    ui_effective_run: 'Tillåtet',
    ui_effective_prompt: 'Väntar på bekräftelse',
    ui_effective_refuse: 'Blockerat av värdpolicy',
    aria_review_card: 'Sammanfattning av utlåtande från åtgärdsgranskning',
    aria_review_panel: 'Sidopanel för åtgärdsgranskning',
    aria_settings_page: 'Inställningar för åtgärdsgranskning',
    diag_sessions_read_missing: 'Behörigheten sessions.read har återkallats.',
    diag_model_call_missing:
      'Behörigheten model.call har återkallats; åtgärdsgranskning kan inte bedöma anrop.',
    error_failed:
      'Granskningen slutfördes inte. Anropet väntar på din bekräftelse.',
    error_denied: 'Granskningen avrådde från det här anropet: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Aktivitetstavla',
    card_summary:
      'Pågående arbete i olika projekt, med körningsstatus, slutförande och dataaktualitet.',
    card_description:
      'Se agentarbete i alla dina projekt på en samlad tavla. Varje kort visar sessionsstatus, körningsmiljöns hälsa, uppmärksamhetspunkter och slutföranderesultat. Om datakällan tappas bort visar korten tydligt när de senast bekräftades utan falska grönmarkeringar.',
    help_overview:
      'Ett inaktuellt kort visar det senast bekräftade läget innan kontakten med källan bröts. Vid återanslutning synkroniseras varje session utan dubbletter.',
    listing_first_run: 'Öppna aktivitetstavla',
    panel_board: 'Aktivitetstavla',
    panel_session_board: 'Sessionsaktivitet',
    panel_settings: 'Aktivitetstavla',
    action_dismiss_attention: 'Avfärda uppmärksamhetsnotis',
    command_open_board: 'Öppna aktivitetstavla',
    keyword_board: 'tavla',
    keyword_status: 'status',
    tool_show_title: 'Visa ögonblicksbild av aktivitetstavlan',
    perm_sessions_read_reason:
      'Läs status och slutföranderesultat för sessioner du kan visa.',
    perm_tasks_read_reason:
      'Läs kopplade uppgifter och projektgrupperingar för aktiva sessioner.',
    perm_profile_read_reason:
      'Läs körningsmiljöns hälsa för sessioner i din profil.',
    'setting_stale-after-seconds_label':
      'Markera data som inaktuella efter (sekunder)',
    'setting_stale-after-seconds_help':
      'Antal sekunder utan bekräftelse från källan innan kort markeras som inaktuella (15 till 900).',
    'setting_group-by_label': 'Gruppera efter',
    'setting_group-by_project': 'Projekt',
    'setting_group-by_executor': 'Körningsmiljö',
    'setting_group-by_status': 'Status',
    'setting_recent-completed-limit_label': 'Nyligen slutförda kort',
    'setting_show-offline-executors_label':
      'Visa frånkopplade körningsmiljöer på kort',
    column_working: 'Arbetar',
    column_attention: 'Kräver uppmärksamhet',
    column_completed: 'Slutförda',
    column_failed: 'Misslyckade',
    freshness_live: 'Realtid',
    freshness_stale: 'Inaktuell sedan {{time}}',
    freshness_recovering: 'Uppdaterar',
    executor_connected: 'Ansluten',
    executor_offline: 'Offline',
    executor_reconnecting: 'Återansluter',
    ui_empty: 'Inga aktiva eller nyligen körda agentsessioner.',
    error_source_lost: 'Anslutningen bröts. Visar senast bekräftade status.',
    error_permission_denied: 'Tillägget saknar behörighet att läsa sessioner.',
  },
  extAgentBrowser: {
    card_name: 'Agentwebbläsare',
    card_summary:
      'Låt en agent styra en isolerad webbläsare och visa en direkt förhandsgranskning i konversationen.',
    card_description:
      'Agenten öppnar en isolerad webbläsare i den körningsmiljö du väljer, utför sidåtgärder, tar skärmbilder och visar ett direktkort i konversationen. Du kan ta över eller återkalla kontrollen när som helst. Sessioner stängs efter 30 minuters inaktivitet.',
    help_overview:
      'Be agenten öppna en tillåten sida. Ett direktkort visas i konversationen med knapparna Ta över och Återkalla kontroll.',
    listing_first_run: 'Återkalla alla aktiva webbläsarsessioner',
    tool_open_title: 'Öppna isolerad webbläsare',
    tool_run_title: 'Kör webbläsaråtgärd',
    tool_preview_title: 'Ta förhandsgranskningsbild',
    tool_close_title: 'Stäng webbläsarsession',
    action_revoke: 'Återkalla kontroll',
    action_take_over: 'Ta över',
    command_revoke_all: 'Återkalla all webbläsarkontroll',
    panel_settings: 'Agentwebbläsare',
    adapter_browser_host: 'Körningsmiljö för isolerad webbläsare',
    perm_sessions_read_reason:
      'Bind varje webbläsarsession till sin ägande agentsession.',
    perm_computer_control_reason:
      'Starta och styr en isolerad webbläsare i den valda körningsmiljön.',
    perm_process_launch_reason:
      'Starta den isolerade Chromium-processen i den valda körningsmiljön.',
    perm_network_connect_reason: 'Öppna enbart de värdar du tillåter.',
    perm_files_write_reason:
      'Lagra tillfälliga skärmbilder tills webbläsarsessionen stängs.',
    setting_allowed_hosts_label: 'Tillåtna värdar',
    setting_allowed_hosts_help:
      'Kommaseparerade värdnamn som webbläsaren får besöka (till exempel 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Inaktivitetstimeout (minuter)',
    setting_run_timeout_label: 'Åtgärdstimeout (sekunder)',
    setting_preview_enabled_label:
      'Visa direkta förhandsgranskningsbilder i chatten',
    state_live: 'Live',
    state_ended: 'Avslutad',
    state_revoked: 'Återkallad',
    state_unavailable: 'Otillgänglig',
    ui_frame_sequence: 'Bildruta #{{seq}}',
    ui_no_frame: 'Förhandsgranskningsbild inte tillgänglig',
    ui_revoked_notice:
      'Kontrollen återkallades. Inga fler webbläsaråtgärder kommer att köras.',
    ui_takeover_notice: 'Du har tagit över den här webbläsarsessionen.',
    diag_missing_control:
      'Behörighet för webbläsarkontroll har inte beviljats.',
    diag_missing_hosts: 'Inga tillåtna värdar är konfigurerade.',
    error_control_revoked:
      'Kontrollen återkallades. Öppna en ny session för att fortsätta.',
    error_host_not_allowed:
      'Den här värden finns inte i listan med tillåtna värdar.',
    error_browser_missing:
      'Ingen Chromium-webbläsare hittades i den här körningsmiljön.',
    error_session_not_owned:
      'Den här webbläsarsessionen tillhör en annan agentsession.',
  },
  extAgentGraph: {
    card_name: 'Agentgraf',
    card_summary:
      'Realtidskarta över uppgifter, sessioner, verktygsanrop och underagenter.',
    card_description:
      'Visar realtidskopplingar mellan uppgifter, sessioner, verktygsanrop och underagenter. Öppna valfri nod för att hoppa till dess källa. Sessioner och grenar du inte kan öppna visas aldrig.',
    help_overview:
      'Öppna Agentgraf bredvid en uppgift eller session för att följa underagenter och verktygskörningar i realtid. Klicka på valfri nod för att granska detaljer och hoppa till källan.',
    listing_task:
      'Följ hur uppgifter, agentsessioner, verktygsanrop och underagenter hänger ihop i realtid.',
    listing_example:
      'Öppna en uppgiftskörning för att se dess session, verktygsanrop och delegerade underagentkörningar i ett träd.',
    listing_first_run: 'Öppna Agentgraf',
    cap_live_graph:
      'Realtidsgraf för uppgifter, sessioner, verktygsanrop och underagenter',
    cap_jump_source:
      'Hoppa från valfri nod till dess källsession eller uppgift',
    cap_visibility_filter:
      'Strikt synlighetsfiltrering för privata sessioner och grenar',
    keyword_graph: 'graf',
    keyword_subagents: 'underagenter',
    keyword_lineage: 'härkomst',
    panel_graph: 'Agentgraf',
    panel_overview: 'Översikt för Agentgraf',
    panel_settings: 'Agentgraf',
    action_open_graph: 'Öppna i Agentgraf',
    action_open_source: 'Öppna källa',
    command_open_graph: 'Öppna Agentgraf',
    perm_sessions_read_reason:
      'Läs synliga sessioner, verktygsanrop och underagenter för att rita grafen.',
    perm_tasks_read_reason: 'Visa vilken uppgift som startade en session.',
    'setting_window-hours_label': 'Översiktsfönster (timmar)',
    'setting_window-hours_help':
      'Hur många timmars senaste sessioner som ingår i översikten (1 till 168).',
    'setting_max-sessions_label': 'Sessioner i översikten',
    'setting_max-sessions_help':
      'Max antal sessioner som visas i översiktsgrafen (1 till 100).',
    'setting_turns-per-session_label': 'Omgångar per session',
    'setting_turns-per-session_help':
      'Hur många senaste omgångar som visas per session (1 till 20).',
    'setting_color-by_label': 'Färgkoda efter',
    'setting_color-by_help':
      'Välj om noder färgkodas efter typ eller realtidsstatus.',
    'setting_color-by_type': 'Nodtyp',
    'setting_color-by_status': 'Realtidsstatus',
    kind_task: 'Uppgift',
    kind_session: 'Session',
    kind_turn: 'Omgång',
    kind_tool: 'Verktygsanrop',
    kind_subagent: 'Underagent',
    kind_more: 'Tidigare steg',
    status_running: 'Körs',
    status_waiting: 'Väntar',
    status_queued: 'I kö',
    status_done: 'Klar',
    status_failed: 'Misslyckades',
    status_cancelled: 'Avbruten',
    status_idle: 'Inaktiv',
    ui_empty: 'Ingen synlig agentaktivitet ännu.',
    ui_filter_all: 'Alla noder',
    ui_filter_active: 'Endast aktiva',
    ui_zoom_in: 'Zooma in',
    ui_zoom_out: 'Zooma ut',
    ui_node_count: '{{count}} noder',
    ui_earlier_steps: 'Tidigare steg: +{{count}}',
    ui_click_to_show: 'Klicka för att visa',
    state_truncated: 'Grafen har trunkerats (nodgräns: {{count}}).',
    help_collapsed:
      'Avslutade omgångar visas hopfällda. Expandera en nod för att granska dess steg.',
    error_no_permission: 'Grafen behöver behörighet att läsa agentsessioner.',
    error_no_task_permission: 'Grafen behöver behörighet att läsa uppgifter.',
    error_load_failed: 'Grafen kunde inte öppna källan. Försök igen.',
    error_source_unavailable: 'Källobjektet är inte tillgängligt.',
    aria_graph_region: 'Panel för Agentgraf',
    aria_graph_canvas: 'Diagram för Agentgraf',
    aria_toggle_active: 'Växla filter för aktiva noder',
    aria_toggle_color: 'Byt läge för nodfärgkodning',
    aria_zoom_in: 'Zooma in grafen',
    aria_zoom_out: 'Zooma ut grafen',
    aria_select_node: 'Granska noden {{label}}',
    aria_node_details: 'Detaljer för vald nod',
    aria_open_source: 'Öppna källobjekt',
    aria_settings_region: 'Inställningar för Agentgraf',
  },
  extAgentSessionInspector: {
    card_name: 'Inspektör',
    card_summary:
      'Sessionsstatistik och diagnostik med strikt maskering av hemligheter.',
    card_description:
      'Visar vad Rox registrerat för en agentsession: händelser grupperade efter omgång och steg, exakt felplats per händelse samt statistik per omgång för token, cache, svarstid, modelltid och verktygstid. Hemligheter döljs i gränssnittet och i exporter. Främmande sessioner förblir oåtkomliga.',
    help_overview:
      'Öppna Inspektör bredvid valfri agentsession du har åtkomst till. Växla mellan Händelser och Statistik, filtrera efter händelsetyp för att hitta fel eller exportera maskerad diagnostik i JSON.',
    listing_task:
      'Felsök problem och granska statistik per omgång för token och svarstider i en agentsession.',
    listing_example:
      'Filtrera en session med 3 omgångar på ”tool” för att hitta ett misslyckat anrop och se dess omgångs- och steghärkomst.',
    listing_first_run: 'Öppna Inspektör',
    cap_events_log:
      'Händelser grupperade per omgång och steg med typfilter och felhittare',
    cap_statistics:
      'Statistik per omgång: token, cacheträffandel, tid till första token, modell- och verktygstid',
    cap_redacted_export:
      'Flerlagersmaskering av hemligheter i gränssnitt och JSON-export för diagnostik',
    keyword_inspector: 'inspektör',
    keyword_diagnostics: 'diagnostik',
    keyword_statistics: 'statistik',
    panel_inspector: 'Inspektör',
    panel_settings: 'Inspektör',
    action_open_inspector: 'Öppna i Inspektör',
    action_export: 'Exportera diagnostik',
    action_locate_failure: 'Hitta fel',
    command_export_diagnostics: 'Exportera sessionsdiagnostik',
    tool_inspect_session_title: 'Granska sessionsdiagnostik',
    perm_sessions_read_reason:
      'Visa maskerade händelser och statistik för sessioner du redan kan öppna.',
    'setting_default-view_label': 'Standardflik',
    'setting_default-view_help':
      'Välj om Inspektör öppnas på Händelser eller Statistik.',
    'setting_extra-redaction-patterns_label': 'Extra maskeringsmönster',
    'setting_extra-redaction-patterns_help':
      'Tilläggsmönster med regex som tillämpas ovanpå värdens maskeringsregler; inbyggda regler kan inte stängas av.',
    view_events: 'Händelser',
    view_statistics: 'Statistik',
    filter_type: 'Filtrera efter typ',
    filter_failures_only: 'Endast fel',
    status_ok: 'OK',
    status_running: 'Körs',
    status_failed: 'Misslyckades',
    status_cancelled: 'Avbruten',
    ui_turn_step: 'Omgång {{turn}} · Steg {{step}}',
    ui_ancestry: 'Omgång {{turn}} / Steg {{step}}',
    ui_open_session_first:
      'Öppna en agentsession för att granska dess händelser och statistik.',
    ui_no_events:
      'Inga matchande händelser registrerade för den här sessionen.',
    col_turn: 'Omgång',
    col_steps: 'Steg',
    col_tokens: 'Token',
    col_cache: 'Cache',
    col_first_token: 'Första token',
    col_model_ms: 'Modell',
    col_tool_ms: 'Verktyg',
    col_errors: 'Fel',
    toast_export_ready:
      'Öppna Inspektör i en session för att hämta maskerad diagnostik i JSON.',
    redacted: '[dolt]',
    help_redaction:
      'Hemligheter, rubriker, råa verktygsargument och metadata döljs i vyn och i exporter.',
    error_no_access: 'Du har inte åtkomst till den här sessionen.',
    error_no_permission:
      'Inspektör behöver behörighet att läsa agentsessioner.',
    aria_inspector_region: 'Panel för sessionsinspektör',
    aria_settings_region: 'Inställningar för sessionsinspektör',
    aria_view_tabs: 'Vyer i Inspektör',
    aria_tab_events: 'Visa sessionshändelser',
    aria_tab_statistics: 'Visa sessionsstatistik',
    aria_locate_failure: 'Hoppa till första misslyckade händelsen',
    aria_export_diagnostics: 'Exportera maskerad diagnostik i JSON',
    aria_failures_only: 'Visa endast misslyckade händelser',
    aria_select_event:
      'Välj händelsen {{type}} i omgång {{turn}} steg {{step}}',
    aria_event_detail: 'Detaljer och härkomst för vald händelse',
    aria_stats_table: 'Sessionsstatistik per omgång',
  },
  extAgentTerminals: {
    card_name: 'Agentterminaler',
    card_summary: 'Följ agentens terminaler och ta kontrollen.',
    card_description:
      'Ger agenten terminaler som förblir öppna mellan verktygsanrop och visas som flikar bredvid sessionen. Du kan följa utdata, ta över kontrollen och stoppa kommandot. Andra profiler ser inte strömmen.',
    help_passwords: 'Låt aldrig agenten skriva lösenord. Skriv in dem själv.',
    listing_first_run: 'Öppna agentterminaler',
    panel_terminals: 'Agentterminaler',
    panel_settings: 'Inställningar för Agentterminaler',
    action_take_over: 'Ta kontroll',
    action_stop: 'Stoppa',
    adapter_terminal: 'PTY-körningsadapter för agentterminal',
    tool_open_title: 'Öppna terminal',
    tool_send_title: 'Skicka till terminal',
    tool_read_title: 'Läs terminalutdata',
    tool_signal_title: 'Skicka signal till terminal',
    tool_close_title: 'Stäng terminal',
    tool_list_title: 'Lista terminaler',
    perm_sessions_read_reason:
      'Koppla terminaler till den aktiva sessionen och dess ägarprofil.',
    perm_process_launch_reason: 'Starta ett skal på sessionens dator.',
    'setting_max-agent-terminals_label': 'Max antal öppna terminaler',
    'setting_max-read-bytes_label': 'Maximal läsbuffert (byte)',
    'setting_idle-silence-ms_label': 'Tystnadsintervall vid inaktivitet (ms)',
    'setting_timeout-ms_label': 'Väntetimeout för kommando (ms)',
    setting_cols_label: 'Terminalkolumner',
    setting_rows_label: 'Terminalrader',
    badge_agent_control: 'Agentkontroll',
    badge_user_control: 'Användarkontroll',
    label_terminal_output: 'Terminalutdata',
    state_no_terminals: 'Inga aktiva terminaler för den här sessionen.',
    toast_stopped: 'Terminalen stoppades.',
    error_taken_over: 'Du styr den här terminalen. Agenten kan bara läsa den.',
    error_limit: 'Terminalgränsen har nåtts. Stäng en först.',
    error_not_found: 'Terminalen hittades inte.',
  },
  extAgentTraces: {
    card_name: 'Agentspårning',
    card_summary:
      'Tidslinje över verktygsanrop, väntetider, fel och underagenter med rensning av hemligheter.',
    card_description:
      'Se var en agent lägger tiden i varje omgång: verktygsanrop, väntan på dig, fel och underagenter. Filtrera spann, hitta det längsta överlappande anropet, jämför omgångar och exportera maskerad OTLP JSON eller HTML.',
    help_overview:
      'Öppna Spårningspanelen i valfri synlig agentsession för att granska fassummor, hitta det långsammaste överlappande anropet och exportera rensade tidslinjer.',
    listing_task:
      'Granska hur en agentomgång fördelade tiden mellan verktyg, väntetider, fel och underagenter.',
    listing_example:
      'Hitta det långsammaste av tre överlappande verktygsanrop och exportera en maskerad spårningsögonblicksbild.',
    listing_first_run: 'Öppna Agentspårning',
    cap_waterfall:
      'Vattenfallsvy för omgångar med fasuppdelning och intervallunion',
    cap_slowest_call:
      'Automatisk markering av det längsta överlappande anropet',
    cap_redacted_export:
      'Rensning av hemligheter i gränssnitt, OTLP JSON och HTML-export',
    keyword_traces: 'spårning',
    keyword_waterfall: 'vattenfall',
    keyword_otlp: 'otlp',
    panel_trace: 'Spårning',
    panel_overview: 'Spårningar',
    panel_settings: 'Agentspårning',
    action_trace_session: 'Spåra den här sessionen',
    action_export_otlp: 'Exportera OTLP JSON',
    action_export_html: 'Exportera HTML-ögonblicksbild',
    command_open_traces: 'Öppna Agentspårning',
    tool_agent_traces_title: 'Granska agentspårningar',
    perm_sessions_read_reason:
      'Läs den maskerade loggprojektionen för sessioner du kan öppna för att bygga tidslinjen.',
    perm_network_connect_reason:
      'Valfritt: skicka maskerade OTLP-spårningar till en mottagarvärd du konfigurerar.',
    'setting_redaction-patterns_label': 'Extra maskeringsmönster',
    'setting_redaction-patterns_help':
      'Komma- eller radbrytningsseparerade regexmönster som läggs ovanpå de inbyggda hemlighetsreglerna.',
    'setting_export-includes-arguments_label':
      'Inkludera maskerade argument i exporter',
    'setting_export-includes-arguments_help':
      'Avstängt som standard. Även när detta är på ersätts alla upptäckta hemligheter med [redacted].',
    'setting_otlp-endpoint_label': 'OTLP/HTTP-slutpunkt för spårningar',
    'setting_otlp-endpoint_help':
      'Valfri mottagar-URL för automatisk export av avslutade omgångar.',
    'setting_auto-export_label': 'Exportera avslutade omgångar automatiskt',
    'setting_auto-export_help':
      'Avstängt som standard. Kräver den valfria behörigheten network.connect.',
    phase_waiting: 'Väntar på dig',
    phase_startup: 'Startar',
    phase_compaction: 'Komprimering',
    phase_tools: 'Verktyg',
    phase_subagents: 'Underagenter',
    phase_writing: 'Skriver',
    phase_thinking: 'Tänker',
    phase_model: 'Modell',
    filter_all: 'Alla',
    filter_tools: 'Verktyg',
    filter_subagents: 'Underagenter',
    filter_waits: 'Väntetider',
    filter_errors: 'Fel',
    label_slowest: 'Långsammaste anropet',
    ui_turn_label: 'Omgång #{{index}}',
    ui_compare_none: 'Ingen jämförelse',
    ui_compare_heading: 'Omgångsjämförelse',
    ui_filter_placeholder: 'Filtrera spann…',
    ui_open_session_first:
      'Öppna en agentsession för att granska dess spårning.',
    ui_no_turns: 'Inga registrerade omgångar för den här sessionen ännu.',
    ui_timing_unavailable:
      'Återuppspelad historik upptäcktes: tidsangivelser per spann kan vara ungefärliga.',
    help_redaction:
      'Gränssnittsvyer och exporter ersätter nycklar, token och lösenord med [redacted].',
    error_no_permission:
      'Agentspårning behöver behörighet att läsa agentsessioner.',
    error_no_turn: 'Den här sessionen har ingen sådan omgång.',
    error_export_blocked:
      'Automatisk export kräver den valfria behörigheten network.connect.',
    error_collector_failed: 'OTLP-mottagaren godtog inte spårningen.',
    aria_traces_region: 'Panel för Agentspårning',
    aria_overview_region: 'Översikt för Agentspårning',
    aria_settings_region: 'Inställningar för Agentspårning',
    aria_select_turn: 'Välj omgång',
    aria_compare_turn: 'Välj omgång att jämföra med',
    aria_filter_query: 'Filtrera spann efter text',
    aria_filter_kind: 'Filtrera spann efter kategori',
    aria_export_otlp: 'Exportera maskerad OTLP JSON',
    aria_export_html: 'Exportera maskerad HTML-ögonblicksbild',
  },
  extCatalogSources: {
    card_name: 'Katalogkällor',
    card_summary:
      'Importera signerade externa tilläggsindex till kön för kuratorutkast.',
    card_description:
      'Lägger till signerade tredjepartskällor för tilläggsindex åt kuratorer. Varje verifierad post läggs enbart till som utkast för kuratorgranskning – inget publiceras automatiskt eller kan installeras direkt. Om du inaktiverar tillägget fortsätter Rox Marketplace att fungera som vanligt.',
    help_overview:
      'Konfigurera varje käll-URL med dess fästa publika Ed25519-nyckel. Ogiltiga eller saknade signaturer avvisas innan något utkast skapas.',
    listing_first_run: 'Öppna kön för kuratorutkast',
    panel_settings: 'Katalogkällor',
    panel_drafts: 'Kuratorutkast (externa)',
    command_import: 'Importera signerat index till kuratorutkast',
    tool_read_title: 'Lista katalogkällor och utkast',
    perm_network_connect_reason:
      'Hämta den signerade indexfilen och dess separata Ed25519-signatur.',
    perm_profile_read_reason:
      'Läs konfigurerade externa katalogkällor och förberedda utkast.',
    perm_profile_write_reason:
      'Spara definitioner av externa katalogkällor och fästa publika nycklar.',
    perm_catalog_propose_reason:
      'Skicka in verifierade externa tilläggsposter som kuratorutkast utan att publicera eller installera dem.',
    setting_sources_label: 'Signerade indexkällor',
    setting_sources_help:
      'Lista med HTTPS-index-URL:er kopplade till fästa publika Ed25519-nycklar.',
    setting_max_bytes_label: 'Maximal indexstorlek (byte)',
    setting_timeout_label: 'Tidsgräns för hämtning (ms)',
    ui_draft_badge: 'Utkast (kuratorgranskning krävs)',
    ui_no_drafts: 'Inga externa indexutkast förberedda ännu',
    ui_source_hash: 'Innehållshash: {{hash}}',
    ui_import_requested: 'Import av signerat index har lagts i kuratorutkast',
    error_signature_invalid:
      'Indexsignaturen matchar inte den fästa nyckeln. Inget importerades.',
    error_signature_missing:
      'Indexet saknar separat signatur. Inget importerades.',
    error_not_curator: 'Endast en kurator kan importera ett externt index.',
    error_fetch_failed: 'Indexet kunde inte hämtas.',
    error_too_large: 'Indexet överskrider maximal tillåten storlek.',
    diag_no_network:
      'Nätverksbehörighet är inte beviljad; import av externa index är inaktiverad.',
    diag_invalid_source_url:
      'En eller flera konfigurerade käll-URL:er är inte giltiga HTTPS-slutpunkter.',
  },
  extChatStyling: {
    card_name: 'Konversationsstil',
    card_summary:
      'Återställbar stil för meddelanden, skrivfält och aktiviteter med Rox designtoken i ljust och mörkt tema.',
    card_description:
      'Erbjuder alternativa stilar för användarmeddelanden, skrivfältet, verktygsrader och arbetsindikatorer, helt byggda på Rox semantiska designtoken. Fungerar i både ljust och mörkt tema, bevarar utkast och fokus vid växling och återställer standardutseendet direkt när tillägget stängs av.',
    help_overview:
      'Animationer stängs av automatiskt när systemet begär minskad rörelse. Vid inaktivering återställs standardstilen utan kvarlämnade attribut.',
    listing_first_run: 'Förhandsgranska Konversationsstil',
    panel_style_preview: 'Förhandsgranskning av Konversationsstil',
    panel_settings: 'Konversationsstil',
    command_toggle_styling: 'Växla konversationsstil',
    'setting_user-bubbles_label': 'Bubblor för användarmeddelanden',
    setting_composer_label: 'Stil på skrivfältet',
    setting_composer_default: 'Standard',
    setting_composer_raised: 'Upphöjd',
    'setting_tool-rows_label': 'Rader för verktygsanrop',
    'setting_tool-rows_surface': 'Fylld yta',
    'setting_tool-rows_outline': 'Kontur',
    'setting_tool-rows_plain': 'Enkel',
    'setting_compact-work-rows_label': 'Kompakta arbetsrader',
    'setting_work-indicator_label': 'Arbetsindikator',
    'setting_work-indicator_rox': 'Standard',
    'setting_work-indicator_grid': 'Rutnät',
    'setting_work-indicator_dots': 'Punkter',
    'setting_label-shimmer_label': 'Skimmer på aktiva arbetsetiketter',
    'setting_code-chips_label': 'Inramade kodbrickor i löptext',
    ui_preview_user_msg: 'Förhandsgranskning av utkast',
    ui_preview_tool_row: 'Kör kontroll på arbetsytan',
    error_variant_invalid:
      'Ogiltig stilvariant avvisades; standardutseendet behölls.',
    diag_variant_unmounted:
      'Konversationsstil är aktiverat men ingen chattrot är för närvarande monterad.',
  },
  extComputerControl: {
    card_name: 'Datorstyrning',
    card_summary:
      'Låt en agent arbeta i ett enskilt fönster som du väljer på macOS eller Windows.',
    card_description:
      'Agenten kan bara se och styra det fönster du väljer. Lösenord, inloggningsskärmar, behörighetsdialoger och alla andra fönster förblir oåtkomliga. Om du återkallar åtkomsten stoppas inmatningen omedelbart.',
    tool_act_title: 'Styr valt fönster',
    adapter_desktop_title: 'Adapter för fönsterstyrning på skrivbordet',
    panel_settings: 'Datorstyrning',
    perm_computer_control_reason:
      'Observera och skicka klick eller tangenttryckningar enbart till det fönster du väljer.',
    perm_sessions_read_reason:
      'Bind fönstertilldelningar till den aktiva agentsessionen.',
    perm_process_launch_reason:
      'Starta det signerade Rox-hjälpprogrammet för skrivbord på macOS eller Windows.',
    setting_system_input_label:
      'Tillåt förfrågningar att använda systemets mus och tangentbord',
    setting_lease_label: 'Åtkomsten upphör efter (minuter)',
    setting_max_hold_label: 'Maximal tid för nedtryckt musknapp (ms)',
    setting_protected_apps_label:
      'Extra appar som agenten aldrig får röra (kommaseparerade)',
    setting_screenshot_edge_label: 'Maximal långsida för skärmbilder (px)',
    picker_title: 'Välj ett fönster åt agenten',
    picker_empty: 'Inget fönster kan delas just nu.',
    action_grant_window: 'Dela valt fönster',
    action_revoke: 'Återkalla åtkomst',
    action_stop: 'Stoppa datorstyrning',
    status_ready: 'Redo för fönsterval',
    error_protected_surface: 'Det här fönstret är skyddat och kan inte styras.',
    error_window_not_selected:
      'Agenten kan bara arbeta i det fönster du valde.',
    error_secure_field_focused:
      'Inmatningen pausas medan ett lösenordsfält är aktivt.',
    error_lease_revoked: 'Åtkomsten återkallades. Välj fönstret igen.',
    error_lease_expired: 'Åtkomsten löpte ut. Välj fönstret igen.',
    error_session_locked: 'Skärmen är låst. Datorstyrning är pausad.',
    error_helper_unavailable:
      'Hjälpprogrammet körs inte. Öppna tilläggets inställningar.',
    error_os_permission_missing:
      'Bevilja Hjälpmedel och Skärminspelning till Rox-hjälpprogrammet i systeminställningarna.',
    error_unsupported_platform:
      'Datorstyrning fungerar endast på macOS och Windows.',
    help_undo:
      'Inmatning som redan har skickats kan inte ångras. Kontrollera fönstret före nästa steg.',
  },
  extConnectionsManager: {
    card_name: 'Anslutningar',
    card_summary: 'Hantera kopplingar och externa MCP-servrar.',
    card_description:
      'En samlad sida för dina anslutna appar och anpassade MCP-servrar. Lägg till en server, testa den, slå på eller av den och ta bort den. En avstängd server ger inga verktyg till agenten.',
    help_overview:
      'Om du inaktiverar tillägget sparas dina MCP-servrar kvar under Inställningar. Tar du bort en server raderas dess OAuth-godkännande.',
    listing_first_run: 'Lägg till en MCP-server',
    page_connections_title: 'Anslutningar',
    action_add: 'Lägg till MCP-server',
    action_test: 'Testa anslutning',
    action_enable: 'Aktivera',
    action_disable: 'Inaktivera',
    action_remove: 'Ta bort',
    tool_probe_title: 'Testa anslutning till MCP-server',
    tool_invoke_title: 'Anropa hanterat MCP-verktyg',
    perm_connections_manage_reason:
      'Lista, lägg till, aktivera, inaktivera, testa och ta bort dina MCP-servrar.',
    perm_sessions_read_reason:
      'Uppdatera anslutningsstatus för öppna sessioner.',
    perm_network_connect_reason:
      'Kontrollera sparade servrar som godkänns av adresskyddet och organisationens tillåtelselista.',
    setting_allowed_hosts_label: 'Tillåtna servervärdar',
    setting_allowed_hosts_help:
      'Kommaseparerade värdmönster (t.ex. mcp.example.com, *.example.com). Om fältet är tomt används enbart Rox adresskydd.',
    setting_confirm_before_enable_label: 'Bekräfta innan en server aktiveras',
    form_name_label: 'Servernamn',
    form_url_label: 'Server-URL',
    status_enabled: 'Aktiverad',
    status_disabled: 'Inaktiverad',
    test_ok: 'Ansluten. Verktyg: {{count}}',
    test_failed: 'Kunde inte ansluta: {{reason}}',
    ui_empty: 'Inga anpassade MCP-servrar tillagda ännu.',
    ui_server_added: 'Lade till servern {{name}}.',
    error_host_not_allowed: 'Din organisation tillåter inte den här adressen.',
    error_name_taken: 'Det finns redan en server med det här namnet.',
    error_conflict: 'Listan har ändrats. Granska den och försök igen.',
    error_invalid_draft: 'Kontrollera servernamn, URL och rubriker.',
    confirm_enable:
      'Den här servern kommer att ta emot förfrågningar från dina agenter. Vill du slå på den?',
    diag_missing_permission:
      'Bevilja behörigheten connections.manage för att hantera MCP-servrar.',
  },
  extConnectorDingtalk: {
    card_name: 'DingTalk-arbetsdata',
    card_summary: 'Läs ditt DingTalk-schema från Rox via dws.',
    card_description:
      'Anslut det DingTalk-konto som dws använder på din dator. Agenten läser det schema ditt konto kan se. En nekad auktorisering stoppar åtgärden: Rox försöker inte igen och startar ingen ny inloggning. Rox installerar inte dws.',
    tool_run_title: 'Läs DingTalk-schema',
    adapter_cli_title: 'Leverantörsadapter för dws',
    setting_bin_dir_label: 'Mapp med dws',
    setting_allow_changes_label: 'Tillåt ändringar',
    setting_timeout_label: 'Tidsgräns för kommando (ms)',
    help_admin:
      'Din organisations administratör måste tillåta CLI-åtkomst i DingTalks utvecklarkonsol.',
    detail_connected_as: 'Inloggad som {{name}}, {{corp}}',
    account_title: 'DingTalk-konto',
    status_connected: 'Ansluten',
    status_disconnected: 'Inte ansluten',
    status_checking: 'Kontrollerar',
    status_unavailable: 'Otillgänglig',
    action_connect: 'Anslut DingTalk',
    action_sign_out: 'Logga ut',
    action_retry: 'Försök igen',
    action_cancel: 'Avbryt',
    action_open: 'Öppna auktoriseringssida',
    sign_out_body:
      'Detta loggar även ut CLI:t i din egen terminal på den datorn.',
    perm_launch: 'Kör leverantörs-CLI:t dws på vald dator.',
    perm_read: 'Läs data som ditt konto har tillgång till.',
    perm_write: 'Ändra data efter att du tillåter det.',
    perm_connect: 'Logga in och ut kontot.',
    help_shared:
      'CLI:t sparar en inloggning per dator. Rox och din terminal delar på den.',
    help_disable:
      'Om du stänger av tillägget tas dess verktyg, guide och kontodel bort. Dina Rox-dokument och sessioner finns kvar.',
    error_cli_missing:
      'dws är inte installerat på den här datorn. Rox installerar det inte. Installera det själv eller ange mappen i inställningarna.',
    error_cli_not_executable:
      'dws hittades men kan inte köras. Kontrollera filbehörigheterna.',
    error_platform: 'DingTalk stöds inte på den här datorplattformen.',
    error_no_runtime: 'Välj en dator för det här tillägget först.',
    error_signed_out:
      'DingTalk är inte anslutet. Anslut det på tilläggets sida.',
    error_unverified:
      'Inloggningen till DingTalk kunde inte bekräftas. Försök igen.',
    error_auth_denied:
      'Auktoriseringen nekades. Inget skrevs och ingen ny inloggning startades.',
    error_change_not_allowed:
      'Den här åtgärden ändrar data. Ändringar är inte tillåtna för det här tillägget.',
    error_command_failed: 'Kommandot misslyckades.',
    error_timeout: 'Kommandot slutfördes inte i tid.',
    error_output_too_large: 'Kommandot returnerade mer än 1 MiB.',
    error_revoked: 'Åtkomsten återkallades. Kommandot kördes inte.',
  },
  extConnectorFeishu: {
    card_name: 'Feishu / Lark-dokument',
    card_summary: 'Läs och redigera Feishu-dokument från Rox via lark-cli.',
    card_description:
      'Anslut det Feishu- eller Lark-konto som lark-cli redan använder på din dator. Agenten öppnar dokument du har åtkomst till och redigerar dem först efter att du tillåtit ändringar. Rox installerar inte lark-cli.',
    tool_run_title: 'Kör Feishu-dokumentåtgärd',
    adapter_cli_title: 'Leverantörsadapter för lark-cli',
    setting_bin_dir_label: 'Mapp med lark-cli',
    setting_allow_changes_label: 'Tillåt ändringar',
    setting_timeout_label: 'Tidsgräns för kommando (ms)',
    settings_link_app: 'Koppla app',
    error_no_app:
      'Ingen Feishu-app är kopplad i lark-cli. Koppla en app först.',
    confirm_replace_app:
      'Att koppla en annan app ersätter den nuvarande konfigurationen och inloggningarna i lark-cli.',
    account_title: 'Feishu-konto',
    status_connected: 'Ansluten',
    status_disconnected: 'Inte ansluten',
    status_checking: 'Kontrollerar',
    status_unavailable: 'Otillgänglig',
    action_connect: 'Anslut Feishu',
    action_sign_out: 'Logga ut',
    action_retry: 'Försök igen',
    action_cancel: 'Avbryt',
    action_open: 'Öppna auktoriseringssida',
    sign_out_body:
      'Detta loggar även ut CLI:t i din egen terminal på den datorn.',
    perm_launch: 'Kör leverantörs-CLI:t lark-cli på vald dator.',
    perm_read: 'Läs data som ditt konto har tillgång till.',
    perm_write: 'Ändra data efter att du tillåter det.',
    perm_connect: 'Logga in och ut kontot.',
    help_shared:
      'CLI:t sparar en inloggning per dator. Rox och din terminal delar på den.',
    help_disable:
      'Om du stänger av tillägget tas dess verktyg, guide och kontodel bort. Dina Rox-dokument och sessioner finns kvar.',
    error_cli_missing:
      'lark-cli är inte installerat på den här datorn. Rox installerar det inte. Installera det själv eller ange mappen i inställningarna.',
    error_cli_not_executable:
      'lark-cli hittades men kan inte köras. Kontrollera filbehörigheterna.',
    error_platform: 'Feishu stöds inte på den här datorplattformen.',
    error_no_runtime: 'Välj en dator för det här tillägget först.',
    error_signed_out: 'Feishu är inte anslutet. Anslut det på tilläggets sida.',
    error_unverified:
      'Inloggningen till Feishu kunde inte bekräftas. Försök igen.',
    error_auth_denied:
      'Auktoriseringen nekades. Inget skrevs och ingen ny inloggning startades.',
    error_change_not_allowed:
      'Den här åtgärden ändrar data. Ändringar är inte tillåtna för det här tillägget.',
    error_command_failed: 'Kommandot misslyckades.',
    error_timeout: 'Kommandot slutfördes inte i tid.',
    error_output_too_large: 'Kommandot returnerade mer än 1 MiB.',
    error_revoked: 'Åtkomsten återkallades. Kommandot kördes inte.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary: 'Se ditt Tencent Meeting-schema i Rox via tmeet.',
    card_description:
      'Anslut det Tencent Meeting-konto som tmeet använder på din dator. Agenten listar dagens möten i din tidszon. För att ändra ett möte krävs ditt separata tillstånd. Rox installerar inte tmeet.',
    tool_run_title: 'Lista eller uppdatera Tencent Meeting-schema',
    adapter_cli_title: 'Leverantörsadapter för tmeet',
    setting_bin_dir_label: 'Mapp med tmeet',
    setting_allow_changes_label: 'Tillåt ändringar',
    setting_timeout_label: 'Tidsgräns för kommando (ms)',
    setting_time_zone_label: 'Tidszon för möteslistor',
    detail_connected_as: 'Inloggad som {{name}}',
    help_tz: 'Tider visas i den tidszon som gäller för din Rox-profil.',
    account_title: 'Tencent Meeting-konto',
    status_connected: 'Ansluten',
    status_disconnected: 'Inte ansluten',
    status_checking: 'Kontrollerar',
    status_unavailable: 'Otillgänglig',
    action_connect: 'Anslut Tencent Meeting',
    action_sign_out: 'Logga ut',
    action_retry: 'Försök igen',
    action_cancel: 'Avbryt',
    action_open: 'Öppna auktoriseringssida',
    sign_out_body:
      'Detta loggar även ut CLI:t i din egen terminal på den datorn.',
    perm_launch: 'Kör leverantörs-CLI:t tmeet på vald dator.',
    perm_read: 'Läs data som ditt konto har tillgång till.',
    perm_write: 'Ändra data efter att du tillåter det.',
    perm_connect: 'Logga in och ut kontot.',
    help_shared:
      'CLI:t sparar en inloggning per dator. Rox och din terminal delar på den.',
    help_disable:
      'Om du stänger av tillägget tas dess verktyg, guide och kontodel bort. Dina Rox-dokument och sessioner finns kvar.',
    error_cli_missing:
      'tmeet är inte installerat på den här datorn. Rox installerar det inte. Installera det själv eller ange mappen i inställningarna.',
    error_cli_not_executable:
      'tmeet hittades men kan inte köras. Kontrollera filbehörigheterna.',
    error_platform: 'Tencent Meeting stöds inte på den här datorplattformen.',
    error_no_runtime: 'Välj en dator för det här tillägget först.',
    error_signed_out:
      'Tencent Meeting är inte anslutet. Anslut det på tilläggets sida.',
    error_unverified:
      'Inloggningen till Tencent Meeting kunde inte bekräftas. Försök igen.',
    error_auth_denied:
      'Auktoriseringen nekades. Inget skrevs och ingen ny inloggning startades.',
    error_change_not_allowed:
      'Den här åtgärden ändrar data. Ändringar är inte tillåtna för det här tillägget.',
    error_command_failed: 'Kommandot misslyckades.',
    error_timeout: 'Kommandot slutfördes inte i tid.',
    error_output_too_large: 'Kommandot returnerade mer än 1 MiB.',
    error_revoked: 'Åtkomsten återkallades. Kommandot kördes inte.',
  },
  extConnectorWecom: {
    card_name: 'WeCom-katalog',
    card_summary: 'Hitta kollegor i WeCom-katalogen från Rox via wecom-cli.',
    card_description:
      'Anslut den WeCom-bot som wecom-cli använder på din dator. Agenten söker i katalogen efter namn och visar personens avdelning och titel. Rox installerar inte wecom-cli.',
    tool_run_title: 'Sök i WeCom-katalogen',
    adapter_cli_title: 'Leverantörsadapter för wecom-cli',
    setting_bin_dir_label: 'Mapp med wecom-cli',
    setting_allow_changes_label: 'Tillåt ändringar',
    setting_timeout_label: 'Tidsgräns för kommando (ms)',
    help_no_revoke:
      'wecom-cli kan inte återkalla sin auktorisering. Om du kopplar från blockeras alla kommandon i Rox omedelbart. CLI-inloggningen på datorn ligger kvar tills du tar bort den själv.',
    action_disconnect: 'Koppla från',
    action_change_bot: 'Byt bot',
    account_title: 'WeCom-konto',
    status_connected: 'Ansluten',
    status_disconnected: 'Inte ansluten',
    status_checking: 'Kontrollerar',
    status_unavailable: 'Otillgänglig',
    action_connect: 'Anslut WeCom',
    action_sign_out: 'Logga ut',
    action_retry: 'Försök igen',
    action_cancel: 'Avbryt',
    action_open: 'Öppna auktoriseringssida',
    sign_out_body:
      'Detta loggar även ut CLI:t i din egen terminal på den datorn.',
    perm_launch: 'Kör leverantörs-CLI:t wecom-cli på vald dator.',
    perm_read: 'Läs data som ditt konto har tillgång till.',
    perm_write: 'Ändra data efter att du tillåter det.',
    perm_connect: 'Anslut och koppla från WeCom-kontot.',
    help_shared:
      'CLI:t sparar en inloggning per dator. Rox och din terminal delar på den.',
    help_disable:
      'Om du stänger av tillägget tas dess verktyg, guide och kontodel bort. Dina Rox-dokument och sessioner finns kvar.',
    error_cli_missing:
      'wecom-cli är inte installerat på den här datorn. Rox installerar det inte. Installera det själv eller ange mappen i inställningarna.',
    error_cli_not_executable:
      'wecom-cli hittades men kan inte köras. Kontrollera filbehörigheterna.',
    error_platform: 'WeCom stöds inte på den här datorplattformen.',
    error_no_runtime: 'Välj en dator för det här tillägget först.',
    error_signed_out: 'WeCom är inte anslutet. Anslut det på tilläggets sida.',
    error_unverified:
      'Inloggningen till WeCom kunde inte bekräftas. Försök igen.',
    error_auth_denied:
      'Auktoriseringen nekades. Inget skrevs och ingen ny inloggning startades.',
    error_change_not_allowed:
      'Den här åtgärden ändrar data. Ändringar är inte tillåtna för det här tillägget.',
    error_command_failed: 'Kommandot misslyckades.',
    error_timeout: 'Kommandot slutfördes inte i tid.',
    error_output_too_large: 'Kommandot returnerade mer än 1 MiB.',
    error_revoked: 'Åtkomsten återkallades. Kommandot kördes inte.',
  },
  extControlPackage: {
    card_name: 'Kontrollpaket för acceptanstest',
    card_summary:
      'Testpaket med ett kommando, en sidopanel och en händelsehanterare för att verifiera värdens utbyggbarhet.',
    card_description:
      'Ansluter via standardversionen av Rox Extension SDK utan några specialfall i värden. Uteslutet från de 50 kurerade kataloganpassningarna.',
    listing_task:
      'Verifiera registrering av kommando, panel och händelser, behörighetskontroller och ren nedkoppling.',
    listing_example:
      'Kör kontrollping-kommandot, inspektera sidopanelen, leverera en händelse två gånger och inaktivera paketet.',
    listing_first_run: 'Kör kontrollping',
    cap_command: 'Registrerar en åtgärd i kommandopaletten',
    cap_panel: 'Visar en sidopanel på dokument och uppgifter',
    cap_event: 'Hanterar object.opened och notification.received idempotent',
    command_ping: 'Kontroll: kör ping-kontroll',
    command_ping_keyword: 'kontroll ping acceptans',
    panel_title: 'Status för kontrollpaket',
    panel_no_target: 'Inget aktivt objekt',
    panel_target_label: 'Mål',
    panel_ping_count_label: 'Slutförda pingar',
    panel_last_marker_label: 'Senaste markör',
    panel_event_count_label: 'Unika händelser',
    panel_none: 'Ingen',
    perm_tasks_read_reason:
      'Läser en avgränsad uppgiftslista under kontrollping-kommandot för att verifiera värdens behörighetskontroll.',
    setting_marker_prefix_label: 'Markörprefix',
    setting_marker_prefix_help:
      'Prefix som skrivs till pingmarkören i tilläggets lagring.',
    toast_ping_done: 'Kontrollping {{marker}} ({{count}} uppgifter)',
    diag_not_active: 'Kontrollpaketet är inte aktivt.',
    diag_permission_missing:
      'Nödvändig behörighet tasks.read har inte beviljats.',
  },
  extConversationGroups: {
    card_name: 'Konversationsgrupper',
    card_summary:
      'Sortera och gruppera konversationer i hopfällbara sektioner med behörighetskontrollerade massåtgärder.',
    card_description:
      'Organiserar konversationer med manuell ordning, sorteringslägen och hopfällbara sektioner. Kör massåtgärder för markerade konversationer med behörighetskontroll per objekt och rapporterar delresultat. Ordningen sparas mellan omstarter per profil.',
    help_overview:
      'Byt sorteringsordning till Manuell för att dra konversationer i egen ordning, eller markera flera konversationer för massåtgärder.',
    listing_first_run: 'Öppna Konversationsgrupper',
    panel_groups: 'Konversationsgrupper',
    panel_settings: 'Konversationsgrupper',
    action_bulk: 'Massåtgärd för konversationer',
    command_collapse_all: 'Fäll ihop alla konversationssektioner',
    perm_sessions_read_reason:
      'Lista konversationer du kan öppna för att sortera och gruppera dem.',
    perm_sessions_write_reason:
      'Arkivera, återställ eller markera valda konversationer där du har behörighet.',
    perm_profile_read_reason:
      'Avgränsa sparad ordning, egna grupper och hopfällda sektioner till den aktiva profilen.',
    'setting_sort-mode_label': 'Sorteringsordning',
    'setting_sort-mode_manual': 'Manuell',
    'setting_sort-mode_recent': 'Senaste',
    'setting_sort-mode_waiting': 'Väntat längst',
    'setting_sort-mode_created': 'Skapelsedatum',
    'setting_group-by_label': 'Gruppera efter',
    'setting_group-by_none': 'Ingen',
    'setting_group-by_status': 'Status',
    'setting_group-by_type': 'Typ',
    'setting_group-by_custom': 'Egna grupper',
    'setting_confirm-bulk_label': 'Fråga innan massåtgärder körs',
    ui_result_partial:
      '{{done}} klara, {{refused}} nekade, {{unchanged}} oförändrade',
    ui_ungrouped: 'Ogrupperade',
    ui_empty: 'Inga konversationer i den här sektionen',
    error_no_permission: 'Du kan inte ändra den här konversationen.',
    error_order_not_saved: 'Kunde inte spara konversationsordningen.',
    diag_missing_sessions_read:
      'Konversationsgrupper kräver sessions.read för att lista konversationer.',
    diag_missing_sessions_write:
      'Massåtgärder är inte tillgängliga eftersom sessions.write har återkallats.',
  },
  extConversationTitles: {
    card_name: 'Konversationsföljande titlar',
    card_summary:
      'Uppdatera automatiska titlar vid ämnesbyte samtidigt som manuella titlar bevaras.',
    card_description:
      'När ämnet i en konversation ändras uppdateras den automatiska titeln utifrån dina prompter via model.call och sessions.rename. En lämplig titel behålls ordagrant och en manuellt redigerad titel skrivs aldrig över.',
    help_overview:
      'Om du inaktiverar tillägget behålls alla nuvarande titlar intakta och den inbyggda namngivningen från första meddelandet fortsätter gälla. Använd ”Behåll den här titeln” för att låsa valfri titel mot automatiska uppdateringar.',
    listing_first_run: 'Uppdatera konversationstiteln nu',
    command_refresh_title: 'Uppdatera titel nu',
    keyword_title: 'titel',
    keyword_rename: 'byt namn',
    action_pin_title: 'Behåll den här titeln',
    panel_settings: 'Konversationsföljande titlar',
    perm_sessions_read_reason:
      'Läs dina promptmeddelanden för att avgöra om titeln bör uppdateras.',
    perm_sessions_write_reason:
      'Byt namn på konversationer vars titel genererades automatiskt.',
    perm_model_call_reason:
      'Be en snabb modell om en koncis titel när ämnet byts.',
    'setting_target-words_label': 'Mållängd för titel (ord)',
    'setting_target-words_help':
      'Målantal ord för titlar utan CJK-tecken, från 1 till 20.',
    'setting_target-cjk-characters_label': 'Mållängd för titel (CJK-tecken)',
    'setting_target-cjk-characters_help':
      'Målantal tecken för CJK-titlar, från 2 till 40.',
    'setting_max-input-bytes_label': 'Maximal promptindata (byte)',
    'setting_max-input-bytes_help':
      'Konversationer som överstiger den här JSON-bytegränsen hoppas över utan avkortning.',
    'setting_max-output-tokens_label': 'Max antal utdatatoken',
    'setting_max-output-tokens_help':
      'Tokentak för titelmodellens svar, från 8 till 128.',
    'setting_timeout-ms_label': 'Modelltimeout (ms)',
    'setting_timeout-ms_help':
      'Maximal väntetid för ett titelgenereringsanrop, från 1000 till 60000 ms.',
    setting_scope_label: 'Var titlar uppdateras',
    setting_scope_help:
      'Välj enbart klassiska chattar eller både klassiska chattar och agentsessioner.',
    setting_scope_classic: 'Endast klassiska AI-chattar',
    setting_scope_all: 'Klassiska AI-chattar och agentsessioner',
    'setting_min-prompts-before-retitle_label':
      'Minsta antal prompter före automatisk uppdatering',
    'setting_min-prompts-before-retitle_help':
      'Antal användarprompter som krävs innan automatiska kontroller av ämnesbyte körs.',
    ui_pinned_badge: 'Titel låst (manuell)',
    ui_generated_badge: 'Titel automatisk',
    ui_title_updated: 'Uppdaterade titeln till ”{{title}}”',
    ui_title_unchanged: 'Nuvarande titel matchar fortfarande ämnet.',
    ui_title_pinned_toast: 'Titeln är låst mot automatiska uppdateringar.',
    ui_diag_ok: 'Konversationsföljande titlar fungerar som det ska.',
    error_title_pinned:
      'Den här titeln har redigerats manuellt och skrivs aldrig över automatiskt.',
    error_input_too_large:
      'Prompterna överskrider bytegränsen. Titeln förblir oförändrad.',
    error_not_admitted:
      'Automatiska titlar är pausade: AI-användningskvoten är nådd.',
    error_empty_title: 'Modellen returnerade en tom eller ogiltig titel.',
    error_permission_denied:
      'Nödvändiga behörigheter (sessions.read, sessions.write, model.call) saknas.',
    error_invalid_settings:
      'Inställningarna för titelgenerering ligger utanför tillåtna gränser.',
  },
  extDeepseekChatImport: {
    card_name: 'Import av DeepSeek-chattar',
    card_summary:
      'Ladda upp en DeepSeek-export i ZIP-format till en arbetsyta du väljer.',
    card_description:
      'Importera chattar som du exporterat från DeepSeeks webbplats. Varje konversation blir en Rox-chatt med ursprunglig titel, frågor, resonemang, länkar och svar. Om du importerar samma arkiv igen skapas inga dubbletter.',
    help_overview:
      'Om du inaktiverar tillägget sparas de importerade chattarna kvar.',
    listing_first_run: 'Importera DeepSeek-chattar',
    command_open_import: 'Importera DeepSeek-chattar',
    panel_import_title: 'Importera DeepSeek-chattar',
    page_settings_title: 'Import av DeepSeek-chattar',
    tool_import_status_title: 'Status för DeepSeek-import',
    perm_files_read_reason: 'Läs det ZIP-exportarkiv du väljer.',
    perm_documents_write_reason:
      'Skapa en chatt för varje importerad konversation i arbetsytan du väljer.',
    setting_max_sessions_label: 'Max antal konversationer per import',
    setting_max_upload_bytes_label: 'Maximal arkivstorlek (byte)',
    setting_max_entry_bytes_label: 'Maximal poststorlek (byte)',
    setting_max_zip_entries_label: 'Max antal ZIP-poster',
    setting_max_title_chars_label: 'Maximal längd på chattitel',
    dialog_file: 'Exportfil',
    dialog_target: 'Arbetsyta',
    dialog_import: 'Importera',
    dialog_progress: 'Importerar {{done}}/{{total}}',
    dialog_result:
      'Importerade {{imported}}. Redan importerade: {{existing}}. Överhoppade: {{skipped}}.',
    error_too_large: 'Arkivet överskrider storleksgränsen.',
    error_unsafe_path:
      'Arkivet innehåller en filsökväg utanför arkivet. Inget importerades.',
    error_unreadable_archive: 'Filen är inte ett läsbart ZIP-arkiv.',
    error_missing_manifest: 'Arkivet saknar manifest.json.',
    error_missing_index: 'Arkivet saknar chat_session_index.json.',
    error_unsupported_version: 'Den här exportversionen stöds inte.',
    error_no_conversations: 'Exporten innehåller inga konversationer.',
    error_target_not_found: 'Den valda arbetsytan finns inte längre.',
    error_busy: 'En annan import pågår redan.',
    error_cancelled: 'Importen avbröts.',
  },
  extExternalTaskboard: {
    card_name: 'Extern uppgiftstavla',
    card_summary:
      'Ärenden från GitHub, GitLab, Gitea, Linear och Jira i ett projekt som lista och kanbantavla.',
    card_description:
      'Koppla en extern ärendehanterare till ett projekt och visa dess ärenden i list- eller kanbanvy med sidindelning, cachelagring och synkroniseringsstatus. Om du byter anslutet konto rensas alla gamla cachelagrade rader omedelbart. Skrivskyddad i v0.1.',
    help_overview:
      'Den här versionen läser externa ärenden utan att ändra dem. Kontobyte rensar cachelagrade data från det tidigare kontot.',
    listing_first_run: 'Öppna extern uppgiftstavla',
    panel_board: 'Externa uppgifter',
    panel_settings: 'Extern uppgiftstavla',
    action_link_source: 'Koppla extern ärendehanterare',
    command_refresh: 'Uppdatera extern uppgiftstavla',
    keyword_taskboard: 'uppgiftstavla',
    keyword_kanban: 'kanban',
    tool_list_title: 'Lista cachelagrade externa ärenden',
    adapter_source_title: 'HTTP-adapter för extern ärendehanterare',
    perm_tasks_read_reason:
      'Läs metadata för projektuppgifter för att koppla en extern ärendehanterare.',
    perm_sessions_read_reason:
      'Tillhandahåll cachelagrade externa uppgifter till agentsessioner i projektet.',
    perm_connections_use_reason:
      'Läs externa ärenden med hjälp av den anslutning du valt.',
    perm_network_connect_reason:
      'Anropa officiella API:er för godkända värdar (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Ärendehanterare',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'GitHub-arkiv (owner/repo)',
    'setting_gitlab-project_label': 'GitLab-projekt (host/group/project)',
    'setting_gitea-repo_label': 'Gitea-arkiv (host/owner/repo)',
    'setting_linear-team-key_label': 'Teamnyckel i Linear',
    'setting_jira-base-url_label':
      'Jira-webbplatsens URL (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Projektnyckel i Jira',
    'setting_default-layout_label': 'Standardlayout',
    layout_list: 'Lista',
    layout_board: 'Kanbantavla',
    'setting_cache-ttl-minutes_label': 'Cache-TTL (minuter)',
    'setting_max-pages-per-sync_label': 'Max antal sidor per synkronisering',
    category_backlog: 'Backlog',
    category_todo: 'Att göra',
    category_in_progress: 'Pågår',
    category_in_review: 'Under granskning',
    category_done: 'Klar',
    status_idle: 'Inaktiv',
    status_syncing: 'Synkroniserar sida {{page}}',
    status_ok: 'Synkroniserad ({{count}} ärenden, {{pages}} sidor)',
    status_partial: 'Delvis synkroniserad ({{count}} ärenden)',
    status_stale: 'Visar cachelagrade data (inaktuella)',
    status_error: 'Synkroniseringen misslyckades',
    error_AUTH_REQUIRED: 'Anslut kontot för ärendehanteraren igen.',
    error_HOST_NOT_GRANTED: 'Åtkomst till den här värden har inte beviljats.',
    error_RATE_LIMITED:
      'Ärendehanterarens hastighetsgräns är nådd. Försök igen om {{seconds}} s.',
    error_PAGINATION_LOOP:
      'Ärendehanteraren upprepade en sidmarkör. Inläsningen stoppades.',
    error_JIRA_URL_INVALID:
      'Jira-URL måste vara en HTTPS-adress på atlassian.net.',
    error_permission_denied:
      'Tillägget saknar behörighet för åtkomst till uppgifter.',
    ui_empty: 'Inga cachelagrade externa ärenden ännu.',
  },
  extGitWorktrees: {
    card_name: 'Git-worktrees',
    card_summary: 'Skapa och växla Git-worktrees direkt från en session.',
    card_description:
      'Be om att arbeta i en ny gren. Agenten skapar en separat Git-worktree, fortsätter där och kan återgå till ursprungskopian. Din nuvarande utcheckning förblir orörd.',
    help_overview:
      'Om du inaktiverar tillägget tas verktygen bort. Befintliga worktrees och grenar finns kvar.',
    panel_settings: 'Inställningar för Git-worktrees',
    adapter_worktree: 'Delad körningsadapter för Git-worktree',
    tool_enter_title: 'Gå in i Git-worktree',
    tool_exit_title: 'Lämna Git-worktree',
    card_worktree_result: 'Status för Git-worktree',
    badge_worktree_created: 'Worktree skapad',
    badge_worktree_entered: 'Worktree öppnad',
    label_path: 'Sökväg',
    label_branch: 'Gren',
    label_base_commit: 'Bas-commit',
    perm_sessions_read_reason: 'Läs sessionens arkivrot och worktree-status.',
    perm_sessions_write_reason:
      'Flytta den här sessionen in i worktreen och tillbaka.',
    perm_process_launch_reason:
      'Kör Git på din dator för att skapa och lista worktrees.',
    perm_files_write_reason:
      'Skriver den nya utcheckningen under .agents/worktrees i arkivet.',
    setting_directory_label: 'Worktree-mapp i arkivet',
    'setting_name-prefix_label': 'Prefix för genererade namn',
    'setting_retain-on-archive_label':
      'Behåll worktrees när en session arkiveras',
    'setting_timeout-ms_label': 'Tidsgräns för Git-kommando (ms)',
    'setting_max-output-bytes_label': 'Maximal utdata från Git (byte)',
    error_already_exists:
      'Det finns redan en gren eller mapp med det här namnet. Välj ett annat namn eller gå in i den befintliga worktreen.',
    error_not_found: 'Det finns ingen worktree med det här namnet i arkivet.',
    error_not_entered: 'Den här sessionen befinner sig inte i en worktree.',
    error_invalid_argument:
      'Namnet på worktreen eller startrevisionen är ogiltigt.',
    error_command_failed:
      'Git rapporterade ett fel. Grenen och mappen som skapats hittills behålls.',
    error_timeout:
      'Git blev inte klart i tid. Kontrollera arkivet innan du försöker igen.',
    error_executor_unavailable:
      'Den här sessionen har ingen ansluten dator. Parkoppla en dator under Inställningar för att använda worktrees.',
  },
  extGithubAgent: {
    card_name: 'GitHub för agenter',
    card_summary:
      'Anslut tillåtna arkiv, välj ett ärende eller en pull request och lämna över dess kontext till en agent.',
    card_description:
      'Visar ärenden och pull requests från de arkiv du tillåter. Välj ett i meddelanderutan eller bifoga ett markerat diff-avsnitt i en agentsession. Om du återkallar ett arkiv rensas det direkt ur sökning och cache.',
    help_overview:
      'Tillåt minst ett arkiv i inställningarna. Cachelagrade ärenden och pull requests synkroniseras var 15:e minut och begränsas alltid till listan med tillåtna arkiv.',
    listing_first_run: 'Öppna GitHub-objekt',
    panel_items: 'GitHub',
    panel_settings: 'GitHub för agenter',
    action_attach_selection: 'Bifoga diff-avsnitt',
    command_pick_item: 'Välj GitHub-ärende eller pull request',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Lista GitHub-ärenden och pull requests',
    tool_get_item_title: 'Öppna GitHub-ärende eller pull request',
    tool_send_diff_title: 'Skicka diff-avsnitt till agent',
    perm_sessions_read_reason:
      'Läs den aktiva agentsessionen för att koppla ärenden och pull requests.',
    perm_sessions_start_reason:
      'Starta en agentkörning med valt ärende, pull request eller diff-avsnitt.',
    perm_connections_use_reason:
      'Läs ärenden och pull requests via ditt kopplade GitHub-konto.',
    perm_network_connect_reason: 'Anropa GitHubs REST API på api.github.com.',
    'setting_allowed-repos_label': 'Tillåtna arkiv',
    'setting_allowed-repos_help':
      'Uttrycklig lista med poster på formen owner/repo. En tom lista synkroniserar inget.',
    'setting_sync-issues_label': 'Synkronisera ärenden',
    'setting_sync-pull-requests_label': 'Synkronisera pull requests',
    'setting_max-diff-lines_label': 'Max antal rader i diff-avsnitt',
    'setting_max-diff-lines_help':
      'Max antal rader som inkluderas i ett bifogat diff-avsnitt (20 till 500).',
    ui_empty_allowlist:
      'Inga arkiv är tillåtna ännu. Lägg till ett arkiv i inställningarna.',
    ui_empty_items:
      'Inga cachelagrade ärenden eller pull requests för de tillåtna arkiven.',
    ui_revoke_repo: 'Återkalla arkiv',
    ui_send_to_agent: 'Skicka till agent',
    ui_refresh: 'Uppdatera',
    ui_diff_attached:
      'Bifogade {{file}}:{{start}}-{{end}} från {{repo}}#{{number}}',
    error_github_not_linked:
      'Anslut ditt GitHub-konto under Inställningar först.',
    error_repository_not_allowed:
      'Det här arkivet finns inte i listan med tillåtna arkiv.',
    error_rate_limited:
      'GitHubs hastighetsgräns är nådd. Synkroniseringen återupptas automatiskt.',
    error_permission_denied:
      'Tillägget saknar behörighet för den här åtgärden.',
    diag_no_repos_allowed:
      'Inga arkiv är tillåtna. Lägg till minst en owner/repo-post.',
    diag_connection_missing:
      'GitHub-anslutning eller nätverksåtkomst är inte beviljad.',
  },
  extGitlabMergeRequests: {
    card_name: 'GitLab-panel',
    card_summary:
      'Ändringar och kontroller för merge requests bredvid sessionen.',
    card_description:
      'Ha en GitLab merge request öppen bredvid din konversation. Se status, pipeline-jobb och diff vid aktuell head. Starta en session i en separat worktree för att isolera en uppgift.',
    help_readonly:
      'Version 1 är skrivskyddad. Kommentera, godkänn och slå samman i GitLab.',
    listing_first_run: 'Öppna panelen för GitLab merge request',
    panel_gitlab_mr: 'GitLab merge request',
    panel_settings: 'Inställningar för GitLab-panel',
    action_open_mr: 'Öppna merge request',
    action_start_worktree: 'Starta session i worktree',
    action_connect_gitlab: 'Anslut GitLab',
    perm_sessions_read_reason:
      'Hittar länkar till merge requests i sessionens verktygsresultat.',
    perm_network_connect_reason:
      'Läser merge requests, diffar och pipeline-jobb från de GitLab-värdar du anger.',
    perm_secrets_use_reason:
      'Använder en skyddad referens för GitLab-inloggning. Token lagras krypterat och exponeras aldrig.',
    setting_hosts_label: 'GitLab-värdar',
    setting_hosts_help:
      'Lägg till en egen driftad värd med namn, till exempel gitlab.example.com.',
    'setting_timeout-ms_label': 'Timeout för begäran (ms)',
    'setting_max-output-bytes_label': 'Maximal svarsstorlek (byte)',
    'setting_status-batch-size_label': 'Batchstorlek för statusfrågor',
    'setting_max-concurrent-requests_label':
      'Max antal samtidiga förfrågningar',
    label_ci_checks: 'CI-kontroller',
    label_changed_files: 'Ändrade filer',
    state_no_mr_linked:
      'Ingen GitLab merge request är kopplad till den här sessionen ännu.',
    error_unauthenticated:
      'GitLab avvisade inloggningen för {{host}}. Anslut GitLab igen.',
    error_unavailable: 'GitLab på {{host}} svarade inte.',
    error_worktree_unavailable:
      'Worktree-leverantören är inte tillgänglig. Aktivera Git-worktrees eller försök igen.',
    error_not_found:
      'Den här merge requesten finns inte eller så kan ditt konto inte se den.',
    error_stale:
      'Merge requesten har ändrats. Uppdatera för att läsa in ny head.',
    error_too_large:
      'Den här diffen är för stor för att visas här. Öppna den i GitLab.',
    error_host_not_configured:
      '{{host}} finns inte i listan över GitLab-värdar. Lägg till den i tilläggets inställningar.',
    error_host_conflict: '{{host}} hanteras redan av GitHub-integrationen.',
  },
  extImBots: {
    card_name: 'Feishu/Lark- och QQ-botar',
    card_summary:
      'Koppla meddelandebotar till Rox-agenter. Varje chatt får sin egen session.',
    card_description:
      'Skapa valfritt antal Feishu-, Lark- och QQ-botar. Varje bot har en egen skyddad hemlighetsreferens, en egen åtkomstregel och en egen agent. Varje chatt i varje bot har separat historik och en upprepad leverans ger aldrig ett andra svar.',
    tool_im_reply_title: 'Skicka botsvar',
    adapter_platform_title: 'Plattformsadapter för meddelandebot',
    perm_external_connect_reason:
      'Håll en anslutning till meddelandeplattformen öppen för varje bot.',
    perm_secret_store_reason:
      'Använd varje bots hemlighet via en skyddad referens utan att läsa dess värde.',
    perm_sessions_read_reason:
      'Granska sessioner som är kopplade till varje botchatt.',
    perm_sessions_start_reason:
      'Låt den valda agenten hantera inkommande meddelanden för varje bot.',
    setting_dedup_hours_label: 'Lagringstid för händelsededuplicering (timmar)',
    setting_live_channels_label: 'Aktivera skarpa Feishu/Lark- och QQ-kanaler',
    page_title: 'Botar',
    action_add: 'Lägg till bot',
    action_check: 'Kontrollera konfiguration',
    action_remove: 'Ta bort bot',
    field_platform: 'Plattform',
    field_app_id: 'Applikations-ID',
    field_secret: 'Applikationshemlighet',
    field_access: 'Vem som kan prata med boten',
    field_access_owner: 'Bara jag',
    field_access_everyone: 'Alla som kan nå den',
    field_agent: 'Agent',
    state_running: 'Ansluten',
    state_stopped: 'Stoppad',
    state_failed: 'Anslutningen misslyckades',
    state_simulator: 'Lokal simulator',
    error_conflict: 'Det finns redan en bot med det här applikations-ID:t.',
    error_configuration: 'Botinställningarna är ofullständiga.',
    error_unavailable: 'Den här plattformen är inte tillgänglig.',
    error_live_disabled:
      'Skarpa kanaler är avstängda. Endast lokala simulatorer körs.',
    error_uncertain:
      'Svaret kanske inte har levererats. Kontrollera chatten innan du skickar igen.',
    error_permission: 'Utskick är avstängt för den här boten.',
    help_sessions:
      'Varje chatt i varje bot har sin egen session. Skicka /new i chatten för att börja om.',
  },
  extInteractiveAnswers: {
    card_name: 'Interaktiva svar',
    card_summary: 'Diagram och frågor med svarsalternativ direkt i agentsvar.',
    card_description:
      'Agenter kan svara med ett diagram eller en fråga med alternativ i en kontrollerad vy. Ditt val skickas tillbaka till agenten en gång. Varje kort har en textversion, även när tillägget är avstängt.',
    help_text_version:
      'Öppna textversionen under ett kort för att läsa samma innehåll utan kortet.',
    tool_present_title: 'Visa ett interaktivt svar',
    perm_sessions_read_reason: 'Läs den agentsession som innehåller kortet.',
    perm_sessions_write_reason: 'Skicka tillbaka ditt valda svar till agenten.',
    'setting_allow-charts_label': 'Tillåt diagram',
    'setting_allow-charts_help':
      'När detta är avstängt svarar agenter med text och tabeller i stället för diagram.',
    'setting_allow-choices_label': 'Tillåt frågor med alternativ',
    'setting_allow-choices_help':
      'När detta är avstängt ställer agenter frågor i text och du svarar i ditt meddelande.',
    error_invalid_input: 'Det här kortet avvisades: dess innehåll är ogiltigt.',
    error_policy_denied:
      'Den här korttypen är avstängd i tilläggets inställningar.',
    error_too_late: 'Agenten väntar inte längre på det här svaret.',
    error_permission_revoked:
      'Svar kan inte skickas: tillägget förlorade behörigheten att skriva till sessioner.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'Hitta Linear-ärenden via nyckel och öppna dem som kort.',
    card_description:
      'Använder ditt Linear-konto via Linears officiella MCP-server. Be om ett ärende med dess nyckel och få ett kort med titel, status och tilldelad person. Skrivskyddad i den här versionen.',
    help_overview:
      'Om du inaktiverar tillägget behålls din Linear-anslutning. Koppla från den under Inställningar → Integrationer.',
    listing_first_run: 'Öppna ett Linear-ärende',
    tool_find_issue_title: 'Hitta Linear-ärende via nyckel',
    page_settings_title: 'Linear',
    action_open_issue: 'Öppna Linear-ärende',
    action_open_in_linear: 'Öppna i Linear',
    perm_connections_use_reason:
      'Anropa Linear via den officiella MCP-anslutning du godkänt.',
    perm_sessions_read_reason:
      'Rensa cachelagrad ärendestatus när en session stängs eller uppdateras.',
    perm_network_connect_reason:
      'Nå Linears driftade MCP-slutpunkt på mcp.linear.app.',
    setting_issue_card_fields_label: 'Fält på ärendekortet',
    setting_issue_card_fields_help:
      'Kommaseparerad lista med fält att visa: state, assignee, priority, labels.',
    field_state: 'Status',
    field_assignee: 'Tilldelad',
    field_priority: 'Prioritet',
    status_connected: 'Ansluten',
    error_not_connected:
      'Linear är inte anslutet. Anslut det under Inställningar → Integrationer.',
    error_consent_revoked:
      'Åtkomsten till Linear återkallades för det här tillägget.',
    error_issue_not_found:
      'Inget ärende med den här nyckeln är synligt för ditt konto.',
    error_invalid_key: 'Ange en nyckel som t.ex. ENG-123.',
    error_admin_approval_required:
      'Din Linear-arbetsyta kräver administratörsgodkännande för den här appen.',
    error_upstream_unavailable:
      'Linears MCP-server är inte tillgänglig just nu.',
  },
  extMachineFiles: {
    card_name: 'Datorfiler',
    card_summary:
      'Bläddra bland, ladda upp och byt namn på filer i en katalog du beviljat på en dator.',
    card_description:
      'Arbeta med filer på en Rox-dator eller en parkopplad dator i en enskild katalog som du godkänt. Ladda upp filer i återupptagningsbara delar, byt namn på dem, öppna dem och skicka en fil till sessionens agent.',
    help_grant:
      'Välj en katalog. Tillägget kan inte läsa eller ändra något utanför den.',
    listing_first_run: 'Öppna Datorfiler',
    panel_machine_files: 'Datorfiler',
    panel_session_files: 'Sessionsfiler',
    panel_settings: 'Inställningar för Datorfiler',
    action_open: 'Öppna fil',
    action_rename: 'Byt namn',
    action_send_to_agent: 'Skicka till agent',
    action_upload: 'Ladda upp',
    command_open: 'Öppna Datorfiler',
    adapter_files: 'Körningsadapter för Datorfiler',
    perm_sessions_read_reason:
      'Kontrollera vilken session som tar emot en filbilaga.',
    perm_sessions_write_reason:
      'Bifoga en fil du väljer till en prompt i en session du kan redigera.',
    perm_files_read_reason:
      'Lista den beviljade katalogen och öppna filerna du väljer.',
    perm_files_write_reason:
      'Ladda upp filer, byt namn på objekt och skapa mappar i den beviljade katalogen.',
    'setting_show-hidden_label': 'Visa dolda filer',
    'setting_chunk-size-bytes_label': 'Delstorlek vid uppladdning',
    'setting_start-in-session-workspace_label':
      'Öppna sessionsfliken i sessionens arbetsyta',
    state_empty_directory: 'Den här katalogen är tom.',
    toast_renamed: 'Filen bytte namn.',
    toast_attached_to_agent: 'Filen bifogades till agentsessionen.',
    error_path_escape:
      'Den här sökvägen ligger utanför den beviljade katalogen.',
    error_grant_revoked: 'Åtkomsten till den här katalogen återkallades.',
    error_name_exists: 'Det finns redan ett objekt med det här namnet.',
    error_invalid_name: 'Det här namnet är inte tillåtet.',
    error_machine_offline: 'Datorn är offline.',
    error_permission_denied:
      'Behörighet krävs för att utföra den här åtgärden.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Bifoga Notion-sidor och läs deras block i chatten.',
    card_description:
      'Använder ditt Notion-konto via Notions officiella MCP-server. Bifoga en sida och fråga sedan om dess block. Rox läser bara sidor du har bifogat och lagrar inget sidinnehåll.',
    help_overview:
      'För att kopiera Notion-sidor till Rox-dokument använder du Importera under Inställningar → Integrationer.',
    listing_first_run: 'Bifoga en Notion-sida',
    action_attach_page: 'Bifoga Notion-sida',
    action_open_in_notion: 'Öppna i Notion',
    action_remove: 'Ta bort',
    tool_read_block_title: 'Läs Notion-block',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Bifogade sidor',
    ui_no_attached_pages: 'Inga Notion-sidor bifogade ännu.',
    perm_connections_use_reason:
      'Anropa Notion via den officiella MCP-anslutning du godkänt.',
    perm_sessions_read_reason:
      'Rensa cachelagrade sessionsreferenser när en session stängs.',
    perm_network_connect_reason:
      'Nå Notions driftade MCP-slutpunkt på mcp.notion.com.',
    setting_max_block_bytes_label: 'Maximal blockstorlek (byte)',
    setting_max_block_bytes_help:
      'Övre gräns för text som returneras vid en blockläsning (1024 till 65536).',
    error_not_connected:
      'Notion är inte anslutet. Anslut det under Inställningar → Integrationer.',
    error_consent_revoked:
      'Åtkomsten till Notion återkallades för det här tillägget.',
    error_page_not_found:
      'Den här sidan hittades inte eller delas inte med din anslutning.',
    error_page_not_attached: 'Bifoga sidan innan du läser den.',
    error_block_too_large: 'Det här blocket är större än gränsen.',
    error_upstream_unavailable:
      'Notions MCP-server är inte tillgänglig just nu.',
  },
  extOfficeReadonly: {
    card_name: 'Office-dokument (skrivskyddat)',
    card_summary:
      'Förhandsgranska DOCX-, XLSX- och PPTX-filer utan att ändra källfilen.',
    card_description:
      'Lägger till en skrivskyddad visare för Word- (DOCX), Excel- (XLSX) och PowerPoint-dokument (PPTX) med redigering avstängd och utan synkroniseringssession. Källfilerna förblir helt orörda. På plattformar utan stöd öppnas en PDF- eller hämtningsreserv.',
    help_overview:
      'Skrivskyddat läge skriver aldrig tillbaka till källfilen och startar ingen samarbetsredigering.',
    listing_first_run: 'Förhandsgranska en lokal Office-fil skrivskyddat',
    action_open: 'Öppna skrivskyddat',
    panel_viewer: 'Skrivskyddad Office-visare',
    command_open_file: 'Visa en Office-fil från den här datorn',
    panel_settings: 'Office-dokument',
    tool_inspect_title: 'Granska Office-fil skrivskyddat',
    perm_documents_read_reason:
      'Läs innehållet i det Office-dokument du öppnar för förhandsgranskning.',
    perm_files_read_reason:
      'Läs en lokal Office-fil som du väljer utan att importera eller ändra den.',
    setting_default_open_label: 'Standardläge för att öppna Office-filer',
    setting_fallback_label: 'Reservläge på plattformar utan stöd',
    open_ask: 'Fråga varje gång',
    open_readonly: 'Skrivskyddad förhandsgranskning',
    open_editor: 'Fullständig Rox-redigerare',
    fallback_pdf: 'Visa PDF-reserv',
    fallback_download: 'Erbjud filhämtning',
    badge_readonly: 'Skrivskyddat',
    ui_fallback_banner: 'Visar reservläge ({{mode}}): {{reason}}',
    ui_source_hash: 'Källans SHA-256: {{hash}}',
    ui_no_document:
      'Välj en DOCX-, XLSX- eller PPTX-fil att förhandsgranska skrivskyddat.',
    error_unsupported_platform:
      'Den här plattformen kan inte köra den inbyggda Office-visaren. Reservläge är aktivt.',
    error_unsupported_format: 'Endast DOCX-, XLSX- och PPTX-filer stöds.',
    error_render_failed:
      'Visaren kunde inte återge det här dokumentet. Reservläge är aktivt.',
    error_permission: 'Läsåtkomst till den här filen har inte beviljats.',
    diag_no_read_permission:
      'Varken documents.read eller files.read har beviljats.',
  },
  extProjectMemory: {
    card_name: 'Projektminne',
    card_summary:
      'Spara långsiktig projektkunskap med källhänvisning som delas av alla agenter i projektet.',
    card_description:
      'Agenter sparar fakta, beslut och rutiner i det aktuella projektets minne. Varje post behåller sin källa och upphovsperson. Alla agenter i samma projekt kan hämta den, medan angränsande projekt aldrig ser den. Raderade poster utesluts från all framtida hämtning.',
    help_overview:
      'Be en agent komma ihåg en uppgift eller använd Kom ihåg i projekt på ett meddelande. Minnet är strikt isolerat per projekt.',
    listing_first_run: 'Öppna projektminne',
    panel_memory: 'Projektminne',
    panel_settings: 'Projektminne',
    action_remember: 'Kom ihåg i projekt',
    tool_search_title: 'Sök i projektminnet',
    tool_add_title: 'Spara i projektminnet',
    tool_get_title: 'Läs post i projektminnet',
    tool_forget_title: 'Ta bort post ur projektminnet',
    perm_sessions_read_reason:
      'Identifiera den aktuella sessionens projekt och bifoga katalogen för projektminnet.',
    perm_documents_read_reason:
      'Läs projektmetadata för att visa minnet i ett projekt.',
    perm_messages_read_reason:
      'Spara referensen till det valda meddelandet som postens ursprung.',
    'setting_inject-catalog_label':
      'Lägg till en minnessammanfattning i agentinstruktioner',
    'setting_catalog-max-chars_label':
      'Storleksgräns för katalogsammanfattning (tecken)',
    'setting_catalog-max-chars_help':
      'Max antal tecken som infogas i agentinstruktioner (500 till 3900).',
    'setting_agents-may-write_label': 'Agenter får spara poster',
    'setting_max-results_label': 'Standardgräns för sökresultat',
    'setting_max-results_help':
      'Max antal poster som returneras per sökning som standard (5 till 100).',
    kind_fact: 'Faktum',
    kind_preference: 'Preferens',
    kind_decision: 'Beslut',
    kind_procedure: 'Rutin',
    kind_episode: 'Händelse',
    kind_reference: 'Referens',
    ui_empty: 'Inga poster i projektminnet ännu.',
    ui_open_project_first: 'Öppna ett projekt för att visa dess minne.',
    ui_delete_record: 'Ta bort post',
    ui_source_label: 'Källa: {{source}}',
    error_project_context_required:
      'Öppna ett projekt för att använda projektminnet.',
    error_name_exists:
      'Det finns redan en post med det här namnet i projektet.',
    error_not_found_in_scope: 'Minnesposten hittades inte i det här projektet.',
    error_secret_detected: 'Texten liknar en hemlighet. Inget sparades.',
    error_unsafe_content: 'Texten liknar en promptinjektion. Inget sparades.',
    error_version_conflict:
      'Posten ändrades samtidigt. Läs den igen och försök på nytt.',
    error_permission_denied:
      'Tillägget saknar behörighet för den här åtgärden.',
  },
  extProviderLimits: {
    card_name: 'Leverantörsgränser',
    card_summary:
      'Återstående kvot, källa och återställningstid per leverantör.',
    card_description:
      'Visar kvoten för varje ansluten leverantör sida vid sida i en kompakt rad med återstående procentandel, avläsningskälla och återställningstid. När en leverantör saknar avläsning visas ett okänt värde och senaste uppdateringstid i stället för att hitta på noll.',
    help_overview:
      'En leverantör visar Okänd tills en avläsning har tagits emot. API-uppgifter refereras bara via en skyddad hemlighetsreferens hos värden.',
    listing_first_run: 'Öppna raden för leverantörsgränser',
    panel_limits: 'Leverantörsgränser',
    panel_settings: 'Leverantörsgränser',
    command_refresh: 'Uppdatera leverantörsgränser',
    perm_connections_use_reason:
      'Lista anslutna leverantörer och läs deras kvotögonblicksbilder.',
    perm_network_connect_reason:
      'Läs DeepSeek-kontosaldo från api.deepseek.com.',
    perm_secrets_use_reason:
      'Auktorisera saldoförfrågan med en skyddad hemlighetsreferens som tillämpas av värden. Tillägget ser aldrig hemligheten.',
    setting_compact_window_label: 'Fönster i kompakt vy',
    setting_warn_at_label: 'Varningsgräns (%)',
    setting_deepseek_ref_label: 'Hemlighetsreferens för DeepSeek',
    setting_deepseek_ref_help:
      'Skyddat hemlighetsreferens-ID som hanteras av Rox; råa nycklar avvisas.',
    setting_deepseek_budget_label: 'Påfyllningsbudget för DeepSeek (USD)',
    window_weekly: 'Veckovis',
    window_five_hour: 'Fem timmar',
    value_unknown: 'Okänd',
    value_left: '{{percent}} % kvar',
    value_resets: 'Återställs {{time}}',
    value_last_update: 'Senast uppdaterad: {{time}}',
    value_never: 'aldrig',
    value_source: 'Källa: {{source}}',
    level_normal: 'Normal',
    level_warn: 'Varning',
    level_critical: 'Kritisk',
    level_unknown: 'Okänd',
    error_key_rejected: 'Leverantören avvisade inloggningsuppgiften.',
    error_no_permission:
      'Nätverks- eller hemlighetsåtkomst för den här leverantören är inte beviljad.',
    error_unreachable:
      'Leverantören svarade inte. Visar senast kända avläsning.',
    diag_no_permissions: 'Inga läsbehörigheter för leverantörer är beviljade.',
    diag_raw_secret_rejected:
      'Den konfigurerade referensen ser ut som en rå API-nyckel i stället för en skyddad hemlighetsreferens.',
    ui_refresh_done: 'Leverantörsgränser uppdaterade',
    ui_no_providers: 'Inga anslutna leverantörer konfigurerade',
  },
  extRalphLoops: {
    card_name: 'Ralph-loopar',
    card_summary: 'En ny underagent för varje iteration.',
    card_description:
      'Begär en Ralph-loop med ett mål. Rox startar en ny agent för varje omgång med bara målet och den föregående avgränsade rapporten. Loopen avslutas vid slutförande, hinder, omgångsgräns eller tidigt stopp.',
    help_overview:
      'Slutförande baseras på arbetsrapporten. Varje omgång startar en isolerad agentsession och räknas mot den globala omgångsbudgeten.',
    listing_task: 'Kör Ralph-iterationer med färsk agent',
    listing_example:
      'Kör två uttryckliga pass med separata underagentsessioner, global budgetgräns och tidigt stopp.',
    listing_cap_fresh_agent: 'Ny isolerad underagentsession i varje omgång',
    listing_cap_budget:
      'Globalt tak för antal omgångar och storleksbegränsade överlämningsrapporter',
    listing_cap_stop:
      'Tidigt stopp avbryter den aktiva omgången och förhindrar fler pass',
    listing_first_run: 'Stoppa aktiv Ralph-loop',
    kw_ralph: 'ralph',
    kw_loop: 'loop',
    kw_iteration: 'iteration',
    kw_stop: 'stopp',
    tool_ralph_title: 'Kör Ralph-loop',
    tool_ralph_report_title: 'Skicka Ralph-omgångsrapport',
    command_stop_ralph: 'Stoppa Ralph-loop',
    panel_settings: 'Ralph-loopar',
    perm_sessions_read_reason:
      'Läs information om anropande session och omgångsrapporter.',
    perm_sessions_start_reason:
      'Starta en ny agentsession per omgång upp till konfigurerad gräns.',
    perm_sessions_write_reason:
      'Stoppa aktiva omgångssessioner som startats av den här loopen.',
    perm_agents_delegate_reason:
      'Delegera isolerade iterationsomgångar från den aktuella sessionen.',
    'setting_max-rounds_label': 'Omgångsgräns',
    'setting_max-rounds_help':
      'Standardantal omgångar och övre gräns som en enskild begäran får ange (1–256).',
    'setting_max-handoff-chars_label':
      'Maximal längd på överlämningsrapport (tecken)',
    'setting_max-handoff-chars_help':
      'Största strukturerade rapport som skickas mellan två på varandra följande omgångar.',
    'setting_max-result-chars_label': 'Maximal längd på slutresultat (tecken)',
    'setting_max-result-chars_help':
      'Övre gräns för det slutliga serialiserade Ralph-resultatet.',
    'setting_agent-id_label': 'Omgångsagent',
    'setting_agent-id_help':
      'Lämna tomt för att använda den anropande sessionens agent.',
    ui_status_running: 'Körs (omgång {{rounds}})',
    ui_status_complete: 'Slutförd (rundor: {{rounds}})',
    ui_status_blocked: 'Blockerad (rundor: {{rounds}})',
    'ui_status_budget-limited': 'Rundgräns nådd: {{rounds}}',
    ui_status_aborted: 'Stoppad vid omgång {{rounds}}',
    'ui_status_round-failed': 'Omgång {{rounds}} misslyckades utan rapport',
    ui_agents_started: 'Nya sessioner startade: {{count}}',
    ui_stop: 'Stoppa',
    ui_stop_requested: 'Stopp begärt för den aktiva Ralph-loopen.',
    ui_no_active_run: 'Ingen aktiv Ralph-loop att stoppa.',
    aria_ralph_card: 'Körningsstatus för Ralph-loop',
    aria_stop_ralph: 'Stoppa den här Ralph-loopen',
    aria_settings_page: 'Inställningar för Ralph-loopar',
    diag_sessions_read_missing: 'Behörigheten sessions.read har återkallats.',
    diag_sessions_start_missing: 'Behörigheten sessions.start har återkallats.',
    diag_sessions_write_missing: 'Behörigheten sessions.write har återkallats.',
    diag_max_rounds_invalid:
      'Omgångsgränsen måste vara ett heltal mellan 1 och 256.',
    error_round_failed: 'Omgång {{round}} avslutades utan rapport.',
    error_invalid_result:
      'En omgång returnerade en rapport som inte matchar schemat.',
    error_args_invalid:
      'Målet är tomt eller så ligger rundgränsen utanför 1..{{max}}.',
    error_aborted: 'Ralph-loopen stoppades.',
  },
  extReadAloud: {
    card_name: 'Högläsning',
    card_summary:
      'Lyssna på ett enskilt assistentsvar och stoppa uppspelningen när som helst.',
    card_description:
      'Lägger till kontrollerna Läs upp och Sluta läsa för avslutade assistentsvar. Endast synlig text från det valda svaret skickas till talsyntesen – intilliggande meddelanden, kodblock, tabeller, verktygsanrop, resonemang och dolda fält skickas aldrig.',
    help_overview:
      'Enhetsröster behåller talsyntesen på din dator. Rox molnröster kräver uttrycklig behörighet.',
    listing_first_run: 'Stoppa pågående högläsning',
    action_read: 'Läs upp',
    action_stop: 'Sluta läsa',
    panel_settings: 'Högläsning',
    tool_plan_title: 'Planera talsegment för ett meddelande',
    perm_messages_read_reason:
      'Läs synlig text i det enskilda assistentsvar du valt.',
    perm_connections_use_reason:
      'Skapa tal med Rox molnröster när det är aktiverat.',
    setting_synthesizer_label: 'Röstkälla',
    setting_voice_label: 'Röst',
    setting_segment_seconds_label: 'Mållängd per segment (sekunder)',
    synth_device: 'Den här enheten',
    synth_cloud: 'Rox moln',
    error_permission:
      'Uppläsning är avstängd. Tillåt åtkomst till det valda svaret.',
    error_unavailable: 'Ingen talröst är tillgänglig på den här enheten.',
    error_synthesis:
      'Talsyntesen misslyckades. Klicka igen för att försöka på nytt.',
    diag_missing_message_read:
      'Behörigheten messages.read har inte beviljats; högläsning kan inte läsa svar.',
    ui_stopped: 'Högläsning stoppad',
    ui_started: 'Läser upp svaret',
  },
  extRussianGlossary: {
    card_name: 'Ryska förklaringar',
    card_summary:
      'Lokal rysk ordlista för tredjepartstilläggs kommandon och tips med jämförelse mellan original och ryska.',
    card_description:
      'Visar en lokal rysk förklaring bredvid den engelska originaltexten för tredjepartstilläggs beskrivningar, kommandon och tips. Kommandon, flaggor, sökvägar och produktnamn förblir oförändrade. Rox inbyggda ryska språkstöd är inte beroende av detta tillägg, och varken loggar, fält, meddelanden eller kod skickas någonsin till någon översättare.',
    help_overview:
      'Det här tillägget begär inga nätverksbehörigheter alls. Alla ordlisteuppslag sker lokalt i din profil.',
    listing_first_run: 'Öppna Rysk ordlista',
    panel_glossary: 'Ryska förklaringar',
    panel_settings: 'Ryska förklaringar',
    command_lookup: 'Slå upp rysk förklaring',
    tool_glossary_lookup_title: 'Slå upp post i rysk ordlista',
    setting_enabled_label: 'Visa ryska förklaringar på tredjepartskort',
    'setting_show-original-first_label':
      'Visa originaltexten före den ryska formuleringen',
    setting_preserve_label: 'Extra namn som ska förbli oförändrade',
    setting_preserve_help:
      'En identifierare eller ett varumärkesnamn per rad (max 2 000 tecken).',
    ui_original_label: 'Original',
    ui_russian_label: 'Rysk förklaring',
    ui_no_translation: 'Ingen lokal rysk förklaring ännu',
    ui_privacy_note:
      'Endast lokal ordlista: ingen nätverksåtkomst; loggar, fält, meddelanden och kod utesluts.',
    error_not_eligible:
      'Utesluten källa: loggar, formulärfält, chattmeddelanden och kod översätts aldrig.',
    error_fragment_lost:
      'Den ryska formuleringen tappade ett skyddat kommando eller namn och avvisades.',
    error_entry_too_long: 'Ordlistetext är begränsad till 2 400 tecken.',
    diag_disabled_by_setting:
      'Ryska förklaringar är pausade i tilläggets inställningar.',
  },
  extSessionCollab: {
    card_name: 'Delade sessioner',
    card_summary:
      'Endast visning, begränsad skrivåtkomst och förgrening för agentsessioner.',
    card_description:
      'Dela en agentsession med en kollega med endast visning eller begränsad skrivåtkomst och styr separat om personen får skapa en egen kopia. Om åtkomsten återkallas stängs strömmen och återanslutning blockeras direkt.',
    help_overview:
      'Öppna ”Samarbeta” i en session du äger för att hantera åtkomstnivåer, tillåtelse för kopior och granskningslogg. Om du inaktiverar tillägget tas samarbetskontrollerna bort medan grunddelning och befintliga kopior ligger kvar.',
    listing_first_run: 'Skapa min kopia av en delad session',
    action_collaborate: 'Samarbeta',
    panel_collab: 'Sessionssamarbete',
    panel_settings: 'Delade sessioner',
    command_fork_session: 'Skapa min kopia (Förgrena session)',
    keyword_fork: 'förgrena',
    keyword_share: 'dela',
    tool_collab_status_title: 'Kontrollera samarbetsstatus',
    perm_sessions_read_reason:
      'Läs sessionen och lista vilka som har åtkomst till den.',
    perm_sessions_write_reason:
      'Uppdatera delningsnivåer, återkalla åtkomst eller skicka prompter med begränsad skrivåtkomst.',
    perm_sessions_start_reason:
      'Skapa din egen kopia av en delad session när förgrening tillåts.',
    'setting_default-tier_label': 'Standardnivå för åtkomst',
    'setting_default-tier_help': 'Inledande åtkomstnivå när en session delas.',
    'setting_allow-fork-by-default_label':
      'Tillåt att skapa kopia som standard',
    'setting_allow-fork-by-default_help':
      'Om nya delningar låter kollegor förgrena färdig historik.',
    'setting_share-ttl-hours_label': 'Standardgiltighet för delning (timmar)',
    'setting_share-ttl-hours_help':
      'Timmar tills en delning löper ut automatiskt (0 betyder ingen utgångstid, max 720).',
    'setting_max-active-shares_label': 'Max antal aktiva delningar per session',
    'setting_max-active-shares_help':
      'Övre gräns för aktiva samarbetspartner per session, från 1 till 100.',
    tier_view: 'Endast visning',
    tier_write: 'Begränsad skrivåtkomst',
    switch_fork: 'Tillåt att skapa kopia',
    action_grant: 'Dela åtkomst',
    action_fork: 'Skapa min kopia',
    action_revoke: 'Återkalla åtkomst',
    ui_user_placeholder: 'Användar-ID för samarbetspartner…',
    ui_user_aria: 'Användar-ID för samarbetspartner',
    ui_shares_heading: 'Aktiva samarbetspartner',
    ui_no_shares: 'Inga aktiva delningar för den här sessionen.',
    ui_audit_heading: 'Granskningslogg för åtkomst',
    ui_no_audit: 'Inga granskningshändelser registrerade ännu.',
    ui_open_session_first: 'Öppna en agentsession för att hantera samarbete.',
    ui_fork_allowed_badge: 'Kopiering tillåten',
    ui_fork_blocked_badge: 'Kopiering inaktiverad',
    ui_diag_ok: 'Delade sessioner fungerar som det ska.',
    error_write_refused: 'Den här delningen har endast visningsbehörighet.',
    error_fork_refused: 'Ägaren har inte tillåtit kopior.',
    error_revoked: 'Åtkomsten till den här sessionen har återkallats.',
    error_expired: 'Den här delningen har löpt ut.',
    error_permission_denied:
      'Nödvändiga sessionsbehörigheter saknas för samarbete.',
    error_invalid_settings:
      'Samarbetsinställningarna ligger utanför tillåtna gränser.',
  },
  extSessionEnvironment: {
    card_name: 'Sessionsmiljö',
    card_summary:
      'Kör en sessions verktygsanrop på en tillåten SSH-värd i en vald katalog.',
    card_description:
      'Lägger till en väljare för SSH-värd och arbetskatalog i agentsessioner. Värdalias måste uttryckligen tillåtas och deras SSH-nycklar fästas. Vid frånkoppling misslyckas verktygsanrop tydligt och inget faller någonsin tillbaka på lokal körning.',
    help_overview:
      'Lägg till SSH-värdalias och SHA256-fingeravtryck i inställningarna. Om SSH-länken bryts förblir sessionen bunden till den värden och nekar körning tills den återansluts eller rensas av dig.',
    listing_first_run: 'Granska panelen för sessionsmiljö',
    adapter_ssh_env: 'Körningsmiljö för SSH-session',
    action_choose_env: 'Välj SSH-miljö',
    panel_environment: 'Sessionsmiljö',
    panel_settings: 'SSH-värdar',
    perm_sessions_read_reason:
      'Läs den aktiva agentsessionen och dess miljöval.',
    perm_sessions_write_reason: 'Spara vald SSH-värd och katalog i sessionen.',
    perm_process_launch_reason:
      'Starta den lokala OpenSSH-klienten på den parkopplade skrivbordsdatorn.',
    perm_network_connect_reason:
      'Öppna en SSH-anslutning enbart till tillåtna värdar.',
    perm_files_read_reason:
      'Läs värdalias från din SSH-konfiguration på begäran.',
    setting_hosts_label: 'Tillåtna SSH-värdalias',
    setting_hosts_help:
      'Kommaseparerade SSH-alias som får väljas. Tomt betyder inga.',
    setting_host_keys_label: 'Fästa SSH-värdnycklar',
    setting_host_keys_help:
      'Semikolonseparerade poster på formen host=SHA256:....',
    setting_connect_timeout_label: 'Anslutningstimeout (ms)',
    label_local_machine: 'Lokal dator',
    ui_host: 'Värd: {{host}}',
    ui_cwd: 'Katalog: {{cwd}}',
    ui_status_connected: 'Ansluten',
    ui_status_disconnected: 'Frånkopplad (ingen lokal reservkörning)',
    ui_status_revoked: 'Tilldelning återkallad',
    error_unreachable: 'Kan inte nå {{host}}. Inget kördes lokalt.',
    error_host_key:
      'SSH-nyckeln för {{host}} är okänd eller ändrad. Verifiera fingeravtrycket först.',
    error_not_directory: '{{host}} har ingen sådan katalog.',
    error_unknown_host: 'Värden {{host}} finns inte i tillåtelselistan.',
    diag_no_hosts: 'Inga SSH-värdar har lagts till i tillåtelselistan ännu.',
    diag_missing_ssh_perms:
      'SSH-körningsbehörigheter (process.launch / network.connect) har inte beviljats.',
    ui_selected_toast: 'Sessionsmiljön uppdaterades',
  },
  extSessionHandoff: {
    card_name: 'Sessionsöverlämning',
    card_summary:
      'Lämna över en vald del av en session till en annan agent eller dator, med länk tillbaka till originalet.',
    card_description:
      'Fortsätt arbetet i en ny session hos en annan leverantör eller på en annan dator. Välj omgångsintervall, granska vad som ingår och vad som utesluts och bekräfta. Återuppspelning skapar inga dubbletter, och inloggningsuppgifter eller obehöriga filer utesluts alltid.',
    help_overview:
      'Förhandsgranskningen visar varje utesluten inloggningsuppgift och oåtkomlig bilaga innan du bekräftar överföringen.',
    listing_first_run: 'Starta sessionsöverlämning',
    panel_handoff: 'Överlämna',
    panel_settings: 'Sessionsöverlämning',
    action_handoff_up_to_here: 'Överlämna fram hit',
    command_start_handoff: 'Överlämna sessionsintervall',
    keyword_handoff: 'överlämning',
    keyword_transfer: 'överföring',
    tool_preview_title: 'Förhandsgranska sessionsöverlämning',
    tool_start_title: 'Starta bekräftad sessionsöverlämning',
    perm_sessions_read_reason:
      'Läs det valda omgångsintervallet i källsessionen för att bygga överlämningsdokumentet.',
    perm_sessions_start_reason:
      'Öppna mottagarsessionen på vald agent eller dator.',
    perm_files_read_reason:
      'Bifoga filer från det valda intervallet som du har behörighet att öppna.',
    'setting_default-target-agent_label': 'Standardmålagent',
    'setting_include-tool-output_label':
      'Inkludera verktygsutdata i överlämningsdokumentet',
    'setting_max-document-chars_label':
      'Maximal storlek på överlämningsdokument (tecken)',
    'setting_require-explicit-confirmation_label':
      'Kräv uttrycklig bekräftelse innan målsessionen skapas',
    preview_title: 'Granska överlämningen',
    preview_excluded: 'Uteslutet',
    preview_confirm: 'Bekräfta överlämning',
    status_created: 'Överlämnad',
    status_picked_up: 'Upplockad',
    status_failed: 'Inte upplockad',
    card_from: 'Fortsättning från {{session}}',
    card_to: 'Fortsätter i {{session}}',
    excluded_credential: 'Ser ut som en inloggningsuppgift',
    excluded_no_access: 'Ingen åtkomst till den här filen',
    excluded_too_large:
      'Avkortad för att rymmas inom dokumentets storleksgräns',
    error_confirmation_required:
      'Uttrycklig användarbekräftelse krävs före överlämning.',
    error_permission_denied:
      'Tillägget saknar behörighet för den här överlämningen.',
  },
  extSessionResume: {
    card_name: 'Återuppta session',
    card_summary: 'Fortsätter en omgång som avbröts av en omstart.',
    card_description:
      'När en omstart avbryter en agent mitt i en omgång fortsätter Rox automatiskt den omgången en gång. Om samma omgång misslyckas en andra gång ber Rox om din uttryckliga bekräftelse så att ingen oändlig loop kan uppstå.',
    help_overview:
      'Automatisk återupptagning körs högst en gång per avbrottskedja. Efter ett andra fel väljer du själv vilka sessioner som ska fortsätta eller avfärdas.',
    listing_task: 'Återställ avbrutna omgångar efter omstart',
    listing_example:
      'Återuppta en avbruten omgång automatiskt en gång och be om bekräftelse efter ett andra fel.',
    listing_cap_auto_once:
      'Automatisk idempotent återhämtning en gång efter omstart',
    listing_cap_no_loop:
      'Andra felet kräver uttrycklig manuell bekräftelse (ingen oändlig loop)',
    listing_cap_recovery_card:
      'Återställningskort för att fortsätta valda sessioner eller avfärda dem',
    listing_first_run: 'Fortsätt avbrutna sessioner',
    kw_resume: 'återuppta',
    kw_recovery: 'återhämtning',
    kw_restart: 'omstart',
    tool_resume_status_title: 'Status för sessionsåterupptagning',
    panel_recovery: 'Avbrutna sessioner',
    panel_settings: 'Återuppta session',
    command_continue_interrupted: 'Fortsätt avbrutna sessioner',
    perm_sessions_read_reason:
      'Hitta sessioner vars senaste omgång avbröts av en omstart.',
    perm_sessions_write_reason:
      'Skicka en fortsättningsprompt för att återuppta en avbruten session.',
    setting_policy_label: 'Efter en omstart',
    setting_policy_help:
      'Vad som ska hända när en sessionsomgång avbryts för första gången.',
    setting_policy_resume: 'Fortsätt automatiskt en gång',
    setting_policy_ask: 'Fråga mig innan den fortsätter',
    setting_policy_off: 'Gör inget',
    'setting_repeat-policy_label': 'Efter ett andra fel',
    'setting_repeat-policy_help':
      'Vad som ska hända om en återupptagen omgång avbryts igen.',
    'setting_repeat-policy_ask': 'Kräv uttrycklig bekräftelse',
    'setting_repeat-policy_off': 'Stoppa och rensa markör',
    setting_concurrency_label: 'Samtidiga återställningar',
    setting_concurrency_help:
      'Max antal avbrutna sessioner som återupptas samtidigt (1–4).',
    'setting_selection-limit_label': 'Gräns för enskilda val',
    'setting_selection-limit_help':
      'Max antal sessioner som listas individuellt i återställningskortet (1–50).',
    ui_card_title: 'Fortsätta avbrutna sessioner?',
    ui_card_continue: 'Fortsätt valda',
    ui_card_dismiss: 'Fortsätt inte',
    ui_no_interrupted: 'Inga avbrutna sessioner väntar på återhämtning.',
    ui_resume_confirmed: 'Valda sessioner har köats för att fortsätta.',
    ui_resume_dismissed: 'Avbrutna sessioner avfärdades.',
    'ui_status_awaiting-decision': 'Väntar på bekräftelse',
    ui_status_queued: 'I kö',
    ui_status_resuming: 'Fortsätter',
    ui_status_resumed: 'Fortsatt',
    ui_status_failed: 'Kunde inte fortsätta',
    aria_recovery_card: 'Beslutskort för sessionsåterhämtning',
    aria_recovery_panel: 'Sidopanel för avbrutna sessioner',
    aria_settings_page: 'Inställningar för Återuppta session',
    aria_select_session: 'Välj sessionen {{title}} för att fortsätta',
    aria_continue_selected: 'Fortsätt valda avbrutna sessioner',
    aria_dismiss_all: 'Fortsätt inte avbrutna sessioner',
    diag_sessions_read_missing: 'Behörigheten sessions.read har återkallats.',
    diag_sessions_write_missing:
      'Behörigheten sessions.write har återkallats; sessioner kan inte återupptas.',
    diag_concurrency_invalid:
      'Samtidiga återställningar måste vara ett heltal mellan 1 och 4.',
    error_busy: 'Sessionen körs redan.',
    error_failed: 'Kunde inte fortsätta: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Sessionssökning',
    card_summary:
      'Hitta tidigare agentsessioner efter fras inom ramen för din åtkomst.',
    card_description:
      'Låter dig och agenten söka i tidigare sessioner efter fras och hoppa direkt till det matchande meddelandet. Resultat och sökförslag kommer enbart från sessioner du redan kan öppna.',
    help_overview:
      'Använd sökkommandot eller låt agenten anropa verktygen för sessionssökning. Främmande sessioner visas aldrig i resultat eller förslag, och Rox inbyggda sökning fungerar fortsatt även om tillägget inaktiveras.',
    listing_first_run: 'Öppna sessionssökning',
    panel_results: 'Sessionssökning',
    panel_settings: 'Sessionssökning',
    command_open_search: 'Sök i tidigare sessioner',
    keyword_search: 'sök',
    keyword_history: 'historik',
    tool_session_search_title: 'Sök i tidigare sessioner',
    tool_session_event_search_title: 'Sök i sessionsmeddelanden',
    tool_session_event_read_title: 'Läs matchande meddelande',
    perm_sessions_read_reason:
      'Hitta tidigare meddelanden via fras i sessioner du redan kan öppna.',
    'setting_max-search-results_label': 'Max antal resultat',
    'setting_max-search-results_help':
      'Övre gräns för returnerade träffar per sökning, från 1 till 100.',
    'setting_search-timeout-ms_label': 'Söktimeout (ms)',
    'setting_search-timeout-ms_help':
      'Maximal väntetid på sökresultat, från 1000 till 30000 ms.',
    setting_scope_label: 'Sökomfattning',
    setting_scope_help:
      'Begränsa träffar till det aktuella projektet eller sök i alla sessioner du kan öppna.',
    setting_scope_same_project: 'Endast samma projekt',
    setting_scope_all_accessible: 'Alla åtkomliga sessioner',
    'setting_highlight-context-lines_label': 'Kontextrader kring träff',
    'setting_highlight-context-lines_help':
      'Antal omgivande rader som visas i förhandsgranskningar, från 1 till 10.',
    ui_query_placeholder: 'Sök efter meddelanden i tidigare sessioner…',
    ui_query_aria: 'Sök i tidigare sessioner efter fras',
    ui_search_button: 'Sök',
    ui_suggestions_label: 'Förslag',
    ui_results_count: '{{count}} träffar',
    ui_jump_to_message: 'Hoppa till meddelande',
    ui_selected_message: 'Valde meddelande {{messageId}} i {{sessionId}}',
    ui_empty_results:
      'Inget hittades. Avgränsa frasen eller utöka omfattningen.',
    ui_capped_results: 'För många resultat. Avgränsa frasen.',
    ui_recent_queries: 'Senaste sökningar',
    ui_clear_recent: 'Rensa senaste sökningar',
    ui_scope_badge: 'Omfattning: {{scope}}',
    ui_diag_ok: 'Sessionssökning fungerar som det ska.',
    error_not_found: 'Inget hittades eller så är sessionen inte tillgänglig.',
    error_permission_denied:
      'Läsbehörighet för sessioner krävs för att söka i tidigare sessioner.',
    error_invalid_settings:
      'Sökinställningarna ligger utanför tillåtna gränser.',
  },
  extSharedNotes: {
    card_name: 'Delade anteckningar',
    card_summary:
      'Redigera Markdown-anteckningar i konversationer och granska agentändringar innan de tillämpas.',
    card_description:
      'Lägger till ett redigerbart Markdown-anteckningskort i konversationer och en sidopanel för förslag. Agenter föreslår blockbaserade ändringar i stället för att skriva över direkt. Flera deltagare kan godkänna oberoende förslag och ångra senaste ändringen utan att andra går förlorade.',
    help_overview:
      'Öppna en anteckning eller be en agent föreslå ändringar. Godkänn, avvisa, ångra eller gör om varje blockändring var för sig.',
    listing_first_run: 'Öppna delade anteckningar',
    panel_proposals: 'Ändringsförslag',
    panel_settings: 'Delade anteckningar',
    action_review_proposals: 'Granska ändringsförslag',
    command_open_notes: 'Öppna delade anteckningar',
    tool_notes_read_title: 'Läs delad anteckning',
    tool_notes_propose_title: 'Föreslå anteckningsändring',
    tool_notes_resolve_title: 'Avgör anteckningsförslag',
    perm_sessions_read_reason:
      'Läs aktiv sessionskontext för att bifoga anteckningskort och kontrollera åtkomst.',
    perm_messages_write_reason:
      'Infoga eller uppdatera kortet för delad anteckning i konversationen.',
    perm_documents_read_reason:
      'Läs Markdown-dokument för att beräkna blockskillnader för förslag.',
    perm_documents_write_reason:
      'Tillämpa en föreslagen ändring i ett dokument först efter att du godkänt den.',
    'setting_agent-edits-require-review_label':
      'Agentändringar kräver granskning',
    'setting_agent-edits-require-review_help':
      'Behåll agentändringar som förslag tills en deltagare godkänner dem.',
    'setting_autosave-delay-ms_label': 'Fördröjning för autosparning (ms)',
    'setting_max-proposal-bytes_label': 'Maximal förslagsstorlek (byte)',
    ui_accept: 'Godkänn',
    ui_reject: 'Avvisa',
    ui_undo: 'Ångra',
    ui_redo: 'Gör om',
    ui_status_pending: 'Föreslagen',
    ui_status_accepted: 'Godkänd',
    ui_status_rejected: 'Avvisad',
    ui_status_undone: 'Ångrad',
    ui_empty: 'Inga ändringsförslag för den här anteckningen ännu',
    ui_resolved_by: 'Avgjort av {{actor}}',
    error_proposal_stale: 'Anteckningen ändrades efter att förslaget skapades.',
    error_proposal_not_pending:
      'Det här förslaget väntar inte längre på beslut.',
    error_version_conflict:
      'Förslaget har ändrats. Läs in det på nytt innan du fortsätter.',
    error_nothing_to_undo:
      'Det här förslaget har ingen godkänd ändring att ångra.',
    error_undo_conflict:
      'En senare ändring har redigerat samma block. Selektiv ångring är blockerad.',
    error_forbidden:
      'Du saknar redigeringsbehörighet för den här anteckningen.',
    error_proposal_too_large:
      'Förslaget överskrider den konfigurerade storleksgränsen.',
    diag_missing_sessions_read:
      'Delade anteckningar kräver sessions.read för att läsa anteckningskontexten.',
  },
  extSideChat: {
    card_name: 'Sidokonversation',
    card_summary:
      'Förgrena konversationen vid aktuellt meddelande och fortsätt bredvid.',
    card_description:
      'Kommandot /side kopierar konversationen fram till det aktuella meddelandet till en sidokonversation bredvid huvudsamtalet. Svara i sidogrenen och återvänd när som helst utan att ändra huvudsamtalet.',
    help_overview:
      'Kör /side eller välj ”Förgrena här” på ett meddelande. Sidokonversationen behåller en länk till källmeddelandet; om tillägget inaktiveras stängs sidopanelen medan skapade konversationer finns kvar.',
    listing_first_run: 'Starta en sidokonversation (/side)',
    command_side: 'Sidokonversation (/side)',
    keyword_side: 'sido',
    keyword_branch: 'förgrena',
    action_branch_here: 'Förgrena här till sidokonversation',
    panel_side_pane: 'Sidokonversation',
    panel_side_list: 'Sidokonversationer',
    panel_settings: 'Sidokonversation',
    tool_side_branch_title: 'Förgrena till sidokonversation',
    perm_sessions_read_reason:
      'Läs källkonversationens historik fram till förgreningsmeddelandet.',
    perm_sessions_start_reason: 'Skapa en ny sidokonversation som ägs av dig.',
    perm_sessions_write_reason:
      'Skicka svar i sidokonversationen utan att ändra huvudsamtalet.',
    'setting_list-visible-rows_label': 'Synliga rader i sidolistan',
    'setting_list-visible-rows_help':
      'Hur många sidokonversationer som visas innan rullning, från 1 till 25.',
    'setting_auto-focus-side_label': 'Fokusera sidopanelen efter /side',
    'setting_auto-focus-side_help':
      'Flytta markörfokus automatiskt till sidokonversationens inmatningsfält.',
    'setting_max-links-per-source_label':
      'Max antal sidogrenar per konversation',
    'setting_max-links-per-source_help':
      'Gräns för sparade sidolänkar per källkonversation, från 1 till 100.',
    ui_backlink: 'Förgrenad från {{sourceId}} vid meddelande {{messageId}}',
    ui_return_main: 'Tillbaka till huvudsamtalet',
    ui_reply_placeholder: 'Svara i sidokonversationen…',
    ui_reply_aria: 'Svarsmeddelande i sidokonversation',
    ui_send_reply: 'Skicka',
    ui_empty_list:
      'Inga sidokonversationer har förgrenats från det här samtalet ännu.',
    ui_open_side: 'Öppna',
    ui_no_active_side:
      'Kör /side på ett konversationsmeddelande för att öppna en sidogren.',
    ui_diag_ok: 'Sidokonversation fungerar som det ska.',
    error_no_turn:
      'Den här konversationen har inga meddelanden att förgrena från.',
    error_side_source:
      'En sidokonversation kan inte starta en ny sidokonversation.',
    error_subagent_source:
      'En underagentkonversation kan inte starta en sidokonversation.',
    error_create_failed: 'Kunde inte skapa sidokonversationen. Försök igen.',
    error_permission_denied:
      'Nödvändiga sessionsbehörigheter saknas för sidokonversationer.',
    error_invalid_settings:
      'Inställningarna för sidokonversation ligger utanför tillåtna gränser.',
  },
  extSpecialists: {
    card_name: 'Specialister',
    card_summary:
      'Fristående katalog med specialistassistenter som har isolerade konversationer, projektroller och eget minne.',
    card_description:
      'Skapa dedikerade specialister för återkommande arbetsområden. Varje specialist har egna isolerade instruktioner, privat minne, kopplade projekt och en egen konversationslista. Om du inaktiverar tillägget återställs standardnavigeringen för Agenter medan alla konversationer och sparade data bevaras.',
    help_overview:
      'Att inaktivera Specialister återställer standardnavigeringen utan att konversationer eller specialistminnen försvinner. Att ta bort tilläggsdata rensar lagrade specialistposter separat.',
    listing_first_run: 'Öppna Specialister',
    panel_specialists: 'Specialister',
    panel_settings: 'Specialister',
    action_assign_specialist: 'Tilldela specialist',
    command_new_specialist: 'Skapa specialist',
    tool_read_state_title: 'Läs specialiststatus',
    tool_update_state_title: 'Uppdatera specialiststatus',
    perm_sessions_read_reason:
      'Lista och avgränsa agentkonversationer per specialist.',
    perm_sessions_write_reason:
      'Koppla och arkivera konversationer som hör till en specialist.',
    perm_sessions_start_reason:
      'Starta nya konversationer med den valda specialistens instruktioner.',
    perm_profile_read_reason:
      'Håll specialistkataloger och minnen avgränsade till den aktiva profilen.',
    'setting_auto-complete-days_label':
      'Markera inaktiva specialistkonversationer som klara efter (dagar)',
    'setting_auto-archive-enabled_label':
      'Arkivera avslutade konversationer automatiskt',
    'setting_auto-archive-days_label':
      'Arkivera avslutade konversationer efter (dagar)',
    ui_empty: 'Inga specialister har skapats i den här profilen ännu',
    ui_projects: 'Kopplade projekt',
    ui_conversations: 'Konversationer',
    error_project_already_owned:
      'Det här projektet har redan en ägande specialist.',
    error_state_conflict:
      'Specialistens status ändrades samtidigt. Läs in igen och försök på nytt.',
    error_memory_full: 'Specialistminnet är begränsat till 3 000 tecken.',
    error_settings_invalid_json:
      'Specialistinställningarna måste vara ett giltigt JSON-objekt.',
    error_session_unbound:
      'Den här konversationen är inte kopplad till någon specialist.',
    diag_missing_sessions_read:
      'Specialister kräver sessions.read för att isolera konversationer per specialist.',
  },
  extSubagentClaudeCode: {
    card_name: 'Claude Code-underagent',
    card_summary: 'Delegera en uppgift till Claude Code.',
    card_description:
      'Överlämna en fristående uppgift till en ny, icke-sparad Claude Code-körning i sessionsmappen. Delegeringar delar ingen historik och stderr kommer aldrig in i sessionen.',
    help_overview:
      'Varje uppgift körs en gång i en ny process utan sessionssparning. Uppgifter delar ingen historik. Filer som ändrats före en avbrytning återställs inte.',
    listing_task: 'Delegera en uppgift till Claude Code',
    listing_example:
      'Kör två isolerade Claude Code-delegeringar utan delad historik och utan stderr-läckage.',
    listing_cap_one_shot: 'Ny icke-sparad process per delegerad uppgift',
    listing_cap_no_history: 'Ingen delad historik och inget stderr-läckage',
    listing_cap_isolation:
      'Tydligt autentiseringsavslag; inga Rox-token eller extra dataåtkomster',
    listing_first_run: 'Avbryt aktiv Claude Code-delegering',
    kw_claude: 'claude',
    kw_subagent: 'underagent',
    kw_delegate: 'delegera',
    kw_cancel: 'avbryt',
    tool_subagent_claude_code_title: 'Claude Code-underagent',
    adapter_claude_title: 'Headless CLI-adapter för Claude Code',
    command_cancel_delegation: 'Avbryt Claude Code-delegering',
    panel_settings: 'Claude Code-underagent',
    perm_sessions_read_reason:
      'Kontrollera åtkomst till den anropande sessionen och registrera delegeringshärkomst.',
    perm_process_launch_reason:
      'Starta den tillåtna Claude Code CLI-binären på din dator för varje delegerad uppgift.',
    perm_agents_delegate_reason:
      'Delegera en fristående uppgift från den aktuella agentsessionen.',
    'setting_executable-path_label': 'Sökväg till Claude Code CLI',
    'setting_executable-path_help':
      'Måste peka på en tillåten claude-binär på sessionsdatorn.',
    setting_model_label: 'Modell',
    setting_model_help:
      'Lämna tomt för att använda Claude Codes egna modellinställningar.',
    'setting_permission-mode_label': 'Behörighetsläge',
    'setting_permission-mode_help':
      'Icke-interaktivt behörighetsläge för headless-körningar av Claude Code.',
    'setting_permission-mode_dont-ask': 'Neka allt som inte redan är tillåtet',
    'setting_permission-mode_accept-edits':
      'Godkänn filändringar, neka övriga förfrågningar',
    'setting_permission-mode_auto': 'Låt Claude Codes klassificerare avgöra',
    'setting_permission-mode_plan': 'Planera endast och returnera planen',
    'setting_permission-mode_bypass':
      'Hoppa över behörighetskontroller (kräver datorns behörighetsförbikoppling)',
    'setting_dispose-grace-ms_label': 'Avstängningsfrist (ms)',
    'setting_dispose-grace-ms_help':
      'Väntetid innan en avbruten Claude Code-process tvångsavslutas (500–30000).',
    ui_status_running: 'Körs',
    ui_status_completed: 'Slutförd',
    ui_status_error: 'Misslyckades',
    ui_status_aborted: 'Avbruten',
    ui_cancel: 'Avbryt',
    ui_cancel_requested:
      'Avbrytning begärd för den delegerade Claude Code-uppgiften.',
    ui_no_active_delegation: 'Ingen aktiv Claude Code-delegering att avbryta.',
    aria_delegation_card: 'Resultat för delegering till Claude Code-underagent',
    aria_cancel_delegation: 'Avbryt den här delegerade Claude Code-uppgiften',
    aria_settings_page: 'Inställningar för Claude Code-underagent',
    diag_sessions_read_missing: 'Behörigheten sessions.read har återkallats.',
    diag_process_launch_missing:
      'Behörigheten process.launch har inte beviljats på den här datorn.',
    diag_executable_invalid:
      'Sökvägen måste peka på den tillåtna claude-CLI-binären.',
    diag_grace_invalid:
      'Avstängningsfristen måste vara mellan 500 och 30000 ms.',
    error_executable_missing: 'Claude Code CLI hittades inte på {{path}}.',
    error_not_signed_in:
      'Claude Code är inte inloggat på den här datorn. Logga in och försök igen.',
    error_failed:
      'Claude Code stoppade innan något svar gavs ({{stage}}, {{category}}).',
    error_aborted: 'Den delegerade Claude Code-uppgiften avbröts.',
    error_executor_unavailable: 'Den här sessionen har ingen ansluten dator.',
  },
  extSubagentCodex: {
    card_name: 'Codex-underagent',
    card_summary: 'Delegera en uppgift till Codex via dess app-server.',
    card_description:
      'Överlämna en fristående uppgift till en ny Codex-körning i sessionsmappen. Sessionen får bara tillbaka det slutliga svaret eller ett kort felmeddelande. Codex använder sin egen inloggning och sina egna inställningar.',
    help_overview:
      'Varje uppgift körs en gång i en tillfällig Codex-tråd. Det finns ingen uppföljning och inget återupptagande. Avbryt stoppar endast den delegerade uppgiften.',
    listing_task: 'Delegera en uppgift till Codex',
    listing_example:
      'Kör en avgränsad uppgift i en tillfällig Codex-tråd och returnera endast slutsvaret.',
    listing_cap_one_shot: 'Tillfällig engångstråd via app-server per uppgift',
    listing_cap_cancel: 'Avbryt stoppar endast den delegerade körningen',
    listing_cap_isolation:
      'Inga Rox-token eller extra dataåtkomster skickas till underprocessen',
    listing_first_run: 'Avbryt aktiv Codex-delegering',
    kw_codex: 'codex',
    kw_subagent: 'underagent',
    kw_delegate: 'delegera',
    kw_cancel: 'avbryt',
    tool_subagent_codex_title: 'Codex-underagent',
    adapter_codex_title: 'App-serveradapter för Codex CLI',
    command_cancel_delegation: 'Avbryt Codex-delegering',
    panel_settings: 'Codex-underagent',
    perm_sessions_read_reason:
      'Kontrollera åtkomst till den anropande sessionen och registrera delegeringshärkomst.',
    perm_process_launch_reason:
      'Starta den tillåtna Codex CLI-binären på din dator för varje delegerad uppgift.',
    perm_agents_delegate_reason:
      'Delegera en fristående uppgift från den aktuella agentsessionen.',
    'setting_executable-path_label': 'Sökväg till Codex CLI',
    'setting_executable-path_help':
      'Måste peka på en tillåten codex-binär på sessionsdatorn.',
    setting_model_label: 'Modell',
    setting_model_help:
      'Lämna tomt för att använda Codex egna modellinställningar.',
    'setting_permission-mode_label': 'Godkännandeläge',
    'setting_permission-mode_help':
      'Icke-interaktiv godkännandepolicy som skickas till Codex thread/start.',
    'setting_permission-mode_never':
      'Fråga aldrig (blockerade åtgärder misslyckas i Codex)',
    'setting_permission-mode_approve':
      'Låt Codex granska sina egna förfrågningar',
    'setting_permission-mode_bypass':
      'Hoppa över godkännanden och sandlåda (kräver datorns behörighetsförbikoppling)',
    'setting_dispose-grace-ms_label': 'Avstängningsfrist (ms)',
    'setting_dispose-grace-ms_help':
      'Väntetid innan en avbruten Codex-process tvångsavslutas (500–30000).',
    ui_status_running: 'Körs',
    ui_status_completed: 'Slutförd',
    ui_status_error: 'Misslyckades',
    ui_status_aborted: 'Avbruten',
    ui_cancel: 'Avbryt',
    ui_cancel_requested:
      'Avbrytning begärd för den delegerade Codex-uppgiften.',
    ui_no_active_delegation: 'Ingen aktiv Codex-delegering att avbryta.',
    aria_delegation_card: 'Resultat för delegering till Codex-underagent',
    aria_cancel_delegation: 'Avbryt den här delegerade Codex-uppgiften',
    aria_settings_page: 'Inställningar för Codex-underagent',
    diag_sessions_read_missing: 'Behörigheten sessions.read har återkallats.',
    diag_process_launch_missing:
      'Behörigheten process.launch har inte beviljats på den här datorn.',
    diag_executable_invalid:
      'Sökvägen måste peka på den tillåtna codex-CLI-binären.',
    diag_grace_invalid:
      'Avstängningsfristen måste vara mellan 500 och 30000 ms.',
    error_executable_missing: 'Codex CLI hittades inte på {{path}}.',
    error_not_signed_in:
      'Codex är inte inloggat på den här datorn. Kör codex login och försök igen.',
    error_failed:
      'Codex stoppade innan något svar gavs ({{stage}}, {{category}}).',
    error_aborted: 'Den delegerade Codex-uppgiften avbröts.',
    error_executor_unavailable: 'Den här sessionen har ingen ansluten dator.',
  },
  extTeamTasks: {
    card_name: 'Teamuppgifter',
    card_summary:
      'Delegera en uppgift till en agent från en förinställning och följ körningen direkt på uppgiften.',
    card_description:
      'Lägger till åtgärden Delegera med återanvändbara förinställningar, en panel med kopplade agentkörningar på varje uppgift och en åtgärd som öppnar körningsresultatet bredvid uppgiften. En delegering startar en körning.',
    listing_task: 'Delegera uppgifter till agenter',
    listing_first_run: 'Delegera aktuell uppgift',
    action_delegate_task: 'Delegera till agent',
    action_attach_to_task: 'Koppla till öppen uppgift',
    action_open_result_beside: 'Öppna resultat bredvid',
    action_detach: 'Koppla bort',
    panel_task_runs: 'Agentkörningar',
    panel_empty: 'Inga agentkörningar på den här uppgiften ännu.',
    panel_presets: 'Delegeringsförinställningar',
    presets_empty: 'Inga förinställningar ännu.',
    command_delegate_current_task: 'Delegera aktuell uppgift till agent',
    setting_delegation_presets_label: 'Delegeringsförinställningar',
    setting_delegation_presets_help:
      'Varje förinställning anger en agentkollega och valfria instruktioner. Delegera använder den första förinställningen.',
    setting_advance_status_label: 'Flytta uppgiften till Pågår vid delegering',
    perm_tasks_read_reason: 'Visa uppgiften och dess kopplade agentkörningar.',
    perm_tasks_write_reason:
      'Ändra uppgiftens status och koppla körningar till uppgiften.',
    perm_sessions_read_reason: 'Visa aktuell körningsstatus på uppgiften.',
    perm_sessions_start_reason:
      'Starta en agentkörning för en delegerad uppgift.',
    status_starting: 'Startar',
    status_working: 'Arbetar',
    status_idle: 'Inaktiv',
    status_completed: 'Slutförd',
    status_failed: 'Misslyckades',
    toast_delegated: 'Delegerad med förinställningen {{preset}}',
    toast_attached: 'Sessionen kopplades till uppgiften',
    error_preset_not_found:
      'Skapa en delegeringsförinställning i inställningarna först.',
    error_no_current_task: 'Öppna en uppgift först.',
    error_session_not_attached:
      'Den här uppgiften har ingen agentkörning ännu.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Läs dokument och tabeller från Tencent Docs i Rox via den officiella MCP-servern.',
    card_description:
      'Anslut ditt Tencent Docs-konto. Agenten läser de dokument och tabeller du kan öppna. Redigering förblir avstängd tills du byter åtkomstläge till läs- och skrivåtkomst.',
    listing_first_run: 'Anslut Tencent Docs',
    account_title: 'Tencent Docs-konto',
    tool_read_table_title: 'Läs tabell i Tencent Docs',
    tool_call_tool_title: 'Anropa MCP-verktyg för Tencent Docs',
    action_connect: 'Anslut Tencent Docs',
    action_reconnect: 'Anslut igen',
    action_sign_out: 'Logga ut',
    action_retry: 'Försök igen',
    action_cancel: 'Avbryt',
    action_open: 'Öppna auktoriseringssida',
    status_connected: 'Ansluten',
    status_disconnected: 'Inte ansluten',
    status_connecting: 'Ansluter',
    status_reconnect: 'Återanslut',
    status_unavailable: 'Otillgänglig',
    mode_read_only: 'Endast läsning',
    mode_read_write: 'Läs- och skrivåtkomst',
    setting_access_mode_label: 'Åtkomstläge',
    setting_access_mode_help:
      'Endast läsning blockerar alla redigeringsverktyg innan något API-anrop lämnar Rox.',
    perm_network_reason:
      'Nå den officiella MCP-servern för Tencent Docs på docs.qq.com.',
    perm_read_reason: 'Läs dokument och tabeller som ditt konto kan öppna.',
    perm_connect_reason:
      'Logga in på Tencent Docs via din MCP-anslutning i Rox.',
    error_read_only:
      'Läget Endast läsning är aktiverat. Redigeringen stoppades innan någon begäran skickades till Tencent Docs.',
    error_unknown_tool:
      'Det här verktyget är inte klassat som skrivskyddat och blockeras därför i läget Endast läsning.',
    error_auth_incomplete: 'Auktoriseringen slutfördes inte. Försök igen.',
    error_unavailable: 'Tencent Docs kan inte nås just nu.',
    help_sign_out:
      'Att logga ut tar bort godkännandet som lagrats i Rox. Tencent Docs har ingen återkallningsslutpunkt, så ta även bort appen i dina inställningar för Tencent Docs.',
    help_browser: 'Slutför auktoriseringen i en webbläsare på den här datorn.',
  },
  extThemeCheck: {
    card_name: 'Temakontroll',
    card_summary:
      'Förhandsgranska Rox designtoken, ytor, tillstånd och WCAG-kontrast utan att ändra ditt huvudtema.',
    card_description:
      'Visar Rox semantiska token, exempelytor och interaktiva tillstånd tillsammans med WCAG-kontrastvärden för varje par. Din aktiva temainställning ändras aldrig; när du stänger förhandsgranskningen återställs alla ursprungliga token.',
    help_overview:
      'Stäng förhandsgranskningspanelen eller inaktivera tillägget för att omedelbart återställa ditt ursprungliga tema.',
    listing_first_run: 'Öppna Temakontroll',
    panel_theme_check: 'Temakontroll',
    panel_settings: 'Temakontroll',
    command_open_theme_check: 'Öppna Temakontroll',
    perm_profile_read_reason:
      'Läs profilens temakatalog för att förhandsgranska token och beräkna kontrast.',
    setting_threshold_label: 'Kontrastgräns',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label':
      'Förhandsgranska i hela aktuella fönstret',
    'setting_apply-preview-to-app_help':
      'Förhandsgranska tillfälligt token på fönsterroten tills panelen stängs.',
    'setting_include-large-text_label':
      'Kontrollera även par för stor text (3.0:1)',
    ui_surfaces: 'Ytor och tillstånd',
    ui_token_sheet: 'Kontrastöversikt för token',
    ui_problems: 'Kontrastproblem',
    ui_no_problems: 'Alla kontrollerade tokenpar uppfyller kravet',
    ui_low_contrast: 'Låg kontrast: {{ratio}} av kravet {{threshold}}',
    ui_close_preview: 'Stäng förhandsgranskning',
    error_theme_invalid:
      'Det här temat klarade inte ThemeV3-valideringen och kan inte förhandsgranskas.',
    error_color_unparsed: 'Det här färgvärdet kunde inte tolkas.',
    error_owner_conflict:
      'En annan förhandsgranskningssession äger för närvarande fönsterförhandsgranskningen.',
    diag_preview_stuck:
      'En aktiv förhandsgranskning låg fortfarande öppen och kan återställas säkert.',
  },
  extVoiceInput: {
    card_name: 'Röstinmatning',
    card_summary:
      'Diktera i valfritt utkast med lokal taligenkänning eller godkänd transkribering i Rox moln.',
    card_description:
      'Lägger till val av leverantör (lokal skrivbordsigenkänning eller Rox moln /dictation/transcribe), mikrofonväljare och transkribering av ljudfiler direkt in i ditt aktiva utkast. Utan din tillåtelse förblir mikrofonen avstängd och inget ljud lämnar din enhet.',
    help_overview:
      'Leverantören väljs innan inspelningen startar och växlar aldrig i tysthet till molnet om lokal igenkänning misslyckas.',
    listing_first_run: 'Transkribera en ljudfil till utkast',
    panel_settings: 'Röstinmatning',
    command_transcribe_file: 'Transkribera ljudfil till utkast',
    action_dictate: 'Diktera till utkast',
    adapter_local_recognizer: 'Lokal taligenkännare',
    perm_files_read_reason: 'Läs en ljudfil som du väljer för transkribering.',
    perm_network_connect_reason:
      'Skicka ljud till /dictation/transcribe enbart med ditt uttryckliga molnsamtycke.',
    perm_connections_use_reason:
      'Använd den godkända dikteringsslutpunkten i Rox moln.',
    perm_profile_read_reason: 'Läs profilens inställningar för röstinmatning.',
    setting_provider_label: 'Igenkänningsleverantör',
    setting_language_label: 'Språk (ISO 639-1 eller auto)',
    setting_device_label: 'Mikrofonenhet',
    setting_cloud_consent_label:
      'Tillåt uppladdning av ljud till Rox moln (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Avstängt som standard. Utan samtycke lämnar inget ljud din enhet.',
    provider_auto: 'Automatisk (lokalt först)',
    provider_local: 'På den här datorn',
    provider_cloud: 'Rox moln',
    error_permission_microphone:
      'Mikrofonåtkomst är avstängd. Tillåt den för att diktera.',
    error_permission_upload:
      'Molnuppladdning av ljud är avstängd. Lämna samtycke eller byt till lokal igenkänning.',
    error_recording_too_long:
      'Inspelningen överskrider gränsen på 299 sekunder.',
    error_recording_too_large: 'Inspelningen överskrider gränsen på 8 MiB.',
    error_model_missing: 'Den lokala talmodellen är inte förberedd ännu.',
    diag_no_provider_ready:
      'Varken lokal modell eller godkänd molnuppladdning är aktiverad.',
    ui_transcript_inserted: 'Transkriberingen infogades i utkastet',
  },
  extWorkCost: {
    card_name: 'Arbetskostnad',
    card_summary:
      'Kostnad för ett steg, en hel session och dess underuppgifter.',
    card_description:
      'Visar vad varje steg i en agentsession kostade, sessionens totalsumma och totalen inklusive underuppgifter. Varje siffra anger tariffversion och valuta samt delar upp cachelagrade token. En delad underuppgift räknas bara en gång. Modeller utan känt pris markeras tydligt som oprissatta.',
    help_overview:
      'Siffrorna kommer uteslutande från Rox användnings- och gällande prisposter. De utgör inte en faktura.',
    listing_first_run: 'Öppna arbetskostnad',
    panel_cost: 'Arbetskostnad',
    panel_settings: 'Arbetskostnad',
    action_show_cost: 'Visa arbetskostnad',
    tool_cost_status_title: 'Granska sessionens arbetskostnad',
    perm_sessions_read_reason:
      'Läs din agentsessions användningsposter, gällande tariffversion och länkar till undersessioner.',
    perm_profile_read_reason:
      'Läs profilens prismetadata och inställningar för visningsvaluta.',
    'setting_show-chip_label': 'Visa kostnadsbricka',
    'setting_chip-shows_label': 'Brickan visar',
    'setting_chip-shows_total_step': 'Totalt och senaste steg',
    'setting_chip-shows_total': 'Endast totalt',
    'setting_display-currency_label': 'Visningsvaluta',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Växelkurs mot USD (manuell)',
    'setting_session-budget-usd_label': 'Sessionsbudget (USD)',
    'setting_budget-includes-children_label':
      'Räkna in underuppgifter i budgeten',
    'setting_budget-alerts_label': 'Budgetvarningar vid 80 % och 100 %',
    'setting_show-cache-split_label':
      'Visa kostnadsuppdelning för cachelagrade token',
    label_unpriced: 'Pris okänt',
    label_partial: 'Delvis: vissa anrop saknar pris',
    label_tariff_version: 'Tariffversion {{version}}',
    label_session_total: 'Session: {{amount}} {{currency}}',
    label_family_total: 'Med underuppgifter: {{amount}} {{currency}}',
    label_cache_split:
      'Cache läsning {{read}} / skrivning {{write}} {{currency}}',
    error_permission_denied:
      'Åtkomst till användningsposter har inte beviljats.',
    error_pricing_unavailable:
      'Tariffen kunde inte läsas. Visar token utan kostnad.',
  },
  extWorkProgress: {
    card_name: 'Arbetsförlopp',
    card_summary: 'Uppgiftsträd och schemalagda rapporter för agentarbete.',
    card_description:
      'Visar vad en agent arbetar med och vad den har slutfört. Uppgiftsträdet och förloppsindikatorn följer sessionen. Schemalagda rapporter dokumenterar vad som ändrats under varje period.',
    help_overview:
      'Agenten publicerar sitt uppgiftsträd med ett verktyg och markerar uppgifter som klara under arbetets gång. En kodagents sessionsplan visas i samma träd. Rapporter är avstängda tills du aktiverar delen Schemalagda rapporter.',
    listing_first_run: 'Öppna förloppspanelen',
    part_reports: 'Schemalagda rapporter',
    panel_progress: 'Förlopp',
    panel_settings: 'Arbetsförlopp',
    command_open_panel: 'Öppna arbetsförlopp',
    tool_progress_plan_title: 'Publicera uppgiftsträd',
    tool_progress_update_title: 'Uppdatera uppgiftsstatus',
    tool_progress_read_title: 'Läs uppgiftsträd',
    perm_sessions_read_reason:
      'Kontrollera att du kan öppna sessionen och läs dess plan.',
    perm_model_call_reason:
      'Skriv en kort rapport per period med sessionens modell. Debiteras sessionsägaren. Används bara när Schemalagda rapporter är på.',
    'setting_report-intervals_label': 'Rapportintervall (minuter)',
    'setting_report-intervals_help':
      'Ett till fem stigande värden, från 15 till 10080.',
    'setting_max-tasks_label': 'Uppgifter per session',
    'setting_max-tasks_help':
      'Övre gräns för uppgifter i ett sessionsträd, 1 till 1000.',
    'setting_auto-open_label':
      'Öppna panelen när en session får ett uppgiftsträd',
    ui_empty: 'Inget uppgiftsträd för den här sessionen ännu',
    ui_progress: '{{done}} av {{total}} klara',
    ui_percent: '{{percent}} %',
    ui_reports: 'Rapporter',
    ui_no_reports: 'Inga rapporter ännu',
    ui_report_period: '{{level}}: {{start}} till {{end}}',
    ui_status_pending: 'Väntar',
    ui_status_active: 'Pågår',
    ui_status_done: 'Klar',
    ui_status_blocked: 'Blockerad',
    ui_status_retired: 'Avslutad',
    ui_intervals_invalid:
      'Ange ett till fem stigande värden från 15 till 10080',
    ui_save: 'Spara',
    ui_saved: 'Sparat',
    ui_open_session_first: 'Öppna en agentsession för att se dess förlopp',
    error_not_found:
      'Sessionen hittades inte eller är inte tillgänglig för dig',
    error_permission_denied: 'Tillägget saknar behörighet för detta',
  },
  extWorkspaceEditor: {
    card_name: 'Arbetsyteredigerare',
    card_summary:
      'Filträd, sökning, flikar och säker sparning för en sessions arbetskopia.',
    card_description:
      'Öppna arbetskopian bakom en agentsession. Bläddra i filträdet, sök i text över filer, ha filer öppna i flikar och redigera dem. Vid sparning kontrolleras filrevisionen och sparningen stoppas om någon annan ändrat filen.',
    help_revision: 'Varje sparning jämför filen med den version du öppnade.',
    listing_first_run: 'Sök i arbetsytefiler',
    panel_workspace_files: 'Arbetsytefiler',
    panel_workspace_browser: 'Arbetsyteutforskare',
    panel_settings: 'Inställningar för Arbetsyteredigerare',
    command_search_in_files: 'Sök i arbetsytefiler',
    command_go_to_file: 'Gå till arbetsytefil',
    action_open_in_editor: 'Öppna i redigerare',
    action_save: 'Spara',
    tool_workspace_files_title: 'Arbetsytefiler',
    adapter_workspace_files: 'Körningsadapter för arbetsytefiler',
    perm_sessions_read_reason:
      'Identifiera den aktiva sessionen och dess arbetskopia.',
    perm_files_read_reason:
      'Visa filträdet för sessionens arbetsyta, öppna filer och sök i deras text.',
    perm_files_write_reason:
      'Spara en fil i sessionens arbetsyta när dess revision fortfarande stämmer.',
    'setting_excluded-directories_label': 'Uteslutna kataloger',
    'setting_show-hidden_label': 'Visa punktfiler',
    label_editor_buffer: 'Filinnehåll',
    state_no_open_file: 'Välj en fil i arbetsyträdet för att öppna den.',
    conflict_title: 'Filen har ändrats på disken',
    conflict_body: 'Någon ändrade den här filen efter att du öppnade den.',
    conflict_reload: 'Läs in igen',
    conflict_overwrite: 'Skriv över',
    error_path_escape: 'Den här sökvägen ligger utanför arbetsytan.',
    error_too_large: 'Filer över 4 MB öppnas skrivskyddade.',
    error_search_truncated: 'Sökningen stoppades vid 2 000 träffar.',
    error_regex_timeout: 'Det här mönstret tog för lång tid och stoppades.',
  },
  extensionHost: {
    off: 'Det här tillägget är avstängt',
    failed: 'Tillägget misslyckades',
    textVersionShow: 'Visa textversion',
    textVersionHide: 'Dölj textversion',
  },
  extensions: {
    title: 'Tillägg',
    tabBrowse: 'Bläddra',
    tabInstalled: 'Installerade',
    tabUpdates: 'Uppdateringar',
    tabProfiles: 'Profiler',
    tabsLabel: 'Sektioner för Tillägg',
    back: 'Tillbaka',
    searchPlaceholder: 'Sök efter namn eller uppgift',
    searchLabel: 'Sök tillägg',
    collectionsLabel: 'Samlingar',
    collectionAll: 'Alla tillägg',
    collectionAgents: 'Arbeta med agenter',
    collectionDocsAndTasks: 'Dokument och uppgifter',
    collectionDevAndDiagnostics: 'Utveckling och diagnostik',
    resultsCount: {
      one: '{{count}} tillägg',
      other: '{{count}} tillägg',
    },
    cardActions: 'Åtgärder för {{name}}',
    stateRevoked: 'Återkallat',
    stateNoAccess: 'Ingen åtkomst',
    stateUnsupported: 'Stöds inte på den här enheten',
    stateNotInstalled: 'Inte installerat',
    stateFaulty: 'Fungerar inte',
    stateRestartPending: 'Omstart krävs',
    stateNeedsConnection: 'Kräver anslutning',
    stateUpdateAvailable: 'Uppdatering tillgänglig',
    stateInstalledOff: 'Av',
    stateActive: 'Aktivt',
    install: 'Installera',
    installNamed: 'Installera {{name}}',
    enable: 'Slå på',
    enableNamed: 'Slå på {{name}}',
    disable: 'Stäng av',
    enabledToggle: '{{name}} är på i den här profilen',
    connect: 'Anslut',
    connectNamed: 'Anslut {{name}}',
    update: 'Uppdatera',
    updateNamed: 'Uppdatera {{name}}',
    restart: 'Starta om Rox',
    open: 'Öppna',
    openNamed: 'Öppna {{name}}',
    remove: 'Ta bort',
    removeNamed: 'Ta bort {{name}}',
    rollback: 'Återställ tidigare version',
    rollbackTo: 'Återställ till {{version}}',
    recheck: 'Kontrollera igen',
    recheckNamed: 'Kontrollera {{name}} igen',
    retry: 'Försök igen',
    cancel: 'Avbryt',
    close: 'Stäng',
    requestAccess: 'Be en administratör om åtkomst',
    sectionWhat: 'Vad det gör',
    task: 'Uppgift det löser',
    example: 'Exempel',
    sectionCapabilities: 'Funktioner och plattformsgränser',
    platformsCaption: 'Var det fungerar',
    columnPlatform: 'Plattform',
    columnSupport: 'Stöd',
    supportFull: 'Fungerar fullt ut',
    supportPartial: 'Fungerar med begränsningar',
    supportNone: 'Fungerar inte',
    platformWeb: 'Webb',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Behörigheter',
    sectionSettings: 'Inställningar',
    permissionsHint:
      'Behörigheter låter tillägget agera med dina rättigheter. Det får aldrig rättigheter som du själv saknar.',
    permissionReason: 'Varför: {{reason}}',
    permissionScope: 'Omfattning: {{scope}}',
    permissionRequired: 'Krävs',
    permissionOptional: 'Valfri',
    permissionGranted: 'Beviljad',
    permissionNotGranted: 'Inte beviljad',
    permissionRevoked: 'Återkallad',
    permissionDenied: 'Nekad',
    permissionPending: 'Väntar på samtycke',
    permissionRevoke: 'Återkalla',
    permissionRevokeNamed: 'Återkalla ”{{permission}}” från {{name}}',
    noPermissions: 'Inga behörigheter krävs',
    sectionDependencies: 'Beroenden och anslutningar',
    noDependencies: 'Inga beroenden eller anslutningar',
    connectionRequired: '{{name}}: nödvändig anslutning',
    dependencyOptional: '{{name}} (valfri)',
    sectionVersions: 'Versioner och ändringar',
    versionCurrent: 'Installerad',
    versionRevoked: 'Återkallad',
    firstRelease: 'Första versionen',
    publishedOn: 'Publicerad {{date}}',
    sectionSource: 'Källa',
    publisher: 'Utgivare av anpassning',
    publisherVerified: 'Verifierad utgivare',
    origin: 'Baserat på',
    originCleanRoom: 'Skrivet utifrån funktionsbeskrivning',
    originOriginal: 'Skrivet för Rox',
    license: 'Licens',
    version: 'Version',
    contentHash: 'Versionshash',
    signatureVerified: 'Signatur verifierad',
    signatureUnverified:
      'Signaturen kunde inte verifieras. Installationen är blockerad.',
    sectionHealth: 'Status och diagnostik',
    healthOk: 'Fungerar',
    healthDegraded: 'Fungerar med problem',
    healthFailed: 'Fungerar inte',
    healthLastCheck: 'Senast kontrollerad {{time}}',
    healthErrorCode: 'Felkod {{code}}',
    lastOperation: 'Senaste åtgärd {{id}}: {{status}}',
    unsupportedBanner:
      'Det här tillägget fungerar inte på den här enheten: {{reason}}',
    unsupportedNoReason: 'Det här tillägget fungerar inte på den här enheten.',
    revokedBanner: 'Den här versionen har återkallats: {{reason}}',
    policyBlocked: 'Din organisation tillåter inte det här tillägget',
    planInstallTitle: 'Installera {{name}} i profilen {{profile}}',
    planEnableTitle: 'Slå på {{name}} i profilen {{profile}}',
    planDisableTitle: 'Stäng av {{name}} i profilen {{profile}}',
    planUpdateTitle: 'Uppdatera {{name}} i profilen {{profile}}',
    planRollbackTitle: 'Återställ föregående version av {{name}}',
    planRemoveTitle: 'Ta bort {{name}} från profilen {{profile}}',
    planLoading: 'Förbereder ändringsplanen…',
    planNewDependencies: 'Installerar även',
    planPermissionsAdded: 'Nya behörigheter',
    planPermissionsRemoved: 'Behörigheter som inte längre används',
    planWidens: 'Utökade behörigheter. Ditt samtycke krävs igen.',
    planConsent: 'Jag tillåter de här behörigheterna i profilen {{profile}}',
    planAffectsSessions: 'Gäller varje session i den här profilen',
    planAffectsAgents: {
      one: '{{count}} agent använder den här profilen',
      other: '{{count}} agenter använder den här profilen',
    },
    planRestartRequired: 'Rox måste startas om för att slutföra',
    planNoRestart: 'Ingen omstart krävs',
    planDataKept:
      'Dina dokument, sessioner och din layout finns kvar. Tilläggsdata raderas bara genom en separat åtgärd.',
    planBlocked: 'Ändringen kan inte tillämpas: {{reason}}',
    confirmInstall: 'Installera',
    confirmEnable: 'Slå på',
    confirmDisable: 'Stäng av',
    confirmUpdate: 'Uppdatera',
    confirmRollback: 'Återställ',
    confirmRemove: 'Ta bort',
    progressApplying: 'Tillämpar ändringen…',
    resultInstalled: '{{name}} är installerat',
    resultEnabled: '{{name}} är på',
    resultDisabled: '{{name}} är av. Det tar inte längre emot händelser.',
    resultUpdated: '{{name}} uppdaterades till {{version}}',
    resultRolledBack: '{{name}} är tillbaka på version {{version}}',
    resultRemoved:
      '{{name}} togs bort. Dess data finns kvar tills du tar bort dem.',
    resultRestartPending: 'Sparat. Starta om Rox för att slutföra.',
    resultRestored: 'Ändringen misslyckades. Version {{version}} återställdes.',
    resultFailed: 'Ändringen misslyckades: {{reason}}',
    resultRefused: 'Ändringen nekades: {{reason}}',
    resultCancelled: 'Ändringen avbröts',
    resultUnknown: 'Resultatet är okänt. Tjänsten svarade inte.',
    checkStatus: 'Kontrollera status',
    confirmRevokeTitle: 'Återkalla den här behörigheten?',
    confirmRevokeBody:
      '{{name}} förlorar den här åtkomsten omedelbart. Funktioner som behöver den slutar fungera.',
    revokeDone: 'Behörigheten återkallades. Nya förfrågningar nekas.',
    revokeFailed: 'Kunde inte återkalla behörigheten: {{reason}}',
    profileLabel: 'Profil',
    profileInUse: 'Används av dina sessioner',
    profilePersonal: 'Personlig',
    profileTeam: 'Team',
    profileExtensionsCount: {
      one: '{{count}} tillägg på',
      other: '{{count}} tillägg på',
    },
    profileManage: 'Hantera den här profilen',
    profilesEmpty: 'Inga profiler',
    loading: 'Läser in tillägg…',
    emptyBrowseTitle: 'Katalogen är tom',
    emptyInstalledTitle: 'Inga tillägg i den här profilen',
    emptyInstalledBody: 'Bläddra i katalogen för att lägga till ett.',
    emptyUpdatesTitle: 'Allt är uppdaterat',
    emptySearchTitle: 'Inga tillägg matchar ”{{query}}”',
    loadFailed: 'Kunde inte läsa in katalogen.',
    refreshFailed: 'Kunde inte uppdatera. Visar tidigare resultat.',
    detailLoadFailed: 'Kunde inte läsa in det här tillägget.',
    detailNotFound: 'Det här tillägget finns inte i katalogen',
    error_forbidden: 'Du har inte behörighet att ändra den här profilen',
    error_not_found: 'Hittades inte',
    error_policy_denied: 'Din organisation tillåter inte detta',
    error_consent_missing: 'Samtycke saknas eller planen har ändrats',
    error_program_cannot_consent: 'Endast en person kan lämna samtycke',
    error_plan_stale: 'Profilen har ändrats. Granska planen igen.',
    error_plan_expired: 'Planen har löpt ut. Granska den igen.',
    error_release_revoked: 'Den här versionen har återkallats',
    error_release_not_bundled:
      'Den här versionen ingår inte i det här bygget av Rox',
    error_platform_unsupported: 'Stöds inte på den här enheten',
    error_rox_too_old: 'Kräver en nyare version av Rox',
    error_has_dependents: 'Andra tillägg är beroende av det',
    error_no_previous_version:
      'Det finns ingen tidigare version att återställa',
    error_operation_in_progress:
      'En annan ändring pågår. Försök igen om en stund.',
    error_not_installed: 'Inte installerat i den här profilen',
    error_unknown_package: 'Okänt tillägg',
    error_activation_failed: 'Tillägget startade inte',
    error_health_check_failed: 'Hälsokontrollen misslyckades',
    error_restore_failed: 'Den tidigare versionen kunde inte återställas',
    error_idempotency_key_reused:
      'Den här begäran har redan använts för en annan ändring',
    error_unreachable: 'Inget svar från Rox',
    error_invalid_response: 'Oväntat svar från Rox',
    error_unknown: 'Något gick fel',
  },
} as const;
