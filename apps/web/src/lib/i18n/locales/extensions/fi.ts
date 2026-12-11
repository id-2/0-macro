// Localized extension namespaces for `fi` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Laajennukset',
  persistListFilters: 'Säilytä luettelosuodattimet',
  persistListFiltersDescription:
    'Säilytä luettelosuodattimet ja viimeksi valittu välilehti sivun uudelleenlatausten yli tällä laitteella.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Kaavio: {{series}}',
    choiceReadOnly: 'Vastaa viestissäsi.',
    choiceSend: 'Lähetä',
    choiceSending: 'Lähetetään…',
    choiceSent: 'Lähetetty',
    choiceTooLate: 'Agentti ei enää odota tätä vastausta.',
    choiceFailed: 'Lähetys epäonnistui. Yritä uudelleen.',
    textVersionShow: 'Näytä tekstiversio',
    textVersionHide: 'Piilota tekstiversio',
  },
  extActionReview: {
    card_name: 'Toimintojen tarkistus',
    card_summary: 'Mallin riskisuositus ennen työkalukutsua.',
    card_description:
      'Ennen kuin agentti suorittaa työkalun, malli vertaa kutsua pyyntöösi ja arvioi riskin. Riskialtis kutsu odottaa vahvistustasi. Isäntäkäytäntö päättää aina: myönteinen suositus ei koskaan avaa kiellettyä toimintoa.',
    help_overview:
      'Jokainen tarkistus tekee yhden ylimääräisen mallipyynnön. Isännän säännöt ohittavat aina tarkistajan: kielletty kirjoitus pysyy estettynä, vaikka malli suosittelisi sen sallimista.',
    listing_task: 'Tarkista riskialttiit työkalukutsut ennen suoritusta',
    listing_example:
      'Pysäytä riskialttiit kirjoitukset omistajan hyväksyntää varten samalla taaten, ettei isäntäkäytännön estoja voi koskaan ohittaa.',
    listing_cap_advise:
      'Neuvoa-antava riskiluokitus (matala, keskitaso, korkea) ennen työkalun suoritusta',
    listing_cap_hold:
      'Valinnainen pysäytys muuttaa riskialttiit kutsut omistajan vahvistukseksi',
    listing_cap_host_wins:
      'Isäntäkäytäntö voittaa aina: mallin sallimissuositus ei koskaan ohita isännän estoa',
    listing_first_run: 'Avaa toimintojen tarkistuspaneeli',
    kw_review: 'tarkistus',
    kw_safety: 'turvallisuus',
    kw_approval: 'hyväksyntä',
    tool_review_status_title: 'Toimintojen tarkistuksen tila',
    panel_review: 'Toimintojen tarkistus',
    panel_settings: 'Toimintojen tarkistus',
    perm_sessions_read_reason:
      'Tarkastele odottavia työkalukutsuja ja istunnon kontekstia riskiarviointia varten.',
    perm_model_call_reason:
      'Pyydä mallilta neuvoa-antava riskisuositus ennen työkalun suoritusta.',
    setting_mode_label: 'Toiminta riskialttiin kutsun kohdalla',
    setting_mode_help:
      'Valitse, näyttääkö hylkäyssuositus vain huomautuksen vai pysäyttääkö se kutsun vahvistusta varten.',
    setting_mode_recommend: 'Näytä vain suositus',
    setting_mode_hold: 'Näytä suositus ja kysy minulta',
    'setting_reviewed-tools_label': 'Tarkistettavat työkalut',
    'setting_reviewed-tools_help':
      'Rajoita tarkistus kirjoitus- ja ulkoisiin kutsuihin tai tarkista jokainen työkalukutsu.',
    'setting_reviewed-tools_write': 'Vain kirjoitus- ja ulkoiset työkalut',
    'setting_reviewed-tools_all': 'Kaikki työkalukutsut',
    'setting_fail-closed_label': 'Kysy omistajalta, jos tarkistaja epäonnistuu',
    'setting_fail-closed_help':
      'Kun käytössä, virheelliset tai aikakatkaistut tarkistajan vastaukset pysäyttävät kutsun omistajan vahvistusta varten.',
    ui_no_reviews:
      'Tässä istunnossa ei ole vielä tarkistettuja työkalukutsuja.',
    ui_host_wins_note:
      'Isännän turvallisuussäännöt pätevät aina. Mallin sallimissuositus ei koskaan avaa kiellettyä toimintoa.',
    ui_effective_run: 'Sallittu',
    ui_effective_prompt: 'Pysäytetty vahvistusta varten',
    ui_effective_refuse: 'Isäntäkäytäntö esti',
    aria_review_card: 'Toimintojen tarkistuksen tulosyhteenveto',
    aria_review_panel: 'Toimintojen tarkistuksen sivupaneeli',
    aria_settings_page: 'Toimintojen tarkistuksen asetukset',
    diag_sessions_read_missing: 'Lupa sessions.read on kumottu.',
    diag_model_call_missing:
      'Lupa model.call on kumottu; toimintojen tarkistus ei voi arvioida kutsuja.',
    error_failed: 'Tarkistus ei valmistunut. Kutsu odottaa vahvistustasi.',
    error_denied: 'Tarkistus suositteli kutsun estämistä: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Toimintataulu',
    card_summary:
      'Käynnissä oleva työ eri projekteissa suorittimen tilan, valmistumisen ja tietojen tuoreuden kera.',
    card_description:
      'Näe agenttien työ kaikissa projekteissasi yhdellä taululla. Jokainen kortti näyttää istunnon tilan, ajonaikaisen kunnon, huomiota vaativat kohdat ja valmistumistulokset. Kun tietolähde katkeaa, kortit näyttävät selvästi, milloin tiedot viimeksi vahvistettiin ilman virheellistä onnistumistilaa.',
    help_overview:
      'Vanhentunut kortti näyttää viimeksi vahvistetun tilan ennen lähteen katkeamista. Uudelleenyhdistäminen täsmäyttää kaikki istunnot ilman kaksoiskappaleita.',
    listing_first_run: 'Avaa toimintataulu',
    panel_board: 'Toimintataulu',
    panel_session_board: 'Istunnon toiminta',
    panel_settings: 'Toimintataulu',
    action_dismiss_attention: 'Kuittaa huomioilmoitus',
    command_open_board: 'Avaa toimintataulu',
    keyword_board: 'taulu',
    keyword_status: 'tila',
    tool_show_title: 'Näytä toimintataulun tilannevedos',
    perm_sessions_read_reason:
      'Lue tarkasteltaviesi istuntojen tila ja valmistumistulokset.',
    perm_tasks_read_reason:
      'Lue linkitetyt tehtävät ja projektiryhmittelyt aktiivisille istunnoille.',
    perm_profile_read_reason:
      'Lue suorittimen ajonaikainen kunto profiilisi istunnoille.',
    'setting_stale-after-seconds_label':
      'Merkitse tiedot vanhentuneiksi (sekunnin kuluttua)',
    'setting_stale-after-seconds_help':
      'Sekuntimäärä ilman lähteen vahvistusta ennen kuin kortit näkyvät vanhentuneina (15–900).',
    'setting_group-by_label': 'Ryhmittele perusteella',
    'setting_group-by_project': 'Projekti',
    'setting_group-by_executor': 'Suoritin',
    'setting_group-by_status': 'Tila',
    'setting_recent-completed-limit_label': 'Äskettäin valmistuneet kortit',
    'setting_show-offline-executors_label':
      'Näytä yhteydettömät suorittimet korteissa',
    column_working: 'Työn alla',
    column_attention: 'Vaatii huomiota',
    column_completed: 'Valmis',
    column_failed: 'Epäonnistui',
    freshness_live: 'Reaaliaikainen',
    freshness_stale: 'Vanhentunut {{time}} alkaen',
    freshness_recovering: 'Päivitetään',
    executor_connected: 'Yhdistetty',
    executor_offline: 'Ei yhteyttä',
    executor_reconnecting: 'Yhdistetään uudelleen',
    ui_empty: 'Ei aktiivisia tai äskettäisiä agentti-istuntoja.',
    error_source_lost: 'Yhteys katkesi. Näytetään viimeksi vahvistettu tila.',
    error_permission_denied: 'Laajennuksella ei ole lupaa lukea istuntoja.',
  },
  extAgentBrowser: {
    card_name: 'Agenttiselain',
    card_summary:
      'Anna agentin ohjata eristettyä selainta ja näyttää reaaliaikainen esikatselu keskustelussa.',
    card_description:
      'Agentti avaa eristetyn selaimen valitsemassasi ajoympäristössä, suorittaa sivutoimintoja, ottaa kuvakaappauksia ja näyttää reaaliaikaisen esikatselukortin. Voit ottaa hallinnan tai kumota sen milloin tahansa. Istunnot sulkeutuvat 30 minuutin käyttämättömyyden jälkeen.',
    help_overview:
      'Pyydä agenttia avaamaan sallittu sivu. Keskusteluun ilmestyy reaaliaikainen esikatselukortti, jossa on Ota hallinta- ja Kumoa hallinta -toiminnot.',
    listing_first_run: 'Kumoa kaikki aktiiviset selainistunnot',
    tool_open_title: 'Avaa eristetty selain',
    tool_run_title: 'Suorita selaintoiminto',
    tool_preview_title: 'Ota esikatselukuva',
    tool_close_title: 'Sulje selainistunto',
    action_revoke: 'Kumoa hallinta',
    action_take_over: 'Ota hallinta',
    command_revoke_all: 'Kumoa kaikki selaimen hallinta',
    panel_settings: 'Agenttiselain',
    adapter_browser_host: 'Eristetyn selaimen suoritin',
    perm_sessions_read_reason:
      'Sido jokainen selainistunto sen omistavaan agentti-istuntoon.',
    perm_computer_control_reason:
      'Käynnistä ja ohjaa eristettyä selainta valitussa ajoympäristössä.',
    perm_process_launch_reason:
      'Käynnistä eristetty Chromium-prosessi valitussa ajoympäristössä.',
    perm_network_connect_reason: 'Avaa vain sallimasi isännät.',
    perm_files_write_reason:
      'Säilytä tilapäisiä kuvakaappauksia, kunnes selainistunto suljetaan.',
    setting_allowed_hosts_label: 'Sallitut isännät',
    setting_allowed_hosts_help:
      'Pilkuilla erotetut isäntänimet, joissa selain saa vierailla (esimerkiksi 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Käyttämättömyyden aikakatkaisu (minuuttia)',
    setting_run_timeout_label: 'Toiminnon aikakatkaisu (sekuntia)',
    setting_preview_enabled_label:
      'Näytä reaaliaikaiset esikatselukuvat keskustelussa',
    state_live: 'Reaaliaikainen',
    state_ended: 'Päättynyt',
    state_revoked: 'Kumottu',
    state_unavailable: 'Ei käytettävissä',
    ui_frame_sequence: 'Ruutu #{{seq}}',
    ui_no_frame: 'Esikatselukuva ei ole käytettävissä',
    ui_revoked_notice:
      'Hallinta kumottiin. Enempää selaintoimintoja ei suoriteta.',
    ui_takeover_notice: 'Otit tämän selainistunnon hallintaasi.',
    diag_missing_control: 'Selaimen hallintalupaa ei ole myönnetty.',
    diag_missing_hosts: 'Sallittuja isäntiä ei ole määritetty.',
    error_control_revoked: 'Hallinta kumottiin. Jatka avaamalla uusi istunto.',
    error_host_not_allowed: 'Tämä isäntä ei ole sallittujen luettelossa.',
    error_browser_missing:
      'Tästä ajoympäristöstä ei löytynyt Chromium-selainta.',
    error_session_not_owned:
      'Tämä selainistunto kuuluu toiselle agentti-istunnolle.',
  },
  extAgentGraph: {
    card_name: 'Agenttikaavio',
    card_summary:
      'Reaaliaikainen kartta tehtävistä, istunnoista, työkalukutsuista ja aliagenteista.',
    card_description:
      'Näyttää reaaliaikaiset yhteydet tehtävien, istuntojen, työkalukutsujen ja aliagenttien välillä. Avaa mikä tahansa solmu siirtyäksesi sen lähteeseen. Istuntoja ja haaroja, joihin sinulla ei ole pääsyä, ei koskaan näytetä.',
    help_overview:
      'Avaa Agenttikaavio tehtävän tai istunnon rinnalle seurataksesi aliagentteja ja työkalujen suorituksia reaaliajassa. Napsauta mitä tahansa solmua nähdäksesi tiedot ja siirtyäksesi sen lähteeseen.',
    listing_task:
      'Seuraa reaaliajassa, miten tehtävät, agentti-istunnot, työkalukutsut ja aliagentit liittyvät toisiinsa.',
    listing_example:
      'Avaa tehtävän suoritus nähdäksesi sen istunnon, työkalukutsut ja delegoidut aliagenttisuoritukset samassa puussa.',
    listing_first_run: 'Avaa Agenttikaavio',
    cap_live_graph:
      'Reaaliaikainen tehtävä-, istunto-, työkalukutsu- ja aliagenttikaavio',
    cap_jump_source:
      'Siirry mistä tahansa solmusta sen lähdeistuntoon tai -tehtävään',
    cap_visibility_filter:
      'Tiukka näkyvyyssuodatus yksityisille istunnoille ja haaroille',
    keyword_graph: 'kaavio',
    keyword_subagents: 'aliagentit',
    keyword_lineage: 'alkuperäketju',
    panel_graph: 'Agenttikaavio',
    panel_overview: 'Agenttikaavion yleiskuva',
    panel_settings: 'Agenttikaavio',
    action_open_graph: 'Avaa Agenttikaaviossa',
    action_open_source: 'Avaa lähde',
    command_open_graph: 'Avaa Agenttikaavio',
    perm_sessions_read_reason:
      'Lue näkyvät istunnot, työkalukutsut ja aliagentit kaavion piirtämistä varten.',
    perm_tasks_read_reason: 'Näytä, mikä tehtävä käynnisti istunnon.',
    'setting_window-hours_label': 'Yleiskuvan aikaväli (tuntia)',
    'setting_window-hours_help':
      'Kuinka monen viime tunnin istunnot sisällytetään yleiskuvaan (1–168).',
    'setting_max-sessions_label': 'Istuntojen määrä yleiskuvassa',
    'setting_max-sessions_help':
      'Yleiskuvakaaviossa näytettävien istuntojen enimmäismäärä (1–100).',
    'setting_turns-per-session_label': 'Vuoroja istuntoa kohti',
    'setting_turns-per-session_help':
      'Kuinka monta viimeisintä vuoroa näytetään istuntoa kohti (1–20).',
    'setting_color-by_label': 'Väritä perusteella',
    'setting_color-by_help':
      'Valitse, väritetäänkö solmut tyypin vai reaaliaikaisen tilan mukaan.',
    'setting_color-by_type': 'Solmun tyyppi',
    'setting_color-by_status': 'Reaaliaikainen tila',
    kind_task: 'Tehtävä',
    kind_session: 'Istunto',
    kind_turn: 'Vuoro',
    kind_tool: 'Työkalukutsu',
    kind_subagent: 'Aliagentti',
    kind_more: 'Aiemmat vaiheet',
    status_running: 'Käynnissä',
    status_waiting: 'Odottaa',
    status_queued: 'Jonossa',
    status_done: 'Valmis',
    status_failed: 'Epäonnistui',
    status_cancelled: 'Peruutettu',
    status_idle: 'Jouten',
    ui_empty: 'Ei vielä näkyvää agenttitoimintaa.',
    ui_filter_all: 'Kaikki solmut',
    ui_filter_active: 'Vain aktiiviset',
    ui_zoom_in: 'Lähennä',
    ui_zoom_out: 'Loitonna',
    ui_node_count: '{{count}} solmua',
    ui_earlier_steps: 'Aiemmat vaiheet: +{{count}}',
    ui_click_to_show: 'Laajenna napsauttamalla',
    state_truncated: 'Kaavio katkaistiin (solmuraja: {{count}}).',
    help_collapsed:
      'Valmiit vuorot ovat aluksi pienennettyinä. Laajenna solmu tarkastellaksesi sen vaiheita.',
    error_no_permission: 'Kaavio tarvitsee luvan lukea agentti-istuntoja.',
    error_no_task_permission: 'Kaavio tarvitsee luvan lukea tehtäviä.',
    error_load_failed: 'Kaavio ei voinut avata lähdettä. Yritä uudelleen.',
    error_source_unavailable: 'Lähdeobjekti ei ole käytettävissä.',
    aria_graph_region: 'Agenttikaavion paneeli',
    aria_graph_canvas: 'Agenttikaavion kaavioalue',
    aria_toggle_active: 'Vaihda aktiivisten solmujen suodatinta',
    aria_toggle_color: 'Vaihda solmujen väritystilaa',
    aria_zoom_in: 'Lähennä kaaviota',
    aria_zoom_out: 'Loitonna kaaviota',
    aria_select_node: 'Tarkastele solmua {{label}}',
    aria_node_details: 'Valitun solmun tiedot',
    aria_open_source: 'Avaa lähdeobjekti',
    aria_settings_region: 'Agenttikaavion asetukset',
  },
  extAgentSessionInspector: {
    card_name: 'Tarkastaja',
    card_summary:
      'Istunnon tilastot ja diagnostiikka tiukalla salaisuuksien redaktoinnilla.',
    card_description:
      'Näyttää, mitä Rox tallensi agentti-istunnosta: tapahtumat ryhmiteltyinä vuoron ja vaiheen mukaan, virheen sijainnin tapahtumittain sekä vuorokohtaiset tilastot tokeneista, välimuistista, viiveestä, malliajasta ja työkaluajasta. Salaisuudet piilotetaan käyttöliittymässä ja viennissä. Vieraat istunnot pysyvät saavuttamattomina.',
    help_overview:
      'Avaa Tarkastaja minkä tahansa käytettävissäsi olevan agentti-istunnon rinnalle. Vaihda Tapahtumien ja Tilastojen välillä, suodata tapahtumatyypin mukaan virheiden paikantamiseksi tai vie redaktoitu diagnostiikka-JSON.',
    listing_task:
      'Diagnosoi virheet ja tarkastele vuorokohtaisia token- ja viivetilastoja agentti-istunnosta.',
    listing_example:
      'Suodata 3 vuoron istunto tyypillä ”tool” paikantaaksesi epäonnistuneen kutsun ja tarkastellaksesi sen vuoro- ja vaihealkuperää.',
    listing_first_run: 'Avaa Tarkastaja',
    cap_events_log:
      'Tapahtumat ryhmiteltyinä vuoron ja vaiheen mukaan tyyppisuodattimella ja virhepaikantimella',
    cap_statistics:
      'Vuorokohtaiset tilastot: tokenit, välimuistiosumaprosentti, ensimmäisen tokenin viive, malli- ja työkaluaika',
    cap_redacted_export:
      'Syvyyspuolustettu salaisuuksien redaktointi käyttöliittymässä ja JSON-diagnostiikkaviennissä',
    keyword_inspector: 'tarkastaja',
    keyword_diagnostics: 'diagnostiikka',
    keyword_statistics: 'tilastot',
    panel_inspector: 'Tarkastaja',
    panel_settings: 'Tarkastaja',
    action_open_inspector: 'Avaa Tarkastajassa',
    action_export: 'Vie diagnostiikka',
    action_locate_failure: 'Paikanna virhe',
    command_export_diagnostics: 'Vie istunnon diagnostiikka',
    tool_inspect_session_title: 'Tarkastele istunnon diagnostiikkaa',
    perm_sessions_read_reason:
      'Näytä redaktoidut tapahtumat ja tilastot istunnoista, jotka voit jo avata.',
    'setting_default-view_label': 'Oletusvälilehti',
    'setting_default-view_help':
      'Valitse, avautuuko Tarkastaja Tapahtumat- vai Tilastot-näkymään.',
    'setting_extra-redaction-patterns_label': 'Lisäredaktointimallit',
    'setting_extra-redaction-patterns_help':
      'Isännän redaktointisääntöjen päälle lisättävät säännölliset lausekkeet; sisäänrakennettuja sääntöjä ei voi poistaa käytöstä.',
    view_events: 'Tapahtumat',
    view_statistics: 'Tilastot',
    filter_type: 'Suodata tyypin mukaan',
    filter_failures_only: 'Vain virheet',
    status_ok: 'OK',
    status_running: 'Käynnissä',
    status_failed: 'Epäonnistui',
    status_cancelled: 'Peruutettu',
    ui_turn_step: 'Vuoro {{turn}} · Vaihe {{step}}',
    ui_ancestry: 'Vuoro {{turn}} / Vaihe {{step}}',
    ui_open_session_first:
      'Avaa agentti-istunto tarkastellaksesi sen tapahtumia ja tilastoja.',
    ui_no_events: 'Tälle istunnolle ei ole tallennettu vastaavia tapahtumia.',
    col_turn: 'Vuoro',
    col_steps: 'Vaiheet',
    col_tokens: 'Tokenit',
    col_cache: 'Välimuisti',
    col_first_token: 'Ensimmäinen token',
    col_model_ms: 'Malli',
    col_tool_ms: 'Työkalut',
    col_errors: 'Virheet',
    toast_export_ready:
      'Avaa Tarkastaja istunnossa ladataksesi redaktoidun diagnostiikka-JSON-tiedoston.',
    redacted: '[piilotettu]',
    help_redaction:
      "Salaisuudet, otsakkeet, raa'at työkaluargumentit ja metatiedot piilotetaan näkymässä ja vienneissä.",
    error_no_access: 'Sinulla ei ole pääsyä tähän istuntoon.',
    error_no_permission: 'Tarkastaja tarvitsee luvan lukea agentti-istuntoja.',
    aria_inspector_region: 'Istunnon tarkastajapaneeli',
    aria_settings_region: 'Istunnon tarkastajan asetukset',
    aria_view_tabs: 'Tarkastajan näkymät',
    aria_tab_events: 'Näytä istunnon tapahtumat',
    aria_tab_statistics: 'Näytä istunnon tilastot',
    aria_locate_failure: 'Siirry ensimmäiseen epäonnistuneeseen tapahtumaan',
    aria_export_diagnostics: 'Vie redaktoitu diagnostiikka-JSON',
    aria_failures_only: 'Näytä vain epäonnistuneet tapahtumat',
    aria_select_event:
      'Valitse tapahtuma {{type}} vuorossa {{turn}} vaiheessa {{step}}',
    aria_event_detail: 'Valitun tapahtuman tiedot ja alkuperä',
    aria_stats_table: 'Istunnon vuorokohtaiset tilastot',
  },
  extAgentTerminals: {
    card_name: 'Agentin päätteet',
    card_summary: 'Seuraa agentin päätteitä ja ota hallinta.',
    card_description:
      'Antaa agentille päätteitä, jotka pysyvät auki työkalukutsujen välillä ja näkyvät välilehtinä istunnon rinnalla. Voit seurata tulostetta, ottaa hallinnan ja pysäyttää komennon. Muut profiilit eivät näe virtaa.',
    help_passwords:
      'Älä koskaan anna agentin kirjoittaa salasanoja. Syötä ne itse.',
    listing_first_run: 'Avaa agentin päätteet',
    panel_terminals: 'Agentin päätteet',
    panel_settings: 'Agentin päätteiden asetukset',
    action_take_over: 'Ota hallinta',
    action_stop: 'Pysäytä',
    adapter_terminal: 'Agentin päätteen PTY-suoritussovitin',
    tool_open_title: 'Avaa pääte',
    tool_send_title: 'Lähetä päätteeseen',
    tool_read_title: 'Lue päätteen tuloste',
    tool_signal_title: 'Lähetä signaali päätteeseen',
    tool_close_title: 'Sulje pääte',
    tool_list_title: 'Luettele päätteet',
    perm_sessions_read_reason:
      'Liitä päätteet aktiiviseen istuntoon ja sen omistajaprofiiliin.',
    perm_process_launch_reason: 'Käynnistä komentotulkki istunnon koneella.',
    'setting_max-agent-terminals_label': 'Avointen päätteiden enimmäismäärä',
    'setting_max-read-bytes_label': 'Lukuvälimuistin enimmäiskoko (tavua)',
    'setting_idle-silence-ms_label': 'Hiljaisuuden odotusaika (ms)',
    'setting_timeout-ms_label': 'Komennon odotuksen aikakatkaisu (ms)',
    setting_cols_label: 'Päätteen sarakkeet',
    setting_rows_label: 'Päätteen rivit',
    badge_agent_control: 'Agentin hallinnassa',
    badge_user_control: 'Käyttäjän hallinnassa',
    label_terminal_output: 'Päätteen tuloste',
    state_no_terminals: 'Tällä istunnolla ei ole aktiivisia päätteitä.',
    toast_stopped: 'Pääte pysäytetty.',
    error_taken_over: 'Hallitset tätä päätettä. Agentti voi vain lukea sitä.',
    error_limit: 'Päätteiden raja saavutettu. Sulje ensin yksi.',
    error_not_found: 'Päätettä ei löytynyt.',
  },
  extAgentTraces: {
    card_name: 'Agentin jäljitykset',
    card_summary:
      'Aikajana työkalukutsuista, odotuksista, virheistä ja aliagenteista salaisuuksien siivouksella.',
    card_description:
      'Näe, mihin agentti käyttää aikaa kullakin vuorolla: työkalukutsut, odotus sinulta, virheet ja aliagentit. Suodata jaksoja, paikanna pisin päällekkäinen kutsu, vertaa vuoroja ja vie redaktoitu OTLP JSON tai HTML.',
    help_overview:
      'Avaa Jäljitys-paneeli missä tahansa näkyvässä agentti-istunnossa tarkastellaksesi vaiheiden kokonaiskestoja, löytääksesi hitaimman päällekkäisen kutsun ja viedäksesi siivotut aikajanat.',
    listing_task:
      'Tarkastele, mihin agentin vuoro käytti aikaa työkalujen, odotusten, virheiden ja aliagenttien kesken.',
    listing_example:
      'Etsi hitain kolmesta päällekkäisestä työkalukutsusta ja vie redaktoitu jäljitysvedos.',
    listing_first_run: 'Avaa Agentin jäljitykset',
    cap_waterfall:
      'Vuoron vesiputousnäkymä vaihejaottelulla ja aikavälien yhdisteellä',
    cap_slowest_call: 'Pisimmän päällekkäisen kutsun automaattinen korostus',
    cap_redacted_export:
      'Salaisuuksien siivous käyttöliittymässä sekä OTLP JSON- ja HTML-vienneissä',
    keyword_traces: 'jäljitykset',
    keyword_waterfall: 'vesiputous',
    keyword_otlp: 'otlp',
    panel_trace: 'Jäljitys',
    panel_overview: 'Jäljitykset',
    panel_settings: 'Agentin jäljitykset',
    action_trace_session: 'Jäljitä tämä istunto',
    action_export_otlp: 'Vie OTLP JSON',
    action_export_html: 'Vie HTML-tilannevedos',
    command_open_traces: 'Avaa Agentin jäljitykset',
    tool_agent_traces_title: 'Tarkastele agentin jäljityksiä',
    perm_sessions_read_reason:
      'Lue avattaviesi istuntojen redaktoitu lokiprojektio aikajanan muodostamista varten.',
    perm_network_connect_reason:
      'Valinnainen: lähetä redaktoituja OTLP-jäljityksiä määrittämällesi kerääjäisännälle.',
    'setting_redaction-patterns_label': 'Lisäredaktointimallit',
    'setting_redaction-patterns_help':
      'Pilkuilla tai rivinvaihdoilla erotetut säännölliset lausekkeet, jotka lisätään sisäänrakennettujen salaisuussääntöjen päälle.',
    'setting_export-includes-arguments_label':
      'Sisällytä redaktoidut argumentit vienteihin',
    'setting_export-includes-arguments_help':
      'Oletuksena pois päältä. Myös päällä ollessaan kaikki havaitut salaisuudet korvataan merkinnällä [redacted].',
    'setting_otlp-endpoint_label': 'OTLP/HTTP-jäljitysten päätepiste',
    'setting_otlp-endpoint_help':
      'Valinnainen kerääjän URL automaattista vuorovientiä varten.',
    'setting_auto-export_label': 'Vie valmiit vuorot automaattisesti',
    'setting_auto-export_help':
      'Oletuksena pois päältä. Vaatii valinnaisen network.connect-luvan.',
    phase_waiting: 'Odottaa sinua',
    phase_startup: 'Käynnistetään',
    phase_compaction: 'Tiivistys',
    phase_tools: 'Työkalut',
    phase_subagents: 'Aliagentit',
    phase_writing: 'Kirjoittaminen',
    phase_thinking: 'Päättely',
    phase_model: 'Malli',
    filter_all: 'Kaikki',
    filter_tools: 'Työkalut',
    filter_subagents: 'Aliagentit',
    filter_waits: 'Odotukset',
    filter_errors: 'Virheet',
    label_slowest: 'Hitain kutsu',
    ui_turn_label: 'Vuoro #{{index}}',
    ui_compare_none: 'Ei vertailua',
    ui_compare_heading: 'Vuorojen vertailu',
    ui_filter_placeholder: 'Suodata jaksoja…',
    ui_open_session_first:
      'Avaa agentti-istunto tarkastellaksesi sen jäljitystä.',
    ui_no_turns: 'Tälle istunnolle ei ole vielä tallennettu vuoroja.',
    ui_timing_unavailable:
      'Uudelleentoistettu historia havaittu: jaksokohtaiset ajoitukset voivat olla likimääräisiä.',
    help_redaction:
      'Käyttöliittymänäkymät ja viennit korvaavat avaimet, tunnukset ja salasanat merkinnällä [redacted].',
    error_no_permission:
      'Agentin jäljitykset tarvitsee luvan lukea agentti-istuntoja.',
    error_no_turn: 'Tässä istunnossa ei ole tällaista vuoroa.',
    error_export_blocked:
      'Automaattinen vienti vaatii valinnaisen network.connect-luvan.',
    error_collector_failed: 'OTLP-kerääjä ei hyväksynyt jäljitystä.',
    aria_traces_region: 'Agentin jäljitysten paneeli',
    aria_overview_region: 'Agentin jäljitysten yleiskuva',
    aria_settings_region: 'Agentin jäljitysten asetukset',
    aria_select_turn: 'Valitse vuoro',
    aria_compare_turn: 'Valitse verrattava vuoro',
    aria_filter_query: 'Suodata jaksoja tekstin perusteella',
    aria_filter_kind: 'Suodata jaksoja luokan perusteella',
    aria_export_otlp: 'Vie redaktoitu OTLP JSON',
    aria_export_html: 'Vie redaktoitu HTML-tilannevedos',
  },
  extCatalogSources: {
    card_name: 'Luettelolähteet',
    card_summary:
      'Tuo allekirjoitettuja ulkoisia laajennushakemistoja kuraattorin luonnosjonoon.',
    card_description:
      'Lisää kuraattoreille allekirjoitettuja kolmannen osapuolen laajennushakemistolähteitä. Jokainen vahvistettu merkintä siirretään ainoastaan luonnokseksi kuraattorin tarkistusta varten — mitään ei julkaista automaattisesti eikä asenneta suoraan. Tämän laajennuksen poistaminen käytöstä pitää varsinaisen Rox Marketplacen toiminnassa.',
    help_overview:
      'Määritä jokaiselle lähde-URL-osoitteelle sen kiinnitetty Ed25519-julkinen avain. Virheelliset tai puuttuvat allekirjoitukset hylätään ennen luonnosten luomista.',
    listing_first_run: 'Avaa kuraattorin luonnosjono',
    panel_settings: 'Luettelolähteet',
    panel_drafts: 'Kuraattorin luonnokset (ulkoiset)',
    command_import: 'Tuo allekirjoitettu hakemisto kuraattorin luonnoksiin',
    tool_read_title: 'Luettele luettelolähteet ja luonnokset',
    perm_network_connect_reason:
      'Lataa allekirjoitettu hakemistotiedosto ja sen erillinen Ed25519-allekirjoitus.',
    perm_profile_read_reason:
      'Lue määritetyt ulkoiset luettelolähteet ja valmistellut luonnokset.',
    perm_profile_write_reason:
      'Tallenna ulkoisten luettelolähteiden määritykset ja kiinnitetyt julkiset avaimet.',
    perm_catalog_propose_reason:
      'Lähetä vahvistetut ulkoiset laajennusmerkinnät kuraattorin luonnoksiksi julkaisematta tai asentamatta niitä.',
    setting_sources_label: 'Allekirjoitetut hakemistolähteet',
    setting_sources_help:
      'Luettelo HTTPS-hakemisto-URL-osoitteista ja niihin kiinnitetyistä Ed25519-julkisista avaimista.',
    setting_max_bytes_label: 'Hakemiston enimmäiskoko (tavua)',
    setting_timeout_label: 'Haun aikakatkaisu (ms)',
    ui_draft_badge: 'Luonnos (vaatii kuraattorin tarkistuksen)',
    ui_no_drafts: 'Ulkoisia hakemistoluonnoksia ei ole vielä valmisteltu',
    ui_source_hash: 'Sisällön tiiviste: {{hash}}',
    ui_import_requested:
      'Allekirjoitetun hakemiston tuonti valmisteltu kuraattorin luonnoksiin',
    error_signature_invalid:
      'Hakemiston allekirjoitus ei vastaa kiinnitettyä avainta. Mitään ei tuotu.',
    error_signature_missing:
      'Hakemistosta puuttuu erillinen allekirjoitus. Mitään ei tuotu.',
    error_not_curator: 'Vain kuraattori voi tuoda ulkoisen hakemiston.',
    error_fetch_failed: 'Hakemistoa ei voitu ladata.',
    error_too_large: 'Hakemisto ylittää suurimman sallitun koon.',
    diag_no_network:
      'Verkkolupaa ei ole myönnetty; ulkoisten hakemistojen tuonti on poissa käytöstä.',
    diag_invalid_source_url:
      'Yksi tai useampi määritetty lähde-URL ei ole kelvollinen HTTPS-päätepiste.',
  },
  extChatStyling: {
    card_name: 'Keskustelun tyylittely',
    card_summary:
      'Palautettava viestien, kirjoituskentän ja toiminnan tyylittely Roxin suunnittelutokeneilla vaaleassa ja tummassa teemassa.',
    card_description:
      'Tarjoaa vaihtoehtoisen tyylittelyn käyttäjän viesteille, kirjoituskentälle, työkaluriveille ja työilmaisimille tiukasti Roxin semanttisten suunnittelutokeneiden pohjalta. Toimii sekä vaaleassa että tummassa teemassa, säilyttää luonnoksen ja kohdistuksen asetuksia vaihdettaessa ja palauttaa oletusulkoasun heti käytöstä poistettaessa.',
    help_overview:
      'Animaatiot kytkeytyvät pois päältä automaattisesti, kun järjestelmäsi pyytää vähennettyä liikettä. Käytöstä poistaminen palauttaa oletustyylin ilman ylimääräisiä attribuutteja.',
    listing_first_run: 'Esikatsele Keskustelun tyylittelyä',
    panel_style_preview: 'Keskustelun tyylittelyn esikatselu',
    panel_settings: 'Keskustelun tyylittely',
    command_toggle_styling: 'Vaihda keskustelun tyylittelyä',
    'setting_user-bubbles_label': 'Puhekuplat käyttäjän viesteille',
    setting_composer_label: 'Kirjoituskentän tyyli',
    setting_composer_default: 'Vakio',
    setting_composer_raised: 'Kohotettu',
    'setting_tool-rows_label': 'Työkalukutsurivit',
    'setting_tool-rows_surface': 'Täytetty pinta',
    'setting_tool-rows_outline': 'Ääriviiva',
    'setting_tool-rows_plain': 'Pelkistetty',
    'setting_compact-work-rows_label': 'Tiiviit työrivit',
    'setting_work-indicator_label': 'Työilmaisin',
    'setting_work-indicator_rox': 'Vakio',
    'setting_work-indicator_grid': 'Ruudukko',
    'setting_work-indicator_dots': 'Pisteet',
    'setting_label-shimmer_label': 'Hohde aktiivisissa työmerkinnöissä',
    'setting_code-chips_label': 'Ääriviivalliset tekstinsisäiset koodimerkit',
    ui_preview_user_msg: 'Luonnosviestin esikatselu',
    ui_preview_tool_row: 'Suoritetaan tarkistusta työtilassa',
    error_variant_invalid:
      'Virheellinen tyylivariantti hylättiin; säilytetään keskustelun oletusulkoasu.',
    diag_variant_unmounted:
      'Keskustelun tyylittely on käytössä, mutta yhtään keskustelujuurta ei ole tällä hetkellä liitetty.',
  },
  extComputerControl: {
    card_name: 'Tietokoneen hallinta',
    card_summary:
      'Anna agentin työskennellä yhdessä valitsemassasi ikkunassa macOS:ssä tai Windowsissa.',
    card_description:
      'Agentti näkee ja käyttää vain valitsemaasi ikkunaa. Salasanat, kirjautumisnäkymät, lupakehotteet ja kaikki muut ikkunat pysyvät ulottumattomissa. Pääsyn kumoaminen pysäyttää syötteen heti.',
    tool_act_title: 'Käytä valittua ikkunaa',
    adapter_desktop_title: 'Työpöytäikkunan hallintasovitin',
    panel_settings: 'Tietokoneen hallinta',
    perm_computer_control_reason:
      'Tarkkaile ja lähetä napsautuksia tai näppäimistösyötettä vain siihen yhteen ikkunaan, jonka valitset.',
    perm_sessions_read_reason:
      'Sido ikkunoiden käyttöluvat aktiiviseen agentti-istuntoon.',
    perm_process_launch_reason:
      'Käynnistä allekirjoitettu Rox-työpöytäapuri macOS:ssä tai Windowsissa.',
    setting_system_input_label:
      'Salli pyynnöt järjestelmän hiiren ja näppäimistön käyttöön',
    setting_lease_label: 'Pääsy päättyy (minuutin kuluttua)',
    setting_max_hold_label: 'Hiiren painalluksen enimmäiskesto (ms)',
    setting_protected_apps_label:
      'Lisäsovellukset, joihin agentti ei saa koskaan koskea (pilkuilla eroteltuna)',
    setting_screenshot_edge_label:
      'Kuvakaappauksen pitkän sivun enimmäispituus (px)',
    picker_title: 'Valitse ikkuna agentille',
    picker_empty: 'Yhtään ikkunaa ei voi jakaa juuri nyt.',
    action_grant_window: 'Jaa valittu ikkuna',
    action_revoke: 'Kumoa pääsy',
    action_stop: 'Pysäytä tietokoneen hallinta',
    status_ready: 'Valmis ikkunan valintaan',
    error_protected_surface: 'Tämä ikkuna on suojattu eikä sitä voi hallita.',
    error_window_not_selected:
      'Agentti voi työskennellä vain valitsemassasi ikkunassa.',
    error_secure_field_focused:
      'Syöte on keskeytetty, kun salasanakenttä on aktiivisena.',
    error_lease_revoked: 'Pääsy kumottiin. Valitse ikkuna uudelleen.',
    error_lease_expired: 'Pääsy vanheni. Valitse ikkuna uudelleen.',
    error_session_locked:
      'Näyttö on lukittu. Tietokoneen hallinta on keskeytetty.',
    error_helper_unavailable:
      'Apuri ei ole käynnissä. Avaa laajennuksen asetukset.',
    error_os_permission_missing:
      'Myönnä Rox-apurille Käyttöapu- ja Näytön tallennus -luvat järjestelmäasetuksissa.',
    error_unsupported_platform:
      'Tietokoneen hallinta toimii vain macOS- ja Windows-työpöydällä.',
    help_undo:
      'Jo toimitettua syötettä ei voi kumota. Tarkista ikkuna ennen seuraavaa vaihetta.',
  },
  extConnectionsManager: {
    card_name: 'Yhteydet',
    card_summary: 'Hallitse liittimiä ja ulkoisia MCP-palvelimia.',
    card_description:
      'Yksi sivu yhdistetyille sovelluksillesi ja mukautetuille MCP-palvelimillesi. Lisää palvelin, testaa sitä, kytke se päälle tai pois ja poista se. Pois päältä oleva palvelin ei anna agentille työkaluja.',
    help_overview:
      'Laajennuksen poistaminen käytöstä säilyttää tallennetut MCP-palvelimet Asetuksissa. Palvelimen poistaminen poistaa sen OAuth-valtuutuksen.',
    listing_first_run: 'Lisää MCP-palvelin',
    page_connections_title: 'Yhteydet',
    action_add: 'Lisää MCP-palvelin',
    action_test: 'Testaa yhteys',
    action_enable: 'Ota käyttöön',
    action_disable: 'Poista käytöstä',
    action_remove: 'Poista',
    tool_probe_title: 'Testaa MCP-palvelimen yhteys',
    tool_invoke_title: 'Kutsu hallittua MCP-työkalua',
    perm_connections_manage_reason:
      'Luettele, lisää, ota käyttöön, poista käytöstä, testaa ja poista MCP-palvelimiasi.',
    perm_sessions_read_reason: 'Päivitä avoimien istuntojen yhteystila.',
    perm_network_connect_reason:
      'Tarkista tallennetut palvelimet, jotka läpäisevät osoitesuojan ja organisaation sallittujen luettelon.',
    setting_allowed_hosts_label: 'Sallitut palvelinisännät',
    setting_allowed_hosts_help:
      'Pilkuilla erotetut isäntämallit (esim. mcp.example.com, *.example.com). Tyhjä käyttää vain Roxin osoitesuojaa.',
    setting_confirm_before_enable_label:
      'Vahvista ennen palvelimen käyttöönottoa',
    form_name_label: 'Palvelimen nimi',
    form_url_label: 'Palvelimen URL',
    status_enabled: 'Käytössä',
    status_disabled: 'Poissa käytöstä',
    test_ok: 'Yhdistetty. Työkaluja: {{count}}',
    test_failed: 'Yhteyttä ei voitu muodostaa: {{reason}}',
    ui_empty: 'Mukautettuja MCP-palvelimia ei ole vielä lisätty.',
    ui_server_added: 'Palvelin {{name}} lisätty.',
    error_host_not_allowed: 'Organisaatiosi ei salli tätä osoitetta.',
    error_name_taken: 'Tämän niminen palvelin on jo olemassa.',
    error_conflict: 'Luettelo on muuttunut. Tarkista se ja yritä uudelleen.',
    error_invalid_draft: 'Tarkista palvelimen nimi, URL ja otsakkeet.',
    confirm_enable:
      'Tämä palvelin vastaanottaa agenttiesi tekemiä pyyntöjä. Kytketäänkö se päälle?',
    diag_missing_permission:
      'Myönnä connections.manage-lupa MCP-palvelimien hallintaan.',
  },
  extConnectorDingtalk: {
    card_name: 'DingTalk-työtiedot',
    card_summary: 'Lue DingTalk-aikataulusi Roxista dws-työkalun kautta.',
    card_description:
      'Yhdistä DingTalk-tili, jota dws käyttää tietokoneellasi. Agentti lukee aikataulun, jonka tilisi voi nähdä. Hylätty valtuutus pysäyttää toiminnon: Rox ei yritä uudelleen eikä aloita uutta kirjautumista. Rox ei asenna dws-työkalua.',
    tool_run_title: 'Lue DingTalk-aikataulu',
    adapter_cli_title: 'dws-palveluntarjoajan sovitin',
    setting_bin_dir_label: 'Kansio, jossa dws sijaitsee',
    setting_allow_changes_label: 'Salli muutokset',
    setting_timeout_label: 'Komennon aikaraja (ms)',
    help_admin:
      'Organisaatiosi järjestelmänvalvojan on sallittava CLI-pääsy DingTalkin kehittäjäkonsolissa.',
    detail_connected_as: 'Kirjautuneena käyttäjänä {{name}}, {{corp}}',
    account_title: 'DingTalk-tili',
    status_connected: 'Yhdistetty',
    status_disconnected: 'Ei yhdistetty',
    status_checking: 'Tarkistetaan',
    status_unavailable: 'Ei käytettävissä',
    action_connect: 'Yhdistä DingTalk',
    action_sign_out: 'Kirjaudu ulos',
    action_retry: 'Yritä uudelleen',
    action_cancel: 'Peruuta',
    action_open: 'Avaa valtuutussivu',
    sign_out_body:
      'Tämä kirjaa CLI:n ulos myös omassa päätteessäsi kyseisellä tietokoneella.',
    perm_launch:
      'Suorita valmistajan dws-komentorivityökalu valitulla tietokoneella.',
    perm_read: 'Lue tietoja, jotka tilisi voi nähdä.',
    perm_write: 'Muuta tietoja, kun olet sallinut sen.',
    perm_connect: 'Kirjaa tili sisään ja ulos.',
    help_shared:
      'CLI säilyttää yhden kirjautumisen tietokonetta kohden. Rox ja päätelaitteesi jakavat sen.',
    help_disable:
      'Laajennuksen kytkeminen pois poistaa sen työkalun, ohjeen ja tiliosion. Rox-dokumenttisi ja -istuntosi säilyvät.',
    error_cli_missing:
      'dws ei ole asennettuna tälle tietokoneelle. Rox ei asenna sitä. Asenna se itse tai määritä kansio asetuksissa.',
    error_cli_not_executable:
      'dws löytyi, mutta sitä ei voi suorittaa. Tarkista tiedoston käyttöoikeudet.',
    error_platform: 'DingTalk ei ole tuettu tällä tietokonealustalla.',
    error_no_runtime: 'Valitse ensin tietokone tälle laajennukselle.',
    error_signed_out:
      'DingTalk ei ole yhdistetty. Yhdistä se laajennuksen sivulla.',
    error_unverified:
      'DingTalk-kirjautumista ei voitu vahvistaa. Yritä uudelleen.',
    error_auth_denied:
      'Valtuutus hylättiin. Mitään ei kirjoitettu eikä uutta kirjautumista aloitettu.',
    error_change_not_allowed:
      'Tämä toiminto muuttaa tietoja. Muutoksia ei ole sallittu tälle laajennukselle.',
    error_command_failed: 'Komento epäonnistui.',
    error_timeout: 'Komento ei valmistunut ajoissa.',
    error_output_too_large: 'Komento palautti yli 1 MiB dataa.',
    error_revoked: 'Pääsy kumottiin. Komentoa ei suoritettu.',
  },
  extConnectorFeishu: {
    card_name: 'Feishu- / Lark-dokumentit',
    card_summary:
      'Lue ja muokkaa Feishu-dokumentteja Roxista lark-cli:n kautta.',
    card_description:
      'Yhdistä Feishu- tai Lark-tili, jota lark-cli jo käyttää tietokoneellasi. Agentti avaa dokumentteja, joihin sinulla on pääsy, ja muokkaa niitä sallittuasi muutokset. Rox ei asenna lark-cli-työkalua.',
    tool_run_title: 'Suorita Feishu-dokumenttitoiminto',
    adapter_cli_title: 'lark-cli-palveluntarjoajan sovitin',
    setting_bin_dir_label: 'Kansio, jossa lark-cli sijaitsee',
    setting_allow_changes_label: 'Salli muutokset',
    setting_timeout_label: 'Komennon aikaraja (ms)',
    settings_link_app: 'Linkitä sovellus',
    error_no_app:
      'lark-cli-työkaluun ei ole linkitetty Feishu-sovellusta. Linkitä sovellus ensin.',
    confirm_replace_app:
      'Toisen sovelluksen linkittäminen korvaa nykyisen lark-cli-määrityksen ja sen kirjautumiset.',
    account_title: 'Feishu-tili',
    status_connected: 'Yhdistetty',
    status_disconnected: 'Ei yhdistetty',
    status_checking: 'Tarkistetaan',
    status_unavailable: 'Ei käytettävissä',
    action_connect: 'Yhdistä Feishu',
    action_sign_out: 'Kirjaudu ulos',
    action_retry: 'Yritä uudelleen',
    action_cancel: 'Peruuta',
    action_open: 'Avaa valtuutussivu',
    sign_out_body:
      'Tämä kirjaa CLI:n ulos myös omassa päätteessäsi kyseisellä tietokoneella.',
    perm_launch:
      'Suorita valmistajan lark-cli-komentorivityökalu valitulla tietokoneella.',
    perm_read: 'Lue tietoja, jotka tilisi voi nähdä.',
    perm_write: 'Muuta tietoja, kun olet sallinut sen.',
    perm_connect: 'Kirjaa tili sisään ja ulos.',
    help_shared:
      'CLI säilyttää yhden kirjautumisen tietokonetta kohden. Rox ja päätelaitteesi jakavat sen.',
    help_disable:
      'Laajennuksen kytkeminen pois poistaa sen työkalun, ohjeen ja tiliosion. Rox-dokumenttisi ja -istuntosi säilyvät.',
    error_cli_missing:
      'lark-cli ei ole asennettuna tälle tietokoneelle. Rox ei asenna sitä. Asenna se itse tai määritä kansio asetuksissa.',
    error_cli_not_executable:
      'lark-cli löytyi, mutta sitä ei voi suorittaa. Tarkista tiedoston käyttöoikeudet.',
    error_platform: 'Feishu ei ole tuettu tällä tietokonealustalla.',
    error_no_runtime: 'Valitse ensin tietokone tälle laajennukselle.',
    error_signed_out:
      'Feishu ei ole yhdistetty. Yhdistä se laajennuksen sivulla.',
    error_unverified:
      'Feishu-kirjautumista ei voitu vahvistaa. Yritä uudelleen.',
    error_auth_denied:
      'Valtuutus hylättiin. Mitään ei kirjoitettu eikä uutta kirjautumista aloitettu.',
    error_change_not_allowed:
      'Tämä toiminto muuttaa tietoja. Muutoksia ei ole sallittu tälle laajennukselle.',
    error_command_failed: 'Komento epäonnistui.',
    error_timeout: 'Komento ei valmistunut ajoissa.',
    error_output_too_large: 'Komento palautti yli 1 MiB dataa.',
    error_revoked: 'Pääsy kumottiin. Komentoa ei suoritettu.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary:
      'Näe Tencent Meeting -aikataulusi Roxissa tmeet-työkalun kautta.',
    card_description:
      'Yhdistä Tencent Meeting -tili, jota tmeet käyttää tietokoneellasi. Agentti luettelee päivän kokoukset aikavyöhykkeelläsi. Kokouksen muuttaminen vaatii erillisen lupasi. Rox ei asenna tmeet-työkalua.',
    tool_run_title: 'Luettele tai päivitä Tencent Meeting -aikataulu',
    adapter_cli_title: 'tmeet-palveluntarjoajan sovitin',
    setting_bin_dir_label: 'Kansio, jossa tmeet sijaitsee',
    setting_allow_changes_label: 'Salli muutokset',
    setting_timeout_label: 'Komennon aikaraja (ms)',
    setting_time_zone_label: 'Kokousluetteloiden aikavyöhyke',
    detail_connected_as: 'Kirjautuneena käyttäjänä {{name}}',
    help_tz: 'Ajat näytetään Rox-profiilisi aikavyöhykkeellä.',
    account_title: 'Tencent Meeting -tili',
    status_connected: 'Yhdistetty',
    status_disconnected: 'Ei yhdistetty',
    status_checking: 'Tarkistetaan',
    status_unavailable: 'Ei käytettävissä',
    action_connect: 'Yhdistä Tencent Meeting',
    action_sign_out: 'Kirjaudu ulos',
    action_retry: 'Yritä uudelleen',
    action_cancel: 'Peruuta',
    action_open: 'Avaa valtuutussivu',
    sign_out_body:
      'Tämä kirjaa CLI:n ulos myös omassa päätteessäsi kyseisellä tietokoneella.',
    perm_launch:
      'Suorita valmistajan tmeet-komentorivityökalu valitulla tietokoneella.',
    perm_read: 'Lue tietoja, jotka tilisi voi nähdä.',
    perm_write: 'Muuta tietoja, kun olet sallinut sen.',
    perm_connect: 'Kirjaa tili sisään ja ulos.',
    help_shared:
      'CLI säilyttää yhden kirjautumisen tietokonetta kohden. Rox ja päätelaitteesi jakavat sen.',
    help_disable:
      'Laajennuksen kytkeminen pois poistaa sen työkalun, ohjeen ja tiliosion. Rox-dokumenttisi ja -istuntosi säilyvät.',
    error_cli_missing:
      'tmeet ei ole asennettuna tälle tietokoneelle. Rox ei asenna sitä. Asenna se itse tai määritä kansio asetuksissa.',
    error_cli_not_executable:
      'tmeet löytyi, mutta sitä ei voi suorittaa. Tarkista tiedoston käyttöoikeudet.',
    error_platform: 'Tencent Meeting ei ole tuettu tällä tietokonealustalla.',
    error_no_runtime: 'Valitse ensin tietokone tälle laajennukselle.',
    error_signed_out:
      'Tencent Meeting ei ole yhdistetty. Yhdistä se laajennuksen sivulla.',
    error_unverified:
      'Tencent Meeting -kirjautumista ei voitu vahvistaa. Yritä uudelleen.',
    error_auth_denied:
      'Valtuutus hylättiin. Mitään ei kirjoitettu eikä uutta kirjautumista aloitettu.',
    error_change_not_allowed:
      'Tämä toiminto muuttaa tietoja. Muutoksia ei ole sallittu tälle laajennukselle.',
    error_command_failed: 'Komento epäonnistui.',
    error_timeout: 'Komento ei valmistunut ajoissa.',
    error_output_too_large: 'Komento palautti yli 1 MiB dataa.',
    error_revoked: 'Pääsy kumottiin. Komentoa ei suoritettu.',
  },
  extConnectorWecom: {
    card_name: 'WeCom-hakemisto',
    card_summary:
      'Etsi kollegoita WeCom-hakemistosta Roxista wecom-cli:n kautta.',
    card_description:
      'Yhdistä WeCom-botti, jota wecom-cli käyttää tietokoneellasi. Agentti hakee hakemistosta nimen perusteella ja näyttää henkilön osaston ja tehtävänimikkeen. Rox ei asenna wecom-cli-työkalua.',
    tool_run_title: 'Hae WeCom-hakemistosta',
    adapter_cli_title: 'wecom-cli-palveluntarjoajan sovitin',
    setting_bin_dir_label: 'Kansio, jossa wecom-cli sijaitsee',
    setting_allow_changes_label: 'Salli muutokset',
    setting_timeout_label: 'Komennon aikaraja (ms)',
    help_no_revoke:
      'wecom-cli ei pysty kumoamaan valtuutustaan. Yhteyden katkaiseminen estää heti kaikki komennot Roxissa. Tietokoneen CLI-kirjautuminen säilyy, kunnes poistat sen itse.',
    action_disconnect: 'Katkaise yhteys',
    action_change_bot: 'Vaihda botti',
    account_title: 'WeCom-tili',
    status_connected: 'Yhdistetty',
    status_disconnected: 'Ei yhdistetty',
    status_checking: 'Tarkistetaan',
    status_unavailable: 'Ei käytettävissä',
    action_connect: 'Yhdistä WeCom',
    action_sign_out: 'Kirjaudu ulos',
    action_retry: 'Yritä uudelleen',
    action_cancel: 'Peruuta',
    action_open: 'Avaa valtuutussivu',
    sign_out_body:
      'Tämä kirjaa CLI:n ulos myös omassa päätteessäsi kyseisellä tietokoneella.',
    perm_launch:
      'Suorita valmistajan wecom-cli-komentorivityökalu valitulla tietokoneella.',
    perm_read: 'Lue tietoja, jotka tilisi voi nähdä.',
    perm_write: 'Muuta tietoja, kun olet sallinut sen.',
    perm_connect: 'Yhdistä WeCom-tili ja katkaise sen yhteys.',
    help_shared:
      'CLI säilyttää yhden kirjautumisen tietokonetta kohden. Rox ja päätelaitteesi jakavat sen.',
    help_disable:
      'Laajennuksen kytkeminen pois poistaa sen työkalun, ohjeen ja tiliosion. Rox-dokumenttisi ja -istuntosi säilyvät.',
    error_cli_missing:
      'wecom-cli ei ole asennettuna tälle tietokoneelle. Rox ei asenna sitä. Asenna se itse tai määritä kansio asetuksissa.',
    error_cli_not_executable:
      'wecom-cli löytyi, mutta sitä ei voi suorittaa. Tarkista tiedoston käyttöoikeudet.',
    error_platform: 'WeCom ei ole tuettu tällä tietokonealustalla.',
    error_no_runtime: 'Valitse ensin tietokone tälle laajennukselle.',
    error_signed_out:
      'WeCom ei ole yhdistetty. Yhdistä se laajennuksen sivulla.',
    error_unverified:
      'WeCom-kirjautumista ei voitu vahvistaa. Yritä uudelleen.',
    error_auth_denied:
      'Valtuutus hylättiin. Mitään ei kirjoitettu eikä uutta kirjautumista aloitettu.',
    error_change_not_allowed:
      'Tämä toiminto muuttaa tietoja. Muutoksia ei ole sallittu tälle laajennukselle.',
    error_command_failed: 'Komento epäonnistui.',
    error_timeout: 'Komento ei valmistunut ajoissa.',
    error_output_too_large: 'Komento palautti yli 1 MiB dataa.',
    error_revoked: 'Pääsy kumottiin. Komentoa ei suoritettu.',
  },
  extControlPackage: {
    card_name: 'Hyväksyntätestipaketti',
    card_summary:
      'Vain testaukseen tarkoitettu paketti, jossa on komento, sivupaneeli ja tapahtumankäsittelijä isännän laajennettavuuden varmistamiseen.',
    card_description:
      'Yhdistyy standardin Rox Extension SDK:n kautta ilman isäntäpuolen erikoiskäsittelyä. Ei kuulu 50 kuratoituun luettelosovitukseen.',
    listing_task:
      'Varmista komentojen, paneelien ja tapahtumien rekisteröinti, lupatarkistukset ja puhdas purku.',
    listing_example:
      'Suorita tarkistus-ping-komento, tutki sivupaneelia, toimita tapahtuma kahdesti ja poista paketti käytöstä.',
    listing_first_run: 'Suorita tarkistus-ping',
    cap_command: 'Rekisteröi yhden komentovalikon toiminnon',
    cap_panel: 'Piirtää yhden sivupaneelin dokumentteihin ja tehtäviin',
    cap_event:
      'Käsittelee tapahtumat object.opened ja notification.received idempotentisti',
    command_ping: 'Tarkistus: suorita ping-testi',
    command_ping_keyword: 'tarkistus ping hyväksyntä',
    panel_title: 'Tarkistuspaketin tila',
    panel_no_target: 'Ei aktiivista objektia',
    panel_target_label: 'Kohde',
    panel_ping_count_label: 'Suoritetut pingit',
    panel_last_marker_label: 'Viimeisin merkintä',
    panel_event_count_label: 'Yksilölliset tapahtumat',
    panel_none: 'Ei mitään',
    perm_tasks_read_reason:
      'Lukee rajatun tehtäväluettelon tarkistus-ping-komennon aikana isännän lupavalvonnan todentamiseksi.',
    setting_marker_prefix_label: 'Merkinnän etuliite',
    setting_marker_prefix_help:
      'Laajennuksen tallennustilan ping-merkintään kirjoitettava etuliite.',
    toast_ping_done: 'Tarkistus-ping {{marker}} ({{count}} tehtävää)',
    diag_not_active: 'Tarkistuspaketti ei ole aktiivinen.',
    diag_permission_missing:
      'Vaadittua tasks.read-ominaisuutta ei ole myönnetty.',
  },
  extConversationGroups: {
    card_name: 'Keskusteluryhmät',
    card_summary:
      'Lajittele ja ryhmittele keskustelut tiivistettäviin osioihin sallituilla joukkotoiminnoilla.',
    card_description:
      'Järjestää keskustelut manuaalisen järjestyksen, lajittelutilojen ja tiivistettävien osioiden avulla. Suorittaa joukkotoimintoja valituille keskusteluille tarkistaen oikeudet kohdekohtaisesti ja raportoiden osittaiset tulokset. Järjestys säilyy uudelleenkäynnistysten yli profiilikohtaisesti.',
    help_overview:
      'Vaihda lajittelujärjestykseksi Manuaalinen vetääksesi keskustelut omaan järjestykseen tai valitse useita keskusteluja joukkotoimintoja varten.',
    listing_first_run: 'Avaa Keskusteluryhmät',
    panel_groups: 'Keskusteluryhmät',
    panel_settings: 'Keskusteluryhmät',
    action_bulk: 'Keskustelujen joukkotoiminto',
    command_collapse_all: 'Tiivistä kaikki keskusteluosiot',
    perm_sessions_read_reason:
      'Luettele avattavissa olevat keskustelut niiden lajittelua ja ryhmittelyä varten.',
    perm_sessions_write_reason:
      'Arkistoi, palauta tai merkitse valittuja keskusteluja oikeuksiesi puitteissa.',
    perm_profile_read_reason:
      'Rajaa tallennettu järjestys, mukautetut ryhmät ja tiivistetyt osiot aktiiviseen profiiliin.',
    'setting_sort-mode_label': 'Lajittelujärjestys',
    'setting_sort-mode_manual': 'Manuaalinen',
    'setting_sort-mode_recent': 'Uusimmat',
    'setting_sort-mode_waiting': 'Pisimpään odottaneet',
    'setting_sort-mode_created': 'Luontipäivä',
    'setting_group-by_label': 'Ryhmittele perusteella',
    'setting_group-by_none': 'Ei ryhmittelyä',
    'setting_group-by_status': 'Tila',
    'setting_group-by_type': 'Tyyppi',
    'setting_group-by_custom': 'Mukautetut ryhmät',
    'setting_confirm-bulk_label': 'Kysy ennen joukkotoimintojen suorittamista',
    ui_result_partial:
      '{{done}} valmis, {{refused}} estetty, {{unchanged}} muuttumaton',
    ui_ungrouped: 'Ryhmittelemättömät',
    ui_empty: 'Ei keskusteluja tässä osiossa',
    error_no_permission: 'Et voi muokata tätä keskustelua.',
    error_order_not_saved: 'Keskustelujen järjestystä ei voitu tallentaa.',
    diag_missing_sessions_read:
      'Keskusteluryhmät tarvitsee sessions.read-luvan keskustelujen luettelemiseen.',
    diag_missing_sessions_write:
      'Joukkotoiminnot eivät ole käytettävissä, koska sessions.write on kumottu.',
  },
  extConversationTitles: {
    card_name: 'Keskustelua seuraavat otsikot',
    card_summary:
      'Päivitä automaattiset otsikot aiheen vaihtuessa säilyttäen käsin muokatut otsikot.',
    card_description:
      'Kun keskustelun aihe muuttuu, sen automaattinen otsikko päivitetään kehotteidesi perusteella käyttäen oikeuksia model.call ja sessions.rename. Sopiva otsikko säilytetään sanasta sanaan, eikä käsin muokattua otsikkoa koskaan korvata.',
    help_overview:
      'Laajennuksen poistaminen käytöstä säilyttää kaikki nykyiset otsikot ja jättää sisäänrakennetun ensimmäisen viestin nimeämisen käyttöön. Käytä ”Säilytä tämä otsikko” -toimintoa lukitaksesi minkä tahansa otsikon automaattisilta päivityksiltä.',
    listing_first_run: 'Päivitä keskustelun otsikko nyt',
    command_refresh_title: 'Päivitä otsikko nyt',
    keyword_title: 'otsikko',
    keyword_rename: 'nimeä uudelleen',
    action_pin_title: 'Säilytä tämä otsikko',
    panel_settings: 'Keskustelua seuraavat otsikot',
    perm_sessions_read_reason:
      'Lue kehoteviestisi arvioidaksesi, tulisiko otsikko päivittää.',
    perm_sessions_write_reason:
      'Nimeä uudelleen keskustelut, joiden otsikko on luotu automaattisesti.',
    perm_model_call_reason:
      'Pyydä nopealta mallilta tiivis otsikko, kun aihe vaihtuu.',
    'setting_target-words_label': 'Otsikon tavoitepituus (sanaa)',
    'setting_target-words_help': 'Ei-CJK-otsikoiden tavoitesanamäärä, 1–20.',
    'setting_target-cjk-characters_label':
      'Otsikon tavoitepituus (CJK-merkkiä)',
    'setting_target-cjk-characters_help':
      'CJK-otsikoiden tavoitemerkkimäärä, 2–40.',
    'setting_max-input-bytes_label': 'Kehotesyötteen enimmäiskoko (tavua)',
    'setting_max-input-bytes_help':
      'Tämän JSON-tavurajan ylittävät keskustelut ohitetaan katkaisematta.',
    'setting_max-output-tokens_label': 'Tulostokenien enimmäismäärä',
    'setting_max-output-tokens_help':
      'Otsikkomallin vastauksen tokenraja, 8–128.',
    'setting_timeout-ms_label': 'Mallin aikakatkaisu (ms)',
    'setting_timeout-ms_help':
      'Enimmäisodotusaika yhdelle otsikon luontikutsulle, 1000–60000 ms.',
    setting_scope_label: 'Missä otsikot päivitetään',
    setting_scope_help:
      'Valitse vain perinteiset keskustelut tai sekä perinteiset keskustelut että agentti-istunnot.',
    setting_scope_classic: 'Vain perinteiset AI-keskustelut',
    setting_scope_all: 'Perinteiset AI-keskustelut ja agentti-istunnot',
    'setting_min-prompts-before-retitle_label':
      'Vähimmäiskehotteet ennen automaattista päivitystä',
    'setting_min-prompts-before-retitle_help':
      'Käyttäjän kehotteiden määrä, joka vaaditaan ennen automaattisia aiheenmuutostarkistuksia.',
    ui_pinned_badge: 'Otsikko kiinnitetty (manuaalinen)',
    ui_generated_badge: 'Automaattinen otsikko',
    ui_title_updated: 'Otsikko päivitetty muotoon ”{{title}}”',
    ui_title_unchanged: 'Nykyinen otsikko vastaa edelleen aihetta.',
    ui_title_pinned_toast: 'Otsikko lukittu automaattisilta päivityksiltä.',
    ui_diag_ok: 'Keskustelua seuraavat otsikot toimii normaalisti.',
    error_title_pinned:
      'Tätä otsikkoa on muokattu käsin eikä sitä koskaan korvata automaattisesti.',
    error_input_too_large:
      'Kehotteet ylittävät tavurajan. Otsikkoa ei muutettu.',
    error_not_admitted:
      'Automaattiset otsikot on keskeytetty: tekoälyn käyttökiintiö täynnä.',
    error_empty_title: 'Malli palautti tyhjän tai virheellisen otsikon.',
    error_permission_denied:
      'Vaaditut luvat (sessions.read, sessions.write, model.call) puuttuvat.',
    error_invalid_settings:
      'Otsikon luontiasetukset ovat sallittujen rajojen ulkopuolella.',
  },
  extDeepseekChatImport: {
    card_name: 'DeepSeek-keskustelujen tuonti',
    card_summary: 'Lataa DeepSeek-vienti-ZIP valitsemaasi työtilaan.',
    card_description:
      'Tuo keskustelut, jotka olet vienyt DeepSeek-verkkosivustolta. Jokaisesta keskustelusta tulee Rox-keskustelu alkuperäisine otsikoineen, kysymyksineen, päättelyineen, linkkeineen ja vastauksineen. Saman arkiston tuominen uudelleen ei luo kaksoiskappaleita.',
    help_overview:
      'Laajennuksen poistaminen käytöstä säilyttää tuodut keskustelut.',
    listing_first_run: 'Tuo DeepSeek-keskusteluja',
    command_open_import: 'Tuo DeepSeek-keskusteluja',
    panel_import_title: 'Tuo DeepSeek-keskusteluja',
    page_settings_title: 'DeepSeek-keskustelujen tuonti',
    tool_import_status_title: 'DeepSeek-tuonnin tila',
    perm_files_read_reason: 'Lue valitsemasi vienti-ZIP-arkisto.',
    perm_documents_write_reason:
      'Luo yksi keskustelu kutakin tuotua keskustelua varten valitsemaasi työtilaan.',
    setting_max_sessions_label: 'Keskustelujen enimmäismäärä tuontia kohti',
    setting_max_upload_bytes_label: 'Arkiston enimmäiskoko (tavua)',
    setting_max_entry_bytes_label: 'Yksittäisen kohteen enimmäiskoko (tavua)',
    setting_max_zip_entries_label: 'ZIP-kohteiden enimmäismäärä',
    setting_max_title_chars_label: 'Keskustelun otsikon enimmäispituus',
    dialog_file: 'Vientitiedosto',
    dialog_target: 'Työtila',
    dialog_import: 'Tuo',
    dialog_progress: 'Tuodaan {{done}}/{{total}}',
    dialog_result:
      'Tuotu {{imported}}. Jo tuotuja: {{existing}}. Ohitettu: {{skipped}}.',
    error_too_large: 'Arkisto ylittää kokorajan.',
    error_unsafe_path:
      'Arkisto sisältää tiedostopolun arkiston ulkopuolelle. Mitään ei tuotu.',
    error_unreadable_archive: 'Tiedosto ei ole luettavissa oleva ZIP-arkisto.',
    error_missing_manifest: 'Arkistosta puuttuu manifest.json.',
    error_missing_index: 'Arkistosta puuttuu chat_session_index.json.',
    error_unsupported_version: 'Tätä vientiversiota ei tueta.',
    error_no_conversations: 'Viennissä ei ole lueteltu keskusteluja.',
    error_target_not_found: 'Valittua työtilaa ei enää ole.',
    error_busy: 'Toinen tuonti on jo käynnissä.',
    error_cancelled: 'Tuonti peruutettiin.',
  },
  extExternalTaskboard: {
    card_name: 'Ulkoinen tehtävätaulu',
    card_summary:
      'Projektin GitHub-, GitLab-, Gitea-, Linear- ja Jira-tiketit luettelona ja kanban-tauluna.',
    card_description:
      'Liitä yksi ulkoinen seurantajärjestelmä projektiin ja tarkastele sen tikettejä luettelona tai kanban-tauluna sivutuksen, välimuistin ja synkronointitilan avulla. Yhdistetyn tilin vaihtaminen tyhjentää kaikki aiemmat välimuistirivit välittömästi. Vain luku -tilassa versiossa v0.1.',
    help_overview:
      'Tämä versio lukee ulkoisia tikettejä muokkaamatta niitä. Tilin vaihtaminen tyhjentää edellisen tilin välimuistitiedot.',
    listing_first_run: 'Avaa ulkoinen tehtävätaulu',
    panel_board: 'Ulkoiset tehtävät',
    panel_settings: 'Ulkoinen tehtävätaulu',
    action_link_source: 'Yhdistä ulkoinen seurantajärjestelmä',
    command_refresh: 'Päivitä ulkoinen tehtävätaulu',
    keyword_taskboard: 'tehtävätaulu',
    keyword_kanban: 'kanban',
    tool_list_title:
      'Luettele välimuistissa olevat ulkoisen seurantajärjestelmän tiketit',
    adapter_source_title: 'Ulkoisen seurantajärjestelmän HTTP-sovitin',
    perm_tasks_read_reason:
      'Lue projektin tehtävien metatiedot ulkoisen seurantajärjestelmän liittämiseksi.',
    perm_sessions_read_reason:
      'Tarjoa välimuistissa olevat ulkoiset tehtävät projektin agentti-istunnoille.',
    perm_connections_use_reason:
      'Lue ulkoisia tikettejä käyttäjän valitseman seurantayhteyden kautta.',
    perm_network_connect_reason:
      'Kutsu sallittujen seurantaisäntien virallisia API-rajapintoja (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Seurantajärjestelmä',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'GitHub-tietovarasto (owner/repo)',
    'setting_gitlab-project_label': 'GitLab-projekti (host/group/project)',
    'setting_gitea-repo_label': 'Gitea-tietovarasto (host/owner/repo)',
    'setting_linear-team-key_label': 'Linear-tiimiavain',
    'setting_jira-base-url_label':
      'Jira-sivuston URL (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Jira-projektiavain',
    'setting_default-layout_label': 'Oletusasettelu',
    layout_list: 'Luettelo',
    layout_board: 'Kanban-taulu',
    'setting_cache-ttl-minutes_label':
      'Välimuistin voimassaoloaika (minuuttia)',
    'setting_max-pages-per-sync_label':
      'Sivujen enimmäismäärä synkronointia kohti',
    category_backlog: 'Työjono',
    category_todo: 'Tehtävä',
    category_in_progress: 'Käynnissä',
    category_in_review: 'Tarkistuksessa',
    category_done: 'Valmis',
    status_idle: 'Jouten',
    status_syncing: 'Synkronoidaan sivua {{page}}',
    status_ok: 'Synkronoitu ({{count}} tikettiä, {{pages}} sivua)',
    status_partial: 'Osittain synkronoitu ({{count}} tikettiä)',
    status_stale: 'Näytetään välimuistitiedot (vanhentunut)',
    status_error: 'Synkronointi epäonnistui',
    error_AUTH_REQUIRED: 'Yhdistä seurantajärjestelmän tili uudelleen.',
    error_HOST_NOT_GRANTED: 'Pääsyä tähän isäntään ei ole myönnetty.',
    error_RATE_LIMITED:
      'Seurantajärjestelmän pyyntöraja saavutettu. Yritä uudelleen {{seconds}} s kuluttua.',
    error_PAGINATION_LOOP:
      'Seurantajärjestelmä toisti sivutuskohdistimen. Lataus pysäytettiin.',
    error_JIRA_URL_INVALID:
      'Jira-URL-osoitteen on oltava HTTPS-muotoinen atlassian.net-osoite.',
    error_permission_denied: 'Laajennuksella ei ole lupaa käyttää tehtäviä.',
    ui_empty: 'Välimuistissa ei ole vielä ulkoisia tikettejä.',
  },
  extGitWorktrees: {
    card_name: 'Git-työpuut',
    card_summary: 'Luo ja vaihda Git-työpuita istunnosta käsin.',
    card_description:
      'Pyydä työskentelemään uudessa haarassa. Agentti luo erillisen Git-työpuun, jatkaa siellä ja voi palata alkuperäiseen työkopioon. Nykyinen työkopiosi pysyy ennallaan.',
    help_overview:
      'Laajennuksen poistaminen käytöstä poistaa työkalut. Olemassa olevat työpuut ja haarat säilyvät.',
    panel_settings: 'Git-työpuiden asetukset',
    adapter_worktree: 'Jaetun Git-työpuun suoritussovitin',
    tool_enter_title: 'Siirry Git-työpuuhun',
    tool_exit_title: 'Poistu Git-työpuusta',
    card_worktree_result: 'Git-työpuun tila',
    badge_worktree_created: 'Työpuu luotu',
    badge_worktree_entered: 'Siirrytty työpuuhun',
    label_path: 'Polku',
    label_branch: 'Haara',
    label_base_commit: 'Peruskommitti',
    perm_sessions_read_reason:
      'Lue istunnon tietovaraston juurihakemisto ja työpuun tila.',
    perm_sessions_write_reason: 'Siirrä tämä istunto työpuuhun ja takaisin.',
    perm_process_launch_reason:
      'Suorittaa Gitin koneellasi työpuiden luomiseksi ja luettelemiseksi.',
    perm_files_write_reason:
      'Kirjoittaa uuden työkopion tietovaraston hakemistoon .agents/worktrees.',
    setting_directory_label: 'Työpuukansio tietovaraston sisällä',
    'setting_name-prefix_label': 'Luotujen nimien etuliite',
    'setting_retain-on-archive_label':
      'Säilytä työpuut, kun istunto arkistoidaan',
    'setting_timeout-ms_label': 'Git-komennon aikakatkaisu (ms)',
    'setting_max-output-bytes_label': 'Git-tulosteen enimmäiskoko (tavua)',
    error_already_exists:
      'Tämän niminen haara tai kansio on jo olemassa. Valitse toinen nimi tai siirry olemassa olevaan työpuuhun.',
    error_not_found: 'Tämän nimistä työpuuta ei ole tässä tietovarastossa.',
    error_not_entered: 'Tämä istunto ei ole työpuun sisällä.',
    error_invalid_argument:
      'Työpuun nimi tai aloitusrevisio ei ole kelvollinen.',
    error_command_failed:
      'Git ilmoitti virheestä. Tähän mennessä luotu haara ja kansio säilytetään.',
    error_timeout:
      'Git ei valmistunut ajoissa. Tarkista tietovarasto ennen uutta yritystä.',
    error_executor_unavailable:
      'Tällä istunnolla ei ole yhdistettyä konetta. Liitä kone Asetuksissa käyttääksesi työpuita.',
  },
  extGithubAgent: {
    card_name: 'GitHub agenteille',
    card_summary:
      'Yhdistä sallitut tietovarastot, valitse tiketti tai pull request ja anna sen konteksti agentille.',
    card_description:
      'Näyttää sallimiesi tietovarastojen tiketit ja pull requestit. Valitse kohde kirjoituskentässä tai liitä valittu diff-katkelma agentti-istuntoon. Tietovaraston poistaminen sallituista tyhjentää sen heti hausta ja välimuistista.',
    help_overview:
      'Salli vähintään yksi tietovarasto asetuksissa. Välimuistissa olevat tiketit ja pull requestit synkronoituvat 15 minuutin välein ja pysyvät rajattuina sallittuun luetteloon.',
    listing_first_run: 'Avaa GitHub-kohteet',
    panel_items: 'GitHub',
    panel_settings: 'GitHub agenteille',
    action_attach_selection: 'Liitä diff-katkelma',
    command_pick_item: 'Valitse GitHub-tiketti tai pull request',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Luettele GitHub-tiketit ja pull requestit',
    tool_get_item_title: 'Avaa GitHub-tiketti tai pull request',
    tool_send_diff_title: 'Lähetä diff-katkelma agentille',
    perm_sessions_read_reason:
      'Lue aktiivinen agentti-istunto tikettien ja pull requestien linkittämiseksi.',
    perm_sessions_start_reason:
      'Käynnistä agenttisuoritus valitulla tiketillä, pull requestilla tai diff-katkelmalla.',
    perm_connections_use_reason:
      'Lue tikettejä ja pull requesteja linkitetyn GitHub-tilisi kautta.',
    perm_network_connect_reason:
      'Kutsu GitHub REST API -rajapintaa osoitteessa api.github.com.',
    'setting_allowed-repos_label': 'Sallitut tietovarastot',
    'setting_allowed-repos_help':
      'Eksplisiittinen luettelo owner/repo-merkinnöistä. Tyhjä luettelo ei synkronoi mitään.',
    'setting_sync-issues_label': 'Synkronoi tiketit',
    'setting_sync-pull-requests_label': 'Synkronoi pull requestit',
    'setting_max-diff-lines_label': 'Diff-katkelman rivien enimmäismäärä',
    'setting_max-diff-lines_help':
      'Yhteen liitettyyn diff-katkelmaan sisällytettävien rivien enimmäismäärä (20–500).',
    ui_empty_allowlist:
      'Yhtään tietovarastoa ei ole vielä sallittu. Lisää tietovarasto asetuksissa.',
    ui_empty_items:
      'Sallituille tietovarastoille ei ole välimuistissa tikettejä tai pull requesteja.',
    ui_revoke_repo: 'Kumoa tietovarasto',
    ui_send_to_agent: 'Lähetä agentille',
    ui_refresh: 'Päivitä',
    ui_diff_attached:
      'Liitetty {{file}}:{{start}}-{{end}} kohteesta {{repo}}#{{number}}',
    error_github_not_linked: 'Yhdistä GitHub-tilisi ensin Asetuksissa.',
    error_repository_not_allowed:
      'Tämä tietovarasto ei ole sallittujen luettelossa.',
    error_rate_limited:
      'GitHubin pyyntöraja saavutettu. Synkronointi jatkuu automaattisesti.',
    error_permission_denied: 'Laajennuksella ei ole lupaa tähän toimintoon.',
    diag_no_repos_allowed:
      'Yhtään tietovarastoa ei ole sallittu. Lisää vähintään yksi owner/repo-merkintä.',
    diag_connection_missing:
      'GitHub-yhteyttä tai verkkopääsyä ei ole myönnetty.',
  },
  extGitlabMergeRequests: {
    card_name: 'GitLab-paneeli',
    card_summary: 'Merge request -muutokset ja tarkistukset istunnon rinnalla.',
    card_description:
      'Pidä GitLab merge request keskustelusi rinnalla. Näe sen tila, putkiston työt ja muutokset nykyisessä päässä. Aloita istunto erillisessä työpuussa tehtävän eristämiseksi.',
    help_readonly:
      'Versio 1 on vain luku -tilassa. Kommentoi, hyväksy ja yhdistä GitLabissa.',
    listing_first_run: 'Avaa GitLab merge request -paneeli',
    panel_gitlab_mr: 'GitLab merge request',
    panel_settings: 'GitLab-paneelin asetukset',
    action_open_mr: 'Avaa merge request',
    action_start_worktree: 'Aloita istunto työpuussa',
    action_connect_gitlab: 'Yhdistä GitLab',
    perm_sessions_read_reason:
      'Etsii merge request -linkkejä tämän istunnon työkalutuloksista.',
    perm_network_connect_reason:
      'Lukee merge requestit, muutokset ja putkiston työt luettelemiltasi GitLab-isänniltä.',
    perm_secrets_use_reason:
      'Käyttää läpinäkymätöntä tunnistetietoviitettä GitLab-kirjautumiseen. Tunnus tallennetaan salattuna eikä sitä koskaan paljasteta.',
    setting_hosts_label: 'GitLab-isännät',
    setting_hosts_help:
      'Lisää itse isännöity isäntä nimellä, esimerkiksi gitlab.example.com.',
    'setting_timeout-ms_label': 'Pyynnön aikakatkaisu (ms)',
    'setting_max-output-bytes_label': 'Vastauksen enimmäiskoko (tavua)',
    'setting_status-batch-size_label': 'Tilakyselyn eräkoko',
    'setting_max-concurrent-requests_label':
      'Samanaikaisten pyyntöjen enimmäismäärä',
    label_ci_checks: 'CI-tarkistukset',
    label_changed_files: 'Muutetut tiedostot',
    state_no_mr_linked:
      'Tähän istuntoon ei ole vielä linkitetty GitLab merge requestia.',
    error_unauthenticated:
      'GitLab hylkäsi kirjautumisen isännälle {{host}}. Yhdistä GitLab uudelleen.',
    error_unavailable: 'GitLab osoitteessa {{host}} ei vastannut.',
    error_worktree_unavailable:
      'Worktree-palveluntarjoaja ei ole käytettävissä. Ota Git-työpuut käyttöön tai yritä uudelleen.',
    error_not_found:
      'Tätä merge requestia ei ole olemassa tai tilisi ei näe sitä.',
    error_stale: 'Merge request on muuttunut. Lataa uusi pää päivittämällä.',
    error_too_large:
      'Tämä muutosvertailu on liian suuri näytettäväksi tässä. Avaa se GitLabissa.',
    error_host_not_configured:
      '{{host}} ei ole GitLab-isäntien luettelossa. Lisää se laajennuksen asetuksissa.',
    error_host_conflict: '{{host}} on jo GitHub-integraation käytössä.',
  },
  extImBots: {
    card_name: 'Feishu-/Lark- ja QQ-botit',
    card_summary:
      'Yhdistä pikaviestibotit Rox-agentteihin. Jokainen keskustelu saa oman istuntonsa.',
    card_description:
      'Luo haluamasi määrä Feishu-, Lark- ja QQ-botteja. Jokaisella botilla on oma läpinäkymätön salaisuusviitteensä, oma pääsysääntönsä ja oma agenttinsa. Jokaisen botin jokaisella keskustelulla on erillinen historia, eikä toistuva toimitus tuota koskaan toista vastausta.',
    tool_im_reply_title: 'Lähetä botin vastaus',
    adapter_platform_title: 'Pikaviestibottien alustasovitin',
    perm_external_connect_reason:
      'Pidä yllä yhteyttä viestintäalustaan kullekin botille.',
    perm_secret_store_reason:
      'Käytä kunkin botin salaisuutta läpinäkymättömän viitteen kautta lukematta sen arvoa.',
    perm_sessions_read_reason:
      'Tarkastele kuhunkin bottikeskusteluun sidottuja istuntoja.',
    perm_sessions_start_reason:
      'Anna valitun agentin käsitellä saapuvat viestit kullekin botille.',
    setting_dedup_hours_label:
      'Tapahtumien kaksoiskappaleiden suodatuksen säilytysaika (tuntia)',
    setting_live_channels_label:
      'Ota käyttöön reaaliaikaiset Feishu-/Lark- ja QQ-kanavat',
    page_title: 'Botit',
    action_add: 'Lisää botti',
    action_check: 'Tarkista asetukset',
    action_remove: 'Poista botti',
    field_platform: 'Alusta',
    field_app_id: 'Sovellustunnus',
    field_secret: 'Sovellussalaisuus',
    field_access: 'Kuka voi keskustella botin kanssa',
    field_access_owner: 'Vain minä',
    field_access_everyone: 'Kaikki, jotka tavoittavat sen',
    field_agent: 'Agentti',
    state_running: 'Yhdistetty',
    state_stopped: 'Pysäytetty',
    state_failed: 'Yhteys epäonnistui',
    state_simulator: 'Paikallinen simulaattori',
    error_conflict: 'Botti tällä sovellustunnuksella on jo olemassa.',
    error_configuration: 'Botin asetukset ovat puutteelliset.',
    error_unavailable: 'Tämä alusta ei ole käytettävissä.',
    error_live_disabled:
      'Reaaliaikaiset kanavat ovat pois päältä. Vain paikalliset simulaattorit ovat käynnissä.',
    error_uncertain:
      'Vastausta ei ehkä toimitettu. Tarkista keskustelu ennen uudelleenlähettämistä.',
    error_permission: 'Lähettäminen on pois päältä tältä botilta.',
    help_sessions:
      'Jokaisen botin jokaisella keskustelulla on oma istuntonsa. Lähetä keskustelussa /new aloittaaksesi alusta.',
  },
  extInteractiveAnswers: {
    card_name: 'Vuorovaikutteiset vastaukset',
    card_summary: 'Kaaviot ja monivalintakysymykset agentin vastauksissa.',
    card_description:
      'Agentit vastaavat tarkistetusta näkymästä piirretyllä kaaviolla tai monivalintakysymyksellä. Valintasi palautuu agentille kerran. Jokaisella kortilla on tekstiversio myös silloin, kun tämä laajennus on pois päältä.',
    help_text_version:
      'Avaa kortin alla oleva tekstiversio lukeaksesi saman sisällön ilman korttia.',
    tool_present_title: 'Näytä vuorovaikutteinen vastaus',
    perm_sessions_read_reason: 'Lue agentti-istunto, jossa kortti sijaitsee.',
    perm_sessions_write_reason:
      'Lähetä valitsemasi vastaus takaisin agentille.',
    'setting_allow-charts_label': 'Salli kaaviot',
    'setting_allow-charts_help':
      'Kun pois päältä, agentit vastaavat tekstillä ja taulukoilla kaavioiden sijaan.',
    'setting_allow-choices_label': 'Salli monivalintakysymykset',
    'setting_allow-choices_help':
      'Kun pois päältä, agentit kysyvät tekstillä ja vastaat omassa viestissäsi.',
    error_invalid_input:
      'Tämä kortti hylättiin: sen sisältö ei ole kelvollinen.',
    error_policy_denied:
      'Tämä korttityyppi on pois päältä laajennuksen asetuksissa.',
    error_too_late: 'Agentti ei enää odota tätä vastausta.',
    error_permission_revoked:
      'Vastauksia ei voi lähettää: laajennus menetti luvan kirjoittaa istuntoihin.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'Etsi Linear-tikettejä avaimella ja avaa ne kortteina.',
    card_description:
      'Käyttää Linear-tiliäsi Linearin virallisen MCP-palvelimen kautta. Pyydä tikettiä sen avaimella ja saat kortin, jossa on sen otsikko, tila ja vastuuhenkilö. Vain luku -tilassa tässä versiossa.',
    help_overview:
      'Laajennuksen poistaminen käytöstä säilyttää Linear-yhteytesi. Katkaise se kohdassa Asetukset → Integraatiot.',
    listing_first_run: 'Avaa Linear-tiketti',
    tool_find_issue_title: 'Etsi Linear-tiketti avaimella',
    page_settings_title: 'Linear',
    action_open_issue: 'Avaa Linear-tiketti',
    action_open_in_linear: 'Avaa Linearissa',
    perm_connections_use_reason:
      'Kutsu Linearia valtuuttamasi virallisen MCP-yhteyden kautta.',
    perm_sessions_read_reason:
      'Poista välimuistissa oleva tiketin tila, kun istunto suljetaan tai päivitetään.',
    perm_network_connect_reason:
      'Muodosta yhteys Linearin isännöityyn MCP-päätepisteeseen osoitteessa mcp.linear.app.',
    setting_issue_card_fields_label: 'Tikettikortin kentät',
    setting_issue_card_fields_help:
      'Pilkuilla erotettu luettelo näytettävistä kentistä: state, assignee, priority, labels.',
    field_state: 'Tila',
    field_assignee: 'Vastuuhenkilö',
    field_priority: 'Prioriteetti',
    status_connected: 'Yhdistetty',
    error_not_connected:
      'Linear ei ole yhdistetty. Yhdistä se kohdassa Asetukset → Integraatiot.',
    error_consent_revoked: 'Pääsy Lineariin kumottiin tältä laajennukselta.',
    error_issue_not_found: 'Tilillesi ei näy tikettiä tällä avaimella.',
    error_invalid_key: 'Anna avain, kuten ENG-123.',
    error_admin_approval_required:
      'Linear-työtilasi vaatii järjestelmänvalvojan hyväksynnän tälle sovellukselle.',
    error_upstream_unavailable:
      'Linearin MCP-palvelin ei ole tällä hetkellä käytettävissä.',
  },
  extMachineFiles: {
    card_name: 'Koneen tiedostot',
    card_summary:
      'Selaa, lataa ja nimeä uudelleen tiedostoja koneella myöntämässäsi hakemistossa.',
    card_description:
      'Työskentele Rox-tietokoneen tai yhdistetyn koneen tiedostojen kanssa yhdessä myöntämässäsi hakemistossa. Lataa tiedostoja jatkettavina osina, nimeä ne uudelleen, avaa ne ja välitä tiedosto istunnon agentille.',
    help_grant:
      'Valitse yksi hakemisto. Laajennus ei voi lukea eikä muuttaa mitään sen ulkopuolelta.',
    listing_first_run: 'Avaa Koneen tiedostot',
    panel_machine_files: 'Koneen tiedostot',
    panel_session_files: 'Istunnon tiedostot',
    panel_settings: 'Koneen tiedostojen asetukset',
    action_open: 'Avaa tiedosto',
    action_rename: 'Nimeä uudelleen',
    action_send_to_agent: 'Lähetä agentille',
    action_upload: 'Lataa',
    command_open: 'Avaa Koneen tiedostot',
    adapter_files: 'Koneen tiedostojen suoritussovitin',
    perm_sessions_read_reason:
      'Tarkista, mikä istunto vastaanottaa tiedostoliitteen.',
    perm_sessions_write_reason:
      'Liitä valitsemasi tiedosto muokattavissasi olevan istunnon kehotteeseen.',
    perm_files_read_reason:
      'Luettele myönnetty hakemisto ja avaa valitsemasi tiedostot.',
    perm_files_write_reason:
      'Lataa tiedostoja, nimeä kohteita uudelleen ja luo kansioita myönnetyssä hakemistossa.',
    'setting_show-hidden_label': 'Näytä piilotiedostot',
    'setting_chunk-size-bytes_label': 'Latausosan koko',
    'setting_start-in-session-workspace_label':
      'Avaa istuntovälilehti istunnon työtilassa',
    state_empty_directory: 'Tämä hakemisto on tyhjä.',
    toast_renamed: 'Tiedosto nimettiin uudelleen.',
    toast_attached_to_agent: 'Tiedosto liitettiin agentti-istuntoon.',
    error_path_escape: 'Tämä polku on myönnetyn hakemiston ulkopuolella.',
    error_grant_revoked: 'Pääsy tähän hakemistoon kumottiin.',
    error_name_exists: 'Tämän niminen kohde on jo olemassa.',
    error_invalid_name: 'Tämä nimi ei ole sallittu.',
    error_machine_offline: 'Kone ei ole verkossa.',
    error_permission_denied: 'Tämän toiminnon suorittaminen vaatii luvan.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Liitä Notion-sivuja ja lue niiden lohkoja keskustelussa.',
    card_description:
      'Käyttää Notion-tiliäsi Notionin virallisen MCP-palvelimen kautta. Liitä sivu ja kysy sen lohkoista. Rox lukee vain liittämäsi sivut eikä tallenna sivujen sisältöä.',
    help_overview:
      'Kopioidaksesi Notion-sivuja Rox-dokumentteihin käytä Tuonti-toimintoa kohdassa Asetukset → Integraatiot.',
    listing_first_run: 'Liitä Notion-sivu',
    action_attach_page: 'Liitä Notion-sivu',
    action_open_in_notion: 'Avaa Notionissa',
    action_remove: 'Poista',
    tool_read_block_title: 'Lue Notion-lohko',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Liitetyt sivut',
    ui_no_attached_pages: 'Notion-sivuja ei ole vielä liitetty.',
    perm_connections_use_reason:
      'Kutsu Notionia valtuuttamasi virallisen MCP-yhteyden kautta.',
    perm_sessions_read_reason:
      'Poista välimuistissa olevat istuntokahvat, kun istunto suljetaan.',
    perm_network_connect_reason:
      'Muodosta yhteys Notionin isännöityyn MCP-päätepisteeseen osoitteessa mcp.notion.com.',
    setting_max_block_bytes_label: 'Lohkon enimmäiskoko (tavua)',
    setting_max_block_bytes_help:
      'Yläraja yksittäisen lohkon lukemisessa palautettavalle tekstille (1024–65536).',
    error_not_connected:
      'Notion ei ole yhdistetty. Yhdistä se kohdassa Asetukset → Integraatiot.',
    error_consent_revoked: 'Pääsy Notioniin kumottiin tältä laajennukselta.',
    error_page_not_found:
      'Tätä sivua ei löytynyt tai sitä ei ole jaettu yhteytesi kanssa.',
    error_page_not_attached: 'Liitä sivu ennen sen lukemista.',
    error_block_too_large: 'Tämä lohko on suurempi kuin sallittu raja.',
    error_upstream_unavailable:
      'Notionin MCP-palvelin ei ole tällä hetkellä käytettävissä.',
  },
  extOfficeReadonly: {
    card_name: 'Office-dokumentit (vain luku)',
    card_summary:
      'Esikatsele DOCX-, XLSX- ja PPTX-tiedostoja muuttamatta lähdetiedostoa.',
    card_description:
      'Lisää vain luku -katseluohjelman Word- (DOCX), Excel- (XLSX) ja PowerPoint- (PPTX) dokumenteille ilman muokkausta tai synkronointi-istuntoa. Lähdetiedostot pysyvät täysin muuttumattomina. Tukemattomat alustat avaavat PDF- tai latausvaratilan.',
    help_overview:
      'Vain luku -tila ei koskaan kirjoita takaisin lähdetiedostoon eikä aloita yhteismuokkausistuntoa.',
    listing_first_run:
      'Esikatsele paikallinen Office-tiedosto vain luku -tilassa',
    action_open: 'Avaa vain luku -tilassa',
    panel_viewer: 'Office vain luku -katseluohjelma',
    command_open_file: 'Tarkastele Office-tiedostoa tältä tietokoneelta',
    panel_settings: 'Office-dokumentit',
    tool_inspect_title: 'Tarkastele Office-tiedostoa vain luku -tilassa',
    perm_documents_read_reason:
      'Lue esikatselua varten avaamasi Office-dokumentin tavut.',
    perm_files_read_reason:
      'Lue käyttäjän valitsema paikallinen Office-tiedosto tuomatta tai muuttamatta sitä.',
    setting_default_open_label: 'Office-tiedostojen oletusavaustila',
    setting_fallback_label: 'Varatila tukemattomilla alustoilla',
    open_ask: 'Kysy joka kerta',
    open_readonly: 'Vain luku -esikatselu',
    open_editor: 'Täysi Rox-editori',
    fallback_pdf: 'Näytä PDF-varatila',
    fallback_download: 'Tarjoa tiedoston latausta',
    badge_readonly: 'Vain luku',
    ui_fallback_banner: 'Näytetään varatila ({{mode}}): {{reason}}',
    ui_source_hash: 'Lähteen SHA-256: {{hash}}',
    ui_no_document:
      'Valitse DOCX-, XLSX- tai PPTX-tiedosto esikatseltavaksi vain luku -tilassa.',
    error_unsupported_platform:
      'Tämä alusta ei voi suorittaa natiivia Office-katseluohjelmaa. Varatila on käytössä.',
    error_unsupported_format:
      'Vain DOCX-, XLSX- ja PPTX-tiedostot ovat tuettuja.',
    error_render_failed:
      'Katseluohjelma ei voinut hahmontaa tätä dokumenttia. Varatila on käytössä.',
    error_permission: 'Tämän tiedoston lukuoikeutta ei ole myönnetty.',
    diag_no_read_permission:
      'Kumpaakaan lupaa documents.read tai files.read ei ole myönnetty.',
  },
  extProjectMemory: {
    card_name: 'Projektin muisti',
    card_summary:
      'Säilytä pitkäaikaista projektitietoa lähteineen kaikkien projektin agenttien jaettavaksi.',
    card_description:
      'Agentit tallentavat faktoja, päätöksiä ja toimintatapoja nykyisen projektin muistiin. Jokainen merkintä säilyttää lähteensä ja tekijänsä. Kaikki saman projektin agentit voivat hakea sen; muut projektit eivät koskaan näe sitä. Poistetut merkinnät suljetaan pois kaikista tulevista hauista.',
    help_overview:
      'Pyydä agenttia muistamaan jokin asia tai käytä viestissä toimintoa Muista projektissa. Muisti on eristetty tiukasti projektikohtaisesti.',
    listing_first_run: 'Avaa projektin muisti',
    panel_memory: 'Projektin muisti',
    panel_settings: 'Projektin muisti',
    action_remember: 'Muista projektissa',
    tool_search_title: 'Hae projektin muistista',
    tool_add_title: 'Tallenna projektin muistiin',
    tool_get_title: 'Lue projektin muistimerkintä',
    tool_forget_title: 'Poista projektin muistimerkintä',
    perm_sessions_read_reason:
      'Selvitä nykyisen istunnon projekti ja liitä projektin muistiluettelo.',
    perm_documents_read_reason:
      'Lue projektin metatiedot muistin näyttämiseksi projektin sisällä.',
    perm_messages_read_reason:
      'Tallenna valitun viestin viite merkinnän lähteeksi.',
    'setting_inject-catalog_label': 'Lisää muistiyhteenveto agentin ohjeisiin',
    'setting_catalog-max-chars_label':
      'Luetteloyhteenvedon enimmäispituus (merkkiä)',
    'setting_catalog-max-chars_help':
      'Agentin ohjeisiin lisättävien merkkien enimmäismäärä (500–3900).',
    'setting_agents-may-write_label': 'Agentit saavat tallentaa merkintöjä',
    'setting_max-results_label': 'Hakutulosten oletusraja',
    'setting_max-results_help':
      'Oletusarvoisesti palautettavien merkintöjen enimmäismäärä hakukutsua kohti (5–100).',
    kind_fact: 'Fakta',
    kind_preference: 'Mieltymys',
    kind_decision: 'Päätös',
    kind_procedure: 'Toimintatapa',
    kind_episode: 'Tapahtuma',
    kind_reference: 'Viite',
    ui_empty: 'Projektin muistimerkintöjä ei vielä ole.',
    ui_open_project_first: 'Avaa projekti nähdäksesi sen muistin.',
    ui_delete_record: 'Poista merkintä',
    ui_source_label: 'Lähde: {{source}}',
    error_project_context_required:
      'Avaa projekti käyttääksesi projektin muistia.',
    error_name_exists: 'Tämän niminen merkintä on jo olemassa projektissa.',
    error_not_found_in_scope: 'Muistimerkintää ei löytynyt tästä projektista.',
    error_secret_detected:
      'Teksti vaikuttaa salaisuudelta. Mitään ei tallennettu.',
    error_unsafe_content:
      'Teksti vaikuttaa kehoteinjektiolta. Mitään ei tallennettu.',
    error_version_conflict:
      'Merkintä muuttui samanaikaisesti. Lue se uudelleen ja yritä uudelleen.',
    error_permission_denied: 'Laajennuksella ei ole lupaa tähän toimintoon.',
  },
  extProviderLimits: {
    card_name: 'Palveluntarjoajien rajat',
    card_summary:
      'Jäljellä oleva kiintiö, lähde ja nollausaika palveluntarjoajittain.',
    card_description:
      'Näyttää kunkin yhdistetyn palveluntarjoajan kiintiön rinnakkain tiiviissä palkissa jäljellä olevan prosenttiosuuden, lukemalähteen ja nollausajan kanssa. Kun palveluntarjoajalta ei ole lukemaa, näytetään tuntematon arvo ja viimeisin päivitysaika nollan keksimisen sijaan.',
    help_overview:
      'Palveluntarjoaja näyttää arvon Tuntematon, kunnes lukema vastaanotetaan. API-tunnistetietoihin viitataan vain läpinäkymättömällä isännän salaisuusviitteellä.',
    listing_first_run: 'Avaa palveluntarjoajien rajapalkki',
    panel_limits: 'Palveluntarjoajien rajat',
    panel_settings: 'Palveluntarjoajien rajat',
    command_refresh: 'Päivitä palveluntarjoajien rajat',
    perm_connections_use_reason:
      'Luettele yhdistetyt palveluntarjoajat ja lue niiden kiintiötilannevedokset.',
    perm_network_connect_reason:
      'Lue DeepSeek-tilin saldo osoitteesta api.deepseek.com.',
    perm_secrets_use_reason:
      'Valtuuta saldopyyntö isännän käyttämällä läpinäkymättömällä salaisuusviitteellä. Laajennus ei koskaan näe salaisuutta.',
    setting_compact_window_label: 'Aikaväli tiiviissä näkymässä',
    setting_warn_at_label: 'Varoituskynnys (%)',
    setting_deepseek_ref_label: 'DeepSeek-salaisuusviite',
    setting_deepseek_ref_help:
      "Roxin hallinnoima läpinäkymätön salaisuusviitetunnus; raa'at avaimet hylätään.",
    setting_deepseek_budget_label: 'DeepSeek-latausbudjetti (USD)',
    window_weekly: 'Viikoittainen',
    window_five_hour: 'Viisi tuntia',
    value_unknown: 'Tuntematon',
    value_left: '{{percent}} % jäljellä',
    value_resets: 'Nollautuu {{time}}',
    value_last_update: 'Viimeksi päivitetty: {{time}}',
    value_never: 'ei koskaan',
    value_source: 'Lähde: {{source}}',
    level_normal: 'Normaali',
    level_warn: 'Varoitus',
    level_critical: 'Kriittinen',
    level_unknown: 'Tuntematon',
    error_key_rejected: 'Palveluntarjoaja hylkäsi tunnistetiedon.',
    error_no_permission:
      'Verkko- tai salaisuuspääsyä tälle palveluntarjoajalle ei ole myönnetty.',
    error_unreachable:
      'Palveluntarjoaja ei vastannut. Näytetään viimeisin tunnettu lukema.',
    diag_no_permissions: 'Palveluntarjoajien lukulupia ei ole myönnetty.',
    diag_raw_secret_rejected:
      'Määritetty viite näyttää raakalta API-avaimelta läpinäkymättömän salaisuusviitteen sijaan.',
    ui_refresh_done: 'Palveluntarjoajien rajat päivitetty',
    ui_no_providers: 'Yhdistettyjä palveluntarjoajia ei ole määritetty',
  },
  extRalphLoops: {
    card_name: 'Ralph-silmukat',
    card_summary: 'Uusi aliagentti jokaiselle kierrokselle.',
    card_description:
      'Pyydä Ralph-silmukkaa tavoitteella. Rox käynnistää kullekin kierrokselle uuden agentin, jolla on vain tavoite ja edellinen rajattu raportti. Silmukka päättyy valmistumiseen, esteeseen, kierrosrajaan tai ennenaikaiseen pysäytykseen.',
    help_overview:
      'Valmistuminen perustuu työntekijän raporttiin. Jokainen kierros käynnistää eristetyn agentti-istunnon ja kuluttaa kokonaiskierrosbudjettia.',
    listing_task: 'Suorita uuden agentin Ralph-kierroksia',
    listing_example:
      'Suorita kaksi erillistä kierrosta omilla aliagentti-istunnoilla, kokonaisbudjetin valvonnalla ja ennenaikaisella pysäytyksellä.',
    listing_cap_fresh_agent:
      'Uusi eristetty aliagentti-istunto jokaisella kierroksella',
    listing_cap_budget: 'Kokonaiskierroskatto ja rajatut luovutusraportit',
    listing_cap_stop:
      'Ennenaikainen pysäytys keskeyttää aktiivisen kierroksen ja estää uudet kierrokset',
    listing_first_run: 'Pysäytä aktiivinen Ralph-silmukka',
    kw_ralph: 'ralph',
    kw_loop: 'silmukka',
    kw_iteration: 'kierros',
    kw_stop: 'pysäytä',
    tool_ralph_title: 'Suorita Ralph-silmukka',
    tool_ralph_report_title: 'Lähetä Ralph-kierrosraportti',
    command_stop_ralph: 'Pysäytä Ralph-silmukka',
    panel_settings: 'Ralph-silmukat',
    perm_sessions_read_reason:
      'Lue kutsuvan istunnon tiedot ja kierrosraportit.',
    perm_sessions_start_reason:
      'Käynnistä yksi uusi agentti-istunto kierrosta kohti määritettyyn rajaan asti.',
    perm_sessions_write_reason:
      'Pysäytä tämän silmukan käynnistämät aktiiviset kierrosistunnot.',
    perm_agents_delegate_reason:
      'Delegoi eristettyjä iteraatiokierroksia nykyisestä istunnosta.',
    'setting_max-rounds_label': 'Kierrosraja',
    'setting_max-rounds_help':
      'Oletuskierrosmäärä ja enimmäiskatto, jota yksittäinen pyyntö voi pyytää (1–256).',
    'setting_max-handoff-chars_label':
      'Luovutusraportin enimmäispituus (merkkiä)',
    'setting_max-handoff-chars_help':
      'Suurin jäsennelty raportti, joka välitetään peräkkäisten kierrosten välillä.',
    'setting_max-result-chars_label': 'Lopputuloksen enimmäispituus (merkkiä)',
    'setting_max-result-chars_help':
      'Yläraja lopulliselle serialisoidulle Ralph-tulokselle.',
    'setting_agent-id_label': 'Kierroksen agentti',
    'setting_agent-id_help':
      'Jätä tyhjäksi käyttääksesi kutsuvan istunnon agenttia.',
    ui_status_running: 'Käynnissä (kierros {{rounds}})',
    ui_status_complete: 'Valmis (kierrokset: {{rounds}})',
    ui_status_blocked: 'Estetty (kierrokset: {{rounds}})',
    'ui_status_budget-limited': 'Kierrosraja saavutettu: {{rounds}}',
    ui_status_aborted: 'Pysäytetty kierroksella {{rounds}}',
    'ui_status_round-failed': 'Kierros {{rounds}} epäonnistui ilman raporttia',
    ui_agents_started: 'Uusia istuntoja käynnistetty: {{count}}',
    ui_stop: 'Pysäytä',
    ui_stop_requested: 'Aktiivisen Ralph-silmukan pysäytystä pyydettiin.',
    ui_no_active_run: 'Ei aktiivista Ralph-silmukkaa pysäytettäväksi.',
    aria_ralph_card: 'Ralph-silmukan suoritustila',
    aria_stop_ralph: 'Pysäytä tämä Ralph-silmukka',
    aria_settings_page: 'Ralph-silmukoiden asetukset',
    diag_sessions_read_missing: 'Lupa sessions.read on kumottu.',
    diag_sessions_start_missing: 'Lupa sessions.start on kumottu.',
    diag_sessions_write_missing: 'Lupa sessions.write on kumottu.',
    diag_max_rounds_invalid:
      'Kierrosrajan on oltava kokonaisluku väliltä 1–256.',
    error_round_failed: 'Kierros {{round}} päättyi ilman raporttia.',
    error_invalid_result: 'Kierros palautti raportin, joka ei vastaa skeemaa.',
    error_args_invalid:
      'Tavoite on tyhjä tai kierrosraja ei ole välillä 1..{{max}}.',
    error_aborted: 'Ralph-silmukka pysäytettiin.',
  },
  extReadAloud: {
    card_name: 'Lue ääneen',
    card_summary:
      'Kuuntele yksittäinen avustajan vastaus ja pysäytä toisto milloin tahansa.',
    card_description:
      'Lisää Lue ääneen- ja Lopeta lukeminen -säätimet valmiille avustajan vastauksille. Vain yhden valitun vastauksen näkyvä teksti lähetetään syntetisaattorille — viereisiä viestejä, koodilohkoja, taulukoita, työkalukutsuja, päättelyä ja piilotettuja kenttiä ei koskaan lähetetä.',
    help_overview:
      'Laitteen äänet pitävät puhesynteesin koneellasi. Roxin pilviäänet vaativat erillisen luvan.',
    listing_first_run: 'Pysäytä nykyinen ääneenluku',
    action_read: 'Lue ääneen',
    action_stop: 'Lopeta lukeminen',
    panel_settings: 'Lue ääneen',
    tool_plan_title: 'Suunnittele puheosiot yhdelle viestille',
    perm_messages_read_reason:
      'Lue valitsemasi yksittäisen avustajan vastauksen näkyvä teksti.',
    perm_connections_use_reason:
      'Syntetisoi puhe Roxin pilviäänillä, kun ne ovat käytössä.',
    setting_synthesizer_label: 'Äänilähde',
    setting_voice_label: 'Ääni',
    setting_segment_seconds_label: 'Osion tavoitepituus (sekuntia)',
    synth_device: 'Tämä laite',
    synth_cloud: 'Rox-pilvi',
    error_permission:
      'Lukeminen on pois päältä. Salli pääsy valittuun vastaukseen.',
    error_unavailable: 'Tällä laitteella ei ole käytettävissä puheääntä.',
    error_synthesis:
      'Puhesynteesi epäonnistui. Yritä uudelleen napsauttamalla.',
    diag_missing_message_read:
      'Lupaa messages.read ei ole myönnetty; Lue ääneen ei voi lukea vastauksia.',
    ui_stopped: 'Ääneenluku pysäytetty',
    ui_started: 'Luetaan vastausta ääneen',
  },
  extRussianGlossary: {
    card_name: 'Venäjänkieliset selitykset',
    card_summary:
      'Paikallinen venäjän sanasto kolmannen osapuolen laajennusten komennoille ja vihjeille alkuperäisen ja venäjänkielisen muodon vertailulla.',
    card_description:
      'Näyttää paikallisen venäjänkielisen selityksen alkuperäisen englanninkielisen tekstin rinnalla kolmannen osapuolen laajennusten kuvauksille, komennoille ja vihjeille. Komennot, liput, polut ja tuotenimet pysyvät muuttumattomina. Roxin sisäänrakennettu venäjän kieli ei riipu tästä laajennuksesta, eikä lokeja, kenttiä, viestejä tai koodia koskaan lähetetä kääntäjälle.',
    help_overview:
      'Tämä laajennus ei vaadi lainkaan verkkolupia. Kaikki sanastohaut pysyvät paikallisina profiilissasi.',
    listing_first_run: 'Avaa Venäjän sanasto',
    panel_glossary: 'Venäjänkieliset selitykset',
    panel_settings: 'Venäjänkieliset selitykset',
    command_lookup: 'Hae venäjänkielinen selitys',
    tool_glossary_lookup_title: 'Hae venäjän sanastomerkintä',
    setting_enabled_label:
      'Näytä venäjänkieliset selitykset kolmannen osapuolen korteissa',
    'setting_show-original-first_label':
      'Näytä alkuperäinen teksti ennen venäjänkielistä muotoa',
    setting_preserve_label: 'Lisänimet, jotka pidetään muuttumattomina',
    setting_preserve_help:
      'Yksi tunniste tai tuotenimi riviä kohden (enintään 2 000 merkkiä).',
    ui_original_label: 'Alkuperäinen',
    ui_russian_label: 'Venäjänkielinen selitys',
    ui_no_translation: 'Paikallista venäjänkielistä selitystä ei vielä ole',
    ui_privacy_note:
      'Vain paikallinen sanasto: ei verkkopääsyä; lokit, kentät, viestit ja koodi on suljettu pois.',
    error_not_eligible:
      'Poissuljettu lähde: lokeja, lomakekenttiä, keskusteluviestejä ja koodia ei koskaan käännetä.',
    error_fragment_lost:
      'Venäjänkielinen muoto jätti pois suojatun komennon tai nimen ja hylättiin.',
    error_entry_too_long: 'Sanastoteksti on rajoitettu 2 400 merkkiin.',
    diag_disabled_by_setting:
      'Venäjänkieliset selitykset on keskeytetty laajennuksen asetuksissa.',
  },
  extSessionCollab: {
    card_name: 'Jaetut istunnot',
    card_summary:
      'Vain luku -, rajoitettu kirjoitus- ja haarautusjako agentti-istunnoille.',
    card_description:
      'Jaa agentti-istunto tiimikaverin kanssa vain luku -oikeudella tai rajoitetulla kirjoitusoikeudella ja määritä erikseen, saako hän luoda oman kopionsa. Pääsyn kumoaminen sulkee hänen virtansa ja estää uudelleenyhdistämisen heti.',
    help_overview:
      'Avaa ”Tee yhteistyötä” omistamassasi istunnossa hallitaksesi katsojatasoja, kopiointioikeutta ja valvontalokia. Laajennuksen poistaminen käytöstä poistaa yhteistyösäätimet, mutta säilyttää perusjaot ja olemassa olevat kopiot.',
    listing_first_run: 'Luo oma kopio jaetusta istunnosta',
    action_collaborate: 'Tee yhteistyötä',
    panel_collab: 'Istunnon yhteistyö',
    panel_settings: 'Jaetut istunnot',
    command_fork_session: 'Luo oma kopio (haaroita istunto)',
    keyword_fork: 'haaroita',
    keyword_share: 'jaa',
    tool_collab_status_title: 'Tarkista yhteistyön tila',
    perm_sessions_read_reason:
      'Lue istunto ja luettele, keillä on siihen pääsy.',
    perm_sessions_write_reason:
      'Päivitä jakotasoja, kumoa pääsy tai lähetä rajoitetun kirjoituksen kehotteita.',
    perm_sessions_start_reason:
      'Luo oma kopio jaetusta istunnosta, kun haarautus on sallittu.',
    'setting_default-tier_label': 'Oletuspääsytaso',
    'setting_default-tier_help': 'Alkuperäinen pääsytaso istuntoa jaettaessa.',
    'setting_allow-fork-by-default_label': 'Salli kopion luominen oletuksena',
    'setting_allow-fork-by-default_help':
      'Saavatko tiimikaverit oletuksena haaroittaa valmiin historian uusissa jaoissa.',
    'setting_share-ttl-hours_label': 'Jaon oletusvoimassaoloaika (tuntia)',
    'setting_share-ttl-hours_help':
      'Tuntimäärä, jonka jälkeen jako vanhenee automaattisesti (0 = ei vanhene, enintään 720).',
    'setting_max-active-shares_label':
      'Aktiivisten jakojen enimmäismäärä istuntoa kohti',
    'setting_max-active-shares_help':
      'Aktiivisten osallistujien yläraja istuntoa kohti, 1–100.',
    tier_view: 'Vain luku',
    tier_write: 'Rajoitettu kirjoitus',
    switch_fork: 'Salli kopion luominen',
    action_grant: 'Jaa pääsy',
    action_fork: 'Luo oma kopio',
    action_revoke: 'Kumoa pääsy',
    ui_user_placeholder: 'Osallistujan käyttäjätunnus…',
    ui_user_aria: 'Osallistujan käyttäjätunnus',
    ui_shares_heading: 'Aktiiviset osallistujat',
    ui_no_shares: 'Tällä istunnolla ei ole aktiivisia jakoja.',
    ui_audit_heading: 'Pääsyn valvontaloki',
    ui_no_audit: 'Valvontatapahtumia ei ole vielä kirjattu.',
    ui_open_session_first: 'Avaa agentti-istunto yhteistyön hallintaa varten.',
    ui_fork_allowed_badge: 'Haarautus sallittu',
    ui_fork_blocked_badge: 'Haarautus estetty',
    ui_diag_ok: 'Jaetut istunnot toimii normaalisti.',
    error_write_refused: 'Tämä jako on vain luku -tilassa.',
    error_fork_refused: 'Omistaja ei sallinut kopioiden luomista.',
    error_revoked: 'Pääsy tähän istuntoon kumottiin.',
    error_expired: 'Tämä jako on vanhentunut.',
    error_permission_denied: 'Yhteistyöhön tarvittavat istuntoluvat puuttuvat.',
    error_invalid_settings:
      'Yhteistyöasetukset ovat sallittujen rajojen ulkopuolella.',
  },
  extSessionEnvironment: {
    card_name: 'Istuntoympäristö',
    card_summary:
      'Suorita istunnon työkalukutsut sallitulla SSH-isännällä valitussa hakemistossa.',
    card_description:
      'Lisää agentti-istuntoihin SSH-isännän ja työhakemiston valitsimen. Isäntäaliakset on lisättävä erikseen sallittujen luetteloon ja niiden SSH-avaimet kiinnitettävä. Yhteyden katketessa työkalukutsut epäonnistuvat hallitusti eikä suoritus koskaan palaa paikalliseksi.',
    help_overview:
      'Lisää SSH-isäntäaliakset ja SHA256-sormenjäljet asetuksiin. Jos SSH-yhteys katkeaa, istunto pysyy sidottuna kyseiseen isäntään ja estää suorituksen, kunnes yhteys palautetaan tai poistat sidoksen.',
    listing_first_run: 'Tarkastele istuntoympäristön paneelia',
    adapter_ssh_env: 'SSH-istuntoympäristön suorittaja',
    action_choose_env: 'Valitse SSH-ympäristö',
    panel_environment: 'Istuntoympäristö',
    panel_settings: 'SSH-isännät',
    perm_sessions_read_reason:
      'Lue aktiivinen agentti-istunto ja sen ympäristövalinta.',
    perm_sessions_write_reason:
      'Tallenna valittu SSH-isäntä ja hakemisto istuntoon.',
    perm_process_launch_reason:
      'Käynnistä paikallinen OpenSSH-asiakasohjelma yhdistetyllä työpöytäkoneella.',
    perm_network_connect_reason: 'Avaa SSH-yhteys vain sallittuihin isäntiin.',
    perm_files_read_reason: 'Lue isäntäaliakset SSH-asetuksistasi pyynnöstä.',
    setting_hosts_label: 'Sallitut SSH-isäntäaliakset',
    setting_hosts_help:
      'Pilkuilla erotetut valittavissa olevat SSH-aliakset. Tyhjä tarkoittaa, ettei yhtään ole sallittu.',
    setting_host_keys_label: 'Kiinnitetyt SSH-isäntäavaimet',
    setting_host_keys_help:
      'Puolipisteillä erotetut host=SHA256:... -merkinnät.',
    setting_connect_timeout_label: 'Yhteyden aikakatkaisu (ms)',
    label_local_machine: 'Paikallinen kone',
    ui_host: 'Isäntä: {{host}}',
    ui_cwd: 'Hakemisto: {{cwd}}',
    ui_status_connected: 'Yhdistetty',
    ui_status_disconnected: 'Yhteys katkennut (ei paikallista varasuoritusta)',
    ui_status_revoked: 'Käyttöoikeus kumottu',
    error_unreachable:
      'Isäntään {{host}} ei saada yhteyttä. Mitään ei suoritettu paikallisesti.',
    error_host_key:
      'Isännän {{host}} SSH-avain on tuntematon tai muuttunut. Varmista sormenjälki ensin.',
    error_not_directory: 'Isännällä {{host}} ei ole tällaista hakemistoa.',
    error_unknown_host: 'Isäntä {{host}} ei ole sallittujen luettelossa.',
    diag_no_hosts: 'SSH-isäntiä ei ole vielä lisätty sallittujen luetteloon.',
    diag_missing_ssh_perms:
      'SSH-suorituslupia (process.launch / network.connect) ei ole myönnetty.',
    ui_selected_toast: 'Istuntoympäristö päivitetty',
  },
  extSessionHandoff: {
    card_name: 'Istunnon luovutus',
    card_summary:
      'Välitä valittu osa istunnosta toiselle agentille tai koneelle linkillä alkuperäiseen.',
    card_description:
      'Jatka työtä uudessa istunnossa toisella palveluntarjoajalla tai koneella. Valitse vuorojen väli, tarkista mitä sisällytetään ja mitä jätetään pois, ja vahvista. Uudelleentoisto ei luo kaksoiskappaleita, ja tunnistetiedot tai luvattomat tiedostot jätetään aina pois.',
    help_overview:
      'Esikatselu näyttää jokaisen pois jätetyn tunnistetiedon ja saavuttamattoman liitteen ennen kuin vahvistat siirron.',
    listing_first_run: 'Aloita istunnon luovutus',
    panel_handoff: 'Luovuta',
    panel_settings: 'Istunnon luovutus',
    action_handoff_up_to_here: 'Luovuta tähän asti',
    command_start_handoff: 'Luovuta istunnon osuus',
    keyword_handoff: 'luovutus',
    keyword_transfer: 'siirto',
    tool_preview_title: 'Esikatsele istunnon luovutus',
    tool_start_title: 'Aloita vahvistettu istunnon luovutus',
    perm_sessions_read_reason:
      'Lue lähdeistunnon valittu vuoroväli luovutusdokumentin muodostamiseksi.',
    perm_sessions_start_reason:
      'Avaa vastaanottava istunto valitulla agentilla tai koneella.',
    perm_files_read_reason:
      'Liitä valitulta väliltä tiedostot, joiden avaamiseen sinulla on oikeus.',
    'setting_default-target-agent_label': 'Oletuskohdeagentti',
    'setting_include-tool-output_label':
      'Sisällytä työkalutulosteet luovutusdokumenttiin',
    'setting_max-document-chars_label':
      'Luovutusdokumentin enimmäiskoko (merkkiä)',
    'setting_require-explicit-confirmation_label':
      'Vaadi nimenomainen vahvistus ennen kohdeistunnon luomista',
    preview_title: 'Tarkista luovutus',
    preview_excluded: 'Jätetty pois',
    preview_confirm: 'Vahvista luovutus',
    status_created: 'Luovutettu',
    status_picked_up: 'Otettu vastaan',
    status_failed: 'Ei otettu vastaan',
    card_from: 'Jatkettu istunnosta {{session}}',
    card_to: 'Jatkettu istunnossa {{session}}',
    excluded_credential: 'Vaikuttaa tunnistetiedolta',
    excluded_no_access: 'Ei pääsyä tähän tiedostoon',
    excluded_too_large: 'Lyhennetty dokumentin kokorajaan sopivaksi',
    error_confirmation_required:
      'Luovutus vaatii käyttäjän nimenomaisen vahvistuksen.',
    error_permission_denied: 'Laajennuksella ei ole lupaa tähän luovutukseen.',
  },
  extSessionResume: {
    card_name: 'Istunnon jatkaminen',
    card_summary: 'Jatkaa vuoroa, jonka uudelleenkäynnistys keskeytti.',
    card_description:
      'Kun uudelleenkäynnistys keskeyttää agentin kesken vuoron, Rox jatkaa kyseistä vuoroa kerran automaattisesti. Jos sama vuoro epäonnistuu toisen kerran, Rox pyytää nimenomaisen manuaalisen vahvistuksen, jotta päättymätöntä silmukkaa ei synny.',
    help_overview:
      'Automaattinen jatkaminen suoritetaan enintään kerran keskeytysketjua kohden. Toisen epäonnistumisen jälkeen valitset, mitkä istunnot jatketaan tai hylätään.',
    listing_task: 'Palauta keskeytyneet vuorot uudelleenkäynnistyksen jälkeen',
    listing_example:
      'Jatka keskeytynyttä vuoroa automaattisesti kerran ja pyydä vahvistus toisen epäonnistumisen jälkeen.',
    listing_cap_auto_once:
      'Automaattinen idempotentti palautus kerran uudelleenkäynnistyksen jälkeen',
    listing_cap_no_loop:
      'Toinen epäonnistuminen vaatii nimenomaisen manuaalisen vahvistuksen (ei päättymätöntä silmukkaa)',
    listing_cap_recovery_card:
      'Palautuskortti valittujen istuntojen jatkamiseen tai hylkäämiseen',
    listing_first_run: 'Jatka keskeytyneitä istuntoja',
    kw_resume: 'jatka',
    kw_recovery: 'palautus',
    kw_restart: 'uudelleenkäynnistys',
    tool_resume_status_title: 'Istunnon jatkamisen tila',
    panel_recovery: 'Keskeytyneet istunnot',
    panel_settings: 'Istunnon jatkaminen',
    command_continue_interrupted: 'Jatka keskeytyneitä istuntoja',
    perm_sessions_read_reason:
      'Etsi istunnot, joiden viimeisin vuoro keskeytyi uudelleenkäynnistyksen vuoksi.',
    perm_sessions_write_reason:
      'Lähetä yksi jatkokehote keskeytyneen istunnon jatkamiseksi.',
    setting_policy_label: 'Uudelleenkäynnistyksen jälkeen',
    setting_policy_help:
      'Mitä tehdään, kun istunnon vuoro keskeytyy ensimmäisen kerran.',
    setting_policy_resume: 'Jatka automaattisesti kerran',
    setting_policy_ask: 'Kysy minulta ennen jatkamista',
    setting_policy_off: 'Älä tee mitään',
    'setting_repeat-policy_label': 'Toisen epäonnistumisen jälkeen',
    'setting_repeat-policy_help':
      'Mitä tehdään, jos jatkettu vuoro keskeytyy uudelleen.',
    'setting_repeat-policy_ask': 'Vaadi nimenomainen vahvistus',
    'setting_repeat-policy_off': 'Pysäytä ja poista merkintä',
    setting_concurrency_label: 'Samanaikaiset palautukset',
    setting_concurrency_help:
      'Samanaikaisesti jatkettavien keskeytyneiden istuntojen enimmäismäärä (1–4).',
    'setting_selection-limit_label': 'Yksittäisen valinnan raja',
    'setting_selection-limit_help':
      'Palautuskortissa yksittäin lueteltavien istuntojen enimmäismäärä (1–50).',
    ui_card_title: 'Jatketaanko keskeytyneitä istuntoja?',
    ui_card_continue: 'Jatka valittuja',
    ui_card_dismiss: 'Älä jatka',
    ui_no_interrupted: 'Ei palautusta odottavia keskeytyneitä istuntoja.',
    ui_resume_confirmed: 'Valitut istunnot asetettu jonoon jatkettavaksi.',
    ui_resume_dismissed: 'Keskeytyneet istunnot ohitettiin.',
    'ui_status_awaiting-decision': 'Odottaa vahvistusta',
    ui_status_queued: 'Jonossa',
    ui_status_resuming: 'Jatketaan',
    ui_status_resumed: 'Jatkettu',
    ui_status_failed: 'Jatkaminen epäonnistui',
    aria_recovery_card: 'Istunnon palautuksen päätöskortti',
    aria_recovery_panel: 'Keskeytyneiden istuntojen sivupaneeli',
    aria_settings_page: 'Istunnon jatkamisen asetukset',
    aria_select_session: 'Valitse istunto {{title}} jatkettavaksi',
    aria_continue_selected: 'Jatka valittuja keskeytyneitä istuntoja',
    aria_dismiss_all: 'Älä jatka keskeytyneitä istuntoja',
    diag_sessions_read_missing: 'Lupa sessions.read on kumottu.',
    diag_sessions_write_missing:
      'Lupa sessions.write on kumottu; istuntoja ei voi jatkaa.',
    diag_concurrency_invalid:
      'Samanaikaisten palautusten on oltava kokonaisluku väliltä 1–4.',
    error_busy: 'Istunto on jo käynnissä.',
    error_failed: 'Jatkaminen epäonnistui: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Istuntohaku',
    card_summary:
      'Etsi aiempia agentti-istuntoja ilmaisulla oikeuksiesi puitteissa.',
    card_description:
      'Mahdollistaa sinulle ja agentille aiempien istuntojen haun ilmaisulla sekä suoran siirtymisen löytyneeseen viestiin. Tulokset ja automaattisen täydennyksen ehdotukset tulevat vain istunnoista, jotka voit jo avata.',
    help_overview:
      'Käytä hakukomentoa tai anna agentin kutsua istuntohakutyökaluja. Vieraat istunnot eivät koskaan näy tuloksissa tai ehdotuksissa, ja Roxin sisäänrakennettu haku pysyy käytettävissä, vaikka laajennus olisi pois päältä.',
    listing_first_run: 'Avaa istuntohaku',
    panel_results: 'Istuntohaku',
    panel_settings: 'Istuntohaku',
    command_open_search: 'Hae aiemmista istunnoista',
    keyword_search: 'haku',
    keyword_history: 'historia',
    tool_session_search_title: 'Hae aiemmista istunnoista',
    tool_session_event_search_title: 'Hae istunnon viesteistä',
    tool_session_event_read_title: 'Lue löytynyt viesti',
    perm_sessions_read_reason:
      'Etsi aiempia viestejä ilmaisulla istunnoista, jotka voit jo avata.',
    'setting_max-search-results_label': 'Tulosten enimmäismäärä',
    'setting_max-search-results_help':
      'Palautettavien osumien yläraja kyselyä kohti, 1–100.',
    'setting_search-timeout-ms_label': 'Haun aikakatkaisu (ms)',
    'setting_search-timeout-ms_help':
      'Hakutulosten enimmäisodotusaika, 1000–30000 ms.',
    setting_scope_label: 'Hakualue',
    setting_scope_help:
      'Rajaa osumat nykyiseen projektiin tai hae kaikista avattavistasi istunnoista.',
    setting_scope_same_project: 'Vain sama projekti',
    setting_scope_all_accessible: 'Kaikki käytettävissä olevat istunnot',
    'setting_highlight-context-lines_label': 'Kontekstirivit osuman ympärillä',
    'setting_highlight-context-lines_help':
      'Esikatseluissa näytettävien ympäröivien rivien määrä, 1–10.',
    ui_query_placeholder: 'Hae viesteistä aiemmissa istunnoissa…',
    ui_query_aria: 'Hae aiemmista istunnoista ilmaisulla',
    ui_search_button: 'Hae',
    ui_suggestions_label: 'Ehdotukset',
    ui_results_count: '{{count}} osumaa',
    ui_jump_to_message: 'Siirry viestiin',
    ui_selected_message:
      'Valittu viesti {{messageId}} istunnossa {{sessionId}}',
    ui_empty_results:
      'Mitään ei löytynyt. Tarkenna hakulauseketta tai laajenna hakualuetta.',
    ui_capped_results: 'Liikaa tuloksia. Tarkenna hakulauseketta.',
    ui_recent_queries: 'Viimeisimmät haut',
    ui_clear_recent: 'Tyhjennä viimeisimmät haut',
    ui_scope_badge: 'Alue: {{scope}}',
    ui_diag_ok: 'Istuntohaku toimii normaalisti.',
    error_not_found: 'Mitään ei löytynyt tai istunto ei ole käytettävissä.',
    error_permission_denied:
      'Aiempien istuntojen hakeminen vaatii istuntojen lukuluvan.',
    error_invalid_settings:
      'Hakuasetukset ovat sallittujen rajojen ulkopuolella.',
  },
  extSharedNotes: {
    card_name: 'Jaetut muistiinpanot',
    card_summary:
      'Muokkaa Markdown-muistiinpanoja keskusteluissa ja tarkista agentin muutokset ennen niiden käyttöönottoa.',
    card_description:
      'Lisää keskusteluihin muokattavan Markdown-muistiinpanokortin ja ehdotusten sivupaneelin. Agentit ehdottavat lohkokohtaisia muokkauksia suoran ylikirjoittamisen sijaan. Useat osallistujat voivat hyväksyä toisistaan riippumattomia ehdotuksia ja kumota viimeisimmän muokkauksen menettämättä muita.',
    help_overview:
      'Avaa muistiinpano tai pyydä agenttia ehdottamaan muutoksia. Hyväksy, hylkää, kumoa tai tee uudelleen jokainen lohkomuokkaus erikseen.',
    listing_first_run: 'Avaa jaetut muistiinpanot',
    panel_proposals: 'Muokkausehdotukset',
    panel_settings: 'Jaetut muistiinpanot',
    action_review_proposals: 'Tarkista muokkausehdotukset',
    command_open_notes: 'Avaa jaetut muistiinpanot',
    tool_notes_read_title: 'Lue jaettu muistiinpano',
    tool_notes_propose_title: 'Ehdota muistiinpanon muokkausta',
    tool_notes_resolve_title: 'Ratkaise muistiinpanoehdotus',
    perm_sessions_read_reason:
      'Lue aktiivisen istunnon konteksti muistiinpanokorttien liittämiseksi ja pääsyn tarkistamiseksi.',
    perm_messages_write_reason:
      'Lisää tai päivitä jaettu muistiinpanokortti keskustelun sisällä.',
    perm_documents_read_reason:
      'Lue Markdown-dokumentteja lohkoerojen laskemiseksi ehdotuksia varten.',
    perm_documents_write_reason:
      'Ota ehdotettu muokkaus käyttöön dokumentissa vasta hyväksyntäsi jälkeen.',
    'setting_agent-edits-require-review_label':
      'Agentin muokkaukset vaativat tarkistuksen',
    'setting_agent-edits-require-review_help':
      'Pidä agentin muutokset ehdotuksina, kunnes osallistuja hyväksyy ne.',
    'setting_autosave-delay-ms_label': 'Automaattitallennuksen viive (ms)',
    'setting_max-proposal-bytes_label': 'Ehdotuksen enimmäiskoko (tavua)',
    ui_accept: 'Hyväksy',
    ui_reject: 'Hylkää',
    ui_undo: 'Kumoa',
    ui_redo: 'Tee uudelleen',
    ui_status_pending: 'Ehdotettu',
    ui_status_accepted: 'Hyväksytty',
    ui_status_rejected: 'Hylätty',
    ui_status_undone: 'Kumottu',
    ui_empty: 'Tälle muistiinpanolle ei ole vielä muokkausehdotuksia',
    ui_resolved_by: 'Ratkaissut {{actor}}',
    error_proposal_stale:
      'Muistiinpano muuttui tämän ehdotuksen luomisen jälkeen.',
    error_proposal_not_pending: 'Tämä ehdotus ei ole enää odottamassa.',
    error_version_conflict:
      'Ehdotus muuttui. Lataa se uudelleen ennen jatkamista.',
    error_nothing_to_undo:
      'Tässä ehdotuksessa ei ole hyväksyttyä muutosta kumottavaksi.',
    error_undo_conflict:
      'Myöhempi muokkaus muutti samaa lohkoa. Valikoiva kumoaminen on estetty.',
    error_forbidden: 'Sinulla ei ole muokkausoikeutta tähän muistiinpanoon.',
    error_proposal_too_large: 'Ehdotus ylittää määritetyn kokorajan.',
    diag_missing_sessions_read:
      'Jaetut muistiinpanot vaatii sessions.read-luvan muistiinpanon kontekstin selvittämiseen.',
  },
  extSideChat: {
    card_name: 'Sivukeskustelu',
    card_summary:
      'Haaroita keskustelu nykyisen viestin kohdalta ja jatka sen rinnalla.',
    card_description:
      'Komento /side kopioi keskustelun nykyiseen viestiin saakka sivukeskusteluun pääkeskustelun rinnalle. Vastaa sivuhaarassa ja palaa milloin tahansa muuttamatta pääkeskustelua.',
    help_overview:
      'Suorita /side tai valitse viestissä ”Haaroita tästä”. Sivukeskustelu säilyttää linkin lähdeviestiin; laajennuksen poistaminen käytöstä sulkee sivuruudun, mutta jättää luodut keskustelut ennalleen.',
    listing_first_run: 'Aloita sivukeskustelu (/side)',
    command_side: 'Sivukeskustelu (/side)',
    keyword_side: 'sivu',
    keyword_branch: 'haara',
    action_branch_here: 'Haaroita tästä sivukeskusteluun',
    panel_side_pane: 'Sivukeskustelu',
    panel_side_list: 'Sivukeskustelut',
    panel_settings: 'Sivukeskustelu',
    tool_side_branch_title: 'Haaroita sivukeskusteluun',
    perm_sessions_read_reason:
      'Lue lähdekeskustelun historia haaroitusviestiin saakka.',
    perm_sessions_start_reason: 'Luo uusi omistamasi sivukeskustelu.',
    perm_sessions_write_reason:
      'Lähetä vastauksia sivukeskustelussa muuttamatta pääkeskustelua.',
    'setting_list-visible-rows_label': 'Näkyvät rivit sivuluettelossa',
    'setting_list-visible-rows_help':
      'Kuinka monta sivukeskustelua näytetään ennen vieritystä, 1–25.',
    'setting_auto-focus-side_label':
      'Kohdista sivuruutuun /side-komennon jälkeen',
    'setting_auto-focus-side_help':
      'Siirrä kohdistin automaattisesti sivukeskustelun kirjoituskenttään.',
    'setting_max-links-per-source_label':
      'Sivuhaarojen enimmäismäärä keskustelua kohti',
    'setting_max-links-per-source_help':
      'Tallennettujen sivulinkkien raja lähdekeskustelua kohti, 1–100.',
    ui_backlink:
      'Haaroitettu kohteesta {{sourceId}} viestin {{messageId}} kohdalta',
    ui_return_main: 'Palaa pääkeskusteluun',
    ui_reply_placeholder: 'Vastaa sivukeskustelussa…',
    ui_reply_aria: 'Vastausviesti sivukeskustelussa',
    ui_send_reply: 'Lähetä',
    ui_empty_list:
      'Tästä keskustelusta ei ole vielä haaroitettu sivukeskusteluja.',
    ui_open_side: 'Avaa',
    ui_no_active_side:
      'Suorita /side keskustelun viestissä avataksesi sivuhaaran.',
    ui_diag_ok: 'Sivukeskustelu toimii normaalisti.',
    error_no_turn: 'Tässä keskustelussa ei ole viestejä, joista haaroittaa.',
    error_side_source:
      'Sivukeskustelusta ei voi aloittaa toista sivukeskustelua.',
    error_subagent_source:
      'Aliagenttikeskustelusta ei voi aloittaa sivukeskustelua.',
    error_create_failed: 'Sivukeskustelua ei voitu luoda. Yritä uudelleen.',
    error_permission_denied:
      'Sivukeskusteluihin tarvittavat istuntoluvat puuttuvat.',
    error_invalid_settings:
      'Sivukeskustelun asetukset ovat sallittujen rajojen ulkopuolella.',
  },
  extSpecialists: {
    card_name: 'Asiantuntijat',
    card_summary:
      'Itsenäinen asiantuntija-avustajien luettelo eristetyillä keskusteluilla, projektirooleilla ja henkilökohtaisella muistilla.',
    card_description:
      'Luo omia asiantuntijoita toistuviin työalueisiin. Jokainen asiantuntija säilyttää eristetyt ohjeet, yksityisen muistin, linkitetyt projektit ja oman keskusteluluettelonsa. Laajennuksen poistaminen käytöstä palauttaa tavallisen Agentit-navigaation säilyttäen kaikki keskustelut ja tallennetut tiedot.',
    help_overview:
      'Asiantuntijat-laajennuksen poistaminen käytöstä palauttaa tavallisen navigaation menettämättä keskusteluja tai asiantuntijoiden muisteja. Laajennustietojen poistaminen tyhjentää tallennetut asiantuntijatiedot erikseen.',
    listing_first_run: 'Avaa Asiantuntijat',
    panel_specialists: 'Asiantuntijat',
    panel_settings: 'Asiantuntijat',
    action_assign_specialist: 'Määritä asiantuntijalle',
    command_new_specialist: 'Luo asiantuntija',
    tool_read_state_title: 'Lue asiantuntijan tila',
    tool_update_state_title: 'Päivitä asiantuntijan tila',
    perm_sessions_read_reason:
      'Luettele ja rajaa agenttikeskustelut asiantuntijakohtaisesti.',
    perm_sessions_write_reason:
      'Liitä ja arkistoi asiantuntijalle kuuluvia keskusteluja.',
    perm_sessions_start_reason:
      'Aloita uusia keskusteluja valitun asiantuntijan ohjeilla.',
    perm_profile_read_reason:
      'Pidä asiantuntijaluettelot ja muistit rajattuina aktiiviseen profiiliin.',
    'setting_auto-complete-days_label':
      'Merkitse jouten olevat asiantuntijakeskustelut valmiiksi (päivän kuluttua)',
    'setting_auto-archive-enabled_label':
      'Arkistoi valmiit keskustelut automaattisesti',
    'setting_auto-archive-days_label':
      'Arkistoi valmiit keskustelut (päivän kuluttua)',
    ui_empty: 'Tähän profiiliin ei ole vielä luotu asiantuntijoita',
    ui_projects: 'Linkitetyt projektit',
    ui_conversations: 'Keskustelut',
    error_project_already_owned:
      'Tällä projektilla on jo omistaja-asiantuntija.',
    error_state_conflict:
      'Asiantuntijan tila muuttui samanaikaisesti. Lataa uudelleen ja yritä uudelleen.',
    error_memory_full: 'Asiantuntijan muisti on rajoitettu 3 000 merkkiin.',
    error_settings_invalid_json:
      'Asiantuntijan asetusten on oltava kelvollinen JSON-objekti.',
    error_session_unbound:
      'Tätä keskustelua ei ole sidottu mihinkään asiantuntijaan.',
    diag_missing_sessions_read:
      'Asiantuntijat vaatii sessions.read-luvan asiantuntijakohtaisten keskustelujen eristämiseen.',
  },
  extSubagentClaudeCode: {
    card_name: 'Claude Code -aliagentti',
    card_summary: 'Delegoi yksi tehtävä Claude Codelle.',
    card_description:
      'Anna yksi itsenäinen tehtävä uudelle tallentamattomalle Claude Code -suoritukselle istunnon kansiossa. Delegoinnit eivät jaa historiaa eikä stderr päädy koskaan istuntoon.',
    help_overview:
      'Jokainen tehtävä suoritetaan kerran uudessa prosessissa ilman istunnon pysyvyyttä. Tehtävät eivät jaa historiaa. Ennen peruutusta muutettuja tiedostoja ei palauteta.',
    listing_task: 'Delegoi yksi tehtävä Claude Codelle',
    listing_example:
      'Suorita kaksi eristettyä Claude Code -delegointia ilman jaettua historiaa tai stderr-vuotoa.',
    listing_cap_one_shot:
      'Uusi tallentamaton prosessi jokaiselle delegoidulle tehtävälle',
    listing_cap_no_history: 'Ei jaettua historiaa eikä stderr-vuotoa',
    listing_cap_isolation:
      'Selkeä todennuksen esto; ei Rox-tunnuksia tai ylimääräistä tietojen käyttöä',
    listing_first_run: 'Peruuta aktiivinen Claude Code -delegointi',
    kw_claude: 'claude',
    kw_subagent: 'aliagentti',
    kw_delegate: 'delegoi',
    kw_cancel: 'peruuta',
    tool_subagent_claude_code_title: 'Claude Code -aliagentti',
    adapter_claude_title: 'Claude Code headless CLI -sovitin',
    command_cancel_delegation: 'Peruuta Claude Code -delegointi',
    panel_settings: 'Claude Code -aliagentti',
    perm_sessions_read_reason:
      'Tarkista pääsy kutsuvaan istuntoon ja kirjaa delegoinnin alkuperä.',
    perm_process_launch_reason:
      'Käynnistä sallittu Claude Code CLI koneellasi kutakin delegoitua tehtävää varten.',
    perm_agents_delegate_reason:
      'Delegoi yksi itsenäinen tehtävä nykyisestä agentti-istunnosta.',
    'setting_executable-path_label': 'Polku Claude Code CLI:hin',
    'setting_executable-path_help':
      'Polun on osoitettava sallittuun claude-binääriin istuntokoneella.',
    setting_model_label: 'Malli',
    setting_model_help:
      'Jätä tyhjäksi käyttääksesi Claude Coden omia malliasetuksia.',
    'setting_permission-mode_label': 'Lupatila',
    'setting_permission-mode_help':
      'Ei-vuorovaikutteinen lupatila Claude Coden päätteettömille suorituksille.',
    'setting_permission-mode_dont-ask': 'Estä kaikki, mitä ei ole jo sallittu',
    'setting_permission-mode_accept-edits':
      'Hyväksy tiedostomuokkaukset, estä muut pyynnöt',
    'setting_permission-mode_auto': 'Anna Claude Coden luokittelijan päättää',
    'setting_permission-mode_plan': 'Vain suunnittele ja palauta suunnitelma',
    'setting_permission-mode_bypass':
      'Ohita lupatarkistukset (vaatii koneen lupien ohituksen)',
    'setting_dispose-grace-ms_label': 'Sammutuksen siirtymäaika (ms)',
    'setting_dispose-grace-ms_help':
      'Odotusaika ennen peruutetun Claude Code -prosessin pakotettua lopettamista (500–30000).',
    ui_status_running: 'Käynnissä',
    ui_status_completed: 'Valmis',
    ui_status_error: 'Epäonnistui',
    ui_status_aborted: 'Peruutettu',
    ui_cancel: 'Peruuta',
    ui_cancel_requested:
      'Delegoidun Claude Code -tehtävän peruutusta pyydettiin.',
    ui_no_active_delegation:
      'Ei aktiivista Claude Code -delegointia peruutettavaksi.',
    aria_delegation_card: 'Claude Code -aliagentin delegoinnin tulos',
    aria_cancel_delegation: 'Peruuta tämä delegoitu Claude Code -tehtävä',
    aria_settings_page: 'Claude Code -aliagentin asetukset',
    diag_sessions_read_missing: 'Lupa sessions.read on kumottu.',
    diag_process_launch_missing:
      'Lupaa process.launch ei ole myönnetty tälle koneelle.',
    diag_executable_invalid:
      'Suoritettavan tiedoston polun on osoitettava sallittuun claude-CLI-työkaluun.',
    diag_grace_invalid:
      'Sammutuksen siirtymäajan on oltava välillä 500–30000 ms.',
    error_executable_missing:
      'Claude Code CLI:tä ei löytynyt polusta {{path}}.',
    error_not_signed_in:
      'Claude Codeen ei ole kirjauduttu tällä koneella. Kirjaudu sisään ja yritä uudelleen.',
    error_failed:
      'Claude Code pysähtyi ennen vastauksen antamista ({{stage}}, {{category}}).',
    error_aborted: 'Delegoitu Claude Code -tehtävä peruutettiin.',
    error_executor_unavailable: 'Tällä istunnolla ei ole yhdistettyä konetta.',
  },
  extSubagentCodex: {
    card_name: 'Codex-aliagentti',
    card_summary: 'Delegoi yksi tehtävä Codexille sen app-serverin kautta.',
    card_description:
      'Anna yksi itsenäinen tehtävä uudelle Codex-suoritukselle istunnon kansiossa. Istunto saa takaisin vain lopullisen vastauksen tai lyhyen virheilmoituksen. Codex käyttää omaa kirjautumistaan ja asetuksiaan.',
    help_overview:
      'Jokainen tehtävä suoritetaan kerran kertaluontoisessa Codex-säikeessä. Jatkokysymyksiä tai jatkamista ei ole. Peruuttaminen pysäyttää vain delegoidun tehtävän.',
    listing_task: 'Delegoi yksi tehtävä Codexille',
    listing_example:
      'Suorita rajattu tehtävä kertaluontoisessa Codex-säikeessä ja palauta vain lopullinen vastaus.',
    listing_cap_one_shot: 'Kertaluontoinen app-server-säie tehtävää kohti',
    listing_cap_cancel: 'Peruutus pysäyttää vain delegoidun suorituksen',
    listing_cap_isolation:
      'Rox-tunnuksia tai ylimääräisiä tietoja ei välitetä aliagentille',
    listing_first_run: 'Peruuta aktiivinen Codex-delegointi',
    kw_codex: 'codex',
    kw_subagent: 'aliagentti',
    kw_delegate: 'delegoi',
    kw_cancel: 'peruuta',
    tool_subagent_codex_title: 'Codex-aliagentti',
    adapter_codex_title: 'Codex CLI app-server -sovitin',
    command_cancel_delegation: 'Peruuta Codex-delegointi',
    panel_settings: 'Codex-aliagentti',
    perm_sessions_read_reason:
      'Tarkista pääsy kutsuvaan istuntoon ja kirjaa delegoinnin alkuperä.',
    perm_process_launch_reason:
      'Käynnistä sallittu Codex CLI koneellasi kutakin delegoitua tehtävää varten.',
    perm_agents_delegate_reason:
      'Delegoi yksi itsenäinen tehtävä nykyisestä agentti-istunnosta.',
    'setting_executable-path_label': 'Polku Codex CLI:hin',
    'setting_executable-path_help':
      'Polun on osoitettava sallittuun codex-binääriin istuntokoneella.',
    setting_model_label: 'Malli',
    setting_model_help:
      'Jätä tyhjäksi käyttääksesi Codexin omia malliasetuksia.',
    'setting_permission-mode_label': 'Hyväksyntätila',
    'setting_permission-mode_help':
      'Ei-vuorovaikutteinen hyväksyntäkäytäntö, joka välitetään Codexin thread/start-kutsuun.',
    'setting_permission-mode_never':
      'Älä kysy koskaan (estetyt toiminnot epäonnistuvat Codexissa)',
    'setting_permission-mode_approve': 'Anna Codexin arvioida omat pyyntönsä',
    'setting_permission-mode_bypass':
      'Ohita hyväksynnät ja hiekkalaatikko (vaatii koneen lupien ohituksen)',
    'setting_dispose-grace-ms_label': 'Sammutuksen siirtymäaika (ms)',
    'setting_dispose-grace-ms_help':
      'Odotusaika ennen peruutetun Codex-prosessin pakotettua lopettamista (500–30000).',
    ui_status_running: 'Käynnissä',
    ui_status_completed: 'Valmis',
    ui_status_error: 'Epäonnistui',
    ui_status_aborted: 'Peruutettu',
    ui_cancel: 'Peruuta',
    ui_cancel_requested: 'Delegoidun Codex-tehtävän peruutusta pyydettiin.',
    ui_no_active_delegation: 'Ei aktiivista Codex-delegointia peruutettavaksi.',
    aria_delegation_card: 'Codex-aliagentin delegoinnin tulos',
    aria_cancel_delegation: 'Peruuta tämä delegoitu Codex-tehtävä',
    aria_settings_page: 'Codex-aliagentin asetukset',
    diag_sessions_read_missing: 'Lupa sessions.read on kumottu.',
    diag_process_launch_missing:
      'Lupaa process.launch ei ole myönnetty tälle koneelle.',
    diag_executable_invalid:
      'Suoritettavan tiedoston polun on osoitettava sallittuun codex-CLI-työkaluun.',
    diag_grace_invalid:
      'Sammutuksen siirtymäajan on oltava välillä 500–30000 ms.',
    error_executable_missing: 'Codex CLI:tä ei löytynyt polusta {{path}}.',
    error_not_signed_in:
      'Codexiin ei ole kirjauduttu tällä koneella. Suorita codex login ja yritä uudelleen.',
    error_failed:
      'Codex pysähtyi ennen vastauksen antamista ({{stage}}, {{category}}).',
    error_aborted: 'Delegoitu Codex-tehtävä peruutettiin.',
    error_executor_unavailable: 'Tällä istunnolla ei ole yhdistettyä konetta.',
  },
  extTeamTasks: {
    card_name: 'Tiimin tehtävät',
    card_summary:
      'Delegoi tehtävä agentille esiasetuksella ja seuraa suoritusta tehtävässä.',
    card_description:
      'Lisää Delegoi-toiminnon uudelleenkäytettävillä esiasetuksilla, linkitettyjen agenttisuoritusten paneelin jokaiseen tehtävään sekä toiminnon, joka avaa suorituksen tuloksen tehtävän rinnalle. Yksi delegointi käynnistää yhden suorituksen.',
    listing_task: 'Delegoi tehtäviä agenteille',
    listing_first_run: 'Delegoi nykyinen tehtävä',
    action_delegate_task: 'Delegoi agentille',
    action_attach_to_task: 'Liitä avoimeen tehtävään',
    action_open_result_beside: 'Avaa tulos rinnalle',
    action_detach: 'Irrota',
    panel_task_runs: 'Agenttisuoritukset',
    panel_empty: 'Tällä tehtävällä ei ole vielä agenttisuorituksia.',
    panel_presets: 'Delegointiesiasetukset',
    presets_empty: 'Ei vielä esiasetuksia.',
    command_delegate_current_task: 'Delegoi nykyinen tehtävä agentille',
    setting_delegation_presets_label: 'Delegointiesiasetukset',
    setting_delegation_presets_help:
      'Jokainen esiasetus nimeää agenttitiimiläisen ja valinnaiset ohjeet. Delegoi käyttää ensimmäistä esiasetusta.',
    setting_advance_status_label:
      'Siirrä tehtävä Käynnissä-tilaan delegoitaessa',
    perm_tasks_read_reason:
      'Näytä tehtävä ja siihen linkitetyt agenttisuoritukset.',
    perm_tasks_write_reason:
      'Muuta tehtävän tilaa ja linkitä suorituksia tehtävään.',
    perm_sessions_read_reason: 'Näytä reaaliaikainen suoritustila tehtävässä.',
    perm_sessions_start_reason:
      'Käynnistä yksi agenttisuoritus delegoidulle tehtävälle.',
    status_starting: 'Käynnistetään',
    status_working: 'Työn alla',
    status_idle: 'Jouten',
    status_completed: 'Valmis',
    status_failed: 'Epäonnistui',
    toast_delegated: 'Delegoitu esiasetuksella {{preset}}',
    toast_attached: 'Istunto liitetty tehtävään',
    error_preset_not_found: 'Luo ensin delegointiesiasetus asetuksissa.',
    error_no_current_task: 'Avaa ensin tehtävä.',
    error_session_not_attached:
      'Tällä tehtävällä ei ole vielä agenttisuoritusta.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Lue Tencent Docs -dokumentteja ja -taulukoita Roxissa virallisen MCP-palvelimen kautta.',
    card_description:
      'Yhdistä Tencent Docs -tilisi. Agentti lukee dokumentit ja taulukot, jotka voit avata. Muokkaaminen pysyy pois päältä, kunnes vaihdat pääsytilaksi Luku ja kirjoitus.',
    listing_first_run: 'Yhdistä Tencent Docs',
    account_title: 'Tencent Docs -tili',
    tool_read_table_title: 'Lue Tencent Docs -taulukko',
    tool_call_tool_title: 'Kutsu Tencent Docs MCP -työkalua',
    action_connect: 'Yhdistä Tencent Docs',
    action_reconnect: 'Yhdistä uudelleen',
    action_sign_out: 'Kirjaudu ulos',
    action_retry: 'Yritä uudelleen',
    action_cancel: 'Peruuta',
    action_open: 'Avaa valtuutussivu',
    status_connected: 'Yhdistetty',
    status_disconnected: 'Ei yhdistetty',
    status_connecting: 'Yhdistetään',
    status_reconnect: 'Yhdistä uudelleen',
    status_unavailable: 'Ei käytettävissä',
    mode_read_only: 'Vain luku',
    mode_read_write: 'Luku ja kirjoitus',
    setting_access_mode_label: 'Pääsytila',
    setting_access_mode_help:
      'Vain luku -tila estää kaikki muokkaustyökalut ennen kuin yksikään API-kutsu lähtee Roxista.',
    perm_network_reason:
      'Muodosta yhteys viralliseen Tencent Docs MCP -palvelimeen osoitteessa docs.qq.com.',
    perm_read_reason: 'Lue dokumentteja ja taulukoita, jotka tilisi voi avata.',
    perm_connect_reason: 'Kirjaudu Tencent Docsiin Rox MCP -yhteytesi kautta.',
    error_read_only:
      'Vain luku -tila on päällä. Muokkaus pysäytettiin ennen pyyntöä Tencent Docsiin.',
    error_unknown_tool:
      'Tätä työkalua ei ole luokiteltu vain luku -työkaluksi, joten vain luku -tila estää sen.',
    error_auth_incomplete:
      'Valtuutusta ei suoritettu loppuun. Yritä uudelleen.',
    error_unavailable: 'Tencent Docsiin ei saada yhteyttä juuri nyt.',
    help_sign_out:
      'Uloskirjautuminen poistaa Roxiin tallennetun valtuutuksen. Tencent Docs ei tarjoa kumoamispäätepistettä, joten poista sovellus myös Tencent Docs -asetuksistasi.',
    help_browser: 'Viimeistele valtuutus tämän tietokoneen selaimessa.',
  },
  extThemeCheck: {
    card_name: 'Teeman tarkistus',
    card_summary:
      'Esikatsele Roxin suunnittelutokeneita, pintoja, tiloja ja WCAG-kontrastia muuttamatta pääteemaasi.',
    card_description:
      'Näyttää Roxin semanttiset tokenit, esimerkkipinnat ja vuorovaikutteiset tilat sekä kunkin parin WCAG-kontrastisuhteet. Aktiivista teema-asetustasi ei koskaan muuteta; esikatselun sulkeminen palauttaa kaikki alkuperäiset tokenit.',
    help_overview:
      'Sulje esikatselupaneeli tai poista laajennus käytöstä palauttaaksesi alkuperäisen teemasi heti.',
    listing_first_run: 'Avaa Teeman tarkistus',
    panel_theme_check: 'Teeman tarkistus',
    panel_settings: 'Teeman tarkistus',
    command_open_theme_check: 'Avaa Teeman tarkistus',
    perm_profile_read_reason:
      'Lue profiilin teemaluettelo tokeneiden esikatselua ja kontrastin laskentaa varten.',
    setting_threshold_label: 'Kontrastikynnys',
    setting_threshold_aa45: 'WCAG AA (4,5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7,0:1)',
    'setting_apply-preview-to-app_label':
      'Esikatsele koko nykyisessä ikkunassa',
    'setting_apply-preview-to-app_help':
      'Esikatsele tokeneita tilapäisesti ikkunan juuressa, kunnes paneeli suljetaan.',
    'setting_include-large-text_label':
      'Tarkista myös suuren tekstin parit (3,0:1)',
    ui_surfaces: 'Pinnat ja tilat',
    ui_token_sheet: 'Tokeneiden kontrastitaulukko',
    ui_problems: 'Kontrastiongelmat',
    ui_no_problems: 'Kaikki tarkistetut tokenparit täyttävät kynnyksen',
    ui_low_contrast: 'Matala kontrasti: {{ratio}} vaaditusta {{threshold}}',
    ui_close_preview: 'Sulje esikatselu',
    error_theme_invalid:
      'Tämä teema ei läpäissyt ThemeV3-tarkistusta eikä sitä voi esikatsella.',
    error_color_unparsed: 'Tätä väriarvoa ei voitu jäsentää.',
    error_owner_conflict:
      'Toinen esikatseluistunto hallitsee tällä hetkellä ikkunan esikatselua.',
    diag_preview_stuck:
      'Aktiivinen esikatselu oli yhä auki ja voidaan palauttaa turvallisesti.',
  },
  extVoiceInput: {
    card_name: 'Äänisyöttö',
    card_summary:
      'Sanele mihin tahansa luonnokseen paikallisella tunnistuksella tai suostumuksellasi Roxin pilvitranskriptiolla.',
    card_description:
      'Lisää palveluntarjoajan valinnan (paikallinen työpöytätunnistin tai Rox-pilven /dictation/transcribe), mikrofonivalitsimen ja äänitiedoston litteroinnin aktiiviseen luonnokseesi. Ilman lupaasi mikrofoni pysyy pois päältä eikä ääntä lähde laitteeltasi.',
    help_overview:
      'Palveluntarjoaja valitaan ennen äänityksen alkua eikä se koskaan vaihda huomaamatta pilveen, jos paikallinen tunnistus epäonnistuu.',
    listing_first_run: 'Litteroi äänitiedosto luonnokseen',
    panel_settings: 'Äänisyöttö',
    command_transcribe_file: 'Litteroi äänitiedosto luonnokseen',
    action_dictate: 'Sanele luonnokseen',
    adapter_local_recognizer: 'Paikallinen puheentunnistin',
    perm_files_read_reason:
      'Lue käyttäjän valitsema äänitiedosto litterointia varten.',
    perm_network_connect_reason:
      'Lähetä ääntä osoitteeseen /dictation/transcribe vain nimenomaisella pilvisuostumuksellasi.',
    perm_connections_use_reason:
      'Käytä suostumuksellasi Roxin pilvisanelupäätepistettä.',
    perm_profile_read_reason: 'Lue profiilin äänisyöttöasetukset.',
    setting_provider_label: 'Tunnistuspalveluntarjoaja',
    setting_language_label: 'Kieli (ISO 639-1 tai auto)',
    setting_device_label: 'Mikrofonilaite',
    setting_cloud_consent_label:
      'Salli äänen lataaminen Rox-pilveen (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Oletuksena pois päältä. Ilman suostumusta ääni ei koskaan poistu laitteeltasi.',
    provider_auto: 'Automaattinen (paikallinen ensin)',
    provider_local: 'Tällä tietokoneella',
    provider_cloud: 'Rox-pilvi',
    error_permission_microphone:
      'Mikrofonin käyttö on pois päältä. Salli se sanellaksesi.',
    error_permission_upload:
      'Äänen pilvilataus on pois päältä. Anna suostumus tai vaihda paikalliseen tunnistukseen.',
    error_recording_too_long: 'Tallenne ylittää 299 sekunnin rajan.',
    error_recording_too_large: 'Tallenne ylittää 8 MiB rajan.',
    error_model_missing: 'Paikallinen puhemalli ei ole vielä valmis.',
    diag_no_provider_ready:
      'Paikallinen malli ja suostumuksellinen pilvilataus eivät kumpikaan ole käytössä.',
    ui_transcript_inserted: 'Litterointi lisätty luonnokseen',
  },
  extWorkCost: {
    card_name: 'Työkustannus',
    card_summary: 'Vaiheen, koko istunnon ja sen alitehtävien kustannus.',
    card_description:
      'Näyttää agentti-istunnon jokaisen vaiheen kustannuksen, istunnon kokonaissumman ja kokonaissumman alitehtävineen. Jokainen luku ilmoittaa hinnastoversion ja valuutan sekä erittelee välimuistitokenit. Jaettu alitehtävä lasketaan vain kerran. Mallit, joiden hintaa ei tunneta, merkitään selkeästi hinnoittelemattomiksi.',
    help_overview:
      'Luvut perustuvat yksinomaan Roxin käyttötietoihin ja voimassa oleviin hintatietoihin. Ne eivät ole lasku.',
    listing_first_run: 'Avaa työkustannus',
    panel_cost: 'Työkustannus',
    panel_settings: 'Työkustannus',
    action_show_cost: 'Näytä työkustannus',
    tool_cost_status_title: 'Tarkastele istunnon työkustannusta',
    perm_sessions_read_reason:
      'Lue agentti-istuntosi käyttötiedot, voimassa oleva hinnastoversio ja ali-istuntolinkit.',
    perm_profile_read_reason:
      'Lue profiilin hinnoittelun metatiedot ja näyttövaluutta-asetukset.',
    'setting_show-chip_label': 'Näytä kustannusmerkki',
    'setting_chip-shows_label': 'Merkki näyttää',
    'setting_chip-shows_total_step': 'Yhteensä ja viimeisin vaihe',
    'setting_chip-shows_total': 'Vain yhteensä',
    'setting_display-currency_label': 'Näyttövaluutta',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Valuuttakurssi USD:hen (manuaalinen)',
    'setting_session-budget-usd_label': 'Istuntobudjetti (USD)',
    'setting_budget-includes-children_label':
      'Sisällytä alitehtävät budjettiin',
    'setting_budget-alerts_label': 'Budjettihälytykset 80 % ja 100 % kohdalla',
    'setting_show-cache-split_label':
      'Näytä välimuistitokenien kustannuserittely',
    label_unpriced: 'Hinta tuntematon',
    label_partial: 'Osittainen: osalla kutsuista ei ole hintaa',
    label_tariff_version: 'Hinnastoversio {{version}}',
    label_session_total: 'Istunto: {{amount}} {{currency}}',
    label_family_total: 'Alitehtävineen: {{amount}} {{currency}}',
    label_cache_split:
      'Välimuistin luku {{read}} / kirjoitus {{write}} {{currency}}',
    error_permission_denied: 'Käyttötietojen lukuoikeutta ei ole myönnetty.',
    error_pricing_unavailable:
      'Hinnastoa ei voitu lukea. Näytetään tokenit ilman kustannusta.',
  },
  extWorkProgress: {
    card_name: 'Työn edistyminen',
    card_summary: 'Tehtäväpuu ja ajastetut raportit agentin työlle.',
    card_description:
      'Näyttää, minkä parissa agentti työskentelee ja mitä se on saanut valmiiksi. Tehtäväpuu ja edistymispalkki seuraavat istuntoa. Ajastetut raportit kirjaavat, mikä muuttui kullakin jaksolla.',
    help_overview:
      'Agentti julkaisee tehtäväpuunsa työkalulla ja merkitsee tehtävät valmiiksi edetessään. Koodausagentin istuntosuunnitelma näkyy samassa puussa. Raportit ovat pois päältä, kunnes otat Raportit-osan käyttöön.',
    listing_first_run: 'Avaa edistymispaneeli',
    part_reports: 'Ajastetut raportit',
    panel_progress: 'Edistyminen',
    panel_settings: 'Työn edistyminen',
    command_open_panel: 'Avaa työn edistyminen',
    tool_progress_plan_title: 'Julkaise tehtäväpuu',
    tool_progress_update_title: 'Päivitä tehtävän tila',
    tool_progress_read_title: 'Lue tehtäväpuu',
    perm_sessions_read_reason:
      'Tarkista, että voit avata istunnon ja lukea sen suunnitelman.',
    perm_model_call_reason:
      'Kirjoita lyhyt raportti jaksoa kohti istunnon mallilla. Laskutetaan istunnon omistajalta. Käytetään vain, kun Ajastetut raportit on päällä.',
    'setting_report-intervals_label': 'Raportointivälit (minuuttia)',
    'setting_report-intervals_help':
      'Yhdestä viiteen nousevaa arvoa väliltä 15–10080.',
    'setting_max-tasks_label': 'Tehtäviä istuntoa kohti',
    'setting_max-tasks_help':
      'Tehtävien yläraja yhdessä istuntopuussa, 1–1000.',
    'setting_auto-open_label': 'Avaa paneeli, kun istunto saa tehtäväpuun',
    ui_empty: 'Tällä istunnolla ei ole vielä tehtäväpuuta',
    ui_progress: '{{done}} / {{total}} valmis',
    ui_percent: '{{percent}} %',
    ui_reports: 'Raportit',
    ui_no_reports: 'Ei raportteja vielä',
    ui_report_period: '{{level}}: {{start}}–{{end}}',
    ui_status_pending: 'Odottaa',
    ui_status_active: 'Käynnissä',
    ui_status_done: 'Valmis',
    ui_status_blocked: 'Estetty',
    ui_status_retired: 'Poistettu käytöstä',
    ui_intervals_invalid:
      'Käytä yhdestä viiteen nousevaa arvoa väliltä 15–10080',
    ui_save: 'Tallenna',
    ui_saved: 'Tallennettu',
    ui_open_session_first: 'Avaa agentti-istunto nähdäksesi sen edistymisen',
    error_not_found: 'Istuntoa ei löytynyt tai se ei ole käytettävissäsi',
    error_permission_denied: 'Laajennukselta puuttuu lupa tähän',
  },
  extWorkspaceEditor: {
    card_name: 'Työtilan editori',
    card_summary:
      'Tiedostopuu, haku, välilehdet ja turvallinen tallennus istunnon työkopiolle.',
    card_description:
      'Avaa agentti-istunnon taustalla oleva työkopio. Selaa tiedostopuuta, hae tekstiä tiedostoista, pidä tiedostoja välilehdissä ja muokkaa niitä. Tallennus tarkistaa tiedoston version ja pysähtyy, jos joku muu muutti tiedostoa.',
    help_revision: 'Jokainen tallennus vertaa tiedostoa avaamaasi versioon.',
    listing_first_run: 'Hae työtilan tiedostoista',
    panel_workspace_files: 'Työtilan tiedostot',
    panel_workspace_browser: 'Työtilan selain',
    panel_settings: 'Työtilan editorin asetukset',
    command_search_in_files: 'Hae työtilan tiedostoista',
    command_go_to_file: 'Siirry työtilan tiedostoon',
    action_open_in_editor: 'Avaa editorissa',
    action_save: 'Tallenna',
    tool_workspace_files_title: 'Työtilan tiedostot',
    adapter_workspace_files: 'Työtilan tiedostojen suoritussovitin',
    perm_sessions_read_reason: 'Tunnista aktiivinen istunto ja sen työkopio.',
    perm_files_read_reason:
      'Näytä istunnon työtilan tiedostopuu, avaa tiedostoja ja hae niiden tekstistä.',
    perm_files_write_reason:
      'Tallenna tiedosto istunnon työtilaan, kun sen versio vastaa edelleen.',
    'setting_excluded-directories_label': 'Poissuljetut hakemistot',
    'setting_show-hidden_label': 'Näytä pistetiedostot',
    label_editor_buffer: 'Tiedoston sisältö',
    state_no_open_file: 'Avaa tiedosto valitsemalla se työtilan puusta.',
    conflict_title: 'Tiedosto muuttui levyllä',
    conflict_body: 'Joku muutti tätä tiedostoa sen jälkeen, kun avasit sen.',
    conflict_reload: 'Lataa uudelleen',
    conflict_overwrite: 'Korvaa',
    error_path_escape: 'Tämä polku on työtilan ulkopuolella.',
    error_too_large: 'Yli 4 MB tiedostot avataan vain luku -tilassa.',
    error_search_truncated: 'Haku pysähtyi 2 000 osuman kohdalle.',
    error_regex_timeout:
      'Tämän mallin suoritus kesti liian kauan ja pysäytettiin.',
  },
  extensionHost: {
    off: 'Tämä laajennus on pois päältä',
    failed: 'Laajennus epäonnistui',
    textVersionShow: 'Näytä tekstiversio',
    textVersionHide: 'Piilota tekstiversio',
  },
  extensions: {
    title: 'Laajennukset',
    tabBrowse: 'Selaa',
    tabInstalled: 'Asennetut',
    tabUpdates: 'Päivitykset',
    tabProfiles: 'Profiilit',
    tabsLabel: 'Laajennusten osiot',
    back: 'Takaisin',
    searchPlaceholder: 'Hae nimellä tai tehtävällä',
    searchLabel: 'Hae laajennuksia',
    collectionsLabel: 'Kokoelmat',
    collectionAll: 'Kaikki laajennukset',
    collectionAgents: 'Työskentely agenttien kanssa',
    collectionDocsAndTasks: 'Asiakirjat ja tehtävät',
    collectionDevAndDiagnostics: 'Kehitys ja diagnostiikka',
    resultsCount: {
      one: '{{count}} laajennus',
      other: '{{count}} laajennusta',
    },
    cardActions: 'Toiminnot kohteelle {{name}}',
    stateRevoked: 'Kumottu',
    stateNoAccess: 'Ei pääsyä',
    stateUnsupported: 'Ei tuettu tällä laitteella',
    stateNotInstalled: 'Ei asennettu',
    stateFaulty: 'Ei toimi',
    stateRestartPending: 'Vaatii uudelleenkäynnistyksen',
    stateNeedsConnection: 'Vaatii yhteyden',
    stateUpdateAvailable: 'Päivitys saatavilla',
    stateInstalledOff: 'Pois päältä',
    stateActive: 'Aktiivinen',
    install: 'Asenna',
    installNamed: 'Asenna {{name}}',
    enable: 'Ota käyttöön',
    enableNamed: 'Ota käyttöön {{name}}',
    disable: 'Poista käytöstä',
    enabledToggle: '{{name}} on käytössä tässä profiilissa',
    connect: 'Yhdistä',
    connectNamed: 'Yhdistä {{name}}',
    update: 'Päivitä',
    updateNamed: 'Päivitä {{name}}',
    restart: 'Käynnistä Rox uudelleen',
    open: 'Avaa',
    openNamed: 'Avaa {{name}}',
    remove: 'Poista',
    removeNamed: 'Poista {{name}}',
    rollback: 'Palauta edellinen versio',
    rollbackTo: 'Palauta versioon {{version}}',
    recheck: 'Tarkista uudelleen',
    recheckNamed: 'Tarkista {{name}} uudelleen',
    retry: 'Yritä uudelleen',
    cancel: 'Peruuta',
    close: 'Sulje',
    requestAccess: 'Pyydä pääsyä ylläpitäjältä',
    sectionWhat: 'Mitä se tekee',
    task: 'Tehtävä, jonka se ratkaisee',
    example: 'Esimerkki',
    sectionCapabilities: 'Ominaisuudet ja alustarajoitukset',
    platformsCaption: 'Missä se toimii',
    columnPlatform: 'Alusta',
    columnSupport: 'Tuki',
    supportFull: 'Toimii täysin',
    supportPartial: 'Toimii rajoitetusti',
    supportNone: 'Ei toimi',
    platformWeb: 'Verkko',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Luvat',
    sectionSettings: 'Asetukset',
    permissionsHint:
      'Luvat antavat laajennuksen toimia sinun oikeuksillasi. Se ei koskaan saa oikeuksia, joita sinulla ei ole.',
    permissionReason: 'Syy: {{reason}}',
    permissionScope: 'Laajuus: {{scope}}',
    permissionRequired: 'Pakollinen',
    permissionOptional: 'Valinnainen',
    permissionGranted: 'Myönnetty',
    permissionNotGranted: 'Ei myönnetty',
    permissionRevoked: 'Kumottu',
    permissionDenied: 'Estetty',
    permissionPending: 'Odottaa suostumusta',
    permissionRevoke: 'Kumoa',
    permissionRevokeNamed:
      'Kumoa lupa ”{{permission}}” laajennukselta {{name}}',
    noPermissions: 'Ei vaadi lupia',
    sectionDependencies: 'Riippuvuudet ja yhteydet',
    noDependencies: 'Ei riippuvuuksia tai yhteyksiä',
    connectionRequired: '{{name}}: pakollinen yhteys',
    dependencyOptional: '{{name}} (valinnainen)',
    sectionVersions: 'Versiot ja muutokset',
    versionCurrent: 'Asennettu',
    versionRevoked: 'Kumottu',
    firstRelease: 'Ensimmäinen julkaisu',
    publishedOn: 'Julkaistu {{date}}',
    sectionSource: 'Lähde',
    publisher: 'Sovituksen julkaisija',
    publisherVerified: 'Vahvistettu julkaisija',
    origin: 'Perustuu',
    originCleanRoom: 'Kirjoitettu toiminnallisen kuvauksen perusteella',
    originOriginal: 'Kirjoitettu Roxille',
    license: 'Lisenssi',
    version: 'Versio',
    contentHash: 'Julkaisun tiiviste',
    signatureVerified: 'Allekirjoitus vahvistettu',
    signatureUnverified:
      'Allekirjoitusta ei ole vahvistettu. Asennus on estetty.',
    sectionHealth: 'Tila ja diagnostiikka',
    healthOk: 'Toimii',
    healthDegraded: 'Toimii ongelmien kanssa',
    healthFailed: 'Ei toimi',
    healthLastCheck: 'Viimeksi tarkistettu {{time}}',
    healthErrorCode: 'Virhekoodi {{code}}',
    lastOperation: 'Viimeisin toiminto {{id}}: {{status}}',
    unsupportedBanner: 'Tämä laajennus ei toimi tällä laitteella: {{reason}}',
    unsupportedNoReason: 'Tämä laajennus ei toimi tällä laitteella.',
    revokedBanner: 'Tämä julkaisu on kumottu: {{reason}}',
    policyBlocked: 'Organisaatiosi ei salli tätä laajennusta',
    planInstallTitle: 'Asenna {{name}} profiiliin {{profile}}',
    planEnableTitle: 'Ota {{name}} käyttöön profiilissa {{profile}}',
    planDisableTitle: 'Poista {{name}} käytöstä profiilissa {{profile}}',
    planUpdateTitle: 'Päivitä {{name}} profiilissa {{profile}}',
    planRollbackTitle: 'Palauta laajennuksen {{name}} edellinen versio',
    planRemoveTitle: 'Poista {{name}} profiilista {{profile}}',
    planLoading: 'Valmistellaan muutossuunnitelmaa…',
    planNewDependencies: 'Asentaa myös',
    planPermissionsAdded: 'Uudet luvat',
    planPermissionsRemoved: 'Luvat, joita ei enää tarvita',
    planWidens: 'Laajemmat luvat. Suostumuksesi tarvitaan uudelleen.',
    planConsent: 'Sallin nämä luvat profiilissa {{profile}}',
    planAffectsSessions: 'Koskee kaikkia tämän profiilin istuntoja',
    planAffectsAgents: {
      one: '{{count}} agentti käyttää tätä profiilia',
      other: '{{count}} agenttia käyttää tätä profiilia',
    },
    planRestartRequired: 'Rox on käynnistettävä uudelleen viimeistelyä varten',
    planNoRestart: 'Uudelleenkäynnistystä ei tarvita',
    planDataKept:
      'Dokumenttisi, istuntosi ja asettelusi säilyvät. Laajennuksen tiedot poistetaan vain erillisellä toiminnolla.',
    planBlocked: 'Tätä muutosta ei voi ottaa käyttöön: {{reason}}',
    confirmInstall: 'Asenna',
    confirmEnable: 'Ota käyttöön',
    confirmDisable: 'Poista käytöstä',
    confirmUpdate: 'Päivitä',
    confirmRollback: 'Palauta',
    confirmRemove: 'Poista',
    progressApplying: 'Otetaan muutosta käyttöön…',
    resultInstalled: '{{name}} on asennettu',
    resultEnabled: '{{name}} on käytössä',
    resultDisabled:
      '{{name}} on pois päältä. Se ei enää vastaanota tapahtumia.',
    resultUpdated: '{{name}} päivitettiin versioon {{version}}',
    resultRolledBack: '{{name}} on palautettu versioon {{version}}',
    resultRemoved:
      '{{name}} poistettiin. Sen tiedot säilyvät, kunnes poistat ne.',
    resultRestartPending:
      'Tallennettu. Viimeistele käynnistämällä Rox uudelleen.',
    resultRestored: 'Muutos epäonnistui. Versio {{version}} palautettiin.',
    resultFailed: 'Muutos epäonnistui: {{reason}}',
    resultRefused: 'Muutos hylättiin: {{reason}}',
    resultCancelled: 'Muutos peruutettiin',
    resultUnknown: 'Tulos on tuntematon. Palvelu ei vastannut.',
    checkStatus: 'Tarkista tila',
    confirmRevokeTitle: 'Kumotaanko tämä lupa?',
    confirmRevokeBody:
      '{{name}} menettää tämän pääsyn heti. Sitä tarvitsevat ominaisuudet lakkaavat toimimasta.',
    revokeDone: 'Lupa kumottiin. Uudet pyynnöt hylätään.',
    revokeFailed: 'Lupaa ei voitu kumota: {{reason}}',
    profileLabel: 'Profiili',
    profileInUse: 'Istuntojesi käytössä',
    profilePersonal: 'Henkilökohtainen',
    profileTeam: 'Tiimi',
    profileExtensionsCount: {
      one: '{{count}} laajennus päällä',
      other: '{{count}} laajennusta päällä',
    },
    profileManage: 'Hallitse tätä profiilia',
    profilesEmpty: 'Ei profiileja',
    loading: 'Ladataan laajennuksia…',
    emptyBrowseTitle: 'Luettelo on tyhjä',
    emptyInstalledTitle: 'Tässä profiilissa ei ole laajennuksia',
    emptyInstalledBody: 'Lisää laajennus selaamalla luetteloa.',
    emptyUpdatesTitle: 'Kaikki on ajan tasalla',
    emptySearchTitle: 'Haku ”{{query}}” ei vastannut yhtään laajennusta',
    loadFailed: 'Luetteloa ei voitu ladata.',
    refreshFailed: 'Päivitys epäonnistui. Näytetään aiemmat tulokset.',
    detailLoadFailed: 'Tätä laajennusta ei voitu ladata.',
    detailNotFound: 'Tämä laajennus ei ole luettelossa',
    error_forbidden: 'Sinulla ei ole oikeutta muuttaa tätä profiilia',
    error_not_found: 'Ei löytynyt',
    error_policy_denied: 'Organisaatiosi ei salli tätä',
    error_consent_missing: 'Suostumus puuttuu tai suunnitelma on muuttunut',
    error_program_cannot_consent: 'Vain ihminen voi antaa suostumuksen',
    error_plan_stale: 'Profiili on muuttunut. Tarkista suunnitelma uudelleen.',
    error_plan_expired: 'Suunnitelma vanheni. Tarkista se uudelleen.',
    error_release_revoked: 'Tämä julkaisu on kumottu',
    error_release_not_bundled: 'Tätä versiota ei ole tässä Rox-koontiversiossa',
    error_platform_unsupported: 'Ei tuettu tällä laitteella',
    error_rox_too_old: 'Vaatii uudemman Rox-version',
    error_has_dependents: 'Muut laajennukset riippuvat tästä',
    error_no_previous_version: 'Ei ole edellistä palautettavaa versiota',
    error_operation_in_progress:
      'Toinen muutos on käynnissä. Yritä pian uudelleen.',
    error_not_installed: 'Ei asennettu tähän profiiliin',
    error_unknown_package: 'Tuntematon laajennus',
    error_activation_failed: 'Laajennus ei käynnistynyt',
    error_health_check_failed: 'Kuntotarkistus epäonnistui',
    error_restore_failed: 'Edellistä versiota ei voitu palauttaa',
    error_idempotency_key_reused:
      'Tätä pyyntöä käytettiin jo toiseen muutokseen',
    error_unreachable: 'Rox ei vastaa',
    error_invalid_response: 'Odottamaton vastaus Roxilta',
    error_unknown: 'Jokin meni pieleen',
  },
} as const;
