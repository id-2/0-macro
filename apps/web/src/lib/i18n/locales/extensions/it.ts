// Localized extension namespaces for `it` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Estensioni',
  persistListFilters: 'Mantieni i filtri delle liste',
  persistListFiltersDescription:
    'Conserva i filtri delle liste e l’ultima scheda selezionata al ricaricamento su questo dispositivo.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Grafico di {{series}}',
    choiceReadOnly: 'Rispondi nel tuo messaggio.',
    choiceSend: 'Invia',
    choiceSending: 'Invio…',
    choiceSent: 'Inviato',
    choiceTooLate: 'L’agente non attende più questa risposta.',
    choiceFailed: 'Impossibile inviare. Riprova.',
    textVersionShow: 'Mostra versione testuale',
    textVersionHide: 'Nascondi versione testuale',
  },
  extActionReview: {
    card_name: 'Revisione azioni',
    card_summary:
      'Valutazione del rischio da parte del modello prima di una chiamata a uno strumento.',
    card_description:
      'Prima che un agente esegua uno strumento, un modello confronta la chiamata con la tua richiesta e ne valuta il rischio. Una chiamata rischiosa attende la tua conferma. I criteri dell’host decidono sempre: un parere positivo non sblocca mai un’azione vietata.',
    help_overview:
      'Ogni revisione effettua una richiesta aggiuntiva al modello. Le regole dell’host prevalgono sempre sul revisore: una scrittura vietata resta bloccata anche se il modello consiglia di consentirla.',
    listing_task:
      'Revisiona le chiamate a strumenti rischiose prima dell’esecuzione',
    listing_example:
      'Sospendi le scritture rischiose in attesa dell’approvazione del proprietario garantendo che i rifiuti dell’host non vengano mai aggirati.',
    listing_cap_advise:
      'Classificazione consultiva del rischio (basso, medio, alto) prima dell’esecuzione dello strumento',
    listing_cap_hold:
      'La sospensione facoltativa trasforma le chiamate rischiose in richieste di conferma',
    listing_cap_host_wins:
      'I criteri dell’host prevalgono sempre: l’ok del modello non aggira mai un blocco dell’host',
    listing_first_run: 'Apri pannello Revisione azioni',
    kw_review: 'revisione',
    kw_safety: 'sicurezza',
    kw_approval: 'approvazione',
    tool_review_status_title: 'Stato revisione azioni',
    panel_review: 'Revisione azioni',
    panel_settings: 'Revisione azioni',
    perm_sessions_read_reason:
      'Ispeziona le chiamate a strumenti in sospeso e il contesto della sessione per valutare il rischio.',
    perm_model_call_reason:
      'Chiede a un modello una valutazione consultiva del rischio prima dell’esecuzione dello strumento.',
    setting_mode_label: 'Cosa fare con una chiamata rischiosa',
    setting_mode_help:
      'Scegli se un parere contrario mostra solo una nota oppure sospende la chiamata in attesa di conferma.',
    setting_mode_recommend: 'Mostra solo raccomandazione',
    setting_mode_hold: 'Mostra raccomandazione e chiedi conferma',
    'setting_reviewed-tools_label': 'Strumenti da revisionare',
    'setting_reviewed-tools_help':
      'Limita le revisioni alle chiamate di scrittura/esterne oppure revisiona ogni chiamata a strumenti.',
    'setting_reviewed-tools_write': 'Solo strumenti di scrittura ed esterni',
    'setting_reviewed-tools_all': 'Tutte le chiamate a strumenti',
    'setting_fail-closed_label':
      'Chiedi al proprietario se il revisore fallisce',
    'setting_fail-closed_help':
      'Se attivo, risposte non valide o in timeout del revisore sospendono la chiamata in attesa della conferma del proprietario.',
    ui_no_reviews:
      'Nessuna chiamata a strumento revisionata in questa sessione.',
    ui_host_wins_note:
      'Le regole di sicurezza dell’host si applicano sempre. Un consenso del modello non sblocca mai un’azione vietata.',
    ui_effective_run: 'Consentita',
    ui_effective_prompt: 'In attesa di conferma',
    ui_effective_refuse: 'Bloccata dai criteri dell’host',
    aria_review_card: 'Riepilogo esito revisione azioni',
    aria_review_panel: 'Pannello laterale revisione azioni',
    aria_settings_page: 'Impostazioni revisione azioni',
    diag_sessions_read_missing: 'L’autorizzazione sessions.read è revocata.',
    diag_model_call_missing:
      'L’autorizzazione model.call è revocata; Revisione azioni non può valutare le chiamate.',
    error_failed:
      'La revisione non si è conclusa. La chiamata attende la tua conferma.',
    error_denied: 'La revisione ha sconsigliato questa chiamata: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Bacheca attività',
    card_summary:
      'Lavoro in corso nei progetti, con stato dell’esecutore, completamento e aggiornamento dei dati.',
    card_description:
      'Visualizza il lavoro degli agenti in tutti i tuoi progetti su un’unica bacheca. Ogni scheda mostra stato della sessione, salute del runtime, avvisi che richiedono attenzione e risultati di completamento. Quando la fonte dati cade, le schede mostrano chiaramente l’ultima conferma senza falsi successi.',
    help_overview:
      'Una scheda non aggiornata mostra l’ultimo stato confermato prima della perdita della fonte. La riconnessione riallinea ogni sessione senza duplicati.',
    listing_first_run: 'Apri bacheca attività',
    panel_board: 'Bacheca attività',
    panel_session_board: 'Attività sessione',
    panel_settings: 'Bacheca attività',
    action_dismiss_attention: 'Chiudi avviso di attenzione',
    command_open_board: 'Apri bacheca attività',
    keyword_board: 'bacheca',
    keyword_status: 'stato',
    tool_show_title: 'Mostra istantanea bacheca attività',
    perm_sessions_read_reason:
      'Legge lo stato e i risultati di completamento delle sessioni che puoi visualizzare.',
    perm_tasks_read_reason:
      'Legge le attività collegate e i raggruppamenti di progetto per le sessioni attive.',
    perm_profile_read_reason:
      'Legge lo stato del runtime dell’esecutore per le sessioni del tuo profilo.',
    'setting_stale-after-seconds_label':
      'Segna dati come non aggiornati dopo (secondi)',
    'setting_stale-after-seconds_help':
      'Secondi senza conferma dalla fonte prima che le schede risultino non aggiornate (da 15 a 900).',
    'setting_group-by_label': 'Raggruppa per',
    'setting_group-by_project': 'Progetto',
    'setting_group-by_executor': 'Esecutore',
    'setting_group-by_status': 'Stato',
    'setting_recent-completed-limit_label': 'Schede completate di recente',
    'setting_show-offline-executors_label':
      'Mostra esecutori offline sulle schede',
    column_working: 'In lavorazione',
    column_attention: 'Richiede attenzione',
    column_completed: 'Completate',
    column_failed: 'Non riuscite',
    freshness_live: 'In diretta',
    freshness_stale: 'Non aggiornato da {{time}}',
    freshness_recovering: 'Aggiornamento',
    executor_connected: 'Connesso',
    executor_offline: 'Offline',
    executor_reconnecting: 'Riconnessione',
    ui_empty: 'Nessuna sessione agente attiva o recente.',
    error_source_lost:
      'Connessione persa. Viene mostrato l’ultimo stato confermato.',
    error_permission_denied:
      'L’estensione non dispone dell’autorizzazione per leggere le sessioni.',
  },
  extAgentBrowser: {
    card_name: 'Browser agente',
    card_summary:
      'Consenti a un agente di guidare un browser isolato e mostrare un’anteprima in diretta nella conversazione.',
    card_description:
      'L’agente apre un browser isolato sul runtime scelto da te, esegue azioni sulla pagina, cattura screenshot e mostra una scheda di anteprima in diretta. Puoi prendere il controllo o revocarlo in qualsiasi momento. Le sessioni si chiudono dopo 30 minuti di inattività.',
    help_overview:
      'Chiedi all’agente di aprire una pagina consentita. Nella conversazione compare una scheda di anteprima in diretta con le azioni Prendi il controllo e Revoca controllo.',
    listing_first_run: 'Revoca tutte le sessioni browser attive',
    tool_open_title: 'Apri browser isolato',
    tool_run_title: 'Esegui azione browser',
    tool_preview_title: 'Cattura fotogramma anteprima',
    tool_close_title: 'Chiudi sessione browser',
    action_revoke: 'Revoca controllo',
    action_take_over: 'Prendi il controllo',
    command_revoke_all: 'Revoca tutto il controllo browser',
    panel_settings: 'Browser agente',
    adapter_browser_host: 'Esecutore browser isolato',
    perm_sessions_read_reason:
      'Associa ogni sessione browser alla sessione agente proprietaria.',
    perm_computer_control_reason:
      'Avvia e guida un browser isolato sul runtime selezionato.',
    perm_process_launch_reason:
      'Avvia il processo Chromium isolato sul runtime selezionato.',
    perm_network_connect_reason: 'Apre solo gli host che consenti.',
    perm_files_write_reason:
      'Conserva screenshot temporanei finché la sessione browser non si chiude.',
    setting_allowed_hosts_label: 'Host consentiti',
    setting_allowed_hosts_help:
      'Nomi host separati da virgole che il browser può visitare (ad esempio 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Timeout inattività (minuti)',
    setting_run_timeout_label: 'Timeout azione (secondi)',
    setting_preview_enabled_label:
      'Mostra fotogrammi di anteprima in diretta in chat',
    state_live: 'In diretta',
    state_ended: 'Terminata',
    state_revoked: 'Revocata',
    state_unavailable: 'Non disponibile',
    ui_frame_sequence: 'Fotogramma #{{seq}}',
    ui_no_frame: 'Fotogramma di anteprima non disponibile',
    ui_revoked_notice:
      'Il controllo è stato revocato. Non verrà eseguita alcuna altra azione del browser.',
    ui_takeover_notice: 'Hai preso il controllo di questa sessione browser.',
    diag_missing_control:
      'L’autorizzazione al controllo del browser non è concessa.',
    diag_missing_hosts: 'Nessun host consentito configurato.',
    error_control_revoked:
      'Il controllo è stato revocato. Apri una nuova sessione per continuare.',
    error_host_not_allowed: 'Questo host non è nell’elenco consentiti.',
    error_browser_missing: 'Nessun browser Chromium trovato su questo runtime.',
    error_session_not_owned:
      'Questa sessione browser appartiene a un’altra sessione agente.',
  },
  extAgentGraph: {
    card_name: 'Grafo agenti',
    card_summary:
      'Mappa in tempo reale di attività, sessioni, chiamate a strumenti e sottoagenti.',
    card_description:
      'Mostra i collegamenti in tempo reale tra attività, sessioni, chiamate a strumenti e sottoagenti. Apri qualsiasi nodo per passare alla sua origine. Le sessioni e i rami che non puoi aprire non vengono mai mostrati.',
    help_overview:
      'Apri il Grafo agenti accanto a un’attività o a una sessione per seguire in diretta sottoagenti ed esecuzioni di strumenti. Fai clic su qualsiasi nodo per ispezionarne i dettagli e passare alla sua origine.',
    listing_task:
      'Segui in tempo reale come si collegano attività, sessioni di agenti, chiamate a strumenti e sottoagenti.',
    listing_example:
      'Apri l’esecuzione di un’attività per vedere la sua sessione, le chiamate a strumenti e i sottoagenti delegati in un unico albero.',
    listing_first_run: 'Apri il Grafo agenti',
    cap_live_graph:
      'Grafo in tempo reale di attività, sessioni, chiamate a strumenti e sottoagenti',
    cap_jump_source:
      'Passa da qualsiasi nodo alla sessione o all’attività di origine',
    cap_visibility_filter:
      'Filtro rigoroso di visibilità per sessioni e rami privati',
    keyword_graph: 'grafo',
    keyword_subagents: 'sottoagenti',
    keyword_lineage: 'discendenza',
    panel_graph: 'Grafo agenti',
    panel_overview: 'Panoramica grafo agenti',
    panel_settings: 'Grafo agenti',
    action_open_graph: 'Apri nel Grafo agenti',
    action_open_source: 'Apri origine',
    command_open_graph: 'Apri Grafo agenti',
    perm_sessions_read_reason:
      'Legge sessioni visibili, chiamate a strumenti e sottoagenti per disegnare il grafo.',
    perm_tasks_read_reason: 'Mostra quale attività ha avviato una sessione.',
    'setting_window-hours_label': 'Finestra panoramica (ore)',
    'setting_window-hours_help':
      'Quante ore di sessioni recenti includere nella panoramica (da 1 a 168).',
    'setting_max-sessions_label': 'Sessioni nella panoramica',
    'setting_max-sessions_help':
      'Numero massimo di sessioni mostrate nel grafo di panoramica (da 1 a 100).',
    'setting_turns-per-session_label': 'Turni per sessione',
    'setting_turns-per-session_help':
      'Quanti turni recenti mostrare per sessione (da 1 a 20).',
    'setting_color-by_label': 'Colora per',
    'setting_color-by_help':
      'Scegli se colorare i nodi in base al tipo o allo stato in tempo reale.',
    'setting_color-by_type': 'Tipo di nodo',
    'setting_color-by_status': 'Stato in tempo reale',
    kind_task: 'Attività',
    kind_session: 'Sessione',
    kind_turn: 'Turno',
    kind_tool: 'Chiamata strumento',
    kind_subagent: 'Sottoagente',
    kind_more: 'Passaggi precedenti',
    status_running: 'In esecuzione',
    status_waiting: 'In attesa',
    status_queued: 'In coda',
    status_done: 'Completato',
    status_failed: 'Non riuscito',
    status_cancelled: 'Annullato',
    status_idle: 'Inattivo',
    ui_empty: 'Nessuna attività agente visibile al momento.',
    ui_filter_all: 'Tutti i nodi',
    ui_filter_active: 'Solo attivi',
    ui_zoom_in: 'Ingrandisci',
    ui_zoom_out: 'Riduci',
    ui_node_count: '{{count}} nodi',
    ui_earlier_steps: 'Passaggi precedenti: +{{count}}',
    ui_click_to_show: 'Fai clic per espandere',
    state_truncated: 'Il grafo è troncato (limite nodi: {{count}}).',
    help_collapsed:
      'I turni completati sono inizialmente compressi. Espandi un nodo per ispezionarne i passaggi.',
    error_no_permission:
      'Il grafo richiede l’autorizzazione per leggere le sessioni degli agenti.',
    error_no_task_permission:
      'Il grafo richiede l’autorizzazione per leggere le attività.',
    error_load_failed: 'Il grafo non è riuscito ad aprire l’origine. Riprova.',
    error_source_unavailable: 'Oggetto di origine non disponibile.',
    aria_graph_region: 'Pannello Grafo agenti',
    aria_graph_canvas: 'Diagramma Grafo agenti',
    aria_toggle_active: 'Attiva o disattiva filtro nodi attivi',
    aria_toggle_color: 'Cambia modalità di colorazione dei nodi',
    aria_zoom_in: 'Ingrandisci il grafo',
    aria_zoom_out: 'Riduci il grafo',
    aria_select_node: 'Ispeziona nodo {{label}}',
    aria_node_details: 'Dettagli del nodo selezionato',
    aria_open_source: 'Apri oggetto di origine',
    aria_settings_region: 'Impostazioni Grafo agenti',
  },
  extAgentSessionInspector: {
    card_name: 'Ispettore',
    card_summary:
      'Statistiche e diagnostica di sessione con oscuramento rigoroso dei segreti.',
    card_description:
      'Mostra ciò che Rox ha registrato per una sessione agente: eventi raggruppati per turno e passaggio, posizione degli errori per evento e statistiche per turno su token, cache, latenza, tempo modello e tempo strumenti. I segreti sono nascosti nell’interfaccia e nell’esportazione. Le sessioni altrui restano inaccessibili.',
    help_overview:
      'Apri Ispettore accanto a qualsiasi sessione agente a cui hai accesso. Passa tra Eventi e Statistiche, filtra per tipo di evento per individuare gli errori o esporta la diagnostica JSON oscurata.',
    listing_task:
      'Diagnostica errori e ispeziona statistiche per turno su token e latenza di una sessione agente.',
    listing_example:
      'Filtra una sessione di 3 turni per «tool» per individuare una chiamata non riuscita e ispezionarne la gerarchia di turno e passaggio.',
    listing_first_run: 'Apri Ispettore',
    cap_events_log:
      'Eventi raggruppati per turno e passaggio con filtro per tipo e individuazione errori',
    cap_statistics:
      'Statistiche per turno: token, tasso di hit cache, latenza primo token, tempo modello e strumenti',
    cap_redacted_export:
      'Oscuramento segreti multilivello nell’interfaccia e nell’esportazione diagnostica JSON',
    keyword_inspector: 'ispettore',
    keyword_diagnostics: 'diagnostica',
    keyword_statistics: 'statistiche',
    panel_inspector: 'Ispettore',
    panel_settings: 'Ispettore',
    action_open_inspector: 'Apri in Ispettore',
    action_export: 'Esporta diagnostica',
    action_locate_failure: 'Individua errore',
    command_export_diagnostics: 'Esporta diagnostica sessione',
    tool_inspect_session_title: 'Ispeziona diagnostica sessione',
    perm_sessions_read_reason:
      'Mostra eventi oscurati e statistiche per le sessioni che puoi già aprire.',
    'setting_default-view_label': 'Scheda predefinita',
    'setting_default-view_help':
      'Scegli se Ispettore si apre su Eventi o su Statistiche.',
    'setting_extra-redaction-patterns_label':
      'Pattern di oscuramento aggiuntivi',
    'setting_extra-redaction-patterns_help':
      'Espressioni regolari aggiuntive applicate sopra le regole di oscuramento dell’host; non possono disattivare le regole integrate.',
    view_events: 'Eventi',
    view_statistics: 'Statistiche',
    filter_type: 'Filtra per tipo',
    filter_failures_only: 'Solo errori',
    status_ok: 'OK',
    status_running: 'In esecuzione',
    status_failed: 'Non riuscito',
    status_cancelled: 'Annullato',
    ui_turn_step: 'Turno {{turn}} · Passaggio {{step}}',
    ui_ancestry: 'Turno {{turn}} / Passaggio {{step}}',
    ui_open_session_first:
      'Apri una sessione agente per ispezionarne eventi e statistiche.',
    ui_no_events:
      'Nessun evento corrispondente registrato per questa sessione.',
    col_turn: 'Turno',
    col_steps: 'Passaggi',
    col_tokens: 'Token',
    col_cache: 'Cache',
    col_first_token: 'Primo token',
    col_model_ms: 'Modello',
    col_tool_ms: 'Strumenti',
    col_errors: 'Errori',
    toast_export_ready:
      'Apri Ispettore su una sessione per scaricare la diagnostica JSON oscurata.',
    redacted: '[nascosto]',
    help_redaction:
      'Segreti, intestazioni, argomenti grezzi degli strumenti e metadati sono nascosti nella vista e nelle esportazioni.',
    error_no_access: 'Non hai accesso a questa sessione.',
    error_no_permission:
      'Ispettore richiede l’autorizzazione per leggere le sessioni degli agenti.',
    aria_inspector_region: 'Pannello ispettore sessione',
    aria_settings_region: 'Impostazioni ispettore sessione',
    aria_view_tabs: 'Viste ispettore',
    aria_tab_events: 'Mostra eventi sessione',
    aria_tab_statistics: 'Mostra statistiche sessione',
    aria_locate_failure: 'Vai al primo evento non riuscito',
    aria_export_diagnostics: 'Esporta diagnostica JSON oscurata',
    aria_failures_only: 'Mostra solo eventi non riusciti',
    aria_select_event:
      'Seleziona evento {{type}} al turno {{turn}} passaggio {{step}}',
    aria_event_detail: 'Dettagli e gerarchia dell’evento selezionato',
    aria_stats_table: 'Statistiche sessione per turno',
  },
  extAgentTerminals: {
    card_name: 'Terminali agente',
    card_summary: 'Osserva i terminali dell’agente e prendine il controllo.',
    card_description:
      'Fornisce all’agente terminali che restano aperti tra una chiamata a strumenti e l’altra e compaiono come schede accanto alla sessione. Puoi seguire l’output, prendere il controllo e fermare il comando. Gli altri profili non vedono il flusso.',
    help_passwords:
      'Non lasciare mai che l’agente digiti password. Inseriscile tu.',
    listing_first_run: 'Apri terminali agente',
    panel_terminals: 'Terminali agente',
    panel_settings: 'Impostazioni Terminali agente',
    action_take_over: 'Prendi il controllo',
    action_stop: 'Ferma',
    adapter_terminal: 'Adattatore esecutore PTY terminale agente',
    tool_open_title: 'Apri terminale',
    tool_send_title: 'Invia al terminale',
    tool_read_title: 'Leggi output terminale',
    tool_signal_title: 'Invia segnale al terminale',
    tool_close_title: 'Chiudi terminale',
    tool_list_title: 'Elenca terminali',
    perm_sessions_read_reason:
      'Associa i terminali alla sessione attiva e al profilo proprietario.',
    perm_process_launch_reason: 'Avvia una shell sul computer della sessione.',
    'setting_max-agent-terminals_label': 'Terminali aperti massimi',
    'setting_max-read-bytes_label': 'Buffer di lettura massimo (byte)',
    'setting_idle-silence-ms_label': 'Finestra silenzio inattività (ms)',
    'setting_timeout-ms_label': 'Timeout attesa comando (ms)',
    setting_cols_label: 'Colonne terminale',
    setting_rows_label: 'Righe terminale',
    badge_agent_control: 'Controllo agente',
    badge_user_control: 'Controllo utente',
    label_terminal_output: 'Output terminale',
    state_no_terminals: 'Nessun terminale attivo per questa sessione.',
    toast_stopped: 'Terminale fermato.',
    error_taken_over:
      'Controlli tu questo terminale. L’agente può solo leggerlo.',
    error_limit: 'Limite di terminali raggiunto. Chiudine prima uno.',
    error_not_found: 'Terminale non trovato.',
  },
  extAgentTraces: {
    card_name: 'Tracce agenti',
    card_summary:
      'Cronologia di chiamate a strumenti, attese, errori e sottoagenti con oscuramento dei segreti.',
    card_description:
      'Scopri dove un agente impiega tempo in ogni turno: chiamate a strumenti, attese della tua risposta, errori e sottoagenti. Filtra gli span, individua la chiamata sovrapposta più lunga, confronta i turni ed esporta in OTLP JSON o HTML oscurato.',
    help_overview:
      'Apri il pannello Traccia su qualsiasi sessione agente visibile per ispezionare i totali delle fasi, individuare la chiamata sovrapposta più lenta ed esportare cronologie depurate.',
    listing_task:
      'Ispeziona dove un turno dell’agente ha impiegato tempo tra strumenti, attese, errori e sottoagenti.',
    listing_example:
      'Trova la più lenta tra tre chiamate a strumenti sovrapposte ed esporta un’istantanea di traccia oscurata.',
    listing_first_run: 'Apri Tracce agenti',
    cap_waterfall:
      'Diagramma waterfall del turno con suddivisione per fasi e unione degli intervalli',
    cap_slowest_call:
      'Evidenziazione automatica della chiamata sovrapposta più lunga',
    cap_redacted_export:
      'Oscuramento segreti nell’interfaccia e nelle esportazioni OTLP JSON e HTML',
    keyword_traces: 'tracce',
    keyword_waterfall: 'waterfall',
    keyword_otlp: 'otlp',
    panel_trace: 'Traccia',
    panel_overview: 'Tracce',
    panel_settings: 'Tracce agenti',
    action_trace_session: 'Traccia questa sessione',
    action_export_otlp: 'Esporta OTLP JSON',
    action_export_html: 'Esporta istantanea HTML',
    command_open_traces: 'Apri Tracce agenti',
    tool_agent_traces_title: 'Ispeziona tracce agenti',
    perm_sessions_read_reason:
      'Legge la proiezione oscurata dei log delle sessioni che puoi aprire per costruire la cronologia.',
    perm_network_connect_reason:
      'Facoltativo: invia tracce OTLP oscurate a un host collector configurato da te.',
    'setting_redaction-patterns_label': 'Pattern di oscuramento aggiuntivi',
    'setting_redaction-patterns_help':
      'Espressioni regolari separate da virgole o a capo aggiunte alle regole integrate sui segreti.',
    'setting_export-includes-arguments_label':
      'Includi argomenti oscurati nelle esportazioni',
    'setting_export-includes-arguments_help':
      'Disattivato per impostazione predefinita. Anche quando attivo, tutti i segreti rilevati vengono sostituiti con [redacted].',
    'setting_otlp-endpoint_label': 'Endpoint tracce OTLP/HTTP',
    'setting_otlp-endpoint_help':
      'URL facoltativo del collector per l’esportazione automatica dei turni.',
    'setting_auto-export_label': 'Esporta automaticamente i turni completati',
    'setting_auto-export_help':
      'Disattivato per impostazione predefinita. Richiede l’autorizzazione facoltativa network.connect.',
    phase_waiting: 'In attesa di te',
    phase_startup: 'Avvio',
    phase_compaction: 'Compattazione',
    phase_tools: 'Strumenti',
    phase_subagents: 'Sottoagenti',
    phase_writing: 'Scrittura',
    phase_thinking: 'Ragionamento',
    phase_model: 'Modello',
    filter_all: 'Tutti',
    filter_tools: 'Strumenti',
    filter_subagents: 'Sottoagenti',
    filter_waits: 'Attese',
    filter_errors: 'Errori',
    label_slowest: 'Chiamata più lenta',
    ui_turn_label: 'Turno #{{index}}',
    ui_compare_none: 'Nessun confronto',
    ui_compare_heading: 'Confronto turni',
    ui_filter_placeholder: 'Filtra span…',
    ui_open_session_first:
      'Apri una sessione agente per ispezionarne la traccia.',
    ui_no_turns: 'Nessun turno registrato per questa sessione al momento.',
    ui_timing_unavailable:
      'Rilevata cronologia riprodotta: i tempi per singolo span potrebbero essere approssimativi.',
    help_redaction:
      'Le viste dell’interfaccia e le esportazioni sostituiscono chiavi, token e password con [redacted].',
    error_no_permission:
      'Tracce agenti richiede l’autorizzazione per leggere le sessioni degli agenti.',
    error_no_turn: 'Questa sessione non contiene questo turno.',
    error_export_blocked:
      'L’esportazione automatica richiede l’autorizzazione facoltativa network.connect.',
    error_collector_failed: 'Il collector OTLP non ha accettato la traccia.',
    aria_traces_region: 'Pannello Tracce agenti',
    aria_overview_region: 'Panoramica Tracce agenti',
    aria_settings_region: 'Impostazioni Tracce agenti',
    aria_select_turn: 'Seleziona turno',
    aria_compare_turn: 'Seleziona turno da confrontare',
    aria_filter_query: 'Filtra span per testo',
    aria_filter_kind: 'Filtra span per categoria',
    aria_export_otlp: 'Esporta OTLP JSON oscurato',
    aria_export_html: 'Esporta istantanea HTML oscurata',
  },
  extCatalogSources: {
    card_name: 'Origini catalogo',
    card_summary:
      'Importa indici esterni firmati di estensioni nella coda bozze dei curatori.',
    card_description:
      'Aggiunge origini di indici di estensioni di terze parti firmati per i curatori. Ogni voce verificata viene inserita esclusivamente come bozza per la revisione dei curatori: nulla viene pubblicato automaticamente né installato direttamente. La disattivazione di questa estensione mantiene operativo il Rox Marketplace principale.',
    help_overview:
      'Configura ciascun URL di origine con la relativa chiave pubblica Ed25519 fissata. Le firme mancanti o non valide vengono rifiutate prima di creare qualsiasi bozza.',
    listing_first_run: 'Apri la coda bozze dei curatori',
    panel_settings: 'Origini catalogo',
    panel_drafts: 'Bozze curatori (esterne)',
    command_import: 'Importa indice firmato nelle bozze curatori',
    tool_read_title: 'Elenca origini catalogo e bozze',
    perm_network_connect_reason:
      'Scarica il file indice firmato e la relativa firma Ed25519 separata.',
    perm_profile_read_reason:
      'Legge le origini catalogo esterne configurate e le bozze in attesa.',
    perm_profile_write_reason:
      'Salva le definizioni delle origini catalogo esterne e le chiavi pubbliche fissate.',
    perm_catalog_propose_reason:
      'Invia voci di estensioni esterne verificate come bozze per i curatori senza pubblicarle o installarle.',
    setting_sources_label: 'Origini indici firmati',
    setting_sources_help:
      'Elenco di URL HTTPS degli indici abbinati alle chiavi pubbliche Ed25519 fissate.',
    setting_max_bytes_label: 'Dimensione massima indice (byte)',
    setting_timeout_label: 'Timeout di recupero (ms)',
    ui_draft_badge: 'Bozza (revisione curatore richiesta)',
    ui_no_drafts: 'Nessuna bozza di indice esterno in attesa',
    ui_source_hash: 'Hash contenuto: {{hash}}',
    ui_import_requested:
      'Importazione dell’indice firmato inserita nelle bozze curatori',
    error_signature_invalid:
      'La firma dell’indice non corrisponde alla chiave fissata. Nulla è stato importato.',
    error_signature_missing:
      'L’indice non ha una firma separata. Nulla è stato importato.',
    error_not_curator: 'Solo un curatore può importare un indice esterno.',
    error_fetch_failed: 'Impossibile scaricare l’indice.',
    error_too_large: 'L’indice supera la dimensione massima consentita.',
    diag_no_network:
      'L’autorizzazione di rete non è concessa; le importazioni di indici esterni sono disattivate.',
    diag_invalid_source_url:
      'Uno o più URL di origine configurati non sono endpoint HTTPS validi.',
  },
  extChatStyling: {
    card_name: 'Stile conversazione',
    card_summary:
      'Stile reversibile per messaggi, compositore e attività basato sui token di design Rox su temi chiari e scuri.',
    card_description:
      'Offre uno stile alternativo per messaggi utente, compositore, righe degli strumenti e indicatori di lavoro costruito esclusivamente sui token semantici Rox. Funziona su temi chiari e scuri, conserva bozza e focus al cambio e ripristina subito l’aspetto predefinito quando disattivato.',
    help_overview:
      'Le animazioni si disattivano automaticamente quando il sistema richiede movimento ridotto. La disattivazione ripristina lo stile predefinito senza lasciare alcun attributo residuo.',
    listing_first_run: 'Anteprima Stile conversazione',
    panel_style_preview: 'Anteprima Stile conversazione',
    panel_settings: 'Stile conversazione',
    command_toggle_styling: 'Attiva o disattiva stile conversazione',
    'setting_user-bubbles_label': 'Fumetti per i messaggi utente',
    setting_composer_label: 'Stile compositore',
    setting_composer_default: 'Standard',
    setting_composer_raised: 'In rilievo',
    'setting_tool-rows_label': 'Righe chiamate a strumenti',
    'setting_tool-rows_surface': 'Superficie piena',
    'setting_tool-rows_outline': 'Contorno',
    'setting_tool-rows_plain': 'Semplice',
    'setting_compact-work-rows_label': 'Righe di lavoro compatte',
    'setting_work-indicator_label': 'Indicatore di lavoro',
    'setting_work-indicator_rox': 'Standard',
    'setting_work-indicator_grid': 'Griglia',
    'setting_work-indicator_dots': 'Puntini',
    'setting_label-shimmer_label':
      'Effetto bagliore sulle etichette di lavoro attive',
    'setting_code-chips_label': 'Chip di codice inline con contorno',
    ui_preview_user_msg: 'Anteprima bozza messaggio',
    ui_preview_tool_row: 'Verifica in corso sullo spazio di lavoro',
    error_variant_invalid:
      'Variante di stile non valida rifiutata; mantenuto l’aspetto predefinito della conversazione.',
    diag_variant_unmounted:
      'Stile conversazione è attivo ma al momento non è collegato alcun contenitore chat.',
  },
  extComputerControl: {
    card_name: 'Controllo computer',
    card_summary:
      'Consenti a un agente di lavorare in una finestra scelta da te su macOS o Windows.',
    card_description:
      'L’agente può vedere e usare solo la finestra che scegli. Password, schermate di accesso, richieste di autorizzazione e ogni altra finestra restano fuori portata. Revocare l’accesso interrompe subito l’input.',
    tool_act_title: 'Opera nella finestra selezionata',
    adapter_desktop_title: 'Adattatore controllo finestre desktop',
    panel_settings: 'Controllo computer',
    perm_computer_control_reason:
      'Osserva e invia clic o digitazioni solo alla finestra scelta da te.',
    perm_sessions_read_reason:
      'Associa le concessioni di finestra alla sessione agente attiva.',
    perm_process_launch_reason:
      'Avvia l’helper desktop firmato di Rox su macOS o Windows.',
    setting_system_input_label:
      'Consenti richieste di utilizzo di mouse e tastiera di sistema',
    setting_lease_label: 'L’accesso termina dopo (minuti)',
    setting_max_hold_label: 'Durata massima pressione mouse (ms)',
    setting_protected_apps_label:
      'App aggiuntive che l’agente non può mai toccare (separate da virgole)',
    setting_screenshot_edge_label: 'Lato lungo massimo screenshot (px)',
    picker_title: 'Scegli una finestra per l’agente',
    picker_empty: 'Nessuna finestra può essere condivisa in questo momento.',
    action_grant_window: 'Condividi finestra selezionata',
    action_revoke: 'Revoca accesso',
    action_stop: 'Ferma controllo computer',
    status_ready: 'Pronto per la selezione finestra',
    error_protected_surface:
      'Questa finestra è protetta e non può essere controllata.',
    error_window_not_selected:
      'L’agente può lavorare solo nella finestra che hai selezionato.',
    error_secure_field_focused:
      'L’input è in pausa mentre è attivo un campo password.',
    error_lease_revoked:
      'L’accesso è stato revocato. Scegli di nuovo la finestra.',
    error_lease_expired: 'L’accesso è scaduto. Scegli di nuovo la finestra.',
    error_session_locked:
      'Lo schermo è bloccato. Il controllo computer è in pausa.',
    error_helper_unavailable:
      'L’helper non è in esecuzione. Apri le impostazioni dell’estensione.',
    error_os_permission_missing:
      'Concedi Accessibilità e Registrazione schermo all’helper di Rox nelle impostazioni di sistema.',
    error_unsupported_platform:
      'Controllo computer funziona solo su desktop macOS e Windows.',
    help_undo:
      'L’input già inviato non può essere annullato. Controlla la finestra prima del passaggio successivo.',
  },
  extConnectionsManager: {
    card_name: 'Connessioni',
    card_summary: 'Gestisci connettori e server MCP esterni.',
    card_description:
      'Un’unica pagina per le tue app connesse e i server MCP personalizzati. Aggiungi un server, verificalo, attivalo o disattivalo e rimuovilo. Un server disattivato non fornisce alcuno strumento all’agente.',
    help_overview:
      'Disattivando l’estensione i server MCP salvati restano in Impostazioni. Rimuovendo un server viene eliminata anche la sua autorizzazione OAuth.',
    listing_first_run: 'Aggiungi un server MCP',
    page_connections_title: 'Connessioni',
    action_add: 'Aggiungi server MCP',
    action_test: 'Verifica connessione',
    action_enable: 'Attiva',
    action_disable: 'Disattiva',
    action_remove: 'Rimuovi',
    tool_probe_title: 'Verifica connessione server MCP',
    tool_invoke_title: 'Chiama strumento MCP gestito',
    perm_connections_manage_reason:
      'Elenca, aggiunge, attiva, disattiva, verifica e rimuove i tuoi server MCP.',
    perm_sessions_read_reason:
      'Aggiorna lo stato delle connessioni per le sessioni aperte.',
    perm_network_connect_reason:
      'Verifica i server salvati che superano il controllo indirizzi e l’elenco consentiti dell’organizzazione.',
    setting_allowed_hosts_label: 'Host server consentiti',
    setting_allowed_hosts_help:
      'Modelli di host separati da virgole (es. mcp.example.com, *.example.com). Se vuoto, usa solo il controllo indirizzi di Rox.',
    setting_confirm_before_enable_label:
      'Chiedi conferma prima di attivare un server',
    form_name_label: 'Nome server',
    form_url_label: 'URL server',
    status_enabled: 'Attivo',
    status_disabled: 'Disattivo',
    test_ok: 'Connesso. Strumenti: {{count}}',
    test_failed: 'Impossibile connettersi: {{reason}}',
    ui_empty: 'Nessun server MCP personalizzato aggiunto.',
    ui_server_added: 'Server {{name}} aggiunto.',
    error_host_not_allowed:
      'La tua organizzazione non consente questo indirizzo.',
    error_name_taken: 'Esiste già un server con questo nome.',
    error_conflict: 'L’elenco è cambiato. Controllalo e riprova.',
    error_invalid_draft:
      'Controlla il nome del server, l’URL e le intestazioni.',
    confirm_enable:
      'Questo server riceverà le richieste effettuate dai tuoi agenti. Vuoi attivarlo?',
    diag_missing_permission:
      'Concedi l’autorizzazione connections.manage per gestire i server MCP.',
  },
  extConnectorDingtalk: {
    card_name: 'Dati di lavoro DingTalk',
    card_summary: 'Leggi il tuo programma DingTalk da Rox tramite dws.',
    card_description:
      'Collega l’account DingTalk usato da dws sul tuo computer. L’agente legge il programma visibile al tuo account. Un’autorizzazione rifiutata interrompe l’azione: Rox non riprova e non avvia un nuovo accesso. Rox non installa dws.',
    tool_run_title: 'Leggi programma DingTalk',
    adapter_cli_title: 'Adattatore provider dws',
    setting_bin_dir_label: 'Cartella con dws',
    setting_allow_changes_label: 'Consenti modifiche',
    setting_timeout_label: 'Limite di tempo comando (ms)',
    help_admin:
      'L’amministratore della tua organizzazione deve consentire l’accesso CLI nella console sviluppatori di DingTalk.',
    detail_connected_as: 'Accesso effettuato come {{name}}, {{corp}}',
    account_title: 'Account DingTalk',
    status_connected: 'Connesso',
    status_disconnected: 'Non connesso',
    status_checking: 'Verifica in corso',
    status_unavailable: 'Non disponibile',
    action_connect: 'Connetti DingTalk',
    action_sign_out: 'Esci',
    action_retry: 'Riprova',
    action_cancel: 'Annulla',
    action_open: 'Apri pagina di autorizzazione',
    sign_out_body:
      'Questo disconnette anche la CLI nel tuo terminale su quel computer.',
    perm_launch: 'Esegue la CLI del fornitore dws sul computer scelto.',
    perm_read: 'Legge i dati visibili al tuo account.',
    perm_write: 'Modifica i dati dopo la tua autorizzazione.',
    perm_connect: 'Effettua l’accesso e la disconnessione dell’account.',
    help_shared:
      'La CLI mantiene un solo accesso per computer. Rox e il tuo terminale lo condividono.',
    help_disable:
      'Disattivando l’estensione vengono rimossi strumento, guida e sezione account. I tuoi documenti e sessioni Rox restano intatti.',
    error_cli_missing:
      'dws non è installato su questo computer. Rox non lo installa. Installalo manualmente o imposta la cartella nelle impostazioni.',
    error_cli_not_executable:
      'dws è stato trovato ma non può essere eseguito. Controlla i permessi del file.',
    error_platform: 'DingTalk non è supportato su questa piattaforma.',
    error_no_runtime: 'Scegli prima un computer per questa estensione.',
    error_signed_out:
      'DingTalk non è connesso. Connettilo nella pagina dell’estensione.',
    error_unverified: 'Impossibile confermare l’accesso a DingTalk. Riprova.',
    error_auth_denied:
      'Autorizzazione rifiutata. Nulla è stato scritto e non è stato avviato alcun nuovo accesso.',
    error_change_not_allowed:
      'Questa azione modifica dati. Le modifiche non sono consentite per questa estensione.',
    error_command_failed: 'Il comando non è riuscito.',
    error_timeout: 'Il comando non si è concluso in tempo.',
    error_output_too_large: 'Il comando ha restituito più di 1 MiB.',
    error_revoked:
      'L’accesso è stato revocato. Il comando non è stato eseguito.',
  },
  extConnectorFeishu: {
    card_name: 'Documenti Feishu / Lark',
    card_summary: 'Leggi e modifica documenti Feishu da Rox tramite lark-cli.',
    card_description:
      'Collega l’account Feishu o Lark già in uso da lark-cli sul tuo computer. L’agente apre i documenti a cui puoi accedere e, dopo la tua autorizzazione alle modifiche, li modifica. Rox non installa lark-cli.',
    tool_run_title: 'Esegui azione su documento Feishu',
    adapter_cli_title: 'Adattatore provider lark-cli',
    setting_bin_dir_label: 'Cartella con lark-cli',
    setting_allow_changes_label: 'Consenti modifiche',
    setting_timeout_label: 'Limite di tempo comando (ms)',
    settings_link_app: 'Collega app',
    error_no_app:
      'Nessuna app Feishu è collegata in lark-cli. Collega prima un’app.',
    confirm_replace_app:
      'Collegare un’altra app sostituisce la configurazione corrente di lark-cli e i suoi accessi.',
    account_title: 'Account Feishu',
    status_connected: 'Connesso',
    status_disconnected: 'Non connesso',
    status_checking: 'Verifica in corso',
    status_unavailable: 'Non disponibile',
    action_connect: 'Connetti Feishu',
    action_sign_out: 'Esci',
    action_retry: 'Riprova',
    action_cancel: 'Annulla',
    action_open: 'Apri pagina di autorizzazione',
    sign_out_body:
      'Questo disconnette anche la CLI nel tuo terminale su quel computer.',
    perm_launch: 'Esegue la CLI del fornitore lark-cli sul computer scelto.',
    perm_read: 'Legge i dati visibili al tuo account.',
    perm_write: 'Modifica i dati dopo la tua autorizzazione.',
    perm_connect: 'Effettua l’accesso e la disconnessione dell’account.',
    help_shared:
      'La CLI mantiene un solo accesso per computer. Rox e il tuo terminale lo condividono.',
    help_disable:
      'Disattivando l’estensione vengono rimossi strumento, guida e sezione account. I tuoi documenti e sessioni Rox restano intatti.',
    error_cli_missing:
      'lark-cli non è installato su questo computer. Rox non lo installa. Installalo manualmente o imposta la cartella nelle impostazioni.',
    error_cli_not_executable:
      'lark-cli è stato trovato ma non può essere eseguito. Controlla i permessi del file.',
    error_platform: 'Feishu non è supportato su questa piattaforma.',
    error_no_runtime: 'Scegli prima un computer per questa estensione.',
    error_signed_out:
      'Feishu non è connesso. Connettilo nella pagina dell’estensione.',
    error_unverified: 'Impossibile confermare l’accesso a Feishu. Riprova.',
    error_auth_denied:
      'Autorizzazione rifiutata. Nulla è stato scritto e non è stato avviato alcun nuovo accesso.',
    error_change_not_allowed:
      'Questa azione modifica dati. Le modifiche non sono consentite per questa estensione.',
    error_command_failed: 'Il comando non è riuscito.',
    error_timeout: 'Il comando non si è concluso in tempo.',
    error_output_too_large: 'Il comando ha restituito più di 1 MiB.',
    error_revoked:
      'L’accesso è stato revocato. Il comando non è stato eseguito.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary:
      'Visualizza il tuo programma Tencent Meeting in Rox tramite tmeet.',
    card_description:
      'Collega l’account Tencent Meeting usato da tmeet sul tuo computer. L’agente elenca le riunioni del giorno nel tuo fuso orario. Modificare una riunione richiede una tua autorizzazione separata. Rox non installa tmeet.',
    tool_run_title: 'Elenca o aggiorna programma Tencent Meeting',
    adapter_cli_title: 'Adattatore provider tmeet',
    setting_bin_dir_label: 'Cartella con tmeet',
    setting_allow_changes_label: 'Consenti modifiche',
    setting_timeout_label: 'Limite di tempo comando (ms)',
    setting_time_zone_label: 'Fuso orario per gli elenchi riunioni',
    detail_connected_as: 'Accesso effettuato come {{name}}',
    help_tz: 'Gli orari sono mostrati nel fuso orario del tuo profilo Rox.',
    account_title: 'Account Tencent Meeting',
    status_connected: 'Connesso',
    status_disconnected: 'Non connesso',
    status_checking: 'Verifica in corso',
    status_unavailable: 'Non disponibile',
    action_connect: 'Connetti Tencent Meeting',
    action_sign_out: 'Esci',
    action_retry: 'Riprova',
    action_cancel: 'Annulla',
    action_open: 'Apri pagina di autorizzazione',
    sign_out_body:
      'Questo disconnette anche la CLI nel tuo terminale su quel computer.',
    perm_launch: 'Esegue la CLI del fornitore tmeet sul computer scelto.',
    perm_read: 'Legge i dati visibili al tuo account.',
    perm_write: 'Modifica i dati dopo la tua autorizzazione.',
    perm_connect: 'Effettua l’accesso e la disconnessione dell’account.',
    help_shared:
      'La CLI mantiene un solo accesso per computer. Rox e il tuo terminale lo condividono.',
    help_disable:
      'Disattivando l’estensione vengono rimossi strumento, guida e sezione account. I tuoi documenti e sessioni Rox restano intatti.',
    error_cli_missing:
      'tmeet non è installato su questo computer. Rox non lo installa. Installalo manualmente o imposta la cartella nelle impostazioni.',
    error_cli_not_executable:
      'tmeet è stato trovato ma non può essere eseguito. Controlla i permessi del file.',
    error_platform: 'Tencent Meeting non è supportato su questa piattaforma.',
    error_no_runtime: 'Scegli prima un computer per questa estensione.',
    error_signed_out:
      'Tencent Meeting non è connesso. Connettilo nella pagina dell’estensione.',
    error_unverified:
      'Impossibile confermare l’accesso a Tencent Meeting. Riprova.',
    error_auth_denied:
      'Autorizzazione rifiutata. Nulla è stato scritto e non è stato avviato alcun nuovo accesso.',
    error_change_not_allowed:
      'Questa azione modifica dati. Le modifiche non sono consentite per questa estensione.',
    error_command_failed: 'Il comando non è riuscito.',
    error_timeout: 'Il comando non si è concluso in tempo.',
    error_output_too_large: 'Il comando ha restituito più di 1 MiB.',
    error_revoked:
      'L’accesso è stato revocato. Il comando non è stato eseguito.',
  },
  extConnectorWecom: {
    card_name: 'Rubrica WeCom',
    card_summary:
      'Trova colleghi nella rubrica WeCom da Rox tramite wecom-cli.',
    card_description:
      'Collega il bot WeCom usato da wecom-cli sul tuo computer. L’agente cerca nella rubrica per nome e mostra reparto e ruolo della persona. Rox non installa wecom-cli.',
    tool_run_title: 'Cerca nella rubrica WeCom',
    adapter_cli_title: 'Adattatore provider wecom-cli',
    setting_bin_dir_label: 'Cartella con wecom-cli',
    setting_allow_changes_label: 'Consenti modifiche',
    setting_timeout_label: 'Limite di tempo comando (ms)',
    help_no_revoke:
      'wecom-cli non può revocare la propria autorizzazione. La disconnessione blocca subito ogni comando in Rox. L’accesso CLI sul computer resta attivo finché non lo rimuovi tu.',
    action_disconnect: 'Disconnetti',
    action_change_bot: 'Cambia bot',
    account_title: 'Account WeCom',
    status_connected: 'Connesso',
    status_disconnected: 'Non connesso',
    status_checking: 'Verifica in corso',
    status_unavailable: 'Non disponibile',
    action_connect: 'Connetti WeCom',
    action_sign_out: 'Esci',
    action_retry: 'Riprova',
    action_cancel: 'Annulla',
    action_open: 'Apri pagina di autorizzazione',
    sign_out_body:
      'Questo disconnette anche la CLI nel tuo terminale su quel computer.',
    perm_launch: 'Esegue la CLI del fornitore wecom-cli sul computer scelto.',
    perm_read: 'Legge i dati visibili al tuo account.',
    perm_write: 'Modifica i dati dopo la tua autorizzazione.',
    perm_connect: 'Connette e disconnette l’account WeCom.',
    help_shared:
      'La CLI mantiene un solo accesso per computer. Rox e il tuo terminale lo condividono.',
    help_disable:
      'Disattivando l’estensione vengono rimossi strumento, guida e sezione account. I tuoi documenti e sessioni Rox restano intatti.',
    error_cli_missing:
      'wecom-cli non è installato su questo computer. Rox non lo installa. Installalo manualmente o imposta la cartella nelle impostazioni.',
    error_cli_not_executable:
      'wecom-cli è stato trovato ma non può essere eseguito. Controlla i permessi del file.',
    error_platform: 'WeCom non è supportato su questa piattaforma.',
    error_no_runtime: 'Scegli prima un computer per questa estensione.',
    error_signed_out:
      'WeCom non è connesso. Connettilo nella pagina dell’estensione.',
    error_unverified: 'Impossibile confermare l’accesso a WeCom. Riprova.',
    error_auth_denied:
      'Autorizzazione rifiutata. Nulla è stato scritto e non è stato avviato alcun nuovo accesso.',
    error_change_not_allowed:
      'Questa azione modifica dati. Le modifiche non sono consentite per questa estensione.',
    error_command_failed: 'Il comando non è riuscito.',
    error_timeout: 'Il comando non si è concluso in tempo.',
    error_output_too_large: 'Il comando ha restituito più di 1 MiB.',
    error_revoked:
      'L’accesso è stato revocato. Il comando non è stato eseguito.',
  },
  extControlPackage: {
    card_name: 'Pacchetto controllo accettazione',
    card_summary:
      'Pacchetto di solo test con comando, pannello laterale e gestore eventi per verificare l’estensibilità dell’host.',
    card_description:
      'Si collega tramite il Rox Extension SDK standard senza alcun caso speciale lato host. Escluso dai 50 adattamenti curati del catalogo.',
    listing_task:
      'Verifica la registrazione di comandi, pannelli ed eventi, i controlli dei permessi e la rimozione pulita.',
    listing_example:
      'Esegui il comando di ping di controllo, ispeziona il pannello laterale, invia un evento due volte e disattiva il pacchetto.',
    listing_first_run: 'Esegui ping di controllo',
    cap_command: 'Registra un’azione nella palette comandi',
    cap_panel: 'Mostra un pannello laterale su documenti e attività',
    cap_event:
      'Gestisce object.opened e notification.received in modo idempotente',
    command_ping: 'Controllo: esegui verifica ping',
    command_ping_keyword: 'controllo ping accettazione',
    panel_title: 'Stato pacchetto di controllo',
    panel_no_target: 'Nessun oggetto attivo',
    panel_target_label: 'Destinazione',
    panel_ping_count_label: 'Ping completati',
    panel_last_marker_label: 'Ultimo marcatore',
    panel_event_count_label: 'Eventi univoci',
    panel_none: 'Nessuno',
    perm_tasks_read_reason:
      'Legge un elenco limitato di attività durante il comando di ping di controllo per dimostrare il rispetto dei permessi da parte dell’host.',
    setting_marker_prefix_label: 'Prefisso marcatore',
    setting_marker_prefix_help:
      'Prefisso scritto nel marcatore di ping nello spazio di archiviazione dell’estensione.',
    toast_ping_done: 'Ping di controllo {{marker}} ({{count}} attività)',
    diag_not_active: 'Il pacchetto di controllo non è attivo.',
    diag_permission_missing: 'La capacità richiesta tasks.read non è concessa.',
  },
  extConversationGroups: {
    card_name: 'Gruppi di conversazioni',
    card_summary:
      'Ordina e raggruppa le conversazioni in sezioni comprimibili con azioni in blocco consentite.',
    card_description:
      'Organizza le conversazioni con ordinamento manuale, criteri di ordinamento e sezioni comprimibili. Esegue azioni in blocco sulle conversazioni selezionate verificando i permessi elemento per elemento e segnalando i risultati parziali. L’ordine persiste tra i riavvii per ciascun profilo.',
    help_overview:
      'Imposta l’ordinamento su Manuale per trascinare le conversazioni nell’ordine desiderato oppure selezionane più di una per le azioni in blocco.',
    listing_first_run: 'Apri Gruppi di conversazioni',
    panel_groups: 'Gruppi di conversazioni',
    panel_settings: 'Gruppi di conversazioni',
    action_bulk: 'Azione in blocco su conversazioni',
    command_collapse_all: 'Comprimi tutte le sezioni delle conversazioni',
    perm_sessions_read_reason:
      'Elenca le conversazioni che puoi aprire per ordinarle e raggrupparle.',
    perm_sessions_write_reason:
      'Archivia, ripristina o contrassegna le conversazioni selezionate per cui disponi dei permessi.',
    perm_profile_read_reason:
      'Associa ordine salvato, gruppi personalizzati e sezioni compresse al profilo attivo.',
    'setting_sort-mode_label': 'Ordine',
    'setting_sort-mode_manual': 'Manuale',
    'setting_sort-mode_recent': 'Più recenti',
    'setting_sort-mode_waiting': 'In attesa da più tempo',
    'setting_sort-mode_created': 'Data di creazione',
    'setting_group-by_label': 'Raggruppa per',
    'setting_group-by_none': 'Nessuno',
    'setting_group-by_status': 'Stato',
    'setting_group-by_type': 'Tipo',
    'setting_group-by_custom': 'Gruppi personalizzati',
    'setting_confirm-bulk_label':
      'Chiedi conferma prima delle azioni in blocco',
    ui_result_partial:
      '{{done}} completate, {{refused}} rifiutate, {{unchanged}} invariate',
    ui_ungrouped: 'Senza gruppo',
    ui_empty: 'Nessuna conversazione in questa sezione',
    error_no_permission: 'Non puoi modificare questa conversazione.',
    error_order_not_saved: 'Impossibile salvare l’ordine delle conversazioni.',
    diag_missing_sessions_read:
      'Gruppi di conversazioni richiede sessions.read per elencare le conversazioni.',
    diag_missing_sessions_write:
      'Le azioni in blocco non sono disponibili perché sessions.write è revocata.',
  },
  extConversationTitles: {
    card_name: 'Titoli dinamici conversazione',
    card_summary:
      'Aggiorna i titoli automatici al cambio di argomento preservando i titoli manuali.',
    card_description:
      'Quando cambia l’argomento di una conversazione, il titolo automatico viene aggiornato a partire dai tuoi prompt usando model.call e sessions.rename. Un titolo adeguato viene conservato alla lettera e un titolo modificato manualmente non viene mai sovrascritto.',
    help_overview:
      'Disattivando l’estensione tutti i titoli correnti restano invariati e rimane attiva la denominazione integrata dal primo messaggio. Usa «Mantieni questo titolo» per bloccare qualsiasi titolo contro aggiornamenti automatici.',
    listing_first_run: 'Aggiorna subito il titolo della conversazione',
    command_refresh_title: 'Aggiorna titolo ora',
    keyword_title: 'titolo',
    keyword_rename: 'rinomina',
    action_pin_title: 'Mantieni questo titolo',
    panel_settings: 'Titoli dinamici conversazione',
    perm_sessions_read_reason:
      'Legge i tuoi messaggi prompt per decidere se aggiornare il titolo.',
    perm_sessions_write_reason:
      'Rinomina le conversazioni il cui titolo è stato generato automaticamente.',
    perm_model_call_reason:
      'Chiede a un modello veloce un titolo conciso quando cambia argomento.',
    'setting_target-words_label': 'Lunghezza obiettivo titolo (parole)',
    'setting_target-words_help':
      'Numero di parole desiderato per titoli non CJK, da 1 a 20.',
    'setting_target-cjk-characters_label':
      'Lunghezza obiettivo titolo (caratteri CJK)',
    'setting_target-cjk-characters_help':
      'Numero di caratteri desiderato per titoli CJK, da 2 a 40.',
    'setting_max-input-bytes_label': 'Input prompt massimo (byte)',
    'setting_max-input-bytes_help':
      'Le conversazioni che superano questo limite di byte JSON vengono saltate senza troncamento.',
    'setting_max-output-tokens_label': 'Token di output massimi',
    'setting_max-output-tokens_help':
      'Limite di token per la risposta del modello del titolo, da 8 a 128.',
    'setting_timeout-ms_label': 'Timeout modello (ms)',
    'setting_timeout-ms_help':
      'Tempo massimo di attesa per una chiamata di generazione titolo, da 1000 a 60000 ms.',
    setting_scope_label: 'Dove vengono aggiornati i titoli',
    setting_scope_help:
      'Scegli solo chat IA classiche oppure sia chat IA classiche sia sessioni di agenti.',
    setting_scope_classic: 'Solo chat IA classiche',
    setting_scope_all: 'Chat IA classiche e sessioni di agenti',
    'setting_min-prompts-before-retitle_label':
      'Prompt minimi prima dell’aggiornamento automatico',
    'setting_min-prompts-before-retitle_help':
      'Numero di prompt utente richiesti prima che partano i controlli automatici sul cambio di argomento.',
    ui_pinned_badge: 'Titolo fissato (manuale)',
    ui_generated_badge: 'Titolo automatico',
    ui_title_updated: 'Titolo aggiornato a «{{title}}»',
    ui_title_unchanged: 'Il titolo corrente corrisponde ancora all’argomento.',
    ui_title_pinned_toast: 'Titolo bloccato contro aggiornamenti automatici.',
    ui_diag_ok: 'Titoli dinamici conversazione funziona correttamente.',
    error_title_pinned:
      'Questo titolo è stato modificato manualmente e non viene mai sovrascritto automaticamente.',
    error_input_too_large:
      'I prompt superano il limite di byte. Il titolo resta invariato.',
    error_not_admitted:
      'Titoli automatici in pausa: quota di utilizzo IA raggiunta.',
    error_empty_title: 'Il modello ha restituito un titolo vuoto o non valido.',
    error_permission_denied:
      'Mancano le autorizzazioni richieste (sessions.read, sessions.write, model.call).',
    error_invalid_settings:
      'Le impostazioni di generazione titolo sono fuori dai limiti consentiti.',
  },
  extDeepseekChatImport: {
    card_name: 'Importazione chat DeepSeek',
    card_summary:
      'Carica un archivio ZIP esportato da DeepSeek in uno spazio di lavoro a tua scelta.',
    card_description:
      'Importa le chat esportate dal sito di DeepSeek. Ogni conversazione diventa una chat Rox con titolo originale, domande, ragionamento, link e risposte. Importare di nuovo lo stesso archivio non crea duplicati.',
    help_overview:
      'Disattivando l’estensione le chat importate vengono mantenute.',
    listing_first_run: 'Importa chat DeepSeek',
    command_open_import: 'Importa chat DeepSeek',
    panel_import_title: 'Importa chat DeepSeek',
    page_settings_title: 'Importazione chat DeepSeek',
    tool_import_status_title: 'Stato importazione DeepSeek',
    perm_files_read_reason: 'Legge l’archivio ZIP esportato che selezioni.',
    perm_documents_write_reason:
      'Crea una chat per ogni conversazione importata nello spazio di lavoro scelto.',
    setting_max_sessions_label:
      'Numero massimo di conversazioni per importazione',
    setting_max_upload_bytes_label: 'Dimensione massima archivio (byte)',
    setting_max_entry_bytes_label: 'Dimensione massima voce (byte)',
    setting_max_zip_entries_label: 'Numero massimo di voci ZIP',
    setting_max_title_chars_label: 'Lunghezza massima titolo chat',
    dialog_file: 'File di esportazione',
    dialog_target: 'Spazio di lavoro',
    dialog_import: 'Importa',
    dialog_progress: 'Importazione {{done}}/{{total}}',
    dialog_result:
      'Importate {{imported}}. Già importate: {{existing}}. Saltate: {{skipped}}.',
    error_too_large: 'L’archivio supera il limite di dimensione.',
    error_unsafe_path:
      'L’archivio contiene un percorso file esterno all’archivio. Nulla è stato importato.',
    error_unreadable_archive: 'Il file non è un archivio ZIP leggibile.',
    error_missing_manifest: 'L’archivio non contiene manifest.json.',
    error_missing_index: 'L’archivio non contiene chat_session_index.json.',
    error_unsupported_version:
      'Questa versione di esportazione non è supportata.',
    error_no_conversations: 'L’esportazione non elenca alcuna conversazione.',
    error_target_not_found: 'Lo spazio di lavoro scelto non esiste più.',
    error_busy: 'Un’altra importazione è già in corso.',
    error_cancelled: 'L’importazione è stata annullata.',
  },
  extExternalTaskboard: {
    card_name: 'Bacheca attività esterne',
    card_summary:
      'Issue di GitHub, GitLab, Gitea, Linear e Jira di un progetto in formato elenco o bacheca kanban.',
    card_description:
      'Collega un tracker esterno a un progetto e visualizza le sue issue in elenco o bacheca kanban con paginazione, cache e stato di sincronizzazione. Cambiando l’account connesso tutte le righe precedenti in cache vengono cancellate subito. Solo lettura nella v0.1.',
    help_overview:
      'Questa versione legge le issue esterne senza modificarle. Cambiare account elimina i dati in cache dell’account precedente.',
    listing_first_run: 'Apri bacheca attività esterne',
    panel_board: 'Attività esterne',
    panel_settings: 'Bacheca attività esterne',
    action_link_source: 'Collega tracker esterno',
    command_refresh: 'Aggiorna bacheca attività esterne',
    keyword_taskboard: 'bacheca attività',
    keyword_kanban: 'kanban',
    tool_list_title: 'Elenca issue in cache del tracker esterno',
    adapter_source_title: 'Adattatore HTTP tracker esterno',
    perm_tasks_read_reason:
      'Legge i metadati delle attività del progetto per collegare un tracker esterno.',
    perm_sessions_read_reason:
      'Fornisce le attività esterne in cache alle sessioni di agenti nel progetto.',
    perm_connections_use_reason:
      'Legge le issue esterne usando la connessione al tracker selezionata dall’utente.',
    perm_network_connect_reason:
      'Chiama le API ufficiali degli host tracker autorizzati (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Tracker',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'Repository GitHub (owner/repo)',
    'setting_gitlab-project_label': 'Progetto GitLab (host/group/project)',
    'setting_gitea-repo_label': 'Repository Gitea (host/owner/repo)',
    'setting_linear-team-key_label': 'Chiave team Linear',
    'setting_jira-base-url_label':
      'URL sito Jira (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Chiave progetto Jira',
    'setting_default-layout_label': 'Layout predefinito',
    layout_list: 'Elenco',
    layout_board: 'Bacheca kanban',
    'setting_cache-ttl-minutes_label': 'TTL cache (minuti)',
    'setting_max-pages-per-sync_label': 'Pagine massime per sincronizzazione',
    category_backlog: 'Backlog',
    category_todo: 'Da fare',
    category_in_progress: 'In corso',
    category_in_review: 'In revisione',
    category_done: 'Completate',
    status_idle: 'Inattivo',
    status_syncing: 'Sincronizzazione pagina {{page}}',
    status_ok: 'Sincronizzato ({{count}} issue, {{pages}} pagine)',
    status_partial: 'Sincronizzazione parziale ({{count}} issue)',
    status_stale: 'Visualizzazione dati in cache (non aggiornati)',
    status_error: 'Sincronizzazione non riuscita',
    error_AUTH_REQUIRED: 'Connetti nuovamente l’account del tracker.',
    error_HOST_NOT_GRANTED: 'L’accesso a questo host non è autorizzato.',
    error_RATE_LIMITED:
      'Limite di richieste del tracker raggiunto. Riprova tra {{seconds}} s.',
    error_PAGINATION_LOOP:
      'Il tracker ha ripetuto un cursore di paginazione. Caricamento interrotto.',
    error_JIRA_URL_INVALID:
      'L’URL Jira deve essere un indirizzo HTTPS atlassian.net.',
    error_permission_denied:
      'L’estensione non dispone dell’autorizzazione per accedere alle attività.',
    ui_empty: 'Nessuna issue esterna in cache al momento.',
  },
  extGitWorktrees: {
    card_name: 'Worktree Git',
    card_summary: 'Crea e cambia worktree Git da una sessione.',
    card_description:
      'Chiedi di lavorare su un nuovo branch. L’agente crea un worktree Git separato, prosegue lì e può tornare al checkout originale. Il tuo checkout attuale rimane invariato.',
    help_overview:
      'Disattivando l’estensione si rimuovono gli strumenti. I worktree e i branch esistenti restano.',
    panel_settings: 'Impostazioni Worktree Git',
    adapter_worktree: 'Adattatore esecutore worktree Git condiviso',
    tool_enter_title: 'Entra nel worktree Git',
    tool_exit_title: 'Esci dal worktree Git',
    card_worktree_result: 'Stato worktree Git',
    badge_worktree_created: 'Worktree creato',
    badge_worktree_entered: 'Accesso al worktree effettuato',
    label_path: 'Percorso',
    label_branch: 'Branch',
    label_base_commit: 'Commit di base',
    perm_sessions_read_reason:
      'Legge la radice del repository della sessione e lo stato del worktree.',
    perm_sessions_write_reason:
      'Sposta questa sessione nel worktree e la riporta indietro.',
    perm_process_launch_reason:
      'Esegue Git sul tuo computer per creare ed elencare i worktree.',
    perm_files_write_reason:
      'Scrive il nuovo checkout sotto .agents/worktrees nel repository.',
    setting_directory_label: 'Cartella worktree nel repository',
    'setting_name-prefix_label': 'Prefisso per i nomi generati',
    'setting_retain-on-archive_label':
      'Mantieni i worktree quando una sessione viene archiviata',
    'setting_timeout-ms_label': 'Timeout comando Git (ms)',
    'setting_max-output-bytes_label': 'Output massimo di Git (byte)',
    error_already_exists:
      'Esiste già un branch o una cartella con questo nome. Scegli un altro nome o entra nel worktree esistente.',
    error_not_found:
      'Non esiste alcun worktree con questo nome in questo repository.',
    error_not_entered: 'Questa sessione non si trova in un worktree.',
    error_invalid_argument:
      'Il nome del worktree o la revisione iniziale non sono validi.',
    error_command_failed:
      'Git ha segnalato un errore. Il branch e la cartella creati finora vengono mantenuti.',
    error_timeout:
      'Git non si è concluso in tempo. Controlla il repository prima di riprovare.',
    error_executor_unavailable:
      'Questa sessione non ha alcun computer connesso. Associa un computer in Impostazioni per usare i worktree.',
  },
  extGithubAgent: {
    card_name: 'GitHub per Agenti',
    card_summary:
      'Collega repository consentiti, scegli una issue o pull request e passa il contesto a un agente.',
    card_description:
      'Mostra issue e pull request dei repository che autorizzi. Selezionane una nel compositore o allega un frammento di diff selezionato a una sessione agente. Revocare un repository lo rimuove subito dalla ricerca e dalla cache.',
    help_overview:
      'Autorizza almeno un repository nelle impostazioni. Le issue e le pull request in cache si sincronizzano ogni 15 minuti e restano limitate all’elenco consentito.',
    listing_first_run: 'Apri elementi GitHub',
    panel_items: 'GitHub',
    panel_settings: 'GitHub per Agenti',
    action_attach_selection: 'Allega frammento diff',
    command_pick_item: 'Scegli issue o pull request GitHub',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Elenca issue e pull request GitHub',
    tool_get_item_title: 'Apri issue o pull request GitHub',
    tool_send_diff_title: 'Invia frammento diff all’agente',
    perm_sessions_read_reason:
      'Legge la sessione agente attiva per collegare issue e pull request.',
    perm_sessions_start_reason:
      'Avvia un’esecuzione agente con la issue, pull request o frammento diff selezionato.',
    perm_connections_use_reason:
      'Legge issue e pull request tramite il tuo account GitHub collegato.',
    perm_network_connect_reason: 'Chiama la GitHub REST API su api.github.com.',
    'setting_allowed-repos_label': 'Repository consentiti',
    'setting_allowed-repos_help':
      'Elenco esplicito di voci owner/repo. Un elenco vuoto non sincronizza nulla.',
    'setting_sync-issues_label': 'Sincronizza issue',
    'setting_sync-pull-requests_label': 'Sincronizza pull request',
    'setting_max-diff-lines_label': 'Righe massime frammento diff',
    'setting_max-diff-lines_help':
      'Numero massimo di righe incluse in un frammento diff allegato (da 20 a 500).',
    ui_empty_allowlist:
      'Nessun repository consentito al momento. Aggiungi un repository nelle impostazioni.',
    ui_empty_items:
      'Nessuna issue o pull request in cache per i repository consentiti.',
    ui_revoke_repo: 'Revoca repository',
    ui_send_to_agent: 'Invia all’agente',
    ui_refresh: 'Aggiorna',
    ui_diff_attached:
      'Allegato {{file}}:{{start}}-{{end}} da {{repo}}#{{number}}',
    error_github_not_linked:
      'Collega prima il tuo account GitHub in Impostazioni.',
    error_repository_not_allowed:
      'Questo repository non è nell’elenco consentiti.',
    error_rate_limited:
      'Limite di richieste GitHub raggiunto. La sincronizzazione riprende automaticamente.',
    error_permission_denied:
      'L’estensione non dispone dell’autorizzazione per questa azione.',
    diag_no_repos_allowed:
      'Nessun repository consentito. Aggiungi almeno una voce owner/repo.',
    diag_connection_missing:
      'La connessione a GitHub o l’accesso alla rete non sono autorizzati.',
  },
  extGitlabMergeRequests: {
    card_name: 'Pannello GitLab',
    card_summary:
      'Modifiche e controlli delle merge request accanto alla sessione.',
    card_description:
      'Tieni una merge request GitLab accanto alla tua conversazione. Visualizza stato, job della pipeline e diff sull’head corrente. Avvia una sessione in un worktree separato per isolare un’attività.',
    help_readonly:
      'La versione 1 è di sola lettura. Commenta, approva ed esegui il merge in GitLab.',
    listing_first_run: 'Apri pannello merge request GitLab',
    panel_gitlab_mr: 'Merge request GitLab',
    panel_settings: 'Impostazioni pannello GitLab',
    action_open_mr: 'Apri merge request',
    action_start_worktree: 'Avvia sessione nel worktree',
    action_connect_gitlab: 'Connetti GitLab',
    perm_sessions_read_reason:
      'Trova collegamenti a merge request nei risultati degli strumenti di questa sessione.',
    perm_network_connect_reason:
      'Legge merge request, diff e job della pipeline dagli host GitLab che elenchi.',
    perm_secrets_use_reason:
      'Usa un riferimento credenziali opaco per l’accesso a GitLab. Il token è archiviato cifrato e mai esposto.',
    setting_hosts_label: 'Host GitLab',
    setting_hosts_help:
      'Aggiungi un host self-managed per nome, ad esempio gitlab.example.com.',
    'setting_timeout-ms_label': 'Timeout richiesta (ms)',
    'setting_max-output-bytes_label': 'Dimensione massima risposta (byte)',
    'setting_status-batch-size_label': 'Dimensione batch query stato',
    'setting_max-concurrent-requests_label': 'Richieste simultanee massime',
    label_ci_checks: 'Controlli CI',
    label_changed_files: 'File modificati',
    state_no_mr_linked:
      'Nessuna merge request GitLab collegata a questa sessione al momento.',
    error_unauthenticated:
      'GitLab ha rifiutato l’accesso per {{host}}. Connetti di nuovo GitLab.',
    error_unavailable: 'GitLab su {{host}} non ha risposto.',
    error_worktree_unavailable:
      'Il provider di worktree non è disponibile. Abilita Git worktree o riprova.',
    error_not_found:
      'Questa merge request non esiste o il tuo account non può vederla.',
    error_stale:
      'La merge request è cambiata. Aggiorna per caricare il nuovo head.',
    error_too_large:
      'Questo diff è troppo grande per essere mostrato qui. Aprilo in GitLab.',
    error_host_not_configured:
      '{{host}} non è nell’elenco degli host GitLab. Aggiungilo nelle impostazioni dell’estensione.',
    error_host_conflict: '{{host}} è già gestito dall’integrazione GitHub.',
  },
  extImBots: {
    card_name: 'Bot Feishu/Lark e QQ',
    card_summary:
      'Collega bot di messaggistica agli agenti Rox. Ogni chat ha la propria sessione.',
    card_description:
      'Crea quanti bot Feishu, Lark e QQ desideri. Ogni bot ha il proprio riferimento segreto opaco, la propria regola di accesso e il proprio agente. Ogni chat di ogni bot ha una cronologia separata e un recapito ripetuto non produce mai una seconda risposta.',
    tool_im_reply_title: 'Invia risposta del bot',
    adapter_platform_title: 'Adattatore piattaforma bot IM',
    perm_external_connect_reason:
      'Mantiene una connessione alla piattaforma di messaggistica per ciascun bot.',
    perm_secret_store_reason:
      'Applica il segreto di ciascun bot tramite un riferimento opaco senza leggerne il valore.',
    perm_sessions_read_reason:
      'Ispeziona le sessioni associate a ciascuna chat del bot.',
    perm_sessions_start_reason:
      'Consente all’agente scelto di gestire i messaggi in arrivo per ciascun bot.',
    setting_dedup_hours_label: 'Conservazione deduplicazione eventi (ore)',
    setting_live_channels_label: 'Attiva canali Feishu/Lark e QQ in diretta',
    page_title: 'Bot',
    action_add: 'Aggiungi bot',
    action_check: 'Verifica configurazione',
    action_remove: 'Rimuovi bot',
    field_platform: 'Piattaforma',
    field_app_id: 'ID applicazione',
    field_secret: 'Segreto applicazione',
    field_access: 'Chi può parlare con il bot',
    field_access_owner: 'Solo io',
    field_access_everyone: 'Chiunque possa raggiungerlo',
    field_agent: 'Agente',
    state_running: 'Connesso',
    state_stopped: 'Fermato',
    state_failed: 'Connessione non riuscita',
    state_simulator: 'Simulatore locale',
    error_conflict: 'Esiste già un bot con questo ID applicazione.',
    error_configuration: 'Le impostazioni del bot sono incomplete.',
    error_unavailable: 'Questa piattaforma non è disponibile.',
    error_live_disabled:
      'I canali in diretta sono disattivati. Sono attivi solo i simulatori locali.',
    error_uncertain:
      'La risposta potrebbe non essere stata recapitata. Controlla la chat prima di inviarla di nuovo.',
    error_permission: 'L’invio è disattivato per questo bot.',
    help_sessions:
      'Ogni chat di ogni bot ha la propria sessione. Invia /new nella chat per ricominciare.',
  },
  extInteractiveAnswers: {
    card_name: 'Risposte interattive',
    card_summary:
      'Grafici e domande con opzioni all’interno delle risposte dell’agente.',
    card_description:
      'Gli agenti rispondono con un grafico o una domanda con opzioni, mostrati in una vista verificata. La tua scelta viene restituita all’agente una sola volta. Ogni scheda dispone di una versione testuale, anche quando l’estensione è disattivata.',
    help_text_version:
      'Apri la versione testuale sotto una scheda per leggere lo stesso contenuto senza la scheda.',
    tool_present_title: 'Mostra una risposta interattiva',
    perm_sessions_read_reason:
      'Legge la sessione agente che contiene la scheda.',
    perm_sessions_write_reason: 'Invia la tua risposta selezionata all’agente.',
    'setting_allow-charts_label': 'Consenti grafici',
    'setting_allow-charts_help':
      'Se disattivato, gli agenti rispondono con testo e tabelle anziché grafici.',
    'setting_allow-choices_label': 'Consenti domande con opzioni',
    'setting_allow-choices_help':
      'Se disattivato, gli agenti chiedono via testo e rispondi nel tuo messaggio.',
    error_invalid_input:
      'Questa scheda è stata rifiutata: il suo contenuto non è valido.',
    error_policy_denied:
      'Questo tipo di scheda è disattivato nelle impostazioni dell’estensione.',
    error_too_late: 'L’agente non attende più questa risposta.',
    error_permission_revoked:
      'Impossibile inviare risposte: l’estensione ha perso l’autorizzazione di scrittura nelle sessioni.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'Trova issue Linear tramite chiave e aprile come schede.',
    card_description:
      'Usa il tuo account Linear tramite il server MCP ufficiale di Linear. Chiedi una issue tramite chiave per ottenere una scheda con titolo, stato e assegnatario. Solo lettura in questa versione.',
    help_overview:
      'Disattivando l’estensione la connessione a Linear resta attiva. Disconnettila in Impostazioni → Integrazioni.',
    listing_first_run: 'Apri una issue Linear',
    tool_find_issue_title: 'Trova issue Linear tramite chiave',
    page_settings_title: 'Linear',
    action_open_issue: 'Apri issue Linear',
    action_open_in_linear: 'Apri in Linear',
    perm_connections_use_reason:
      'Chiama Linear tramite la connessione MCP ufficiale che hai autorizzato.',
    perm_sessions_read_reason:
      'Elimina lo stato in cache delle issue quando una sessione si chiude o si aggiorna.',
    perm_network_connect_reason:
      'Raggiunge l’endpoint MCP ospitato da Linear su mcp.linear.app.',
    setting_issue_card_fields_label: 'Campi sulla scheda issue',
    setting_issue_card_fields_help:
      'Elenco di campi da mostrare separati da virgole: state, assignee, priority, labels.',
    field_state: 'Stato',
    field_assignee: 'Assegnatario',
    field_priority: 'Priorità',
    status_connected: 'Connesso',
    error_not_connected:
      'Linear non è connesso. Connettilo in Impostazioni → Integrazioni.',
    error_consent_revoked:
      'L’accesso a Linear è stato revocato per questa estensione.',
    error_issue_not_found:
      'Nessuna issue con questa chiave è visibile al tuo account.',
    error_invalid_key: 'Inserisci una chiave come ENG-123.',
    error_admin_approval_required:
      'Il tuo spazio di lavoro Linear richiede l’approvazione di un amministratore per questa app.',
    error_upstream_unavailable:
      'Il server MCP di Linear non è disponibile al momento.',
  },
  extMachineFiles: {
    card_name: 'File del computer',
    card_summary:
      'Esplora, carica e rinomina file in una cartella autorizzata su un computer.',
    card_description:
      'Lavora con i file su un computer Rox o un computer associato all’interno di una cartella da te autorizzata. Carica file in blocchi riprendibili, rinominali, aprili e passa un file all’agente di una sessione.',
    help_grant:
      'Scegli una cartella. L’estensione non può leggere né modificare nulla al di fuori di essa.',
    listing_first_run: 'Apri File del computer',
    panel_machine_files: 'File del computer',
    panel_session_files: 'File della sessione',
    panel_settings: 'Impostazioni File del computer',
    action_open: 'Apri file',
    action_rename: 'Rinomina',
    action_send_to_agent: 'Invia all’agente',
    action_upload: 'Carica',
    command_open: 'Apri File del computer',
    adapter_files: 'Adattatore esecutore file del computer',
    perm_sessions_read_reason:
      'Verifica quale sessione riceve un file allegato.',
    perm_sessions_write_reason:
      'Allega un file selezionato a un prompt di una sessione che puoi modificare.',
    perm_files_read_reason:
      'Elenca la cartella autorizzata e apre i file selezionati.',
    perm_files_write_reason:
      'Carica file, rinomina elementi e crea cartelle nella cartella autorizzata.',
    'setting_show-hidden_label': 'Mostra file nascosti',
    'setting_chunk-size-bytes_label': 'Dimensione blocco caricamento',
    'setting_start-in-session-workspace_label':
      'Apri la scheda sessione nello spazio di lavoro della sessione',
    state_empty_directory: 'Questa cartella è vuota.',
    toast_renamed: 'File rinominato.',
    toast_attached_to_agent: 'File allegato alla sessione agente.',
    error_path_escape: 'Questo percorso è esterno alla cartella autorizzata.',
    error_grant_revoked: 'L’accesso a questa cartella è stato revocato.',
    error_name_exists: 'Esiste già un elemento con questo nome.',
    error_invalid_name: 'Questo nome non è consentito.',
    error_machine_offline: 'Il computer è offline.',
    error_permission_denied:
      'Autorizzazione necessaria per eseguire questa azione.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Allega pagine Notion e leggi i loro blocchi in chat.',
    card_description:
      'Usa il tuo account Notion tramite il server MCP ufficiale di Notion. Allega una pagina, poi fai domande sui suoi blocchi. Rox legge solo le pagine che hai allegato e non salva alcun contenuto delle pagine.',
    help_overview:
      'Per copiare pagine Notion nei documenti Rox, usa Importa in Impostazioni → Integrazioni.',
    listing_first_run: 'Allega una pagina Notion',
    action_attach_page: 'Allega pagina Notion',
    action_open_in_notion: 'Apri in Notion',
    action_remove: 'Rimuovi',
    tool_read_block_title: 'Leggi blocco Notion',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Pagine allegate',
    ui_no_attached_pages: 'Nessuna pagina Notion allegata al momento.',
    perm_connections_use_reason:
      'Chiama Notion tramite la connessione MCP ufficiale che hai autorizzato.',
    perm_sessions_read_reason:
      'Elimina i riferimenti di sessione in cache alla chiusura della sessione.',
    perm_network_connect_reason:
      'Raggiunge l’endpoint MCP ospitato da Notion su mcp.notion.com.',
    setting_max_block_bytes_label: 'Dimensione massima blocco (byte)',
    setting_max_block_bytes_help:
      'Limite massimo di testo restituito per la lettura di un singolo blocco (da 1024 a 65536).',
    error_not_connected:
      'Notion non è connesso. Connettilo in Impostazioni → Integrazioni.',
    error_consent_revoked:
      'L’accesso a Notion è stato revocato per questa estensione.',
    error_page_not_found:
      'Questa pagina non è stata trovata o non è condivisa con la tua connessione.',
    error_page_not_attached: 'Allega la pagina prima di leggerla.',
    error_block_too_large: 'Questo blocco supera il limite consentito.',
    error_upstream_unavailable:
      'Il server MCP di Notion non è disponibile al momento.',
  },
  extOfficeReadonly: {
    card_name: 'Documenti Office (sola lettura)',
    card_summary:
      'Visualizza in anteprima file DOCX, XLSX e PPTX senza modificare il file originale.',
    card_description:
      'Aggiunge un visualizzatore in sola lettura per documenti Word (DOCX), Excel (XLSX) e PowerPoint (PPTX) con modifica disattivata e nessuna sessione di sincronizzazione. I file originali restano rigorosamente invariati. Le piattaforme non supportate aprono un ripiego PDF o download.',
    help_overview:
      'La modalità di sola lettura non riscrive mai sul file originale né avvia una sessione di modifica collaborativa.',
    listing_first_run: 'Anteprima in sola lettura di un file Office locale',
    action_open: 'Apri in sola lettura',
    panel_viewer: 'Visualizzatore Office in sola lettura',
    command_open_file: 'Visualizza un file Office da questo computer',
    panel_settings: 'Documenti Office',
    tool_inspect_title: 'Ispeziona file Office in sola lettura',
    perm_documents_read_reason:
      'Legge i byte del documento Office aperto per l’anteprima.',
    perm_files_read_reason:
      'Legge un file Office locale scelto dall’utente senza importarlo né modificarlo.',
    setting_default_open_label:
      'Modalità di apertura predefinita per i file Office',
    setting_fallback_label: 'Modalità di ripiego su piattaforme non supportate',
    open_ask: 'Chiedi ogni volta',
    open_readonly: 'Anteprima in sola lettura',
    open_editor: 'Editor Rox completo',
    fallback_pdf: 'Mostra ripiego PDF',
    fallback_download: 'Offri download del file',
    badge_readonly: 'Sola lettura',
    ui_fallback_banner:
      'Visualizzazione modalità di ripiego ({{mode}}): {{reason}}',
    ui_source_hash: 'SHA-256 origine: {{hash}}',
    ui_no_document:
      'Seleziona un file DOCX, XLSX o PPTX per visualizzarlo in anteprima in sola lettura.',
    error_unsupported_platform:
      'Questa piattaforma non può eseguire il visualizzatore Office nativo. È attiva la modalità di ripiego.',
    error_unsupported_format: 'Sono supportati solo i file DOCX, XLSX e PPTX.',
    error_render_failed:
      'Il visualizzatore non è riuscito a mostrare questo documento. È attiva la modalità di ripiego.',
    error_permission: 'L’accesso in lettura a questo file non è autorizzato.',
    diag_no_read_permission:
      'Non sono concesse né documents.read né files.read.',
  },
  extProjectMemory: {
    card_name: 'Memoria progetto',
    card_summary:
      'Conserva la conoscenza a lungo termine del progetto con la relativa origine, condivisa da ogni agente del progetto.',
    card_description:
      'Gli agenti salvano fatti, decisioni e procedure nella memoria del progetto corrente. Ogni voce conserva origine e autore. Qualsiasi agente dello stesso progetto può recuperarla; i progetti vicini non la vedono mai. Le voci eliminate vengono escluse da ogni ricerca futura.',
    help_overview:
      'Chiedi a un agente di ricordare un fatto o usa Ricorda nel progetto su un messaggio. La memoria è strettamente isolata per singolo progetto.',
    listing_first_run: 'Apri memoria progetto',
    panel_memory: 'Memoria progetto',
    panel_settings: 'Memoria progetto',
    action_remember: 'Ricorda nel progetto',
    tool_search_title: 'Cerca nella memoria progetto',
    tool_add_title: 'Salva nella memoria progetto',
    tool_get_title: 'Leggi voce della memoria progetto',
    tool_forget_title: 'Elimina voce della memoria progetto',
    perm_sessions_read_reason:
      'Individua il progetto della sessione corrente e collega il catalogo della memoria progetto.',
    perm_documents_read_reason:
      'Legge i metadati del progetto per mostrare la memoria al suo interno.',
    perm_messages_read_reason:
      'Acquisisce il riferimento del messaggio selezionato come provenienza della voce.',
    'setting_inject-catalog_label':
      'Aggiungi un riepilogo della memoria alle istruzioni dell’agente',
    'setting_catalog-max-chars_label':
      'Limite dimensione riepilogo catalogo (caratteri)',
    'setting_catalog-max-chars_help':
      'Numero massimo di caratteri inseriti nelle istruzioni dell’agente (da 500 a 3900).',
    'setting_agents-may-write_label': 'Gli agenti possono salvare voci',
    'setting_max-results_label': 'Limite predefinito risultati di ricerca',
    'setting_max-results_help':
      'Numero massimo di voci restituite per chiamata di ricerca per impostazione predefinita (da 5 a 100).',
    kind_fact: 'Fatto',
    kind_preference: 'Preferenza',
    kind_decision: 'Decisione',
    kind_procedure: 'Procedura',
    kind_episode: 'Episodio',
    kind_reference: 'Riferimento',
    ui_empty: 'Nessuna voce nella memoria del progetto al momento.',
    ui_open_project_first: 'Apri un progetto per visualizzarne la memoria.',
    ui_delete_record: 'Elimina voce',
    ui_source_label: 'Origine: {{source}}',
    error_project_context_required:
      'Apri un progetto per usare la memoria progetto.',
    error_name_exists: 'Esiste già una voce con questo nome nel progetto.',
    error_not_found_in_scope: 'Voce di memoria non trovata in questo progetto.',
    error_secret_detected: 'Il testo sembra un segreto. Nulla è stato salvato.',
    error_unsafe_content:
      'Il testo sembra un tentativo di prompt injection. Nulla è stato salvato.',
    error_version_conflict:
      'La voce è cambiata contemporaneamente. Rileggila e riprova.',
    error_permission_denied:
      'L’estensione non dispone dell’autorizzazione per questa azione.',
  },
  extProviderLimits: {
    card_name: 'Limiti provider',
    card_summary:
      'Quota rimanente, origine e orario di ripristino per ciascun provider.',
    card_description:
      'Mostra affiancata la quota di ogni provider connesso in una barra compatta con percentuale residua, origine del dato e orario di ripristino. Quando un provider non ha alcuna rilevazione, mostra un valore sconosciuto e l’orario dell’ultimo aggiornamento invece di inventare zero.',
    help_overview:
      'Un provider mostra Sconosciuto finché non viene ricevuta una rilevazione. Le credenziali API sono richiamate solo tramite un riferimento segreto opaco gestito dall’host.',
    listing_first_run: 'Apri barra limiti provider',
    panel_limits: 'Limiti provider',
    panel_settings: 'Limiti provider',
    command_refresh: 'Aggiorna limiti provider',
    perm_connections_use_reason:
      'Elenca i provider connessi e legge le istantanee della loro quota.',
    perm_network_connect_reason:
      'Legge il saldo dell’account DeepSeek da api.deepseek.com.',
    perm_secrets_use_reason:
      'Autorizza la richiesta del saldo con un riferimento segreto opaco applicato dall’host. L’estensione non vede mai il segreto.',
    setting_compact_window_label: 'Finestra nella vista compatta',
    setting_warn_at_label: 'Soglia di avviso (%)',
    setting_deepseek_ref_label: 'Riferimento segreto DeepSeek',
    setting_deepseek_ref_help:
      'ID riferimento segreto opaco gestito da Rox; le chiavi in chiaro vengono rifiutate.',
    setting_deepseek_budget_label: 'Budget ricarica DeepSeek (USD)',
    window_weekly: 'Settimanale',
    window_five_hour: 'Cinque ore',
    value_unknown: 'Sconosciuto',
    value_left: '{{percent}}% rimanente',
    value_resets: 'Si ripristina {{time}}',
    value_last_update: 'Ultimo aggiornamento: {{time}}',
    value_never: 'mai',
    value_source: 'Origine: {{source}}',
    level_normal: 'Normale',
    level_warn: 'Avviso',
    level_critical: 'Critico',
    level_unknown: 'Sconosciuto',
    error_key_rejected: 'Il provider ha rifiutato le credenziali.',
    error_no_permission:
      'L’accesso alla rete o ai segreti per questo provider non è autorizzato.',
    error_unreachable:
      'Il provider non ha risposto. Viene mostrata l’ultima rilevazione nota.',
    diag_no_permissions:
      'Non sono concesse autorizzazioni di lettura dei provider.',
    diag_raw_secret_rejected:
      'Il riferimento configurato sembra una chiave API in chiaro anziché un riferimento opaco al segreto.',
    ui_refresh_done: 'Limiti provider aggiornati',
    ui_no_providers: 'Nessun provider connesso configurato',
  },
  extRalphLoops: {
    card_name: 'Cicli Ralph',
    card_summary: 'Un nuovo sottoagente per ogni iterazione.',
    card_description:
      'Avvia un ciclo Ralph con un obiettivo. Rox avvia un nuovo agente a ogni giro passandogli solo l’obiettivo e il report sintetico precedente. Il ciclo termina al completamento, in caso di blocco, al limite di giri o con arresto anticipato.',
    help_overview:
      'Il completamento si basa sul report del worker. Ogni giro avvia una sessione agente isolata e concorre al budget globale dei giri.',
    listing_task: 'Esegui iterazioni Ralph con agenti nuovi a ogni giro',
    listing_example:
      'Esegui due passaggi espliciti con sessioni sottoagente distinte, rispetto del budget globale e arresto anticipato.',
    listing_cap_fresh_agent: 'Nuova sessione sottoagente isolata a ogni giro',
    listing_cap_budget: 'Tetto globale ai giri e report di passaggio limitati',
    listing_cap_stop:
      'L’arresto anticipato ferma il giro attivo e impedisce passaggi successivi',
    listing_first_run: 'Ferma ciclo Ralph attivo',
    kw_ralph: 'ralph',
    kw_loop: 'ciclo',
    kw_iteration: 'iterazione',
    kw_stop: 'ferma',
    tool_ralph_title: 'Esegui ciclo Ralph',
    tool_ralph_report_title: 'Invia report giro Ralph',
    command_stop_ralph: 'Ferma ciclo Ralph',
    panel_settings: 'Cicli Ralph',
    perm_sessions_read_reason:
      'Legge le informazioni della sessione chiamante e i report dei giri.',
    perm_sessions_start_reason:
      'Avvia una nuova sessione agente per giro fino al limite configurato.',
    perm_sessions_write_reason:
      'Ferma le sessioni dei giri attivi avviate da questo ciclo.',
    perm_agents_delegate_reason:
      'Delega giri di iterazione isolati dalla sessione corrente.',
    'setting_max-rounds_label': 'Limite di giri',
    'setting_max-rounds_help':
      'Numero predefinito di giri e tetto massimo richiedibile da una singola richiesta (1-256).',
    'setting_max-handoff-chars_label':
      'Lunghezza massima report di passaggio (caratteri)',
    'setting_max-handoff-chars_help':
      'Report strutturato massimo passato tra giri consecutivi.',
    'setting_max-result-chars_label':
      'Lunghezza massima risultato finale (caratteri)',
    'setting_max-result-chars_help':
      'Limite massimo per il risultato Ralph finale serializzato.',
    'setting_agent-id_label': 'Agente per i giri',
    'setting_agent-id_help':
      'Lascia vuoto per usare l’agente della sessione chiamante.',
    ui_status_running: 'In esecuzione (giro {{rounds}})',
    ui_status_complete: 'Completato (round: {{rounds}})',
    ui_status_blocked: 'Bloccato (round: {{rounds}})',
    'ui_status_budget-limited': 'Limite di round raggiunto: {{rounds}}',
    ui_status_aborted: 'Fermato al giro {{rounds}}',
    'ui_status_round-failed': 'Il giro {{rounds}} non è riuscito senza report',
    ui_agents_started: 'Nuove sessioni avviate: {{count}}',
    ui_stop: 'Ferma',
    ui_stop_requested: 'Arresto richiesto per il ciclo Ralph attivo.',
    ui_no_active_run: 'Nessun ciclo Ralph attivo da fermare.',
    aria_ralph_card: 'Stato esecuzione ciclo Ralph',
    aria_stop_ralph: 'Ferma questo ciclo Ralph',
    aria_settings_page: 'Impostazioni Cicli Ralph',
    diag_sessions_read_missing: 'L’autorizzazione sessions.read è revocata.',
    diag_sessions_start_missing: 'L’autorizzazione sessions.start è revocata.',
    diag_sessions_write_missing: 'L’autorizzazione sessions.write è revocata.',
    diag_max_rounds_invalid:
      'Il limite di giri deve essere un numero intero tra 1 e 256.',
    error_round_failed: 'Il giro {{round}} è terminato senza report.',
    error_invalid_result:
      'Un giro ha restituito un report non conforme allo schema.',
    error_args_invalid:
      'L’obiettivo è vuoto o il limite di round è fuori dall’intervallo 1..{{max}}.',
    error_aborted: 'Il ciclo Ralph è stato fermato.',
  },
  extReadAloud: {
    card_name: 'Lettura ad alta voce',
    card_summary:
      'Ascolta una singola risposta dell’assistente e ferma la riproduzione in qualsiasi momento.',
    card_description:
      'Aggiunge i controlli Leggi ad alta voce e Ferma lettura alle risposte completate dell’assistente. Al sintetizzatore viene inviato solo il testo visibile della singola risposta selezionata: messaggi vicini, blocchi di codice, tabelle, chiamate a strumenti, ragionamento e campi nascosti non vengono mai inviati.',
    help_overview:
      'Le voci del dispositivo mantengono la sintesi vocale sul tuo computer. Le voci cloud Rox richiedono un’autorizzazione esplicita.',
    listing_first_run: 'Ferma la lettura ad alta voce corrente',
    action_read: 'Leggi ad alta voce',
    action_stop: 'Ferma lettura',
    panel_settings: 'Lettura ad alta voce',
    tool_plan_title: 'Pianifica segmenti vocali per un messaggio',
    perm_messages_read_reason:
      'Legge il testo visibile della singola risposta dell’assistente che hai selezionato.',
    perm_connections_use_reason:
      'Sintetizza il parlato usando le voci cloud Rox quando abilitato.',
    setting_synthesizer_label: 'Origine voce',
    setting_voice_label: 'Voce',
    setting_segment_seconds_label: 'Durata obiettivo segmento (secondi)',
    synth_device: 'Questo dispositivo',
    synth_cloud: 'Cloud Rox',
    error_permission:
      'La lettura è disattivata. Consenti l’accesso alla risposta selezionata.',
    error_unavailable:
      'Nessuna voce di sintesi vocale è disponibile su questo dispositivo.',
    error_synthesis:
      'Sintesi vocale non riuscita. Fai clic di nuovo per riprovare.',
    diag_missing_message_read:
      'L’autorizzazione messages.read non è concessa; Lettura ad alta voce non può leggere le risposte.',
    ui_stopped: 'Lettura ad alta voce fermata',
    ui_started: 'Lettura risposta ad alta voce',
  },
  extRussianGlossary: {
    card_name: 'Spiegazioni in russo',
    card_summary:
      'Glossario locale in russo per comandi e suggerimenti di estensioni di terze parti con confronto originale/russo.',
    card_description:
      'Mostra una spiegazione locale in russo accanto al testo originale inglese per descrizioni, comandi e suggerimenti di estensioni di terze parti. Comandi, flag, percorsi e nomi di prodotti restano invariati. Il russo integrato in Rox non dipende da questa estensione e nessun log, campo, messaggio o codice viene mai inviato a traduttori.',
    help_overview:
      'Questa estensione non dichiara alcuna autorizzazione di rete. Tutte le consultazioni del glossario restano locali nel tuo profilo.',
    listing_first_run: 'Apri Glossario russo',
    panel_glossary: 'Spiegazioni in russo',
    panel_settings: 'Spiegazioni in russo',
    command_lookup: 'Cerca spiegazione in russo',
    tool_glossary_lookup_title: 'Cerca voce nel glossario russo',
    setting_enabled_label:
      'Mostra spiegazioni in russo sulle schede di terze parti',
    'setting_show-original-first_label':
      'Mostra il testo originale prima della formulazione in russo',
    setting_preserve_label: 'Nomi aggiuntivi da mantenere invariati',
    setting_preserve_help:
      'Un identificatore o nome di marca per riga (max 2.000 caratteri).',
    ui_original_label: 'Originale',
    ui_russian_label: 'Spiegazione in russo',
    ui_no_translation: 'Nessuna spiegazione locale in russo al momento',
    ui_privacy_note:
      'Solo glossario locale: nessun accesso alla rete; log, campi, messaggi e codice sono esclusi.',
    error_not_eligible:
      'Origine esclusa: log, campi di moduli, messaggi di chat e codice non vengono mai tradotti.',
    error_fragment_lost:
      'La formulazione in russo ha omesso un comando o nome protetto ed è stata rifiutata.',
    error_entry_too_long:
      'Il testo del glossario è limitato a 2.400 caratteri.',
    diag_disabled_by_setting:
      'Le spiegazioni in russo sono in pausa nelle impostazioni dell’estensione.',
  },
  extSessionCollab: {
    card_name: 'Sessioni condivise',
    card_summary:
      'Condivisione in sola lettura, scrittura limitata e fork per le sessioni di agenti.',
    card_description:
      'Condividi una sessione agente con un collega con accesso in sola lettura o scrittura limitata e decidi separatamente se può creare una propria copia. Revocare l’accesso chiude il suo flusso e blocca subito un nuovo ingresso.',
    help_overview:
      'Apri «Collabora» su una sessione di tua proprietà per gestire livelli di accesso, consenso al fork e registro di controllo. Disattivando l’estensione si rimuovono i controlli di collaborazione, mantenendo intatte la condivisione di base e le copie esistenti.',
    listing_first_run: 'Crea la mia copia di una sessione condivisa',
    action_collaborate: 'Collabora',
    panel_collab: 'Collaborazione sessione',
    panel_settings: 'Sessioni condivise',
    command_fork_session: 'Crea la mia copia (Fork sessione)',
    keyword_fork: 'fork',
    keyword_share: 'condividi',
    tool_collab_status_title: 'Verifica stato collaborazione',
    perm_sessions_read_reason: 'Legge la sessione ed elenca chi vi ha accesso.',
    perm_sessions_write_reason:
      'Aggiorna i livelli di condivisione, revoca gli accessi o invia prompt in scrittura limitata.',
    perm_sessions_start_reason:
      'Crea la tua copia di una sessione condivisa quando il fork è consentito.',
    'setting_default-tier_label': 'Livello di accesso predefinito',
    'setting_default-tier_help':
      'Livello di accesso iniziale quando condividi una sessione.',
    'setting_allow-fork-by-default_label':
      'Consenti la creazione di una copia per impostazione predefinita',
    'setting_allow-fork-by-default_help':
      'Indica se le nuove condivisioni permettono ai colleghi di fare il fork della cronologia completata.',
    'setting_share-ttl-hours_label': 'Scadenza condivisione predefinita (ore)',
    'setting_share-ttl-hours_help':
      'Ore prima che una condivisione scada automaticamente (0 significa nessuna scadenza, max 720).',
    'setting_max-active-shares_label':
      'Condivisioni attive massime per sessione',
    'setting_max-active-shares_help':
      'Limite massimo di collaboratori attivi per sessione, da 1 a 100.',
    tier_view: 'Sola visualizzazione',
    tier_write: 'Scrittura limitata',
    switch_fork: 'Consenti creazione copia',
    action_grant: 'Condividi accesso',
    action_fork: 'Crea la mia copia',
    action_revoke: 'Revoca accesso',
    ui_user_placeholder: 'ID utente collaboratore…',
    ui_user_aria: 'ID utente collaboratore',
    ui_shares_heading: 'Collaboratori attivi',
    ui_no_shares: 'Nessuna condivisione attiva per questa sessione.',
    ui_audit_heading: 'Registro controllo accessi',
    ui_no_audit: 'Nessun evento di controllo registrato al momento.',
    ui_open_session_first:
      'Apri una sessione agente per gestire la collaborazione.',
    ui_fork_allowed_badge: 'Fork consentito',
    ui_fork_blocked_badge: 'Fork disattivato',
    ui_diag_ok: 'Sessioni condivise funziona correttamente.',
    error_write_refused: 'Questa condivisione è di sola visualizzazione.',
    error_fork_refused: 'Il proprietario non ha consentito le copie.',
    error_revoked: 'L’accesso a questa sessione è stato revocato.',
    error_expired: 'Questa condivisione è scaduta.',
    error_permission_denied:
      'Mancano le autorizzazioni di sessione richieste per la collaborazione.',
    error_invalid_settings:
      'Le impostazioni di collaborazione sono fuori dai limiti consentiti.',
  },
  extSessionEnvironment: {
    card_name: 'Ambiente di sessione',
    card_summary:
      'Esegui le chiamate a strumenti di una sessione su un host SSH consentito in una cartella scelta.',
    card_description:
      'Aggiunge un selettore di host SSH e cartella di lavoro alle sessioni di agenti. Gli alias degli host devono essere autorizzati esplicitamente e le loro chiavi SSH devono essere fissate. In caso di disconnessione le chiamate falliscono in modo pulito e nulla ripiega mai sull’esecuzione locale.',
    help_overview:
      'Aggiungi gli alias host SSH e le impronte SHA256 nelle impostazioni. Se il collegamento SSH cade, la sessione resta vincolata a quell’host e rifiuta l’esecuzione finché non viene riconnessa o azzerata da te.',
    listing_first_run: 'Ispeziona pannello ambiente di sessione',
    adapter_ssh_env: 'Esecutore ambiente di sessione SSH',
    action_choose_env: 'Scegli ambiente SSH',
    panel_environment: 'Ambiente di sessione',
    panel_settings: 'Host SSH',
    perm_sessions_read_reason:
      'Legge la sessione agente attiva e la selezione del suo ambiente.',
    perm_sessions_write_reason:
      'Registra l’host SSH e la cartella scelti nella sessione.',
    perm_process_launch_reason:
      'Avvia il client OpenSSH locale sul computer desktop associato.',
    perm_network_connect_reason:
      'Apre una connessione SSH solo verso gli host consentiti.',
    perm_files_read_reason:
      'Legge su richiesta gli alias host dalla tua configurazione SSH.',
    setting_hosts_label: 'Alias host SSH consentiti',
    setting_hosts_help:
      'Alias SSH separati da virgole consentiti per la selezione. Vuoto significa nessuno.',
    setting_host_keys_label: 'Chiavi host SSH fissate',
    setting_host_keys_help: 'Voci host=SHA256:... separate da punto e virgola.',
    setting_connect_timeout_label: 'Timeout connessione (ms)',
    label_local_machine: 'Computer locale',
    ui_host: 'Host: {{host}}',
    ui_cwd: 'Cartella: {{cwd}}',
    ui_status_connected: 'Connesso',
    ui_status_disconnected: 'Disconnesso (nessun ripiego locale)',
    ui_status_revoked: 'Concessione revocata',
    error_unreachable:
      'Impossibile raggiungere {{host}}. Nulla è stato eseguito localmente.',
    error_host_key:
      'La chiave SSH di {{host}} è sconosciuta o cambiata. Verifica prima l’impronta.',
    error_not_directory: '{{host}} non contiene questa cartella.',
    error_unknown_host: 'L’host {{host}} non è nell’elenco consentiti.',
    diag_no_hosts: 'Nessun host SSH è ancora nell’elenco consentiti.',
    diag_missing_ssh_perms:
      'Le autorizzazioni di esecuzione SSH (process.launch / network.connect) non sono concesse.',
    ui_selected_toast: 'Ambiente di sessione aggiornato',
  },
  extSessionHandoff: {
    card_name: 'Passaggio di sessione',
    card_summary:
      'Trasferisci una parte selezionata di una sessione a un altro agente o computer, mantenendo il collegamento all’originale.',
    card_description:
      'Continua il lavoro in una nuova sessione su un altro provider o computer. Scegli l’intervallo di turni, verifica cosa viene incluso ed escluso, poi conferma. Ripetere l’operazione non crea duplicati e credenziali o file non autorizzati vengono sempre esclusi.',
    help_overview:
      'L’anteprima mostra ogni credenziale esclusa e ogni allegato inaccessibile prima di confermare il trasferimento.',
    listing_first_run: 'Avvia passaggio di sessione',
    panel_handoff: 'Passaggio',
    panel_settings: 'Passaggio di sessione',
    action_handoff_up_to_here: 'Passa fino a qui',
    command_start_handoff: 'Passa intervallo di sessione',
    keyword_handoff: 'passaggio',
    keyword_transfer: 'trasferimento',
    tool_preview_title: 'Anteprima passaggio di sessione',
    tool_start_title: 'Avvia passaggio di sessione confermato',
    perm_sessions_read_reason:
      'Legge l’intervallo di turni selezionato nella sessione di origine per preparare il documento di passaggio.',
    perm_sessions_start_reason:
      'Apre la sessione di destinazione sull’agente o sul computer scelto.',
    perm_files_read_reason:
      'Allega file dall’intervallo selezionato che sei autorizzato ad aprire.',
    'setting_default-target-agent_label': 'Agente di destinazione predefinito',
    'setting_include-tool-output_label':
      'Includi output degli strumenti nel documento di passaggio',
    'setting_max-document-chars_label':
      'Dimensione massima documento di passaggio (caratteri)',
    'setting_require-explicit-confirmation_label':
      'Richiedi conferma esplicita prima di creare la sessione di destinazione',
    preview_title: 'Controlla il passaggio',
    preview_excluded: 'Esclusi',
    preview_confirm: 'Conferma passaggio',
    status_created: 'Passato',
    status_picked_up: 'Preso in carico',
    status_failed: 'Non preso in carico',
    card_from: 'Continuato da {{session}}',
    card_to: 'Continuato in {{session}}',
    excluded_credential: 'Sembra una credenziale',
    excluded_no_access: 'Nessun accesso a questo file',
    excluded_too_large:
      'Ridotto per rientrare nel limite di dimensione del documento',
    error_confirmation_required:
      'È richiesta la conferma esplicita dell’utente prima del passaggio.',
    error_permission_denied:
      'L’estensione non dispone dell’autorizzazione per questo passaggio.',
  },
  extSessionResume: {
    card_name: 'Ripresa sessione',
    card_summary: 'Continua un turno interrotto da un riavvio.',
    card_description:
      'Quando un riavvio interrompe un agente a metà turno, Rox continua quel turno una volta automaticamente. Se lo stesso turno fallisce una seconda volta, Rox chiede una conferma manuale esplicita per evitare cicli infiniti.',
    help_overview:
      'La ripresa automatica avviene al massimo una volta per catena di interruzioni. Dopo un secondo errore scegli tu quali sessioni continuare o ignorare.',
    listing_task: 'Recupera i turni interrotti dopo un riavvio',
    listing_example:
      'Riprendi automaticamente un turno interrotto una sola volta e chiedi conferma dopo un secondo errore.',
    listing_cap_auto_once:
      'Recupero idempotente automatico una sola volta dopo un riavvio',
    listing_cap_no_loop:
      'Il secondo errore richiede conferma manuale esplicita (nessun ciclo infinito)',
    listing_cap_recovery_card:
      'Scheda di recupero per continuare le sessioni selezionate o ignorarle',
    listing_first_run: 'Continua sessioni interrotte',
    kw_resume: 'riprendi',
    kw_recovery: 'recupero',
    kw_restart: 'riavvio',
    tool_resume_status_title: 'Stato ripresa sessione',
    panel_recovery: 'Sessioni interrotte',
    panel_settings: 'Ripresa sessione',
    command_continue_interrupted: 'Continua sessioni interrotte',
    perm_sessions_read_reason:
      'Trova le sessioni il cui ultimo turno è stato interrotto da un riavvio.',
    perm_sessions_write_reason:
      'Invia un prompt di continuazione per riprendere una sessione interrotta.',
    setting_policy_label: 'Dopo un riavvio',
    setting_policy_help:
      'Cosa fare quando il turno di una sessione viene interrotto per la prima volta.',
    setting_policy_resume: 'Continua automaticamente una volta',
    setting_policy_ask: 'Chiedi conferma prima di continuare',
    setting_policy_off: 'Non fare nulla',
    'setting_repeat-policy_label': 'Dopo un secondo errore',
    'setting_repeat-policy_help':
      'Cosa fare se un turno ripreso viene interrotto di nuovo.',
    'setting_repeat-policy_ask': 'Richiedi conferma esplicita',
    'setting_repeat-policy_off': 'Ferma e cancella marcatore',
    setting_concurrency_label: 'Ripristini simultanei',
    setting_concurrency_help:
      'Numero massimo di sessioni interrotte riprese contemporaneamente (1-4).',
    'setting_selection-limit_label': 'Limite selezione individuale',
    'setting_selection-limit_help':
      'Numero massimo di sessioni elencate singolarmente nella scheda di recupero (1-50).',
    ui_card_title: 'Continuare le sessioni interrotte?',
    ui_card_continue: 'Continua selezionate',
    ui_card_dismiss: 'Non continuare',
    ui_no_interrupted: 'Nessuna sessione interrotta in attesa di recupero.',
    ui_resume_confirmed: 'Sessioni selezionate messe in coda per continuare.',
    ui_resume_dismissed: 'Sessioni interrotte ignorate.',
    'ui_status_awaiting-decision': 'In attesa di conferma',
    ui_status_queued: 'In coda',
    ui_status_resuming: 'Ripresa in corso',
    ui_status_resumed: 'Ripresa',
    ui_status_failed: 'Impossibile continuare',
    aria_recovery_card: 'Scheda decisione recupero sessioni',
    aria_recovery_panel: 'Pannello laterale sessioni interrotte',
    aria_settings_page: 'Impostazioni Ripresa sessione',
    aria_select_session: 'Seleziona sessione {{title}} da continuare',
    aria_continue_selected: 'Continua le sessioni interrotte selezionate',
    aria_dismiss_all: 'Non continuare le sessioni interrotte',
    diag_sessions_read_missing: 'L’autorizzazione sessions.read è revocata.',
    diag_sessions_write_missing:
      'L’autorizzazione sessions.write è revocata; impossibile riprendere le sessioni.',
    diag_concurrency_invalid:
      'I ripristini simultanei devono essere un numero intero tra 1 e 4.',
    error_busy: 'La sessione è già in esecuzione.',
    error_failed: 'Impossibile continuare: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Ricerca sessioni',
    card_summary:
      'Trova sessioni di agenti precedenti per frase, entro il tuo ambito di accesso.',
    card_description:
      'Permette a te e all’agente di cercare sessioni precedenti per frase e passare direttamente al messaggio trovato. I risultati e i suggerimenti di completamento provengono solo dalle sessioni che puoi già aprire.',
    help_overview:
      'Usa il comando di ricerca o lascia che l’agente chiami gli strumenti di ricerca sessioni. Le sessioni altrui non compaiono mai nei risultati o nei suggerimenti e la ricerca integrata di Rox resta disponibile anche se disattivata.',
    listing_first_run: 'Apri ricerca sessioni',
    panel_results: 'Ricerca sessioni',
    panel_settings: 'Ricerca sessioni',
    command_open_search: 'Cerca nelle sessioni passate',
    keyword_search: 'cerca',
    keyword_history: 'cronologia',
    tool_session_search_title: 'Cerca nelle sessioni passate',
    tool_session_event_search_title: 'Cerca nei messaggi della sessione',
    tool_session_event_read_title: 'Leggi messaggio trovato',
    perm_sessions_read_reason:
      'Trova messaggi precedenti per frase nelle sessioni che puoi già aprire.',
    'setting_max-search-results_label': 'Risultati massimi',
    'setting_max-search-results_help':
      'Limite massimo di corrispondenze restituite per ricerca, da 1 a 100.',
    'setting_search-timeout-ms_label': 'Timeout ricerca (ms)',
    'setting_search-timeout-ms_help':
      'Tempo massimo di attesa per i risultati di ricerca, da 1000 a 30000 ms.',
    setting_scope_label: 'Ambito di ricerca',
    setting_scope_help:
      'Limita le corrispondenze al progetto corrente oppure cerca in tutte le sessioni che puoi aprire.',
    setting_scope_same_project: 'Solo stesso progetto',
    setting_scope_all_accessible: 'Tutte le sessioni accessibili',
    'setting_highlight-context-lines_label':
      'Righe di contesto attorno alla corrispondenza',
    'setting_highlight-context-lines_help':
      'Numero di righe circostanti mostrate nelle anteprime, da 1 a 10.',
    ui_query_placeholder: 'Cerca messaggi nelle sessioni passate…',
    ui_query_aria: 'Cerca nelle sessioni passate per frase',
    ui_search_button: 'Cerca',
    ui_suggestions_label: 'Suggerimenti',
    ui_results_count: '{{count}} corrispondenze',
    ui_jump_to_message: 'Vai al messaggio',
    ui_selected_message: 'Messaggio selezionato {{messageId}} in {{sessionId}}',
    ui_empty_results: 'Nessun risultato. Restringi la frase o amplia l’ambito.',
    ui_capped_results: 'Troppi risultati. Restringi la frase.',
    ui_recent_queries: 'Ricerche recenti',
    ui_clear_recent: 'Cancella ricerche recenti',
    ui_scope_badge: 'Ambito: {{scope}}',
    ui_diag_ok: 'Ricerca sessioni funziona correttamente.',
    error_not_found: 'Nessun risultato o sessione non disponibile.',
    error_permission_denied:
      'È richiesta l’autorizzazione di lettura delle sessioni per cercare nelle sessioni passate.',
    error_invalid_settings:
      'Le impostazioni di ricerca sono fuori dai limiti consentiti.',
  },
  extSharedNotes: {
    card_name: 'Note condivise',
    card_summary:
      'Modifica note Markdown nelle conversazioni e revisiona le modifiche dell’agente prima di applicarle.',
    card_description:
      'Aggiunge una scheda nota Markdown modificabile nelle conversazioni e un pannello laterale per le proposte. Gli agenti propongono modifiche per singolo blocco invece di sovrascrivere direttamente. Più partecipanti possono accettare proposte indipendenti e annullare l’ultima modifica senza perdere le altre.',
    help_overview:
      'Apri una nota o chiedi a un agente di proporre modifiche. Accetta, rifiuta, annulla o ripristina ogni modifica di blocco in modo indipendente.',
    listing_first_run: 'Apri note condivise',
    panel_proposals: 'Proposte di modifica',
    panel_settings: 'Note condivise',
    action_review_proposals: 'Revisiona proposte di modifica',
    command_open_notes: 'Apri note condivise',
    tool_notes_read_title: 'Leggi nota condivisa',
    tool_notes_propose_title: 'Proponi modifica alla nota',
    tool_notes_resolve_title: 'Risolvi proposta nota',
    perm_sessions_read_reason:
      'Legge il contesto della sessione attiva per allegare schede nota e verificare l’accesso.',
    perm_messages_write_reason:
      'Inserisce o aggiorna la scheda della nota condivisa nella conversazione.',
    perm_documents_read_reason:
      'Legge i documenti Markdown per calcolare le differenze di blocco delle proposte.',
    perm_documents_write_reason:
      'Applica una modifica proposta a un documento solo dopo la tua accettazione.',
    'setting_agent-edits-require-review_label':
      'Le modifiche dell’agente richiedono revisione',
    'setting_agent-edits-require-review_help':
      'Mantiene le modifiche dell’agente come proposte finché un partecipante non le accetta.',
    'setting_autosave-delay-ms_label': 'Ritardo salvataggio automatico (ms)',
    'setting_max-proposal-bytes_label': 'Dimensione massima proposta (byte)',
    ui_accept: 'Accetta',
    ui_reject: 'Rifiuta',
    ui_undo: 'Annulla',
    ui_redo: 'Ripeti',
    ui_status_pending: 'Proposta',
    ui_status_accepted: 'Accettata',
    ui_status_rejected: 'Rifiutata',
    ui_status_undone: 'Annullata',
    ui_empty: 'Nessuna proposta di modifica per questa nota al momento',
    ui_resolved_by: 'Risolta da {{actor}}',
    error_proposal_stale:
      'La nota è cambiata dopo la creazione di questa proposta.',
    error_proposal_not_pending: 'Questa proposta non è più in sospeso.',
    error_version_conflict:
      'La proposta è cambiata. Ricaricala prima di continuare.',
    error_nothing_to_undo:
      'Questa proposta non ha alcuna modifica accettata da annullare.',
    error_undo_conflict:
      'Una modifica successiva ha alterato lo stesso blocco. L’annullamento selettivo è bloccato.',
    error_forbidden: 'Non hai il permesso di modificare questa nota.',
    error_proposal_too_large:
      'La proposta supera il limite di dimensione configurato.',
    diag_missing_sessions_read:
      'Note condivise richiede sessions.read per risolvere il contesto della nota.',
  },
  extSideChat: {
    card_name: 'Conversazione laterale',
    card_summary:
      'Dirama la conversazione dal messaggio corrente e continua accanto ad essa.',
    card_description:
      'Il comando /side copia la conversazione fino al messaggio corrente in una conversazione laterale accanto al dialogo principale. Rispondi nel ramo laterale e torna indietro in qualsiasi momento senza modificare il dialogo principale.',
    help_overview:
      'Esegui /side o scegli «Dirama da qui» su un messaggio. La conversazione laterale mantiene un collegamento al messaggio di origine; disattivando l’estensione il riquadro laterale si chiude lasciando intatte le conversazioni create.',
    listing_first_run: 'Avvia una conversazione laterale (/side)',
    command_side: 'Conversazione laterale (/side)',
    keyword_side: 'laterale',
    keyword_branch: 'dirama',
    action_branch_here: 'Dirama qui in una conversazione laterale',
    panel_side_pane: 'Conversazione laterale',
    panel_side_list: 'Conversazioni laterali',
    panel_settings: 'Conversazione laterale',
    tool_side_branch_title: 'Dirama in conversazione laterale',
    perm_sessions_read_reason:
      'Legge la cronologia della conversazione di origine fino al messaggio di diramazione.',
    perm_sessions_start_reason:
      'Crea una nuova conversazione laterale di tua proprietà.',
    perm_sessions_write_reason:
      'Invia risposte nella conversazione laterale senza modificare il dialogo principale.',
    'setting_list-visible-rows_label': 'Righe visibili nell’elenco laterale',
    'setting_list-visible-rows_help':
      'Quante conversazioni laterali mostrare prima dello scorrimento, da 1 a 25.',
    'setting_auto-focus-side_label':
      'Metti a fuoco il riquadro laterale dopo /side',
    'setting_auto-focus-side_help':
      'Sposta automaticamente il cursore nel compositore della conversazione laterale.',
    'setting_max-links-per-source_label':
      'Rami laterali massimi per conversazione',
    'setting_max-links-per-source_help':
      'Limite di collegamenti laterali memorizzati per conversazione di origine, da 1 a 100.',
    ui_backlink: 'Diramato da {{sourceId}} al messaggio {{messageId}}',
    ui_return_main: 'Torna al dialogo principale',
    ui_reply_placeholder: 'Rispondi nella conversazione laterale…',
    ui_reply_aria: 'Messaggio di risposta nella conversazione laterale',
    ui_send_reply: 'Invia',
    ui_empty_list:
      'Nessuna conversazione laterale diramata da questo dialogo al momento.',
    ui_open_side: 'Apri',
    ui_no_active_side:
      'Esegui /side su un messaggio della conversazione per aprire un ramo laterale.',
    ui_diag_ok: 'Conversazione laterale funziona correttamente.',
    error_no_turn: 'Questa conversazione non ha messaggi da cui diramare.',
    error_side_source: 'Una conversazione laterale non può avviarne un’altra.',
    error_subagent_source:
      'Una conversazione di un sottoagente non può avviare una conversazione laterale.',
    error_create_failed:
      'Impossibile creare la conversazione laterale. Riprova.',
    error_permission_denied:
      'Mancano le autorizzazioni di sessione richieste per le conversazioni laterali.',
    error_invalid_settings:
      'Le impostazioni di Conversazione laterale sono fuori dai limiti consentiti.',
  },
  extSpecialists: {
    card_name: 'Specialisti',
    card_summary:
      'Catalogo indipendente di assistenti specializzati con conversazioni isolate, ruoli di progetto e memoria personale.',
    card_description:
      'Crea specialisti dedicati per ambiti di lavoro ricorrenti. Ogni specialista mantiene istruzioni isolate, memoria privata, progetti collegati e un proprio elenco di conversazioni. Disattivare l’estensione ripristina la navigazione standard degli Agenti preservando tutte le conversazioni e i dati salvati.',
    help_overview:
      'Disattivare Specialisti ripristina la navigazione standard senza perdere conversazioni o memorie degli specialisti. L’eliminazione dei dati dell’estensione cancella separatamente le voci salvate degli specialisti.',
    listing_first_run: 'Apri Specialisti',
    panel_specialists: 'Specialisti',
    panel_settings: 'Specialisti',
    action_assign_specialist: 'Assegna allo specialista',
    command_new_specialist: 'Crea specialista',
    tool_read_state_title: 'Leggi stato specialista',
    tool_update_state_title: 'Aggiorna stato specialista',
    perm_sessions_read_reason:
      'Elenca e circoscrive le conversazioni degli agenti per singolo specialista.',
    perm_sessions_write_reason:
      'Collega e archivia le conversazioni appartenenti a uno specialista.',
    perm_sessions_start_reason:
      'Avvia nuove conversazioni con le istruzioni dello specialista selezionato.',
    perm_profile_read_reason:
      'Mantiene i cataloghi e le memorie degli specialisti associati al profilo attivo.',
    'setting_auto-complete-days_label':
      'Segna come completate le conversazioni inattive dello specialista dopo (giorni)',
    'setting_auto-archive-enabled_label':
      'Archivia automaticamente le conversazioni completate',
    'setting_auto-archive-days_label':
      'Archivia le conversazioni completate dopo (giorni)',
    ui_empty: 'Nessuno specialista creato in questo profilo al momento',
    ui_projects: 'Progetti collegati',
    ui_conversations: 'Conversazioni',
    error_project_already_owned:
      'Questo progetto ha già uno specialista proprietario.',
    error_state_conflict:
      'Lo stato dello specialista è cambiato contemporaneamente. Ricarica e riprova.',
    error_memory_full:
      'La memoria dello specialista ha un limite di 3.000 caratteri.',
    error_settings_invalid_json:
      'Le impostazioni dello specialista devono essere un oggetto JSON valido.',
    error_session_unbound:
      'Questa conversazione non è associata ad alcuno specialista.',
    diag_missing_sessions_read:
      'Specialisti richiede sessions.read per isolare le conversazioni per singolo specialista.',
  },
  extSubagentClaudeCode: {
    card_name: 'Sottoagente Claude Code',
    card_summary: 'Delega un’attività a Claude Code.',
    card_description:
      'Affida un’attività autonoma a una nuova esecuzione non persistente di Claude Code nella cartella della sessione. Le deleghe non condividono cronologia e stderr non entra mai nella sessione.',
    help_overview:
      'Ogni attività viene eseguita una sola volta in un nuovo processo senza persistenza di sessione. Le attività non condividono cronologia. I file modificati prima di un annullamento non vengono ripristinati.',
    listing_task: 'Delega un’attività a Claude Code',
    listing_example:
      'Esegui due deleghe Claude Code isolate senza cronologia condivisa e senza perdite di stderr.',
    listing_cap_one_shot:
      'Nuovo processo non persistente per ogni attività delegata',
    listing_cap_no_history:
      'Nessuna cronologia condivisa e nessuna perdita di stderr',
    listing_cap_isolation:
      'Rifiuto chiaro di autenticazione; nessun token Rox né accesso aggiuntivo ai dati',
    listing_first_run: 'Annulla delega Claude Code attiva',
    kw_claude: 'claude',
    kw_subagent: 'sottoagente',
    kw_delegate: 'delega',
    kw_cancel: 'annulla',
    tool_subagent_claude_code_title: 'Sottoagente Claude Code',
    adapter_claude_title: 'Adattatore CLI headless Claude Code',
    command_cancel_delegation: 'Annulla delega Claude Code',
    panel_settings: 'Sottoagente Claude Code',
    perm_sessions_read_reason:
      'Verifica l’accesso alla sessione chiamante e registra la discendenza della delega.',
    perm_process_launch_reason:
      'Avvia la CLI Claude Code consentita sul tuo computer per ogni attività delegata.',
    perm_agents_delegate_reason:
      'Delega un’attività autonoma dalla sessione agente corrente.',
    'setting_executable-path_label': 'Percorso della CLI Claude Code',
    'setting_executable-path_help':
      'Deve puntare a un eseguibile claude consentito sul computer della sessione.',
    setting_model_label: 'Modello',
    setting_model_help:
      'Lascia vuoto per usare le impostazioni di modello native di Claude Code.',
    'setting_permission-mode_label': 'Modalità autorizzazioni',
    'setting_permission-mode_help':
      'Modalità autorizzazioni non interattiva per le esecuzioni headless di Claude Code.',
    'setting_permission-mode_dont-ask':
      'Nega tutto ciò che non è già consentito',
    'setting_permission-mode_accept-edits':
      'Accetta modifiche ai file, nega altre richieste',
    'setting_permission-mode_auto':
      'Lascia decidere al classificatore di Claude Code',
    'setting_permission-mode_plan': 'Pianifica soltanto e restituisci il piano',
    'setting_permission-mode_bypass':
      'Salta controlli autorizzazioni (richiede bypass permessi del computer)',
    'setting_dispose-grace-ms_label': 'Periodo di tolleranza arresto (ms)',
    'setting_dispose-grace-ms_help':
      'Tempo di attesa prima di terminare forzatamente un processo Claude Code annullato (500-30000).',
    ui_status_running: 'In esecuzione',
    ui_status_completed: 'Completata',
    ui_status_error: 'Non riuscita',
    ui_status_aborted: 'Annullata',
    ui_cancel: 'Annulla',
    ui_cancel_requested:
      'Annullamento richiesto per l’attività Claude Code delegata.',
    ui_no_active_delegation: 'Nessuna delega Claude Code attiva da annullare.',
    aria_delegation_card: 'Risultato delega sottoagente Claude Code',
    aria_cancel_delegation: 'Annulla questa attività Claude Code delegata',
    aria_settings_page: 'Impostazioni sottoagente Claude Code',
    diag_sessions_read_missing: 'L’autorizzazione sessions.read è revocata.',
    diag_process_launch_missing:
      'L’autorizzazione process.launch non è concessa su questo computer.',
    diag_executable_invalid:
      'Il percorso eseguibile deve puntare alla CLI claude consentita.',
    diag_grace_invalid:
      'Il periodo di tolleranza arresto deve essere compreso tra 500 e 30000 ms.',
    error_executable_missing: 'CLI Claude Code non trovata in {{path}}.',
    error_not_signed_in:
      'Claude Code non ha effettuato l’accesso su questo computer. Accedi e riprova.',
    error_failed:
      'Claude Code si è arrestato prima di fornire una risposta ({{stage}}, {{category}}).',
    error_aborted: 'L’attività Claude Code delegata è stata annullata.',
    error_executor_unavailable:
      'Questa sessione non ha alcun computer connesso.',
  },
  extSubagentCodex: {
    card_name: 'Sottoagente Codex',
    card_summary: 'Delega un’attività a Codex tramite il suo app-server.',
    card_description:
      'Affida un’attività autonoma a una nuova esecuzione di Codex nella cartella della sessione. La sessione riceve solo la risposta finale o una breve nota di errore. Codex usa il proprio accesso e le proprie impostazioni.',
    help_overview:
      'Ogni attività viene eseguita una sola volta in un thread Codex effimero. Non ci sono follow-up né riprese. L’annullamento ferma solo l’attività delegata.',
    listing_task: 'Delega un’attività a Codex',
    listing_example:
      'Esegui un’attività mirata in un thread Codex effimero e restituisci solo la risposta finale.',
    listing_cap_one_shot: 'Thread app-server effimero monouso per attività',
    listing_cap_cancel: 'L’annullamento ferma solo l’esecuzione delegata',
    listing_cap_isolation:
      'Nessun token Rox né accesso aggiuntivo ai dati passato al processo figlio',
    listing_first_run: 'Annulla delega Codex attiva',
    kw_codex: 'codex',
    kw_subagent: 'sottoagente',
    kw_delegate: 'delega',
    kw_cancel: 'annulla',
    tool_subagent_codex_title: 'Sottoagente Codex',
    adapter_codex_title: 'Adattatore app-server Codex CLI',
    command_cancel_delegation: 'Annulla delega Codex',
    panel_settings: 'Sottoagente Codex',
    perm_sessions_read_reason:
      'Verifica l’accesso alla sessione chiamante e registra la discendenza della delega.',
    perm_process_launch_reason:
      'Avvia la CLI Codex consentita sul tuo computer per ogni attività delegata.',
    perm_agents_delegate_reason:
      'Delega un’attività autonoma dalla sessione agente corrente.',
    'setting_executable-path_label': 'Percorso della CLI Codex',
    'setting_executable-path_help':
      'Deve puntare a un eseguibile codex consentito sul computer della sessione.',
    setting_model_label: 'Modello',
    setting_model_help:
      'Lascia vuoto per usare le impostazioni di modello native di Codex.',
    'setting_permission-mode_label': 'Modalità di approvazione',
    'setting_permission-mode_help':
      'Criterio di approvazione non interattivo passato a Codex thread/start.',
    'setting_permission-mode_never':
      'Non chiedere mai (le azioni bloccate falliscono in Codex)',
    'setting_permission-mode_approve':
      'Lascia che Codex valuti le proprie richieste',
    'setting_permission-mode_bypass':
      'Salta approvazioni e sandbox (richiede bypass permessi del computer)',
    'setting_dispose-grace-ms_label': 'Periodo di tolleranza arresto (ms)',
    'setting_dispose-grace-ms_help':
      'Tempo di attesa prima di terminare forzatamente un processo Codex annullato (500-30000).',
    ui_status_running: 'In esecuzione',
    ui_status_completed: 'Completata',
    ui_status_error: 'Non riuscita',
    ui_status_aborted: 'Annullata',
    ui_cancel: 'Annulla',
    ui_cancel_requested:
      'Annullamento richiesto per l’attività Codex delegata.',
    ui_no_active_delegation: 'Nessuna delega Codex attiva da annullare.',
    aria_delegation_card: 'Risultato delega sottoagente Codex',
    aria_cancel_delegation: 'Annulla questa attività Codex delegata',
    aria_settings_page: 'Impostazioni sottoagente Codex',
    diag_sessions_read_missing: 'L’autorizzazione sessions.read è revocata.',
    diag_process_launch_missing:
      'L’autorizzazione process.launch non è concessa su questo computer.',
    diag_executable_invalid:
      'Il percorso eseguibile deve puntare alla CLI codex consentita.',
    diag_grace_invalid:
      'Il periodo di tolleranza arresto deve essere compreso tra 500 e 30000 ms.',
    error_executable_missing: 'CLI Codex non trovata in {{path}}.',
    error_not_signed_in:
      'Codex non ha effettuato l’accesso su questo computer. Esegui codex login e riprova.',
    error_failed:
      'Codex si è arrestato prima di fornire una risposta ({{stage}}, {{category}}).',
    error_aborted: 'L’attività Codex delegata è stata annullata.',
    error_executor_unavailable:
      'Questa sessione non ha alcun computer connesso.',
  },
  extTeamTasks: {
    card_name: 'Attività di team',
    card_summary:
      'Delega un’attività a un agente tramite un preset e segui l’esecuzione sull’attività.',
    card_description:
      'Aggiunge un’azione Delega con preset riutilizzabili, un pannello di esecuzioni agente collegate su ogni attività e un’azione per aprire il risultato accanto all’attività. Una delega avvia una singola esecuzione.',
    listing_task: 'Delega attività agli agenti',
    listing_first_run: 'Delega l’attività corrente',
    action_delegate_task: 'Delega all’agente',
    action_attach_to_task: 'Collega all’attività aperta',
    action_open_result_beside: 'Apri risultato accanto',
    action_detach: 'Scollega',
    panel_task_runs: 'Esecuzioni agenti',
    panel_empty: 'Nessuna esecuzione agente su questa attività al momento.',
    panel_presets: 'Preset di delega',
    presets_empty: 'Nessun preset al momento.',
    command_delegate_current_task: 'Delega attività corrente all’agente',
    setting_delegation_presets_label: 'Preset di delega',
    setting_delegation_presets_help:
      'Ogni preset indica un agente collega e istruzioni facoltative. Delega usa il primo preset.',
    setting_advance_status_label: 'Sposta l’attività su In corso alla delega',
    perm_tasks_read_reason:
      'Mostra l’attività e le esecuzioni agente collegate.',
    perm_tasks_write_reason:
      'Cambia lo stato dell’attività e collega le esecuzioni all’attività.',
    perm_sessions_read_reason:
      'Mostra lo stato in tempo reale dell’esecuzione sull’attività.',
    perm_sessions_start_reason:
      'Avvia una singola esecuzione agente per un’attività delegata.',
    status_starting: 'Avvio',
    status_working: 'In lavorazione',
    status_idle: 'Inattivo',
    status_completed: 'Completata',
    status_failed: 'Non riuscita',
    toast_delegated: 'Delegata con il preset {{preset}}',
    toast_attached: 'Sessione collegata all’attività',
    error_preset_not_found:
      'Crea prima un preset di delega nelle impostazioni.',
    error_no_current_task: 'Apri prima un’attività.',
    error_session_not_attached:
      'Questa attività non ha ancora alcuna esecuzione agente.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Leggi documenti e tabelle di Tencent Docs in Rox tramite il server MCP ufficiale.',
    card_description:
      'Collega il tuo account Tencent Docs. L’agente legge i documenti e le tabelle che puoi aprire. Le modifiche restano disattivate finché non imposti la modalità di accesso su lettura e scrittura.',
    listing_first_run: 'Connetti Tencent Docs',
    account_title: 'Account Tencent Docs',
    tool_read_table_title: 'Leggi tabella Tencent Docs',
    tool_call_tool_title: 'Chiama strumento MCP Tencent Docs',
    action_connect: 'Connetti Tencent Docs',
    action_reconnect: 'Connetti di nuovo',
    action_sign_out: 'Esci',
    action_retry: 'Riprova',
    action_cancel: 'Annulla',
    action_open: 'Apri pagina di autorizzazione',
    status_connected: 'Connesso',
    status_disconnected: 'Non connesso',
    status_connecting: 'Connessione in corso',
    status_reconnect: 'Riconnetti',
    status_unavailable: 'Non disponibile',
    mode_read_only: 'Sola lettura',
    mode_read_write: 'Lettura e scrittura',
    setting_access_mode_label: 'Modalità di accesso',
    setting_access_mode_help:
      'La sola lettura blocca tutti gli strumenti di modifica prima che qualsiasi chiamata API lasci Rox.',
    perm_network_reason:
      'Raggiunge il server MCP ufficiale di Tencent Docs su docs.qq.com.',
    perm_read_reason:
      'Legge documenti e tabelle che il tuo account può aprire.',
    perm_connect_reason:
      'Accede a Tencent Docs tramite la tua connessione MCP di Rox.',
    error_read_only:
      'La modalità di sola lettura è attiva. La modifica è stata fermata prima di qualsiasi richiesta a Tencent Docs.',
    error_unknown_tool:
      'Questo strumento non è classificato come di sola lettura, quindi la modalità di sola lettura lo blocca.',
    error_auth_incomplete: 'L’autorizzazione non è stata completata. Riprova.',
    error_unavailable: 'Tencent Docs non è raggiungibile al momento.',
    help_sign_out:
      'Uscire elimina l’autorizzazione salvata in Rox. Tencent Docs non pubblica un endpoint di revoca, quindi rimuovi l’app anche nelle impostazioni di Tencent Docs.',
    help_browser: 'Completa l’autorizzazione in un browser su questo computer.',
  },
  extThemeCheck: {
    card_name: 'Verifica tema',
    card_summary:
      'Visualizza in anteprima token di design Rox, superfici, stati e contrasto WCAG senza modificare il tema principale.',
    card_description:
      'Mostra i token semantici Rox, le superfici di esempio e gli stati interattivi con i rapporti di contrasto WCAG per ciascuna coppia. Il tuo tema attivo non viene mai modificato; chiudendo l’anteprima vengono ripristinati tutti i token originali.',
    help_overview:
      'Chiudi il pannello di anteprima o disattiva l’estensione per ripristinare subito il tema originale.',
    listing_first_run: 'Apri Verifica tema',
    panel_theme_check: 'Verifica tema',
    panel_settings: 'Verifica tema',
    command_open_theme_check: 'Apri Verifica tema',
    perm_profile_read_reason:
      'Legge il catalogo temi del profilo per visualizzare in anteprima i token e calcolare il contrasto.',
    setting_threshold_label: 'Soglia di contrasto',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label':
      'Anteprima sull’intera finestra corrente',
    'setting_apply-preview-to-app_help':
      'Applica temporaneamente l’anteprima dei token alla finestra finché il pannello non si chiude.',
    'setting_include-large-text_label':
      'Verifica anche coppie di testo grande (3.0:1)',
    ui_surfaces: 'Superfici e stati',
    ui_token_sheet: 'Tabella contrasto token',
    ui_problems: 'Problemi di contrasto',
    ui_no_problems: 'Tutte le coppie di token verificate rispettano la soglia',
    ui_low_contrast: 'Contrasto basso: {{ratio}} su {{threshold}} richiesto',
    ui_close_preview: 'Chiudi anteprima',
    error_theme_invalid:
      'Questo tema non ha superato la convalida ThemeV3 e non può essere visualizzato in anteprima.',
    error_color_unparsed: 'Impossibile analizzare questo valore colore.',
    error_owner_conflict:
      'Un’altra sessione di anteprima sta attualmente controllando l’anteprima della finestra.',
    diag_preview_stuck:
      'Un’anteprima attiva era rimasta aperta e può essere ripristinata in sicurezza.',
  },
  extVoiceInput: {
    card_name: 'Input vocale',
    card_summary:
      'Detta in qualsiasi bozza tramite riconoscimento locale o trascrizione cloud Rox autorizzata.',
    card_description:
      'Aggiunge la scelta del provider (riconoscitore desktop locale o cloud Rox /dictation/transcribe), il selettore del microfono e la trascrizione di file audio nella bozza attiva. Senza la tua autorizzazione il microfono resta spento e nessun audio lascia il dispositivo.',
    help_overview:
      'Il provider viene scelto prima dell’inizio della registrazione e non passa mai silenziosamente al cloud se il riconoscimento locale non riesce.',
    listing_first_run: 'Trascrivi un file audio nella bozza',
    panel_settings: 'Input vocale',
    command_transcribe_file: 'Trascrivi file audio nella bozza',
    action_dictate: 'Detta nella bozza',
    adapter_local_recognizer: 'Riconoscitore vocale locale',
    perm_files_read_reason:
      'Legge un file audio scelto dall’utente per la trascrizione.',
    perm_network_connect_reason:
      'Invia l’audio a /dictation/transcribe solo con il tuo consenso esplicito al cloud.',
    perm_connections_use_reason:
      'Usa l’endpoint di dettatura cloud Rox autorizzato.',
    perm_profile_read_reason:
      'Legge le preferenze di input vocale del profilo.',
    setting_provider_label: 'Provider di riconoscimento',
    setting_language_label: 'Lingua (ISO 639-1 o auto)',
    setting_device_label: 'Dispositivo microfono',
    setting_cloud_consent_label:
      'Consenti il caricamento audio sul cloud Rox (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Disattivato per impostazione predefinita. Senza consenso l’audio non lascia mai il dispositivo.',
    provider_auto: 'Automatico (prima locale)',
    provider_local: 'Su questo computer',
    provider_cloud: 'Cloud Rox',
    error_permission_microphone:
      'L’accesso al microfono è disattivato. Consentilo per dettare.',
    error_permission_upload:
      'Il caricamento audio sul cloud è disattivato. Concedi il consenso o passa al riconoscimento locale.',
    error_recording_too_long:
      'La registrazione supera il limite di 299 secondi.',
    error_recording_too_large: 'La registrazione supera il limite di 8 MiB.',
    error_model_missing: 'Il modello vocale locale non è ancora pronto.',
    diag_no_provider_ready:
      'Né il modello locale né il caricamento cloud autorizzato sono abilitati.',
    ui_transcript_inserted: 'Trascrizione inserita nella bozza',
  },
  extWorkCost: {
    card_name: 'Costo del lavoro',
    card_summary:
      'Costo di un passaggio, di un’intera sessione e delle sue attività figlie.',
    card_description:
      'Mostra quanto è costato ogni passaggio di una sessione agente, il totale della sessione e il totale incluse le attività figlie. Ogni cifra indica versione tariffaria e valuta e separa i token in cache. Un’attività figlia condivisa viene contata una sola volta. I modelli senza prezzo noto sono indicati esplicitamente come privi di tariffa.',
    help_overview:
      'Le cifre derivano esclusivamente dai registri di utilizzo e dalle tariffe effettive di Rox. Non costituiscono fattura.',
    listing_first_run: 'Apri costo del lavoro',
    panel_cost: 'Costo del lavoro',
    panel_settings: 'Costo del lavoro',
    action_show_cost: 'Mostra costo del lavoro',
    tool_cost_status_title: 'Ispeziona costo lavoro della sessione',
    perm_sessions_read_reason:
      'Legge i registri di utilizzo della sessione agente, la versione tariffaria effettiva e i collegamenti alle sessioni figlie.',
    perm_profile_read_reason:
      'Legge i metadati tariffari del profilo e le preferenze di valuta visualizzata.',
    'setting_show-chip_label': 'Mostra il badge del costo',
    'setting_chip-shows_label': 'Il badge mostra',
    'setting_chip-shows_total_step': 'Totale e ultimo passaggio',
    'setting_chip-shows_total': 'Solo totale',
    'setting_display-currency_label': 'Valuta visualizzata',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Tasso di cambio verso USD (manuale)',
    'setting_session-budget-usd_label': 'Budget sessione (USD)',
    'setting_budget-includes-children_label':
      'Includi le attività figlie nel budget',
    'setting_budget-alerts_label': 'Avvisi budget all’80% e al 100%',
    'setting_show-cache-split_label':
      'Mostra suddivisione costo token in cache',
    label_unpriced: 'Prezzo sconosciuto',
    label_partial: 'Parziale: alcune chiamate non hanno un prezzo',
    label_tariff_version: 'Versione tariffa {{version}}',
    label_session_total: 'Sessione: {{amount}} {{currency}}',
    label_family_total: 'Con attività figlie: {{amount}} {{currency}}',
    label_cache_split:
      'Cache lettura {{read}} / scrittura {{write}} {{currency}}',
    error_permission_denied:
      'L’accesso ai registri di utilizzo non è autorizzato.',
    error_pricing_unavailable:
      'Impossibile leggere la tariffa. Visualizzazione token senza costo.',
  },
  extWorkProgress: {
    card_name: 'Avanzamento lavoro',
    card_summary:
      'Albero delle attività e report periodici per il lavoro dell’agente.',
    card_description:
      'Mostra a cosa sta lavorando un agente e cosa ha completato. L’albero delle attività e la barra di avanzamento seguono la sessione. I report periodici registrano cosa è cambiato in ogni intervallo.',
    help_overview:
      'L’agente pubblica il proprio albero delle attività con uno strumento e segna le attività completate man mano che procede. Il piano della sessione di un agente di sviluppo compare nello stesso albero. I report restano disattivi finché non attivi la sezione Report.',
    listing_first_run: 'Apri pannello avanzamento',
    part_reports: 'Report periodici',
    panel_progress: 'Avanzamento',
    panel_settings: 'Avanzamento lavoro',
    command_open_panel: 'Apri avanzamento lavoro',
    tool_progress_plan_title: 'Pubblica albero attività',
    tool_progress_update_title: 'Aggiorna stato attività',
    tool_progress_read_title: 'Leggi albero attività',
    perm_sessions_read_reason:
      'Verifica che tu possa aprire la sessione e leggerne il piano.',
    perm_model_call_reason:
      'Scrive un breve report per intervallo con il modello della sessione. Addebitato al proprietario della sessione. Usato solo quando Report periodici è attivo.',
    'setting_report-intervals_label': 'Intervalli dei report (minuti)',
    'setting_report-intervals_help':
      'Da uno a cinque valori crescenti, compresi tra 15 e 10080.',
    'setting_max-tasks_label': 'Attività per sessione',
    'setting_max-tasks_help':
      'Limite massimo di attività nell’albero di una sessione, da 1 a 1000.',
    'setting_auto-open_label':
      'Apri il pannello quando una sessione riceve un albero attività',
    ui_empty: 'Nessun albero attività per questa sessione al momento',
    ui_progress: '{{done}} di {{total}} completate',
    ui_percent: '{{percent}}%',
    ui_reports: 'Report',
    ui_no_reports: 'Nessun report al momento',
    ui_report_period: '{{level}}: da {{start}} a {{end}}',
    ui_status_pending: 'In attesa',
    ui_status_active: 'In corso',
    ui_status_done: 'Completata',
    ui_status_blocked: 'Bloccata',
    ui_status_retired: 'Ritirata',
    ui_intervals_invalid:
      'Usa da uno a cinque valori crescenti compresi tra 15 e 10080',
    ui_save: 'Salva',
    ui_saved: 'Salvato',
    ui_open_session_first: 'Apri una sessione agente per vederne l’avanzamento',
    error_not_found: 'Sessione non trovata o non disponibile per te',
    error_permission_denied:
      'L’estensione non dispone di un’autorizzazione necessaria',
  },
  extWorkspaceEditor: {
    card_name: 'Editor spazio di lavoro',
    card_summary:
      'Albero file, ricerca, schede e salvataggio sicuro per la copia di lavoro di una sessione.',
    card_description:
      'Apri la copia di lavoro di una sessione agente. Esplora l’albero file, cerca testo nei file, tieni i file aperti in schede e modificali. Ogni salvataggio verifica la revisione del file e si ferma se qualcun altro l’ha modificato.',
    help_revision:
      'Ogni salvataggio confronta il file con la versione che hai aperto.',
    listing_first_run: 'Cerca nei file dello spazio di lavoro',
    panel_workspace_files: 'File spazio di lavoro',
    panel_workspace_browser: 'Esplorazione spazio di lavoro',
    panel_settings: 'Impostazioni Editor spazio di lavoro',
    command_search_in_files: 'Cerca nei file dello spazio di lavoro',
    command_go_to_file: 'Vai al file dello spazio di lavoro',
    action_open_in_editor: 'Apri nell’editor',
    action_save: 'Salva',
    tool_workspace_files_title: 'File spazio di lavoro',
    adapter_workspace_files: 'Adattatore esecutore file spazio di lavoro',
    perm_sessions_read_reason:
      'Identifica la sessione attiva e la sua copia di lavoro.',
    perm_files_read_reason:
      'Mostra l’albero file dello spazio di lavoro della sessione, apre i file e cerca il testo al loro interno.',
    perm_files_write_reason:
      'Salva un file nello spazio di lavoro della sessione quando la revisione corrisponde ancora.',
    'setting_excluded-directories_label': 'Cartelle escluse',
    'setting_show-hidden_label': 'Mostra dotfile',
    label_editor_buffer: 'Contenuto file',
    state_no_open_file:
      'Seleziona un file dall’albero dello spazio di lavoro per aprirlo.',
    conflict_title: 'Il file è cambiato su disco',
    conflict_body: 'Qualcuno ha modificato questo file dopo che l’hai aperto.',
    conflict_reload: 'Ricarica',
    conflict_overwrite: 'Sovrascrivi',
    error_path_escape: 'Questo percorso è esterno allo spazio di lavoro.',
    error_too_large: 'I file oltre 4 MB si aprono in sola lettura.',
    error_search_truncated: 'La ricerca si è fermata a 2.000 corrispondenze.',
    error_regex_timeout:
      'Questo pattern ha impiegato troppo tempo ed è stato interrotto.',
  },
  extensionHost: {
    off: 'Questa estensione è disattivata',
    failed: 'Errore dell’estensione',
    textVersionShow: 'Mostra versione testuale',
    textVersionHide: 'Nascondi versione testuale',
  },
  extensions: {
    title: 'Estensioni',
    tabBrowse: 'Esplora',
    tabInstalled: 'Installate',
    tabUpdates: 'Aggiornamenti',
    tabProfiles: 'Profili',
    tabsLabel: 'Sezioni Estensioni',
    back: 'Indietro',
    searchPlaceholder: 'Cerca per nome o attività',
    searchLabel: 'Cerca estensioni',
    collectionsLabel: 'Raccolte',
    collectionAll: 'Tutte le estensioni',
    collectionAgents: 'Lavoro con gli agenti',
    collectionDocsAndTasks: 'Documenti e attività',
    collectionDevAndDiagnostics: 'Sviluppo e diagnostica',
    resultsCount: {
      one: '{{count}} estensione',
      many: '{{count}} estensioni',
      other: '{{count}} estensioni',
    },
    cardActions: 'Azioni per {{name}}',
    stateRevoked: 'Revocata',
    stateNoAccess: 'Nessun accesso',
    stateUnsupported: 'Non supportata su questo dispositivo',
    stateNotInstalled: 'Non installata',
    stateFaulty: 'Non funzionante',
    stateRestartPending: 'Riavvio in sospeso',
    stateNeedsConnection: 'Richiede connessione',
    stateUpdateAvailable: 'Aggiornamento disponibile',
    stateInstalledOff: 'Disattivata',
    stateActive: 'Attiva',
    install: 'Installa',
    installNamed: 'Installa {{name}}',
    enable: 'Attiva',
    enableNamed: 'Attiva {{name}}',
    disable: 'Disattiva',
    enabledToggle: '{{name}} è attiva in questo profilo',
    connect: 'Connetti',
    connectNamed: 'Connetti {{name}}',
    update: 'Aggiorna',
    updateNamed: 'Aggiorna {{name}}',
    restart: 'Riavvia Rox',
    open: 'Apri',
    openNamed: 'Apri {{name}}',
    remove: 'Rimuovi',
    removeNamed: 'Rimuovi {{name}}',
    rollback: 'Ripristina versione precedente',
    rollbackTo: 'Torna alla versione {{version}}',
    recheck: 'Ricontrolla',
    recheckNamed: 'Ricontrolla {{name}}',
    retry: 'Riprova',
    cancel: 'Annulla',
    close: 'Chiudi',
    requestAccess: 'Chiedi l’accesso a un amministratore',
    sectionWhat: 'Cosa fa',
    task: 'Attività che risolve',
    example: 'Esempio',
    sectionCapabilities: 'Capacità e limiti di piattaforma',
    platformsCaption: 'Dove funziona',
    columnPlatform: 'Piattaforma',
    columnSupport: 'Supporto',
    supportFull: 'Funziona completamente',
    supportPartial: 'Funziona con limiti',
    supportNone: 'Non funziona',
    platformWeb: 'Web',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Autorizzazioni',
    sectionSettings: 'Impostazioni',
    permissionsHint:
      'Le autorizzazioni consentono all’estensione di agire con i tuoi diritti. Non ottiene mai diritti che non possiedi.',
    permissionReason: 'Motivo: {{reason}}',
    permissionScope: 'Ambito: {{scope}}',
    permissionRequired: 'Obbligatoria',
    permissionOptional: 'Facoltativa',
    permissionGranted: 'Concessa',
    permissionNotGranted: 'Non concessa',
    permissionRevoked: 'Revocata',
    permissionDenied: 'Negata',
    permissionPending: 'In attesa di consenso',
    permissionRevoke: 'Revoca',
    permissionRevokeNamed: 'Revoca «{{permission}}» a {{name}}',
    noPermissions: 'Nessuna autorizzazione necessaria',
    sectionDependencies: 'Dipendenze e connessioni',
    noDependencies: 'Nessuna dipendenza o connessione',
    connectionRequired: '{{name}}: connessione richiesta',
    dependencyOptional: '{{name}} (facoltativa)',
    sectionVersions: 'Versioni e modifiche',
    versionCurrent: 'Installata',
    versionRevoked: 'Revocata',
    firstRelease: 'Prima versione',
    publishedOn: 'Pubblicata il {{date}}',
    sectionSource: 'Origine',
    publisher: 'Editore adattamento',
    publisherVerified: 'Editore verificato',
    origin: 'Basata su',
    originCleanRoom: 'Scritta da una descrizione funzionale',
    originOriginal: 'Scritta per Rox',
    license: 'Licenza',
    version: 'Versione',
    contentHash: 'Hash della versione',
    signatureVerified: 'Firma verificata',
    signatureUnverified: 'Firma non verificata. L’installazione è bloccata.',
    sectionHealth: 'Stato e diagnostica',
    healthOk: 'Funzionante',
    healthDegraded: 'Funziona con problemi',
    healthFailed: 'Non funzionante',
    healthLastCheck: 'Ultimo controllo {{time}}',
    healthErrorCode: 'Codice errore {{code}}',
    lastOperation: 'Ultima operazione {{id}}: {{status}}',
    unsupportedBanner:
      'Questa estensione non funziona su questo dispositivo: {{reason}}',
    unsupportedNoReason:
      'Questa estensione non funziona su questo dispositivo.',
    revokedBanner: 'Questa versione è stata revocata: {{reason}}',
    policyBlocked: 'La tua organizzazione non consente questa estensione',
    planInstallTitle: 'Installa {{name}} nel profilo {{profile}}',
    planEnableTitle: 'Attiva {{name}} nel profilo {{profile}}',
    planDisableTitle: 'Disattiva {{name}} nel profilo {{profile}}',
    planUpdateTitle: 'Aggiorna {{name}} nel profilo {{profile}}',
    planRollbackTitle: 'Ripristina la versione precedente di {{name}}',
    planRemoveTitle: 'Rimuovi {{name}} dal profilo {{profile}}',
    planLoading: 'Preparazione del piano di modifica…',
    planNewDependencies: 'Installa anche',
    planPermissionsAdded: 'Nuove autorizzazioni',
    planPermissionsRemoved: 'Autorizzazioni non più usate',
    planWidens:
      'Autorizzazioni più ampie. È richiesto nuovamente il tuo consenso.',
    planConsent: 'Consento queste autorizzazioni nel profilo {{profile}}',
    planAffectsSessions: 'Si applica a ogni sessione di questo profilo',
    planAffectsAgents: {
      one: '{{count}} agente usa questo profilo',
      many: '{{count}} agenti usano questo profilo',
      other: '{{count}} agenti usano questo profilo',
    },
    planRestartRequired: 'Rox deve riavviarsi per completare',
    planNoRestart: 'Nessun riavvio necessario',
    planDataKept:
      'I tuoi documenti, sessioni e layout restano invariati. I dati dell’estensione vengono eliminati solo con un’azione separata.',
    planBlocked: 'Questa modifica non può essere applicata: {{reason}}',
    confirmInstall: 'Installa',
    confirmEnable: 'Attiva',
    confirmDisable: 'Disattiva',
    confirmUpdate: 'Aggiorna',
    confirmRollback: 'Ripristina',
    confirmRemove: 'Rimuovi',
    progressApplying: 'Applicazione della modifica…',
    resultInstalled: '{{name}} è installata',
    resultEnabled: '{{name}} è attiva',
    resultDisabled: '{{name}} è disattivata. Non riceve più eventi.',
    resultUpdated: '{{name}} aggiornata alla versione {{version}}',
    resultRolledBack: '{{name}} è tornata alla versione {{version}}',
    resultRemoved:
      '{{name}} rimossa. I suoi dati restano finché non li elimini.',
    resultRestartPending: 'Salvato. Riavvia Rox per completare.',
    resultRestored:
      'La modifica non è riuscita. Ripristinata la versione {{version}}.',
    resultFailed: 'La modifica non è riuscita: {{reason}}',
    resultRefused: 'La modifica è stata rifiutata: {{reason}}',
    resultCancelled: 'La modifica è stata annullata',
    resultUnknown: 'Risultato sconosciuto. Il servizio non ha risposto.',
    checkStatus: 'Controlla stato',
    confirmRevokeTitle: 'Revocare questa autorizzazione?',
    confirmRevokeBody:
      '{{name}} perde subito questo accesso. Le funzioni che ne hanno bisogno smettono di funzionare.',
    revokeDone:
      'Autorizzazione revocata. Le nuove richieste vengono rifiutate.',
    revokeFailed: 'Impossibile revocare l’autorizzazione: {{reason}}',
    profileLabel: 'Profilo',
    profileInUse: 'Usato dalle tue sessioni',
    profilePersonal: 'Personale',
    profileTeam: 'Team',
    profileExtensionsCount: {
      one: '{{count}} estensione attiva',
      many: '{{count}} estensioni attive',
      other: '{{count}} estensioni attive',
    },
    profileManage: 'Gestisci questo profilo',
    profilesEmpty: 'Nessun profilo',
    loading: 'Caricamento estensioni…',
    emptyBrowseTitle: 'Il catalogo è vuoto',
    emptyInstalledTitle: 'Nessuna estensione in questo profilo',
    emptyInstalledBody: 'Esplora il catalogo per aggiungerne una.',
    emptyUpdatesTitle: 'Tutto è aggiornato',
    emptySearchTitle: 'Nessuna estensione corrisponde a «{{query}}»',
    loadFailed: 'Impossibile caricare il catalogo.',
    refreshFailed:
      'Impossibile aggiornare. Vengono mostrati i risultati precedenti.',
    detailLoadFailed: 'Impossibile caricare questa estensione.',
    detailNotFound: 'Questa estensione non è presente nel catalogo',
    error_forbidden: 'Non sei autorizzato a modificare questo profilo',
    error_not_found: 'Non trovato',
    error_policy_denied: 'La tua organizzazione non consente questa operazione',
    error_consent_missing: 'Consenso mancante o piano modificato',
    error_program_cannot_consent: 'Solo una persona può dare il consenso',
    error_plan_stale: 'Il profilo è cambiato. Rivedi di nuovo il piano.',
    error_plan_expired: 'Il piano è scaduto. Rivedilo di nuovo.',
    error_release_revoked: 'Questa versione è stata revocata',
    error_release_not_bundled:
      'Questa versione non è inclusa in questa build di Rox',
    error_platform_unsupported: 'Non supportata su questo dispositivo',
    error_rox_too_old: 'Richiede una versione più recente di Rox',
    error_has_dependents: 'Altre estensioni dipendono da essa',
    error_no_previous_version:
      'Non c’è alcuna versione precedente da ripristinare',
    error_operation_in_progress:
      'È in corso un’altra modifica. Riprova tra poco.',
    error_not_installed: 'Non installata in questo profilo',
    error_unknown_package: 'Estensione sconosciuta',
    error_activation_failed: 'L’estensione non si è avviata',
    error_health_check_failed: 'Il controllo di integrità non è riuscito',
    error_restore_failed: 'Impossibile ripristinare la versione precedente',
    error_idempotency_key_reused:
      'Questa richiesta è già stata usata per un’altra modifica',
    error_unreachable: 'Nessuna risposta da Rox',
    error_invalid_response: 'Risposta imprevista da Rox',
    error_unknown: 'Qualcosa è andato storto',
  },
} as const;
