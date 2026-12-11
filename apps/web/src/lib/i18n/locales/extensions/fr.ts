// Localized extension namespaces for `fr` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Extensions',
  persistListFilters: 'Conserver les filtres de liste',
  persistListFiltersDescription:
    'Conservez les filtres de liste et le dernier onglet sélectionné après rechargement sur cet appareil.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Graphique de {{series}}',
    choiceReadOnly: 'Répondez dans votre message.',
    choiceSend: 'Envoyer',
    choiceSending: 'Envoi…',
    choiceSent: 'Envoyé',
    choiceTooLate: 'L’agent n’attend plus cette réponse.',
    choiceFailed: 'Échec de l’envoi. Réessayez.',
    textVersionShow: 'Afficher la version texte',
    textVersionHide: 'Masquer la version texte',
  },
  extActionReview: {
    card_name: 'Revue d’actions',
    card_summary:
      'Recommandation de risque par un modèle avant un appel d’outil.',
    card_description:
      'Avant qu’un agent exécute un outil, un modèle compare l’appel à votre demande et évalue le risque. Un appel risqué attend votre confirmation. La politique de l’hôte décide toujours : une recommandation positive ne débloque jamais une action interdite.',
    help_overview:
      'Chaque revue effectue une requête de modèle supplémentaire. Les règles de l’hôte priment toujours sur le réviseur : une écriture interdite reste bloquée même si le modèle recommande de l’autoriser.',
    listing_task: 'Examiner les appels d’outils risqués avant exécution',
    listing_example:
      'Retenir les écritures risquées pour approbation du propriétaire tout en garantissant que les refus de la politique hôte ne peuvent jamais être contournés.',
    listing_cap_advise:
      'Classification consultative des risques (faible, moyen, élevé) avant l’exécution d’un outil',
    listing_cap_hold:
      'Mise en attente facultative transformant les appels risqués en confirmation du propriétaire',
    listing_cap_host_wins:
      'La politique de l’hôte prime toujours : une autorisation du modèle ne contourne jamais un refus de l’hôte',
    listing_first_run: 'Ouvrir le volet Revue d’actions',
    kw_review: 'revue',
    kw_safety: 'sécurité',
    kw_approval: 'approbation',
    tool_review_status_title: 'État de la revue d’actions',
    panel_review: 'Revue d’actions',
    panel_settings: 'Revue d’actions',
    perm_sessions_read_reason:
      'Inspecter les appels d’outils en attente et le contexte de session pour évaluer les risques.',
    perm_model_call_reason:
      'Demander à un modèle une recommandation consultative de risque avant l’exécution d’un outil.',
    setting_mode_label: 'Que faire face à un appel risqué',
    setting_mode_help:
      'Choisissez si une recommandation de refus affiche seulement une note ou retient l’appel pour confirmation.',
    setting_mode_recommend: 'Afficher uniquement la recommandation',
    setting_mode_hold: 'Afficher la recommandation et me demander',
    'setting_reviewed-tools_label': 'Outils à examiner',
    'setting_reviewed-tools_help':
      'Limiter les revues aux appels d’écriture/externes ou examiner chaque appel d’outil.',
    'setting_reviewed-tools_write': 'Outils d’écriture et externes uniquement',
    'setting_reviewed-tools_all': 'Tous les appels d’outils',
    'setting_fail-closed_label':
      'Demander au propriétaire en cas d’échec du réviseur',
    'setting_fail-closed_help':
      'Une fois activé, les réponses mal formées ou expirées du réviseur retiennent l’appel pour confirmation du propriétaire.',
    ui_no_reviews:
      'Aucun appel d’outil examiné dans cette session pour le moment.',
    ui_host_wins_note:
      'Les règles de sécurité de l’hôte s’appliquent toujours. Une autorisation du modèle ne débloque jamais une action interdite.',
    ui_effective_run: 'Autorisé',
    ui_effective_prompt: 'En attente de confirmation',
    ui_effective_refuse: 'Bloqué par la politique de l’hôte',
    aria_review_card: 'Résumé du verdict de revue d’actions',
    aria_review_panel: 'Volet latéral Revue d’actions',
    aria_settings_page: 'Paramètres de Revue d’actions',
    diag_sessions_read_missing: 'L’autorisation sessions.read est révoquée.',
    diag_model_call_missing:
      'L’autorisation model.call est révoquée ; Revue d’actions ne peut pas évaluer les appels.',
    error_failed:
      'La revue ne s’est pas terminée. L’appel attend votre confirmation.',
    error_denied: 'La revue a déconseillé cet appel : {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Tableau d’activité',
    card_summary:
      'Travail en cours dans les projets, avec état de l’exécuteur, achèvement et fraîcheur des données.',
    card_description:
      'Visualisez le travail des agents dans tous vos projets sur un seul tableau. Chaque carte indique l’état de la session, la santé de l’environnement d’exécution, les éléments nécessitant attention et les résultats d’achèvement. Lorsque la source de données est interrompue, les cartes affichent visiblement l’heure de leur dernière confirmation sans faux succès.',
    help_overview:
      'Une carte obsolète affiche le dernier état confirmé avant la perte de source. La reconnexion réconcilie chaque session sans doublons.',
    listing_first_run: 'Ouvrir le Tableau d’activité',
    panel_board: 'Tableau d’activité',
    panel_session_board: 'Activité de la session',
    panel_settings: 'Tableau d’activité',
    action_dismiss_attention: 'Ignorer l’avis d’attention',
    command_open_board: 'Ouvrir le Tableau d’activité',
    keyword_board: 'tableau',
    keyword_status: 'état',
    tool_show_title: 'Afficher un instantané du tableau d’activité',
    perm_sessions_read_reason:
      'Lire l’état et les résultats d’achèvement des sessions que vous pouvez consulter.',
    perm_tasks_read_reason:
      'Lire les tâches liées et les regroupements par projet pour les sessions actives.',
    perm_profile_read_reason:
      'Lire l’état de santé de l’environnement d’exécution des exécuteurs pour les sessions de votre profil.',
    'setting_stale-after-seconds_label':
      'Marquer les données comme obsolètes après (secondes)',
    'setting_stale-after-seconds_help':
      'Nombre de secondes sans confirmation de la source avant que les cartes soient marquées obsolètes (de 15 à 900).',
    'setting_group-by_label': 'Grouper par',
    'setting_group-by_project': 'Projet',
    'setting_group-by_executor': 'Exécuteur',
    'setting_group-by_status': 'État',
    'setting_recent-completed-limit_label': 'Cartes récemment terminées',
    'setting_show-offline-executors_label':
      'Afficher les exécuteurs hors ligne sur les cartes',
    column_working: 'En cours',
    column_attention: 'Attention requise',
    column_completed: 'Terminées',
    column_failed: 'Échouées',
    freshness_live: 'En direct',
    freshness_stale: 'Obsolète depuis {{time}}',
    freshness_recovering: 'Mise à jour',
    executor_connected: 'Connecté',
    executor_offline: 'Hors ligne',
    executor_reconnecting: 'Reconnexion',
    ui_empty: 'Aucune session d’agent active ou récente.',
    error_source_lost: 'Connexion perdue. Affichage du dernier état confirmé.',
    error_permission_denied:
      'L’extension n’a pas l’autorisation de lire les sessions.',
  },
  extAgentBrowser: {
    card_name: 'Navigateur d’agent',
    card_summary:
      'Laisser un agent piloter un navigateur isolé et afficher un aperçu en direct dans la conversation.',
    card_description:
      'L’agent ouvre un navigateur isolé sur l’environnement d’exécution de votre choix, exécute des actions sur la page, prend des captures d’écran et affiche une carte d’aperçu en direct. Vous pouvez prendre le contrôle ou le révoquer à tout moment. Les sessions se ferment après 30 minutes d’inactivité.',
    help_overview:
      'Demandez à l’agent d’ouvrir une page autorisée. Une carte d’aperçu en direct apparaît dans la conversation avec les actions Prendre le contrôle et Révoquer le contrôle.',
    listing_first_run: 'Révoquer toutes les sessions de navigateur actives',
    tool_open_title: 'Ouvrir le navigateur isolé',
    tool_run_title: 'Exécuter une action de navigateur',
    tool_preview_title: 'Capturer une image d’aperçu',
    tool_close_title: 'Fermer la session de navigateur',
    action_revoke: 'Révoquer le contrôle',
    action_take_over: 'Prendre le contrôle',
    command_revoke_all: 'Révoquer tout contrôle de navigateur',
    panel_settings: 'Navigateur d’agent',
    adapter_browser_host: 'Exécuteur de navigateur isolé',
    perm_sessions_read_reason:
      'Associer chaque session de navigateur à sa session d’agent propriétaire.',
    perm_computer_control_reason:
      'Démarrer et piloter un navigateur isolé sur l’environnement d’exécution sélectionné.',
    perm_process_launch_reason:
      'Lancer le processus Chromium isolé sur l’environnement d’exécution sélectionné.',
    perm_network_connect_reason:
      'Ouvrir uniquement les hôtes que vous autorisez.',
    perm_files_write_reason:
      'Stocker temporairement les captures d’écran jusqu’à la fermeture de la session de navigateur.',
    setting_allowed_hosts_label: 'Hôtes autorisés',
    setting_allowed_hosts_help:
      'Noms d’hôtes séparés par des virgules que le navigateur peut visiter (par exemple 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Délai d’inactivité (minutes)',
    setting_run_timeout_label: 'Délai d’expiration d’action (secondes)',
    setting_preview_enabled_label:
      'Afficher les images d’aperçu en direct dans la discussion',
    state_live: 'En direct',
    state_ended: 'Terminée',
    state_revoked: 'Révoquée',
    state_unavailable: 'Indisponible',
    ui_frame_sequence: 'Image #{{seq}}',
    ui_no_frame: 'Image d’aperçu indisponible',
    ui_revoked_notice:
      'Le contrôle a été révoqué. Aucune autre action de navigateur ne sera exécutée.',
    ui_takeover_notice:
      'Vous avez pris le contrôle de cette session de navigateur.',
    diag_missing_control:
      'L’autorisation de contrôle du navigateur n’est pas accordée.',
    diag_missing_hosts: 'Aucun hôte autorisé n’est configuré.',
    error_control_revoked:
      'Le contrôle a été révoqué. Ouvrez une nouvelle session pour continuer.',
    error_host_not_allowed: 'Cet hôte ne figure pas dans la liste autorisée.',
    error_browser_missing:
      'Aucun navigateur Chromium n’a été trouvé sur cet environnement d’exécution.',
    error_session_not_owned:
      'Cette session de navigateur appartient à une autre session d’agent.',
  },
  extAgentGraph: {
    card_name: 'Graphe des agents',
    card_summary:
      'Carte en direct des tâches, sessions, appels d’outils et sous-agents.',
    card_description:
      'Affiche les liens en direct entre tâches, sessions, appels d’outils et sous-agents. Ouvrez n’importe quel nœud pour accéder à sa source. Les sessions et branches que vous ne pouvez pas ouvrir ne sont jamais affichées.',
    help_overview:
      'Ouvrez le Graphe des agents à côté d’une tâche ou d’une session pour suivre en direct les sous-agents et les exécutions d’outils. Cliquez sur un nœud pour inspecter ses détails et accéder à sa source.',
    listing_task:
      'Suivre en temps réel comment tâches, sessions d’agents, appels d’outils et sous-agents s’articulent.',
    listing_example:
      'Ouvrez une exécution de tâche pour voir sa session, ses appels d’outils et les exécutions de sous-agents déléguées dans une seule arborescence.',
    listing_first_run: 'Ouvrir le Graphe des agents',
    cap_live_graph:
      'Graphe en direct des tâches, sessions, appels d’outils et sous-agents',
    cap_jump_source:
      'Accès direct depuis n’importe quel nœud à sa session ou tâche source',
    cap_visibility_filter:
      'Filtrage strict de visibilité pour les sessions et branches privées',
    keyword_graph: 'graphe',
    keyword_subagents: 'sous-agents',
    keyword_lineage: 'lignée',
    panel_graph: 'Graphe des agents',
    panel_overview: 'Vue d’ensemble du Graphe des agents',
    panel_settings: 'Graphe des agents',
    action_open_graph: 'Ouvrir dans le Graphe des agents',
    action_open_source: 'Ouvrir la source',
    command_open_graph: 'Ouvrir le Graphe des agents',
    perm_sessions_read_reason:
      'Lire les sessions visibles, les appels d’outils et les sous-agents pour dessiner le graphe.',
    perm_tasks_read_reason: 'Indiquer quelle tâche a démarré une session.',
    'setting_window-hours_label': 'Fenêtre de vue d’ensemble (heures)',
    'setting_window-hours_help':
      'Nombre d’heures de sessions récentes à inclure dans la vue d’ensemble (de 1 à 168).',
    'setting_max-sessions_label': 'Sessions dans la vue d’ensemble',
    'setting_max-sessions_help':
      'Nombre maximal de sessions affichées dans le graphe d’ensemble (de 1 à 100).',
    'setting_turns-per-session_label': 'Tours par session',
    'setting_turns-per-session_help':
      'Nombre de tours récents à afficher par session (de 1 à 20).',
    'setting_color-by_label': 'Colorer par',
    'setting_color-by_help':
      'Choisissez si les nœuds sont colorés par type ou par état en direct.',
    'setting_color-by_type': 'Type de nœud',
    'setting_color-by_status': 'État en direct',
    kind_task: 'Tâche',
    kind_session: 'Session',
    kind_turn: 'Tour',
    kind_tool: 'Appel d’outil',
    kind_subagent: 'Sous-agent',
    kind_more: 'Étapes précédentes',
    status_running: 'En cours',
    status_waiting: 'En attente',
    status_queued: 'En file d’attente',
    status_done: 'Terminé',
    status_failed: 'Échoué',
    status_cancelled: 'Annulé',
    status_idle: 'Inactif',
    ui_empty: 'Aucune activité d’agent visible pour le moment.',
    ui_filter_all: 'Tous les nœuds',
    ui_filter_active: 'Actifs uniquement',
    ui_zoom_in: 'Zoom avant',
    ui_zoom_out: 'Zoom arrière',
    ui_node_count: '{{count}} nœuds',
    ui_earlier_steps: 'Étapes précédentes : +{{count}}',
    ui_click_to_show: 'Cliquer pour développer',
    state_truncated: 'Le graphe est tronqué (limite de nœuds : {{count}}).',
    help_collapsed:
      'Les tours terminés sont repliés par défaut. Développez un nœud pour inspecter ses étapes.',
    error_no_permission:
      'Le graphe nécessite l’autorisation de lire les sessions d’agents.',
    error_no_task_permission:
      'Le graphe nécessite l’autorisation de lire les tâches.',
    error_load_failed: 'Le graphe n’a pas pu ouvrir la source. Réessayez.',
    error_source_unavailable: 'L’objet source n’est pas disponible.',
    aria_graph_region: 'Volet Graphe des agents',
    aria_graph_canvas: 'Diagramme du Graphe des agents',
    aria_toggle_active: 'Basculer le filtre des nœuds actifs',
    aria_toggle_color: 'Changer le mode de coloration des nœuds',
    aria_zoom_in: 'Zoomer dans le graphe',
    aria_zoom_out: 'Dézoomer dans le graphe',
    aria_select_node: 'Inspecter le nœud {{label}}',
    aria_node_details: 'Détails du nœud sélectionné',
    aria_open_source: 'Ouvrir l’objet source',
    aria_settings_region: 'Paramètres du Graphe des agents',
  },
  extAgentSessionInspector: {
    card_name: 'Inspecteur',
    card_summary:
      'Statistiques et diagnostics de session avec masquage strict des secrets.',
    card_description:
      'Affiche ce que Rox a enregistré pour une session d’agent : événements groupés par tour et par étape, localisation des échecs par événement et statistiques par tour pour les jetons, le cache, la latence, le temps modèle et le temps outil. Les secrets sont masqués dans l’interface et dans l’export. Les sessions étrangères restent inaccessibles.',
    help_overview:
      'Ouvrez Inspecteur à côté de toute session d’agent accessible. Basculez entre Événements et Statistiques, filtrez par type d’événement pour localiser les échecs ou exportez les diagnostics JSON expurgés.',
    listing_task:
      'Diagnostiquer les échecs et inspecter les statistiques de jetons et de latence par tour pour une session d’agent.',
    listing_example:
      'Filtrer une session de 3 tours sur « tool » pour localiser un appel échoué et inspecter sa filiation de tour et d’étape.',
    listing_first_run: 'Ouvrir Inspecteur',
    cap_events_log:
      'Événements groupés par tour et étape avec filtre par type et localisateur d’échec',
    cap_statistics:
      'Statistiques par tour : jetons, taux de succès du cache, latence du premier jeton, temps modèle et temps outil',
    cap_redacted_export:
      'Masquage des secrets en profondeur dans l’interface et l’export JSON des diagnostics',
    keyword_inspector: 'inspecteur',
    keyword_diagnostics: 'diagnostics',
    keyword_statistics: 'statistiques',
    panel_inspector: 'Inspecteur',
    panel_settings: 'Inspecteur',
    action_open_inspector: 'Ouvrir dans Inspecteur',
    action_export: 'Exporter les diagnostics',
    action_locate_failure: 'Localiser l’échec',
    command_export_diagnostics: 'Exporter les diagnostics de session',
    tool_inspect_session_title: 'Inspecter les diagnostics de session',
    perm_sessions_read_reason:
      'Afficher les événements expurgés et les statistiques des sessions que vous pouvez déjà ouvrir.',
    'setting_default-view_label': 'Onglet par défaut',
    'setting_default-view_help':
      'Choisissez si Inspecteur s’ouvre sur Événements ou Statistiques.',
    'setting_extra-redaction-patterns_label':
      'Motifs de masquage supplémentaires',
    'setting_extra-redaction-patterns_help':
      'Expressions régulières additives appliquées en plus des règles de masquage de l’hôte ; ne peuvent pas désactiver les règles intégrées.',
    view_events: 'Événements',
    view_statistics: 'Statistiques',
    filter_type: 'Filtrer par type',
    filter_failures_only: 'Échecs uniquement',
    status_ok: 'OK',
    status_running: 'En cours',
    status_failed: 'Échoué',
    status_cancelled: 'Annulé',
    ui_turn_step: 'Tour {{turn}} · Étape {{step}}',
    ui_ancestry: 'Tour {{turn}} / Étape {{step}}',
    ui_open_session_first:
      'Ouvrez une session d’agent pour inspecter ses événements et statistiques.',
    ui_no_events:
      'Aucun événement correspondant enregistré pour cette session.',
    col_turn: 'Tour',
    col_steps: 'Étapes',
    col_tokens: 'Jetons',
    col_cache: 'Cache',
    col_first_token: 'Premier jeton',
    col_model_ms: 'Modèle',
    col_tool_ms: 'Outils',
    col_errors: 'Erreurs',
    toast_export_ready:
      'Ouvrez Inspecteur sur une session pour télécharger les diagnostics JSON expurgés.',
    redacted: '[masqué]',
    help_redaction:
      'Les secrets, en-têtes, arguments bruts d’outils et métadonnées sont masqués dans la vue et dans les exports.',
    error_no_access: 'Vous n’avez pas accès à cette session.',
    error_no_permission:
      'Inspecteur nécessite l’autorisation de lire les sessions d’agents.',
    aria_inspector_region: 'Volet Inspecteur de session',
    aria_settings_region: 'Paramètres de l’Inspecteur de session',
    aria_view_tabs: 'Vues de l’Inspecteur',
    aria_tab_events: 'Afficher les événements de session',
    aria_tab_statistics: 'Afficher les statistiques de session',
    aria_locate_failure: 'Aller au premier événement échoué',
    aria_export_diagnostics: 'Exporter les diagnostics JSON expurgés',
    aria_failures_only: 'Afficher uniquement les événements échoués',
    aria_select_event:
      'Sélectionner l’événement {{type}} au tour {{turn}} étape {{step}}',
    aria_event_detail: 'Détails et filiation de l’événement sélectionné',
    aria_stats_table: 'Statistiques de session par tour',
  },
  extAgentTerminals: {
    card_name: 'Terminaux d’agent',
    card_summary:
      'Observer les terminaux de l’agent et en prendre le contrôle.',
    card_description:
      'Fournit à l’agent des terminaux qui restent ouverts entre les appels d’outils et s’affichent en onglets à côté de la session. Vous pouvez suivre la sortie, prendre le contrôle et arrêter la commande. Les autres profils ne voient pas le flux.',
    help_passwords:
      'Ne laissez jamais l’agent saisir des mots de passe. Saisissez-les vous-même.',
    listing_first_run: 'Ouvrir les terminaux d’agent',
    panel_terminals: 'Terminaux d’agent',
    panel_settings: 'Paramètres des Terminaux d’agent',
    action_take_over: 'Prendre le contrôle',
    action_stop: 'Arrêter',
    adapter_terminal: 'Adaptateur d’exécution PTY de terminal d’agent',
    tool_open_title: 'Ouvrir un terminal',
    tool_send_title: 'Envoyer au terminal',
    tool_read_title: 'Lire la sortie du terminal',
    tool_signal_title: 'Envoyer un signal au terminal',
    tool_close_title: 'Fermer le terminal',
    tool_list_title: 'Lister les terminaux',
    perm_sessions_read_reason:
      'Associer les terminaux à la session active et à son profil propriétaire.',
    perm_process_launch_reason:
      'Démarrer un shell sur la machine de la session.',
    'setting_max-agent-terminals_label': 'Nombre maximal de terminaux ouverts',
    'setting_max-read-bytes_label': 'Tampon de lecture maximal (octets)',
    'setting_idle-silence-ms_label': 'Fenêtre de silence d’inactivité (ms)',
    'setting_timeout-ms_label': 'Délai d’attente de commande (ms)',
    setting_cols_label: 'Colonnes du terminal',
    setting_rows_label: 'Lignes du terminal',
    badge_agent_control: 'Contrôle agent',
    badge_user_control: 'Contrôle utilisateur',
    label_terminal_output: 'Sortie du terminal',
    state_no_terminals: 'Aucun terminal actif pour cette session.',
    toast_stopped: 'Terminal arrêté.',
    error_taken_over:
      'Vous contrôlez ce terminal. L’agent peut uniquement le lire.',
    error_limit: 'Limite de terminaux atteinte. Fermez-en un d’abord.',
    error_not_found: 'Terminal introuvable.',
  },
  extAgentTraces: {
    card_name: 'Traces des agents',
    card_summary:
      'Chronologie des appels d’outils, attentes, erreurs et sous-agents avec masquage des secrets.',
    card_description:
      'Voyez où un agent passe son temps à chaque tour : appels d’outils, attentes de votre part, erreurs et sous-agents. Filtrez les segments, repérez l’appel simultané le plus long, comparez les tours et exportez des fichiers OTLP JSON ou HTML expurgés.',
    help_overview:
      'Ouvrez le volet Trace sur toute session d’agent visible pour inspecter les totaux par phase, trouver l’appel simultané le plus lent et exporter des chronologies expurgées.',
    listing_task:
      'Inspecter où un tour d’agent a passé son temps entre outils, attentes, erreurs et sous-agents.',
    listing_example:
      'Trouver le plus lent parmi trois appels d’outils simultanés et exporter un instantané de trace expurgé.',
    listing_first_run: 'Ouvrir Traces des agents',
    cap_waterfall:
      'Cascade de tour avec répartition par phase et union d’intervalles',
    cap_slowest_call:
      'Mise en évidence automatique de l’appel simultané le plus long',
    cap_redacted_export:
      'Masquage des secrets dans l’interface et les exports OTLP JSON et HTML',
    keyword_traces: 'traces',
    keyword_waterfall: 'cascade',
    keyword_otlp: 'otlp',
    panel_trace: 'Trace',
    panel_overview: 'Traces',
    panel_settings: 'Traces des agents',
    action_trace_session: 'Tracer cette session',
    action_export_otlp: 'Exporter en OTLP JSON',
    action_export_html: 'Exporter un instantané HTML',
    command_open_traces: 'Ouvrir Traces des agents',
    tool_agent_traces_title: 'Inspecter les traces d’agents',
    perm_sessions_read_reason:
      'Lire la projection expurgée des journaux des sessions que vous pouvez ouvrir pour construire la chronologie.',
    perm_network_connect_reason:
      'Facultatif : envoyer des traces OTLP expurgées vers un hôte collecteur que vous configurez.',
    'setting_redaction-patterns_label': 'Motifs de masquage supplémentaires',
    'setting_redaction-patterns_help':
      'Expressions régulières séparées par des virgules ou des sauts de ligne ajoutées aux règles intégrées de détection de secrets.',
    'setting_export-includes-arguments_label':
      'Inclure les arguments expurgés dans les exports',
    'setting_export-includes-arguments_help':
      'Désactivé par défaut. Même activé, tous les secrets détectés sont remplacés par [redacted].',
    'setting_otlp-endpoint_label': 'Point de terminaison OTLP/HTTP des traces',
    'setting_otlp-endpoint_help':
      'URL facultative du collecteur pour l’export automatique des tours.',
    'setting_auto-export_label': 'Exporter automatiquement les tours terminés',
    'setting_auto-export_help':
      'Désactivé par défaut. Nécessite l’autorisation facultative network.connect.',
    phase_waiting: 'En attente de votre réponse',
    phase_startup: 'Démarrage',
    phase_compaction: 'Compactage',
    phase_tools: 'Outils',
    phase_subagents: 'Sous-agents',
    phase_writing: 'Rédaction',
    phase_thinking: 'Réflexion',
    phase_model: 'Modèle',
    filter_all: 'Tout',
    filter_tools: 'Outils',
    filter_subagents: 'Sous-agents',
    filter_waits: 'Attentes',
    filter_errors: 'Erreurs',
    label_slowest: 'Appel le plus lent',
    ui_turn_label: 'Tour #{{index}}',
    ui_compare_none: 'Aucune comparaison',
    ui_compare_heading: 'Comparaison de tours',
    ui_filter_placeholder: 'Filtrer les segments…',
    ui_open_session_first:
      'Ouvrez une session d’agent pour inspecter sa trace.',
    ui_no_turns: 'Aucun tour enregistré pour cette session pour le moment.',
    ui_timing_unavailable:
      'Historique rejoué détecté : les durées par segment peuvent être approximatives.',
    help_redaction:
      'Les vues de l’interface et les exports remplacent les clés, jetons et mots de passe par [redacted].',
    error_no_permission:
      'Traces des agents nécessite l’autorisation de lire les sessions d’agents.',
    error_no_turn: 'Cette session ne contient pas ce tour.',
    error_export_blocked:
      'L’export automatique nécessite l’autorisation facultative network.connect.',
    error_collector_failed: 'Le collecteur OTLP n’a pas accepté la trace.',
    aria_traces_region: 'Volet Traces des agents',
    aria_overview_region: 'Vue d’ensemble de Traces des agents',
    aria_settings_region: 'Paramètres de Traces des agents',
    aria_select_turn: 'Sélectionner un tour',
    aria_compare_turn: 'Sélectionner un tour à comparer',
    aria_filter_query: 'Filtrer les segments par texte',
    aria_filter_kind: 'Filtrer les segments par catégorie',
    aria_export_otlp: 'Exporter en OTLP JSON expurgé',
    aria_export_html: 'Exporter un instantané HTML expurgé',
  },
  extCatalogSources: {
    card_name: 'Sources du catalogue',
    card_summary:
      'Importer des index d’extensions externes signés dans la file des brouillons de curation.',
    card_description:
      'Ajoute des sources d’index d’extensions tierces signées pour les curateurs. Chaque entrée vérifiée est placée strictement en brouillon pour révision par un curateur — rien n’est publié automatiquement ni installable directement. La désactivation de cette extension laisse le Rox Marketplace principal fonctionnel.',
    help_overview:
      'Configurez chaque URL de source avec sa clé publique Ed25519 épinglée. Les signatures invalides ou manquantes sont rejetées avant toute création de brouillon.',
    listing_first_run: 'Ouvrir la file des brouillons de curation',
    panel_settings: 'Sources du catalogue',
    panel_drafts: 'Brouillons de curation (externes)',
    command_import: 'Importer un index signé dans les brouillons de curation',
    tool_read_title: 'Lister les sources du catalogue et les brouillons',
    perm_network_connect_reason:
      'Télécharger le fichier d’index signé et sa signature Ed25519 détachée.',
    perm_profile_read_reason:
      'Lire les sources de catalogue externes configurées et les brouillons en attente.',
    perm_profile_write_reason:
      'Enregistrer les définitions de sources de catalogue externes et les clés publiques épinglées.',
    perm_catalog_propose_reason:
      'Soumettre des entrées d’extensions externes vérifiées en tant que brouillons de curation sans les publier ni les installer.',
    setting_sources_label: 'Sources d’index signés',
    setting_sources_help:
      'Liste d’URL d’index HTTPS associées à des clés publiques Ed25519 épinglées.',
    setting_max_bytes_label: 'Taille maximale de l’index (octets)',
    setting_timeout_label: 'Délai d’expiration du téléchargement (ms)',
    ui_draft_badge: 'Brouillon (révision de curation requise)',
    ui_no_drafts: 'Aucun brouillon d’index externe en attente pour le moment',
    ui_source_hash: 'Empreinte du contenu : {{hash}}',
    ui_import_requested:
      'Importation de l’index signé placée dans les brouillons de curation',
    error_signature_invalid:
      'La signature de l’index ne correspond pas à la clé épinglée. Rien n’a été importé.',
    error_signature_missing:
      'L’index ne dispose pas de signature détachée. Rien n’a été importé.',
    error_not_curator: 'Seul un curateur peut importer un index externe.',
    error_fetch_failed: 'Impossible de télécharger l’index.',
    error_too_large: 'L’index dépasse la taille maximale autorisée.',
    diag_no_network:
      'L’autorisation réseau n’est pas accordée ; les importations d’index externes sont désactivées.',
    diag_invalid_source_url:
      'Une ou plusieurs URL de source configurées ne sont pas des points de terminaison HTTPS valides.',
  },
  extChatStyling: {
    card_name: 'Style de conversation',
    card_summary:
      'Habillage réversible des messages, de la zone de saisie et de l’activité à l’aide des jetons de design Rox sur thèmes clair et sombre.',
    card_description:
      'Propose un style alternatif pour les messages utilisateur, la zone de saisie, les lignes d’outils et les indicateurs de travail, basé strictement sur les jetons de design sémantiques de Rox. Fonctionne en thème clair comme sombre, préserve le brouillon et le focus lors des bascules et rétablit immédiatement l’apparence d’origine dès la désactivation.',
    help_overview:
      'Les animations se désactivent automatiquement lorsque votre système demande une réduction des mouvements. La désactivation rétablit le style d’origine sans aucun attribut résiduel.',
    listing_first_run: 'Prévisualiser Style de conversation',
    panel_style_preview: 'Aperçu du style de conversation',
    panel_settings: 'Style de conversation',
    command_toggle_styling: 'Basculer le style de conversation',
    'setting_user-bubbles_label': 'Bulles pour les messages utilisateur',
    setting_composer_label: 'Style de la zone de saisie',
    setting_composer_default: 'Standard',
    setting_composer_raised: 'Surélevé',
    'setting_tool-rows_label': 'Lignes d’appels d’outils',
    'setting_tool-rows_surface': 'Surface pleine',
    'setting_tool-rows_outline': 'Contour',
    'setting_tool-rows_plain': 'Simple',
    'setting_compact-work-rows_label': 'Lignes de travail compactes',
    'setting_work-indicator_label': 'Indicateur de travail',
    'setting_work-indicator_rox': 'Standard',
    'setting_work-indicator_grid': 'Grille',
    'setting_work-indicator_dots': 'Points',
    'setting_label-shimmer_label': 'Effet miroitant sur les libellés actifs',
    'setting_code-chips_label': 'Puces de code en ligne avec contour',
    ui_preview_user_msg: 'Aperçu du brouillon de message',
    ui_preview_tool_row: 'Vérification en cours sur l’espace de travail',
    error_variant_invalid:
      'Variante de style invalide rejetée ; l’apparence de conversation d’origine est conservée.',
    diag_variant_unmounted:
      'Le style de discussion est activé mais aucune racine de discussion n’est actuellement attachée.',
  },
  extComputerControl: {
    card_name: 'Contrôle de l’ordinateur',
    card_summary:
      'Permettre à un agent de travailler dans une seule fenêtre de votre choix sur macOS ou Windows.',
    card_description:
      'L’agent ne peut voir et piloter que la fenêtre que vous choisissez. Les mots de passe, écrans de connexion, demandes d’autorisation et toutes les autres fenêtres restent hors de portée. La révocation de l’accès arrête immédiatement toute saisie.',
    tool_act_title: 'Piloter la fenêtre sélectionnée',
    adapter_desktop_title: 'Adaptateur de contrôle de fenêtre de bureau',
    panel_settings: 'Contrôle de l’ordinateur',
    perm_computer_control_reason:
      'Observer et envoyer des clics ou des frappes uniquement dans la fenêtre que vous choisissez.',
    perm_sessions_read_reason:
      'Associer les baux de fenêtre à la session d’agent active.',
    perm_process_launch_reason:
      'Lancer l’assistant de bureau Rox signé sur macOS ou Windows.',
    setting_system_input_label:
      'Autoriser les demandes d’utilisation de la souris et du clavier système',
    setting_lease_label: 'L’accès expire après (minutes)',
    setting_max_hold_label: 'Durée maximale de maintien du clic souris (ms)',
    setting_protected_apps_label:
      'Applications supplémentaires inaccessibles à l’agent (séparées par des virgules)',
    setting_screenshot_edge_label:
      'Bord long maximal des captures d’écran (px)',
    picker_title: 'Choisir une fenêtre pour l’agent',
    picker_empty: 'Aucune fenêtre ne peut être partagée pour le moment.',
    action_grant_window: 'Partager la fenêtre sélectionnée',
    action_revoke: 'Révoquer l’accès',
    action_stop: 'Arrêter le contrôle de l’ordinateur',
    status_ready: 'Prêt pour la sélection d’une fenêtre',
    error_protected_surface:
      'Cette fenêtre est protégée et ne peut pas être contrôlée.',
    error_window_not_selected:
      'L’agent ne peut travailler que dans la fenêtre que vous avez sélectionnée.',
    error_secure_field_focused:
      'La saisie est en pause lorsqu’un champ de mot de passe est actif.',
    error_lease_revoked:
      'L’accès a été révoqué. Choisissez à nouveau la fenêtre.',
    error_lease_expired: 'L’accès a expiré. Choisissez à nouveau la fenêtre.',
    error_session_locked:
      'L’écran est verrouillé. Le contrôle de l’ordinateur est en pause.',
    error_helper_unavailable:
      'L’assistant ne fonctionne pas. Ouvrez les paramètres de l’extension.',
    error_os_permission_missing:
      'Accordez les autorisations Accessibilité et Enregistrement de l’écran à l’assistant Rox dans les réglages système.',
    error_unsupported_platform:
      'Le contrôle de l’ordinateur fonctionne uniquement sur macOS et Windows.',
    help_undo:
      'Les saisies déjà transmises ne peuvent pas être annulées. Vérifiez la fenêtre avant l’étape suivante.',
  },
  extConnectionsManager: {
    card_name: 'Connexions',
    card_summary: 'Gérer les connecteurs et les serveurs MCP externes.',
    card_description:
      'Une seule page pour vos applications connectées et vos serveurs MCP personnalisés. Ajoutez un serveur, testez-le, activez-le ou désactivez-le, puis supprimez-le. Un serveur désactivé ne fournit aucun outil à l’agent.',
    help_overview:
      'La désactivation de l’extension conserve vos serveurs MCP enregistrés dans Paramètres. La suppression d’un serveur efface son autorisation OAuth.',
    listing_first_run: 'Ajouter un serveur MCP',
    page_connections_title: 'Connexions',
    action_add: 'Ajouter un serveur MCP',
    action_test: 'Tester la connexion',
    action_enable: 'Activer',
    action_disable: 'Désactiver',
    action_remove: 'Supprimer',
    tool_probe_title: 'Tester la connexion au serveur MCP',
    tool_invoke_title: 'Appeler un outil MCP géré',
    perm_connections_manage_reason:
      'Lister, ajouter, activer, désactiver, tester et supprimer vos serveurs MCP.',
    perm_sessions_read_reason:
      'Actualiser l’état de connexion pour les sessions ouvertes.',
    perm_network_connect_reason:
      'Sonder les serveurs enregistrés autorisés par le filtre d’adresses et la liste autorisée de l’organisation.',
    setting_allowed_hosts_label: 'Hôtes de serveur autorisés',
    setting_allowed_hosts_help:
      'Motifs d’hôtes séparés par des virgules (ex. mcp.example.com, *.example.com). Laisser vide pour utiliser uniquement le filtre d’adresses Rox.',
    setting_confirm_before_enable_label: 'Confirmer avant d’activer un serveur',
    form_name_label: 'Nom du serveur',
    form_url_label: 'URL du serveur',
    status_enabled: 'Activé',
    status_disabled: 'Désactivé',
    test_ok: 'Connecté. Outils : {{count}}',
    test_failed: 'Connexion impossible : {{reason}}',
    ui_empty: 'Aucun serveur MCP personnalisé ajouté pour le moment.',
    ui_server_added: 'Serveur {{name}} ajouté.',
    error_host_not_allowed: 'Votre organisation n’autorise pas cette adresse.',
    error_name_taken: 'Un serveur portant ce nom existe déjà.',
    error_conflict: 'La liste a changé. Vérifiez-la et réessayez.',
    error_invalid_draft: 'Vérifiez le nom du serveur, son URL et ses en-têtes.',
    confirm_enable:
      'Ce serveur recevra les requêtes effectuées par vos agents. L’activer ?',
    diag_missing_permission:
      'Accordez l’autorisation connections.manage pour gérer les serveurs MCP.',
  },
  extConnectorDingtalk: {
    card_name: 'Données professionnelles DingTalk',
    card_summary: 'Consulter votre planning DingTalk depuis Rox via dws.',
    card_description:
      'Connectez le compte DingTalk utilisé par dws sur votre ordinateur. L’agent lit le planning visible par votre compte. Une autorisation refusée arrête l’action : Rox ne réessaie pas et ne démarre pas de nouvelle connexion. Rox n’installe pas dws.',
    tool_run_title: 'Lire le planning DingTalk',
    adapter_cli_title: 'Adaptateur fournisseur dws',
    setting_bin_dir_label: 'Dossier contenant dws',
    setting_allow_changes_label: 'Autoriser les modifications',
    setting_timeout_label: 'Délai maximal de commande (ms)',
    help_admin:
      'L’administrateur de votre organisation doit autoriser l’accès CLI dans la console développeur DingTalk.',
    detail_connected_as: 'Connecté en tant que {{name}}, {{corp}}',
    account_title: 'Compte DingTalk',
    status_connected: 'Connecté',
    status_disconnected: 'Non connecté',
    status_checking: 'Vérification',
    status_unavailable: 'Indisponible',
    action_connect: 'Connecter DingTalk',
    action_sign_out: 'Se déconnecter',
    action_retry: 'Réessayer',
    action_cancel: 'Annuler',
    action_open: 'Ouvrir la page d’autorisation',
    sign_out_body:
      'Cela déconnecte également la CLI dans votre propre terminal sur cet ordinateur.',
    perm_launch: 'Exécuter la CLI fournisseur dws sur l’ordinateur choisi.',
    perm_read: 'Lire les données visibles par votre compte.',
    perm_write: 'Modifier les données après votre autorisation.',
    perm_connect: 'Connecter et déconnecter le compte.',
    help_shared:
      'La CLI conserve une seule session par ordinateur. Rox et votre terminal la partagent.',
    help_disable:
      'La désactivation de l’extension supprime son outil, son guide et sa section de compte. Vos documents et sessions Rox sont conservés.',
    error_cli_missing:
      'dws n’est pas installé sur cet ordinateur. Rox ne l’installe pas. Installez-le vous-même ou définissez le dossier dans Paramètres.',
    error_cli_not_executable:
      'dws a été trouvé mais ne peut pas être exécuté. Vérifiez les permissions du fichier.',
    error_platform: 'DingTalk n’est pas pris en charge sur cette plateforme.',
    error_no_runtime: 'Choisissez d’abord un ordinateur pour cette extension.',
    error_signed_out:
      'DingTalk n’est pas connecté. Connectez-le depuis la page de l’extension.',
    error_unverified:
      'Impossible de confirmer la connexion DingTalk. Réessayez.',
    error_auth_denied:
      'L’autorisation a été refusée. Rien n’a été écrit et aucune nouvelle connexion n’a été lancée.',
    error_change_not_allowed:
      'Cette action modifie des données. Les modifications ne sont pas autorisées pour cette extension.',
    error_command_failed: 'La commande a échoué.',
    error_timeout: 'La commande ne s’est pas terminée à temps.',
    error_output_too_large: 'La commande a renvoyé plus de 1 Mio.',
    error_revoked: 'L’accès a été révoqué. La commande n’a pas été exécutée.',
  },
  extConnectorFeishu: {
    card_name: 'Documents Feishu / Lark',
    card_summary:
      'Lire et modifier des documents Feishu depuis Rox via lark-cli.',
    card_description:
      'Connectez le compte Feishu ou Lark déjà utilisé par lark-cli sur votre ordinateur. L’agent ouvre les documents auxquels vous avez accès et, après votre autorisation de modification, les édite. Rox n’installe pas lark-cli.',
    tool_run_title: 'Exécuter une action sur un document Feishu',
    adapter_cli_title: 'Adaptateur fournisseur lark-cli',
    setting_bin_dir_label: 'Dossier contenant lark-cli',
    setting_allow_changes_label: 'Autoriser les modifications',
    setting_timeout_label: 'Délai maximal de commande (ms)',
    settings_link_app: 'Associer l’application',
    error_no_app:
      'Aucune application Feishu n’est associée dans lark-cli. Associez d’abord une application.',
    confirm_replace_app:
      'Associer une autre application remplace la configuration lark-cli actuelle et ses sessions connectées.',
    account_title: 'Compte Feishu',
    status_connected: 'Connecté',
    status_disconnected: 'Non connecté',
    status_checking: 'Vérification',
    status_unavailable: 'Indisponible',
    action_connect: 'Connecter Feishu',
    action_sign_out: 'Se déconnecter',
    action_retry: 'Réessayer',
    action_cancel: 'Annuler',
    action_open: 'Ouvrir la page d’autorisation',
    sign_out_body:
      'Cela déconnecte également la CLI dans votre propre terminal sur cet ordinateur.',
    perm_launch:
      'Exécuter la CLI fournisseur lark-cli sur l’ordinateur choisi.',
    perm_read: 'Lire les données visibles par votre compte.',
    perm_write: 'Modifier les données après votre autorisation.',
    perm_connect: 'Connecter et déconnecter le compte.',
    help_shared:
      'La CLI conserve une seule session par ordinateur. Rox et votre terminal la partagent.',
    help_disable:
      'La désactivation de l’extension supprime son outil, son guide et sa section de compte. Vos documents et sessions Rox sont conservés.',
    error_cli_missing:
      'lark-cli n’est pas installé sur cet ordinateur. Rox ne l’installe pas. Installez-le vous-même ou définissez le dossier dans Paramètres.',
    error_cli_not_executable:
      'lark-cli a été trouvé mais ne peut pas être exécuté. Vérifiez les permissions du fichier.',
    error_platform: 'Feishu n’est pas pris en charge sur cette plateforme.',
    error_no_runtime: 'Choisissez d’abord un ordinateur pour cette extension.',
    error_signed_out:
      'Feishu n’est pas connecté. Connectez-le depuis la page de l’extension.',
    error_unverified: 'Impossible de confirmer la connexion Feishu. Réessayez.',
    error_auth_denied:
      'L’autorisation a été refusée. Rien n’a été écrit et aucune nouvelle connexion n’a été lancée.',
    error_change_not_allowed:
      'Cette action modifie des données. Les modifications ne sont pas autorisées pour cette extension.',
    error_command_failed: 'La commande a échoué.',
    error_timeout: 'La commande ne s’est pas terminée à temps.',
    error_output_too_large: 'La commande a renvoyé plus de 1 Mio.',
    error_revoked: 'L’accès a été révoqué. La commande n’a pas été exécutée.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary:
      'Consulter votre planning Tencent Meeting dans Rox via tmeet.',
    card_description:
      'Connectez le compte Tencent Meeting utilisé par tmeet sur votre ordinateur. L’agent liste les réunions du jour dans votre fuseau horaire. Modifier une réunion nécessite votre autorisation distincte. Rox n’installe pas tmeet.',
    tool_run_title: 'Lister ou mettre à jour le planning Tencent Meeting',
    adapter_cli_title: 'Adaptateur fournisseur tmeet',
    setting_bin_dir_label: 'Dossier contenant tmeet',
    setting_allow_changes_label: 'Autoriser les modifications',
    setting_timeout_label: 'Délai maximal de commande (ms)',
    setting_time_zone_label: 'Fuseau horaire pour les listes de réunions',
    detail_connected_as: 'Connecté en tant que {{name}}',
    help_tz:
      'Les horaires sont affichés dans le fuseau horaire de votre profil Rox.',
    account_title: 'Compte Tencent Meeting',
    status_connected: 'Connecté',
    status_disconnected: 'Non connecté',
    status_checking: 'Vérification',
    status_unavailable: 'Indisponible',
    action_connect: 'Connecter Tencent Meeting',
    action_sign_out: 'Se déconnecter',
    action_retry: 'Réessayer',
    action_cancel: 'Annuler',
    action_open: 'Ouvrir la page d’autorisation',
    sign_out_body:
      'Cela déconnecte également la CLI dans votre propre terminal sur cet ordinateur.',
    perm_launch: 'Exécuter la CLI fournisseur tmeet sur l’ordinateur choisi.',
    perm_read: 'Lire les données visibles par votre compte.',
    perm_write: 'Modifier les données après votre autorisation.',
    perm_connect: 'Connecter et déconnecter le compte.',
    help_shared:
      'La CLI conserve une seule session par ordinateur. Rox et votre terminal la partagent.',
    help_disable:
      'La désactivation de l’extension supprime son outil, son guide et sa section de compte. Vos documents et sessions Rox sont conservés.',
    error_cli_missing:
      'tmeet n’est pas installé sur cet ordinateur. Rox ne l’installe pas. Installez-le vous-même ou définissez le dossier dans Paramètres.',
    error_cli_not_executable:
      'tmeet a été trouvé mais ne peut pas être exécuté. Vérifiez les permissions du fichier.',
    error_platform:
      'Tencent Meeting n’est pas pris en charge sur cette plateforme.',
    error_no_runtime: 'Choisissez d’abord un ordinateur pour cette extension.',
    error_signed_out:
      'Tencent Meeting n’est pas connecté. Connectez-le depuis la page de l’extension.',
    error_unverified:
      'Impossible de confirmer la connexion Tencent Meeting. Réessayez.',
    error_auth_denied:
      'L’autorisation a été refusée. Rien n’a été écrit et aucune nouvelle connexion n’a été lancée.',
    error_change_not_allowed:
      'Cette action modifie des données. Les modifications ne sont pas autorisées pour cette extension.',
    error_command_failed: 'La commande a échoué.',
    error_timeout: 'La commande ne s’est pas terminée à temps.',
    error_output_too_large: 'La commande a renvoyé plus de 1 Mio.',
    error_revoked: 'L’accès a été révoqué. La commande n’a pas été exécutée.',
  },
  extConnectorWecom: {
    card_name: 'Annuaire WeCom',
    card_summary:
      'Trouver des collègues dans l’annuaire WeCom depuis Rox via wecom-cli.',
    card_description:
      'Connectez le bot WeCom utilisé par wecom-cli sur votre ordinateur. L’agent recherche dans l’annuaire par nom et affiche le service et le poste de la personne. Rox n’installe pas wecom-cli.',
    tool_run_title: 'Rechercher dans l’annuaire WeCom',
    adapter_cli_title: 'Adaptateur fournisseur wecom-cli',
    setting_bin_dir_label: 'Dossier contenant wecom-cli',
    setting_allow_changes_label: 'Autoriser les modifications',
    setting_timeout_label: 'Délai maximal de commande (ms)',
    help_no_revoke:
      'wecom-cli ne peut pas révoquer son autorisation. La déconnexion bloque immédiatement toute commande dans Rox. La session CLI sur l’ordinateur reste active jusqu’à ce que vous la supprimiez vous-même.',
    action_disconnect: 'Déconnecter',
    action_change_bot: 'Changer de bot',
    account_title: 'Compte WeCom',
    status_connected: 'Connecté',
    status_disconnected: 'Non connecté',
    status_checking: 'Vérification',
    status_unavailable: 'Indisponible',
    action_connect: 'Connecter WeCom',
    action_sign_out: 'Se déconnecter',
    action_retry: 'Réessayer',
    action_cancel: 'Annuler',
    action_open: 'Ouvrir la page d’autorisation',
    sign_out_body:
      'Cela déconnecte également la CLI dans votre propre terminal sur cet ordinateur.',
    perm_launch:
      'Exécuter la CLI fournisseur wecom-cli sur l’ordinateur choisi.',
    perm_read: 'Lire les données visibles par votre compte.',
    perm_write: 'Modifier les données après votre autorisation.',
    perm_connect: 'Connecter et déconnecter le compte WeCom.',
    help_shared:
      'La CLI conserve une seule session par ordinateur. Rox et votre terminal la partagent.',
    help_disable:
      'La désactivation de l’extension supprime son outil, son guide et sa section de compte. Vos documents et sessions Rox sont conservés.',
    error_cli_missing:
      'wecom-cli n’est pas installé sur cet ordinateur. Rox ne l’installe pas. Installez-le vous-même ou définissez le dossier dans Paramètres.',
    error_cli_not_executable:
      'wecom-cli a été trouvé mais ne peut pas être exécuté. Vérifiez les permissions du fichier.',
    error_platform: 'WeCom n’est pas pris en charge sur cette plateforme.',
    error_no_runtime: 'Choisissez d’abord un ordinateur pour cette extension.',
    error_signed_out:
      'WeCom n’est pas connecté. Connectez-le depuis la page de l’extension.',
    error_unverified: 'Impossible de confirmer la connexion WeCom. Réessayez.',
    error_auth_denied:
      'L’autorisation a été refusée. Rien n’a été écrit et aucune nouvelle connexion n’a été lancée.',
    error_change_not_allowed:
      'Cette action modifie des données. Les modifications ne sont pas autorisées pour cette extension.',
    error_command_failed: 'La commande a échoué.',
    error_timeout: 'La commande ne s’est pas terminée à temps.',
    error_output_too_large: 'La commande a renvoyé plus de 1 Mio.',
    error_revoked: 'L’accès a été révoqué. La commande n’a pas été exécutée.',
  },
  extControlPackage: {
    card_name: 'Paquet d’acceptation de contrôle',
    card_summary:
      'Paquet réservé aux tests avec une commande, un volet latéral et un gestionnaire d’événements pour vérifier l’extensibilité de l’hôte.',
    card_description:
      'Se connecte via le Rox Extension SDK standard sans aucun cas particulier côté hôte. Exclu des 50 adaptations curatées du catalogue.',
    listing_task:
      'Vérifier l’enregistrement des commandes, volets et événements, les contrôles d’autorisation et le nettoyage complet.',
    listing_example:
      'Exécuter la commande de ping de contrôle, inspecter le volet latéral, livrer un événement deux fois et désactiver le paquet.',
    listing_first_run: 'Exécuter le ping de contrôle',
    cap_command: 'Enregistre une action dans la palette de commandes',
    cap_panel: 'Affiche un volet latéral sur les documents et les tâches',
    cap_event:
      'Gère object.opened et notification.received de façon idempotente',
    command_ping: 'Contrôle : exécuter la vérification ping',
    command_ping_keyword: 'contrôle ping acceptation',
    panel_title: 'État du paquet de contrôle',
    panel_no_target: 'Aucun objet actif',
    panel_target_label: 'Cible',
    panel_ping_count_label: 'Pings terminés',
    panel_last_marker_label: 'Dernier marqueur',
    panel_event_count_label: 'Événements uniques',
    panel_none: 'Aucun',
    perm_tasks_read_reason:
      'Lit une liste bornée de tâches lors de la commande ping de contrôle pour vérifier l’application des autorisations par l’hôte.',
    setting_marker_prefix_label: 'Préfixe de marqueur',
    setting_marker_prefix_help:
      'Préfixe écrit dans le marqueur ping dans le stockage de l’extension.',
    toast_ping_done: 'Ping de contrôle {{marker}} ({{count}} tâches)',
    diag_not_active: 'Le paquet de contrôle n’est pas actif.',
    diag_permission_missing:
      'La capacité requise tasks.read n’est pas accordée.',
  },
  extConversationGroups: {
    card_name: 'Groupes de conversations',
    card_summary:
      'Trier et regrouper les conversations en sections repliables avec des actions groupées autorisées.',
    card_description:
      'Organise les conversations avec un ordre manuel, des modes de tri et des sections repliables. Exécute des actions groupées sur les conversations sélectionnées en vérifiant les autorisations par élément et en signalant les résultats partiels. L’ordre est conservé après redémarrage par profil.',
    help_overview:
      'Passez l’ordre de tri en Manuel pour glisser les conversations dans un ordre personnalisé, ou sélectionnez plusieurs conversations pour des actions groupées.',
    listing_first_run: 'Ouvrir Groupes de conversations',
    panel_groups: 'Groupes de conversations',
    panel_settings: 'Groupes de conversations',
    action_bulk: 'Action groupée sur les conversations',
    command_collapse_all: 'Replier toutes les sections de conversations',
    perm_sessions_read_reason:
      'Lister les conversations que vous pouvez ouvrir afin de les trier et les regrouper.',
    perm_sessions_write_reason:
      'Archiver, restaurer ou marquer les conversations sélectionnées lorsque vous y êtes autorisé.',
    perm_profile_read_reason:
      'Associer l’ordre enregistré, les groupes personnalisés et les sections repliées au profil actif.',
    'setting_sort-mode_label': 'Ordre de tri',
    'setting_sort-mode_manual': 'Manuel',
    'setting_sort-mode_recent': 'Plus récentes',
    'setting_sort-mode_waiting': 'En attente depuis le plus longtemps',
    'setting_sort-mode_created': 'Date de création',
    'setting_group-by_label': 'Grouper par',
    'setting_group-by_none': 'Aucun',
    'setting_group-by_status': 'État',
    'setting_group-by_type': 'Type',
    'setting_group-by_custom': 'Groupes personnalisés',
    'setting_confirm-bulk_label':
      'Demander avant d’exécuter des actions groupées',
    ui_result_partial:
      '{{done}} effectuées, {{refused}} refusées, {{unchanged}} inchangées',
    ui_ungrouped: 'Non groupées',
    ui_empty: 'Aucune conversation dans cette section',
    error_no_permission: 'Vous ne pouvez pas modifier cette conversation.',
    error_order_not_saved:
      'Impossible d’enregistrer l’ordre des conversations.',
    diag_missing_sessions_read:
      'Groupes de conversations nécessite sessions.read pour lister les conversations.',
    diag_missing_sessions_write:
      'Les actions groupées sont indisponibles car sessions.write est révoquée.',
  },
  extConversationTitles: {
    card_name: 'Titres dynamiques de conversation',
    card_summary:
      'Actualiser les titres automatiques lors d’un changement de sujet tout en préservant les titres manuels.',
    card_description:
      'Lorsque le sujet d’une conversation change, son titre automatique est mis à jour à partir de vos prompts via model.call et sessions.rename. Un titre adapté est conservé mot pour mot, et un titre modifié manuellement n’est jamais écrasé.',
    help_overview:
      'La désactivation de l’extension conserve tous les titres existants et laisse actif le nommage intégré d’après le premier message. Utilisez « Conserver ce titre » pour verrouiller un titre contre les mises à jour automatiques.',
    listing_first_run: 'Actualiser le titre de la conversation maintenant',
    command_refresh_title: 'Actualiser le titre maintenant',
    keyword_title: 'titre',
    keyword_rename: 'renommer',
    action_pin_title: 'Conserver ce titre',
    panel_settings: 'Titres dynamiques de conversation',
    perm_sessions_read_reason:
      'Lire vos messages de prompt pour décider si le titre doit être mis à jour.',
    perm_sessions_write_reason:
      'Renommer les conversations dont le titre a été généré automatiquement.',
    perm_model_call_reason:
      'Demander à un modèle rapide un titre concis lorsque le sujet change.',
    'setting_target-words_label': 'Longueur cible du titre (mots)',
    'setting_target-words_help':
      'Nombre cible de mots pour les titres non-CJK, de 1 à 20.',
    'setting_target-cjk-characters_label':
      'Longueur cible du titre (caractères CJK)',
    'setting_target-cjk-characters_help':
      'Nombre cible de caractères pour les titres CJK, de 2 à 40.',
    'setting_max-input-bytes_label': 'Entrée de prompt maximale (octets)',
    'setting_max-input-bytes_help':
      'Les conversations dépassant cette limite en octets JSON sont ignorées sans troncature.',
    'setting_max-output-tokens_label': 'Nombre maximal de jetons en sortie',
    'setting_max-output-tokens_help':
      'Plafond de jetons pour la réponse du modèle de titre, de 8 à 128.',
    'setting_timeout-ms_label': 'Délai d’expiration du modèle (ms)',
    'setting_timeout-ms_help':
      'Temps d’attente maximal pour un appel de génération de titre, de 1 000 à 60 000 ms.',
    setting_scope_label: 'Où les titres sont actualisés',
    setting_scope_help:
      'Choisissez uniquement les discussions IA classiques ou à la fois les discussions classiques et les sessions d’agents.',
    setting_scope_classic: 'Discussions IA classiques uniquement',
    setting_scope_all: 'Discussions IA classiques et sessions d’agents',
    'setting_min-prompts-before-retitle_label':
      'Nombre minimal de prompts avant actualisation automatique',
    'setting_min-prompts-before-retitle_help':
      'Nombre de prompts utilisateur requis avant le lancement automatique des vérifications de changement de sujet.',
    ui_pinned_badge: 'Titre épinglé (manuel)',
    ui_generated_badge: 'Titre automatique',
    ui_title_updated: 'Titre mis à jour en « {{title}} »',
    ui_title_unchanged: 'Le titre actuel correspond toujours au sujet.',
    ui_title_pinned_toast:
      'Titre verrouillé contre les mises à jour automatiques.',
    ui_diag_ok: 'Titres dynamiques de conversation fonctionne correctement.',
    error_title_pinned:
      'Ce titre a été modifié manuellement et n’est jamais écrasé automatiquement.',
    error_input_too_large:
      'Les prompts dépassent la limite en octets. Le titre reste inchangé.',
    error_not_admitted:
      'Les titres automatiques sont en pause : quota d’utilisation IA atteint.',
    error_empty_title: 'Le modèle a renvoyé un titre vide ou invalide.',
    error_permission_denied:
      'Des autorisations requises (sessions.read, sessions.write, model.call) sont manquantes.',
    error_invalid_settings:
      'Les paramètres de génération de titres dépassent les limites autorisées.',
  },
  extDeepseekChatImport: {
    card_name: 'Importation de discussions DeepSeek',
    card_summary:
      'Téléverser un fichier ZIP d’export DeepSeek dans l’espace de travail de votre choix.',
    card_description:
      'Importez les discussions exportées depuis le site DeepSeek. Chaque conversation devient une discussion Rox avec son titre d’origine, ses questions, son raisonnement, ses liens et ses réponses. Réimporter la même archive n’ajoute aucun doublon.',
    help_overview:
      'La désactivation de l’extension conserve les discussions importées.',
    listing_first_run: 'Importer des discussions DeepSeek',
    command_open_import: 'Importer des discussions DeepSeek',
    panel_import_title: 'Importer des discussions DeepSeek',
    page_settings_title: 'Importation de discussions DeepSeek',
    tool_import_status_title: 'État de l’importation DeepSeek',
    perm_files_read_reason: 'Lire l’archive ZIP d’export que vous choisissez.',
    perm_documents_write_reason:
      'Créer une discussion pour chaque conversation importée dans l’espace de travail choisi.',
    setting_max_sessions_label:
      'Nombre maximal de conversations par importation',
    setting_max_upload_bytes_label: 'Taille maximale de l’archive (octets)',
    setting_max_entry_bytes_label: 'Taille maximale d’une entrée (octets)',
    setting_max_zip_entries_label: 'Nombre maximal d’entrées ZIP',
    setting_max_title_chars_label: 'Longueur maximale du titre de discussion',
    dialog_file: 'Fichier d’export',
    dialog_target: 'Espace de travail',
    dialog_import: 'Importer',
    dialog_progress: 'Importation {{done}}/{{total}}',
    dialog_result:
      '{{imported}} importées. Déjà importées : {{existing}}. Ignorées : {{skipped}}.',
    error_too_large: 'L’archive dépasse la taille maximale autorisée.',
    error_unsafe_path:
      'L’archive contient un chemin de fichier en dehors de l’archive. Rien n’a été importé.',
    error_unreadable_archive: 'Le fichier n’est pas une archive ZIP lisible.',
    error_missing_manifest: 'L’archive ne contient pas manifest.json.',
    error_missing_index: 'L’archive ne contient pas chat_session_index.json.',
    error_unsupported_version:
      'Cette version d’export n’est pas prise en charge.',
    error_no_conversations: 'L’export ne répertorie aucune conversation.',
    error_target_not_found: 'L’espace de travail choisi n’existe plus.',
    error_busy: 'Une autre importation est en cours.',
    error_cancelled: 'L’importation a été annulée.',
  },
  extExternalTaskboard: {
    card_name: 'Tableau de tâches externe',
    card_summary:
      'Tickets GitHub, GitLab, Gitea, Linear et Jira d’un projet sous forme de liste et de tableau kanban.',
    card_description:
      'Associez un outil de suivi externe à un projet et affichez ses tickets en liste ou en tableau kanban avec pagination, mise en cache et état de synchronisation. Changer de compte connecté vide immédiatement toutes les lignes mises en cache. Lecture seule en v0.1.',
    help_overview:
      'Cette version lit les tickets externes sans les modifier. Changer de compte purge les données mises en cache du compte précédent.',
    listing_first_run: 'Ouvrir le tableau de tâches externe',
    panel_board: 'Tâches externes',
    panel_settings: 'Tableau de tâches externe',
    action_link_source: 'Associer un outil de suivi externe',
    command_refresh: 'Actualiser le tableau de tâches externe',
    keyword_taskboard: 'tableau de tâches',
    keyword_kanban: 'kanban',
    tool_list_title: 'Lister les tickets en cache de l’outil de suivi externe',
    adapter_source_title: 'Adaptateur HTTP d’outil de suivi externe',
    perm_tasks_read_reason:
      'Lire les métadonnées des tâches du projet pour associer un outil de suivi externe.',
    perm_sessions_read_reason:
      'Fournir les tâches externes en cache aux sessions d’agents du projet.',
    perm_connections_use_reason:
      'Lire les tickets externes via la connexion d’outil de suivi choisie par l’utilisateur.',
    perm_network_connect_reason:
      'Appeler les API officielles des hôtes autorisés (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Outil de suivi',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'Dépôt GitHub (owner/repo)',
    'setting_gitlab-project_label': 'Projet GitLab (host/group/project)',
    'setting_gitea-repo_label': 'Dépôt Gitea (host/owner/repo)',
    'setting_linear-team-key_label': 'Clé d’équipe Linear',
    'setting_jira-base-url_label':
      'URL du site Jira (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Clé de projet Jira',
    'setting_default-layout_label': 'Disposition par défaut',
    layout_list: 'Liste',
    layout_board: 'Tableau kanban',
    'setting_cache-ttl-minutes_label': 'Durée de vie du cache (minutes)',
    'setting_max-pages-per-sync_label':
      'Nombre maximal de pages par synchronisation',
    category_backlog: 'Backlog',
    category_todo: 'À faire',
    category_in_progress: 'En cours',
    category_in_review: 'En révision',
    category_done: 'Terminé',
    status_idle: 'Inactif',
    status_syncing: 'Synchronisation de la page {{page}}',
    status_ok: 'Synchronisé ({{count}} tickets, {{pages}} pages)',
    status_partial: 'Partiellement synchronisé ({{count}} tickets)',
    status_stale: 'Affichage des données en cache (obsolètes)',
    status_error: 'Échec de la synchronisation',
    error_AUTH_REQUIRED: 'Reconnectez le compte de l’outil de suivi.',
    error_HOST_NOT_GRANTED: 'L’accès à cet hôte n’est pas accordé.',
    error_RATE_LIMITED:
      'Limite de débit de l’outil de suivi atteinte. Réessayez dans {{seconds}} s.',
    error_PAGINATION_LOOP:
      'L’outil de suivi a répété un curseur de pagination. Chargement arrêté.',
    error_JIRA_URL_INVALID:
      'L’URL Jira doit être une adresse HTTPS atlassian.net.',
    error_permission_denied:
      'L’extension n’a pas l’autorisation d’accéder aux tâches.',
    ui_empty: 'Aucun ticket externe en cache pour le moment.',
  },
  extGitWorktrees: {
    card_name: 'Worktrees Git',
    card_summary:
      'Créer et basculer entre des worktrees Git depuis une session.',
    card_description:
      'Demandez à travailler sur une nouvelle branche. L’agent crée un worktree Git séparé, y poursuit le travail et peut revenir au répertoire de travail source. Votre copie de travail actuelle reste intacte.',
    help_overview:
      'La désactivation de l’extension supprime les outils. Les worktrees et branches existants sont conservés.',
    panel_settings: 'Paramètres de Worktrees Git',
    adapter_worktree: 'Adaptateur d’exécution partagé de worktree Git',
    tool_enter_title: 'Entrer dans un worktree Git',
    tool_exit_title: 'Quitter le worktree Git',
    card_worktree_result: 'État du worktree Git',
    badge_worktree_created: 'Worktree créé',
    badge_worktree_entered: 'Worktree actif',
    label_path: 'Chemin',
    label_branch: 'Branche',
    label_base_commit: 'Commit de base',
    perm_sessions_read_reason:
      'Lire la racine du dépôt de la session et l’état du worktree.',
    perm_sessions_write_reason:
      'Déplacer cette session vers le worktree et inversement.',
    perm_process_launch_reason:
      'Exécuter Git sur votre machine pour créer et lister les worktrees.',
    perm_files_write_reason:
      'Écrire la nouvelle copie de travail sous .agents/worktrees dans le dépôt.',
    setting_directory_label: 'Dossier des worktrees dans le dépôt',
    'setting_name-prefix_label': 'Préfixe pour les noms générés',
    'setting_retain-on-archive_label':
      'Conserver les worktrees lorsqu’une session est archivée',
    'setting_timeout-ms_label': 'Délai d’expiration des commandes Git (ms)',
    'setting_max-output-bytes_label': 'Sortie Git maximale (octets)',
    error_already_exists:
      'Une branche ou un dossier portant ce nom existe déjà. Choisissez un autre nom ou entrez dans le worktree existant.',
    error_not_found: 'Aucun worktree portant ce nom n’existe dans ce dépôt.',
    error_not_entered: 'Cette session ne se trouve pas dans un worktree.',
    error_invalid_argument:
      'Le nom du worktree ou la révision de départ n’est pas valide.',
    error_command_failed:
      'Git a signalé une erreur. La branche et le dossier créés jusque-là sont conservés.',
    error_timeout:
      'Git ne s’est pas terminé à temps. Vérifiez le dépôt avant de réessayer.',
    error_executor_unavailable:
      'Cette session n’a aucune machine connectée. Associez une machine dans Paramètres pour utiliser les worktrees.',
  },
  extGithubAgent: {
    card_name: 'GitHub pour les agents',
    card_summary:
      'Connecter des dépôts autorisés, choisir un ticket ou une pull request et transmettre son contexte à un agent.',
    card_description:
      'Affiche les tickets et pull requests des dépôts que vous autorisez. Sélectionnez-en un dans la zone de saisie ou joignez un fragment de diff sélectionné à une session d’agent. Révoquer un dépôt l’efface immédiatement de la recherche et du cache.',
    help_overview:
      'Autorisez au moins un dépôt dans les paramètres. Les tickets et pull requests en cache se synchronisent toutes les 15 minutes et restent limités à la liste autorisée.',
    listing_first_run: 'Ouvrir les éléments GitHub',
    panel_items: 'GitHub',
    panel_settings: 'GitHub pour les agents',
    action_attach_selection: 'Joindre le fragment de diff',
    command_pick_item: 'Choisir un ticket ou une pull request GitHub',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Lister les tickets et pull requests GitHub',
    tool_get_item_title: 'Ouvrir un ticket ou une pull request GitHub',
    tool_send_diff_title: 'Envoyer le fragment de diff à l’agent',
    perm_sessions_read_reason:
      'Lire la session d’agent active pour lier des tickets et pull requests.',
    perm_sessions_start_reason:
      'Démarrer une exécution d’agent avec le ticket, la pull request ou le fragment de diff sélectionné.',
    perm_connections_use_reason:
      'Lire les tickets et pull requests via votre compte GitHub associé.',
    perm_network_connect_reason:
      'Appeler l’API REST GitHub sur api.github.com.',
    'setting_allowed-repos_label': 'Dépôts autorisés',
    'setting_allowed-repos_help':
      'Liste explicite d’entrées owner/repo. Une liste vide ne synchronise rien.',
    'setting_sync-issues_label': 'Synchroniser les tickets',
    'setting_sync-pull-requests_label': 'Synchroniser les pull requests',
    'setting_max-diff-lines_label':
      'Nombre maximal de lignes de fragment de diff',
    'setting_max-diff-lines_help':
      'Nombre maximal de lignes incluses dans un fragment de diff joint (de 20 à 500).',
    ui_empty_allowlist:
      'Aucun dépôt n’est encore autorisé. Ajoutez un dépôt dans les paramètres.',
    ui_empty_items:
      'Aucun ticket ou pull request en cache pour les dépôts autorisés.',
    ui_revoke_repo: 'Révoquer le dépôt',
    ui_send_to_agent: 'Envoyer à l’agent',
    ui_refresh: 'Actualiser',
    ui_diff_attached:
      'Joint {{file}}:{{start}}-{{end}} depuis {{repo}}#{{number}}',
    error_github_not_linked:
      'Connectez d’abord votre compte GitHub dans Paramètres.',
    error_repository_not_allowed:
      'Ce dépôt ne figure pas dans la liste autorisée.',
    error_rate_limited:
      'Limite de débit GitHub atteinte. La synchronisation reprendra automatiquement.',
    error_permission_denied:
      'L’extension n’a pas l’autorisation pour cette action.',
    diag_no_repos_allowed:
      'Aucun dépôt n’est autorisé. Ajoutez au moins une entrée owner/repo.',
    diag_connection_missing:
      'La connexion GitHub ou l’accès réseau n’est pas accordé.',
  },
  extGitlabMergeRequests: {
    card_name: 'Volet GitLab',
    card_summary:
      'Modifications et vérifications des merge requests à côté de la session.',
    card_description:
      'Gardez une merge request GitLab à côté de votre conversation. Consultez son état, les tâches de pipeline et le diff sur le commit de tête actuel. Démarrez une session dans un worktree séparé pour isoler une tâche.',
    help_readonly:
      'La version 1 est en lecture seule. Commentez, approuvez et fusionnez dans GitLab.',
    listing_first_run: 'Ouvrir le volet de merge request GitLab',
    panel_gitlab_mr: 'Merge request GitLab',
    panel_settings: 'Paramètres du volet GitLab',
    action_open_mr: 'Ouvrir la merge request',
    action_start_worktree: 'Démarrer une session dans un worktree',
    action_connect_gitlab: 'Connecter GitLab',
    perm_sessions_read_reason:
      'Trouve les liens de merge requests dans les résultats d’outils de cette session.',
    perm_network_connect_reason:
      'Lit les merge requests, diffs et tâches de pipeline depuis les hôtes GitLab que vous listez.',
    perm_secrets_use_reason:
      'Utilise une référence d’identifiant opaque pour la connexion GitLab. Le jeton est stocké chiffré et jamais exposé.',
    setting_hosts_label: 'Hôtes GitLab',
    setting_hosts_help:
      'Ajoutez un hôte auto-hébergé par son nom, par exemple gitlab.example.com.',
    'setting_timeout-ms_label': 'Délai d’expiration des requêtes (ms)',
    'setting_max-output-bytes_label': 'Taille maximale de réponse (octets)',
    'setting_status-batch-size_label': 'Taille de lot des requêtes d’état',
    'setting_max-concurrent-requests_label':
      'Nombre maximal de requêtes simultanées',
    label_ci_checks: 'Vérifications CI',
    label_changed_files: 'Fichiers modifiés',
    state_no_mr_linked:
      'Aucune merge request GitLab liée à cette session pour le moment.',
    error_unauthenticated:
      'GitLab a rejeté la connexion pour {{host}}. Reconnectez GitLab.',
    error_unavailable: 'GitLab sur {{host}} n’a pas répondu.',
    error_worktree_unavailable:
      'Le fournisseur de worktrees est indisponible. Activez Git worktrees ou réessayez.',
    error_not_found:
      'Cette merge request n’existe pas ou votre compte ne peut pas la voir.',
    error_stale:
      'La merge request a changé. Actualisez pour charger le nouveau commit de tête.',
    error_too_large:
      'Ce diff est trop volumineux pour être affiché ici. Ouvrez-le dans GitLab.',
    error_host_not_configured:
      '{{host}} ne figure pas dans la liste des hôtes GitLab. Ajoutez-le dans les paramètres de l’extension.',
    error_host_conflict:
      '{{host}} est déjà pris en charge par l’intégration GitHub.',
  },
  extImBots: {
    card_name: 'Bots Feishu/Lark et QQ',
    card_summary:
      'Connecter des bots de messagerie aux agents Rox. Chaque discussion dispose de sa propre session.',
    card_description:
      'Créez autant de bots Feishu, Lark et QQ que nécessaire. Chaque bot dispose de sa propre référence secrète opaque, de sa règle d’accès et de son agent. Chaque discussion de chaque bot possède un historique distinct, et une livraison répétée ne produit jamais de seconde réponse.',
    tool_im_reply_title: 'Envoyer une réponse de bot',
    adapter_platform_title: 'Adaptateur de plateforme de bots de messagerie',
    perm_external_connect_reason:
      'Maintenir une connexion à la plateforme de messagerie pour chaque bot.',
    perm_secret_store_reason:
      'Appliquer le secret de chaque bot via une référence opaque sans lire sa valeur.',
    perm_sessions_read_reason:
      'Inspecter les sessions liées à chaque discussion de bot.',
    perm_sessions_start_reason:
      'Laisser l’agent choisi traiter les messages entrants pour chaque bot.',
    setting_dedup_hours_label:
      'Rétention de déduplication des événements (heures)',
    setting_live_channels_label:
      'Activer les canaux Feishu/Lark et QQ en direct',
    page_title: 'Bots',
    action_add: 'Ajouter un bot',
    action_check: 'Vérifier la configuration',
    action_remove: 'Supprimer le bot',
    field_platform: 'Plateforme',
    field_app_id: 'ID d’application',
    field_secret: 'Secret d’application',
    field_access: 'Qui peut parler au bot',
    field_access_owner: 'Moi uniquement',
    field_access_everyone: 'Toute personne pouvant le joindre',
    field_agent: 'Agent',
    state_running: 'Connecté',
    state_stopped: 'Arrêté',
    state_failed: 'Échec de connexion',
    state_simulator: 'Simulateur local',
    error_conflict: 'Un bot avec cet ID d’application existe déjà.',
    error_configuration: 'Les paramètres du bot sont incomplets.',
    error_unavailable: 'Cette plateforme n’est pas disponible.',
    error_live_disabled:
      'Les canaux en direct sont désactivés. Seuls les simulateurs locaux fonctionnent.',
    error_uncertain:
      'La réponse n’a peut-être pas été livrée. Vérifiez la discussion avant de renvoyer.',
    error_permission: 'L’envoi est désactivé pour ce bot.',
    help_sessions:
      'Chaque discussion de chaque bot dispose de sa propre session. Envoyez /new dans la discussion pour recommencer.',
  },
  extInteractiveAnswers: {
    card_name: 'Réponses interactives',
    card_summary:
      'Graphiques et questions à choix dans les réponses des agents.',
    card_description:
      'Les agents répondent avec un graphique ou une question à choix, rendus depuis une vue vérifiée. Votre choix est renvoyé une seule fois à l’agent. Chaque carte dispose d’une version texte, même lorsque cette extension est désactivée.',
    help_text_version:
      'Ouvrez la version texte sous une carte pour lire le même contenu sans la carte.',
    tool_present_title: 'Afficher une réponse interactive',
    perm_sessions_read_reason: 'Lire la session d’agent qui contient la carte.',
    perm_sessions_write_reason: 'Renvoyer la réponse sélectionnée à l’agent.',
    'setting_allow-charts_label': 'Autoriser les graphiques',
    'setting_allow-charts_help':
      'Une fois désactivé, les agents répondent avec du texte et des tableaux au lieu de graphiques.',
    'setting_allow-choices_label': 'Autoriser les questions à choix',
    'setting_allow-choices_help':
      'Une fois désactivé, les agents posent leurs questions en texte et vous répondez dans votre message.',
    error_invalid_input:
      'Cette carte a été rejetée : son contenu n’est pas valide.',
    error_policy_denied:
      'Ce type de carte est désactivé dans les paramètres de l’extension.',
    error_too_late: 'L’agent n’attend plus cette réponse.',
    error_permission_revoked:
      'Impossible d’envoyer les réponses : l’extension n’a plus l’autorisation d’écrire dans les sessions.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary:
      'Trouver des tickets Linear par clé et les ouvrir sous forme de cartes.',
    card_description:
      'Utilise votre compte Linear via le serveur MCP officiel de Linear. Demandez un ticket par sa clé pour obtenir une carte avec son titre, son état et son responsable. Lecture seule dans cette version.',
    help_overview:
      'La désactivation de l’extension conserve votre connexion Linear. Déconnectez-la dans Paramètres → Intégrations.',
    listing_first_run: 'Ouvrir un ticket Linear',
    tool_find_issue_title: 'Trouver un ticket Linear par clé',
    page_settings_title: 'Linear',
    action_open_issue: 'Ouvrir un ticket Linear',
    action_open_in_linear: 'Ouvrir dans Linear',
    perm_connections_use_reason:
      'Appeler Linear via la connexion MCP officielle que vous avez autorisée.',
    perm_sessions_read_reason:
      'Supprimer l’état des tickets en cache lorsqu’une session se ferme ou s’actualise.',
    perm_network_connect_reason:
      'Joindre le point de terminaison MCP hébergé de Linear sur mcp.linear.app.',
    setting_issue_card_fields_label: 'Champs sur la carte de ticket',
    setting_issue_card_fields_help:
      'Liste des champs à afficher séparés par des virgules : state, assignee, priority, labels.',
    field_state: 'État',
    field_assignee: 'Responsable',
    field_priority: 'Priorité',
    status_connected: 'Connecté',
    error_not_connected:
      'Linear n’est pas connecté. Connectez-le dans Paramètres → Intégrations.',
    error_consent_revoked:
      'L’accès à Linear a été révoqué pour cette extension.',
    error_issue_not_found:
      'Aucun ticket avec cette clé n’est visible par votre compte.',
    error_invalid_key: 'Saisissez une clé telle que ENG-123.',
    error_admin_approval_required:
      'Votre espace de travail Linear nécessite l’approbation d’un administrateur pour cette application.',
    error_upstream_unavailable:
      'Le serveur MCP de Linear est actuellement indisponible.',
  },
  extMachineFiles: {
    card_name: 'Fichiers machine',
    card_summary:
      'Parcourir, téléverser et renommer des fichiers dans un répertoire autorisé sur une machine.',
    card_description:
      'Travaillez avec des fichiers sur un ordinateur Rox ou une machine associée dans un répertoire que vous autorisez. Téléversez des fichiers par blocs reprenables, renommez-les, ouvrez-les et transmettez un fichier à l’agent d’une session.',
    help_grant:
      'Choisissez un seul répertoire. L’extension ne peut rien lire ni modifier en dehors.',
    listing_first_run: 'Ouvrir Fichiers machine',
    panel_machine_files: 'Fichiers machine',
    panel_session_files: 'Fichiers de session',
    panel_settings: 'Paramètres de Fichiers machine',
    action_open: 'Ouvrir le fichier',
    action_rename: 'Renommer',
    action_send_to_agent: 'Envoyer à l’agent',
    action_upload: 'Téléverser',
    command_open: 'Ouvrir Fichiers machine',
    adapter_files: 'Adaptateur d’exécution Fichiers machine',
    perm_sessions_read_reason:
      'Vérifier quelle session reçoit une pièce jointe.',
    perm_sessions_write_reason:
      'Joindre un fichier sélectionné au prompt d’une session que vous pouvez modifier.',
    perm_files_read_reason:
      'Lister le répertoire autorisé et ouvrir les fichiers que vous sélectionnez.',
    perm_files_write_reason:
      'Téléverser des fichiers, renommer des entrées et créer des dossiers dans le répertoire autorisé.',
    'setting_show-hidden_label': 'Afficher les fichiers masqués',
    'setting_chunk-size-bytes_label': 'Taille des blocs de téléversement',
    'setting_start-in-session-workspace_label':
      'Ouvrir l’onglet de session dans l’espace de travail de la session',
    state_empty_directory: 'Ce répertoire est vide.',
    toast_renamed: 'Fichier renommé.',
    toast_attached_to_agent: 'Fichier joint à la session d’agent.',
    error_path_escape: 'Ce chemin sort du répertoire autorisé.',
    error_grant_revoked: 'L’accès à ce répertoire a été révoqué.',
    error_name_exists: 'Une entrée portant ce nom existe déjà.',
    error_invalid_name: 'Ce nom n’est pas autorisé.',
    error_machine_offline: 'La machine est hors ligne.',
    error_permission_denied:
      'Autorisation requise pour effectuer cette action.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary:
      'Joindre des pages Notion et lire leurs blocs dans la discussion.',
    card_description:
      'Utilise votre compte Notion via le serveur MCP officiel de Notion. Joignez une page, puis posez des questions sur ses blocs. Rox lit uniquement les pages que vous avez jointes et ne stocke aucun contenu de page.',
    help_overview:
      'Pour copier des pages Notion dans des documents Rox, utilisez Importer dans Paramètres → Intégrations.',
    listing_first_run: 'Joindre une page Notion',
    action_attach_page: 'Joindre une page Notion',
    action_open_in_notion: 'Ouvrir dans Notion',
    action_remove: 'Retirer',
    tool_read_block_title: 'Lire un bloc Notion',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Pages jointes',
    ui_no_attached_pages: 'Aucune page Notion jointe pour le moment.',
    perm_connections_use_reason:
      'Appeler Notion via la connexion MCP officielle que vous avez autorisée.',
    perm_sessions_read_reason:
      'Supprimer les références de session en cache à la fermeture d’une session.',
    perm_network_connect_reason:
      'Joindre le point de terminaison MCP hébergé de Notion sur mcp.notion.com.',
    setting_max_block_bytes_label: 'Taille maximale d’un bloc (octets)',
    setting_max_block_bytes_help:
      'Limite supérieure du texte renvoyé pour la lecture d’un bloc unique (de 1 024 à 65 536).',
    error_not_connected:
      'Notion n’est pas connecté. Connectez-le dans Paramètres → Intégrations.',
    error_consent_revoked:
      'L’accès à Notion a été révoqué pour cette extension.',
    error_page_not_found:
      'Cette page est introuvable ou n’est pas partagée avec votre connexion.',
    error_page_not_attached: 'Joignez la page avant de la lire.',
    error_block_too_large: 'Ce bloc dépasse la limite autorisée.',
    error_upstream_unavailable:
      'Le serveur MCP de Notion est actuellement indisponible.',
  },
  extOfficeReadonly: {
    card_name: 'Documents Office (lecture seule)',
    card_summary:
      'Prévisualiser les fichiers DOCX, XLSX et PPTX sans modifier le fichier source.',
    card_description:
      'Ajoute une visionneuse en lecture seule pour les documents Word (DOCX), Excel (XLSX) et PowerPoint (PPTX), avec édition désactivée et sans session de synchronisation. Les fichiers sources restent strictement inchangés. Les plateformes non prises en charge ouvrent un repli PDF ou un téléchargement.',
    help_overview:
      'Le mode lecture seule ne réécrit jamais le fichier source et ne démarre aucune session d’édition collaborative.',
    listing_first_run: 'Prévisualiser un fichier Office local en lecture seule',
    action_open: 'Ouvrir en lecture seule',
    panel_viewer: 'Visionneuse Office en lecture seule',
    command_open_file: 'Afficher un fichier Office depuis cet ordinateur',
    panel_settings: 'Documents Office',
    tool_inspect_title: 'Inspecter un fichier Office en lecture seule',
    perm_documents_read_reason:
      'Lire les octets du document Office que vous ouvrez en aperçu.',
    perm_files_read_reason:
      'Lire un fichier Office local choisi par l’utilisateur sans l’importer ni le modifier.',
    setting_default_open_label:
      'Mode d’ouverture par défaut des fichiers Office',
    setting_fallback_label:
      'Mode de repli sur les plateformes non prises en charge',
    open_ask: 'Demander à chaque fois',
    open_readonly: 'Aperçu en lecture seule',
    open_editor: 'Éditeur Rox complet',
    fallback_pdf: 'Afficher le repli PDF',
    fallback_download: 'Proposer le téléchargement du fichier',
    badge_readonly: 'Lecture seule',
    ui_fallback_banner: 'Affichage en mode de repli ({{mode}}) : {{reason}}',
    ui_source_hash: 'SHA-256 source : {{hash}}',
    ui_no_document:
      'Sélectionnez un fichier DOCX, XLSX ou PPTX pour le prévisualiser en lecture seule.',
    error_unsupported_platform:
      'Cette plateforme ne peut pas exécuter la visionneuse Office native. Le mode de repli est actif.',
    error_unsupported_format:
      'Seuls les fichiers DOCX, XLSX et PPTX sont pris en charge.',
    error_render_failed:
      'La visionneuse n’a pas pu afficher ce document. Le mode de repli est actif.',
    error_permission: 'L’accès en lecture à ce fichier n’est pas accordé.',
    diag_no_read_permission: 'Ni documents.read ni files.read n’est accordée.',
  },
  extProjectMemory: {
    card_name: 'Mémoire de projet',
    card_summary:
      'Conserver les connaissances à long terme du projet avec leur source, partagées par tous les agents du projet.',
    card_description:
      'Les agents enregistrent des faits, décisions et procédures dans la mémoire du projet courant. Chaque entrée conserve sa source et son auteur. Tout agent du même projet peut la consulter ; les projets voisins ne la voient jamais. Les entrées supprimées sont exclues de toute récupération ultérieure.',
    help_overview:
      'Demandez à un agent de retenir un fait ou utilisez Mémoriser dans le projet sur un message. La mémoire est strictement isolée par projet.',
    listing_first_run: 'Ouvrir la mémoire de projet',
    panel_memory: 'Mémoire de projet',
    panel_settings: 'Mémoire de projet',
    action_remember: 'Mémoriser dans le projet',
    tool_search_title: 'Rechercher dans la mémoire de projet',
    tool_add_title: 'Enregistrer dans la mémoire de projet',
    tool_get_title: 'Lire une entrée de mémoire de projet',
    tool_forget_title: 'Supprimer une entrée de mémoire de projet',
    perm_sessions_read_reason:
      'Identifier le projet de la session active et joindre le catalogue de mémoire de projet.',
    perm_documents_read_reason:
      'Lire les métadonnées du projet pour afficher la mémoire dans un projet.',
    perm_messages_read_reason:
      'Capturer la référence du message sélectionné comme provenance de l’entrée.',
    'setting_inject-catalog_label':
      'Ajouter un résumé de la mémoire aux instructions des agents',
    'setting_catalog-max-chars_label':
      'Taille maximale du résumé de catalogue (caractères)',
    'setting_catalog-max-chars_help':
      'Nombre maximal de caractères injectés dans les instructions des agents (de 500 à 3 900).',
    'setting_agents-may-write_label':
      'Les agents peuvent enregistrer des entrées',
    'setting_max-results_label': 'Limite par défaut des résultats de recherche',
    'setting_max-results_help':
      'Nombre maximal d’entrées renvoyées par appel de recherche par défaut (de 5 à 100).',
    kind_fact: 'Fait',
    kind_preference: 'Préférence',
    kind_decision: 'Décision',
    kind_procedure: 'Procédure',
    kind_episode: 'Épisode',
    kind_reference: 'Référence',
    ui_empty: 'Aucune entrée dans la mémoire de projet pour le moment.',
    ui_open_project_first: 'Ouvrez un projet pour consulter sa mémoire.',
    ui_delete_record: 'Supprimer l’entrée',
    ui_source_label: 'Source : {{source}}',
    error_project_context_required:
      'Ouvrez un projet pour utiliser la mémoire de projet.',
    error_name_exists: 'Une entrée portant ce nom existe déjà dans le projet.',
    error_not_found_in_scope: 'Entrée de mémoire introuvable dans ce projet.',
    error_secret_detected:
      'Le texte ressemble à un secret. Rien n’a été enregistré.',
    error_unsafe_content:
      'Le texte ressemble à une injection de prompt. Rien n’a été enregistré.',
    error_version_conflict:
      'L’entrée a été modifiée en parallèle. Relisez-la et réessayez.',
    error_permission_denied:
      'L’extension n’a pas l’autorisation pour cette action.',
  },
  extProviderLimits: {
    card_name: 'Limites des fournisseurs',
    card_summary:
      'Quota restant, source et heure de réinitialisation par fournisseur.',
    card_description:
      'Affiche côte à côte le quota de chaque fournisseur connecté dans un bandeau compact avec le pourcentage restant, la source du relevé et l’heure de réinitialisation. Lorsqu’un fournisseur n’a aucun relevé, une valeur inconnue et l’heure de dernière mise à jour s’affichent au lieu d’inventer zéro.',
    help_overview:
      'Un fournisseur affiche Inconnu tant qu’aucun relevé n’a été reçu. Les identifiants API sont référencés uniquement via une référence secrète opaque gérée par l’hôte.',
    listing_first_run: 'Ouvrir le bandeau des limites des fournisseurs',
    panel_limits: 'Limites des fournisseurs',
    panel_settings: 'Limites des fournisseurs',
    command_refresh: 'Actualiser les limites des fournisseurs',
    perm_connections_use_reason:
      'Lister les fournisseurs connectés et lire leurs instantanés de quota.',
    perm_network_connect_reason:
      'Lire le solde du compte DeepSeek depuis api.deepseek.com.',
    perm_secrets_use_reason:
      'Autoriser la requête de solde via une référence secrète opaque appliquée par l’hôte. L’extension ne voit jamais le secret.',
    setting_compact_window_label: 'Fenêtre en vue compacte',
    setting_warn_at_label: 'Seuil d’avertissement (%)',
    setting_deepseek_ref_label: 'Référence secrète DeepSeek',
    setting_deepseek_ref_help:
      'ID de référence secrète opaque géré par Rox ; les clés brutes sont rejetées.',
    setting_deepseek_budget_label: 'Budget de recharge DeepSeek (USD)',
    window_weekly: 'Hebdomadaire',
    window_five_hour: 'Cinq heures',
    value_unknown: 'Inconnu',
    value_left: '{{percent}} % restants',
    value_resets: 'Réinitialisation : {{time}}',
    value_last_update: 'Dernière mise à jour : {{time}}',
    value_never: 'jamais',
    value_source: 'Source : {{source}}',
    level_normal: 'Normal',
    level_warn: 'Avertissement',
    level_critical: 'Critique',
    level_unknown: 'Inconnu',
    error_key_rejected: 'Le fournisseur a rejeté l’identifiant.',
    error_no_permission:
      'L’accès réseau ou aux secrets pour ce fournisseur n’est pas accordé.',
    error_unreachable:
      'Le fournisseur n’a pas répondu. Affichage du dernier relevé connu.',
    diag_no_permissions:
      'Aucune autorisation de lecture des fournisseurs n’est accordée.',
    diag_raw_secret_rejected:
      'La référence configurée ressemble à une clé API brute au lieu d’une référence opaque au secret.',
    ui_refresh_done: 'Limites des fournisseurs actualisées',
    ui_no_providers: 'Aucun fournisseur connecté configuré',
  },
  extRalphLoops: {
    card_name: 'Boucles Ralph',
    card_summary: 'Un nouveau sous-agent pour chaque itération.',
    card_description:
      'Lancez une boucle Ralph avec un objectif. Rox démarre un nouvel agent à chaque passe avec uniquement l’objectif et le rapport borné précédent. La boucle se termine en cas d’achèvement, de blocage, de limite de passes ou d’arrêt anticipé.',
    help_overview:
      'L’achèvement repose sur le rapport de l’exécutant. Chaque passe démarre une session d’agent isolée et compte dans le budget global de passes.',
    listing_task: 'Exécuter des itérations Ralph avec un nouvel agent',
    listing_example:
      'Exécuter deux passes explicites avec des sessions de sous-agents distinctes, application du budget global et arrêt anticipé.',
    listing_cap_fresh_agent:
      'Nouvelle session de sous-agent isolée à chaque passe',
    listing_cap_budget:
      'Plafond global de passes et rapports de passation bornés',
    listing_cap_stop:
      'L’arrêt anticipé interrompt la passe active et empêche les suivantes',
    listing_first_run: 'Arrêter la boucle Ralph active',
    kw_ralph: 'ralph',
    kw_loop: 'boucle',
    kw_iteration: 'itération',
    kw_stop: 'arrêter',
    tool_ralph_title: 'Exécuter une boucle Ralph',
    tool_ralph_report_title: 'Soumettre un rapport de passe Ralph',
    command_stop_ralph: 'Arrêter la boucle Ralph',
    panel_settings: 'Boucles Ralph',
    perm_sessions_read_reason:
      'Lire les informations de la session appelante et les rapports de passes.',
    perm_sessions_start_reason:
      'Démarrer une nouvelle session d’agent par passe jusqu’à la limite configurée.',
    perm_sessions_write_reason:
      'Arrêter les sessions de passes actives démarrées par cette boucle.',
    perm_agents_delegate_reason:
      'Déléguer des passes d’itération isolées depuis la session active.',
    'setting_max-rounds_label': 'Limite de passes',
    'setting_max-rounds_help':
      'Nombre de passes par défaut et plafond maximal pouvant être demandé par une requête (1-256).',
    'setting_max-handoff-chars_label':
      'Longueur maximale du rapport de passation (caractères)',
    'setting_max-handoff-chars_help':
      'Plus grand rapport structuré transmis entre deux passes consécutives.',
    'setting_max-result-chars_label':
      'Longueur maximale du résultat final (caractères)',
    'setting_max-result-chars_help':
      'Limite supérieure du résultat final sérialisé de Ralph.',
    'setting_agent-id_label': 'Agent de passe',
    'setting_agent-id_help':
      'Laissez vide pour utiliser l’agent de la session appelante.',
    ui_status_running: 'En cours (passe {{rounds}})',
    ui_status_complete: 'Terminé (tours : {{rounds}})',
    ui_status_blocked: 'Bloqué (tours : {{rounds}})',
    'ui_status_budget-limited': 'Limite de tours atteinte : {{rounds}}',
    ui_status_aborted: 'Arrêtée à la passe {{rounds}}',
    'ui_status_round-failed': 'La passe {{rounds}} a échoué sans rapport',
    ui_agents_started: 'Nouvelles sessions démarrées : {{count}}',
    ui_stop: 'Arrêter',
    ui_stop_requested: 'Arrêt demandé pour la boucle Ralph active.',
    ui_no_active_run: 'Aucune boucle Ralph active à arrêter.',
    aria_ralph_card: 'État d’exécution de la boucle Ralph',
    aria_stop_ralph: 'Arrêter cette boucle Ralph',
    aria_settings_page: 'Paramètres des Boucles Ralph',
    diag_sessions_read_missing: 'L’autorisation sessions.read est révoquée.',
    diag_sessions_start_missing: 'L’autorisation sessions.start est révoquée.',
    diag_sessions_write_missing: 'L’autorisation sessions.write est révoquée.',
    diag_max_rounds_invalid:
      'La limite de passes doit être un entier compris entre 1 et 256.',
    error_round_failed: 'La passe {{round}} s’est terminée sans rapport.',
    error_invalid_result:
      'Une passe a renvoyé un rapport non conforme au schéma.',
    error_args_invalid:
      'L’objectif est vide ou la limite de tours est hors de 1..{{max}}.',
    error_aborted: 'La boucle Ralph a été arrêtée.',
  },
  extReadAloud: {
    card_name: 'Lecture à voix haute',
    card_summary:
      'Écouter une seule réponse d’assistant et arrêter la lecture à tout moment.',
    card_description:
      'Ajoute des commandes Lire à voix haute et Arrêter la lecture pour les réponses d’assistant terminées. Seul le texte visible de la réponse sélectionnée est envoyé au synthétiseur — les messages voisins, blocs de code, tableaux, appels d’outils, raisonnements et champs masqués ne sont jamais envoyés.',
    help_overview:
      'Les voix de l’appareil gardent la synthèse vocale sur votre machine. Les voix cloud Rox nécessitent une autorisation explicite.',
    listing_first_run: 'Arrêter la lecture à voix haute en cours',
    action_read: 'Lire à voix haute',
    action_stop: 'Arrêter la lecture',
    panel_settings: 'Lecture à voix haute',
    tool_plan_title: 'Planifier les segments vocaux d’un message',
    perm_messages_read_reason:
      'Lire le texte visible de la seule réponse d’assistant que vous avez sélectionnée.',
    perm_connections_use_reason:
      'Synthétiser la voix à l’aide des voix cloud Rox lorsqu’elles sont activées.',
    setting_synthesizer_label: 'Source vocale',
    setting_voice_label: 'Voix',
    setting_segment_seconds_label: 'Durée cible des segments (secondes)',
    synth_device: 'Cet appareil',
    synth_cloud: 'Cloud Rox',
    error_permission:
      'La lecture est désactivée. Autorisez l’accès à la réponse sélectionnée.',
    error_unavailable:
      'Aucune voix de synthèse n’est disponible sur cet appareil.',
    error_synthesis:
      'La synthèse vocale a échoué. Cliquez à nouveau pour réessayer.',
    diag_missing_message_read:
      'L’autorisation messages.read n’est pas accordée ; la lecture à voix haute ne peut pas lire les réponses.',
    ui_stopped: 'Lecture à voix haute arrêtée',
    ui_started: 'Lecture de la réponse à voix haute',
  },
  extRussianGlossary: {
    card_name: 'Explications en russe',
    card_summary:
      'Glossaire russe local pour les commandes et astuces des extensions tierces avec comparaison original / russe.',
    card_description:
      'Affiche une explication locale en russe à côté de la formulation anglaise d’origine pour les descriptions, commandes et astuces des extensions tierces. Les commandes, options, chemins et noms de produits restent inchangés. Le russe intégré de Rox ne dépend pas de cette extension, et aucun journal, champ, message ou code n’est jamais envoyé à un traducteur.',
    help_overview:
      'Cette extension ne déclare aucune autorisation réseau. Toutes les consultations du glossaire restent locales dans votre profil.',
    listing_first_run: 'Ouvrir le Glossaire russe',
    panel_glossary: 'Explications en russe',
    panel_settings: 'Explications en russe',
    command_lookup: 'Consulter une explication en russe',
    tool_glossary_lookup_title: 'Consulter une entrée du glossaire russe',
    setting_enabled_label:
      'Afficher les explications en russe sur les cartes tierces',
    'setting_show-original-first_label':
      'Afficher le texte d’origine avant la formulation en russe',
    setting_preserve_label: 'Noms supplémentaires à conserver inchangés',
    setting_preserve_help:
      'Un identifiant ou nom de marque par ligne (max 2 000 caractères).',
    ui_original_label: 'Original',
    ui_russian_label: 'Explication en russe',
    ui_no_translation: 'Aucune explication locale en russe pour le moment',
    ui_privacy_note:
      'Glossaire local uniquement : zéro accès réseau ; journaux, champs, messages et code sont exclus.',
    error_not_eligible:
      'Source exclue : journaux, champs de formulaire, messages de discussion et code ne sont jamais traduits.',
    error_fragment_lost:
      'La formulation en russe a omis une commande ou un nom protégé et a été rejetée.',
    error_entry_too_long:
      'Le texte du glossaire est limité à 2 400 caractères.',
    diag_disabled_by_setting:
      'Les explications en russe sont en pause dans les paramètres de l’extension.',
  },
  extSessionCollab: {
    card_name: 'Sessions partagées',
    card_summary:
      'Partage en lecture seule, écriture limitée et fork pour les sessions d’agents.',
    card_description:
      'Partagez une session d’agent avec un collaborateur en lecture seule ou en écriture limitée, et contrôlez séparément s’il peut créer sa propre copie. La révocation de l’accès ferme son flux et bloque immédiatement tout nouvel accès.',
    help_overview:
      'Ouvrez « Collaborer » sur une session qui vous appartient pour gérer les niveaux d’accès, l’autorisation de fork et l’historique d’audit. La désactivation de l’extension retire les commandes de collaboration tout en préservant le partage de base et les copies existantes.',
    listing_first_run: 'Créer ma copie d’une session partagée',
    action_collaborate: 'Collaborer',
    panel_collab: 'Collaboration sur la session',
    panel_settings: 'Sessions partagées',
    command_fork_session: 'Créer ma copie (fork de session)',
    keyword_fork: 'fork',
    keyword_share: 'partager',
    tool_collab_status_title: 'Vérifier l’état de collaboration',
    perm_sessions_read_reason:
      'Lire la session et lister les personnes qui y ont accès.',
    perm_sessions_write_reason:
      'Mettre à jour les niveaux de partage, révoquer l’accès ou envoyer des prompts en écriture limitée.',
    perm_sessions_start_reason:
      'Créer votre propre copie d’une session partagée lorsque le fork est autorisé.',
    'setting_default-tier_label': 'Niveau d’accès par défaut',
    'setting_default-tier_help':
      'Niveau d’accès initial lors du partage d’une session.',
    'setting_allow-fork-by-default_label':
      'Autoriser la création d’une copie par défaut',
    'setting_allow-fork-by-default_help':
      'Détermine si les nouveaux partages permettent aux collaborateurs de créer un fork de l’historique terminé.',
    'setting_share-ttl-hours_label':
      'Expiration par défaut du partage (heures)',
    'setting_share-ttl-hours_help':
      'Nombre d’heures avant expiration automatique d’un partage (0 signifie sans expiration, max 720).',
    'setting_max-active-shares_label':
      'Nombre maximal de partages actifs par session',
    'setting_max-active-shares_help':
      'Limite supérieure de collaborateurs actifs par session, de 1 à 100.',
    tier_view: 'Lecture seule',
    tier_write: 'Écriture limitée',
    switch_fork: 'Autoriser la création d’une copie',
    action_grant: 'Partager l’accès',
    action_fork: 'Créer ma copie',
    action_revoke: 'Révoquer l’accès',
    ui_user_placeholder: 'Identifiant utilisateur du collaborateur…',
    ui_user_aria: 'Identifiant utilisateur du collaborateur',
    ui_shares_heading: 'Collaborateurs actifs',
    ui_no_shares: 'Aucun partage actif pour cette session.',
    ui_audit_heading: 'Journal d’audit des accès',
    ui_no_audit: 'Aucun événement d’audit enregistré pour le moment.',
    ui_open_session_first:
      'Ouvrez une session d’agent pour gérer la collaboration.',
    ui_fork_allowed_badge: 'Fork autorisé',
    ui_fork_blocked_badge: 'Fork désactivé',
    ui_diag_ok: 'Sessions partagées fonctionne correctement.',
    error_write_refused: 'Ce partage est en lecture seule.',
    error_fork_refused: 'Le propriétaire n’a pas autorisé les copies.',
    error_revoked: 'L’accès à cette session a été révoqué.',
    error_expired: 'Ce partage a expiré.',
    error_permission_denied:
      'Les autorisations de session requises pour la collaboration sont manquantes.',
    error_invalid_settings:
      'Les paramètres de collaboration dépassent les limites autorisées.',
  },
  extSessionEnvironment: {
    card_name: 'Environnement de session',
    card_summary:
      'Exécuter les appels d’outils d’une session sur un hôte SSH autorisé dans un répertoire choisi.',
    card_description:
      'Ajoute un sélecteur d’hôte SSH et de répertoire de travail aux sessions d’agents. Les alias d’hôtes doivent figurer explicitement dans la liste autorisée et leurs clés SSH être épinglées. En cas de déconnexion, les appels d’outils échouent proprement et rien ne bascule jamais en exécution locale.',
    help_overview:
      'Ajoutez des alias d’hôtes SSH et des empreintes SHA256 dans les paramètres. Si la liaison SSH tombe, la session reste associée à cet hôte et refuse toute exécution jusqu’à reconnexion ou effacement par vos soins.',
    listing_first_run: 'Inspecter le volet Environnement de session',
    adapter_ssh_env: 'Exécuteur d’environnement de session SSH',
    action_choose_env: 'Choisir un environnement SSH',
    panel_environment: 'Environnement de session',
    panel_settings: 'Hôtes SSH',
    perm_sessions_read_reason:
      'Lire la session d’agent active et sa sélection d’environnement.',
    perm_sessions_write_reason:
      'Enregistrer l’hôte SSH et le répertoire choisis sur la session.',
    perm_process_launch_reason:
      'Appeler le client OpenSSH local sur l’ordinateur associé.',
    perm_network_connect_reason:
      'Ouvrir une connexion SSH uniquement vers les hôtes de la liste autorisée.',
    perm_files_read_reason:
      'Lire les alias d’hôtes depuis votre configuration SSH sur demande.',
    setting_hosts_label: 'Alias d’hôtes SSH autorisés',
    setting_hosts_help:
      'Alias SSH autorisés à la sélection, séparés par des virgules. Vide signifie aucun.',
    setting_host_keys_label: 'Clés d’hôtes SSH épinglées',
    setting_host_keys_help:
      'Entrées host=SHA256:... séparées par des points-virgules.',
    setting_connect_timeout_label: 'Délai d’expiration de connexion (ms)',
    label_local_machine: 'Machine locale',
    ui_host: 'Hôte : {{host}}',
    ui_cwd: 'Répertoire : {{cwd}}',
    ui_status_connected: 'Connecté',
    ui_status_disconnected: 'Déconnecté (aucun repli local)',
    ui_status_revoked: 'Bail révoqué',
    error_unreachable:
      'Impossible de joindre {{host}}. Rien n’a été exécuté localement.',
    error_host_key:
      'La clé SSH de {{host}} est inconnue ou a changé. Vérifiez d’abord l’empreinte.',
    error_not_directory: '{{host}} ne contient pas ce répertoire.',
    error_unknown_host:
      'L’hôte {{host}} ne figure pas dans la liste autorisée.',
    diag_no_hosts: 'Aucun hôte SSH n’est encore dans la liste autorisée.',
    diag_missing_ssh_perms:
      'Les autorisations d’exécution SSH (process.launch / network.connect) ne sont pas accordées.',
    ui_selected_toast: 'Environnement de session mis à jour',
  },
  extSessionHandoff: {
    card_name: 'Transfert de session',
    card_summary:
      'Transmettre une partie sélectionnée d’une session à un autre agent ou une autre machine, avec un lien vers l’original.',
    card_description:
      'Poursuivez le travail dans une nouvelle session sur un autre fournisseur ou une autre machine. Choisissez la plage de tours, vérifiez ce qui est inclus et exclu, puis confirmez. La réexécution ne crée aucun doublon, et les identifiants ou fichiers non autorisés sont toujours exclus.',
    help_overview:
      'L’aperçu affiche chaque identifiant exclu et chaque pièce jointe inaccessible avant la confirmation du transfert.',
    listing_first_run: 'Démarrer un transfert de session',
    panel_handoff: 'Transférer',
    panel_settings: 'Transfert de session',
    action_handoff_up_to_here: 'Transférer jusqu’ici',
    command_start_handoff: 'Transférer une plage de session',
    keyword_handoff: 'transfert',
    keyword_transfer: 'passation',
    tool_preview_title: 'Prévisualiser le transfert de session',
    tool_start_title: 'Démarrer le transfert de session confirmé',
    perm_sessions_read_reason:
      'Lire la plage de tours sélectionnée de la session source pour préparer le document de transfert.',
    perm_sessions_start_reason:
      'Ouvrir la session réceptrice sur l’agent ou la machine choisi.',
    perm_files_read_reason:
      'Joindre les fichiers de la plage sélectionnée que vous êtes autorisé à ouvrir.',
    'setting_default-target-agent_label': 'Agent cible par défaut',
    'setting_include-tool-output_label':
      'Inclure la sortie des outils dans le document de transfert',
    'setting_max-document-chars_label':
      'Taille maximale du document de transfert (caractères)',
    'setting_require-explicit-confirmation_label':
      'Exiger une confirmation explicite avant de créer la session cible',
    preview_title: 'Vérifier le transfert',
    preview_excluded: 'Exclus',
    preview_confirm: 'Confirmer le transfert',
    status_created: 'Transférée',
    status_picked_up: 'Prise en charge',
    status_failed: 'Non prise en charge',
    card_from: 'Suite de {{session}}',
    card_to: 'Poursuivie dans {{session}}',
    excluded_credential: 'Ressemble à un identifiant',
    excluded_no_access: 'Aucun accès à ce fichier',
    excluded_too_large:
      'Tronqué pour respecter la limite de taille du document',
    error_confirmation_required:
      'Une confirmation explicite de l’utilisateur est requise avant le transfert.',
    error_permission_denied:
      'L’extension n’a pas l’autorisation pour ce transfert.',
  },
  extSessionResume: {
    card_name: 'Reprise de session',
    card_summary: 'Poursuit un tour interrompu par un redémarrage.',
    card_description:
      'Lorsqu’un redémarrage interrompt un agent en plein tour, Rox poursuit ce tour automatiquement une seule fois. Si le même tour échoue une seconde fois, Rox demande une confirmation manuelle explicite afin d’éviter toute boucle infinie.',
    help_overview:
      'La reprise automatique s’exécute au plus une fois par chaîne d’interruption. Après un second échec, vous choisissez quelles sessions poursuivre ou ignorer.',
    listing_task: 'Récupérer les tours interrompus après un redémarrage',
    listing_example:
      'Reprendre automatiquement un tour interrompu une fois et demander confirmation après un second échec.',
    listing_cap_auto_once:
      'Récupération automatique idempotente une seule fois après un redémarrage',
    listing_cap_no_loop:
      'Un second échec exige une confirmation manuelle explicite (aucune boucle infinie)',
    listing_cap_recovery_card:
      'Carte de récupération pour poursuivre les sessions sélectionnées ou les ignorer',
    listing_first_run: 'Poursuivre les sessions interrompues',
    kw_resume: 'reprendre',
    kw_recovery: 'récupération',
    kw_restart: 'redémarrage',
    tool_resume_status_title: 'État de reprise de session',
    panel_recovery: 'Sessions interrompues',
    panel_settings: 'Reprise de session',
    command_continue_interrupted: 'Poursuivre les sessions interrompues',
    perm_sessions_read_reason:
      'Trouver les sessions dont le dernier tour a été interrompu par un redémarrage.',
    perm_sessions_write_reason:
      'Envoyer un prompt de continuation pour reprendre une session interrompue.',
    setting_policy_label: 'Après un redémarrage',
    setting_policy_help:
      'Action à effectuer lorsqu’un tour de session est interrompu pour la première fois.',
    setting_policy_resume: 'Poursuivre automatiquement une fois',
    setting_policy_ask: 'Me demander avant de poursuivre',
    setting_policy_off: 'Ne rien faire',
    'setting_repeat-policy_label': 'Après un second échec',
    'setting_repeat-policy_help':
      'Action à effectuer si un tour repris est de nouveau interrompu.',
    'setting_repeat-policy_ask': 'Exiger une confirmation explicite',
    'setting_repeat-policy_off': 'Arrêter et effacer le marqueur',
    setting_concurrency_label: 'Restaurations simultanées',
    setting_concurrency_help:
      'Nombre maximal de sessions interrompues reprises en même temps (1-4).',
    'setting_selection-limit_label': 'Limite de sélection individuelle',
    'setting_selection-limit_help':
      'Nombre maximal de sessions listées individuellement dans la carte de récupération (1-50).',
    ui_card_title: 'Poursuivre les sessions interrompues ?',
    ui_card_continue: 'Poursuivre la sélection',
    ui_card_dismiss: 'Ne pas poursuivre',
    ui_no_interrupted: 'Aucune session interrompue en attente de récupération.',
    ui_resume_confirmed:
      'Sessions sélectionnées mises en file d’attente pour reprise.',
    ui_resume_dismissed: 'Sessions interrompues ignorées.',
    'ui_status_awaiting-decision': 'En attente de confirmation',
    ui_status_queued: 'En file d’attente',
    ui_status_resuming: 'Reprise en cours',
    ui_status_resumed: 'Reprise effectuée',
    ui_status_failed: 'Impossible de poursuivre',
    aria_recovery_card: 'Carte de décision de récupération de session',
    aria_recovery_panel: 'Volet latéral Sessions interrompues',
    aria_settings_page: 'Paramètres de Reprise de session',
    aria_select_session: 'Sélectionner la session {{title}} à poursuivre',
    aria_continue_selected:
      'Poursuivre les sessions interrompues sélectionnées',
    aria_dismiss_all: 'Ne pas poursuivre les sessions interrompues',
    diag_sessions_read_missing: 'L’autorisation sessions.read est révoquée.',
    diag_sessions_write_missing:
      'L’autorisation sessions.write est révoquée ; les sessions ne peuvent pas être reprises.',
    diag_concurrency_invalid:
      'Les restaurations simultanées doivent être un entier compris entre 1 et 4.',
    error_busy: 'La session est déjà en cours d’exécution.',
    error_failed: 'Impossible de poursuivre : {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Recherche de sessions',
    card_summary:
      'Retrouver d’anciennes sessions d’agents par expression, dans la limite de vos accès.',
    card_description:
      'Vous permet, ainsi qu’à l’agent, de rechercher des sessions antérieures par expression et d’accéder directement au message correspondant. Les résultats et suggestions d’autocomplétion proviennent uniquement des sessions que vous pouvez déjà ouvrir.',
    help_overview:
      'Utilisez la commande de recherche ou laissez l’agent appeler les outils de recherche de sessions. Les sessions étrangères n’apparaissent jamais dans les résultats ni les suggestions, et la recherche intégrée de Rox reste disponible si l’extension est désactivée.',
    listing_first_run: 'Ouvrir la recherche de sessions',
    panel_results: 'Recherche de sessions',
    panel_settings: 'Recherche de sessions',
    command_open_search: 'Rechercher dans les sessions passées',
    keyword_search: 'rechercher',
    keyword_history: 'historique',
    tool_session_search_title: 'Rechercher dans les sessions passées',
    tool_session_event_search_title: 'Rechercher dans les messages de session',
    tool_session_event_read_title: 'Lire le message correspondant',
    perm_sessions_read_reason:
      'Retrouver d’anciens messages par expression dans les sessions que vous pouvez déjà ouvrir.',
    'setting_max-search-results_label': 'Nombre maximal de résultats',
    'setting_max-search-results_help':
      'Limite supérieure de correspondances renvoyées par requête, de 1 à 100.',
    'setting_search-timeout-ms_label':
      'Délai d’expiration de la recherche (ms)',
    'setting_search-timeout-ms_help':
      'Temps d’attente maximal pour les résultats de recherche, de 1 000 à 30 000 ms.',
    setting_scope_label: 'Portée de recherche',
    setting_scope_help:
      'Limiter les correspondances au projet courant ou rechercher dans toutes les sessions accessibles.',
    setting_scope_same_project: 'Même projet uniquement',
    setting_scope_all_accessible: 'Toutes les sessions accessibles',
    'setting_highlight-context-lines_label':
      'Lignes de contexte autour de la correspondance',
    'setting_highlight-context-lines_help':
      'Nombre de lignes environnantes affichées dans les aperçus, de 1 à 10.',
    ui_query_placeholder: 'Rechercher des messages dans les sessions passées…',
    ui_query_aria: 'Rechercher dans les sessions passées par expression',
    ui_search_button: 'Rechercher',
    ui_suggestions_label: 'Suggestions',
    ui_results_count: '{{count}} correspondances',
    ui_jump_to_message: 'Aller au message',
    ui_selected_message: 'Message {{messageId}} sélectionné dans {{sessionId}}',
    ui_empty_results:
      'Aucun résultat. Affinez l’expression ou élargissez la portée.',
    ui_capped_results: 'Trop de résultats. Affinez l’expression.',
    ui_recent_queries: 'Recherches récentes',
    ui_clear_recent: 'Effacer les recherches récentes',
    ui_scope_badge: 'Portée : {{scope}}',
    ui_diag_ok: 'Recherche de sessions fonctionne correctement.',
    error_not_found: 'Aucun résultat ou session indisponible.',
    error_permission_denied:
      'L’autorisation de lecture des sessions est requise pour rechercher dans les sessions passées.',
    error_invalid_settings:
      'Les paramètres de recherche dépassent les limites autorisées.',
  },
  extSharedNotes: {
    card_name: 'Notes partagées',
    card_summary:
      'Modifier des notes Markdown dans les conversations et réviser les modifications des agents avant application.',
    card_description:
      'Ajoute une carte de note Markdown modifiable dans les conversations et un volet latéral de propositions. Les agents proposent des modifications par bloc au lieu d’écraser directement le texte. Plusieurs participants peuvent accepter des propositions indépendantes et annuler la dernière modification sans perdre les autres.',
    help_overview:
      'Ouvrez une note ou demandez à un agent de proposer des modifications. Acceptez, rejetez, annulez ou rétablissez chaque modification de bloc indépendamment.',
    listing_first_run: 'Ouvrir les notes partagées',
    panel_proposals: 'Propositions de modification',
    panel_settings: 'Notes partagées',
    action_review_proposals: 'Réviser les propositions de modification',
    command_open_notes: 'Ouvrir les notes partagées',
    tool_notes_read_title: 'Lire une note partagée',
    tool_notes_propose_title: 'Proposer une modification de note',
    tool_notes_resolve_title: 'Résoudre une proposition de note',
    perm_sessions_read_reason:
      'Lire le contexte de la session active pour joindre les cartes de notes et vérifier les accès.',
    perm_messages_write_reason:
      'Insérer ou mettre à jour la carte de note partagée dans la conversation.',
    perm_documents_read_reason:
      'Lire les documents Markdown pour calculer les différences par bloc des propositions.',
    perm_documents_write_reason:
      'Appliquer une modification proposée à un document uniquement après votre acceptation.',
    'setting_agent-edits-require-review_label':
      'Les modifications des agents nécessitent une révision',
    'setting_agent-edits-require-review_help':
      'Conserver les modifications des agents en tant que propositions jusqu’à ce qu’un participant les accepte.',
    'setting_autosave-delay-ms_label':
      'Délai d’enregistrement automatique (ms)',
    'setting_max-proposal-bytes_label':
      'Taille maximale d’une proposition (octets)',
    ui_accept: 'Accepter',
    ui_reject: 'Rejeter',
    ui_undo: 'Annuler',
    ui_redo: 'Rétablir',
    ui_status_pending: 'Proposée',
    ui_status_accepted: 'Acceptée',
    ui_status_rejected: 'Rejetée',
    ui_status_undone: 'Annulée',
    ui_empty:
      'Aucune proposition de modification pour cette note pour le moment',
    ui_resolved_by: 'Résolue par {{actor}}',
    error_proposal_stale:
      'La note a changé après la création de cette proposition.',
    error_proposal_not_pending: 'Cette proposition n’est plus en attente.',
    error_version_conflict:
      'La proposition a changé. Rechargez-la avant de continuer.',
    error_nothing_to_undo:
      'Cette proposition n’a aucune modification acceptée à annuler.',
    error_undo_conflict:
      'Une modification ultérieure a modifié le même bloc. L’annulation sélective est bloquée.',
    error_forbidden: 'Vous n’avez pas l’autorisation de modifier cette note.',
    error_proposal_too_large:
      'La proposition dépasse la limite de taille configurée.',
    diag_missing_sessions_read:
      'Notes partagées nécessite sessions.read pour résoudre le contexte de la note.',
  },
  extSideChat: {
    card_name: 'Conversation latérale',
    card_summary:
      'Créer une branche de conversation à partir du message courant et poursuivre à côté.',
    card_description:
      'La commande /side copie la conversation jusqu’au message courant dans une conversation latérale à côté du dialogue principal. Répondez dans la branche latérale et revenez à tout moment sans modifier le dialogue principal.',
    help_overview:
      'Exécutez /side ou choisissez « Créer une branche ici » sur un message. La conversation latérale conserve un lien vers le message source ; désactiver l’extension ferme le volet latéral tout en laissant intactes les conversations créées.',
    listing_first_run: 'Démarrer une conversation latérale (/side)',
    command_side: 'Conversation latérale (/side)',
    keyword_side: 'latérale',
    keyword_branch: 'branche',
    action_branch_here: 'Créer une branche ici en conversation latérale',
    panel_side_pane: 'Conversation latérale',
    panel_side_list: 'Conversations latérales',
    panel_settings: 'Conversation latérale',
    tool_side_branch_title: 'Créer une branche en conversation latérale',
    perm_sessions_read_reason:
      'Lire l’historique de la conversation source jusqu’au message de branchement.',
    perm_sessions_start_reason:
      'Créer une nouvelle conversation latérale qui vous appartient.',
    perm_sessions_write_reason:
      'Envoyer des réponses dans la conversation latérale sans modifier le dialogue principal.',
    'setting_list-visible-rows_label': 'Lignes visibles dans la liste latérale',
    'setting_list-visible-rows_help':
      'Nombre de conversations latérales affichées avant défilement, de 1 à 25.',
    'setting_auto-focus-side_label':
      'Placer le focus dans le volet latéral après /side',
    'setting_auto-focus-side_help':
      'Placer automatiquement le curseur dans la zone de saisie de la conversation latérale.',
    'setting_max-links-per-source_label':
      'Nombre maximal de branches latérales par conversation',
    'setting_max-links-per-source_help':
      'Limite de liens latéraux enregistrés par conversation source, de 1 à 100.',
    ui_backlink: 'Branchée depuis {{sourceId}} au message {{messageId}}',
    ui_return_main: 'Revenir au dialogue principal',
    ui_reply_placeholder: 'Répondre dans la conversation latérale…',
    ui_reply_aria: 'Message de réponse dans la conversation latérale',
    ui_send_reply: 'Envoyer',
    ui_empty_list:
      'Aucune conversation latérale branchée depuis ce dialogue pour le moment.',
    ui_open_side: 'Ouvrir',
    ui_no_active_side:
      'Exécutez /side sur un message de conversation pour ouvrir une branche latérale.',
    ui_diag_ok: 'Conversation latérale fonctionne correctement.',
    error_no_turn:
      'Cette conversation n’a aucun message depuis lequel créer une branche.',
    error_side_source:
      'Une conversation latérale ne peut pas démarrer une autre conversation latérale.',
    error_subagent_source:
      'Une conversation de sous-agent ne peut pas démarrer une conversation latérale.',
    error_create_failed:
      'Impossible de créer la conversation latérale. Réessayez.',
    error_permission_denied:
      'Les autorisations de session requises pour les conversations latérales sont manquantes.',
    error_invalid_settings:
      'Les paramètres de conversation latérale dépassent les limites autorisées.',
  },
  extSpecialists: {
    card_name: 'Spécialistes',
    card_summary:
      'Catalogue indépendant d’assistants spécialisés avec conversations isolées, rôles de projet et mémoire personnelle.',
    card_description:
      'Créez des spécialistes dédiés aux domaines de travail récurrents. Chaque spécialiste conserve des instructions isolées, une mémoire privée, des projets liés et sa propre liste de conversations. Désactiver l’extension rétablit la navigation standard des Agents tout en préservant toutes les conversations et données enregistrées.',
    help_overview:
      'Désactiver Spécialistes rétablit la navigation standard sans perdre les conversations ni les mémoires des spécialistes. La suppression des données de l’extension efface séparément les enregistrements des spécialistes.',
    listing_first_run: 'Ouvrir Spécialistes',
    panel_specialists: 'Spécialistes',
    panel_settings: 'Spécialistes',
    action_assign_specialist: 'Assigner à un spécialiste',
    command_new_specialist: 'Créer un spécialiste',
    tool_read_state_title: 'Lire l’état du spécialiste',
    tool_update_state_title: 'Mettre à jour l’état du spécialiste',
    perm_sessions_read_reason:
      'Lister et isoler les conversations d’agents par spécialiste.',
    perm_sessions_write_reason:
      'Lier et archiver les conversations appartenant à un spécialiste.',
    perm_sessions_start_reason:
      'Démarrer de nouvelles conversations avec les instructions du spécialiste sélectionné.',
    perm_profile_read_reason:
      'Associer les catalogues et mémoires des spécialistes au profil actif.',
    'setting_auto-complete-days_label':
      'Marquer les conversations inactives de spécialistes comme terminées après (jours)',
    'setting_auto-archive-enabled_label':
      'Archiver automatiquement les conversations terminées',
    'setting_auto-archive-days_label':
      'Archiver les conversations terminées après (jours)',
    ui_empty: 'Aucun spécialiste créé dans ce profil pour le moment',
    ui_projects: 'Projets liés',
    ui_conversations: 'Conversations',
    error_project_already_owned:
      'Ce projet possède déjà un spécialiste propriétaire.',
    error_state_conflict:
      'L’état du spécialiste a été modifié en parallèle. Rechargez et réessayez.',
    error_memory_full:
      'La mémoire d’un spécialiste est limitée à 3 000 caractères.',
    error_settings_invalid_json:
      'Les paramètres du spécialiste doivent être un objet JSON valide.',
    error_session_unbound: 'Cette conversation n’est liée à aucun spécialiste.',
    diag_missing_sessions_read:
      'Spécialistes nécessite sessions.read pour isoler les conversations par spécialiste.',
  },
  extSubagentClaudeCode: {
    card_name: 'Sous-agent Claude Code',
    card_summary: 'Déléguer une tâche à Claude Code.',
    card_description:
      'Confiez une tâche autonome à une nouvelle exécution Claude Code non persistante dans le dossier de session. Les délégations ne partagent aucun historique et stderr n’entre jamais dans la session.',
    help_overview:
      'Chaque tâche s’exécute une seule fois dans un nouveau processus sans persistance de session. Les tâches ne partagent aucun historique. Les fichiers modifiés avant une annulation ne sont pas restaurés.',
    listing_task: 'Déléguer une tâche à Claude Code',
    listing_example:
      'Exécuter deux délégations Claude Code isolées sans historique partagé et sans fuite de stderr.',
    listing_cap_one_shot: 'Nouveau processus non persistant par tâche déléguée',
    listing_cap_no_history: 'Zéro historique partagé et zéro fuite de stderr',
    listing_cap_isolation:
      'Refus d’authentification clair ; aucun jeton Rox ni accès supplémentaire aux données',
    listing_first_run: 'Annuler la délégation Claude Code active',
    kw_claude: 'claude',
    kw_subagent: 'sous-agent',
    kw_delegate: 'déléguer',
    kw_cancel: 'annuler',
    tool_subagent_claude_code_title: 'Sous-agent Claude Code',
    adapter_claude_title: 'Adaptateur CLI sans interface Claude Code',
    command_cancel_delegation: 'Annuler la délégation Claude Code',
    panel_settings: 'Sous-agent Claude Code',
    perm_sessions_read_reason:
      'Vérifier l’accès à la session appelante et enregistrer la lignée de délégation.',
    perm_process_launch_reason:
      'Lancer la CLI Claude Code autorisée sur votre machine pour chaque tâche déléguée.',
    perm_agents_delegate_reason:
      'Déléguer une tâche autonome depuis la session d’agent active.',
    'setting_executable-path_label': 'Chemin vers la CLI Claude Code',
    'setting_executable-path_help':
      'Doit pointer vers un binaire claude autorisé sur la machine de la session.',
    setting_model_label: 'Modèle',
    setting_model_help:
      'Laissez vide pour utiliser les paramètres de modèle natifs de Claude Code.',
    'setting_permission-mode_label': 'Mode d’autorisation',
    'setting_permission-mode_help':
      'Mode d’autorisation non interactif pour les exécutions sans interface de Claude Code.',
    'setting_permission-mode_dont-ask':
      'Refuser tout ce qui n’est pas déjà autorisé',
    'setting_permission-mode_accept-edits':
      'Accepter les modifications de fichiers, refuser les autres demandes',
    'setting_permission-mode_auto':
      'Laisser le classifieur de Claude Code décider',
    'setting_permission-mode_plan': 'Planifier uniquement et renvoyer le plan',
    'setting_permission-mode_bypass':
      'Ignorer les vérifications d’autorisation (nécessite le contournement d’autorisation de la machine)',
    'setting_dispose-grace-ms_label': 'Délai de grâce avant arrêt (ms)',
    'setting_dispose-grace-ms_help':
      'Temps d’attente avant d’arrêter de force un processus Claude Code annulé (500-30000).',
    ui_status_running: 'En cours',
    ui_status_completed: 'Terminé',
    ui_status_error: 'Échoué',
    ui_status_aborted: 'Annulé',
    ui_cancel: 'Annuler',
    ui_cancel_requested:
      'Annulation demandée pour la tâche Claude Code déléguée.',
    ui_no_active_delegation: 'Aucune délégation Claude Code active à annuler.',
    aria_delegation_card: 'Résultat de la délégation du sous-agent Claude Code',
    aria_cancel_delegation: 'Annuler cette tâche Claude Code déléguée',
    aria_settings_page: 'Paramètres du sous-agent Claude Code',
    diag_sessions_read_missing: 'L’autorisation sessions.read est révoquée.',
    diag_process_launch_missing:
      'L’autorisation process.launch n’est pas accordée sur cette machine.',
    diag_executable_invalid:
      'Le chemin de l’exécutable doit cibler la CLI claude autorisée.',
    diag_grace_invalid:
      'Le délai de grâce avant arrêt doit être compris entre 500 et 30 000 ms.',
    error_executable_missing:
      'CLI Claude Code introuvable à l’emplacement {{path}}.',
    error_not_signed_in:
      'Claude Code n’est pas connecté sur cette machine. Connectez-vous, puis réessayez.',
    error_failed:
      'Claude Code s’est arrêté avant de fournir une réponse ({{stage}}, {{category}}).',
    error_aborted: 'La tâche Claude Code déléguée a été annulée.',
    error_executor_unavailable: 'Cette session n’a aucune machine connectée.',
  },
  extSubagentCodex: {
    card_name: 'Sous-agent Codex',
    card_summary: 'Déléguer une tâche à Codex via son app-server.',
    card_description:
      'Confiez une tâche autonome à une nouvelle exécution Codex dans le dossier de session. La session ne reçoit que la réponse finale ou une courte note d’échec. Codex utilise sa propre connexion et ses propres paramètres.',
    help_overview:
      'Chaque tâche s’exécute une seule fois dans un fil Codex éphémère. Il n’y a ni suivi ni reprise. L’annulation arrête uniquement la tâche déléguée.',
    listing_task: 'Déléguer une tâche à Codex',
    listing_example:
      'Exécuter une tâche ciblée dans un fil Codex éphémère et renvoyer uniquement la réponse finale.',
    listing_cap_one_shot:
      'Fil app-server éphémère à exécution unique par tâche',
    listing_cap_cancel: 'L’annulation arrête uniquement l’exécution déléguée',
    listing_cap_isolation:
      'Aucun jeton Rox ni accès supplémentaire aux données transmis au sous-agent',
    listing_first_run: 'Annuler la délégation Codex active',
    kw_codex: 'codex',
    kw_subagent: 'sous-agent',
    kw_delegate: 'déléguer',
    kw_cancel: 'annuler',
    tool_subagent_codex_title: 'Sous-agent Codex',
    adapter_codex_title: 'Adaptateur app-server Codex CLI',
    command_cancel_delegation: 'Annuler la délégation Codex',
    panel_settings: 'Sous-agent Codex',
    perm_sessions_read_reason:
      'Vérifier l’accès à la session appelante et enregistrer la lignée de délégation.',
    perm_process_launch_reason:
      'Lancer la CLI Codex autorisée sur votre machine pour chaque tâche déléguée.',
    perm_agents_delegate_reason:
      'Déléguer une tâche autonome depuis la session d’agent active.',
    'setting_executable-path_label': 'Chemin vers la CLI Codex',
    'setting_executable-path_help':
      'Doit pointer vers un binaire codex autorisé sur la machine de la session.',
    setting_model_label: 'Modèle',
    setting_model_help:
      'Laissez vide pour utiliser les paramètres de modèle natifs de Codex.',
    'setting_permission-mode_label': 'Mode d’approbation',
    'setting_permission-mode_help':
      'Politique d’approbation non interactive transmise à Codex thread/start.',
    'setting_permission-mode_never':
      'Ne jamais demander (les actions bloquées échouent dans Codex)',
    'setting_permission-mode_approve':
      'Laisser Codex examiner ses propres requêtes',
    'setting_permission-mode_bypass':
      'Ignorer les approbations et le bac à sable (nécessite le contournement d’autorisation de la machine)',
    'setting_dispose-grace-ms_label': 'Délai de grâce avant arrêt (ms)',
    'setting_dispose-grace-ms_help':
      'Temps d’attente avant d’arrêter de force un processus Codex annulé (500-30000).',
    ui_status_running: 'En cours',
    ui_status_completed: 'Terminé',
    ui_status_error: 'Échoué',
    ui_status_aborted: 'Annulé',
    ui_cancel: 'Annuler',
    ui_cancel_requested: 'Annulation demandée pour la tâche Codex déléguée.',
    ui_no_active_delegation: 'Aucune délégation Codex active à annuler.',
    aria_delegation_card: 'Résultat de la délégation du sous-agent Codex',
    aria_cancel_delegation: 'Annuler cette tâche Codex déléguée',
    aria_settings_page: 'Paramètres du sous-agent Codex',
    diag_sessions_read_missing: 'L’autorisation sessions.read est révoquée.',
    diag_process_launch_missing:
      'L’autorisation process.launch n’est pas accordée sur cette machine.',
    diag_executable_invalid:
      'Le chemin de l’exécutable doit cibler la CLI codex autorisée.',
    diag_grace_invalid:
      'Le délai de grâce avant arrêt doit être compris entre 500 et 30 000 ms.',
    error_executable_missing: 'CLI Codex introuvable à l’emplacement {{path}}.',
    error_not_signed_in:
      'Codex n’est pas connecté sur cette machine. Exécutez codex login et réessayez.',
    error_failed:
      'Codex s’est arrêté avant de fournir une réponse ({{stage}}, {{category}}).',
    error_aborted: 'La tâche Codex déléguée a été annulée.',
    error_executor_unavailable: 'Cette session n’a aucune machine connectée.',
  },
  extTeamTasks: {
    card_name: 'Tâches d’équipe',
    card_summary:
      'Déléguer une tâche à un agent depuis un préréglage et suivre l’exécution sur la tâche.',
    card_description:
      'Ajoute une action Déléguer avec des préréglages réutilisables, un volet d’exécutions d’agents liées sur chaque tâche et une action pour ouvrir le résultat à côté de la tâche. Une délégation démarre une exécution.',
    listing_task: 'Déléguer des tâches aux agents',
    listing_first_run: 'Déléguer la tâche actuelle',
    action_delegate_task: 'Déléguer à un agent',
    action_attach_to_task: 'Joindre à la tâche ouverte',
    action_open_result_beside: 'Ouvrir le résultat à côté',
    action_detach: 'Détacher',
    panel_task_runs: 'Exécutions d’agents',
    panel_empty: 'Aucune exécution d’agent sur cette tâche pour le moment.',
    panel_presets: 'Préréglages de délégation',
    presets_empty: 'Aucun préréglage pour le moment.',
    command_delegate_current_task: 'Déléguer la tâche actuelle à un agent',
    setting_delegation_presets_label: 'Préréglages de délégation',
    setting_delegation_presets_help:
      'Chaque préréglage désigne un agent collaborateur et des instructions facultatives. Déléguer utilise le premier préréglage.',
    setting_advance_status_label:
      'Passer la tâche en En cours lors de la délégation',
    perm_tasks_read_reason:
      'Afficher la tâche et ses exécutions d’agents liées.',
    perm_tasks_write_reason:
      'Modifier l’état de la tâche et lier des exécutions à la tâche.',
    perm_sessions_read_reason:
      'Afficher l’état d’exécution en direct sur la tâche.',
    perm_sessions_start_reason:
      'Démarrer une exécution d’agent pour une tâche déléguée.',
    status_starting: 'Démarrage',
    status_working: 'En cours',
    status_idle: 'Inactif',
    status_completed: 'Terminé',
    status_failed: 'Échoué',
    toast_delegated: 'Déléguée avec le préréglage {{preset}}',
    toast_attached: 'Session jointe à la tâche',
    error_preset_not_found:
      'Créez d’abord un préréglage de délégation dans les paramètres.',
    error_no_current_task: 'Ouvrez d’abord une tâche.',
    error_session_not_attached:
      'Cette tâche n’a pas encore d’exécution d’agent.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Lire les documents et tableaux Tencent Docs dans Rox via le serveur MCP officiel.',
    card_description:
      'Connectez votre compte Tencent Docs. L’agent lit les documents et tableaux que vous pouvez ouvrir. L’édition reste désactivée tant que vous ne passez pas le mode d’accès en lecture et écriture.',
    listing_first_run: 'Connecter Tencent Docs',
    account_title: 'Compte Tencent Docs',
    tool_read_table_title: 'Lire un tableau Tencent Docs',
    tool_call_tool_title: 'Appeler un outil MCP Tencent Docs',
    action_connect: 'Connecter Tencent Docs',
    action_reconnect: 'Reconnecter',
    action_sign_out: 'Se déconnecter',
    action_retry: 'Réessayer',
    action_cancel: 'Annuler',
    action_open: 'Ouvrir la page d’autorisation',
    status_connected: 'Connecté',
    status_disconnected: 'Non connecté',
    status_connecting: 'Connexion en cours',
    status_reconnect: 'Reconnecter',
    status_unavailable: 'Indisponible',
    mode_read_only: 'Lecture seule',
    mode_read_write: 'Lecture et écriture',
    setting_access_mode_label: 'Mode d’accès',
    setting_access_mode_help:
      'Le mode lecture seule bloque tous les outils de modification avant qu’un appel API ne quitte Rox.',
    perm_network_reason:
      'Joindre le serveur MCP officiel de Tencent Docs sur docs.qq.com.',
    perm_read_reason:
      'Lire les documents et tableaux que votre compte peut ouvrir.',
    perm_connect_reason:
      'Se connecter à Tencent Docs via votre connexion MCP Rox.',
    error_read_only:
      'Le mode lecture seule est activé. La modification a été bloquée avant toute requête vers Tencent Docs.',
    error_unknown_tool:
      'Cet outil n’est pas classé en lecture seule ; le mode lecture seule le bloque donc.',
    error_auth_incomplete:
      'L’autorisation n’a pas été menée à terme. Réessayez.',
    error_unavailable: 'Tencent Docs est actuellement injoignable.',
    help_sign_out:
      'La déconnexion supprime l’autorisation stockée dans Rox. Tencent Docs ne proposant pas de point de terminaison de révocation, supprimez aussi l’application dans vos paramètres Tencent Docs.',
    help_browser:
      'Terminez l’autorisation dans un navigateur sur cet ordinateur.',
  },
  extThemeCheck: {
    card_name: 'Vérification de thème',
    card_summary:
      'Prévisualiser les jetons de design, surfaces, états et contrastes WCAG de Rox sans modifier votre thème principal.',
    card_description:
      'Affiche les jetons sémantiques Rox, des exemples de surfaces et d’états interactifs ainsi que les rapports de contraste WCAG pour chaque paire. Votre thème actif n’est jamais modifié ; fermer l’aperçu restaure tous les jetons d’origine.',
    help_overview:
      'Fermez le volet d’aperçu ou désactivez l’extension pour restaurer immédiatement votre thème d’origine.',
    listing_first_run: 'Ouvrir Vérification de thème',
    panel_theme_check: 'Vérification de thème',
    panel_settings: 'Vérification de thème',
    command_open_theme_check: 'Ouvrir Vérification de thème',
    perm_profile_read_reason:
      'Lire le catalogue de thèmes du profil pour prévisualiser les jetons et calculer le contraste.',
    setting_threshold_label: 'Seuil de contraste',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label':
      'Prévisualiser sur l’ensemble de la fenêtre active',
    'setting_apply-preview-to-app_help':
      'Prévisualiser temporairement les jetons sur la racine de la fenêtre jusqu’à la fermeture du volet.',
    'setting_include-large-text_label':
      'Vérifier aussi les paires de texte de grande taille (3.0:1)',
    ui_surfaces: 'Surfaces et états',
    ui_token_sheet: 'Fiche de contraste des jetons',
    ui_problems: 'Problèmes de contraste',
    ui_no_problems: 'Toutes les paires de jetons vérifiées respectent le seuil',
    ui_low_contrast:
      'Contraste insuffisant : {{ratio}} sur {{threshold}} requis',
    ui_close_preview: 'Fermer l’aperçu',
    error_theme_invalid:
      'Ce thème a échoué à la validation ThemeV3 et ne peut pas être prévisualisé.',
    error_color_unparsed: 'Impossible d’analyser cette valeur de couleur.',
    error_owner_conflict:
      'Une autre session d’aperçu contrôle actuellement l’aperçu de la fenêtre.',
    diag_preview_stuck:
      'Un aperçu actif était toujours ouvert et peut être restauré en toute sécurité.',
  },
  extVoiceInput: {
    card_name: 'Saisie vocale',
    card_summary:
      'Dicter dans n’importe quel brouillon à l’aide de la reconnaissance locale ou de la transcription cloud Rox avec consentement.',
    card_description:
      'Ajoute le choix du fournisseur (reconnaissance locale sur ordinateur ou cloud Rox /dictation/transcribe), le sélecteur de microphone et la transcription de fichiers audio dans votre brouillon actif. Sans votre autorisation, le microphone reste éteint et aucun audio ne quitte votre appareil.',
    help_overview:
      'Le fournisseur est choisi avant le début de l’enregistrement et ne bascule jamais silencieusement vers le cloud si la reconnaissance locale échoue.',
    listing_first_run: 'Transcrire un fichier audio dans le brouillon',
    panel_settings: 'Saisie vocale',
    command_transcribe_file: 'Transcrire un fichier audio dans le brouillon',
    action_dictate: 'Dicter dans le brouillon',
    adapter_local_recognizer: 'Moteur de reconnaissance vocale local',
    perm_files_read_reason:
      'Lire un fichier audio choisi par l’utilisateur pour le transcrire.',
    perm_network_connect_reason:
      'Envoyer l’audio vers /dictation/transcribe uniquement avec votre consentement cloud explicite.',
    perm_connections_use_reason:
      'Utiliser le point de terminaison de dictée cloud Rox autorisé.',
    perm_profile_read_reason:
      'Lire les préférences de saisie vocale du profil.',
    setting_provider_label: 'Fournisseur de reconnaissance',
    setting_language_label: 'Langue (ISO 639-1 ou auto)',
    setting_device_label: 'Périphérique microphone',
    setting_cloud_consent_label:
      'Autoriser l’envoi d’audio vers le cloud Rox (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Désactivé par défaut. Sans consentement, aucun audio ne quitte votre appareil.',
    provider_auto: 'Automatique (local d’abord)',
    provider_local: 'Sur cet ordinateur',
    provider_cloud: 'Cloud Rox',
    error_permission_microphone:
      'L’accès au microphone est désactivé. Autorisez-le pour dicter.',
    error_permission_upload:
      'L’envoi audio vers le cloud est désactivé. Accordez votre consentement ou passez à la reconnaissance locale.',
    error_recording_too_long:
      'L’enregistrement dépasse la limite de 299 secondes.',
    error_recording_too_large: 'L’enregistrement dépasse la limite de 8 Mio.',
    error_model_missing: 'Le modèle vocal local n’est pas encore prêt.',
    diag_no_provider_ready:
      'Ni le modèle local ni l’envoi cloud avec consentement n’est activé.',
    ui_transcript_inserted: 'Transcription insérée dans le brouillon',
  },
  extWorkCost: {
    card_name: 'Coût du travail',
    card_summary:
      'Coût d’une étape, d’une session complète et de ses tâches enfants.',
    card_description:
      'Affiche le coût de chaque étape d’une session d’agent, le total de la session et le total incluant les tâches enfants. Chaque montant précise la version tarifaire et la devise, et sépare les jetons mis en cache. Une tâche enfant partagée n’est comptée qu’une seule fois. Les modèles sans prix connu sont explicitement indiqués comme non tarifés.',
    help_overview:
      'Les montants proviennent strictement des relevés d’utilisation et des tarifs en vigueur dans Rox. Ils ne constituent pas une facture.',
    listing_first_run: 'Ouvrir le coût du travail',
    panel_cost: 'Coût du travail',
    panel_settings: 'Coût du travail',
    action_show_cost: 'Afficher le coût du travail',
    tool_cost_status_title: 'Inspecter le coût du travail de la session',
    perm_sessions_read_reason:
      'Lire les relevés d’utilisation de votre session d’agent, la version tarifaire en vigueur et les liens vers les sessions enfants.',
    perm_profile_read_reason:
      'Lire les métadonnées tarifaires du profil et les préférences de devise d’affichage.',
    'setting_show-chip_label': 'Afficher la puce de coût',
    'setting_chip-shows_label': 'La puce affiche',
    'setting_chip-shows_total_step': 'Total et dernière étape',
    'setting_chip-shows_total': 'Total uniquement',
    'setting_display-currency_label': 'Devise d’affichage',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Taux de change vers USD (manuel)',
    'setting_session-budget-usd_label': 'Budget de session (USD)',
    'setting_budget-includes-children_label':
      'Inclure les tâches enfants dans le budget',
    'setting_budget-alerts_label': 'Alertes de budget à 80 % et 100 %',
    'setting_show-cache-split_label':
      'Afficher la répartition du coût des jetons en cache',
    label_unpriced: 'Prix inconnu',
    label_partial: 'Partiel : certains appels n’ont pas de prix',
    label_tariff_version: 'Version tarifaire {{version}}',
    label_session_total: 'Session : {{amount}} {{currency}}',
    label_family_total: 'Avec tâches enfants : {{amount}} {{currency}}',
    label_cache_split:
      'Cache lecture {{read}} / écriture {{write}} {{currency}}',
    error_permission_denied:
      'L’accès aux relevés d’utilisation n’est pas accordé.',
    error_pricing_unavailable:
      'Impossible de lire le tarif. Affichage des jetons sans coût.',
  },
  extWorkProgress: {
    card_name: 'Avancement du travail',
    card_summary:
      'Arborescence des tâches et rapports périodiques pour le travail des agents.',
    card_description:
      'Affiche ce sur quoi travaille un agent et ce qu’il a terminé. L’arborescence des tâches et la barre de progression suivent la session. Les rapports périodiques consignent ce qui a changé sur chaque intervalle.',
    help_overview:
      'L’agent publie son arborescence de tâches via un outil et marque les tâches comme terminées au fil de son travail. Le plan de session d’un agent de code apparaît dans la même arborescence. Les rapports restent désactivés tant que vous n’activez pas la partie Rapports périodiques.',
    listing_first_run: 'Ouvrir le volet de progression',
    part_reports: 'Rapports périodiques',
    panel_progress: 'Progression',
    panel_settings: 'Avancement du travail',
    command_open_panel: 'Ouvrir Avancement du travail',
    tool_progress_plan_title: 'Publier l’arborescence des tâches',
    tool_progress_update_title: 'Mettre à jour l’état d’une tâche',
    tool_progress_read_title: 'Lire l’arborescence des tâches',
    perm_sessions_read_reason:
      'Vérifier que vous pouvez ouvrir la session et lire son plan.',
    perm_model_call_reason:
      'Rédiger un court rapport par période avec le modèle de la session. Facturé au propriétaire de la session. Utilisé uniquement lorsque Rapports périodiques est activé.',
    'setting_report-intervals_label': 'Intervalles de rapport (minutes)',
    'setting_report-intervals_help':
      'De une à cinq valeurs croissantes, entre 15 et 10 080.',
    'setting_max-tasks_label': 'Tâches par session',
    'setting_max-tasks_help':
      'Nombre maximal de tâches dans l’arborescence d’une session, de 1 à 1 000.',
    'setting_auto-open_label':
      'Ouvrir le volet lorsqu’une session obtient une arborescence de tâches',
    ui_empty: 'Aucune arborescence de tâches pour cette session pour le moment',
    ui_progress: '{{done}} sur {{total}} terminées',
    ui_percent: '{{percent}} %',
    ui_reports: 'Rapports',
    ui_no_reports: 'Aucun rapport pour le moment',
    ui_report_period: '{{level}} : de {{start}} à {{end}}',
    ui_status_pending: 'En attente',
    ui_status_active: 'En cours',
    ui_status_done: 'Terminé',
    ui_status_blocked: 'Bloqué',
    ui_status_retired: 'Retiré',
    ui_intervals_invalid:
      'Utilisez de une à cinq valeurs croissantes entre 15 et 10 080',
    ui_save: 'Enregistrer',
    ui_saved: 'Enregistré',
    ui_open_session_first:
      'Ouvrez une session d’agent pour voir son avancement',
    error_not_found: 'Session introuvable ou inaccessible',
    error_permission_denied:
      'L’extension ne dispose pas de l’autorisation requise pour cela',
  },
  extWorkspaceEditor: {
    card_name: 'Éditeur d’espace de travail',
    card_summary:
      'Arborescence de fichiers, recherche, onglets et enregistrement sûr pour la copie de travail d’une session.',
    card_description:
      'Ouvrez la copie de travail associée à une session d’agent. Parcourez l’arborescence, recherchez du texte dans les fichiers, gardez des fichiers en onglets et modifiez-les. L’enregistrement vérifie la révision du fichier et s’arrête si quelqu’un d’autre l’a modifié.',
    help_revision:
      'Chaque enregistrement compare le fichier à la version que vous avez ouverte.',
    listing_first_run: 'Rechercher dans les fichiers de l’espace de travail',
    panel_workspace_files: 'Fichiers de l’espace de travail',
    panel_workspace_browser: 'Explorateur d’espace de travail',
    panel_settings: 'Paramètres de l’Éditeur d’espace de travail',
    command_search_in_files:
      'Rechercher dans les fichiers de l’espace de travail',
    command_go_to_file: 'Aller à un fichier de l’espace de travail',
    action_open_in_editor: 'Ouvrir dans l’éditeur',
    action_save: 'Enregistrer',
    tool_workspace_files_title: 'Fichiers de l’espace de travail',
    adapter_workspace_files:
      'Adaptateur d’exécution Fichiers de l’espace de travail',
    perm_sessions_read_reason:
      'Identifier la session active et sa copie de travail.',
    perm_files_read_reason:
      'Afficher l’arborescence des fichiers de l’espace de travail de la session, ouvrir les fichiers et rechercher dans leur texte.',
    perm_files_write_reason:
      'Enregistrer un fichier dans l’espace de travail de la session lorsque sa révision correspond toujours.',
    'setting_excluded-directories_label': 'Répertoires exclus',
    'setting_show-hidden_label':
      'Afficher les fichiers commençant par un point',
    label_editor_buffer: 'Contenu du fichier',
    state_no_open_file:
      'Sélectionnez un fichier dans l’arborescence pour l’ouvrir.',
    conflict_title: 'Le fichier a changé sur le disque',
    conflict_body: 'Quelqu’un a modifié ce fichier après votre ouverture.',
    conflict_reload: 'Recharger',
    conflict_overwrite: 'Écraser',
    error_path_escape: 'Ce chemin sort de l’espace de travail.',
    error_too_large: 'Les fichiers de plus de 4 Mo s’ouvrent en lecture seule.',
    error_search_truncated: 'La recherche s’est arrêtée à 2 000 résultats.',
    error_regex_timeout: 'Ce motif a pris trop de temps et a été interrompu.',
  },
  extensionHost: {
    off: 'Cette extension est désactivée',
    failed: 'L’extension a échoué',
    textVersionShow: 'Afficher la version texte',
    textVersionHide: 'Masquer la version texte',
  },
  extensions: {
    title: 'Extensions',
    tabBrowse: 'Parcourir',
    tabInstalled: 'Installées',
    tabUpdates: 'Mises à jour',
    tabProfiles: 'Profils',
    tabsLabel: 'Sections des extensions',
    back: 'Retour',
    searchPlaceholder: 'Rechercher par nom ou tâche',
    searchLabel: 'Rechercher des extensions',
    collectionsLabel: 'Collections',
    collectionAll: 'Toutes les extensions',
    collectionAgents: 'Travail avec les agents',
    collectionDocsAndTasks: 'Documents et tâches',
    collectionDevAndDiagnostics: 'Développement et diagnostic',
    resultsCount: {
      one: '{{count}} extension',
      many: '{{count}} extensions',
      other: '{{count}} extensions',
    },
    cardActions: 'Actions pour {{name}}',
    stateRevoked: 'Révoquée',
    stateNoAccess: 'Aucun accès',
    stateUnsupported: 'Non prise en charge sur cet appareil',
    stateNotInstalled: 'Non installée',
    stateFaulty: 'Ne fonctionne pas',
    stateRestartPending: 'Redémarrage requis',
    stateNeedsConnection: 'Connexion requise',
    stateUpdateAvailable: 'Mise à jour disponible',
    stateInstalledOff: 'Désactivée',
    stateActive: 'Active',
    install: 'Installer',
    installNamed: 'Installer {{name}}',
    enable: 'Activer',
    enableNamed: 'Activer {{name}}',
    disable: 'Désactiver',
    enabledToggle: '{{name}} est activée dans ce profil',
    connect: 'Connecter',
    connectNamed: 'Connecter {{name}}',
    update: 'Mettre à jour',
    updateNamed: 'Mettre à jour {{name}}',
    restart: 'Redémarrer Rox',
    open: 'Ouvrir',
    openNamed: 'Ouvrir {{name}}',
    remove: 'Supprimer',
    removeNamed: 'Supprimer {{name}}',
    rollback: 'Restaurer la version précédente',
    rollbackTo: 'Revenir à la version {{version}}',
    recheck: 'Vérifier à nouveau',
    recheckNamed: 'Vérifier {{name}} à nouveau',
    retry: 'Réessayer',
    cancel: 'Annuler',
    close: 'Fermer',
    requestAccess: 'Demander l’accès à un administrateur',
    sectionWhat: 'Ce qu’elle fait',
    task: 'Tâche résolue',
    example: 'Exemple',
    sectionCapabilities: 'Capacités et limites par plateforme',
    platformsCaption: 'Où elle fonctionne',
    columnPlatform: 'Plateforme',
    columnSupport: 'Prise en charge',
    supportFull: 'Fonctionne pleinement',
    supportPartial: 'Fonctionne avec limites',
    supportNone: 'Ne fonctionne pas',
    platformWeb: 'Web',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Autorisations',
    sectionSettings: 'Paramètres',
    permissionsHint:
      'Les autorisations permettent à l’extension d’agir avec vos droits. Elle n’obtient jamais de droits que vous ne possédez pas.',
    permissionReason: 'Pourquoi : {{reason}}',
    permissionScope: 'Portée : {{scope}}',
    permissionRequired: 'Requise',
    permissionOptional: 'Facultative',
    permissionGranted: 'Accordée',
    permissionNotGranted: 'Non accordée',
    permissionRevoked: 'Révoquée',
    permissionDenied: 'Refusée',
    permissionPending: 'En attente de consentement',
    permissionRevoke: 'Révoquer',
    permissionRevokeNamed: 'Révoquer « {{permission}} » pour {{name}}',
    noPermissions: 'Aucune autorisation nécessaire',
    sectionDependencies: 'Dépendances et connexions',
    noDependencies: 'Aucune dépendance ni connexion',
    connectionRequired: '{{name}} : connexion requise',
    dependencyOptional: '{{name}} (facultative)',
    sectionVersions: 'Versions et modifications',
    versionCurrent: 'Installée',
    versionRevoked: 'Révoquée',
    firstRelease: 'Première version',
    publishedOn: 'Publiée le {{date}}',
    sectionSource: 'Source',
    publisher: 'Éditeur de l’adaptation',
    publisherVerified: 'Éditeur vérifié',
    origin: 'Basée sur',
    originCleanRoom: 'Écrite à partir d’une description fonctionnelle',
    originOriginal: 'Écrite pour Rox',
    license: 'Licence',
    version: 'Version',
    contentHash: 'Empreinte de version',
    signatureVerified: 'Signature vérifiée',
    signatureUnverified: 'Signature non vérifiée. L’installation est bloquée.',
    sectionHealth: 'État et diagnostics',
    healthOk: 'Fonctionnelle',
    healthDegraded: 'Fonctionne avec des problèmes',
    healthFailed: 'Ne fonctionne pas',
    healthLastCheck: 'Dernière vérification {{time}}',
    healthErrorCode: 'Code d’erreur {{code}}',
    lastOperation: 'Dernière opération {{id}} : {{status}}',
    unsupportedBanner:
      'Cette extension ne fonctionne pas sur cet appareil : {{reason}}',
    unsupportedNoReason: 'Cette extension ne fonctionne pas sur cet appareil.',
    revokedBanner: 'Cette version a été révoquée : {{reason}}',
    policyBlocked: 'Votre organisation n’autorise pas cette extension',
    planInstallTitle: 'Installer {{name}} dans le profil {{profile}}',
    planEnableTitle: 'Activer {{name}} dans le profil {{profile}}',
    planDisableTitle: 'Désactiver {{name}} dans le profil {{profile}}',
    planUpdateTitle: 'Mettre à jour {{name}} dans le profil {{profile}}',
    planRollbackTitle: 'Restaurer la version précédente de {{name}}',
    planRemoveTitle: 'Supprimer {{name}} du profil {{profile}}',
    planLoading: 'Préparation du plan de modification…',
    planNewDependencies: 'Installe également',
    planPermissionsAdded: 'Nouvelles autorisations',
    planPermissionsRemoved: 'Autorisations qui ne sont plus utilisées',
    planWidens:
      'Autorisations élargies. Votre consentement est de nouveau requis.',
    planConsent: 'J’autorise ces permissions dans le profil {{profile}}',
    planAffectsSessions: 'S’applique à chaque session de ce profil',
    planAffectsAgents: {
      one: '{{count}} agent utilise ce profil',
      many: '{{count}} agents utilisent ce profil',
      other: '{{count}} agents utilisent ce profil',
    },
    planRestartRequired: 'Rox doit redémarrer pour terminer',
    planNoRestart: 'Aucun redémarrage nécessaire',
    planDataKept:
      'Vos documents, sessions et agencements sont conservés. Les données d’extension ne sont supprimées que par une action séparée.',
    planBlocked: 'Cette modification ne peut pas être appliquée : {{reason}}',
    confirmInstall: 'Installer',
    confirmEnable: 'Activer',
    confirmDisable: 'Désactiver',
    confirmUpdate: 'Mettre à jour',
    confirmRollback: 'Restaurer',
    confirmRemove: 'Supprimer',
    progressApplying: 'Application de la modification…',
    resultInstalled: '{{name}} est installée',
    resultEnabled: '{{name}} est activée',
    resultDisabled:
      '{{name}} est désactivée. Elle ne reçoit plus d’événements.',
    resultUpdated: '{{name}} a été mise à jour vers {{version}}',
    resultRolledBack: '{{name}} est revenue à la version {{version}}',
    resultRemoved:
      '{{name}} supprimée. Ses données restent conservées jusqu’à ce que vous les supprimiez.',
    resultRestartPending: 'Enregistré. Redémarrez Rox pour terminer.',
    resultRestored:
      'La modification a échoué. La version {{version}} a été restaurée.',
    resultFailed: 'La modification a échoué : {{reason}}',
    resultRefused: 'La modification a été refusée : {{reason}}',
    resultCancelled: 'La modification a été annulée',
    resultUnknown: 'Le résultat est inconnu. Le service n’a pas répondu.',
    checkStatus: 'Vérifier l’état',
    confirmRevokeTitle: 'Révoquer cette autorisation ?',
    confirmRevokeBody:
      '{{name}} perd cet accès immédiatement. Les fonctionnalités qui en dépendent cessent de fonctionner.',
    revokeDone: 'Autorisation révoquée. Les nouvelles demandes sont refusées.',
    revokeFailed: 'Impossible de révoquer l’autorisation : {{reason}}',
    profileLabel: 'Profil',
    profileInUse: 'Utilisé par vos sessions',
    profilePersonal: 'Personnel',
    profileTeam: 'Équipe',
    profileExtensionsCount: {
      one: '{{count}} extension activée',
      many: '{{count}} extensions activées',
      other: '{{count}} extensions activées',
    },
    profileManage: 'Gérer ce profil',
    profilesEmpty: 'Aucun profil',
    loading: 'Chargement des extensions…',
    emptyBrowseTitle: 'Le catalogue est vide',
    emptyInstalledTitle: 'Aucune extension dans ce profil',
    emptyInstalledBody: 'Parcourez le catalogue pour en ajouter une.',
    emptyUpdatesTitle: 'Tout est à jour',
    emptySearchTitle: 'Aucune extension ne correspond à « {{query}} »',
    loadFailed: 'Impossible de charger le catalogue.',
    refreshFailed:
      'Impossible d’actualiser. Affichage des résultats précédents.',
    detailLoadFailed: 'Impossible de charger cette extension.',
    detailNotFound: 'Cette extension ne figure pas dans le catalogue',
    error_forbidden: 'Vous n’êtes pas autorisé à modifier ce profil',
    error_not_found: 'Introuvable',
    error_policy_denied: 'Votre organisation n’autorise pas cela',
    error_consent_missing: 'Le consentement est manquant ou le plan a changé',
    error_program_cannot_consent:
      'Seule une personne peut donner son consentement',
    error_plan_stale: 'Le profil a changé. Examinez le plan à nouveau.',
    error_plan_expired: 'Le plan a expiré. Examinez-le à nouveau.',
    error_release_revoked: 'Cette version a été révoquée',
    error_release_not_bundled:
      'Cette version n’est pas incluse dans cette compilation de Rox',
    error_platform_unsupported: 'Non prise en charge sur cet appareil',
    error_rox_too_old: 'Nécessite une version plus récente de Rox',
    error_has_dependents: 'D’autres extensions en dépendent',
    error_no_previous_version:
      'Il n’existe aucune version précédente à restaurer',
    error_operation_in_progress:
      'Une autre modification est en cours. Réessayez dans un instant.',
    error_not_installed: 'Non installée dans ce profil',
    error_unknown_package: 'Extension inconnue',
    error_activation_failed: 'L’extension n’a pas démarré',
    error_health_check_failed: 'La vérification d’état a échoué',
    error_restore_failed: 'Impossible de restaurer la version précédente',
    error_idempotency_key_reused:
      'Cette requête a déjà été utilisée pour une autre modification',
    error_unreachable: 'Aucune réponse de Rox',
    error_invalid_response: 'Réponse inattendue de Rox',
    error_unknown: 'Une erreur est survenue',
  },
} as const;
