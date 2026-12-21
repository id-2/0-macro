// Localized extension namespaces for `es` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Extensiones',
  persistListFilters: 'Conservar filtros de listas',
  persistListFiltersDescription:
    'Mantén los filtros de listas y la última pestaña seleccionada al recargar en este dispositivo.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Gráfico de {{series}}',
    choiceReadOnly: 'Responde en tu mensaje.',
    choiceSend: 'Enviar',
    choiceSending: 'Enviando…',
    choiceSent: 'Enviado',
    choiceTooLate: 'El agente ya no espera esta respuesta.',
    choiceFailed: 'No se pudo enviar. Inténtalo de nuevo.',
    textVersionShow: 'Mostrar versión de texto',
    textVersionHide: 'Ocultar versión de texto',
  },
  extActionReview: {
    card_name: 'Revisión de acciones',
    card_summary:
      'Recomendación de riesgo por modelo antes de una llamada a herramienta.',
    card_description:
      'Antes de que un agente ejecute una herramienta, un modelo compara la llamada con tu solicitud y evalúa el riesgo. Una llamada arriesgada espera tu confirmación. La política del host siempre decide: una recomendación positiva nunca desbloquea una acción prohibida.',
    help_overview:
      'Cada revisión realiza una solicitud adicional al modelo. Las reglas del host siempre prevalecen sobre el revisor: una escritura prohibida sigue bloqueada aunque el modelo recomiende permitirla.',
    listing_task:
      'Revisar llamadas a herramientas arriesgadas antes de ejecutarlas',
    listing_example:
      'Retiene escrituras arriesgadas para aprobación del propietario y garantiza que los rechazos de política del host nunca puedan eludirse.',
    listing_cap_advise:
      'Clasificación orientativa de riesgo (bajo, medio, alto) antes de ejecutar la herramienta',
    listing_cap_hold:
      'La retención opcional convierte llamadas arriesgadas en confirmaciones del propietario',
    listing_cap_host_wins:
      'La política del host siempre prevalece: un permiso del modelo nunca anula un rechazo del host',
    listing_first_run: 'Abrir panel de revisión de acciones',
    kw_review: 'revisión',
    kw_safety: 'seguridad',
    kw_approval: 'aprobación',
    tool_review_status_title: 'Estado de revisión de acciones',
    panel_review: 'Revisión de acciones',
    panel_settings: 'Revisión de acciones',
    perm_sessions_read_reason:
      'Inspeccionar llamadas a herramientas pendientes y el contexto de la sesión para evaluar el riesgo.',
    perm_model_call_reason:
      'Pedir a un modelo una recomendación orientativa de riesgo antes de ejecutar la herramienta.',
    setting_mode_label: 'Qué hacer ante una llamada arriesgada',
    setting_mode_help:
      'Elige si una recomendación de denegación solo muestra un aviso o retiene la llamada hasta tu confirmación.',
    setting_mode_recommend: 'Mostrar solo la recomendación',
    setting_mode_hold: 'Mostrar recomendación y preguntarme',
    'setting_reviewed-tools_label': 'Herramientas que revisar',
    'setting_reviewed-tools_help':
      'Limita las revisiones a llamadas de escritura o externas, o revisa todas las llamadas a herramientas.',
    'setting_reviewed-tools_write': 'Solo herramientas de escritura y externas',
    'setting_reviewed-tools_all': 'Todas las llamadas a herramientas',
    'setting_fail-closed_label': 'Preguntar al propietario si el revisor falla',
    'setting_fail-closed_help':
      'Cuando está activado, las respuestas mal formadas o agotadas del revisor retienen la llamada para confirmación del propietario.',
    ui_no_reviews:
      'Todavía no hay llamadas a herramientas revisadas en esta sesión.',
    ui_host_wins_note:
      'Las reglas de seguridad del host se aplican siempre. Una aprobación del modelo nunca desbloquea una acción prohibida.',
    ui_effective_run: 'Permitida',
    ui_effective_prompt: 'Retenida para confirmación',
    ui_effective_refuse: 'Bloqueada por la política del host',
    aria_review_card: 'Resumen del dictamen de revisión de acciones',
    aria_review_panel: 'Panel lateral de revisión de acciones',
    aria_settings_page: 'Configuración de revisión de acciones',
    diag_sessions_read_missing: 'El permiso sessions.read está revocado.',
    diag_model_call_missing:
      'El permiso model.call está revocado; la revisión de acciones no puede evaluar llamadas.',
    error_failed: 'La revisión no terminó. La llamada espera tu confirmación.',
    error_denied: 'La revisión desaconsejó esta llamada: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Tablero de actividad',
    card_summary:
      'Trabajo en curso en todos los proyectos, con estado del ejecutor, finalización y frescura de datos.',
    card_description:
      'Consulta el trabajo de los agentes en todos tus proyectos desde un solo tablero. Cada tarjeta muestra el estado de la sesión, la salud del entorno de ejecución, los avisos pendientes y los resultados completados. Si se pierde la fuente de datos, las tarjetas indican claramente cuándo se confirmaron por última vez sin mostrar un éxito falso.',
    help_overview:
      'Una tarjeta desactualizada muestra el último estado confirmado antes de perder la fuente. Al reconectar se reconcilian todas las sesiones sin duplicados.',
    listing_first_run: 'Abrir tablero de actividad',
    panel_board: 'Tablero de actividad',
    panel_session_board: 'Actividad de sesión',
    panel_settings: 'Tablero de actividad',
    action_dismiss_attention: 'Descartar aviso de atención',
    command_open_board: 'Abrir tablero de actividad',
    keyword_board: 'tablero',
    keyword_status: 'estado',
    tool_show_title: 'Mostrar instantánea del tablero de actividad',
    perm_sessions_read_reason:
      'Leer el estado y los resultados de finalización de las sesiones que puedes ver.',
    perm_tasks_read_reason:
      'Leer las tareas vinculadas y agrupaciones por proyecto de las sesiones activas.',
    perm_profile_read_reason:
      'Leer la salud del entorno de ejecución de los ejecutores para las sesiones de tu perfil.',
    'setting_stale-after-seconds_label':
      'Marcar datos como desactualizados tras (segundos)',
    'setting_stale-after-seconds_help':
      'Segundos sin confirmación de la fuente antes de mostrar las tarjetas como desactualizadas (de 15 a 900).',
    'setting_group-by_label': 'Agrupar por',
    'setting_group-by_project': 'Proyecto',
    'setting_group-by_executor': 'Ejecutor',
    'setting_group-by_status': 'Estado',
    'setting_recent-completed-limit_label':
      'Tarjetas completadas recientemente',
    'setting_show-offline-executors_label':
      'Mostrar ejecutores desconectados en las tarjetas',
    column_working: 'En marcha',
    column_attention: 'Requiere atención',
    column_completed: 'Completadas',
    column_failed: 'Con error',
    freshness_live: 'En vivo',
    freshness_stale: 'Desactualizado desde {{time}}',
    freshness_recovering: 'Actualizando',
    executor_connected: 'Conectado',
    executor_offline: 'Sin conexión',
    executor_reconnecting: 'Reconectando',
    ui_empty: 'No hay sesiones de agente activas ni recientes.',
    error_source_lost:
      'Se perdió la conexión. Mostrando el último estado confirmado.',
    error_permission_denied:
      'La extensión no tiene permiso para leer sesiones.',
  },
  extAgentBrowser: {
    card_name: 'Navegador de agentes',
    card_summary:
      'Deja que un agente maneje un navegador aislado y muestre una vista previa en vivo en la conversación.',
    card_description:
      'El agente abre un navegador aislado en el entorno de ejecución que elijas, realiza acciones en la página, toma capturas y muestra una tarjeta de vista previa en vivo. Puedes tomar el control o revocarlo en cualquier momento. Las sesiones se cierran tras 30 minutos de inactividad.',
    help_overview:
      'Pide al agente que abra una página permitida. Aparecerá una tarjeta de vista previa en vivo en la conversación con las acciones Tomar el control y Revocar control.',
    listing_first_run: 'Revocar todas las sesiones activas del navegador',
    tool_open_title: 'Abrir navegador aislado',
    tool_run_title: 'Ejecutar acción del navegador',
    tool_preview_title: 'Capturar fotograma de vista previa',
    tool_close_title: 'Cerrar sesión del navegador',
    action_revoke: 'Revocar control',
    action_take_over: 'Tomar el control',
    command_revoke_all: 'Revocar todo el control del navegador',
    panel_settings: 'Navegador de agentes',
    adapter_browser_host: 'Ejecutor de navegador aislado',
    perm_sessions_read_reason:
      'Vincular cada sesión del navegador a su sesión de agente propietaria.',
    perm_computer_control_reason:
      'Iniciar y controlar un navegador aislado en el entorno de ejecución seleccionado.',
    perm_process_launch_reason:
      'Iniciar el proceso aislado de Chromium en el entorno de ejecución seleccionado.',
    perm_network_connect_reason: 'Abrir únicamente los hosts que permitas.',
    perm_files_write_reason:
      'Guardar capturas de pantalla temporales hasta que se cierre la sesión del navegador.',
    setting_allowed_hosts_label: 'Hosts permitidos',
    setting_allowed_hosts_help:
      'Nombres de host separados por comas que el navegador puede visitar (por ejemplo, 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Tiempo límite de inactividad (minutos)',
    setting_run_timeout_label: 'Tiempo límite de acción (segundos)',
    setting_preview_enabled_label:
      'Mostrar fotogramas de vista previa en vivo en el chat',
    state_live: 'En vivo',
    state_ended: 'Finalizada',
    state_revoked: 'Revocada',
    state_unavailable: 'No disponible',
    ui_frame_sequence: 'Fotograma #{{seq}}',
    ui_no_frame: 'Fotograma de vista previa no disponible',
    ui_revoked_notice:
      'Se revocó el control. No se ejecutarán más acciones del navegador.',
    ui_takeover_notice: 'Has tomado el control de esta sesión del navegador.',
    diag_missing_control:
      'No se ha concedido el permiso de control del navegador.',
    diag_missing_hosts: 'No hay hosts permitidos configurados.',
    error_control_revoked:
      'Se revocó el control. Abre una nueva sesión para continuar.',
    error_host_not_allowed: 'Este host no está en la lista de permitidos.',
    error_browser_missing:
      'No se encontró ningún navegador Chromium en este entorno de ejecución.',
    error_session_not_owned:
      'Esta sesión del navegador pertenece a otra sesión de agente.',
  },
  extAgentGraph: {
    card_name: 'Grafo de agentes',
    card_summary:
      'Mapa en tiempo real de tareas, sesiones, llamadas a herramientas y subagentes.',
    card_description:
      'Muestra en tiempo real las relaciones entre tareas, sesiones, llamadas a herramientas y subagentes. Abre cualquier nodo para ir a su origen. Las sesiones y ramas que no puedes abrir nunca se muestran.',
    help_overview:
      'Abre el Grafo de agentes junto a una tarea o sesión para seguir en tiempo real los subagentes y ejecuciones de herramientas. Haz clic en cualquier nodo para ver los detalles e ir a su origen.',
    listing_task:
      'Seguir en tiempo real cómo se conectan tareas, sesiones de agente, llamadas a herramientas y subagentes.',
    listing_example:
      'Abre la ejecución de una tarea para ver su sesión, llamadas a herramientas y ejecuciones de subagentes delegados en un solo árbol.',
    listing_first_run: 'Abrir el Grafo de agentes',
    cap_live_graph:
      'Grafo en tiempo real de tareas, sesiones, llamadas a herramientas y subagentes',
    cap_jump_source: 'Ir desde cualquier nodo a su sesión o tarea de origen',
    cap_visibility_filter:
      'Filtrado estricto de visibilidad para sesiones y ramas privadas',
    keyword_graph: 'grafo',
    keyword_subagents: 'subagentes',
    keyword_lineage: 'linaje',
    panel_graph: 'Grafo de agentes',
    panel_overview: 'Vista general del grafo de agentes',
    panel_settings: 'Grafo de agentes',
    action_open_graph: 'Abrir en el Grafo de agentes',
    action_open_source: 'Abrir origen',
    command_open_graph: 'Abrir Grafo de agentes',
    perm_sessions_read_reason:
      'Leer sesiones visibles, llamadas a herramientas y subagentes para dibujar el grafo.',
    perm_tasks_read_reason: 'Mostrar qué tarea inició una sesión.',
    'setting_window-hours_label': 'Ventana de vista general (horas)',
    'setting_window-hours_help':
      'Cuántas horas de sesiones recientes incluir en la vista general (de 1 a 168).',
    'setting_max-sessions_label': 'Sesiones en la vista general',
    'setting_max-sessions_help':
      'Máximo de sesiones mostradas en el grafo de vista general (de 1 a 100).',
    'setting_turns-per-session_label': 'Turnos por sesión',
    'setting_turns-per-session_help':
      'Cuántos turnos recientes mostrar por sesión (de 1 a 20).',
    'setting_color-by_label': 'Colorear por',
    'setting_color-by_help':
      'Elige si los nodos se colorean según su tipo o su estado en tiempo real.',
    'setting_color-by_type': 'Tipo de nodo',
    'setting_color-by_status': 'Estado en tiempo real',
    kind_task: 'Tarea',
    kind_session: 'Sesión',
    kind_turn: 'Turno',
    kind_tool: 'Llamada a herramienta',
    kind_subagent: 'Subagente',
    kind_more: 'Pasos anteriores',
    status_running: 'En ejecución',
    status_waiting: 'En espera',
    status_queued: 'En cola',
    status_done: 'Completado',
    status_failed: 'Con error',
    status_cancelled: 'Cancelado',
    status_idle: 'Inactivo',
    ui_empty: 'Todavía no hay actividad visible de agentes.',
    ui_filter_all: 'Todos los nodos',
    ui_filter_active: 'Solo activos',
    ui_zoom_in: 'Acercar',
    ui_zoom_out: 'Alejar',
    ui_node_count: '{{count}} nodos',
    ui_earlier_steps: 'Pasos anteriores: +{{count}}',
    ui_click_to_show: 'Haz clic para expandir',
    state_truncated: 'El grafo se truncó (límite de nodos: {{count}}).',
    help_collapsed:
      'Los turnos finalizados aparecen contraídos. Expande un nodo para inspeccionar sus pasos.',
    error_no_permission:
      'El grafo necesita permiso para leer sesiones de agente.',
    error_no_task_permission: 'El grafo necesita permiso para leer tareas.',
    error_load_failed: 'El grafo no pudo abrir el origen. Inténtalo de nuevo.',
    error_source_unavailable: 'El objeto de origen no está disponible.',
    aria_graph_region: 'Panel del grafo de agentes',
    aria_graph_canvas: 'Diagrama del grafo de agentes',
    aria_toggle_active: 'Alternar filtro de nodos activos',
    aria_toggle_color: 'Cambiar modo de coloración de nodos',
    aria_zoom_in: 'Acercar grafo',
    aria_zoom_out: 'Alejar grafo',
    aria_select_node: 'Inspeccionar nodo {{label}}',
    aria_node_details: 'Detalles del nodo seleccionado',
    aria_open_source: 'Abrir objeto de origen',
    aria_settings_region: 'Configuración del grafo de agentes',
  },
  extAgentSessionInspector: {
    card_name: 'Inspector',
    card_summary:
      'Estadísticas y diagnóstico de sesiones con censura estricta de secretos.',
    card_description:
      'Muestra lo que Rox registró para una sesión de agente: eventos agrupados por turno y paso, localización de fallos por evento y estadísticas por turno de tokens, caché, latencia, tiempo de modelo y tiempo de herramientas. Los secretos se ocultan en la interfaz y al exportar. Las sesiones ajenas siguen siendo inaccesibles.',
    help_overview:
      'Abre Inspector junto a cualquier sesión de agente a la que tengas acceso. Alterna entre Eventos y Estadísticas, filtra por tipo de evento para localizar fallos o exporta el diagnóstico en JSON censurado.',
    listing_task:
      'Diagnosticar fallos e inspeccionar estadísticas de tokens y latencia por turno de una sesión de agente.',
    listing_example:
      'Filtra una sesión de 3 turnos por «tool» para localizar una llamada fallida e inspeccionar su origen de turno y paso.',
    listing_first_run: 'Abrir Inspector',
    cap_events_log:
      'Eventos agrupados por turno y paso con filtro de tipo y localizador de fallos',
    cap_statistics:
      'Estadísticas por turno: tokens, tasa de acierto de caché, latencia del primer token y tiempo de modelo y herramientas',
    cap_redacted_export:
      'Censura de secretos en profundidad en la interfaz y en la exportación JSON de diagnóstico',
    keyword_inspector: 'inspector',
    keyword_diagnostics: 'diagnóstico',
    keyword_statistics: 'estadísticas',
    panel_inspector: 'Inspector',
    panel_settings: 'Inspector',
    action_open_inspector: 'Abrir en Inspector',
    action_export: 'Exportar diagnóstico',
    action_locate_failure: 'Localizar fallo',
    command_export_diagnostics: 'Exportar diagnóstico de sesión',
    tool_inspect_session_title: 'Inspeccionar diagnóstico de sesión',
    perm_sessions_read_reason:
      'Mostrar eventos censurados y estadísticas de las sesiones que ya puedes abrir.',
    'setting_default-view_label': 'Pestaña predeterminada',
    'setting_default-view_help':
      'Elige si Inspector se abre en Eventos o en Estadísticas.',
    'setting_extra-redaction-patterns_label': 'Patrones adicionales de censura',
    'setting_extra-redaction-patterns_help':
      'Patrones regex adicionales aplicados sobre las reglas de censura del host; no pueden desactivar las reglas integradas.',
    view_events: 'Eventos',
    view_statistics: 'Estadísticas',
    filter_type: 'Filtrar por tipo',
    filter_failures_only: 'Solo fallos',
    status_ok: 'Correcto',
    status_running: 'En ejecución',
    status_failed: 'Con error',
    status_cancelled: 'Cancelado',
    ui_turn_step: 'Turno {{turn}} · Paso {{step}}',
    ui_ancestry: 'Turno {{turn}} / Paso {{step}}',
    ui_open_session_first:
      'Abre una sesión de agente para inspeccionar sus eventos y estadísticas.',
    ui_no_events: 'No hay eventos coincidentes registrados para esta sesión.',
    col_turn: 'Turno',
    col_steps: 'Pasos',
    col_tokens: 'Tokens',
    col_cache: 'Caché',
    col_first_token: 'Primer token',
    col_model_ms: 'Modelo',
    col_tool_ms: 'Herramientas',
    col_errors: 'Errores',
    toast_export_ready:
      'Abre Inspector en una sesión para descargar el diagnóstico JSON censurado.',
    redacted: '[oculto]',
    help_redaction:
      'Los secretos, cabeceras, argumentos sin procesar de herramientas y metadatos se ocultan en la vista y en las exportaciones.',
    error_no_access: 'No tienes acceso a esta sesión.',
    error_no_permission:
      'Inspector necesita permiso para leer sesiones de agente.',
    aria_inspector_region: 'Panel del inspector de sesiones',
    aria_settings_region: 'Configuración del inspector de sesiones',
    aria_view_tabs: 'Vistas del inspector',
    aria_tab_events: 'Mostrar eventos de la sesión',
    aria_tab_statistics: 'Mostrar estadísticas de la sesión',
    aria_locate_failure: 'Ir al primer evento fallido',
    aria_export_diagnostics: 'Exportar diagnóstico JSON censurado',
    aria_failures_only: 'Mostrar solo eventos fallidos',
    aria_select_event:
      'Seleccionar evento {{type}} en el turno {{turn}}, paso {{step}}',
    aria_event_detail: 'Detalles y origen del evento seleccionado',
    aria_stats_table: 'Estadísticas de sesión por turno',
  },
  extAgentTerminals: {
    card_name: 'Terminales de agente',
    card_summary: 'Observa las terminales del agente y toma el control.',
    card_description:
      'Proporciona al agente terminales que permanecen abiertas entre llamadas a herramientas y aparecen como pestañas junto a la sesión. Puedes ver la salida, tomar el control y detener el comando. Otros perfiles no ven la transmisión.',
    help_passwords:
      'Nunca dejes que el agente escriba contraseñas. Introdúcelas tú.',
    listing_first_run: 'Abrir terminales de agente',
    panel_terminals: 'Terminales de agente',
    panel_settings: 'Configuración de terminales de agente',
    action_take_over: 'Tomar el control',
    action_stop: 'Detener',
    adapter_terminal: 'Adaptador ejecutor PTY de terminal de agente',
    tool_open_title: 'Abrir terminal',
    tool_send_title: 'Enviar a la terminal',
    tool_read_title: 'Leer salida de la terminal',
    tool_signal_title: 'Enviar señal a la terminal',
    tool_close_title: 'Cerrar terminal',
    tool_list_title: 'Listar terminales',
    perm_sessions_read_reason:
      'Asociar terminales a la sesión activa y a su perfil propietario.',
    perm_process_launch_reason:
      'Iniciar un intérprete de comandos en el equipo de la sesión.',
    'setting_max-agent-terminals_label': 'Máximo de terminales abiertas',
    'setting_max-read-bytes_label': 'Búfer máximo de lectura (bytes)',
    'setting_idle-silence-ms_label': 'Ventana de silencio por inactividad (ms)',
    'setting_timeout-ms_label': 'Tiempo límite de espera del comando (ms)',
    setting_cols_label: 'Columnas de la terminal',
    setting_rows_label: 'Filas de la terminal',
    badge_agent_control: 'Control del agente',
    badge_user_control: 'Control del usuario',
    label_terminal_output: 'Salida de la terminal',
    state_no_terminals: 'No hay terminales activas para esta sesión.',
    toast_stopped: 'Terminal detenida.',
    error_taken_over:
      'Tú controlas esta terminal. El agente solo puede leerla.',
    error_limit: 'Se alcanzó el límite de terminales. Cierra una primero.',
    error_not_found: 'No se encontró la terminal.',
  },
  extAgentTraces: {
    card_name: 'Trazas de agentes',
    card_summary:
      'Línea temporal de llamadas a herramientas, esperas, errores y subagentes con depuración de secretos.',
    card_description:
      'Consulta dónde emplea el tiempo un agente en cada turno: llamadas a herramientas, esperas de tu respuesta, errores y subagentes. Filtra tramos, identifica la llamada superpuesta más larga, compara turnos y exporta OTLP JSON o HTML censurados.',
    help_overview:
      'Abre el panel de Trazas en cualquier sesión de agente visible para inspeccionar totales por fase, encontrar la llamada superpuesta más lenta y exportar líneas temporales depuradas.',
    listing_task:
      'Inspeccionar dónde empleó el tiempo un turno del agente entre herramientas, esperas, errores y subagentes.',
    listing_example:
      'Encuentra la más lenta de tres llamadas a herramientas superpuestas y exporta una instantánea de traza censurada.',
    listing_first_run: 'Abrir Trazas de agentes',
    cap_waterfall:
      'Cascada de turnos con desglose por fases y unión de intervalos',
    cap_slowest_call:
      'Resaltado automático de la llamada superpuesta más larga',
    cap_redacted_export:
      'Depuración de secretos en la interfaz y en exportaciones OTLP JSON y HTML',
    keyword_traces: 'trazas',
    keyword_waterfall: 'cascada',
    keyword_otlp: 'otlp',
    panel_trace: 'Traza',
    panel_overview: 'Trazas',
    panel_settings: 'Trazas de agentes',
    action_trace_session: 'Trazar esta sesión',
    action_export_otlp: 'Exportar OTLP JSON',
    action_export_html: 'Exportar instantánea HTML',
    command_open_traces: 'Abrir Trazas de agentes',
    tool_agent_traces_title: 'Inspeccionar trazas de agentes',
    perm_sessions_read_reason:
      'Leer la proyección de registro censurada de las sesiones que puedes abrir para construir la línea temporal.',
    perm_network_connect_reason:
      'Opcional: enviar trazas OTLP censuradas a un host colector que configures.',
    'setting_redaction-patterns_label': 'Patrones adicionales de censura',
    'setting_redaction-patterns_help':
      'Patrones regex separados por comas o saltos de línea que se suman a las reglas integradas de secretos.',
    'setting_export-includes-arguments_label':
      'Incluir argumentos censurados en las exportaciones',
    'setting_export-includes-arguments_help':
      'Desactivado de forma predeterminada. Incluso activado, todos los secretos detectados se reemplazan por [redacted].',
    'setting_otlp-endpoint_label': 'Punto de conexión de trazas OTLP/HTTP',
    'setting_otlp-endpoint_help':
      'URL opcional del colector para exportar turnos automáticamente.',
    'setting_auto-export_label':
      'Exportar automáticamente los turnos terminados',
    'setting_auto-export_help':
      'Desactivado de forma predeterminada. Requiere el permiso opcional network.connect.',
    phase_waiting: 'Esperándote',
    phase_startup: 'Iniciando',
    phase_compaction: 'Compactación',
    phase_tools: 'Herramientas',
    phase_subagents: 'Subagentes',
    phase_writing: 'Escribiendo',
    phase_thinking: 'Pensando',
    phase_model: 'Modelo',
    filter_all: 'Todo',
    filter_tools: 'Herramientas',
    filter_subagents: 'Subagentes',
    filter_waits: 'Esperas',
    filter_errors: 'Errores',
    label_slowest: 'Llamada más lenta',
    ui_turn_label: 'Turno #{{index}}',
    ui_compare_none: 'Sin comparación',
    ui_compare_heading: 'Comparación de turnos',
    ui_filter_placeholder: 'Filtrar tramos…',
    ui_open_session_first:
      'Abre una sesión de agente para inspeccionar su traza.',
    ui_no_turns: 'Todavía no hay turnos registrados para esta sesión.',
    ui_timing_unavailable:
      'Se detectó historial reproducido: los tiempos por tramo pueden ser aproximados.',
    help_redaction:
      'Las vistas de la interfaz y las exportaciones reemplazan claves, tokens y contraseñas por [redacted].',
    error_no_permission:
      'Trazas de agentes necesita permiso para leer sesiones de agente.',
    error_no_turn: 'Esta sesión no tiene ese turno.',
    error_export_blocked:
      'La exportación automática necesita el permiso opcional network.connect.',
    error_collector_failed: 'El colector OTLP no aceptó la traza.',
    aria_traces_region: 'Panel de trazas de agentes',
    aria_overview_region: 'Vista general de trazas de agentes',
    aria_settings_region: 'Configuración de trazas de agentes',
    aria_select_turn: 'Seleccionar turno',
    aria_compare_turn: 'Seleccionar turno para comparar',
    aria_filter_query: 'Filtrar tramos por texto',
    aria_filter_kind: 'Filtrar tramos por categoría',
    aria_export_otlp: 'Exportar OTLP JSON censurado',
    aria_export_html: 'Exportar instantánea HTML censurada',
  },
  extCatalogSources: {
    card_name: 'Fuentes de catálogo',
    card_summary:
      'Importa índices externos firmados de extensiones a la cola de borradores de curación.',
    card_description:
      'Añade fuentes externas firmadas de índices de extensiones para curadores. Cada entrada verificada queda estrictamente como borrador pendiente de revisión: nada se publica automáticamente ni se puede instalar directamente. Si desactivas esta extensión, el Rox Marketplace principal sigue funcionando.',
    help_overview:
      'Configura cada URL de fuente con su clave pública Ed25519 fijada. Las firmas ausentes o no válidas se rechazan antes de crear ningún borrador.',
    listing_first_run: 'Abrir cola de borradores de curación',
    panel_settings: 'Fuentes de catálogo',
    panel_drafts: 'Borradores de curación (externos)',
    command_import: 'Importar índice firmado a borradores de curación',
    tool_read_title: 'Listar fuentes de catálogo y borradores',
    perm_network_connect_reason:
      'Descargar el archivo de índice firmado y su firma Ed25519 independiente.',
    perm_profile_read_reason:
      'Leer las fuentes de catálogo externas configuradas y los borradores preparados.',
    perm_profile_write_reason:
      'Guardar definiciones de fuentes de catálogo externas y claves públicas fijadas.',
    perm_catalog_propose_reason:
      'Enviar entradas verificadas de extensiones externas como borradores de curación sin publicarlas ni instalarlas.',
    setting_sources_label: 'Fuentes de índices firmados',
    setting_sources_help:
      'Lista de URL HTTPS de índices emparejadas con claves públicas Ed25519 fijadas.',
    setting_max_bytes_label: 'Tamaño máximo del índice (bytes)',
    setting_timeout_label: 'Tiempo límite de descarga (ms)',
    ui_draft_badge: 'Borrador (requiere revisión de curación)',
    ui_no_drafts: 'Todavía no hay borradores de índices externos preparados',
    ui_source_hash: 'Hash de contenido: {{hash}}',
    ui_import_requested:
      'Importación de índice firmado enviada a borradores de curación',
    error_signature_invalid:
      'La firma del índice no coincide con la clave fijada. No se importó nada.',
    error_signature_missing:
      'El índice no tiene firma independiente. No se importó nada.',
    error_not_curator: 'Solo un curador puede importar un índice externo.',
    error_fetch_failed: 'No se pudo descargar el índice.',
    error_too_large: 'El índice supera el tamaño máximo permitido.',
    diag_no_network:
      'El permiso de red no está concedido; las importaciones de índices externos están desactivadas.',
    diag_invalid_source_url:
      'Una o más URL de fuente configuradas no son puntos de conexión HTTPS válidos.',
  },
  extChatStyling: {
    card_name: 'Estilo de conversación',
    card_summary:
      'Estilo reversible para mensajes, redactor y actividad usando tokens de diseño de Rox en temas claro y oscuro.',
    card_description:
      'Ofrece un estilo alternativo para mensajes de usuario, redactor, filas de herramientas e indicadores de trabajo basado estrictamente en los tokens semánticos de diseño de Rox. Funciona en temas claro y oscuro, conserva borradores y foco al alternarlo y restaura al instante el aspecto original al desactivarlo.',
    help_overview:
      'Las animaciones se desactivan automáticamente si tu sistema solicita reducir el movimiento. Al desactivar la extensión se restaura el estilo original sin atributos residuales.',
    listing_first_run: 'Previsualizar Estilo de conversación',
    panel_style_preview: 'Vista previa de Estilo de conversación',
    panel_settings: 'Estilo de conversación',
    command_toggle_styling: 'Alternar estilo de conversación',
    'setting_user-bubbles_label': 'Burbujas para mensajes del usuario',
    setting_composer_label: 'Estilo del redactor',
    setting_composer_default: 'Estándar',
    setting_composer_raised: 'Elevado',
    'setting_tool-rows_label': 'Filas de llamadas a herramientas',
    'setting_tool-rows_surface': 'Superficie rellena',
    'setting_tool-rows_outline': 'Contorno',
    'setting_tool-rows_plain': 'Sencillo',
    'setting_compact-work-rows_label': 'Filas de trabajo compactas',
    'setting_work-indicator_label': 'Indicador de trabajo',
    'setting_work-indicator_rox': 'Estándar',
    'setting_work-indicator_grid': 'Cuadrícula',
    'setting_work-indicator_dots': 'Puntos',
    'setting_label-shimmer_label': 'Brillo en etiquetas de trabajo activas',
    'setting_code-chips_label': 'Etiquetas de código en línea con contorno',
    ui_preview_user_msg: 'Vista previa de borrador',
    ui_preview_tool_row: 'Ejecutando comprobación en el espacio de trabajo',
    error_variant_invalid:
      'Se rechazó la variante de estilo no válida; se mantiene el aspecto original de la conversación.',
    diag_variant_unmounted:
      'El estilo de chat está activado, pero no hay ninguna raíz de chat conectada en este momento.',
  },
  extComputerControl: {
    card_name: 'Control del equipo',
    card_summary:
      'Deja que un agente trabaje en una ventana que tú elijas en macOS o Windows.',
    card_description:
      'El agente solo puede ver y controlar la ventana que elijas. Las contraseñas, pantallas de inicio de sesión, avisos de permisos y todas las demás ventanas quedan fuera de su alcance. Al revocar el acceso se detiene la entrada al instante.',
    tool_act_title: 'Controlar la ventana seleccionada',
    adapter_desktop_title: 'Adaptador de control de ventanas de escritorio',
    panel_settings: 'Control del equipo',
    perm_computer_control_reason:
      'Observar y enviar clics o texto únicamente a la ventana que elijas.',
    perm_sessions_read_reason:
      'Vincular las concesiones de ventana a la sesión de agente activa.',
    perm_process_launch_reason:
      'Iniciar el asistente de escritorio firmado de Rox en macOS o Windows.',
    setting_system_input_label:
      'Permitir solicitudes para usar el ratón y el teclado del sistema',
    setting_lease_label: 'El acceso finaliza tras (minutos)',
    setting_max_hold_label: 'Duración máxima de pulsación del ratón (ms)',
    setting_protected_apps_label:
      'Aplicaciones adicionales que el agente nunca podrá tocar (separadas por comas)',
    setting_screenshot_edge_label:
      'Lado largo máximo de captura de pantalla (px)',
    picker_title: 'Elige una ventana para el agente',
    picker_empty: 'No se puede compartir ninguna ventana en este momento.',
    action_grant_window: 'Compartir ventana seleccionada',
    action_revoke: 'Revocar acceso',
    action_stop: 'Detener control del equipo',
    status_ready: 'Listo para seleccionar ventana',
    error_protected_surface:
      'Esta ventana está protegida y no se puede controlar.',
    error_window_not_selected:
      'El agente solo puede trabajar en la ventana que seleccionaste.',
    error_secure_field_focused:
      'La entrada se pausa mientras haya un campo de contraseña activo.',
    error_lease_revoked: 'Se revocó el acceso. Vuelve a elegir la ventana.',
    error_lease_expired: 'El acceso ha caducado. Vuelve a elegir la ventana.',
    error_session_locked:
      'La pantalla está bloqueada. El control del equipo está en pausa.',
    error_helper_unavailable:
      'El asistente no está en ejecución. Abre la configuración de la extensión.',
    error_os_permission_missing:
      'Concede permisos de Accesibilidad y Grabación de pantalla al asistente de Rox en los ajustes del sistema.',
    error_unsupported_platform:
      'El control del equipo solo funciona en escritorio macOS y Windows.',
    help_undo:
      'La entrada ya enviada no se puede deshacer. Comprueba la ventana antes del siguiente paso.',
  },
  extConnectionsManager: {
    card_name: 'Conexiones',
    card_summary: 'Gestiona conectores y servidores MCP externos.',
    card_description:
      'Una sola página para tus aplicaciones conectadas y servidores MCP personalizados. Añade un servidor, pruébalo, actívalo o desactívalo y elimínalo. Un servidor desactivado no ofrece herramientas al agente.',
    help_overview:
      'Desactivar la extensión conserva tus servidores MCP guardados en Configuración. Eliminar un servidor borra su autorización OAuth.',
    listing_first_run: 'Añadir un servidor MCP',
    page_connections_title: 'Conexiones',
    action_add: 'Añadir servidor MCP',
    action_test: 'Probar conexión',
    action_enable: 'Activar',
    action_disable: 'Desactivar',
    action_remove: 'Eliminar',
    tool_probe_title: 'Probar conexión con servidor MCP',
    tool_invoke_title: 'Llamar a herramienta MCP gestionada',
    perm_connections_manage_reason:
      'Listar, añadir, activar, desactivar, probar y eliminar tus servidores MCP.',
    perm_sessions_read_reason:
      'Actualizar el estado de conexión en las sesiones abiertas.',
    perm_network_connect_reason:
      'Comprobar los servidores guardados que cumplan el filtro de direcciones y la lista permitida de la organización.',
    setting_allowed_hosts_label: 'Hosts de servidor permitidos',
    setting_allowed_hosts_help:
      'Patrones de host separados por comas (p. ej., mcp.example.com, *.example.com). Si se deja vacío, solo se aplica el filtro de direcciones de Rox.',
    setting_confirm_before_enable_label:
      'Confirmar antes de activar un servidor',
    form_name_label: 'Nombre del servidor',
    form_url_label: 'URL del servidor',
    status_enabled: 'Activado',
    status_disabled: 'Desactivado',
    test_ok: 'Conectado. Herramientas: {{count}}',
    test_failed: 'No se pudo conectar: {{reason}}',
    ui_empty: 'Todavía no se han añadido servidores MCP personalizados.',
    ui_server_added: 'Servidor {{name}} añadido.',
    error_host_not_allowed: 'Tu organización no permite esta dirección.',
    error_name_taken: 'Ya existe un servidor con este nombre.',
    error_conflict: 'La lista cambió. Revísala e inténtalo de nuevo.',
    error_invalid_draft:
      'Comprueba el nombre del servidor, la URL y las cabeceras.',
    confirm_enable:
      'Este servidor recibirá las solicitudes que hagan tus agentes. ¿Quieres activarlo?',
    diag_missing_permission:
      'Concede el permiso connections.manage para gestionar servidores MCP.',
  },
  extConnectorDingtalk: {
    card_name: 'Datos de trabajo de DingTalk',
    card_summary: 'Lee tu agenda de DingTalk desde Rox mediante dws.',
    card_description:
      'Conecta la cuenta de DingTalk que usa dws en tu equipo. El agente lee la agenda que tu cuenta puede ver. Si se rechaza la autorización, la acción se detiene: Rox no reintenta ni inicia una nueva sesión. Rox no instala dws.',
    tool_run_title: 'Leer agenda de DingTalk',
    adapter_cli_title: 'Adaptador de proveedor dws',
    setting_bin_dir_label: 'Carpeta con dws',
    setting_allow_changes_label: 'Permitir cambios',
    setting_timeout_label: 'Tiempo límite del comando (ms)',
    help_admin:
      'El administrador de tu organización debe permitir el acceso por CLI en la consola de desarrolladores de DingTalk.',
    detail_connected_as: 'Sesión iniciada como {{name}}, {{corp}}',
    account_title: 'Cuenta de DingTalk',
    status_connected: 'Conectado',
    status_disconnected: 'No conectado',
    status_checking: 'Comprobando',
    status_unavailable: 'No disponible',
    action_connect: 'Conectar DingTalk',
    action_sign_out: 'Cerrar sesión',
    action_retry: 'Reintentar',
    action_cancel: 'Cancelar',
    action_open: 'Abrir página de autorización',
    sign_out_body:
      'Esto también cierra la sesión de la CLI en tu terminal en ese equipo.',
    perm_launch: 'Ejecutar la CLI del proveedor dws en el equipo elegido.',
    perm_read: 'Leer los datos que tu cuenta puede ver.',
    perm_write: 'Modificar datos después de que lo permitas.',
    perm_connect: 'Iniciar y cerrar sesión con la cuenta.',
    help_shared:
      'La CLI mantiene un inicio de sesión por equipo. Rox y tu terminal lo comparten.',
    help_disable:
      'Desactivar la extensión quita su herramienta, su guía y la sección de cuenta. Tus documentos y sesiones de Rox se conservan.',
    error_cli_missing:
      'dws no está instalado en este equipo. Rox no lo instala. Instálalo por tu cuenta o indica la carpeta en Configuración.',
    error_cli_not_executable:
      'Se encontró dws, pero no se puede ejecutar. Comprueba los permisos del archivo.',
    error_platform:
      'DingTalk no es compatible con la plataforma de este equipo.',
    error_no_runtime: 'Elige primero un equipo para esta extensión.',
    error_signed_out:
      'DingTalk no está conectado. Conéctalo en la página de la extensión.',
    error_unverified:
      'No se pudo confirmar el inicio de sesión de DingTalk. Inténtalo de nuevo.',
    error_auth_denied:
      'Se rechazó la autorización. No se escribió nada ni se inició una nueva sesión.',
    error_change_not_allowed:
      'Esta acción modifica datos. Los cambios no están permitidos para esta extensión.',
    error_command_failed: 'El comando falló.',
    error_timeout: 'El comando no terminó a tiempo.',
    error_output_too_large: 'El comando devolvió más de 1 MiB.',
    error_revoked: 'Se revocó el acceso. No se ejecutó el comando.',
  },
  extConnectorFeishu: {
    card_name: 'Documentos de Feishu / Lark',
    card_summary:
      'Lee y edita documentos de Feishu desde Rox mediante lark-cli.',
    card_description:
      'Conecta la cuenta de Feishu o Lark que ya usa lark-cli en tu equipo. El agente abre los documentos a los que tienes acceso y, cuando permitas cambios, los edita. Rox no instala lark-cli.',
    tool_run_title: 'Ejecutar acción en documento de Feishu',
    adapter_cli_title: 'Adaptador de proveedor lark-cli',
    setting_bin_dir_label: 'Carpeta con lark-cli',
    setting_allow_changes_label: 'Permitir cambios',
    setting_timeout_label: 'Tiempo límite del comando (ms)',
    settings_link_app: 'Vincular aplicación',
    error_no_app:
      'No hay ninguna aplicación de Feishu vinculada en lark-cli. Vincula primero una aplicación.',
    confirm_replace_app:
      'Vincular otra aplicación reemplaza la configuración actual de lark-cli y sus inicios de sesión.',
    account_title: 'Cuenta de Feishu',
    status_connected: 'Conectado',
    status_disconnected: 'No conectado',
    status_checking: 'Comprobando',
    status_unavailable: 'No disponible',
    action_connect: 'Conectar Feishu',
    action_sign_out: 'Cerrar sesión',
    action_retry: 'Reintentar',
    action_cancel: 'Cancelar',
    action_open: 'Abrir página de autorización',
    sign_out_body:
      'Esto también cierra la sesión de la CLI en tu terminal en ese equipo.',
    perm_launch: 'Ejecutar la CLI del proveedor lark-cli en el equipo elegido.',
    perm_read: 'Leer los datos que tu cuenta puede ver.',
    perm_write: 'Modificar datos después de que lo permitas.',
    perm_connect: 'Iniciar y cerrar sesión con la cuenta.',
    help_shared:
      'La CLI mantiene un inicio de sesión por equipo. Rox y tu terminal lo comparten.',
    help_disable:
      'Desactivar la extensión quita su herramienta, su guía y la sección de cuenta. Tus documentos y sesiones de Rox se conservan.',
    error_cli_missing:
      'lark-cli no está instalado en este equipo. Rox no lo instala. Instálalo por tu cuenta o indica la carpeta en Configuración.',
    error_cli_not_executable:
      'Se encontró lark-cli, pero no se puede ejecutar. Comprueba los permisos del archivo.',
    error_platform: 'Feishu no es compatible con la plataforma de este equipo.',
    error_no_runtime: 'Elige primero un equipo para esta extensión.',
    error_signed_out:
      'Feishu no está conectado. Conéctalo en la página de la extensión.',
    error_unverified:
      'No se pudo confirmar el inicio de sesión de Feishu. Inténtalo de nuevo.',
    error_auth_denied:
      'Se rechazó la autorización. No se escribió nada ni se inició una nueva sesión.',
    error_change_not_allowed:
      'Esta acción modifica datos. Los cambios no están permitidos para esta extensión.',
    error_command_failed: 'El comando falló.',
    error_timeout: 'El comando no terminó a tiempo.',
    error_output_too_large: 'El comando devolvió más de 1 MiB.',
    error_revoked: 'Se revocó el acceso. No se ejecutó el comando.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary:
      'Consulta tu agenda de Tencent Meeting en Rox mediante tmeet.',
    card_description:
      'Conecta la cuenta de Tencent Meeting que usa tmeet en tu equipo. El agente lista las reuniones del día en tu zona horaria. Modificar una reunión requiere tu permiso aparte. Rox no instala tmeet.',
    tool_run_title: 'Listar o actualizar agenda de Tencent Meeting',
    adapter_cli_title: 'Adaptador de proveedor tmeet',
    setting_bin_dir_label: 'Carpeta con tmeet',
    setting_allow_changes_label: 'Permitir cambios',
    setting_timeout_label: 'Tiempo límite del comando (ms)',
    setting_time_zone_label: 'Zona horaria para las listas de reuniones',
    detail_connected_as: 'Sesión iniciada como {{name}}',
    help_tz: 'Las horas se muestran en la zona horaria de tu perfil de Rox.',
    account_title: 'Cuenta de Tencent Meeting',
    status_connected: 'Conectado',
    status_disconnected: 'No conectado',
    status_checking: 'Comprobando',
    status_unavailable: 'No disponible',
    action_connect: 'Conectar Tencent Meeting',
    action_sign_out: 'Cerrar sesión',
    action_retry: 'Reintentar',
    action_cancel: 'Cancelar',
    action_open: 'Abrir página de autorización',
    sign_out_body:
      'Esto también cierra la sesión de la CLI en tu terminal en ese equipo.',
    perm_launch: 'Ejecutar la CLI del proveedor tmeet en el equipo elegido.',
    perm_read: 'Leer los datos que tu cuenta puede ver.',
    perm_write: 'Modificar datos después de que lo permitas.',
    perm_connect: 'Iniciar y cerrar sesión con la cuenta.',
    help_shared:
      'La CLI mantiene un inicio de sesión por equipo. Rox y tu terminal lo comparten.',
    help_disable:
      'Desactivar la extensión quita su herramienta, su guía y la sección de cuenta. Tus documentos y sesiones de Rox se conservan.',
    error_cli_missing:
      'tmeet no está instalado en este equipo. Rox no lo instala. Instálalo por tu cuenta o indica la carpeta en Configuración.',
    error_cli_not_executable:
      'Se encontró tmeet, pero no se puede ejecutar. Comprueba los permisos del archivo.',
    error_platform:
      'Tencent Meeting no es compatible con la plataforma de este equipo.',
    error_no_runtime: 'Elige primero un equipo para esta extensión.',
    error_signed_out:
      'Tencent Meeting no está conectado. Conéctalo en la página de la extensión.',
    error_unverified:
      'No se pudo confirmar el inicio de sesión de Tencent Meeting. Inténtalo de nuevo.',
    error_auth_denied:
      'Se rechazó la autorización. No se escribió nada ni se inició una nueva sesión.',
    error_change_not_allowed:
      'Esta acción modifica datos. Los cambios no están permitidos para esta extensión.',
    error_command_failed: 'El comando falló.',
    error_timeout: 'El comando no terminó a tiempo.',
    error_output_too_large: 'El comando devolvió más de 1 MiB.',
    error_revoked: 'Se revocó el acceso. No se ejecutó el comando.',
  },
  extConnectorWecom: {
    card_name: 'Directorio de WeCom',
    card_summary:
      'Busca compañeros en el directorio de WeCom desde Rox mediante wecom-cli.',
    card_description:
      'Conecta el bot de WeCom que usa wecom-cli en tu equipo. El agente busca en el directorio por nombre y muestra el departamento y el cargo de la persona. Rox no instala wecom-cli.',
    tool_run_title: 'Buscar en el directorio de WeCom',
    adapter_cli_title: 'Adaptador de proveedor wecom-cli',
    setting_bin_dir_label: 'Carpeta con wecom-cli',
    setting_allow_changes_label: 'Permitir cambios',
    setting_timeout_label: 'Tiempo límite del comando (ms)',
    help_no_revoke:
      'wecom-cli no puede revocar su autorización. Al desconectar se bloquean de inmediato todos los comandos en Rox. El inicio de sesión de la CLI en el equipo permanece hasta que lo elimines tú.',
    action_disconnect: 'Desconectar',
    action_change_bot: 'Cambiar bot',
    account_title: 'Cuenta de WeCom',
    status_connected: 'Conectado',
    status_disconnected: 'No conectado',
    status_checking: 'Comprobando',
    status_unavailable: 'No disponible',
    action_connect: 'Conectar WeCom',
    action_sign_out: 'Cerrar sesión',
    action_retry: 'Reintentar',
    action_cancel: 'Cancelar',
    action_open: 'Abrir página de autorización',
    sign_out_body:
      'Esto también cierra la sesión de la CLI en tu terminal en ese equipo.',
    perm_launch:
      'Ejecutar la CLI del proveedor wecom-cli en el equipo elegido.',
    perm_read: 'Leer los datos que tu cuenta puede ver.',
    perm_write: 'Modificar datos después de que lo permitas.',
    perm_connect: 'Conectar y desconectar la cuenta de WeCom.',
    help_shared:
      'La CLI mantiene un inicio de sesión por equipo. Rox y tu terminal lo comparten.',
    help_disable:
      'Desactivar la extensión quita su herramienta, su guía y la sección de cuenta. Tus documentos y sesiones de Rox se conservan.',
    error_cli_missing:
      'wecom-cli no está instalado en este equipo. Rox no lo instala. Instálalo por tu cuenta o indica la carpeta en Configuración.',
    error_cli_not_executable:
      'Se encontró wecom-cli, pero no se puede ejecutar. Comprueba los permisos del archivo.',
    error_platform: 'WeCom no es compatible con la plataforma de este equipo.',
    error_no_runtime: 'Elige primero un equipo para esta extensión.',
    error_signed_out:
      'WeCom no está conectado. Conéctalo en la página de la extensión.',
    error_unverified:
      'No se pudo confirmar el inicio de sesión de WeCom. Inténtalo de nuevo.',
    error_auth_denied:
      'Se rechazó la autorización. No se escribió nada ni se inició una nueva sesión.',
    error_change_not_allowed:
      'Esta acción modifica datos. Los cambios no están permitidos para esta extensión.',
    error_command_failed: 'El comando falló.',
    error_timeout: 'El comando no terminó a tiempo.',
    error_output_too_large: 'El comando devolvió más de 1 MiB.',
    error_revoked: 'Se revocó el acceso. No se ejecutó el comando.',
  },
  extControlPackage: {
    card_name: 'Paquete de aceptación de control',
    card_summary:
      'Paquete solo para pruebas con un comando, un panel lateral y un controlador de eventos para verificar la extensibilidad del host.',
    card_description:
      'Se conecta mediante el SDK estándar de extensiones de Rox sin ningún caso especial en el host. Excluido de las 50 adaptaciones curadas del catálogo.',
    listing_task:
      'Verificar el registro de comandos, paneles y eventos, las comprobaciones de permisos y el desmontaje limpio.',
    listing_example:
      'Ejecuta el comando de ping de control, inspecciona el panel lateral, entrega un evento dos veces y desactiva el paquete.',
    listing_first_run: 'Ejecutar ping de control',
    cap_command: 'Registra una acción en la paleta de comandos',
    cap_panel: 'Muestra un panel lateral en documentos y tareas',
    cap_event:
      'Gestiona object.opened y notification.received de forma idempotente',
    command_ping: 'Control: ejecutar comprobación de ping',
    command_ping_keyword: 'control ping aceptación',
    panel_title: 'Estado del paquete de control',
    panel_no_target: 'Sin objeto activo',
    panel_target_label: 'Destino',
    panel_ping_count_label: 'Pings completados',
    panel_last_marker_label: 'Último marcador',
    panel_event_count_label: 'Eventos únicos',
    panel_none: 'Ninguno',
    perm_tasks_read_reason:
      'Lee una lista acotada de tareas durante el comando de ping de control para demostrar la aplicación de permisos del host.',
    setting_marker_prefix_label: 'Prefijo de marcador',
    setting_marker_prefix_help:
      'Prefijo escrito en el marcador de ping en el almacenamiento de la extensión.',
    toast_ping_done: 'Ping de control {{marker}} ({{count}} tareas)',
    diag_not_active: 'El paquete de control no está activo.',
    diag_permission_missing:
      'No se ha concedido la capacidad requerida tasks.read.',
  },
  extConversationGroups: {
    card_name: 'Grupos de conversaciones',
    card_summary:
      'Ordena y agrupa conversaciones en secciones plegables con acciones en lote permitidas.',
    card_description:
      'Organiza conversaciones con orden manual, modos de ordenación y secciones plegables. Ejecuta acciones en lote sobre las conversaciones seleccionadas comprobando los permisos elemento por elemento e informando de resultados parciales. El orden se conserva entre reinicios por perfil.',
    help_overview:
      'Cambia el orden a Manual para arrastrar conversaciones al orden que quieras, o selecciona varias conversaciones para aplicar acciones en lote.',
    listing_first_run: 'Abrir Grupos de conversaciones',
    panel_groups: 'Grupos de conversaciones',
    panel_settings: 'Grupos de conversaciones',
    action_bulk: 'Acción en lote de conversaciones',
    command_collapse_all: 'Contraer todas las secciones de conversaciones',
    perm_sessions_read_reason:
      'Listar las conversaciones que puedes abrir para ordenarlas y agruparlas.',
    perm_sessions_write_reason:
      'Archivar, restaurar o marcar conversaciones seleccionadas cuando tengas permiso.',
    perm_profile_read_reason:
      'Asociar el orden guardado, los grupos personalizados y las secciones contraídas al perfil activo.',
    'setting_sort-mode_label': 'Criterio de ordenación',
    'setting_sort-mode_manual': 'Manual',
    'setting_sort-mode_recent': 'Más recientes',
    'setting_sort-mode_waiting': 'Más tiempo en espera',
    'setting_sort-mode_created': 'Fecha de creación',
    'setting_group-by_label': 'Agrupar por',
    'setting_group-by_none': 'Ninguno',
    'setting_group-by_status': 'Estado',
    'setting_group-by_type': 'Tipo',
    'setting_group-by_custom': 'Grupos personalizados',
    'setting_confirm-bulk_label':
      'Preguntar antes de ejecutar acciones en lote',
    ui_result_partial:
      '{{done}} completadas, {{refused}} rechazadas, {{unchanged}} sin cambios',
    ui_ungrouped: 'Sin agrupar',
    ui_empty: 'No hay conversaciones en esta sección',
    error_no_permission: 'No puedes modificar esta conversación.',
    error_order_not_saved: 'No se pudo guardar el orden de conversaciones.',
    diag_missing_sessions_read:
      'Grupos de conversaciones necesita sessions.read para listar conversaciones.',
    diag_missing_sessions_write:
      'Las acciones en lote no están disponibles porque sessions.write está revocado.',
  },
  extConversationTitles: {
    card_name: 'Títulos que siguen la conversación',
    card_summary:
      'Actualiza títulos automáticos cuando cambia el tema y respeta los títulos manuales.',
    card_description:
      'Cuando cambia el tema de una conversación, su título automático se actualiza a partir de tus mensajes usando model.call y sessions.rename. Un título adecuado se conserva tal cual, y un título editado manualmente nunca se sobrescribe.',
    help_overview:
      'Desactivar la extensión conserva intactos todos los títulos actuales y mantiene activo el nombrado integrado por primer mensaje. Usa «Conservar este título» para bloquear cualquier título frente a actualizaciones automáticas.',
    listing_first_run: 'Actualizar título de la conversación ahora',
    command_refresh_title: 'Actualizar título ahora',
    keyword_title: 'título',
    keyword_rename: 'renombrar',
    action_pin_title: 'Conservar este título',
    panel_settings: 'Títulos que siguen la conversación',
    perm_sessions_read_reason:
      'Leer tus mensajes para decidir si el título debe actualizarse.',
    perm_sessions_write_reason:
      'Renombrar conversaciones cuyo título se generó automáticamente.',
    perm_model_call_reason:
      'Pedir a un modelo rápido un título conciso cuando cambia el tema.',
    'setting_target-words_label': 'Longitud objetivo del título (palabras)',
    'setting_target-words_help':
      'Número objetivo de palabras para títulos no CJK, de 1 a 20.',
    'setting_target-cjk-characters_label':
      'Longitud objetivo del título (caracteres CJK)',
    'setting_target-cjk-characters_help':
      'Número objetivo de caracteres para títulos CJK, de 2 a 40.',
    'setting_max-input-bytes_label': 'Entrada máxima de mensajes (bytes)',
    'setting_max-input-bytes_help':
      'Las conversaciones que superen este límite en bytes JSON se omiten sin truncar.',
    'setting_max-output-tokens_label': 'Máximo de tokens de salida',
    'setting_max-output-tokens_help':
      'Límite de tokens para la respuesta del modelo de títulos, de 8 a 128.',
    'setting_timeout-ms_label': 'Tiempo límite del modelo (ms)',
    'setting_timeout-ms_help':
      'Tiempo máximo de espera para una llamada de generación de título, de 1000 a 60000 ms.',
    setting_scope_label: 'Dónde se actualizan los títulos',
    setting_scope_help:
      'Elige solo chats clásicos o tanto chats clásicos como sesiones de agente.',
    setting_scope_classic: 'Solo chats clásicos de IA',
    setting_scope_all: 'Chats clásicos de IA y sesiones de agente',
    'setting_min-prompts-before-retitle_label':
      'Mensajes mínimos antes de actualizar automáticamente',
    'setting_min-prompts-before-retitle_help':
      'Número de mensajes del usuario necesarios antes de comprobar automáticamente cambios de tema.',
    ui_pinned_badge: 'Título fijado (manual)',
    ui_generated_badge: 'Título automático',
    ui_title_updated: 'Título actualizado a «{{title}}»',
    ui_title_unchanged: 'El título actual sigue encajando con el tema.',
    ui_title_pinned_toast:
      'Título bloqueado frente a actualizaciones automáticas.',
    ui_diag_ok: 'Títulos que siguen la conversación funciona correctamente.',
    error_title_pinned:
      'Este título se editó manualmente y nunca se sobrescribe automáticamente.',
    error_input_too_large:
      'Los mensajes superan el límite de bytes. El título no ha cambiado.',
    error_not_admitted:
      'Los títulos automáticos están en pausa: se alcanzó la cuota de uso de IA.',
    error_empty_title: 'El modelo devolvió un título vacío o no válido.',
    error_permission_denied:
      'Faltan permisos necesarios (sessions.read, sessions.write, model.call).',
    error_invalid_settings:
      'La configuración de generación de títulos está fuera de los límites permitidos.',
  },
  extDeepseekChatImport: {
    card_name: 'Importación de chats de DeepSeek',
    card_summary:
      'Sube un archivo ZIP exportado de DeepSeek al espacio de trabajo que elijas.',
    card_description:
      'Importa los chats que exportaste desde el sitio web de DeepSeek. Cada conversación se convierte en un chat de Rox con su título original, preguntas, razonamiento, enlaces y respuestas. Importar el mismo archivo de nuevo no crea duplicados.',
    help_overview: 'Desactivar la extensión conserva los chats importados.',
    listing_first_run: 'Importar chats de DeepSeek',
    command_open_import: 'Importar chats de DeepSeek',
    panel_import_title: 'Importar chats de DeepSeek',
    page_settings_title: 'Importación de chats de DeepSeek',
    tool_import_status_title: 'Estado de importación de DeepSeek',
    perm_files_read_reason: 'Leer el archivo ZIP exportado que elijas.',
    perm_documents_write_reason:
      'Crear un chat por cada conversación importada en el espacio de trabajo que elijas.',
    setting_max_sessions_label: 'Máximo de conversaciones por importación',
    setting_max_upload_bytes_label: 'Tamaño máximo del archivo (bytes)',
    setting_max_entry_bytes_label: 'Tamaño máximo por entrada (bytes)',
    setting_max_zip_entries_label: 'Máximo de entradas ZIP',
    setting_max_title_chars_label: 'Longitud máxima del título del chat',
    dialog_file: 'Archivo de exportación',
    dialog_target: 'Espacio de trabajo',
    dialog_import: 'Importar',
    dialog_progress: 'Importando {{done}}/{{total}}',
    dialog_result:
      'Importadas: {{imported}}. Ya importadas: {{existing}}. Omitidas: {{skipped}}.',
    error_too_large: 'El archivo supera el límite de tamaño.',
    error_unsafe_path:
      'El archivo contiene una ruta fuera del paquete. No se importó nada.',
    error_unreadable_archive: 'El archivo no es un paquete ZIP legible.',
    error_missing_manifest: 'El paquete no contiene manifest.json.',
    error_missing_index: 'El paquete no contiene chat_session_index.json.',
    error_unsupported_version: 'Esta versión de exportación no es compatible.',
    error_no_conversations: 'La exportación no contiene conversaciones.',
    error_target_not_found: 'El espacio de trabajo elegido ya no existe.',
    error_busy: 'Hay otra importación en curso.',
    error_cancelled: 'Se canceló la importación.',
  },
  extExternalTaskboard: {
    card_name: 'Tablero de tareas externo',
    card_summary:
      'Incidencias de GitHub, GitLab, Gitea, Linear y Jira de un proyecto como lista y tablero kanban.',
    card_description:
      'Vincula un gestor externo a un proyecto y consulta sus incidencias en vista de lista o tablero kanban con paginación, caché y estado de sincronización. Cambiar la cuenta conectada borra de inmediato todas las filas antiguas en caché. Solo lectura en v0.1.',
    help_overview:
      'Esta versión lee incidencias externas sin modificarlas. Al cambiar de cuenta se purgan los datos en caché de la cuenta anterior.',
    listing_first_run: 'Abrir tablero de tareas externo',
    panel_board: 'Tareas externas',
    panel_settings: 'Tablero de tareas externo',
    action_link_source: 'Vincular gestor externo',
    command_refresh: 'Actualizar tablero de tareas externo',
    keyword_taskboard: 'tablero de tareas',
    keyword_kanban: 'kanban',
    tool_list_title: 'Listar incidencias en caché del gestor externo',
    adapter_source_title: 'Adaptador HTTP del gestor externo',
    perm_tasks_read_reason:
      'Leer los metadatos de tareas del proyecto para vincular un gestor externo.',
    perm_sessions_read_reason:
      'Proporcionar tareas externas en caché a las sesiones de agente del proyecto.',
    perm_connections_use_reason:
      'Leer incidencias externas mediante la conexión de gestor elegida por el usuario.',
    perm_network_connect_reason:
      'Llamar a las API oficiales de los hosts de gestores autorizados (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Gestor',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'Repositorio de GitHub (owner/repo)',
    'setting_gitlab-project_label': 'Proyecto de GitLab (host/group/project)',
    'setting_gitea-repo_label': 'Repositorio de Gitea (host/owner/repo)',
    'setting_linear-team-key_label': 'Clave de equipo de Linear',
    'setting_jira-base-url_label':
      'URL del sitio de Jira (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Clave de proyecto de Jira',
    'setting_default-layout_label': 'Diseño predeterminado',
    layout_list: 'Lista',
    layout_board: 'Tablero kanban',
    'setting_cache-ttl-minutes_label': 'TTL de caché (minutos)',
    'setting_max-pages-per-sync_label': 'Máximo de páginas por sincronización',
    category_backlog: 'Pendiente',
    category_todo: 'Por hacer',
    category_in_progress: 'En curso',
    category_in_review: 'En revisión',
    category_done: 'Hecho',
    status_idle: 'Inactivo',
    status_syncing: 'Sincronizando página {{page}}',
    status_ok: 'Sincronizado ({{count}} incidencias, {{pages}} páginas)',
    status_partial: 'Sincronizado parcialmente ({{count}} incidencias)',
    status_stale: 'Mostrando datos en caché (desactualizados)',
    status_error: 'Error de sincronización',
    error_AUTH_REQUIRED: 'Vuelve a conectar la cuenta del gestor.',
    error_HOST_NOT_GRANTED: 'No se ha concedido acceso a este host.',
    error_RATE_LIMITED:
      'Se alcanzó el límite de solicitudes del gestor. Vuelve a intentarlo en {{seconds}} s.',
    error_PAGINATION_LOOP:
      'El gestor repitió un cursor de paginación. Se detuvo la carga.',
    error_JIRA_URL_INVALID:
      'La URL de Jira debe ser una dirección HTTPS de atlassian.net.',
    error_permission_denied:
      'La extensión no tiene permiso para acceder a las tareas.',
    ui_empty: 'Todavía no hay incidencias externas en caché.',
  },
  extGitWorktrees: {
    card_name: 'Worktrees de Git',
    card_summary: 'Crea y cambia entre worktrees de Git desde una sesión.',
    card_description:
      'Pide trabajar en una rama nueva. El agente crea un worktree de Git independiente, continúa allí y puede volver a la copia de origen. Tu copia actual permanece intacta.',
    help_overview:
      'Desactivar la extensión quita las herramientas. Los worktrees y ramas existentes se conservan.',
    panel_settings: 'Configuración de worktrees de Git',
    adapter_worktree: 'Adaptador ejecutor compartido de worktrees de Git',
    tool_enter_title: 'Entrar en worktree de Git',
    tool_exit_title: 'Salir del worktree de Git',
    card_worktree_result: 'Estado del worktree de Git',
    badge_worktree_created: 'Worktree creado',
    badge_worktree_entered: 'Dentro del worktree',
    label_path: 'Ruta',
    label_branch: 'Rama',
    label_base_commit: 'Commit base',
    perm_sessions_read_reason:
      'Leer la raíz del repositorio de la sesión y el estado de los worktrees.',
    perm_sessions_write_reason:
      'Mover esta sesión al worktree y devolverla al origen.',
    perm_process_launch_reason:
      'Ejecuta Git en tu equipo para crear y listar worktrees.',
    perm_files_write_reason:
      'Escribe la nueva copia de trabajo en .agents/worktrees dentro del repositorio.',
    setting_directory_label: 'Carpeta de worktrees dentro del repositorio',
    'setting_name-prefix_label': 'Prefijo para nombres generados',
    'setting_retain-on-archive_label':
      'Conservar worktrees cuando se archiva una sesión',
    'setting_timeout-ms_label': 'Tiempo límite de comandos Git (ms)',
    'setting_max-output-bytes_label': 'Salida máxima de Git (bytes)',
    error_already_exists:
      'Ya existe una rama o carpeta con este nombre. Elige otro nombre o entra en el worktree existente.',
    error_not_found:
      'No existe ningún worktree con este nombre en este repositorio.',
    error_not_entered: 'Esta sesión no está dentro de un worktree.',
    error_invalid_argument:
      'El nombre del worktree o la revisión inicial no es válido.',
    error_command_failed:
      'Git informó de un error. La rama y la carpeta creadas hasta ahora se conservan.',
    error_timeout:
      'Git no terminó a tiempo. Revisa el repositorio antes de reintentar.',
    error_executor_unavailable:
      'Esta sesión no tiene ningún equipo conectado. Empareja un equipo en Configuración para usar worktrees.',
  },
  extGithubAgent: {
    card_name: 'GitHub para agentes',
    card_summary:
      'Conecta repositorios permitidos, elige una incidencia o pull request y pasa su contexto a un agente.',
    card_description:
      'Muestra incidencias y pull requests de los repositorios que autorices. Elige uno desde el editor o adjunta un fragmento de diff seleccionado a una sesión de agente. Revocar un repositorio lo borra de inmediato de la búsqueda y la caché.',
    help_overview:
      'Autoriza al menos un repositorio en Configuración. Las incidencias y pull requests en caché se sincronizan cada 15 minutos y se limitan a la lista permitida.',
    listing_first_run: 'Abrir elementos de GitHub',
    panel_items: 'GitHub',
    panel_settings: 'GitHub para agentes',
    action_attach_selection: 'Adjuntar fragmento de diff',
    command_pick_item: 'Elegir incidencia o pull request de GitHub',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Listar incidencias y pull requests de GitHub',
    tool_get_item_title: 'Abrir incidencia o pull request de GitHub',
    tool_send_diff_title: 'Enviar fragmento de diff al agente',
    perm_sessions_read_reason:
      'Leer la sesión de agente activa para vincular incidencias y pull requests.',
    perm_sessions_start_reason:
      'Iniciar una ejecución de agente con la incidencia, el pull request o el fragmento de diff seleccionados.',
    perm_connections_use_reason:
      'Leer incidencias y pull requests a través de tu cuenta de GitHub vinculada.',
    perm_network_connect_reason:
      'Llamar a la API REST de GitHub en api.github.com.',
    'setting_allowed-repos_label': 'Repositorios permitidos',
    'setting_allowed-repos_help':
      'Lista explícita de entradas owner/repo. Si está vacía, no se sincroniza nada.',
    'setting_sync-issues_label': 'Sincronizar incidencias',
    'setting_sync-pull-requests_label': 'Sincronizar pull requests',
    'setting_max-diff-lines_label': 'Máximo de líneas por fragmento de diff',
    'setting_max-diff-lines_help':
      'Máximo de líneas incluidas en un fragmento de diff adjunto (de 20 a 500).',
    ui_empty_allowlist:
      'Todavía no hay repositorios permitidos. Añade un repositorio en Configuración.',
    ui_empty_items:
      'No hay incidencias ni pull requests en caché para los repositorios permitidos.',
    ui_revoke_repo: 'Revocar repositorio',
    ui_send_to_agent: 'Enviar al agente',
    ui_refresh: 'Actualizar',
    ui_diff_attached:
      'Adjuntado {{file}}:{{start}}-{{end}} de {{repo}}#{{number}}',
    error_github_not_linked:
      'Conecta primero tu cuenta de GitHub en Configuración.',
    error_repository_not_allowed:
      'Este repositorio no está en la lista de permitidos.',
    error_rate_limited:
      'Se alcanzó el límite de solicitudes de GitHub. La sincronización se reanudará automáticamente.',
    error_permission_denied: 'La extensión no tiene permiso para esta acción.',
    diag_no_repos_allowed:
      'No hay repositorios permitidos. Añade al menos una entrada owner/repo.',
    diag_connection_missing:
      'No se ha concedido la conexión con GitHub ni el acceso de red.',
  },
  extGitlabMergeRequests: {
    card_name: 'Panel de GitLab',
    card_summary:
      'Cambios y comprobaciones de solicitudes de fusión junto a la sesión.',
    card_description:
      'Mantén una solicitud de fusión de GitLab junto a tu conversación. Consulta su estado, los trabajos de pipeline y el diff del commit actual. Inicia una sesión en un worktree independiente para aislar una tarea.',
    help_readonly:
      'La versión 1 es de solo lectura. Comenta, aprueba y fusiona desde GitLab.',
    listing_first_run: 'Abrir panel de solicitudes de fusión de GitLab',
    panel_gitlab_mr: 'Solicitud de fusión de GitLab',
    panel_settings: 'Configuración del panel de GitLab',
    action_open_mr: 'Abrir solicitud de fusión',
    action_start_worktree: 'Iniciar sesión en worktree',
    action_connect_gitlab: 'Conectar GitLab',
    perm_sessions_read_reason:
      'Busca enlaces de solicitudes de fusión en los resultados de herramientas de esta sesión.',
    perm_network_connect_reason:
      'Lee solicitudes de fusión, diffs y trabajos de pipeline en los hosts de GitLab que indiques.',
    perm_secrets_use_reason:
      'Usa una referencia opaca de credencial para iniciar sesión en GitLab. El token se guarda cifrado y nunca se expone.',
    setting_hosts_label: 'Hosts de GitLab',
    setting_hosts_help:
      'Añade un host autogestionado por nombre, por ejemplo gitlab.example.com.',
    'setting_timeout-ms_label': 'Tiempo límite de solicitud (ms)',
    'setting_max-output-bytes_label': 'Tamaño máximo de respuesta (bytes)',
    'setting_status-batch-size_label':
      'Tamaño de lote para consultas de estado',
    'setting_max-concurrent-requests_label':
      'Máximo de solicitudes simultáneas',
    label_ci_checks: 'Comprobaciones de CI',
    label_changed_files: 'Archivos modificados',
    state_no_mr_linked:
      'Todavía no hay ninguna solicitud de fusión de GitLab vinculada a esta sesión.',
    error_unauthenticated:
      'GitLab rechazó el inicio de sesión para {{host}}. Vuelve a conectar GitLab.',
    error_unavailable: 'GitLab en {{host}} no respondió.',
    error_worktree_unavailable:
      'El proveedor de worktrees no está disponible. Activa Git worktrees o inténtalo de nuevo.',
    error_not_found:
      'Esta solicitud de fusión no existe o tu cuenta no puede verla.',
    error_stale:
      'La solicitud de fusión cambió. Actualiza para cargar la revisión nueva.',
    error_too_large:
      'Este diff es demasiado grande para mostrarlo aquí. Ábrelo en GitLab.',
    error_host_not_configured:
      '{{host}} no está en la lista de hosts de GitLab. Añádelo en la configuración de la extensión.',
    error_host_conflict: '{{host}} ya lo gestiona la integración de GitHub.',
  },
  extImBots: {
    card_name: 'Bots de Feishu/Lark y QQ',
    card_summary:
      'Conecta bots de mensajería con agentes de Rox. Cada chat tiene su propia sesión.',
    card_description:
      'Crea tantos bots de Feishu, Lark y QQ como necesites. Cada bot tiene su propia referencia opaca de secreto, su propia regla de acceso y su propio agente. Cada chat de cada bot mantiene un historial independiente y una entrega repetida nunca genera una segunda respuesta.',
    tool_im_reply_title: 'Enviar respuesta del bot',
    adapter_platform_title: 'Adaptador de plataforma de bots de mensajería',
    perm_external_connect_reason:
      'Mantener una conexión con la plataforma de mensajería para cada bot.',
    perm_secret_store_reason:
      'Aplicar el secreto de cada bot mediante una referencia opaca sin leer su valor.',
    perm_sessions_read_reason:
      'Inspeccionar las sesiones vinculadas a cada chat del bot.',
    perm_sessions_start_reason:
      'Permitir que el agente elegido atienda los mensajes entrantes de cada bot.',
    setting_dedup_hours_label: 'Retención de deduplicación de eventos (horas)',
    setting_live_channels_label: 'Activar canales en vivo de Feishu/Lark y QQ',
    page_title: 'Bots',
    action_add: 'Añadir bot',
    action_check: 'Comprobar configuración',
    action_remove: 'Eliminar bot',
    field_platform: 'Plataforma',
    field_app_id: 'ID de aplicación',
    field_secret: 'Secreto de aplicación',
    field_access: 'Quién puede hablar con el bot',
    field_access_owner: 'Solo yo',
    field_access_everyone: 'Cualquiera que pueda escribirle',
    field_agent: 'Agente',
    state_running: 'Conectado',
    state_stopped: 'Detenido',
    state_failed: 'Error de conexión',
    state_simulator: 'Simulador local',
    error_conflict: 'Ya existe un bot con este ID de aplicación.',
    error_configuration: 'La configuración del bot está incompleta.',
    error_unavailable: 'Esta plataforma no está disponible.',
    error_live_disabled:
      'Los canales en vivo están desactivados. Solo funcionan los simuladores locales.',
    error_uncertain:
      'Puede que la respuesta no se haya entregado. Comprueba el chat antes de volver a enviar.',
    error_permission: 'El envío está desactivado para este bot.',
    help_sessions:
      'Cada chat de cada bot tiene su propia sesión. Envía /new en el chat para empezar de nuevo.',
  },
  extInteractiveAnswers: {
    card_name: 'Respuestas interactivas',
    card_summary:
      'Gráficos y preguntas con opciones dentro de las respuestas del agente.',
    card_description:
      'Los agentes responden con un gráfico o una pregunta con opciones en una vista verificada. Tu elección se envía al agente una sola vez. Cada tarjeta tiene una versión de texto, también cuando esta extensión está desactivada.',
    help_text_version:
      'Abre la versión de texto debajo de una tarjeta para leer el mismo contenido sin la tarjeta.',
    tool_present_title: 'Mostrar una respuesta interactiva',
    perm_sessions_read_reason:
      'Leer la sesión de agente que contiene la tarjeta.',
    perm_sessions_write_reason:
      'Enviar de vuelta al agente la respuesta que elegiste.',
    'setting_allow-charts_label': 'Permitir gráficos',
    'setting_allow-charts_help':
      'Cuando está desactivado, los agentes responden con texto y tablas en lugar de gráficos.',
    'setting_allow-choices_label': 'Permitir preguntas con opciones',
    'setting_allow-choices_help':
      'Cuando está desactivado, los agentes preguntan por texto y respondes en tu mensaje.',
    error_invalid_input:
      'Esta tarjeta fue rechazada: su contenido no es válido.',
    error_policy_denied:
      'Este tipo de tarjeta está desactivado en la configuración de la extensión.',
    error_too_late: 'El agente ya no espera esta respuesta.',
    error_permission_revoked:
      'No se pueden enviar respuestas: la extensión perdió el permiso para escribir en sesiones.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary:
      'Busca incidencias de Linear por clave y ábrelas como tarjetas.',
    card_description:
      'Usa tu cuenta de Linear a través del servidor MCP oficial de Linear. Pide una incidencia por su clave y obtén una tarjeta con su título, estado y persona asignada. Solo lectura en esta versión.',
    help_overview:
      'Desactivar la extensión conserva tu conexión con Linear. Desconéctala en Configuración → Integraciones.',
    listing_first_run: 'Abrir una incidencia de Linear',
    tool_find_issue_title: 'Buscar incidencia de Linear por clave',
    page_settings_title: 'Linear',
    action_open_issue: 'Abrir incidencia de Linear',
    action_open_in_linear: 'Abrir en Linear',
    perm_connections_use_reason:
      'Llamar a Linear mediante la conexión MCP oficial que autorizaste.',
    perm_sessions_read_reason:
      'Descartar el estado en caché de incidencias cuando una sesión se cierra o actualiza.',
    perm_network_connect_reason:
      'Conectar con el punto de conexión MCP alojado de Linear en mcp.linear.app.',
    setting_issue_card_fields_label: 'Campos en la tarjeta de incidencia',
    setting_issue_card_fields_help:
      'Lista de campos separados por comas que mostrar: state, assignee, priority, labels.',
    field_state: 'Estado',
    field_assignee: 'Asignado a',
    field_priority: 'Prioridad',
    status_connected: 'Conectado',
    error_not_connected:
      'Linear no está conectado. Conéctalo en Configuración → Integraciones.',
    error_consent_revoked: 'Se revocó el acceso a Linear para esta extensión.',
    error_issue_not_found:
      'Tu cuenta no tiene acceso a ninguna incidencia con esta clave.',
    error_invalid_key: 'Introduce una clave como ENG-123.',
    error_admin_approval_required:
      'Tu espacio de trabajo de Linear requiere aprobación de un administrador para esta aplicación.',
    error_upstream_unavailable:
      'El servidor MCP de Linear no está disponible en este momento.',
  },
  extMachineFiles: {
    card_name: 'Archivos del equipo',
    card_summary:
      'Explora, sube y renombra archivos dentro de un directorio autorizado en un equipo.',
    card_description:
      'Trabaja con archivos en un equipo de Rox o un equipo emparejado dentro del directorio que autorices. Sube archivos en bloques reanudables, renómbralos, ábrelos y pasa un archivo al agente de una sesión.',
    help_grant:
      'Elige un directorio. La extensión no puede leer ni modificar nada fuera de él.',
    listing_first_run: 'Abrir Archivos del equipo',
    panel_machine_files: 'Archivos del equipo',
    panel_session_files: 'Archivos de la sesión',
    panel_settings: 'Configuración de Archivos del equipo',
    action_open: 'Abrir archivo',
    action_rename: 'Renombrar',
    action_send_to_agent: 'Enviar al agente',
    action_upload: 'Subir',
    command_open: 'Abrir Archivos del equipo',
    adapter_files: 'Adaptador ejecutor de archivos del equipo',
    perm_sessions_read_reason:
      'Comprobar qué sesión recibe un archivo adjunto.',
    perm_sessions_write_reason:
      'Adjuntar el archivo que selecciones a una indicación de una sesión que puedas editar.',
    perm_files_read_reason:
      'Listar el directorio autorizado y abrir los archivos que selecciones.',
    perm_files_write_reason:
      'Subir archivos, renombrar elementos y crear carpetas en el directorio autorizado.',
    'setting_show-hidden_label': 'Mostrar archivos ocultos',
    'setting_chunk-size-bytes_label': 'Tamaño de bloque de subida',
    'setting_start-in-session-workspace_label':
      'Abrir la pestaña de sesión en el espacio de trabajo de la sesión',
    state_empty_directory: 'Este directorio está vacío.',
    toast_renamed: 'Archivo renombrado.',
    toast_attached_to_agent: 'Archivo adjuntado a la sesión de agente.',
    error_path_escape: 'Esta ruta está fuera del directorio autorizado.',
    error_grant_revoked: 'Se revocó el acceso a este directorio.',
    error_name_exists: 'Ya existe un elemento con este nombre.',
    error_invalid_name: 'Este nombre no está permitido.',
    error_machine_offline: 'El equipo está sin conexión.',
    error_permission_denied: 'Se necesita permiso para realizar esta acción.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Adjunta páginas de Notion y lee sus bloques en el chat.',
    card_description:
      'Usa tu cuenta de Notion a través del servidor MCP oficial de Notion. Adjunta una página y pregunta sobre sus bloques. Rox solo lee las páginas que adjuntes y no almacena el contenido de las páginas.',
    help_overview:
      'Para copiar páginas de Notion en documentos de Rox, usa Importar en Configuración → Integraciones.',
    listing_first_run: 'Adjuntar una página de Notion',
    action_attach_page: 'Adjuntar página de Notion',
    action_open_in_notion: 'Abrir en Notion',
    action_remove: 'Quitar',
    tool_read_block_title: 'Leer bloque de Notion',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Páginas adjuntas',
    ui_no_attached_pages: 'Todavía no hay páginas de Notion adjuntas.',
    perm_connections_use_reason:
      'Llamar a Notion mediante la conexión MCP oficial que autorizaste.',
    perm_sessions_read_reason:
      'Descartar los identificadores de sesión en caché cuando se cierra una sesión.',
    perm_network_connect_reason:
      'Conectar con el punto de conexión MCP alojado de Notion en mcp.notion.com.',
    setting_max_block_bytes_label: 'Tamaño máximo de bloque (bytes)',
    setting_max_block_bytes_help:
      'Límite superior de texto devuelto por una lectura de bloque (de 1024 a 65536).',
    error_not_connected:
      'Notion no está conectado. Conéctalo en Configuración → Integraciones.',
    error_consent_revoked: 'Se revocó el acceso a Notion para esta extensión.',
    error_page_not_found:
      'No se encontró esta página o no está compartida con tu conexión.',
    error_page_not_attached: 'Adjunta la página antes de leerla.',
    error_block_too_large: 'Este bloque supera el límite permitido.',
    error_upstream_unavailable:
      'El servidor MCP de Notion no está disponible en este momento.',
  },
  extOfficeReadonly: {
    card_name: 'Documentos de Office (solo lectura)',
    card_summary:
      'Previsualiza archivos DOCX, XLSX y PPTX sin modificar el archivo original.',
    card_description:
      'Añade un visor de solo lectura para documentos de Word (DOCX), Excel (XLSX) y PowerPoint (PPTX) con la edición desactivada y sin sesión de sincronización. Los archivos originales permanecen intactos. Las plataformas no compatibles abren un PDF o permiten descargar el archivo.',
    help_overview:
      'El modo de solo lectura nunca escribe en el archivo original ni inicia una sesión de edición colaborativa.',
    listing_first_run:
      'Previsualizar un archivo local de Office en solo lectura',
    action_open: 'Abrir en solo lectura',
    panel_viewer: 'Visor de solo lectura de Office',
    command_open_file: 'Ver un archivo de Office desde este equipo',
    panel_settings: 'Documentos de Office',
    tool_inspect_title: 'Inspeccionar archivo de Office en solo lectura',
    perm_documents_read_reason:
      'Leer los bytes del documento de Office que abres para previsualizar.',
    perm_files_read_reason:
      'Leer un archivo local de Office elegido por el usuario sin importarlo ni modificarlo.',
    setting_default_open_label:
      'Modo predeterminado para abrir archivos de Office',
    setting_fallback_label: 'Modo alternativo en plataformas no compatibles',
    open_ask: 'Preguntar cada vez',
    open_readonly: 'Vista previa de solo lectura',
    open_editor: 'Editor completo de Rox',
    fallback_pdf: 'Mostrar PDF alternativo',
    fallback_download: 'Ofrecer descarga del archivo',
    badge_readonly: 'Solo lectura',
    ui_fallback_banner: 'Mostrando modo alternativo ({{mode}}): {{reason}}',
    ui_source_hash: 'SHA-256 original: {{hash}}',
    ui_no_document:
      'Selecciona un archivo DOCX, XLSX o PPTX para previsualizarlo en solo lectura.',
    error_unsupported_platform:
      'Esta plataforma no puede ejecutar el visor nativo de Office. El modo alternativo está activo.',
    error_unsupported_format: 'Solo se admiten archivos DOCX, XLSX y PPTX.',
    error_render_failed:
      'El visor no pudo mostrar este documento. El modo alternativo está activo.',
    error_permission: 'No se ha concedido acceso de lectura a este archivo.',
    diag_no_read_permission:
      'No se ha concedido ni documents.read ni files.read.',
  },
  extProjectMemory: {
    card_name: 'Memoria del proyecto',
    card_summary:
      'Guarda conocimiento duradero del proyecto con su origen, compartido por todos los agentes del proyecto.',
    card_description:
      'Los agentes guardan hechos, decisiones y procedimientos en la memoria del proyecto actual. Cada registro conserva su origen y autor. Cualquier agente del mismo proyecto puede recuperarlo; los proyectos vecinos nunca lo ven. Los registros eliminados quedan excluidos de toda recuperación futura.',
    help_overview:
      'Pide a un agente que recuerde un hecho o usa Recordar en el proyecto sobre un mensaje. La memoria está estrictamente aislada por proyecto.',
    listing_first_run: 'Abrir memoria del proyecto',
    panel_memory: 'Memoria del proyecto',
    panel_settings: 'Memoria del proyecto',
    action_remember: 'Recordar en el proyecto',
    tool_search_title: 'Buscar en la memoria del proyecto',
    tool_add_title: 'Guardar en la memoria del proyecto',
    tool_get_title: 'Leer registro de memoria del proyecto',
    tool_forget_title: 'Eliminar registro de memoria del proyecto',
    perm_sessions_read_reason:
      'Determinar el proyecto de la sesión actual y adjuntar el catálogo de memoria del proyecto.',
    perm_documents_read_reason:
      'Leer los metadatos del proyecto para mostrar la memoria dentro de un proyecto.',
    perm_messages_read_reason:
      'Capturar la referencia del mensaje seleccionado como procedencia del registro.',
    'setting_inject-catalog_label':
      'Añadir un resumen de memoria a las instrucciones del agente',
    'setting_catalog-max-chars_label':
      'Límite de tamaño del resumen del catálogo (caracteres)',
    'setting_catalog-max-chars_help':
      'Máximo de caracteres insertados en las instrucciones del agente (de 500 a 3900).',
    'setting_agents-may-write_label': 'Los agentes pueden guardar registros',
    'setting_max-results_label':
      'Límite predeterminado de resultados de búsqueda',
    'setting_max-results_help':
      'Máximo de registros devueltos por búsqueda de forma predeterminada (de 5 a 100).',
    kind_fact: 'Hecho',
    kind_preference: 'Preferencia',
    kind_decision: 'Decisión',
    kind_procedure: 'Procedimiento',
    kind_episode: 'Episodio',
    kind_reference: 'Referencia',
    ui_empty: 'Todavía no hay registros en la memoria del proyecto.',
    ui_open_project_first: 'Abre un proyecto para ver su memoria.',
    ui_delete_record: 'Eliminar registro',
    ui_source_label: 'Origen: {{source}}',
    error_project_context_required:
      'Abre un proyecto para usar la memoria del proyecto.',
    error_name_exists: 'Ya existe un registro con este nombre en el proyecto.',
    error_not_found_in_scope:
      'No se encontró el registro de memoria en este proyecto.',
    error_secret_detected: 'El texto parece un secreto. No se guardó nada.',
    error_unsafe_content:
      'El texto parece una inyección de instrucciones. No se guardó nada.',
    error_version_conflict:
      'El registro cambió de forma concurrente. Léelo de nuevo y reintenta.',
    error_permission_denied: 'La extensión no tiene permiso para esta acción.',
  },
  extProviderLimits: {
    card_name: 'Límites de proveedores',
    card_summary:
      'Cuota restante, origen y hora de restablecimiento por proveedor.',
    card_description:
      'Muestra juntas las cuotas de cada proveedor conectado en una franja compacta con el porcentaje restante, el origen de lectura y la hora de restablecimiento. Cuando un proveedor no tiene lectura, muestra un valor desconocido y la hora de la última actualización en lugar de inventar un cero.',
    help_overview:
      'Un proveedor muestra Desconocido hasta recibir una lectura. Las credenciales de API se referencian únicamente mediante una referencia opaca de secreto del host.',
    listing_first_run: 'Abrir franja de límites de proveedores',
    panel_limits: 'Límites de proveedores',
    panel_settings: 'Límites de proveedores',
    command_refresh: 'Actualizar límites de proveedores',
    perm_connections_use_reason:
      'Listar proveedores conectados y leer sus instantáneas de cuota.',
    perm_network_connect_reason:
      'Leer el saldo de la cuenta de DeepSeek desde api.deepseek.com.',
    perm_secrets_use_reason:
      'Autorizar la solicitud de saldo con una referencia opaca de secreto aplicada por el host. La extensión nunca ve el secreto.',
    setting_compact_window_label: 'Ventana en vista compacta',
    setting_warn_at_label: 'Umbral de aviso (%)',
    setting_deepseek_ref_label: 'Referencia de secreto de DeepSeek',
    setting_deepseek_ref_help:
      'ID de referencia opaca de secreto gestionada por Rox; las claves sin procesar se rechazan.',
    setting_deepseek_budget_label: 'Presupuesto de recarga de DeepSeek (USD)',
    window_weekly: 'Semanal',
    window_five_hour: 'Cinco horas',
    value_unknown: 'Desconocido',
    value_left: '{{percent}}% restante',
    value_resets: 'Se restablece {{time}}',
    value_last_update: 'Última actualización: {{time}}',
    value_never: 'nunca',
    value_source: 'Origen: {{source}}',
    level_normal: 'Normal',
    level_warn: 'Aviso',
    level_critical: 'Crítico',
    level_unknown: 'Desconocido',
    error_key_rejected: 'El proveedor rechazó la credencial.',
    error_no_permission:
      'No se ha concedido acceso de red o a secretos para este proveedor.',
    error_unreachable:
      'El proveedor no respondió. Se muestra la última lectura conocida.',
    diag_no_permissions: 'No hay permisos concedidos para leer proveedores.',
    diag_raw_secret_rejected:
      'La referencia configurada parece una clave de API sin procesar en lugar de una referencia opaca al secreto.',
    ui_refresh_done: 'Límites de proveedores actualizados',
    ui_no_providers: 'No hay proveedores conectados configurados',
  },
  extRalphLoops: {
    card_name: 'Bucles Ralph',
    card_summary: 'Un subagente nuevo para cada iteración.',
    card_description:
      'Pide un bucle Ralph con un objetivo. Rox inicia un agente nuevo en cada ronda solo con el objetivo y el informe acotado anterior. El bucle termina al completarse, ante un bloqueo, al alcanzar el límite de rondas o con una parada anticipada.',
    help_overview:
      'La finalización depende del informe del trabajador. Cada ronda inicia una sesión de agente aislada y cuenta dentro del presupuesto global de rondas.',
    listing_task: 'Ejecutar iteraciones Ralph con agentes nuevos',
    listing_example:
      'Ejecuta dos pasadas explícitas con sesiones de subagente distintas, control de presupuesto global y parada anticipada.',
    listing_cap_fresh_agent:
      'Sesión de subagente nueva y aislada en cada ronda',
    listing_cap_budget: 'Tope global de rondas e informes de relevo acotados',
    listing_cap_stop:
      'La parada anticipada detiene la ronda activa e impide nuevas pasadas',
    listing_first_run: 'Detener bucle Ralph activo',
    kw_ralph: 'ralph',
    kw_loop: 'bucle',
    kw_iteration: 'iteración',
    kw_stop: 'detener',
    tool_ralph_title: 'Ejecutar bucle Ralph',
    tool_ralph_report_title: 'Enviar informe de ronda Ralph',
    command_stop_ralph: 'Detener bucle Ralph',
    panel_settings: 'Bucles Ralph',
    perm_sessions_read_reason:
      'Leer la información de la sesión invocante y los informes de ronda.',
    perm_sessions_start_reason:
      'Iniciar una sesión de agente nueva por ronda hasta el límite configurado.',
    perm_sessions_write_reason:
      'Detener sesiones de ronda activas iniciadas por este bucle.',
    perm_agents_delegate_reason:
      'Delegar rondas de iteración aisladas desde la sesión actual.',
    'setting_max-rounds_label': 'Límite de rondas',
    'setting_max-rounds_help':
      'Número predeterminado de rondas y tope máximo que puede pedir cualquier solicitud (1-256).',
    'setting_max-handoff-chars_label':
      'Longitud máxima del informe de relevo (caracteres)',
    'setting_max-handoff-chars_help':
      'Informe estructurado más grande que se pasa entre rondas consecutivas.',
    'setting_max-result-chars_label':
      'Longitud máxima del resultado final (caracteres)',
    'setting_max-result-chars_help':
      'Límite superior del resultado serializado final de Ralph.',
    'setting_agent-id_label': 'Agente de ronda',
    'setting_agent-id_help':
      'Déjalo vacío para usar el agente de la sesión invocante.',
    ui_status_running: 'En ejecución (ronda {{rounds}})',
    ui_status_complete: 'Completado (rondas: {{rounds}})',
    ui_status_blocked: 'Bloqueado (rondas: {{rounds}})',
    'ui_status_budget-limited': 'Límite de rondas alcanzado: {{rounds}}',
    ui_status_aborted: 'Detenido en la ronda {{rounds}}',
    'ui_status_round-failed': 'La ronda {{rounds}} falló sin informe',
    ui_agents_started: 'Sesiones nuevas iniciadas: {{count}}',
    ui_stop: 'Detener',
    ui_stop_requested: 'Se solicitó detener el bucle Ralph activo.',
    ui_no_active_run: 'No hay ningún bucle Ralph activo para detener.',
    aria_ralph_card: 'Estado de ejecución del bucle Ralph',
    aria_stop_ralph: 'Detener este bucle Ralph',
    aria_settings_page: 'Configuración de Bucles Ralph',
    diag_sessions_read_missing: 'El permiso sessions.read está revocado.',
    diag_sessions_start_missing: 'El permiso sessions.start está revocado.',
    diag_sessions_write_missing: 'El permiso sessions.write está revocado.',
    diag_max_rounds_invalid:
      'El límite de rondas debe ser un número entero entre 1 y 256.',
    error_round_failed: 'La ronda {{round}} terminó sin informe.',
    error_invalid_result:
      'Una ronda devolvió un informe que no coincide con el esquema.',
    error_args_invalid:
      'El objetivo está vacío o el límite de rondas está fuera de 1..{{max}}.',
    error_aborted: 'Se detuvo el bucle Ralph.',
  },
  extReadAloud: {
    card_name: 'Leer en voz alta',
    card_summary:
      'Escucha una sola respuesta del asistente y detén la reproducción en cualquier momento.',
    card_description:
      'Añade los controles Leer en voz alta y Detener lectura para las respuestas finalizadas del asistente. Solo se envía al sintetizador el texto visible de la respuesta seleccionada: nunca se envían mensajes contiguos, bloques de código, tablas, llamadas a herramientas, razonamiento ni campos ocultos.',
    help_overview:
      'Las voces del dispositivo mantienen la síntesis de voz en tu equipo. Las voces en la nube de Rox requieren permiso explícito.',
    listing_first_run: 'Detener la lectura en voz alta actual',
    action_read: 'Leer en voz alta',
    action_stop: 'Detener lectura',
    panel_settings: 'Leer en voz alta',
    tool_plan_title: 'Planificar segmentos de voz para un mensaje',
    perm_messages_read_reason:
      'Leer el texto visible de la respuesta del asistente que seleccionaste.',
    perm_connections_use_reason:
      'Sintetizar voz mediante las voces en la nube de Rox cuando esté activado.',
    setting_synthesizer_label: 'Origen de la voz',
    setting_voice_label: 'Voz',
    setting_segment_seconds_label: 'Duración objetivo del segmento (segundos)',
    synth_device: 'Este dispositivo',
    synth_cloud: 'Nube de Rox',
    error_permission:
      'La lectura está desactivada. Permite el acceso a la respuesta seleccionada.',
    error_unavailable:
      'No hay ninguna voz de lectura disponible en este dispositivo.',
    error_synthesis:
      'Falló la síntesis de voz. Haz clic de nuevo para reintentar.',
    diag_missing_message_read:
      'El permiso messages.read no está concedido; Leer en voz alta no puede leer respuestas.',
    ui_stopped: 'Lectura en voz alta detenida',
    ui_started: 'Leyendo respuesta en voz alta',
  },
  extRussianGlossary: {
    card_name: 'Explicaciones en ruso',
    card_summary:
      'Glosario local en ruso para comandos y sugerencias de extensiones de terceros con comparación entre original y ruso.',
    card_description:
      'Muestra una explicación local en ruso junto al texto original en inglés en descripciones, comandos y sugerencias de extensiones de terceros. Los comandos, opciones, rutas y nombres de productos permanecen sin cambios. El ruso integrado de Rox no depende de esta extensión, y nunca se envían registros, campos, mensajes ni código a ningún traductor.',
    help_overview:
      'Esta extensión no declara ningún permiso de red. Todas las consultas del glosario permanecen en local dentro de tu perfil.',
    listing_first_run: 'Abrir Glosario ruso',
    panel_glossary: 'Explicaciones en ruso',
    panel_settings: 'Explicaciones en ruso',
    command_lookup: 'Buscar explicación en ruso',
    tool_glossary_lookup_title: 'Consultar entrada del glosario ruso',
    setting_enabled_label:
      'Mostrar explicaciones en ruso en tarjetas de terceros',
    'setting_show-original-first_label':
      'Mostrar el texto original antes de la explicación en ruso',
    setting_preserve_label: 'Nombres adicionales que mantener sin cambios',
    setting_preserve_help:
      'Un identificador o nombre de marca por línea (máximo 2000 caracteres).',
    ui_original_label: 'Original',
    ui_russian_label: 'Explicación en ruso',
    ui_no_translation: 'Todavía no hay explicación local en ruso',
    ui_privacy_note:
      'Solo glosario local: sin acceso de red; registros, campos, mensajes y código quedan excluidos.',
    error_not_eligible:
      'Origen excluido: los registros, campos de formulario, mensajes de chat y código nunca se traducen.',
    error_fragment_lost:
      'El texto en ruso omitió un comando o nombre protegido y fue rechazado.',
    error_entry_too_long:
      'El texto del glosario tiene un límite de 2400 caracteres.',
    diag_disabled_by_setting:
      'Las explicaciones en ruso están en pausa en la configuración de la extensión.',
  },
  extSessionCollab: {
    card_name: 'Sesiones compartidas',
    card_summary:
      'Uso compartido de sesiones de agente con solo lectura, escritura limitada y bifurcación.',
    card_description:
      'Comparte una sesión de agente con un compañero con acceso de solo lectura o escritura limitada, y controla aparte si puede crear su propia copia. Al revocar el acceso se cierra su transmisión y se bloquea el reingreso de inmediato.',
    help_overview:
      'Abre «Colaborar» en una sesión tuya para gestionar niveles de acceso, permiso de bifurcación e historial de auditoría. Desactivar la extensión oculta los controles de colaboración y mantiene intactos el uso compartido básico y las copias existentes.',
    listing_first_run: 'Crear mi copia de una sesión compartida',
    action_collaborate: 'Colaborar',
    panel_collab: 'Colaboración de sesión',
    panel_settings: 'Sesiones compartidas',
    command_fork_session: 'Crear mi copia (bifurcar sesión)',
    keyword_fork: 'bifurcar',
    keyword_share: 'compartir',
    tool_collab_status_title: 'Comprobar estado de colaboración',
    perm_sessions_read_reason:
      'Leer la sesión y listar quién tiene acceso a ella.',
    perm_sessions_write_reason:
      'Actualizar niveles de acceso, revocar acceso o enviar indicaciones de escritura limitada.',
    perm_sessions_start_reason:
      'Crear tu propia copia de una sesión compartida cuando la bifurcación está permitida.',
    'setting_default-tier_label': 'Nivel de acceso predeterminado',
    'setting_default-tier_help':
      'Nivel de acceso inicial al compartir una sesión.',
    'setting_allow-fork-by-default_label':
      'Permitir crear una copia de forma predeterminada',
    'setting_allow-fork-by-default_help':
      'Indica si los nuevos accesos compartidos permiten a los compañeros bifurcar el historial terminado.',
    'setting_share-ttl-hours_label':
      'Caducidad predeterminada del acceso compartido (horas)',
    'setting_share-ttl-hours_help':
      'Horas hasta que un acceso compartido caduca automáticamente (0 significa sin caducidad, máximo 720).',
    'setting_max-active-shares_label':
      'Máximo de accesos compartidos activos por sesión',
    'setting_max-active-shares_help':
      'Límite superior de colaboradores activos por sesión, de 1 a 100.',
    tier_view: 'Solo lectura',
    tier_write: 'Escritura limitada',
    switch_fork: 'Permitir crear una copia',
    action_grant: 'Compartir acceso',
    action_fork: 'Crear mi copia',
    action_revoke: 'Revocar acceso',
    ui_user_placeholder: 'ID de usuario del colaborador…',
    ui_user_aria: 'ID de usuario del colaborador',
    ui_shares_heading: 'Colaboradores activos',
    ui_no_shares: 'No hay accesos compartidos activos para esta sesión.',
    ui_audit_heading: 'Registro de auditoría de acceso',
    ui_no_audit: 'Todavía no se han registrado eventos de auditoría.',
    ui_open_session_first:
      'Abre una sesión de agente para gestionar la colaboración.',
    ui_fork_allowed_badge: 'Bifurcación permitida',
    ui_fork_blocked_badge: 'Bifurcación desactivada',
    ui_diag_ok: 'Sesiones compartidas funciona correctamente.',
    error_write_refused: 'Este acceso compartido es de solo lectura.',
    error_fork_refused: 'El propietario no permitió crear copias.',
    error_revoked: 'Se revocó el acceso a esta sesión.',
    error_expired: 'Este acceso compartido ha caducado.',
    error_permission_denied:
      'Faltan permisos de sesión necesarios para la colaboración.',
    error_invalid_settings:
      'La configuración de colaboración está fuera de los límites permitidos.',
  },
  extSessionEnvironment: {
    card_name: 'Entorno de sesión',
    card_summary:
      'Ejecuta las llamadas a herramientas de una sesión en un host SSH permitido y en un directorio elegido.',
    card_description:
      'Añade un selector de host SSH y directorio de trabajo a las sesiones de agente. Los alias de host deben figurar explícitamente en la lista de permitidos y tener sus claves SSH fijadas. Al desconectarse, las llamadas a herramientas fallan de forma controlada y nunca recurren a la ejecución local.',
    help_overview:
      'Añade alias de hosts SSH y huellas SHA256 en Configuración. Si se cae el enlace SSH, la sesión queda fijada a ese host y rechaza ejecuciones hasta que vuelva a conectarse o la restablezcas.',
    listing_first_run: 'Inspeccionar panel de entorno de sesión',
    adapter_ssh_env: 'Ejecutor de entorno de sesión SSH',
    action_choose_env: 'Elegir entorno SSH',
    panel_environment: 'Entorno de sesión',
    panel_settings: 'Hosts SSH',
    perm_sessions_read_reason:
      'Leer la sesión de agente activa y su selección de entorno.',
    perm_sessions_write_reason:
      'Guardar en la sesión el host SSH y el directorio elegidos.',
    perm_process_launch_reason:
      'Invocar el cliente local OpenSSH en el equipo de escritorio emparejado.',
    perm_network_connect_reason:
      'Abrir una conexión SSH únicamente hacia hosts permitidos.',
    perm_files_read_reason:
      'Leer alias de hosts desde tu configuración SSH cuando se solicite.',
    setting_hosts_label: 'Alias de hosts SSH permitidos',
    setting_hosts_help:
      'Alias SSH separados por comas permitidos para elegir. Si está vacío, no se permite ninguno.',
    setting_host_keys_label: 'Claves de host SSH fijadas',
    setting_host_keys_help:
      'Entradas host=SHA256:... separadas por punto y coma.',
    setting_connect_timeout_label: 'Tiempo límite de conexión (ms)',
    label_local_machine: 'Equipo local',
    ui_host: 'Host: {{host}}',
    ui_cwd: 'Directorio: {{cwd}}',
    ui_status_connected: 'Conectado',
    ui_status_disconnected: 'Desconectado (sin respaldo local)',
    ui_status_revoked: 'Concesión revocada',
    error_unreachable:
      'No se puede conectar con {{host}}. No se ejecutó nada en local.',
    error_host_key:
      'La clave SSH de {{host}} es desconocida o ha cambiado. Verifica primero la huella digital.',
    error_not_directory: '{{host}} no tiene ese directorio.',
    error_unknown_host: 'El host {{host}} no está en la lista de permitidos.',
    diag_no_hosts: 'Todavía no hay hosts SSH en la lista de permitidos.',
    diag_missing_ssh_perms:
      'Los permisos de ejecución SSH (process.launch / network.connect) no están concedidos.',
    ui_selected_toast: 'Entorno de sesión actualizado',
  },
  extSessionHandoff: {
    card_name: 'Traspaso de sesión',
    card_summary:
      'Pasa una parte seleccionada de una sesión a otro agente o equipo, con enlace al original.',
    card_description:
      'Continúa el trabajo en una sesión nueva con otro proveedor o equipo. Elige el rango de turnos, revisa qué se incluye y qué se excluye y confirma. Repetir el traspaso no crea duplicados, y las credenciales o archivos no autorizados siempre se excluyen.',
    help_overview:
      'La vista previa muestra todas las credenciales excluidas y los adjuntos inaccesibles antes de que confirmes la transferencia.',
    listing_first_run: 'Iniciar traspaso de sesión',
    panel_handoff: 'Traspasar',
    panel_settings: 'Traspaso de sesión',
    action_handoff_up_to_here: 'Traspasar hasta aquí',
    command_start_handoff: 'Traspasar rango de sesión',
    keyword_handoff: 'traspaso',
    keyword_transfer: 'transferencia',
    tool_preview_title: 'Previsualizar traspaso de sesión',
    tool_start_title: 'Iniciar traspaso de sesión confirmado',
    perm_sessions_read_reason:
      'Leer el rango de turnos seleccionado de la sesión de origen para crear el documento de traspaso.',
    perm_sessions_start_reason:
      'Abrir la sesión receptora en el agente o equipo elegidos.',
    perm_files_read_reason:
      'Adjuntar archivos del rango seleccionado que estés autorizado a abrir.',
    'setting_default-target-agent_label': 'Agente de destino predeterminado',
    'setting_include-tool-output_label':
      'Incluir la salida de herramientas en el documento de traspaso',
    'setting_max-document-chars_label':
      'Tamaño máximo del documento de traspaso (caracteres)',
    'setting_require-explicit-confirmation_label':
      'Requerir confirmación explícita antes de crear la sesión de destino',
    preview_title: 'Revisar el traspaso',
    preview_excluded: 'Excluido',
    preview_confirm: 'Confirmar traspaso',
    status_created: 'Traspasada',
    status_picked_up: 'Recogida',
    status_failed: 'No recogida',
    card_from: 'Continuada desde {{session}}',
    card_to: 'Continuada en {{session}}',
    excluded_credential: 'Parece una credencial',
    excluded_no_access: 'Sin acceso a este archivo',
    excluded_too_large:
      'Recortado para ajustarse al límite de tamaño del documento',
    error_confirmation_required:
      'Se requiere confirmación explícita del usuario antes del traspaso.',
    error_permission_denied:
      'La extensión no tiene permiso para este traspaso.',
  },
  extSessionResume: {
    card_name: 'Reanudación de sesiones',
    card_summary: 'Continúa un turno que un reinicio interrumpió.',
    card_description:
      'Cuando un reinicio interrumpe a un agente a mitad de turno, Rox continúa ese turno automáticamente una vez. Si el mismo turno vuelve a fallar una segunda vez, Rox pide confirmación manual explícita para evitar bucles infinitos.',
    help_overview:
      'La reanudación automática se ejecuta como máximo una vez por cadena de interrupciones. Tras un segundo fallo, tú eliges qué sesiones continuar o descartar.',
    listing_task: 'Recuperar turnos interrumpidos tras un reinicio',
    listing_example:
      'Reanuda automáticamente una vez un turno interrumpido y pide confirmación tras un segundo fallo.',
    listing_cap_auto_once:
      'Recuperación automática idempotente una vez tras un reinicio',
    listing_cap_no_loop:
      'Un segundo fallo requiere confirmación manual explícita (sin bucles infinitos)',
    listing_cap_recovery_card:
      'Tarjeta de recuperación para continuar sesiones seleccionadas o descartarlas',
    listing_first_run: 'Continuar sesiones interrumpidas',
    kw_resume: 'reanudar',
    kw_recovery: 'recuperación',
    kw_restart: 'reinicio',
    tool_resume_status_title: 'Estado de reanudación de sesiones',
    panel_recovery: 'Sesiones interrumpidas',
    panel_settings: 'Reanudación de sesiones',
    command_continue_interrupted: 'Continuar sesiones interrumpidas',
    perm_sessions_read_reason:
      'Buscar sesiones cuyo último turno fue interrumpido por un reinicio.',
    perm_sessions_write_reason:
      'Enviar una indicación de continuación para reanudar una sesión interrumpida.',
    setting_policy_label: 'Tras un reinicio',
    setting_policy_help:
      'Qué hacer cuando el turno de una sesión se interrumpe por primera vez.',
    setting_policy_resume: 'Continuar automáticamente una vez',
    setting_policy_ask: 'Preguntarme antes de continuar',
    setting_policy_off: 'No hacer nada',
    'setting_repeat-policy_label': 'Tras un segundo fallo',
    'setting_repeat-policy_help':
      'Qué hacer si un turno reanudado vuelve a interrumpirse.',
    'setting_repeat-policy_ask': 'Requerir confirmación explícita',
    'setting_repeat-policy_off': 'Detener y borrar el marcador',
    setting_concurrency_label: 'Restauraciones simultáneas',
    setting_concurrency_help:
      'Número máximo de sesiones interrumpidas que se reanudan a la vez (1-4).',
    'setting_selection-limit_label': 'Límite de selección individual',
    'setting_selection-limit_help':
      'Máximo de sesiones listadas individualmente en la tarjeta de recuperación (1-50).',
    ui_card_title: '¿Continuar sesiones interrumpidas?',
    ui_card_continue: 'Continuar seleccionadas',
    ui_card_dismiss: 'No continuar',
    ui_no_interrupted:
      'No hay sesiones interrumpidas pendientes de recuperación.',
    ui_resume_confirmed:
      'Las sesiones seleccionadas se pusieron en cola para continuar.',
    ui_resume_dismissed: 'Sesiones interrumpidas descartadas.',
    'ui_status_awaiting-decision': 'Esperando confirmación',
    ui_status_queued: 'En cola',
    ui_status_resuming: 'Continuando',
    ui_status_resumed: 'Continuada',
    ui_status_failed: 'No se pudo continuar',
    aria_recovery_card: 'Tarjeta de decisión de recuperación de sesiones',
    aria_recovery_panel: 'Panel lateral de sesiones interrumpidas',
    aria_settings_page: 'Configuración de reanudación de sesiones',
    aria_select_session: 'Seleccionar la sesión {{title}} para continuar',
    aria_continue_selected:
      'Continuar las sesiones interrumpidas seleccionadas',
    aria_dismiss_all: 'No continuar las sesiones interrumpidas',
    diag_sessions_read_missing: 'El permiso sessions.read está revocado.',
    diag_sessions_write_missing:
      'El permiso sessions.write está revocado; no se pueden reanudar sesiones.',
    diag_concurrency_invalid:
      'Las restauraciones simultáneas deben ser un número entero entre 1 y 4.',
    error_busy: 'La sesión ya está en ejecución.',
    error_failed: 'No se pudo continuar: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Búsqueda de sesiones',
    card_summary:
      'Encuentra sesiones anteriores de agentes por frase, dentro de tus permisos de acceso.',
    card_description:
      'Te permite a ti y al agente buscar sesiones anteriores por frase e ir directamente al mensaje coincidente. Los resultados y sugerencias de autocompletado proceden únicamente de sesiones que ya puedes abrir.',
    help_overview:
      'Usa el comando de búsqueda o deja que el agente invoque las herramientas de búsqueda de sesiones. Las sesiones ajenas nunca aparecen en resultados ni sugerencias, y la búsqueda integrada de Rox sigue disponible si la desactivas.',
    listing_first_run: 'Abrir búsqueda de sesiones',
    panel_results: 'Búsqueda de sesiones',
    panel_settings: 'Búsqueda de sesiones',
    command_open_search: 'Buscar sesiones anteriores',
    keyword_search: 'buscar',
    keyword_history: 'historial',
    tool_session_search_title: 'Buscar sesiones anteriores',
    tool_session_event_search_title: 'Buscar mensajes de sesión',
    tool_session_event_read_title: 'Leer mensaje coincidente',
    perm_sessions_read_reason:
      'Buscar mensajes anteriores por frase en sesiones que ya puedes abrir.',
    'setting_max-search-results_label': 'Máximo de resultados',
    'setting_max-search-results_help':
      'Límite superior de coincidencias devueltas por consulta, de 1 a 100.',
    'setting_search-timeout-ms_label': 'Tiempo límite de búsqueda (ms)',
    'setting_search-timeout-ms_help':
      'Tiempo máximo de espera para resultados de búsqueda, de 1000 a 30000 ms.',
    setting_scope_label: 'Ámbito de búsqueda',
    setting_scope_help:
      'Limita las coincidencias al proyecto actual o busca en todas las sesiones que puedes abrir.',
    setting_scope_same_project: 'Solo el mismo proyecto',
    setting_scope_all_accessible: 'Todas las sesiones accesibles',
    'setting_highlight-context-lines_label':
      'Líneas de contexto alrededor de la coincidencia',
    'setting_highlight-context-lines_help':
      'Número de líneas contiguas mostradas en las vistas previas, de 1 a 10.',
    ui_query_placeholder: 'Buscar mensajes en sesiones anteriores…',
    ui_query_aria: 'Buscar sesiones anteriores por frase',
    ui_search_button: 'Buscar',
    ui_suggestions_label: 'Sugerencias',
    ui_results_count: '{{count}} coincidencias',
    ui_jump_to_message: 'Ir al mensaje',
    ui_selected_message: 'Mensaje seleccionado {{messageId}} en {{sessionId}}',
    ui_empty_results:
      'No se encontró nada. Ajusta la frase o amplía el ámbito.',
    ui_capped_results: 'Demasiados resultados. Concreta más la frase.',
    ui_recent_queries: 'Búsquedas recientes',
    ui_clear_recent: 'Borrar búsquedas recientes',
    ui_scope_badge: 'Ámbito: {{scope}}',
    ui_diag_ok: 'La búsqueda de sesiones funciona correctamente.',
    error_not_found: 'No se encontró nada o la sesión no está disponible.',
    error_permission_denied:
      'Se requiere permiso de lectura de sesiones para buscar en sesiones anteriores.',
    error_invalid_settings:
      'La configuración de búsqueda está fuera de los límites permitidos.',
  },
  extSharedNotes: {
    card_name: 'Notas compartidas',
    card_summary:
      'Edita notas Markdown en conversaciones y revisa los cambios del agente antes de aplicarlos.',
    card_description:
      'Añade una tarjeta de nota Markdown editable a las conversaciones y un panel lateral de propuestas. Los agentes proponen ediciones por bloque en lugar de sobrescribir directamente. Varios participantes pueden aceptar propuestas independientes y deshacer la última edición sin perder otras.',
    help_overview:
      'Abre una nota o pide a un agente que proponga cambios. Acepta, rechaza, deshaz o rehaz cada edición de bloque de forma independiente.',
    listing_first_run: 'Abrir notas compartidas',
    panel_proposals: 'Propuestas de edición',
    panel_settings: 'Notas compartidas',
    action_review_proposals: 'Revisar propuestas de edición',
    command_open_notes: 'Abrir notas compartidas',
    tool_notes_read_title: 'Leer nota compartida',
    tool_notes_propose_title: 'Proponer edición de nota',
    tool_notes_resolve_title: 'Resolver propuesta de nota',
    perm_sessions_read_reason:
      'Leer el contexto de la sesión activa para adjuntar tarjetas de nota y comprobar el acceso.',
    perm_messages_write_reason:
      'Insertar o actualizar la tarjeta de nota compartida dentro de la conversación.',
    perm_documents_read_reason:
      'Leer documentos Markdown para calcular diferencias de bloque en las propuestas.',
    perm_documents_write_reason:
      'Aplicar una edición propuesta a un documento solo después de que la aceptes.',
    'setting_agent-edits-require-review_label':
      'Las ediciones del agente requieren revisión',
    'setting_agent-edits-require-review_help':
      'Mantener los cambios del agente como propuestas hasta que un participante los acepte.',
    'setting_autosave-delay-ms_label': 'Retraso de autoguardado (ms)',
    'setting_max-proposal-bytes_label': 'Tamaño máximo de propuesta (bytes)',
    ui_accept: 'Aceptar',
    ui_reject: 'Rechazar',
    ui_undo: 'Deshacer',
    ui_redo: 'Rehacer',
    ui_status_pending: 'Propuesta',
    ui_status_accepted: 'Aceptada',
    ui_status_rejected: 'Rechazada',
    ui_status_undone: 'Deshecha',
    ui_empty: 'Todavía no hay propuestas de edición para esta nota',
    ui_resolved_by: 'Resuelta por {{actor}}',
    error_proposal_stale: 'La nota cambió después de crearse esta propuesta.',
    error_proposal_not_pending: 'Esta propuesta ya no está pendiente.',
    error_version_conflict:
      'La propuesta cambió. Recárgala antes de continuar.',
    error_nothing_to_undo:
      'Esta propuesta no tiene ningún cambio aceptado que deshacer.',
    error_undo_conflict:
      'Una edición posterior modificó el mismo bloque. El deshacer selectivo está bloqueado.',
    error_forbidden: 'No tienes permiso de edición para esta nota.',
    error_proposal_too_large:
      'La propuesta supera el límite de tamaño configurado.',
    diag_missing_sessions_read:
      'Notas compartidas necesita sessions.read para determinar el contexto de la nota.',
  },
  extSideChat: {
    card_name: 'Conversación lateral',
    card_summary:
      'Bifurca la conversación en el mensaje actual y continúa al lado.',
    card_description:
      'El comando /side copia la conversación hasta el mensaje actual en una conversación lateral junto al diálogo principal. Responde en la rama lateral y vuelve cuando quieras sin modificar el diálogo principal.',
    help_overview:
      'Ejecuta /side o elige «Bifurcar aquí» en un mensaje. La conversación lateral conserva un enlace al mensaje de origen; desactivar la extensión cierra el panel lateral y deja intactas las conversaciones creadas.',
    listing_first_run: 'Iniciar una conversación lateral (/side)',
    command_side: 'Conversación lateral (/side)',
    keyword_side: 'lateral',
    keyword_branch: 'rama',
    action_branch_here: 'Bifurcar aquí en una conversación lateral',
    panel_side_pane: 'Conversación lateral',
    panel_side_list: 'Conversaciones laterales',
    panel_settings: 'Conversación lateral',
    tool_side_branch_title: 'Bifurcar en conversación lateral',
    perm_sessions_read_reason:
      'Leer el historial de la conversación de origen hasta el mensaje de bifurcación.',
    perm_sessions_start_reason:
      'Crear una conversación lateral nueva de tu propiedad.',
    perm_sessions_write_reason:
      'Enviar respuestas en la conversación lateral sin modificar el diálogo principal.',
    'setting_list-visible-rows_label': 'Filas visibles en la lista lateral',
    'setting_list-visible-rows_help':
      'Cuántas conversaciones laterales se muestran antes de desplazarse, de 1 a 25.',
    'setting_auto-focus-side_label': 'Enfocar el panel lateral tras /side',
    'setting_auto-focus-side_help':
      'Mover automáticamente el cursor al cuadro de redacción de la conversación lateral.',
    'setting_max-links-per-source_label':
      'Máximo de ramas laterales por conversación',
    'setting_max-links-per-source_help':
      'Límite de enlaces laterales guardados por conversación de origen, de 1 a 100.',
    ui_backlink: 'Bifurcada desde {{sourceId}} en el mensaje {{messageId}}',
    ui_return_main: 'Volver al diálogo principal',
    ui_reply_placeholder: 'Responder en la conversación lateral…',
    ui_reply_aria: 'Mensaje de respuesta en la conversación lateral',
    ui_send_reply: 'Enviar',
    ui_empty_list:
      'Todavía no hay conversaciones laterales bifurcadas desde este diálogo.',
    ui_open_side: 'Abrir',
    ui_no_active_side:
      'Ejecuta /side en un mensaje de conversación para abrir una rama lateral.',
    ui_diag_ok: 'Conversación lateral funciona correctamente.',
    error_no_turn:
      'Esta conversación no tiene mensajes desde los que bifurcar.',
    error_side_source:
      'Una conversación lateral no puede iniciar otra conversación lateral.',
    error_subagent_source:
      'Una conversación de subagente no puede iniciar una conversación lateral.',
    error_create_failed:
      'No se pudo crear la conversación lateral. Inténtalo de nuevo.',
    error_permission_denied:
      'Faltan permisos de sesión necesarios para las conversaciones laterales.',
    error_invalid_settings:
      'La configuración de conversación lateral está fuera de los límites permitidos.',
  },
  extSpecialists: {
    card_name: 'Especialistas',
    card_summary:
      'Catálogo independiente de asistentes especialistas con conversaciones aisladas, roles de proyecto y memoria personal.',
    card_description:
      'Crea especialistas dedicados para áreas recurrentes de trabajo. Cada especialista conserva instrucciones aisladas, memoria privada, proyectos vinculados y su propia lista de conversaciones. Al desactivar la extensión se restaura la navegación estándar de Agentes conservando todas las conversaciones y los datos guardados.',
    help_overview:
      'Desactivar Especialistas restaura la navegación estándar sin perder conversaciones ni memorias de especialistas. Eliminar los datos de la extensión borra los registros guardados aparte.',
    listing_first_run: 'Abrir Especialistas',
    panel_specialists: 'Especialistas',
    panel_settings: 'Especialistas',
    action_assign_specialist: 'Asignar a un especialista',
    command_new_specialist: 'Crear especialista',
    tool_read_state_title: 'Leer estado del especialista',
    tool_update_state_title: 'Actualizar estado del especialista',
    perm_sessions_read_reason:
      'Listar y acotar las conversaciones de agente por especialista.',
    perm_sessions_write_reason:
      'Vincular y archivar conversaciones pertenecientes a un especialista.',
    perm_sessions_start_reason:
      'Iniciar conversaciones nuevas con las instrucciones del especialista seleccionado.',
    perm_profile_read_reason:
      'Mantener los catálogos y memorias de especialistas acotados al perfil activo.',
    'setting_auto-complete-days_label':
      'Marcar conversaciones inactivas de especialistas como completadas tras (días)',
    'setting_auto-archive-enabled_label':
      'Archivar conversaciones completadas automáticamente',
    'setting_auto-archive-days_label':
      'Archivar conversaciones completadas tras (días)',
    ui_empty: 'Todavía no se han creado especialistas en este perfil',
    ui_projects: 'Proyectos vinculados',
    ui_conversations: 'Conversaciones',
    error_project_already_owned:
      'Este proyecto ya tiene un especialista propietario.',
    error_state_conflict:
      'El estado del especialista cambió de forma concurrente. Recarga y reintenta.',
    error_memory_full:
      'La memoria del especialista tiene un límite de 3000 caracteres.',
    error_settings_invalid_json:
      'La configuración del especialista debe ser un objeto JSON válido.',
    error_session_unbound:
      'Esta conversación no está vinculada a ningún especialista.',
    diag_missing_sessions_read:
      'Especialistas necesita sessions.read para aislar las conversaciones de cada especialista.',
  },
  extSubagentClaudeCode: {
    card_name: 'Subagente Claude Code',
    card_summary: 'Delega una tarea a Claude Code.',
    card_description:
      'Entrega una tarea autocontenida a una ejecución nueva y no persistente de Claude Code en la carpeta de la sesión. Las delegaciones no comparten historial y stderr nunca entra en la sesión.',
    help_overview:
      'Cada tarea se ejecuta una vez en un proceso nuevo sin persistencia de sesión. Las tareas no comparten historial. Los archivos modificados antes de cancelar no se restauran.',
    listing_task: 'Delegar una tarea a Claude Code',
    listing_example:
      'Ejecuta dos delegaciones aisladas de Claude Code sin historial compartido ni fuga de stderr.',
    listing_cap_one_shot: 'Proceso nuevo y no persistente por tarea delegada',
    listing_cap_no_history: 'Sin historial compartido ni fuga de stderr',
    listing_cap_isolation:
      'Rechazo claro de autenticación; sin tokens de Rox ni acceso a datos adicionales',
    listing_first_run: 'Cancelar delegación activa de Claude Code',
    kw_claude: 'claude',
    kw_subagent: 'subagente',
    kw_delegate: 'delegar',
    kw_cancel: 'cancelar',
    tool_subagent_claude_code_title: 'Subagente Claude Code',
    adapter_claude_title: 'Adaptador CLI sin interfaz de Claude Code',
    command_cancel_delegation: 'Cancelar delegación de Claude Code',
    panel_settings: 'Subagente Claude Code',
    perm_sessions_read_reason:
      'Comprobar el acceso a la sesión invocante y registrar el linaje de delegación.',
    perm_process_launch_reason:
      'Iniciar la CLI de Claude Code permitida en tu equipo para cada tarea delegada.',
    perm_agents_delegate_reason:
      'Delegar una tarea autocontenida desde la sesión de agente actual.',
    'setting_executable-path_label': 'Ruta a Claude Code CLI',
    'setting_executable-path_help':
      'Debe apuntar a un binario claude permitido en el equipo de la sesión.',
    setting_model_label: 'Modelo',
    setting_model_help:
      'Déjalo vacío para usar la configuración nativa de modelo de Claude Code.',
    'setting_permission-mode_label': 'Modo de permisos',
    'setting_permission-mode_help':
      'Modo de permisos no interactivo para ejecuciones sin interfaz de Claude Code.',
    'setting_permission-mode_dont-ask':
      'Denegar todo lo que no esté ya permitido',
    'setting_permission-mode_accept-edits':
      'Aceptar ediciones de archivos y denegar otras solicitudes',
    'setting_permission-mode_auto':
      'Dejar decidir al clasificador de Claude Code',
    'setting_permission-mode_plan': 'Solo planificar y devolver el plan',
    'setting_permission-mode_bypass':
      'Omitir comprobaciones de permisos (requiere omisión de permisos del equipo)',
    'setting_dispose-grace-ms_label': 'Período de gracia de apagado (ms)',
    'setting_dispose-grace-ms_help':
      'Tiempo de espera antes de forzar el cierre de un proceso de Claude Code cancelado (500-30000).',
    ui_status_running: 'En ejecución',
    ui_status_completed: 'Completada',
    ui_status_error: 'Con error',
    ui_status_aborted: 'Cancelada',
    ui_cancel: 'Cancelar',
    ui_cancel_requested:
      'Cancelación solicitada para la tarea delegada de Claude Code.',
    ui_no_active_delegation:
      'No hay ninguna delegación activa de Claude Code para cancelar.',
    aria_delegation_card:
      'Resultado de la delegación del subagente Claude Code',
    aria_cancel_delegation: 'Cancelar esta tarea delegada de Claude Code',
    aria_settings_page: 'Configuración del subagente Claude Code',
    diag_sessions_read_missing: 'El permiso sessions.read está revocado.',
    diag_process_launch_missing:
      'El permiso process.launch no está concedido en este equipo.',
    diag_executable_invalid:
      'La ruta del ejecutable debe apuntar a la CLI de claude permitida.',
    diag_grace_invalid:
      'El período de gracia de apagado debe estar entre 500 y 30000 ms.',
    error_executable_missing: 'No se encontró Claude Code CLI en {{path}}.',
    error_not_signed_in:
      'Claude Code no tiene sesión iniciada en este equipo. Inicia sesión e inténtalo de nuevo.',
    error_failed:
      'Claude Code se detuvo antes de dar una respuesta ({{stage}}, {{category}}).',
    error_aborted: 'Se canceló la tarea delegada de Claude Code.',
    error_executor_unavailable: 'Esta sesión no tiene ningún equipo conectado.',
  },
  extSubagentCodex: {
    card_name: 'Subagente Codex',
    card_summary: 'Delega una tarea a Codex mediante su app-server.',
    card_description:
      'Entrega una tarea autocontenida a una ejecución nueva de Codex en la carpeta de la sesión. La sesión solo recibe la respuesta final o una breve nota de error. Codex usa su propio inicio de sesión y su propia configuración.',
    help_overview:
      'Cada tarea se ejecuta una vez en un hilo efímero de Codex. No hay seguimiento ni reanudación. Cancelar solo detiene la tarea delegada.',
    listing_task: 'Delegar una tarea a Codex',
    listing_example:
      'Ejecuta una tarea concreta en un hilo efímero de Codex y devuelve solo la respuesta final.',
    listing_cap_one_shot: 'Hilo efímero de app-server de un solo uso por tarea',
    listing_cap_cancel: 'Cancelar detiene únicamente la ejecución delegada',
    listing_cap_isolation:
      'No se pasan tokens de Rox ni acceso a datos adicionales al proceso secundario',
    listing_first_run: 'Cancelar delegación activa de Codex',
    kw_codex: 'codex',
    kw_subagent: 'subagente',
    kw_delegate: 'delegar',
    kw_cancel: 'cancelar',
    tool_subagent_codex_title: 'Subagente Codex',
    adapter_codex_title: 'Adaptador app-server de Codex CLI',
    command_cancel_delegation: 'Cancelar delegación de Codex',
    panel_settings: 'Subagente Codex',
    perm_sessions_read_reason:
      'Comprobar el acceso a la sesión invocante y registrar el linaje de delegación.',
    perm_process_launch_reason:
      'Iniciar la CLI de Codex permitida en tu equipo para cada tarea delegada.',
    perm_agents_delegate_reason:
      'Delegar una tarea autocontenida desde la sesión de agente actual.',
    'setting_executable-path_label': 'Ruta a Codex CLI',
    'setting_executable-path_help':
      'Debe apuntar a un binario codex permitido en el equipo de la sesión.',
    setting_model_label: 'Modelo',
    setting_model_help:
      'Déjalo vacío para usar la configuración nativa de modelo de Codex.',
    'setting_permission-mode_label': 'Modo de aprobación',
    'setting_permission-mode_help':
      'Política de aprobación no interactiva pasada a thread/start de Codex.',
    'setting_permission-mode_never':
      'No preguntar nunca (las acciones bloqueadas fallan dentro de Codex)',
    'setting_permission-mode_approve':
      'Dejar que Codex revise sus propias solicitudes',
    'setting_permission-mode_bypass':
      'Omitir aprobaciones y entorno aislado (requiere omisión de permisos del equipo)',
    'setting_dispose-grace-ms_label': 'Período de gracia de apagado (ms)',
    'setting_dispose-grace-ms_help':
      'Tiempo de espera antes de forzar el cierre de un proceso de Codex cancelado (500-30000).',
    ui_status_running: 'En ejecución',
    ui_status_completed: 'Completada',
    ui_status_error: 'Con error',
    ui_status_aborted: 'Cancelada',
    ui_cancel: 'Cancelar',
    ui_cancel_requested:
      'Cancelación solicitada para la tarea delegada de Codex.',
    ui_no_active_delegation:
      'No hay ninguna delegación activa de Codex para cancelar.',
    aria_delegation_card: 'Resultado de la delegación del subagente Codex',
    aria_cancel_delegation: 'Cancelar esta tarea delegada de Codex',
    aria_settings_page: 'Configuración del subagente Codex',
    diag_sessions_read_missing: 'El permiso sessions.read está revocado.',
    diag_process_launch_missing:
      'El permiso process.launch no está concedido en este equipo.',
    diag_executable_invalid:
      'La ruta del ejecutable debe apuntar a la CLI de codex permitida.',
    diag_grace_invalid:
      'El período de gracia de apagado debe estar entre 500 y 30000 ms.',
    error_executable_missing: 'No se encontró Codex CLI en {{path}}.',
    error_not_signed_in:
      'Codex no tiene sesión iniciada en este equipo. Ejecuta codex login e inténtalo de nuevo.',
    error_failed:
      'Codex se detuvo antes de dar una respuesta ({{stage}}, {{category}}).',
    error_aborted: 'Se canceló la tarea delegada de Codex.',
    error_executor_unavailable: 'Esta sesión no tiene ningún equipo conectado.',
  },
  extTeamTasks: {
    card_name: 'Tareas de equipo',
    card_summary:
      'Delega una tarea a un agente desde un ajuste preestablecido y sigue la ejecución en la tarea.',
    card_description:
      'Añade una acción Delegar con ajustes preestablecidos reutilizables, un panel de ejecuciones de agente vinculadas en cada tarea y una acción para abrir el resultado junto a la tarea. Cada delegación inicia una ejecución.',
    listing_task: 'Delegar tareas a agentes',
    listing_first_run: 'Delegar la tarea actual',
    action_delegate_task: 'Delegar a un agente',
    action_attach_to_task: 'Adjuntar a la tarea abierta',
    action_open_result_beside: 'Abrir resultado al lado',
    action_detach: 'Desvincular',
    panel_task_runs: 'Ejecuciones de agente',
    panel_empty: 'Todavía no hay ejecuciones de agente en esta tarea.',
    panel_presets: 'Ajustes de delegación',
    presets_empty: 'Todavía no hay ajustes preestablecidos.',
    command_delegate_current_task: 'Delegar la tarea actual a un agente',
    setting_delegation_presets_label: 'Ajustes de delegación',
    setting_delegation_presets_help:
      'Cada ajuste indica un agente compañero e instrucciones opcionales. Delegar usa el primer ajuste.',
    setting_advance_status_label: 'Mover la tarea a En curso al delegarla',
    perm_tasks_read_reason:
      'Mostrar la tarea y sus ejecuciones de agente vinculadas.',
    perm_tasks_write_reason:
      'Cambiar el estado de la tarea y vincular ejecuciones a la tarea.',
    perm_sessions_read_reason:
      'Mostrar el estado de ejecución en vivo sobre la tarea.',
    perm_sessions_start_reason:
      'Iniciar una ejecución de agente para una tarea delegada.',
    status_starting: 'Iniciando',
    status_working: 'Trabajando',
    status_idle: 'Inactivo',
    status_completed: 'Completada',
    status_failed: 'Con error',
    toast_delegated: 'Delegada con el ajuste {{preset}}',
    toast_attached: 'Sesión adjuntada a la tarea',
    error_preset_not_found:
      'Crea primero un ajuste de delegación en Configuración.',
    error_no_current_task: 'Abre primero una tarea.',
    error_session_not_attached:
      'Esta tarea todavía no tiene ninguna ejecución de agente.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Lee documentos y tablas de Tencent Docs en Rox mediante el servidor MCP oficial.',
    card_description:
      'Conecta tu cuenta de Tencent Docs. El agente lee los documentos y tablas que puedes abrir. La edición permanece desactivada hasta que cambies el modo de acceso a lectura y escritura.',
    listing_first_run: 'Conectar Tencent Docs',
    account_title: 'Cuenta de Tencent Docs',
    tool_read_table_title: 'Leer tabla de Tencent Docs',
    tool_call_tool_title: 'Llamar a herramienta MCP de Tencent Docs',
    action_connect: 'Conectar Tencent Docs',
    action_reconnect: 'Volver a conectar',
    action_sign_out: 'Cerrar sesión',
    action_retry: 'Reintentar',
    action_cancel: 'Cancelar',
    action_open: 'Abrir página de autorización',
    status_connected: 'Conectado',
    status_disconnected: 'No conectado',
    status_connecting: 'Conectando',
    status_reconnect: 'Reconectar',
    status_unavailable: 'No disponible',
    mode_read_only: 'Solo lectura',
    mode_read_write: 'Lectura y escritura',
    setting_access_mode_label: 'Modo de acceso',
    setting_access_mode_help:
      'El modo de solo lectura bloquea todas las herramientas de edición antes de que salga cualquier llamada API desde Rox.',
    perm_network_reason:
      'Conectar con el servidor MCP oficial de Tencent Docs en docs.qq.com.',
    perm_read_reason: 'Leer los documentos y tablas que tu cuenta puede abrir.',
    perm_connect_reason:
      'Iniciar sesión en Tencent Docs mediante tu conexión MCP de Rox.',
    error_read_only:
      'El modo de solo lectura está activado. La edición se detuvo antes de enviar ninguna solicitud a Tencent Docs.',
    error_unknown_tool:
      'Esta herramienta no está clasificada como de solo lectura, así que el modo de solo lectura la bloquea.',
    error_auth_incomplete:
      'No se completó la autorización. Inténtalo de nuevo.',
    error_unavailable: 'No se puede conectar con Tencent Docs en este momento.',
    help_sign_out:
      'Cerrar sesión elimina la autorización guardada en Rox. Tencent Docs no ofrece un punto de revocación, así que quita también la aplicación desde la configuración de Tencent Docs.',
    help_browser: 'Completa la autorización en un navegador de este equipo.',
  },
  extThemeCheck: {
    card_name: 'Comprobación de tema',
    card_summary:
      'Previsualiza tokens de diseño, superficies, estados y contraste WCAG de Rox sin cambiar tu tema principal.',
    card_description:
      'Muestra tokens semánticos de Rox, superficies de ejemplo y estados interactivos junto con las relaciones de contraste WCAG de cada par. Tu tema activo nunca se modifica; cerrar la vista previa restaura todos los tokens originales.',
    help_overview:
      'Cierra el panel de vista previa o desactiva la extensión para restaurar tu tema original al instante.',
    listing_first_run: 'Abrir Comprobación de tema',
    panel_theme_check: 'Comprobación de tema',
    panel_settings: 'Comprobación de tema',
    command_open_theme_check: 'Abrir Comprobación de tema',
    perm_profile_read_reason:
      'Leer el catálogo de temas del perfil para previsualizar tokens y calcular el contraste.',
    setting_threshold_label: 'Umbral de contraste',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label':
      'Previsualizar en toda la ventana actual',
    'setting_apply-preview-to-app_help':
      'Previsualiza temporalmente los tokens en la raíz de la ventana hasta que se cierre el panel.',
    'setting_include-large-text_label':
      'Comprobar también pares de texto grande (3.0:1)',
    ui_surfaces: 'Superficies y estados',
    ui_token_sheet: 'Hoja de contraste de tokens',
    ui_problems: 'Problemas de contraste',
    ui_no_problems: 'Todos los pares de tokens comprobados cumplen el umbral',
    ui_low_contrast: 'Bajo contraste: {{ratio}} de {{threshold}} requerido',
    ui_close_preview: 'Cerrar vista previa',
    error_theme_invalid:
      'Este tema no superó la validación de ThemeV3 y no se puede previsualizar.',
    error_color_unparsed: 'No se pudo interpretar este valor de color.',
    error_owner_conflict:
      'Otra sesión de vista previa controla actualmente la vista previa de la ventana.',
    diag_preview_stuck:
      'Había una vista previa activa abierta y puede restaurarse con seguridad.',
  },
  extVoiceInput: {
    card_name: 'Entrada de voz',
    card_summary:
      'Dicta en cualquier borrador con reconocimiento local o transcripción en la nube de Rox con tu consentimiento.',
    card_description:
      'Añade selección de proveedor (reconocedor local de escritorio o nube de Rox /dictation/transcribe), selector de micrófono y transcripción de archivos de audio en tu borrador activo. Sin tu permiso, el micrófono permanece apagado y ningún audio sale de tu dispositivo.',
    help_overview:
      'El proveedor se elige antes de empezar a grabar y nunca cambia silenciosamente a la nube si falla el reconocimiento local.',
    listing_first_run: 'Transcribir un archivo de audio en un borrador',
    panel_settings: 'Entrada de voz',
    command_transcribe_file: 'Transcribir archivo de audio en un borrador',
    action_dictate: 'Dictar en el borrador',
    adapter_local_recognizer: 'Reconocedor de voz local',
    perm_files_read_reason:
      'Leer un archivo de audio elegido por el usuario para transcribirlo.',
    perm_network_connect_reason:
      'Enviar audio a /dictation/transcribe únicamente con tu consentimiento explícito para la nube.',
    perm_connections_use_reason:
      'Usar el punto de conexión de dictado en la nube de Rox que hayas autorizado.',
    perm_profile_read_reason:
      'Leer las preferencias de entrada de voz del perfil.',
    setting_provider_label: 'Proveedor de reconocimiento',
    setting_language_label: 'Idioma (ISO 639-1 o auto)',
    setting_device_label: 'Dispositivo de micrófono',
    setting_cloud_consent_label:
      'Permitir subir audio a la nube de Rox (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Desactivado de forma predeterminada. Sin consentimiento, el audio nunca sale de tu dispositivo.',
    provider_auto: 'Automático (local primero)',
    provider_local: 'En este equipo',
    provider_cloud: 'Nube de Rox',
    error_permission_microphone:
      'El acceso al micrófono está desactivado. Permítelo para dictar.',
    error_permission_upload:
      'La subida de audio a la nube está desactivada. Da tu consentimiento o cambia a reconocimiento local.',
    error_recording_too_long: 'La grabación supera el límite de 299 segundos.',
    error_recording_too_large: 'La grabación supera el límite de 8 MiB.',
    error_model_missing: 'El modelo local de voz todavía no está preparado.',
    diag_no_provider_ready:
      'No están activados ni el modelo local ni la subida a la nube con consentimiento.',
    ui_transcript_inserted: 'Transcripción insertada en el borrador',
  },
  extWorkCost: {
    card_name: 'Coste del trabajo',
    card_summary:
      'Coste de un paso, de una sesión completa y de sus tareas secundarias.',
    card_description:
      'Muestra cuánto costó cada paso de una sesión de agente, el total de la sesión y el total con tareas secundarias. Cada cifra indica la versión de tarifa y la divisa, y desglosa los tokens en caché. Una tarea secundaria compartida se cuenta una sola vez. Los modelos sin precio conocido se marcan explícitamente como sin precio.',
    help_overview:
      'Las cifras proceden estrictamente de los registros de uso y tarifas vigentes de Rox. No constituyen una factura.',
    listing_first_run: 'Abrir coste del trabajo',
    panel_cost: 'Coste del trabajo',
    panel_settings: 'Coste del trabajo',
    action_show_cost: 'Mostrar coste del trabajo',
    tool_cost_status_title: 'Inspeccionar el coste del trabajo de la sesión',
    perm_sessions_read_reason:
      'Leer los registros de uso de tu sesión de agente, la versión de tarifa vigente y los enlaces a sesiones secundarias.',
    perm_profile_read_reason:
      'Leer los metadatos de precios del perfil y las preferencias de divisa mostrada.',
    'setting_show-chip_label': 'Mostrar la etiqueta de coste',
    'setting_chip-shows_label': 'La etiqueta muestra',
    'setting_chip-shows_total_step': 'Total y último paso',
    'setting_chip-shows_total': 'Solo el total',
    'setting_display-currency_label': 'Divisa mostrada',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Tipo de cambio a USD (manual)',
    'setting_session-budget-usd_label': 'Presupuesto de sesión (USD)',
    'setting_budget-includes-children_label':
      'Incluir tareas secundarias en el presupuesto',
    'setting_budget-alerts_label': 'Alertas de presupuesto al 80 % y 100 %',
    'setting_show-cache-split_label':
      'Mostrar desglose de coste de tokens en caché',
    label_unpriced: 'Precio desconocido',
    label_partial: 'Parcial: algunas llamadas no tienen precio',
    label_tariff_version: 'Versión de tarifa {{version}}',
    label_session_total: 'Sesión: {{amount}} {{currency}}',
    label_family_total: 'Con tareas secundarias: {{amount}} {{currency}}',
    label_cache_split:
      'Caché: lectura {{read}} / escritura {{write}} {{currency}}',
    error_permission_denied:
      'No se ha concedido acceso a los registros de uso.',
    error_pricing_unavailable:
      'No se pudo leer la tarifa. Se muestran tokens sin coste.',
  },
  extWorkProgress: {
    card_name: 'Progreso del trabajo',
    card_summary:
      'Árbol de tareas e informes periódicos para el trabajo de agentes.',
    card_description:
      'Muestra en qué está trabajando un agente y qué ha terminado. El árbol de tareas y la barra de progreso siguen la sesión. Los informes periódicos registran qué cambió en cada intervalo.',
    help_overview:
      'El agente publica su árbol de tareas con una herramienta y marca las tareas completadas mientras trabaja. El plan de sesión de un agente de código aparece en el mismo árbol. Los informes están desactivados hasta que actives la sección Informes.',
    listing_first_run: 'Abrir el panel de progreso',
    part_reports: 'Informes periódicos',
    panel_progress: 'Progreso',
    panel_settings: 'Progreso del trabajo',
    command_open_panel: 'Abrir progreso del trabajo',
    tool_progress_plan_title: 'Publicar árbol de tareas',
    tool_progress_update_title: 'Actualizar estado de tarea',
    tool_progress_read_title: 'Leer árbol de tareas',
    perm_sessions_read_reason:
      'Comprobar que puedes abrir la sesión y leer su plan.',
    perm_model_call_reason:
      'Redactar un breve informe por período con el modelo de la sesión. Se factura al propietario de la sesión. Solo se usa si Informes periódicos está activado.',
    'setting_report-intervals_label': 'Intervalos de informes (minutos)',
    'setting_report-intervals_help':
      'De uno a cinco valores en orden ascendente, entre 15 y 10080.',
    'setting_max-tasks_label': 'Tareas por sesión',
    'setting_max-tasks_help':
      'Límite superior de tareas en el árbol de una sesión, de 1 a 1000.',
    'setting_auto-open_label':
      'Abrir el panel cuando una sesión reciba un árbol de tareas',
    ui_empty: 'Todavía no hay árbol de tareas para esta sesión',
    ui_progress: '{{done}} de {{total}} completadas',
    ui_percent: '{{percent}}%',
    ui_reports: 'Informes',
    ui_no_reports: 'Todavía no hay informes',
    ui_report_period: '{{level}}: de {{start}} a {{end}}',
    ui_status_pending: 'Pendiente',
    ui_status_active: 'En curso',
    ui_status_done: 'Completada',
    ui_status_blocked: 'Bloqueada',
    ui_status_retired: 'Retirada',
    ui_intervals_invalid:
      'Usa entre uno y cinco valores ascendentes de 15 a 10080',
    ui_save: 'Guardar',
    ui_saved: 'Guardado',
    ui_open_session_first: 'Abre una sesión de agente para ver su progreso',
    error_not_found: 'Sesión no encontrada o no disponible para ti',
    error_permission_denied: 'A la extensión le falta un permiso para esto',
  },
  extWorkspaceEditor: {
    card_name: 'Editor del espacio de trabajo',
    card_summary:
      'Árbol de archivos, búsqueda, pestañas y guardado seguro para la copia de trabajo de una sesión.',
    card_description:
      'Abre la copia de trabajo detrás de una sesión de agente. Explora el árbol de archivos, busca texto en todos los archivos, mantén archivos en pestañas y edítalos. Al guardar se comprueba la revisión del archivo y se detiene si otra persona lo modificó.',
    help_revision:
      'Cada guardado compara el archivo con la versión que abriste.',
    listing_first_run: 'Buscar en archivos del espacio de trabajo',
    panel_workspace_files: 'Archivos del espacio de trabajo',
    panel_workspace_browser: 'Explorador del espacio de trabajo',
    panel_settings: 'Configuración del editor del espacio de trabajo',
    command_search_in_files: 'Buscar en archivos del espacio de trabajo',
    command_go_to_file: 'Ir a archivo del espacio de trabajo',
    action_open_in_editor: 'Abrir en el editor',
    action_save: 'Guardar',
    tool_workspace_files_title: 'Archivos del espacio de trabajo',
    adapter_workspace_files:
      'Adaptador ejecutor de archivos del espacio de trabajo',
    perm_sessions_read_reason:
      'Identificar la sesión activa y su copia de trabajo.',
    perm_files_read_reason:
      'Mostrar el árbol de archivos del espacio de trabajo de la sesión, abrir archivos y buscar en su texto.',
    perm_files_write_reason:
      'Guardar un archivo en el espacio de trabajo de la sesión cuando su revisión siga coincidiendo.',
    'setting_excluded-directories_label': 'Directorios excluidos',
    'setting_show-hidden_label': 'Mostrar archivos ocultos (dotfiles)',
    label_editor_buffer: 'Contenido del archivo',
    state_no_open_file:
      'Selecciona un archivo del árbol del espacio de trabajo para abrirlo.',
    conflict_title: 'El archivo cambió en el disco',
    conflict_body: 'Alguien modificó este archivo después de que lo abrieras.',
    conflict_reload: 'Recargar',
    conflict_overwrite: 'Sobrescribir',
    error_path_escape: 'Esta ruta está fuera del espacio de trabajo.',
    error_too_large:
      'Los archivos de más de 4 MB se abren en modo de solo lectura.',
    error_search_truncated: 'La búsqueda se detuvo en 2000 coincidencias.',
    error_regex_timeout: 'Este patrón tardó demasiado y se detuvo.',
  },
  extensionHost: {
    off: 'Esta extensión está desactivada',
    failed: 'La extensión falló',
    textVersionShow: 'Mostrar versión de texto',
    textVersionHide: 'Ocultar versión de texto',
  },
  extensions: {
    title: 'Extensiones',
    tabBrowse: 'Explorar',
    tabInstalled: 'Instaladas',
    tabUpdates: 'Actualizaciones',
    tabProfiles: 'Perfiles',
    tabsLabel: 'Secciones de Extensiones',
    back: 'Atrás',
    searchPlaceholder: 'Buscar por nombre o tarea',
    searchLabel: 'Buscar extensiones',
    collectionsLabel: 'Colecciones',
    collectionAll: 'Todas las extensiones',
    collectionAgents: 'Trabajo con agentes',
    collectionDocsAndTasks: 'Documentos y tareas',
    collectionDevAndDiagnostics: 'Desarrollo y diagnóstico',
    resultsCount: {
      one: '{{count}} extensión',
      many: '{{count}} extensiones',
      other: '{{count}} extensiones',
    },
    cardActions: 'Acciones para {{name}}',
    stateRevoked: 'Revocada',
    stateNoAccess: 'Sin acceso',
    stateUnsupported: 'No compatible con este dispositivo',
    stateNotInstalled: 'No instalada',
    stateFaulty: 'No funciona',
    stateRestartPending: 'Reinicio pendiente',
    stateNeedsConnection: 'Necesita conexión',
    stateUpdateAvailable: 'Actualización disponible',
    stateInstalledOff: 'Desactivada',
    stateActive: 'Activa',
    install: 'Instalar',
    installNamed: 'Instalar {{name}}',
    enable: 'Activar',
    enableNamed: 'Activar {{name}}',
    disable: 'Desactivar',
    enabledToggle: '{{name}} está activada en este perfil',
    connect: 'Conectar',
    connectNamed: 'Conectar {{name}}',
    update: 'Actualizar',
    updateNamed: 'Actualizar {{name}}',
    restart: 'Reiniciar Rox',
    open: 'Abrir',
    openNamed: 'Abrir {{name}}',
    remove: 'Eliminar',
    removeNamed: 'Eliminar {{name}}',
    rollback: 'Restaurar versión anterior',
    rollbackTo: 'Volver a {{version}}',
    recheck: 'Volver a comprobar',
    recheckNamed: 'Volver a comprobar {{name}}',
    retry: 'Reintentar',
    cancel: 'Cancelar',
    close: 'Cerrar',
    requestAccess: 'Pedir acceso a un administrador',
    sectionWhat: 'Qué hace',
    task: 'Tarea que resuelve',
    example: 'Ejemplo',
    sectionCapabilities: 'Capacidades y límites de plataforma',
    platformsCaption: 'Dónde funciona',
    columnPlatform: 'Plataforma',
    columnSupport: 'Compatibilidad',
    supportFull: 'Funciona por completo',
    supportPartial: 'Funciona con límites',
    supportNone: 'No funciona',
    platformWeb: 'Web',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Permisos',
    sectionSettings: 'Configuración',
    permissionsHint:
      'Los permisos dejan que la extensión actúe con tus derechos. Nunca obtiene derechos que tú no tienes.',
    permissionReason: 'Motivo: {{reason}}',
    permissionScope: 'Ámbito: {{scope}}',
    permissionRequired: 'Obligatorio',
    permissionOptional: 'Opcional',
    permissionGranted: 'Concedido',
    permissionNotGranted: 'No concedido',
    permissionRevoked: 'Revocado',
    permissionDenied: 'Denegado',
    permissionPending: 'Esperando consentimiento',
    permissionRevoke: 'Revocar',
    permissionRevokeNamed: 'Revocar «{{permission}}» de {{name}}',
    noPermissions: 'No necesita permisos',
    sectionDependencies: 'Dependencias y conexiones',
    noDependencies: 'Sin dependencias ni conexiones',
    connectionRequired: '{{name}}: conexión obligatoria',
    dependencyOptional: '{{name}} (opcional)',
    sectionVersions: 'Versiones y cambios',
    versionCurrent: 'Instalada',
    versionRevoked: 'Revocada',
    firstRelease: 'Primera versión',
    publishedOn: 'Publicada el {{date}}',
    sectionSource: 'Origen',
    publisher: 'Editor de la adaptación',
    publisherVerified: 'Editor verificado',
    origin: 'Basada en',
    originCleanRoom: 'Escrita a partir de una descripción funcional',
    originOriginal: 'Escrita para Rox',
    license: 'Licencia',
    version: 'Versión',
    contentHash: 'Hash de la versión',
    signatureVerified: 'Firma verificada',
    signatureUnverified: 'Firma no verificada. La instalación está bloqueada.',
    sectionHealth: 'Estado y diagnóstico',
    healthOk: 'Funciona',
    healthDegraded: 'Funciona con problemas',
    healthFailed: 'No funciona',
    healthLastCheck: 'Última comprobación: {{time}}',
    healthErrorCode: 'Código de error {{code}}',
    lastOperation: 'Última operación {{id}}: {{status}}',
    unsupportedBanner:
      'Esta extensión no funciona en este dispositivo: {{reason}}',
    unsupportedNoReason: 'Esta extensión no funciona en este dispositivo.',
    revokedBanner: 'Esta versión fue revocada: {{reason}}',
    policyBlocked: 'Tu organización no permite esta extensión',
    planInstallTitle: 'Instalar {{name}} en el perfil {{profile}}',
    planEnableTitle: 'Activar {{name}} en el perfil {{profile}}',
    planDisableTitle: 'Desactivar {{name}} en el perfil {{profile}}',
    planUpdateTitle: 'Actualizar {{name}} en el perfil {{profile}}',
    planRollbackTitle: 'Restaurar la versión anterior de {{name}}',
    planRemoveTitle: 'Eliminar {{name}} del perfil {{profile}}',
    planLoading: 'Preparando el plan de cambios…',
    planNewDependencies: 'También instala',
    planPermissionsAdded: 'Nuevos permisos',
    planPermissionsRemoved: 'Permisos que ya no se usan',
    planWidens: 'Permisos más amplios. Se necesita tu consentimiento de nuevo.',
    planConsent: 'Autorizo estos permisos en el perfil {{profile}}',
    planAffectsSessions: 'Se aplica a todas las sesiones de este perfil',
    planAffectsAgents: {
      one: '{{count}} agente usa este perfil',
      many: '{{count}} agentes usan este perfil',
      other: '{{count}} agentes usan este perfil',
    },
    planRestartRequired: 'Rox debe reiniciarse para terminar',
    planNoRestart: 'No requiere reinicio',
    planDataKept:
      'Tus documentos, sesiones y disposición se conservan. Los datos de la extensión solo se borran mediante una acción aparte.',
    planBlocked: 'No se puede aplicar este cambio: {{reason}}',
    confirmInstall: 'Instalar',
    confirmEnable: 'Activar',
    confirmDisable: 'Desactivar',
    confirmUpdate: 'Actualizar',
    confirmRollback: 'Restaurar',
    confirmRemove: 'Eliminar',
    progressApplying: 'Aplicando el cambio…',
    resultInstalled: '{{name}} instalada',
    resultEnabled: '{{name}} activada',
    resultDisabled: '{{name}} desactivada. Ya no recibe eventos.',
    resultUpdated: '{{name}} actualizada a {{version}}',
    resultRolledBack: '{{name}} volvió a la versión {{version}}',
    resultRemoved:
      '{{name}} eliminada. Sus datos se conservan hasta que los borres.',
    resultRestartPending: 'Guardado. Reinicia Rox para terminar.',
    resultRestored: 'El cambio falló. Se restauró la versión {{version}}.',
    resultFailed: 'El cambio falló: {{reason}}',
    resultRefused: 'El cambio fue rechazado: {{reason}}',
    resultCancelled: 'El cambio fue cancelado',
    resultUnknown: 'El resultado es desconocido. El servicio no respondió.',
    checkStatus: 'Comprobar estado',
    confirmRevokeTitle: '¿Revocar este permiso?',
    confirmRevokeBody:
      '{{name}} pierde este acceso de inmediato. Las funciones que lo necesitan dejarán de funcionar.',
    revokeDone: 'Permiso revocado. Las nuevas solicitudes se rechazan.',
    revokeFailed: 'No se pudo revocar el permiso: {{reason}}',
    profileLabel: 'Perfil',
    profileInUse: 'Usado por tus sesiones',
    profilePersonal: 'Personal',
    profileTeam: 'Equipo',
    profileExtensionsCount: {
      one: '{{count}} extensión activada',
      many: '{{count}} extensiones activadas',
      other: '{{count}} extensiones activadas',
    },
    profileManage: 'Gestionar este perfil',
    profilesEmpty: 'Sin perfiles',
    loading: 'Cargando extensiones…',
    emptyBrowseTitle: 'El catálogo está vacío',
    emptyInstalledTitle: 'No hay extensiones en este perfil',
    emptyInstalledBody: 'Explora el catálogo para añadir una.',
    emptyUpdatesTitle: 'Todo está actualizado',
    emptySearchTitle: 'Ninguna extensión coincide con «{{query}}»',
    loadFailed: 'No se pudo cargar el catálogo.',
    refreshFailed: 'No se pudo actualizar. Mostrando resultados anteriores.',
    detailLoadFailed: 'No se pudo cargar esta extensión.',
    detailNotFound: 'Esta extensión no está en el catálogo',
    error_forbidden: 'No tienes permiso para modificar este perfil',
    error_not_found: 'No encontrado',
    error_policy_denied: 'Tu organización no permite esto',
    error_consent_missing: 'Falta el consentimiento o el plan cambió',
    error_program_cannot_consent: 'Solo una persona puede dar consentimiento',
    error_plan_stale: 'El perfil cambió. Revisa el plan de nuevo.',
    error_plan_expired: 'El plan ha caducado. Revísalo de nuevo.',
    error_release_revoked: 'Esta versión fue revocada',
    error_release_not_bundled:
      'Esta versión no está incluida en esta compilación de Rox',
    error_platform_unsupported: 'No compatible con este dispositivo',
    error_rox_too_old: 'Necesita una versión más reciente de Rox',
    error_has_dependents: 'Otras extensiones dependen de ella',
    error_no_previous_version: 'No hay ninguna versión anterior para restaurar',
    error_operation_in_progress:
      'Hay otro cambio en curso. Vuelve a intentarlo en unos momentos.',
    error_not_installed: 'No instalada en este perfil',
    error_unknown_package: 'Extensión desconocida',
    error_activation_failed: 'La extensión no se inició',
    error_health_check_failed: 'Falló la comprobación de estado',
    error_restore_failed: 'No se pudo restaurar la versión anterior',
    error_idempotency_key_reused: 'Esta solicitud ya se usó para otro cambio',
    error_unreachable: 'Sin respuesta de Rox',
    error_invalid_response: 'Respuesta inesperada de Rox',
    error_unknown: 'Algo salió mal',
  },
} as const;
