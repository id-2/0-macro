// Localized extension namespaces for `pt-PT` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Extensões',
  persistListFilters: 'Manter filtros das listas',
  persistListFiltersDescription:
    'Mantém os filtros das listas e o último separador selecionado após recarregar neste dispositivo.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Gráfico de {{series}}',
    choiceReadOnly: 'Responda na sua mensagem.',
    choiceSend: 'Enviar',
    choiceSending: 'A enviar…',
    choiceSent: 'Enviado',
    choiceTooLate: 'O agente já não está a aguardar esta resposta.',
    choiceFailed: 'Não foi possível enviar. Tente novamente.',
    textVersionShow: 'Mostrar versão de texto',
    textVersionHide: 'Ocultar versão de texto',
  },
  extActionReview: {
    card_name: 'Revisão de ações',
    card_summary:
      'Recomendação de risco por modelo antes de uma chamada de ferramenta.',
    card_description:
      'Antes de um agente executar uma ferramenta, um modelo compara a chamada com o seu pedido e avalia o risco. Uma chamada arriscada aguarda a sua confirmação. A política do anfitrião decide sempre: uma recomendação positiva nunca desbloqueia uma ação proibida.',
    help_overview:
      'Cada revisão faz um pedido adicional ao modelo. As regras do anfitrião prevalecem sempre sobre o revisor: uma escrita proibida mantém-se bloqueada mesmo que o modelo recomende permitir.',
    listing_task: 'Rever chamadas de ferramentas arriscadas antes da execução',
    listing_example:
      'Reter escritas arriscadas para aprovação do proprietário, garantindo que as recusas da política do anfitrião nunca podem ser contornadas.',
    listing_cap_advise:
      'Classificação consultiva de risco (baixo, médio, alto) antes da execução da ferramenta',
    listing_cap_hold:
      'A retenção opcional converte chamadas arriscadas em confirmação do proprietário',
    listing_cap_host_wins:
      'A política do anfitrião prevalece sempre: uma permissão do modelo nunca contorna uma recusa do anfitrião',
    listing_first_run: 'Abrir painel de revisão de ações',
    kw_review: 'revisão',
    kw_safety: 'segurança',
    kw_approval: 'aprovação',
    tool_review_status_title: 'Estado da revisão de ações',
    panel_review: 'Revisão de ações',
    panel_settings: 'Revisão de ações',
    perm_sessions_read_reason:
      'Inspecionar chamadas de ferramentas pendentes e o contexto da sessão para avaliação de risco.',
    perm_model_call_reason:
      'Pedir a um modelo uma recomendação consultiva de risco antes da execução da ferramenta.',
    setting_mode_label: 'O que fazer com uma chamada arriscada',
    setting_mode_help:
      'Escolha se uma recomendação de recusa mostra apenas uma nota ou retém a chamada para confirmação.',
    setting_mode_recommend: 'Mostrar apenas recomendação',
    setting_mode_hold: 'Mostrar recomendação e perguntar-me',
    'setting_reviewed-tools_label': 'Ferramentas a rever',
    'setting_reviewed-tools_help':
      'Limite as revisões a chamadas de escrita/externas ou reveja todas as chamadas de ferramentas.',
    'setting_reviewed-tools_write': 'Apenas ferramentas de escrita e externas',
    'setting_reviewed-tools_all': 'Todas as chamadas de ferramentas',
    'setting_fail-closed_label':
      'Perguntar ao proprietário se o revisor falhar',
    'setting_fail-closed_help':
      'Quando está ativado, respostas malformadas ou expiradas do revisor retêm a chamada para confirmação do proprietário.',
    ui_no_reviews:
      'Ainda não há chamadas de ferramentas revistas nesta sessão.',
    ui_host_wins_note:
      'As regras de segurança do anfitrião aplicam-se sempre. Uma permissão do modelo nunca desbloqueia uma ação proibida.',
    ui_effective_run: 'Permitida',
    ui_effective_prompt: 'Retida para confirmação',
    ui_effective_refuse: 'Bloqueada pela política do anfitrião',
    aria_review_card: 'Resumo do parecer de revisão de ações',
    aria_review_panel: 'Painel lateral de revisão de ações',
    aria_settings_page: 'Definições de revisão de ações',
    diag_sessions_read_missing: 'A permissão sessions.read foi revogada.',
    diag_model_call_missing:
      'A permissão model.call foi revogada; a revisão de ações não consegue avaliar chamadas.',
    error_failed:
      'A revisão não terminou. A chamada aguarda a sua confirmação.',
    error_denied: 'A revisão desaconselhou esta chamada: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Quadro de atividade',
    card_summary:
      'Trabalho em curso nos projetos, com estado do executor, conclusão e atualidade dos dados.',
    card_description:
      'Veja o trabalho dos agentes nos seus projetos num único quadro. Cada cartão mostra o estado da sessão, a integridade do ambiente de execução, os itens que requerem atenção e os resultados de conclusão. Quando a fonte de dados falha, os cartões indicam claramente quando foram confirmados pela última vez, sem falsos sucessos.',
    help_overview:
      'Um cartão desatualizado apresenta o último estado confirmado antes da perda de ligação à fonte. Voltar a ligar reconcilia todas as sessões sem duplicados.',
    listing_first_run: 'Abrir quadro de atividade',
    panel_board: 'Quadro de atividade',
    panel_session_board: 'Atividade da sessão',
    panel_settings: 'Quadro de atividade',
    action_dismiss_attention: 'Dispensar aviso de atenção',
    command_open_board: 'Abrir quadro de atividade',
    keyword_board: 'quadro',
    keyword_status: 'estado',
    tool_show_title: 'Mostrar instantâneo do quadro de atividade',
    perm_sessions_read_reason:
      'Ler o estado e os resultados de conclusão das sessões que pode ver.',
    perm_tasks_read_reason:
      'Ler tarefas associadas e agrupamentos de projetos para sessões ativas.',
    perm_profile_read_reason:
      'Ler o estado do ambiente de execução do executor para as sessões no seu perfil.',
    'setting_stale-after-seconds_label':
      'Marcar dados como desatualizados após (segundos)',
    'setting_stale-after-seconds_help':
      'Segundos sem confirmação da fonte até os cartões surgirem como desatualizados (15 a 900).',
    'setting_group-by_label': 'Agrupar por',
    'setting_group-by_project': 'Projeto',
    'setting_group-by_executor': 'Executor',
    'setting_group-by_status': 'Estado',
    'setting_recent-completed-limit_label': 'Cartões concluídos recentemente',
    'setting_show-offline-executors_label':
      'Mostrar executores offline nos cartões',
    column_working: 'A trabalhar',
    column_attention: 'Requer atenção',
    column_completed: 'Concluído',
    column_failed: 'Falhou',
    freshness_live: 'Em tempo real',
    freshness_stale: 'Desatualizado desde {{time}}',
    freshness_recovering: 'A atualizar',
    executor_connected: 'Ligado',
    executor_offline: 'Offline',
    executor_reconnecting: 'A restabelecer ligação',
    ui_empty: 'Sem sessões de agentes ativas ou recentes.',
    error_source_lost: 'Ligação perdida. A mostrar o último estado confirmado.',
    error_permission_denied: 'A extensão não tem permissão para ler sessões.',
  },
  extAgentBrowser: {
    card_name: 'Navegador do Agente',
    card_summary:
      'Permita que um agente controle um navegador isolado e mostre uma pré-visualização em tempo real na conversa.',
    card_description:
      'O agente abre um navegador isolado num ambiente de execução à sua escolha, executa ações na página, obtém capturas de ecrã e apresenta um cartão de pré-visualização em tempo real. Pode assumir ou revogar o controlo em qualquer altura. As sessões fecham após 30 minutos de inatividade.',
    help_overview:
      'Peça ao agente para abrir uma página permitida. Surge na conversa um cartão de pré-visualização em tempo real com as ações Assumir controlo e Revogar controlo.',
    listing_first_run: 'Revogar todas as sessões ativas do navegador',
    tool_open_title: 'Abrir navegador isolado',
    tool_run_title: 'Executar ação no navegador',
    tool_preview_title: 'Capturar fotograma de pré-visualização',
    tool_close_title: 'Fechar sessão do navegador',
    action_revoke: 'Revogar controlo',
    action_take_over: 'Assumir controlo',
    command_revoke_all: 'Revogar todo o controlo do navegador',
    panel_settings: 'Navegador do Agente',
    adapter_browser_host: 'Executor de navegador isolado',
    perm_sessions_read_reason:
      'Associar cada sessão do navegador à sessão de agente proprietária.',
    perm_computer_control_reason:
      'Iniciar e controlar um navegador isolado no ambiente de execução selecionado.',
    perm_process_launch_reason:
      'Iniciar o processo Chromium isolado no ambiente de execução selecionado.',
    perm_network_connect_reason: 'Abrir apenas os anfitriões que permitir.',
    perm_files_write_reason:
      'Armazenar capturas de ecrã temporárias até a sessão do navegador fechar.',
    setting_allowed_hosts_label: 'Anfitriões permitidos',
    setting_allowed_hosts_help:
      'Nomes de anfitrião separados por vírgulas que o navegador pode visitar (por exemplo 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Tempo limite de inatividade (minutos)',
    setting_run_timeout_label: 'Tempo limite de ação (segundos)',
    setting_preview_enabled_label:
      'Mostrar fotogramas de pré-visualização em tempo real na conversa',
    state_live: 'Em tempo real',
    state_ended: 'Terminado',
    state_revoked: 'Revogado',
    state_unavailable: 'Indisponível',
    ui_frame_sequence: 'Fotograma #{{seq}}',
    ui_no_frame: 'Fotograma de pré-visualização indisponível',
    ui_revoked_notice:
      'O controlo foi revogado. Não serão executadas mais ações no navegador.',
    ui_takeover_notice: 'Assumiu o controlo desta sessão do navegador.',
    diag_missing_control:
      'A permissão de controlo do navegador não está concedida.',
    diag_missing_hosts: 'Não existem anfitriões permitidos configurados.',
    error_control_revoked:
      'O controlo foi revogado. Abra uma nova sessão para continuar.',
    error_host_not_allowed: 'Este anfitrião não consta da lista de permitidos.',
    error_browser_missing:
      'Não foi encontrado nenhum navegador Chromium neste ambiente de execução.',
    error_session_not_owned:
      'Esta sessão do navegador pertence a outra sessão de agente.',
  },
  extAgentGraph: {
    card_name: 'Grafo de agentes',
    card_summary:
      'Mapa em tempo real de tarefas, sessões, chamadas de ferramentas e subagentes.',
    card_description:
      'Mostra ligações em tempo real entre tarefas, sessões, chamadas de ferramentas e subagentes. Abra qualquer nó para ir diretamente para a respetiva origem. As sessões e branches que não pode abrir nunca são mostrados.',
    help_overview:
      'Abra o Grafo de agentes ao lado de uma tarefa ou sessão para acompanhar subagentes e execuções de ferramentas em tempo real. Clique em qualquer nó para ver os detalhes e ir para a respetiva origem.',
    listing_task:
      'Acompanhe em tempo real como tarefas, sessões de agentes, chamadas de ferramentas e subagentes se ligam entre si.',
    listing_example:
      'Abra a execução de uma tarefa para ver a respetiva sessão, chamadas de ferramentas e execuções de subagentes delegadas numa única árvore.',
    listing_first_run: 'Abrir o Grafo de agentes',
    cap_live_graph:
      'Grafo em tempo real de tarefas, sessões, chamadas de ferramentas e subagentes',
    cap_jump_source: 'Ir de qualquer nó para a sessão ou tarefa de origem',
    cap_visibility_filter:
      'Filtragem rigorosa de visibilidade para sessões e branches privados',
    keyword_graph: 'grafo',
    keyword_subagents: 'subagentes',
    keyword_lineage: 'linhagem',
    panel_graph: 'Grafo de agentes',
    panel_overview: 'Vista geral do Grafo de agentes',
    panel_settings: 'Grafo de agentes',
    action_open_graph: 'Abrir no Grafo de agentes',
    action_open_source: 'Abrir origem',
    command_open_graph: 'Abrir Grafo de agentes',
    perm_sessions_read_reason:
      'Ler sessões visíveis, chamadas de ferramentas e subagentes para desenhar o grafo.',
    perm_tasks_read_reason: 'Mostrar que tarefa iniciou uma sessão.',
    'setting_window-hours_label': 'Janela da vista geral (horas)',
    'setting_window-hours_help':
      'Quantas horas de sessões recentes incluir na vista geral (1 a 168).',
    'setting_max-sessions_label': 'Sessões na vista geral',
    'setting_max-sessions_help':
      'Número máximo de sessões mostradas no grafo da vista geral (1 a 100).',
    'setting_turns-per-session_label': 'Turnos por sessão',
    'setting_turns-per-session_help':
      'Quantos turnos recentes mostrar por sessão (1 a 20).',
    'setting_color-by_label': 'Colorir por',
    'setting_color-by_help':
      'Escolha se os nós são coloridos por tipo ou por estado em tempo real.',
    'setting_color-by_type': 'Tipo de nó',
    'setting_color-by_status': 'Estado em tempo real',
    kind_task: 'Tarefa',
    kind_session: 'Sessão',
    kind_turn: 'Turno',
    kind_tool: 'Chamada de ferramenta',
    kind_subagent: 'Subagente',
    kind_more: 'Passos anteriores',
    status_running: 'Em execução',
    status_waiting: 'Em espera',
    status_queued: 'Em fila',
    status_done: 'Concluído',
    status_failed: 'Falhou',
    status_cancelled: 'Cancelado',
    status_idle: 'Inativo',
    ui_empty: 'Ainda não existe atividade de agentes visível.',
    ui_filter_all: 'Todos os nós',
    ui_filter_active: 'Apenas ativos',
    ui_zoom_in: 'Ampliar',
    ui_zoom_out: 'Reduzir',
    ui_node_count: '{{count}} nós',
    ui_earlier_steps: 'Passos anteriores: +{{count}}',
    ui_click_to_show: 'Clique para expandir',
    state_truncated: 'O grafo foi truncado (limite de nós: {{count}}).',
    help_collapsed:
      'Os turnos concluídos começam recolhidos. Expanda um nó para inspecionar os respetivos passos.',
    error_no_permission:
      'O grafo precisa de permissão para ler sessões de agentes.',
    error_no_task_permission: 'O grafo precisa de permissão para ler tarefas.',
    error_load_failed: 'O grafo não conseguiu abrir a origem. Tente novamente.',
    error_source_unavailable: 'O objeto de origem não está disponível.',
    aria_graph_region: 'Painel do Grafo de agentes',
    aria_graph_canvas: 'Diagrama do Grafo de agentes',
    aria_toggle_active: 'Alternar filtro de nós ativos',
    aria_toggle_color: 'Alternar modo de coloração dos nós',
    aria_zoom_in: 'Ampliar grafo',
    aria_zoom_out: 'Reduzir grafo',
    aria_select_node: 'Inspecionar nó {{label}}',
    aria_node_details: 'Detalhes do nó selecionado',
    aria_open_source: 'Abrir objeto de origem',
    aria_settings_region: 'Definições do Grafo de agentes',
  },
  extAgentSessionInspector: {
    card_name: 'Inspetor',
    card_summary:
      'Estatísticas e diagnósticos da sessão com ocultação rigorosa de segredos.',
    card_description:
      'Mostra o que o Rox registou para uma sessão de agente: eventos agrupados por turno e passo, localização de falhas por evento e estatísticas por turno para tokens, cache, latência, tempo de modelo e tempo de ferramentas. Os segredos ficam ocultos na interface e na exportação. As sessões alheias permanecem inacessíveis.',
    help_overview:
      'Abra o Inspetor ao lado de qualquer sessão de agente a que tenha acesso. Alterne entre Eventos e Estatísticas, filtre por tipo de evento para localizar falhas ou exporte o JSON de diagnósticos expurgado.',
    listing_task:
      'Diagnosticar falhas e inspecionar estatísticas de tokens e latência por turno numa sessão de agente.',
    listing_example:
      'Filtre uma sessão de 3 turnos por "tool" para localizar uma chamada falhada e inspecionar a respetiva ascendência de turno e passo.',
    listing_first_run: 'Abrir Inspetor',
    cap_events_log:
      'Eventos agrupados por turno e passo com filtro de tipo e localizador de falhas',
    cap_statistics:
      'Estatísticas por turno: tokens, taxa de acertos em cache, latência do primeiro token, tempo de modelo e de ferramentas',
    cap_redacted_export:
      'Ocultação de segredos em profundidade na interface e na exportação JSON de diagnósticos',
    keyword_inspector: 'inspetor',
    keyword_diagnostics: 'diagnósticos',
    keyword_statistics: 'estatísticas',
    panel_inspector: 'Inspetor',
    panel_settings: 'Inspetor',
    action_open_inspector: 'Abrir no Inspetor',
    action_export: 'Exportar diagnósticos',
    action_locate_failure: 'Localizar falha',
    command_export_diagnostics: 'Exportar diagnósticos da sessão',
    tool_inspect_session_title: 'Inspecionar diagnósticos da sessão',
    perm_sessions_read_reason:
      'Mostrar eventos expurgados e estatísticas das sessões que já pode abrir.',
    'setting_default-view_label': 'Separador predefinido',
    'setting_default-view_help':
      'Escolha se o Inspetor abre em Eventos ou em Estatísticas.',
    'setting_extra-redaction-patterns_label': 'Padrões adicionais de ocultação',
    'setting_extra-redaction-patterns_help':
      'Expressões regulares adicionais aplicadas sobre as regras de ocultação do anfitrião; não podem desativar as regras integradas.',
    view_events: 'Eventos',
    view_statistics: 'Estatísticas',
    filter_type: 'Filtrar por tipo',
    filter_failures_only: 'Apenas falhas',
    status_ok: 'OK',
    status_running: 'Em execução',
    status_failed: 'Falhou',
    status_cancelled: 'Cancelado',
    ui_turn_step: 'Turno {{turn}} · Passo {{step}}',
    ui_ancestry: 'Turno {{turn}} / Passo {{step}}',
    ui_open_session_first:
      'Abra uma sessão de agente para inspecionar os respetivos eventos e estatísticas.',
    ui_no_events:
      'Não foram registados eventos correspondentes para esta sessão.',
    col_turn: 'Turno',
    col_steps: 'Passos',
    col_tokens: 'Tokens',
    col_cache: 'Cache',
    col_first_token: 'Primeiro token',
    col_model_ms: 'Modelo',
    col_tool_ms: 'Ferramentas',
    col_errors: 'Erros',
    toast_export_ready:
      'Abra o Inspetor numa sessão para transferir o JSON de diagnósticos expurgado.',
    redacted: '[oculto]',
    help_redaction:
      'Segredos, cabeçalhos, argumentos em bruto das ferramentas e metadados ficam ocultos na vista e nas exportações.',
    error_no_access: 'Não tem acesso a esta sessão.',
    error_no_permission:
      'O Inspetor precisa de permissão para ler sessões de agentes.',
    aria_inspector_region: 'Painel do Inspetor de sessão',
    aria_settings_region: 'Definições do Inspetor de sessão',
    aria_view_tabs: 'Vistas do Inspetor',
    aria_tab_events: 'Mostrar eventos da sessão',
    aria_tab_statistics: 'Mostrar estatísticas da sessão',
    aria_locate_failure: 'Ir para o primeiro evento falhado',
    aria_export_diagnostics: 'Exportar JSON de diagnósticos expurgado',
    aria_failures_only: 'Mostrar apenas eventos falhados',
    aria_select_event:
      'Selecionar evento {{type}} no turno {{turn}} passo {{step}}',
    aria_event_detail: 'Detalhes e ascendência do evento selecionado',
    aria_stats_table: 'Estatísticas da sessão por turno',
  },
  extAgentTerminals: {
    card_name: 'Terminais do agente',
    card_summary: 'Acompanhe os terminais do agente e assuma o controlo.',
    card_description:
      'Fornece ao agente terminais que permanecem abertos entre chamadas de ferramentas e aparecem como separadores ao lado da sessão. Pode acompanhar a saída, assumir o controlo e parar o comando. Outros perfis não veem o fluxo.',
    help_passwords:
      'Nunca deixe o agente digitar palavras-passe. Introduza-as manualmente.',
    listing_first_run: 'Abrir terminais do agente',
    panel_terminals: 'Terminais do agente',
    panel_settings: 'Definições de Terminais do agente',
    action_take_over: 'Assumir controlo',
    action_stop: 'Parar',
    adapter_terminal: 'Adaptador de execução PTY de terminal do agente',
    tool_open_title: 'Abrir terminal',
    tool_send_title: 'Enviar para o terminal',
    tool_read_title: 'Ler saída do terminal',
    tool_signal_title: 'Enviar sinal ao terminal',
    tool_close_title: 'Fechar terminal',
    tool_list_title: 'Listar terminais',
    perm_sessions_read_reason:
      'Associar terminais à sessão ativa e ao respetivo perfil proprietário.',
    perm_process_launch_reason: 'Iniciar uma shell na máquina da sessão.',
    'setting_max-agent-terminals_label': 'Máximo de terminais abertos',
    'setting_max-read-bytes_label': 'Buffer máximo de leitura (bytes)',
    'setting_idle-silence-ms_label': 'Janela de silêncio por inatividade (ms)',
    'setting_timeout-ms_label': 'Tempo limite de espera do comando (ms)',
    setting_cols_label: 'Colunas do terminal',
    setting_rows_label: 'Linhas do terminal',
    badge_agent_control: 'Controlo do agente',
    badge_user_control: 'Controlo do utilizador',
    label_terminal_output: 'Saída do terminal',
    state_no_terminals: 'Sem terminais ativos para esta sessão.',
    toast_stopped: 'Terminal parado.',
    error_taken_over:
      'Tem o controlo deste terminal. O agente apenas o pode ler.',
    error_limit: 'Limite de terminais atingido. Feche primeiro um terminal.',
    error_not_found: 'Terminal não encontrado.',
  },
  extAgentTraces: {
    card_name: 'Rastos de agentes',
    card_summary:
      'Linha temporal de chamadas de ferramentas, esperas, erros e subagentes com ocultação de segredos.',
    card_description:
      'Veja onde um agente despende tempo em cada turno: chamadas de ferramentas, esperas por si, erros e subagentes. Filtre segmentos, identifique a chamada sobreposta mais longa, compare turnos e exporte OTLP JSON ou HTML expurgado.',
    help_overview:
      'Abra o painel Rasto em qualquer sessão de agente visível para inspecionar totais por fase, encontrar a chamada sobreposta mais lenta e exportar linhas temporais expurgadas.',
    listing_task:
      'Inspecionar onde um turno de agente despendeu tempo entre ferramentas, esperas, erros e subagentes.',
    listing_example:
      'Encontre a chamada mais lenta entre três chamadas de ferramentas sobrepostas e exporte um instantâneo de rasto expurgado.',
    listing_first_run: 'Abrir Rastos de agentes',
    cap_waterfall:
      'Cascata de turnos com discriminação de fases e união de intervalos',
    cap_slowest_call: 'Destaque automático da chamada sobreposta mais longa',
    cap_redacted_export:
      'Ocultação de segredos na interface e nas exportações OTLP JSON e HTML',
    keyword_traces: 'rastos',
    keyword_waterfall: 'cascata',
    keyword_otlp: 'otlp',
    panel_trace: 'Rasto',
    panel_overview: 'Rastos',
    panel_settings: 'Rastos de agentes',
    action_trace_session: 'Rastrear esta sessão',
    action_export_otlp: 'Exportar OTLP JSON',
    action_export_html: 'Exportar instantâneo HTML',
    command_open_traces: 'Abrir Rastos de agentes',
    tool_agent_traces_title: 'Inspecionar rastos de agentes',
    perm_sessions_read_reason:
      'Ler a projeção de registos expurgada das sessões que pode abrir para construir a linha temporal.',
    perm_network_connect_reason:
      'Opcional: enviar rastos OTLP expurgados para um anfitrião coletor configurado por si.',
    'setting_redaction-patterns_label': 'Padrões adicionais de ocultação',
    'setting_redaction-patterns_help':
      'Expressões regulares separadas por vírgulas ou quebras de linha, adicionadas às regras integradas de segredos.',
    'setting_export-includes-arguments_label':
      'Incluir argumentos expurgados nas exportações',
    'setting_export-includes-arguments_help':
      'Desativado por predefinição. Mesmo quando ativado, todos os segredos detetados são substituídos por [redacted].',
    'setting_otlp-endpoint_label': 'Endpoint OTLP/HTTP de rastos',
    'setting_otlp-endpoint_help':
      'URL opcional do coletor para exportação automática de turnos.',
    'setting_auto-export_label': 'Exportar automaticamente turnos concluídos',
    'setting_auto-export_help':
      'Desativado por predefinição. Requer a permissão opcional network.connect.',
    phase_waiting: 'A aguardar por si',
    phase_startup: 'A iniciar',
    phase_compaction: 'Compactação',
    phase_tools: 'Ferramentas',
    phase_subagents: 'Subagentes',
    phase_writing: 'A escrever',
    phase_thinking: 'A pensar',
    phase_model: 'Modelo',
    filter_all: 'Todos',
    filter_tools: 'Ferramentas',
    filter_subagents: 'Subagentes',
    filter_waits: 'Esperas',
    filter_errors: 'Erros',
    label_slowest: 'Chamada mais lenta',
    ui_turn_label: 'Turno #{{index}}',
    ui_compare_none: 'Sem comparação',
    ui_compare_heading: 'Comparação de turnos',
    ui_filter_placeholder: 'Filtrar segmentos…',
    ui_open_session_first:
      'Abra uma sessão de agente para inspecionar o respetivo rasto.',
    ui_no_turns: 'Ainda não existem turnos registados para esta sessão.',
    ui_timing_unavailable:
      'Histórico reproduzido detetado: os tempos por segmento podem ser aproximados.',
    help_redaction:
      'As vistas da interface e as exportações substituem chaves, tokens e palavras-passe por [redacted].',
    error_no_permission:
      'Rastos de agentes precisa de permissão para ler sessões de agentes.',
    error_no_turn: 'Esta sessão não tem esse turno.',
    error_export_blocked:
      'A exportação automática requer a permissão opcional network.connect.',
    error_collector_failed: 'O coletor OTLP não aceitou o rasto.',
    aria_traces_region: 'Painel de Rastos de agentes',
    aria_overview_region: 'Vista geral de Rastos de agentes',
    aria_settings_region: 'Definições de Rastos de agentes',
    aria_select_turn: 'Selecionar turno',
    aria_compare_turn: 'Selecionar turno para comparar',
    aria_filter_query: 'Filtrar segmentos por texto',
    aria_filter_kind: 'Filtrar segmentos por categoria',
    aria_export_otlp: 'Exportar OTLP JSON expurgado',
    aria_export_html: 'Exportar instantâneo HTML expurgado',
  },
  extCatalogSources: {
    card_name: 'Fontes de catálogo',
    card_summary:
      'Importe índices externos assinados de extensões para a fila de rascunhos de curadoria.',
    card_description:
      'Adiciona fontes de índices de extensões de terceiros assinados para curadores. Cada entrada verificada fica preparada estritamente como rascunho para revisão do curador — nada é publicado automaticamente nem instalável de forma direta. Desativar esta extensão mantém o Rox Marketplace principal a funcionar.',
    help_overview:
      'Configure cada URL de origem com a respetiva chave pública Ed25519 fixada. Assinaturas inválidas ou em falta são rejeitadas antes de criar qualquer rascunho.',
    listing_first_run: 'Abrir fila de rascunhos de curadoria',
    panel_settings: 'Fontes de catálogo',
    panel_drafts: 'Rascunhos de curadoria (externos)',
    command_import: 'Importar índice assinado para rascunhos de curadoria',
    tool_read_title: 'Listar fontes de catálogo e rascunhos',
    perm_network_connect_reason:
      'Transferir o ficheiro de índice assinado e a respetiva assinatura Ed25519 destacada.',
    perm_profile_read_reason:
      'Ler fontes externas de catálogo configuradas e rascunhos preparados.',
    perm_profile_write_reason:
      'Guardar definições de fontes externas de catálogo e chaves públicas fixadas.',
    perm_catalog_propose_reason:
      'Submeter entradas verificadas de extensões externas como rascunhos de curadoria sem as publicar nem instalar.',
    setting_sources_label: 'Fontes de índices assinados',
    setting_sources_help:
      'Lista de URLs de índices HTTPS emparelhados com chaves públicas Ed25519 fixadas.',
    setting_max_bytes_label: 'Tamanho máximo do índice (bytes)',
    setting_timeout_label: 'Tempo limite de transferência (ms)',
    ui_draft_badge: 'Rascunho (revisão de curador obrigatória)',
    ui_no_drafts: 'Ainda não há rascunhos de índices externos preparados',
    ui_source_hash: 'Hash do conteúdo: {{hash}}',
    ui_import_requested:
      'Importação de índice assinado preparada nos rascunhos de curadoria',
    error_signature_invalid:
      'A assinatura do índice não corresponde à chave fixada. Nada foi importado.',
    error_signature_missing:
      'O índice não tem uma assinatura destacada. Nada foi importado.',
    error_not_curator: 'Apenas um curador pode importar um índice externo.',
    error_fetch_failed: 'Não foi possível transferir o índice.',
    error_too_large: 'O índice excede o tamanho máximo permitido.',
    diag_no_network:
      'A permissão de rede não está concedida; as importações de índices externos estão desativadas.',
    diag_invalid_source_url:
      'Um ou mais URLs de origem configurados não são endpoints HTTPS válidos.',
  },
  extChatStyling: {
    card_name: 'Estilo de Conversa',
    card_summary:
      'Estilização reversível de mensagens, compositor e atividade com tokens de design do Rox em temas claro e escuro.',
    card_description:
      'Oferece estilos alternativos para mensagens do utilizador, compositor, linhas de ferramentas e indicadores de trabalho construídos estritamente com tokens semânticos de design do Rox. Funciona em temas claro e escuro, preserva o rascunho e o foco ao alternar e repõe imediatamente o aspeto original quando desativado.',
    help_overview:
      'As animações desativam-se automaticamente quando o sistema pede movimento reduzido. Desativar repõe o estilo original sem deixar atributos residuais.',
    listing_first_run: 'Pré-visualizar Estilo de Conversa',
    panel_style_preview: 'Pré-visualização do Estilo de Conversa',
    panel_settings: 'Estilo de Conversa',
    command_toggle_styling: 'Alternar estilo de conversa',
    'setting_user-bubbles_label': 'Balões para mensagens do utilizador',
    setting_composer_label: 'Estilo do compositor',
    setting_composer_default: 'Padrão',
    setting_composer_raised: 'Elevado',
    'setting_tool-rows_label': 'Linhas de chamadas de ferramentas',
    'setting_tool-rows_surface': 'Superfície preenchida',
    'setting_tool-rows_outline': 'Contorno',
    'setting_tool-rows_plain': 'Simples',
    'setting_compact-work-rows_label': 'Linhas de trabalho compactas',
    'setting_work-indicator_label': 'Indicador de trabalho',
    'setting_work-indicator_rox': 'Padrão',
    'setting_work-indicator_grid': 'Grelha',
    'setting_work-indicator_dots': 'Pontos',
    'setting_label-shimmer_label': 'Brilho nas etiquetas de trabalho ativas',
    'setting_code-chips_label': 'Etiquetas de código em linha com contorno',
    ui_preview_user_msg: 'Pré-visualização da mensagem de rascunho',
    ui_preview_tool_row: 'A executar verificação no espaço de trabalho',
    error_variant_invalid:
      'Variante de estilo inválida rejeitada; aspeto original da conversa mantido.',
    diag_variant_unmounted:
      'O estilo de conversa está ativo, mas nenhuma raiz de conversa está anexada neste momento.',
  },
  extComputerControl: {
    card_name: 'Controlo do computador',
    card_summary:
      'Permita que um agente trabalhe numa janela à sua escolha no macOS ou Windows.',
    card_description:
      'O agente pode ver e operar apenas a janela que escolher. Palavras-passe, ecrãs de início de sessão, pedidos de permissão e todas as outras janelas permanecem fora de alcance. Revogar o acesso interrompe a entrada de imediato.',
    tool_act_title: 'Operar janela selecionada',
    adapter_desktop_title:
      'Adaptador de controlo de janelas do ambiente de trabalho',
    panel_settings: 'Controlo do computador',
    perm_computer_control_reason:
      'Observar e enviar cliques ou escrita apenas para a única janela que escolher.',
    perm_sessions_read_reason:
      'Associar concessões de janelas à sessão de agente ativa.',
    perm_process_launch_reason:
      'Iniciar o auxiliar de ambiente de trabalho assinado do Rox no macOS ou Windows.',
    setting_system_input_label:
      'Permitir pedidos para utilizar o rato e o teclado do sistema',
    setting_lease_label: 'O acesso termina após (minutos)',
    setting_max_hold_label: 'Duração máxima de pressão do rato (ms)',
    setting_protected_apps_label:
      'Aplicações adicionais em que o agente nunca pode tocar (separadas por vírgulas)',
    setting_screenshot_edge_label: 'Lado maior máximo da captura de ecrã (px)',
    picker_title: 'Escolher uma janela para o agente',
    picker_empty: 'Não é possível partilhar nenhuma janela neste momento.',
    action_grant_window: 'Partilhar janela selecionada',
    action_revoke: 'Revogar acesso',
    action_stop: 'Parar controlo do computador',
    status_ready: 'Pronto para seleção de janela',
    error_protected_surface:
      'Esta janela está protegida e não pode ser controlada.',
    error_window_not_selected:
      'O agente só pode trabalhar na janela que selecionou.',
    error_secure_field_focused:
      'A entrada é colocada em pausa enquanto um campo de palavra-passe estiver ativo.',
    error_lease_revoked: 'O acesso foi revogado. Escolha novamente a janela.',
    error_lease_expired: 'O acesso expirou. Escolha novamente a janela.',
    error_session_locked:
      'O ecrã está bloqueado. O controlo do computador está em pausa.',
    error_helper_unavailable:
      'O auxiliar não está em execução. Abra as definições da extensão.',
    error_os_permission_missing:
      'Conceda Acessibilidade e Gravação de ecrã ao auxiliar do Rox nas definições do sistema.',
    error_unsupported_platform:
      'O controlo do computador funciona apenas no macOS e no Windows.',
    help_undo:
      'A entrada já entregue não pode ser desfeita. Verifique a janela antes do passo seguinte.',
  },
  extConnectionsManager: {
    card_name: 'Ligações',
    card_summary: 'Gira conectores e servidores MCP externos.',
    card_description:
      'Uma única página para as suas aplicações ligadas e servidores MCP personalizados. Adicione um servidor, teste-o, ative-o ou desative-o e remova-o. Um servidor desativado não fornece ferramentas ao agente.',
    help_overview:
      'Desativar a extensão mantém os seus servidores MCP guardados nas Definições. Remover um servidor elimina a respetiva autorização OAuth.',
    listing_first_run: 'Adicionar um servidor MCP',
    page_connections_title: 'Ligações',
    action_add: 'Adicionar servidor MCP',
    action_test: 'Testar ligação',
    action_enable: 'Ativar',
    action_disable: 'Desativar',
    action_remove: 'Remover',
    tool_probe_title: 'Testar ligação ao servidor MCP',
    tool_invoke_title: 'Chamar ferramenta MCP gerida',
    perm_connections_manage_reason:
      'Listar, adicionar, ativar, desativar, testar e remover os seus servidores MCP.',
    perm_sessions_read_reason:
      'Atualizar o estado da ligação para sessões abertas.',
    perm_network_connect_reason:
      'Sondar servidores guardados que passem na proteção de endereços e na lista de permissões da organização.',
    setting_allowed_hosts_label: 'Anfitriões de servidores permitidos',
    setting_allowed_hosts_help:
      'Padrões de anfitriões separados por vírgulas (ex.: mcp.example.com, *.example.com). Se estiver vazio, utiliza apenas a proteção de endereços do Rox.',
    setting_confirm_before_enable_label:
      'Confirmar antes de ativar um servidor',
    form_name_label: 'Nome do servidor',
    form_url_label: 'URL do servidor',
    status_enabled: 'Ativado',
    status_disabled: 'Desativado',
    test_ok: 'Ligado. Ferramentas: {{count}}',
    test_failed: 'Não foi possível ligar: {{reason}}',
    ui_empty: 'Ainda não foram adicionados servidores MCP personalizados.',
    ui_server_added: 'Servidor {{name}} adicionado.',
    error_host_not_allowed: 'A sua organização não permite este endereço.',
    error_name_taken: 'Já existe um servidor com este nome.',
    error_conflict: 'A lista foi alterada. Reveja-a e tente novamente.',
    error_invalid_draft: 'Verifique o nome, o URL e os cabeçalhos do servidor.',
    confirm_enable:
      'Este servidor receberá pedidos feitos pelos seus agentes. Pretende ativá-lo?',
    diag_missing_permission:
      'Conceda a permissão connections.manage para gerir servidores MCP.',
  },
  extConnectorDingtalk: {
    card_name: 'Dados de trabalho DingTalk',
    card_summary:
      'Leia a sua agenda do DingTalk a partir do Rox através do dws.',
    card_description:
      'Ligue a conta DingTalk que o dws utiliza no seu computador. O agente lê a agenda que a sua conta pode ver. Uma autorização recusada interrompe a ação: o Rox não volta a tentar e não inicia um novo início de sessão. O Rox não instala o dws.',
    tool_run_title: 'Ler agenda do DingTalk',
    adapter_cli_title: 'Adaptador de fornecedor dws',
    setting_bin_dir_label: 'Pasta com dws',
    setting_allow_changes_label: 'Permitir alterações',
    setting_timeout_label: 'Tempo limite de comando (ms)',
    help_admin:
      'O administrador da sua organização tem de permitir o acesso CLI na consola de programador do DingTalk.',
    detail_connected_as: 'Sessão iniciada como {{name}}, {{corp}}',
    account_title: 'Conta DingTalk',
    status_connected: 'Ligado',
    status_disconnected: 'Não ligado',
    status_checking: 'A verificar',
    status_unavailable: 'Indisponível',
    action_connect: 'Ligar DingTalk',
    action_sign_out: 'Terminar sessão',
    action_retry: 'Tentar novamente',
    action_cancel: 'Cancelar',
    action_open: 'Abrir página de autorização',
    sign_out_body:
      'Isto também termina a sessão da CLI no seu próprio terminal nesse computador.',
    perm_launch: 'Executar a CLI do fornecedor dws no computador escolhido.',
    perm_read: 'Ler dados que a sua conta pode ver.',
    perm_write: 'Alterar dados depois de o permitir.',
    perm_connect: 'Iniciar e terminar sessão na conta.',
    help_shared:
      'A CLI mantém um início de sessão por computador. O Rox e o seu terminal partilham-no.',
    help_disable:
      'Desativar a extensão remove a respetiva ferramenta, guia e secção de conta. Os seus documentos e sessões do Rox mantêm-se.',
    error_cli_missing:
      'O dws não está instalado neste computador. O Rox não o instala. Instale-o manualmente ou indique a pasta nas definições.',
    error_cli_not_executable:
      'O dws foi encontrado, mas não pode ser executado. Verifique as permissões do ficheiro.',
    error_platform:
      'O DingTalk não é suportado nesta plataforma de computador.',
    error_no_runtime: 'Escolha primeiro um computador para esta extensão.',
    error_signed_out:
      'O DingTalk não está ligado. Ligue-o na página da extensão.',
    error_unverified:
      'Não foi possível confirmar o início de sessão no DingTalk. Tente novamente.',
    error_auth_denied:
      'A autorização foi recusada. Nada foi escrito e não foi iniciado qualquer novo início de sessão.',
    error_change_not_allowed:
      'Esta ação altera dados. Não são permitidas alterações para esta extensão.',
    error_command_failed: 'O comando falhou.',
    error_timeout: 'O comando não terminou a tempo.',
    error_output_too_large: 'O comando devolveu mais de 1 MiB.',
    error_revoked: 'O acesso foi revogado. O comando não foi executado.',
  },
  extConnectorFeishu: {
    card_name: 'Documentos Feishu / Lark',
    card_summary:
      'Leia e edite documentos Feishu a partir do Rox através do lark-cli.',
    card_description:
      'Ligue a conta Feishu ou Lark que o lark-cli já utiliza no seu computador. O agente abre os documentos a que tem acesso e, depois de permitir alterações, edita-os. O Rox não instala o lark-cli.',
    tool_run_title: 'Executar ação em documento Feishu',
    adapter_cli_title: 'Adaptador de fornecedor lark-cli',
    setting_bin_dir_label: 'Pasta com lark-cli',
    setting_allow_changes_label: 'Permitir alterações',
    setting_timeout_label: 'Tempo limite de comando (ms)',
    settings_link_app: 'Associar aplicação',
    error_no_app:
      'Nenhuma aplicação Feishu está associada no lark-cli. Associe primeiro uma aplicação.',
    confirm_replace_app:
      'Associar outra aplicação substitui a configuração atual do lark-cli e os respetivos inícios de sessão.',
    account_title: 'Conta Feishu',
    status_connected: 'Ligado',
    status_disconnected: 'Não ligado',
    status_checking: 'A verificar',
    status_unavailable: 'Indisponível',
    action_connect: 'Ligar Feishu',
    action_sign_out: 'Terminar sessão',
    action_retry: 'Tentar novamente',
    action_cancel: 'Cancelar',
    action_open: 'Abrir página de autorização',
    sign_out_body:
      'Isto também termina a sessão da CLI no seu próprio terminal nesse computador.',
    perm_launch:
      'Executar a CLI do fornecedor lark-cli no computador escolhido.',
    perm_read: 'Ler dados que a sua conta pode ver.',
    perm_write: 'Alterar dados depois de o permitir.',
    perm_connect: 'Iniciar e terminar sessão na conta.',
    help_shared:
      'A CLI mantém um início de sessão por computador. O Rox e o seu terminal partilham-no.',
    help_disable:
      'Desativar a extensão remove a respetiva ferramenta, guia e secção de conta. Os seus documentos e sessões do Rox mantêm-se.',
    error_cli_missing:
      'O lark-cli não está instalado neste computador. O Rox não o instala. Instale-o manualmente ou indique a pasta nas definições.',
    error_cli_not_executable:
      'O lark-cli foi encontrado, mas não pode ser executado. Verifique as permissões do ficheiro.',
    error_platform: 'O Feishu não é suportado nesta plataforma de computador.',
    error_no_runtime: 'Escolha primeiro um computador para esta extensão.',
    error_signed_out:
      'O Feishu não está ligado. Ligue-o na página da extensão.',
    error_unverified:
      'Não foi possível confirmar o início de sessão no Feishu. Tente novamente.',
    error_auth_denied:
      'A autorização foi recusada. Nada foi escrito e não foi iniciado qualquer novo início de sessão.',
    error_change_not_allowed:
      'Esta ação altera dados. Não são permitidas alterações para esta extensão.',
    error_command_failed: 'O comando falhou.',
    error_timeout: 'O comando não terminou a tempo.',
    error_output_too_large: 'O comando devolveu mais de 1 MiB.',
    error_revoked: 'O acesso foi revogado. O comando não foi executado.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary:
      'Veja a sua agenda do Tencent Meeting no Rox através do tmeet.',
    card_description:
      'Ligue a conta Tencent Meeting que o tmeet utiliza no seu computador. O agente lista as reuniões do dia no seu fuso horário. Alterar uma reunião requer a sua permissão separada. O Rox não instala o tmeet.',
    tool_run_title: 'Listar ou atualizar agenda do Tencent Meeting',
    adapter_cli_title: 'Adaptador de fornecedor tmeet',
    setting_bin_dir_label: 'Pasta com tmeet',
    setting_allow_changes_label: 'Permitir alterações',
    setting_timeout_label: 'Tempo limite de comando (ms)',
    setting_time_zone_label: 'Fuso horário para listas de reuniões',
    detail_connected_as: 'Sessão iniciada como {{name}}',
    help_tz: 'As horas são apresentadas no fuso horário do seu perfil do Rox.',
    account_title: 'Conta Tencent Meeting',
    status_connected: 'Ligado',
    status_disconnected: 'Não ligado',
    status_checking: 'A verificar',
    status_unavailable: 'Indisponível',
    action_connect: 'Ligar Tencent Meeting',
    action_sign_out: 'Terminar sessão',
    action_retry: 'Tentar novamente',
    action_cancel: 'Cancelar',
    action_open: 'Abrir página de autorização',
    sign_out_body:
      'Isto também termina a sessão da CLI no seu próprio terminal nesse computador.',
    perm_launch: 'Executar a CLI do fornecedor tmeet no computador escolhido.',
    perm_read: 'Ler dados que a sua conta pode ver.',
    perm_write: 'Alterar dados depois de o permitir.',
    perm_connect: 'Iniciar e terminar sessão na conta.',
    help_shared:
      'A CLI mantém um início de sessão por computador. O Rox e o seu terminal partilham-no.',
    help_disable:
      'Desativar a extensão remove a respetiva ferramenta, guia e secção de conta. Os seus documentos e sessões do Rox mantêm-se.',
    error_cli_missing:
      'O tmeet não está instalado neste computador. O Rox não o instala. Instale-o manualmente ou indique a pasta nas definições.',
    error_cli_not_executable:
      'O tmeet foi encontrado, mas não pode ser executado. Verifique as permissões do ficheiro.',
    error_platform:
      'O Tencent Meeting não é suportado nesta plataforma de computador.',
    error_no_runtime: 'Escolha primeiro um computador para esta extensão.',
    error_signed_out:
      'O Tencent Meeting não está ligado. Ligue-o na página da extensão.',
    error_unverified:
      'Não foi possível confirmar o início de sessão no Tencent Meeting. Tente novamente.',
    error_auth_denied:
      'A autorização foi recusada. Nada foi escrito e não foi iniciado qualquer novo início de sessão.',
    error_change_not_allowed:
      'Esta ação altera dados. Não são permitidas alterações para esta extensão.',
    error_command_failed: 'O comando falhou.',
    error_timeout: 'O comando não terminou a tempo.',
    error_output_too_large: 'O comando devolveu mais de 1 MiB.',
    error_revoked: 'O acesso foi revogado. O comando não foi executado.',
  },
  extConnectorWecom: {
    card_name: 'Diretório WeCom',
    card_summary:
      'Encontre colegas no diretório WeCom a partir do Rox através do wecom-cli.',
    card_description:
      'Ligue o bot do WeCom que o wecom-cli utiliza no seu computador. O agente pesquisa o diretório por nome e mostra o departamento e o cargo da pessoa. O Rox não instala o wecom-cli.',
    tool_run_title: 'Pesquisar no diretório WeCom',
    adapter_cli_title: 'Adaptador de fornecedor wecom-cli',
    setting_bin_dir_label: 'Pasta com wecom-cli',
    setting_allow_changes_label: 'Permitir alterações',
    setting_timeout_label: 'Tempo limite de comando (ms)',
    help_no_revoke:
      'O wecom-cli não consegue revogar a sua autorização. Desligar bloqueia imediatamente todos os comandos no Rox. A sessão da CLI no computador permanece ativa até a remover manualmente.',
    action_disconnect: 'Desligar',
    action_change_bot: 'Alterar bot',
    account_title: 'Conta WeCom',
    status_connected: 'Ligado',
    status_disconnected: 'Não ligado',
    status_checking: 'A verificar',
    status_unavailable: 'Indisponível',
    action_connect: 'Ligar WeCom',
    action_sign_out: 'Terminar sessão',
    action_retry: 'Tentar novamente',
    action_cancel: 'Cancelar',
    action_open: 'Abrir página de autorização',
    sign_out_body:
      'Isto também termina a sessão da CLI no seu próprio terminal nesse computador.',
    perm_launch:
      'Executar a CLI do fornecedor wecom-cli no computador escolhido.',
    perm_read: 'Ler dados que a sua conta pode ver.',
    perm_write: 'Alterar dados depois de o permitir.',
    perm_connect: 'Ligar e desligar a conta WeCom.',
    help_shared:
      'A CLI mantém um início de sessão por computador. O Rox e o seu terminal partilham-no.',
    help_disable:
      'Desativar a extensão remove a respetiva ferramenta, guia e secção de conta. Os seus documentos e sessões do Rox mantêm-se.',
    error_cli_missing:
      'O wecom-cli não está instalado neste computador. O Rox não o instala. Instale-o manualmente ou indique a pasta nas definições.',
    error_cli_not_executable:
      'O wecom-cli foi encontrado, mas não pode ser executado. Verifique as permissões do ficheiro.',
    error_platform: 'O WeCom não é suportado nesta plataforma de computador.',
    error_no_runtime: 'Escolha primeiro um computador para esta extensão.',
    error_signed_out: 'O WeCom não está ligado. Ligue-o na página da extensão.',
    error_unverified:
      'Não foi possível confirmar o início de sessão no WeCom. Tente novamente.',
    error_auth_denied:
      'A autorização foi recusada. Nada foi escrito e não foi iniciado qualquer novo início de sessão.',
    error_change_not_allowed:
      'Esta ação altera dados. Não são permitidas alterações para esta extensão.',
    error_command_failed: 'O comando falhou.',
    error_timeout: 'O comando não terminou a tempo.',
    error_output_too_large: 'O comando devolveu mais de 1 MiB.',
    error_revoked: 'O acesso foi revogado. O comando não foi executado.',
  },
  extControlPackage: {
    card_name: 'Pacote de controlo de aceitação',
    card_summary:
      'Pacote apenas de teste com um comando, painel lateral e gestor de eventos para verificar a extensibilidade do anfitrião.',
    card_description:
      'Liga-se através do Rox Extension SDK padrão sem qualquer caso especial do lado do anfitrião. Excluído das 50 adaptações curadas do catálogo.',
    listing_task:
      'Verificar registo de comandos, painéis e eventos, verificações de permissões e desativação limpa.',
    listing_example:
      'Execute o comando de ping de controlo, inspecione o painel lateral, entregue um evento duas vezes e desative o pacote.',
    listing_first_run: 'Executar ping de controlo',
    cap_command: 'Regista uma ação na paleta de comandos',
    cap_panel: 'Apresenta um painel lateral em documentos e tarefas',
    cap_event:
      'Processa object.opened e notification.received de forma idempotente',
    command_ping: 'Controlo: executar verificação de ping',
    command_ping_keyword: 'controlo ping aceitação',
    panel_title: 'Estado do pacote de controlo',
    panel_no_target: 'Nenhum objeto ativo',
    panel_target_label: 'Destino',
    panel_ping_count_label: 'Pings concluídos',
    panel_last_marker_label: 'Último marcador',
    panel_event_count_label: 'Eventos únicos',
    panel_none: 'Nenhum',
    perm_tasks_read_reason:
      'Lê uma lista limitada de tarefas durante o comando de ping de controlo para comprovar a aplicação de permissões do anfitrião.',
    setting_marker_prefix_label: 'Prefixo do marcador',
    setting_marker_prefix_help:
      'Prefixo escrito no marcador de ping no armazenamento da extensão.',
    toast_ping_done: 'Ping de controlo {{marker}} ({{count}} tarefas)',
    diag_not_active: 'O pacote de controlo não está ativo.',
    diag_permission_missing:
      'A capacidade obrigatória tasks.read não está concedida.',
  },
  extConversationGroups: {
    card_name: 'Grupos de Conversas',
    card_summary:
      'Ordene e agrupe conversas em secções recolhíveis com ações em lote permitidas.',
    card_description:
      'Organiza conversas com ordenação manual, modos de ordenação e secções recolhíveis. Executa ações em lote nas conversas selecionadas, verificando permissões por item e comunicando resultados parciais. A ordem persiste entre reinícios por perfil.',
    help_overview:
      'Mude a ordenação para Manual para arrastar conversas para uma ordem personalizada, ou selecione várias conversas para ações em lote.',
    listing_first_run: 'Abrir Grupos de Conversas',
    panel_groups: 'Grupos de Conversas',
    panel_settings: 'Grupos de Conversas',
    action_bulk: 'Ação em lote nas conversas',
    command_collapse_all: 'Recolher todas as secções de conversas',
    perm_sessions_read_reason:
      'Listar conversas que pode abrir para as ordenar e agrupar.',
    perm_sessions_write_reason:
      'Arquivar, restaurar ou marcar conversas selecionadas onde tem permissão.',
    perm_profile_read_reason:
      'Associar a ordem guardada, os grupos personalizados e as secções recolhidas ao perfil ativo.',
    'setting_sort-mode_label': 'Ordenação',
    'setting_sort-mode_manual': 'Manual',
    'setting_sort-mode_recent': 'Mais recentes',
    'setting_sort-mode_waiting': 'Em espera há mais tempo',
    'setting_sort-mode_created': 'Data de criação',
    'setting_group-by_label': 'Agrupar por',
    'setting_group-by_none': 'Nenhum',
    'setting_group-by_status': 'Estado',
    'setting_group-by_type': 'Tipo',
    'setting_group-by_custom': 'Grupos personalizados',
    'setting_confirm-bulk_label': 'Perguntar antes de executar ações em lote',
    ui_result_partial:
      '{{done}} concluídas, {{refused}} recusadas, {{unchanged}} sem alterações',
    ui_ungrouped: 'Sem grupo',
    ui_empty: 'Sem conversas nesta secção',
    error_no_permission: 'Não pode modificar esta conversa.',
    error_order_not_saved: 'Não foi possível guardar a ordem das conversas.',
    diag_missing_sessions_read:
      'Grupos de Conversas precisa de sessions.read para listar conversas.',
    diag_missing_sessions_write:
      'As ações em lote não estão disponíveis porque sessions.write foi revogada.',
  },
  extConversationTitles: {
    card_name: 'Títulos que acompanham a conversa',
    card_summary:
      'Atualize títulos automáticos quando o assunto muda, preservando os títulos manuais.',
    card_description:
      'Quando o assunto de uma conversa muda, o respetivo título automático é atualizado a partir dos seus prompts utilizando model.call e sessions.rename. Um título adequado é mantido palavra por palavra e um título editado manualmente nunca é substituído.',
    help_overview:
      'Desativar a extensão mantém intactos todos os títulos atuais e deixa ativa a atribuição integrada baseada na primeira mensagem. Utilize "Manter este título" para bloquear qualquer título contra atualizações automáticas.',
    listing_first_run: 'Atualizar título da conversa agora',
    command_refresh_title: 'Atualizar título agora',
    keyword_title: 'título',
    keyword_rename: 'mudar nome',
    action_pin_title: 'Manter este título',
    panel_settings: 'Títulos que acompanham a conversa',
    perm_sessions_read_reason:
      'Ler as suas mensagens de prompt para decidir se o título deve ser atualizado.',
    perm_sessions_write_reason:
      'Mudar o nome das conversas cujo título foi gerado automaticamente.',
    perm_model_call_reason:
      'Pedir a um modelo rápido um título conciso quando o assunto muda.',
    'setting_target-words_label': 'Comprimento pretendido do título (palavras)',
    'setting_target-words_help':
      'Número pretendido de palavras para títulos não-CJK, de 1 a 20.',
    'setting_target-cjk-characters_label':
      'Comprimento pretendido do título (caracteres CJK)',
    'setting_target-cjk-characters_help':
      'Número pretendido de caracteres para títulos CJK, de 2 a 40.',
    'setting_max-input-bytes_label': 'Entrada máxima de prompts (bytes)',
    'setting_max-input-bytes_help':
      'Conversas que excedam este limite de bytes JSON são ignoradas sem truncagem.',
    'setting_max-output-tokens_label': 'Máximo de tokens de saída',
    'setting_max-output-tokens_help':
      'Limite de tokens para a resposta do modelo de títulos, de 8 a 128.',
    'setting_timeout-ms_label': 'Tempo limite do modelo (ms)',
    'setting_timeout-ms_help':
      'Tempo máximo de espera por uma chamada de geração de título, de 1000 a 60000 ms.',
    setting_scope_label: 'Onde os títulos são atualizados',
    setting_scope_help:
      'Escolha apenas conversas clássicas ou tanto conversas clássicas como sessões de agentes.',
    setting_scope_classic: 'Apenas conversas clássicas de IA',
    setting_scope_all: 'Conversas clássicas de IA e sessões de agentes',
    'setting_min-prompts-before-retitle_label':
      'Mínimo de prompts antes da atualização automática',
    'setting_min-prompts-before-retitle_help':
      'Número de prompts do utilizador necessários antes de executar verificações automáticas de mudança de assunto.',
    ui_pinned_badge: 'Título fixado (manual)',
    ui_generated_badge: 'Título automático',
    ui_title_updated: 'Título atualizado para "{{title}}"',
    ui_title_unchanged: 'O título atual ainda corresponde ao assunto.',
    ui_title_pinned_toast: 'Título bloqueado contra atualizações automáticas.',
    ui_diag_ok:
      'Os títulos que acompanham a conversa estão a funcionar corretamente.',
    error_title_pinned:
      'Este título foi editado manualmente e nunca é substituído automaticamente.',
    error_input_too_large:
      'Os prompts excedem o limite de bytes. O título manteve-se inalterado.',
    error_not_admitted:
      'Os títulos automáticos estão em pausa: quota de utilização de IA atingida.',
    error_empty_title: 'O modelo devolveu um título vazio ou inválido.',
    error_permission_denied:
      'Faltam permissões obrigatórias (sessions.read, sessions.write, model.call).',
    error_invalid_settings:
      'As definições de geração de títulos estão fora dos limites permitidos.',
  },
  extDeepseekChatImport: {
    card_name: 'Importação de conversas DeepSeek',
    card_summary:
      'Carregue um ficheiro ZIP de exportação do DeepSeek para um espaço de trabalho à sua escolha.',
    card_description:
      'Importe as conversas que exportou do site do DeepSeek. Cada conversa torna-se uma conversa do Rox com o título original, perguntas, raciocínio, ligações e respostas. Importar novamente o mesmo arquivo não cria duplicados.',
    help_overview: 'Desativar a extensão mantém as conversas importadas.',
    listing_first_run: 'Importar conversas do DeepSeek',
    command_open_import: 'Importar conversas do DeepSeek',
    panel_import_title: 'Importar conversas do DeepSeek',
    page_settings_title: 'Importação de conversas DeepSeek',
    tool_import_status_title: 'Estado da importação DeepSeek',
    perm_files_read_reason: 'Ler o ficheiro ZIP de exportação que escolher.',
    perm_documents_write_reason:
      'Criar uma conversa para cada conversa importada no espaço de trabalho que escolher.',
    setting_max_sessions_label: 'Máximo de conversas por importação',
    setting_max_upload_bytes_label: 'Tamanho máximo do arquivo (bytes)',
    setting_max_entry_bytes_label: 'Tamanho máximo por entrada (bytes)',
    setting_max_zip_entries_label: 'Máximo de entradas no ZIP',
    setting_max_title_chars_label: 'Comprimento máximo do título da conversa',
    dialog_file: 'Ficheiro de exportação',
    dialog_target: 'Espaço de trabalho',
    dialog_import: 'Importar',
    dialog_progress: 'A importar {{done}}/{{total}}',
    dialog_result:
      'Importadas {{imported}}. Já importadas: {{existing}}. Ignoradas: {{skipped}}.',
    error_too_large: 'O arquivo excede o limite de tamanho.',
    error_unsafe_path:
      'O arquivo contém um caminho de ficheiro fora do arquivo. Nada foi importado.',
    error_unreadable_archive: 'O ficheiro não é um arquivo ZIP legível.',
    error_missing_manifest: 'O arquivo não contém manifest.json.',
    error_missing_index: 'O arquivo não contém chat_session_index.json.',
    error_unsupported_version: 'Esta versão de exportação não é suportada.',
    error_no_conversations: 'A exportação não lista nenhuma conversa.',
    error_target_not_found: 'O espaço de trabalho escolhido já não existe.',
    error_busy: 'Já existe outra importação em curso.',
    error_cancelled: 'A importação foi cancelada.',
  },
  extExternalTaskboard: {
    card_name: 'Quadro de tarefas externo',
    card_summary:
      'Issues de GitHub, GitLab, Gitea, Linear e Jira de um projeto em vista de lista e quadro kanban.',
    card_description:
      'Associe um sistema externo de seguimento a um projeto e visualize as respetivas issues em lista ou quadro kanban com paginação, cache e estado de sincronização. Mudar a conta ligada limpa imediatamente todos os registos antigos em cache. Apenas de leitura na v0.1.',
    help_overview:
      'Esta versão lê issues externas sem as modificar. Mudar de conta elimina os dados em cache da conta anterior.',
    listing_first_run: 'Abrir quadro de tarefas externo',
    panel_board: 'Tarefas externas',
    panel_settings: 'Quadro de tarefas externo',
    action_link_source: 'Associar sistema externo',
    command_refresh: 'Atualizar quadro de tarefas externo',
    keyword_taskboard: 'quadro de tarefas',
    keyword_kanban: 'kanban',
    tool_list_title: 'Listar issues em cache do sistema externo',
    adapter_source_title: 'Adaptador HTTP de sistema externo',
    perm_tasks_read_reason:
      'Ler metadados de tarefas do projeto para associar um sistema externo.',
    perm_sessions_read_reason:
      'Fornecer tarefas externas em cache às sessões de agentes no projeto.',
    perm_connections_use_reason:
      'Ler issues externas através da ligação ao sistema selecionada pelo utilizador.',
    perm_network_connect_reason:
      'Chamar APIs oficiais dos anfitriões autorizados (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Sistema de seguimento',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'Repositório GitHub (owner/repo)',
    'setting_gitlab-project_label': 'Projeto GitLab (host/group/project)',
    'setting_gitea-repo_label': 'Repositório Gitea (host/owner/repo)',
    'setting_linear-team-key_label': 'Chave da equipa Linear',
    'setting_jira-base-url_label':
      'URL do site Jira (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Chave do projeto Jira',
    'setting_default-layout_label': 'Disposição predefinida',
    layout_list: 'Lista',
    layout_board: 'Quadro kanban',
    'setting_cache-ttl-minutes_label': 'TTL da cache (minutos)',
    'setting_max-pages-per-sync_label': 'Máximo de páginas por sincronização',
    category_backlog: 'Backlog',
    category_todo: 'Por fazer',
    category_in_progress: 'Em curso',
    category_in_review: 'Em revisão',
    category_done: 'Concluído',
    status_idle: 'Inativo',
    status_syncing: 'A sincronizar página {{page}}',
    status_ok: 'Sincronizado ({{count}} issues, {{pages}} páginas)',
    status_partial: 'Sincronizado parcialmente ({{count}} issues)',
    status_stale: 'A mostrar dados em cache (desatualizados)',
    status_error: 'A sincronização falhou',
    error_AUTH_REQUIRED: 'Ligue novamente a conta do sistema de seguimento.',
    error_HOST_NOT_GRANTED: 'O acesso a este anfitrião não está concedido.',
    error_RATE_LIMITED:
      'Limite de pedidos do sistema atingido. Tente novamente dentro de {{seconds}} s.',
    error_PAGINATION_LOOP:
      'O sistema repetiu um cursor de paginação. O carregamento foi interrompido.',
    error_JIRA_URL_INVALID:
      'O URL do Jira tem de ser um endereço HTTPS atlassian.net.',
    error_permission_denied:
      'A extensão não tem permissão para aceder às tarefas.',
    ui_empty: 'Ainda não há issues externas em cache.',
  },
  extGitWorktrees: {
    card_name: 'Git worktrees',
    card_summary: 'Crie e mude entre Git worktrees a partir de uma sessão.',
    card_description:
      'Peça trabalho num novo branch. O agente cria uma Git worktree separada, continua aí e pode regressar ao checkout de origem. O seu checkout atual mantém-se intacto.',
    help_overview:
      'Desativar a extensão remove as ferramentas. As worktrees e os branches existentes mantêm-se.',
    panel_settings: 'Definições de Git worktrees',
    adapter_worktree: 'Adaptador partilhado de execução de Git worktree',
    tool_enter_title: 'Entrar na Git worktree',
    tool_exit_title: 'Sair da Git worktree',
    card_worktree_result: 'Estado da Git worktree',
    badge_worktree_created: 'Worktree criada',
    badge_worktree_entered: 'Na worktree',
    label_path: 'Caminho',
    label_branch: 'Branch',
    label_base_commit: 'Commit base',
    perm_sessions_read_reason:
      'Ler a raiz do repositório da sessão e o estado da worktree.',
    perm_sessions_write_reason: 'Mover esta sessão para a worktree e de volta.',
    perm_process_launch_reason:
      'Executa o Git na sua máquina para criar e listar worktrees.',
    perm_files_write_reason:
      'Escreve o novo checkout em .agents/worktrees no repositório.',
    setting_directory_label: 'Pasta de worktrees dentro do repositório',
    'setting_name-prefix_label': 'Prefixo para nomes gerados',
    'setting_retain-on-archive_label':
      'Manter worktrees quando uma sessão é arquivada',
    'setting_timeout-ms_label': 'Tempo limite de comando Git (ms)',
    'setting_max-output-bytes_label': 'Saída máxima do Git (bytes)',
    error_already_exists:
      'Já existe um branch ou pasta com este nome. Escolha outro nome ou entre na worktree existente.',
    error_not_found:
      'Não existe nenhuma worktree com este nome neste repositório.',
    error_not_entered: 'Esta sessão não está dentro de uma worktree.',
    error_invalid_argument:
      'O nome da worktree ou a revisão inicial não é válido.',
    error_command_failed:
      'O Git devolveu um erro. O branch e a pasta criados até agora foram mantidos.',
    error_timeout:
      'O Git não terminou a tempo. Verifique o repositório antes de tentar novamente.',
    error_executor_unavailable:
      'Esta sessão não tem nenhuma máquina ligada. Emparelhe uma máquina nas Definições para utilizar worktrees.',
  },
  extGithubAgent: {
    card_name: 'GitHub para Agentes',
    card_summary:
      'Ligue repositórios permitidos, escolha uma issue ou pull request e entregue o respetivo contexto a um agente.',
    card_description:
      'Mostra issues e pull requests dos repositórios que permitir. Escolha um no compositor ou anexe um fragmento de diff selecionado a uma sessão de agente. Revogar um repositório remove-o imediatamente da pesquisa e da cache.',
    help_overview:
      'Permita pelo menos um repositório nas definições. As issues e os pull requests em cache sincronizam a cada 15 minutos e mantêm-se restritos à lista permitida.',
    listing_first_run: 'Abrir itens do GitHub',
    panel_items: 'GitHub',
    panel_settings: 'GitHub para Agentes',
    action_attach_selection: 'Anexar fragmento de diff',
    command_pick_item: 'Escolher issue ou pull request do GitHub',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Listar issues e pull requests do GitHub',
    tool_get_item_title: 'Abrir issue ou pull request do GitHub',
    tool_send_diff_title: 'Enviar fragmento de diff para o agente',
    perm_sessions_read_reason:
      'Ler a sessão de agente ativa para associar issues e pull requests.',
    perm_sessions_start_reason:
      'Iniciar uma execução de agente com a issue, o pull request ou o fragmento de diff selecionado.',
    perm_connections_use_reason:
      'Ler issues e pull requests através da sua conta GitHub associada.',
    perm_network_connect_reason:
      'Chamar a API REST do GitHub em api.github.com.',
    'setting_allowed-repos_label': 'Repositórios permitidos',
    'setting_allowed-repos_help':
      'Lista explícita de entradas owner/repo. Uma lista vazia não sincroniza nada.',
    'setting_sync-issues_label': 'Sincronizar issues',
    'setting_sync-pull-requests_label': 'Sincronizar pull requests',
    'setting_max-diff-lines_label': 'Máximo de linhas do fragmento de diff',
    'setting_max-diff-lines_help':
      'Número máximo de linhas incluídas num fragmento de diff anexado (20 a 500).',
    ui_empty_allowlist:
      'Ainda não há repositórios permitidos. Adicione um repositório nas definições.',
    ui_empty_items:
      'Não existem issues ou pull requests em cache para os repositórios permitidos.',
    ui_revoke_repo: 'Revogar repositório',
    ui_send_to_agent: 'Enviar para o agente',
    ui_refresh: 'Atualizar',
    ui_diff_attached:
      'Anexado {{file}}:{{start}}-{{end}} de {{repo}}#{{number}}',
    error_github_not_linked:
      'Ligue primeiro a sua conta GitHub nas Definições.',
    error_repository_not_allowed:
      'Este repositório não consta da lista de permitidos.',
    error_rate_limited:
      'Limite de pedidos do GitHub atingido. A sincronização é retomada automaticamente.',
    error_permission_denied: 'A extensão não tem permissão para esta ação.',
    diag_no_repos_allowed:
      'Não existem repositórios permitidos. Adicione pelo menos uma entrada owner/repo.',
    diag_connection_missing:
      'A ligação ao GitHub ou o acesso à rede não está concedido.',
  },
  extGitlabMergeRequests: {
    card_name: 'Painel GitLab',
    card_summary:
      'Alterações e verificações de merge requests ao lado da sessão.',
    card_description:
      'Mantenha um merge request do GitLab ao lado da sua conversa. Veja o respetivo estado, tarefas da pipeline e o diff no head atual. Inicie uma sessão numa worktree separada para isolar uma tarefa.',
    help_readonly:
      'A versão 1 é só de leitura. Comente, aprove e funda no GitLab.',
    listing_first_run: 'Abrir painel de merge request do GitLab',
    panel_gitlab_mr: 'Merge request do GitLab',
    panel_settings: 'Definições do Painel GitLab',
    action_open_mr: 'Abrir merge request',
    action_start_worktree: 'Iniciar sessão em worktree',
    action_connect_gitlab: 'Ligar GitLab',
    perm_sessions_read_reason:
      'Encontra ligações de merge requests nos resultados das ferramentas desta sessão.',
    perm_network_connect_reason:
      'Lê merge requests, diffs e tarefas da pipeline dos anfitriões GitLab que indicar.',
    perm_secrets_use_reason:
      'Utiliza uma referência opaca de credencial para o início de sessão no GitLab. O token é armazenado cifrado e nunca é exposto.',
    setting_hosts_label: 'Anfitriões GitLab',
    setting_hosts_help:
      'Adicione um anfitrião autogerido por nome, por exemplo gitlab.example.com.',
    'setting_timeout-ms_label': 'Tempo limite de pedido (ms)',
    'setting_max-output-bytes_label': 'Tamanho máximo da resposta (bytes)',
    'setting_status-batch-size_label': 'Tamanho do lote de consulta de estado',
    'setting_max-concurrent-requests_label': 'Máximo de pedidos simultâneos',
    label_ci_checks: 'Verificações de CI',
    label_changed_files: 'Ficheiros alterados',
    state_no_mr_linked:
      'Ainda não existe nenhum merge request do GitLab associado a esta sessão.',
    error_unauthenticated:
      'O GitLab rejeitou o início de sessão para {{host}}. Ligue o GitLab novamente.',
    error_unavailable: 'O GitLab em {{host}} não respondeu.',
    error_worktree_unavailable:
      'O fornecedor de worktrees está indisponível. Ative Git worktrees ou tente novamente.',
    error_not_found:
      'Este merge request não existe ou a sua conta não consegue vê-lo.',
    error_stale:
      'O merge request foi alterado. Atualize para carregar o novo head.',
    error_too_large:
      'Este diff é demasiado grande para mostrar aqui. Abra-o no GitLab.',
    error_host_not_configured:
      '{{host}} não consta da lista de anfitriões GitLab. Adicione-o nas definições da extensão.',
    error_host_conflict: '{{host}} já é servido pela integração do GitHub.',
  },
  extImBots: {
    card_name: 'Bots de Feishu/Lark e QQ',
    card_summary:
      'Ligue bots de mensagens a agentes do Rox. Cada conversa recebe a sua própria sessão.',
    card_description:
      'Crie qualquer número de bots de Feishu, Lark e QQ. Cada bot tem a sua própria referência opaca de segredo, a sua regra de acesso e o seu agente. Cada conversa de cada bot tem um histórico separado e uma entrega repetida nunca produz uma segunda resposta.',
    tool_im_reply_title: 'Enviar resposta do bot',
    adapter_platform_title: 'Adaptador de plataforma de bots de mensagens',
    perm_external_connect_reason:
      'Manter uma ligação à plataforma de mensagens para cada bot.',
    perm_secret_store_reason:
      'Aplicar o segredo de cada bot através de uma referência opaca sem ler o respetivo valor.',
    perm_sessions_read_reason:
      'Inspecionar sessões associadas a cada conversa do bot.',
    perm_sessions_start_reason:
      'Permitir que o agente escolhido trate as mensagens recebidas para cada bot.',
    setting_dedup_hours_label: 'Retenção de desduplicação de eventos (horas)',
    setting_live_channels_label: 'Ativar canais ativos de Feishu/Lark e QQ',
    page_title: 'Bots',
    action_add: 'Adicionar bot',
    action_check: 'Verificar configuração',
    action_remove: 'Remover bot',
    field_platform: 'Plataforma',
    field_app_id: 'ID da aplicação',
    field_secret: 'Segredo da aplicação',
    field_access: 'Quem pode falar com o bot',
    field_access_owner: 'Apenas eu',
    field_access_everyone: 'Qualquer pessoa que consiga alcançá-lo',
    field_agent: 'Agente',
    state_running: 'Ligado',
    state_stopped: 'Parado',
    state_failed: 'A ligação falhou',
    state_simulator: 'Simulador local',
    error_conflict: 'Já existe um bot com este ID de aplicação.',
    error_configuration: 'As definições do bot estão incompletas.',
    error_unavailable: 'Esta plataforma não está disponível.',
    error_live_disabled:
      'Os canais ativos estão desativados. Apenas funcionam simuladores locais.',
    error_uncertain:
      'A resposta pode não ter sido entregue. Verifique a conversa antes de enviar novamente.',
    error_permission: 'O envio está desativado para este bot.',
    help_sessions:
      'Cada conversa de cada bot tem a sua própria sessão. Envie /new na conversa para recomeçar.',
  },
  extInteractiveAnswers: {
    card_name: 'Respostas interativas',
    card_summary:
      'Gráficos e perguntas com opções dentro das respostas dos agentes.',
    card_description:
      'Os agentes respondem com um gráfico ou uma pergunta com opções, apresentados numa vista validada. A sua escolha é devolvida ao agente uma única vez. Cada cartão tem uma versão de texto, mesmo quando esta extensão está desativada.',
    help_text_version:
      'Abra a versão de texto por baixo de um cartão para ler o mesmo conteúdo sem o cartão.',
    tool_present_title: 'Mostrar uma resposta interativa',
    perm_sessions_read_reason: 'Ler a sessão do agente que contém o cartão.',
    perm_sessions_write_reason:
      'Enviar a resposta escolhida de volta ao agente.',
    'setting_allow-charts_label': 'Permitir gráficos',
    'setting_allow-charts_help':
      'Quando está desativado, os agentes respondem com texto e tabelas em vez de gráficos.',
    'setting_allow-choices_label': 'Permitir perguntas com opções',
    'setting_allow-choices_help':
      'Quando está desativado, os agentes perguntam por texto e responde na sua mensagem.',
    error_invalid_input:
      'Este cartão foi rejeitado: o respetivo conteúdo não é válido.',
    error_policy_denied:
      'Este tipo de cartão está desativado nas definições da extensão.',
    error_too_late: 'O agente já não está a aguardar esta resposta.',
    error_permission_revoked:
      'Não é possível enviar respostas: a extensão perdeu a permissão para escrever em sessões.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'Encontre issues do Linear por chave e abra-as como cartões.',
    card_description:
      'Utiliza a sua conta Linear através do servidor MCP oficial do Linear. Peça uma issue pela respetiva chave e obtenha um cartão com o título, o estado e o responsável. Apenas de leitura nesta versão.',
    help_overview:
      'Desativar a extensão mantém a sua ligação ao Linear. Desligue-a em Definições → Integrações.',
    listing_first_run: 'Abrir uma issue do Linear',
    tool_find_issue_title: 'Encontrar issue do Linear por chave',
    page_settings_title: 'Linear',
    action_open_issue: 'Abrir issue do Linear',
    action_open_in_linear: 'Abrir no Linear',
    perm_connections_use_reason:
      'Chamar o Linear através da ligação MCP oficial que autorizou.',
    perm_sessions_read_reason:
      'Descartar o estado de issues em cache quando uma sessão é fechada ou atualizada.',
    perm_network_connect_reason:
      'Aceder ao endpoint MCP alojado do Linear em mcp.linear.app.',
    setting_issue_card_fields_label: 'Campos no cartão da issue',
    setting_issue_card_fields_help:
      'Lista de campos a mostrar, separados por vírgulas: state, assignee, priority, labels.',
    field_state: 'Estado',
    field_assignee: 'Responsável',
    field_priority: 'Prioridade',
    status_connected: 'Ligado',
    error_not_connected:
      'O Linear não está ligado. Ligue-o em Definições → Integrações.',
    error_consent_revoked:
      'O acesso ao Linear foi revogado para esta extensão.',
    error_issue_not_found:
      'Nenhuma issue com esta chave está visível para a sua conta.',
    error_invalid_key: 'Introduza uma chave como ENG-123.',
    error_admin_approval_required:
      'O seu espaço de trabalho do Linear requer aprovação de um administrador para esta aplicação.',
    error_upstream_unavailable:
      'O servidor MCP do Linear está atualmente indisponível.',
  },
  extMachineFiles: {
    card_name: 'Ficheiros da máquina',
    card_summary:
      'Explore, carregue e mude o nome de ficheiros num diretório que autorizar numa máquina.',
    card_description:
      'Trabalhe com ficheiros num computador Rox ou numa máquina emparelhada dentro de um diretório autorizado por si. Carregue ficheiros em blocos retomáveis, mude-lhes o nome, abra-os e passe um ficheiro ao agente de uma sessão.',
    help_grant:
      'Escolha um diretório. A extensão não pode ler nem alterar nada fora dele.',
    listing_first_run: 'Abrir Ficheiros da máquina',
    panel_machine_files: 'Ficheiros da máquina',
    panel_session_files: 'Ficheiros da sessão',
    panel_settings: 'Definições de Ficheiros da máquina',
    action_open: 'Abrir ficheiro',
    action_rename: 'Mudar o nome',
    action_send_to_agent: 'Enviar para o agente',
    action_upload: 'Carregar',
    command_open: 'Abrir Ficheiros da máquina',
    adapter_files: 'Adaptador de execução de Ficheiros da máquina',
    perm_sessions_read_reason:
      'Verificar que sessão recebe um anexo de ficheiro.',
    perm_sessions_write_reason:
      'Anexar um ficheiro selecionado ao prompt de uma sessão que pode editar.',
    perm_files_read_reason:
      'Listar o diretório autorizado e abrir os ficheiros selecionados.',
    perm_files_write_reason:
      'Carregar ficheiros, mudar o nome de entradas e criar pastas no diretório autorizado.',
    'setting_show-hidden_label': 'Mostrar ficheiros ocultos',
    'setting_chunk-size-bytes_label': 'Tamanho do bloco de carregamento',
    'setting_start-in-session-workspace_label':
      'Abrir o separador da sessão no espaço de trabalho da sessão',
    state_empty_directory: 'Este diretório está vazio.',
    toast_renamed: 'Nome do ficheiro alterado.',
    toast_attached_to_agent: 'Ficheiro anexado à sessão do agente.',
    error_path_escape: 'Este caminho encontra-se fora do diretório autorizado.',
    error_grant_revoked: 'O acesso a este diretório foi revogado.',
    error_name_exists: 'Já existe uma entrada com este nome.',
    error_invalid_name: 'Este nome não é permitido.',
    error_machine_offline: 'A máquina está offline.',
    error_permission_denied: 'É necessária permissão para executar esta ação.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary:
      'Anexe páginas do Notion e leia os respetivos blocos na conversa.',
    card_description:
      'Utiliza a sua conta Notion através do servidor MCP oficial do Notion. Anexe uma página e faça perguntas sobre os respetivos blocos. O Rox lê apenas as páginas que anexou e não armazena qualquer conteúdo de página.',
    help_overview:
      'Para copiar páginas do Notion para documentos do Rox, utilize Importar em Definições → Integrações.',
    listing_first_run: 'Anexar uma página do Notion',
    action_attach_page: 'Anexar página do Notion',
    action_open_in_notion: 'Abrir no Notion',
    action_remove: 'Remover',
    tool_read_block_title: 'Ler bloco do Notion',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Páginas anexadas',
    ui_no_attached_pages: 'Ainda não há páginas do Notion anexadas.',
    perm_connections_use_reason:
      'Chamar o Notion através da ligação MCP oficial que autorizou.',
    perm_sessions_read_reason:
      'Descartar referências de sessão em cache quando uma sessão é fechada.',
    perm_network_connect_reason:
      'Aceder ao endpoint MCP alojado do Notion em mcp.notion.com.',
    setting_max_block_bytes_label: 'Tamanho máximo do bloco (bytes)',
    setting_max_block_bytes_help:
      'Limite máximo de texto devolvido numa única leitura de bloco (1024 a 65536).',
    error_not_connected:
      'O Notion não está ligado. Ligue-o em Definições → Integrações.',
    error_consent_revoked:
      'O acesso ao Notion foi revogado para esta extensão.',
    error_page_not_found:
      'Esta página não foi encontrada ou não está partilhada com a sua ligação.',
    error_page_not_attached: 'Anexe a página antes de a ler.',
    error_block_too_large: 'Este bloco excede o limite permitido.',
    error_upstream_unavailable:
      'O servidor MCP do Notion está atualmente indisponível.',
  },
  extOfficeReadonly: {
    card_name: 'Documentos Office (só de leitura)',
    card_summary:
      'Pré-visualize ficheiros DOCX, XLSX e PPTX sem modificar o ficheiro de origem.',
    card_description:
      'Adiciona um visualizador só de leitura para documentos Word (DOCX), Excel (XLSX) e PowerPoint (PPTX) com a edição desativada e sem sessão de sincronização. Os ficheiros de origem permanecem rigorosamente inalterados. As plataformas não suportadas abrem um PDF ou alternativa de transferência.',
    help_overview:
      'O modo só de leitura nunca escreve no ficheiro de origem nem inicia uma sessão de edição colaborativa.',
    listing_first_run: 'Pré-visualizar um ficheiro Office local só de leitura',
    action_open: 'Abrir só de leitura',
    panel_viewer: 'Visualizador Office só de leitura',
    command_open_file: 'Ver um ficheiro Office deste computador',
    panel_settings: 'Documentos Office',
    tool_inspect_title: 'Inspecionar ficheiro Office só de leitura',
    perm_documents_read_reason:
      'Ler os bytes do documento Office que abre para pré-visualização.',
    perm_files_read_reason:
      'Ler um ficheiro Office local escolhido pelo utilizador sem o importar nem alterar.',
    setting_default_open_label:
      'Modo predefinido de abertura de ficheiros Office',
    setting_fallback_label: 'Modo alternativo em plataformas não suportadas',
    open_ask: 'Perguntar sempre',
    open_readonly: 'Pré-visualização só de leitura',
    open_editor: 'Editor completo do Rox',
    fallback_pdf: 'Mostrar alternativa em PDF',
    fallback_download: 'Oferecer transferência do ficheiro',
    badge_readonly: 'Só de leitura',
    ui_fallback_banner: 'A mostrar modo alternativo ({{mode}}): {{reason}}',
    ui_source_hash: 'SHA-256 de origem: {{hash}}',
    ui_no_document:
      'Selecione um ficheiro DOCX, XLSX ou PPTX para pré-visualizar só de leitura.',
    error_unsupported_platform:
      'Esta plataforma não consegue executar o visualizador Office nativo. O modo alternativo está ativo.',
    error_unsupported_format:
      'Apenas são suportados ficheiros DOCX, XLSX e PPTX.',
    error_render_failed:
      'O visualizador não conseguiu processar este documento. O modo alternativo está ativo.',
    error_permission: 'O acesso de leitura a este ficheiro não está concedido.',
    diag_no_read_permission:
      'Nem documents.read nem files.read estão concedidas.',
  },
  extProjectMemory: {
    card_name: 'Memória do Projeto',
    card_summary:
      'Guarde conhecimento de longo prazo do projeto com a respetiva origem, partilhado por todos os agentes do projeto.',
    card_description:
      'Os agentes guardam factos, decisões e procedimentos na memória do projeto atual. Cada registo conserva a respetiva origem e o autor. Qualquer agente do mesmo projeto pode consultá-lo; os projetos vizinhos nunca o veem. Os registos eliminados ficam excluídos de todas as consultas futuras.',
    help_overview:
      'Peça a um agente para memorizar um facto ou utilize Memorizar no projeto numa mensagem. A memória é rigorosamente isolada por projeto.',
    listing_first_run: 'Abrir memória do projeto',
    panel_memory: 'Memória do projeto',
    panel_settings: 'Memória do Projeto',
    action_remember: 'Memorizar no projeto',
    tool_search_title: 'Pesquisar na memória do projeto',
    tool_add_title: 'Guardar na memória do projeto',
    tool_get_title: 'Ler registo da memória do projeto',
    tool_forget_title: 'Eliminar registo da memória do projeto',
    perm_sessions_read_reason:
      'Determinar o projeto da sessão atual e anexar o catálogo de memória do projeto.',
    perm_documents_read_reason:
      'Ler metadados do projeto para apresentar a memória dentro de um projeto.',
    perm_messages_read_reason:
      'Registar a referência da mensagem selecionada como proveniência do registo.',
    'setting_inject-catalog_label':
      'Adicionar um resumo da memória às instruções do agente',
    'setting_catalog-max-chars_label':
      'Limite de tamanho do resumo do catálogo (caracteres)',
    'setting_catalog-max-chars_help':
      'Número máximo de caracteres injetados nas instruções do agente (500 a 3900).',
    'setting_agents-may-write_label': 'Os agentes podem guardar registos',
    'setting_max-results_label': 'Limite predefinido de resultados de pesquisa',
    'setting_max-results_help':
      'Número máximo de registos devolvidos por pesquisa por predefinição (5 a 100).',
    kind_fact: 'Facto',
    kind_preference: 'Preferência',
    kind_decision: 'Decisão',
    kind_procedure: 'Procedimento',
    kind_episode: 'Episódio',
    kind_reference: 'Referência',
    ui_empty: 'Ainda não existem registos na memória do projeto.',
    ui_open_project_first: 'Abra um projeto para ver a respetiva memória.',
    ui_delete_record: 'Eliminar registo',
    ui_source_label: 'Origem: {{source}}',
    error_project_context_required:
      'Abra um projeto para utilizar a memória do projeto.',
    error_name_exists: 'Já existe um registo com este nome no projeto.',
    error_not_found_in_scope:
      'O registo de memória não foi encontrado neste projeto.',
    error_secret_detected: 'O texto parece um segredo. Nada foi guardado.',
    error_unsafe_content:
      'O texto parece uma injeção de prompt. Nada foi guardado.',
    error_version_conflict:
      'O registo foi alterado em simultâneo. Leia-o novamente e volte a tentar.',
    error_permission_denied: 'A extensão não tem permissão para esta ação.',
  },
  extProviderLimits: {
    card_name: 'Limites de fornecedores',
    card_summary: 'Quota restante, origem e hora de reposição por fornecedor.',
    card_description:
      'Apresenta a quota de cada fornecedor ligado lado a lado numa faixa compacta com a percentagem restante, a origem da leitura e a hora de reposição. Quando um fornecedor não tem leitura, mostra um valor desconhecido e a última atualização em vez de inventar zero.',
    help_overview:
      'Um fornecedor mostra Desconhecido até receber uma leitura. As credenciais da API são referenciadas apenas através de uma referência opaca de segredo do anfitrião.',
    listing_first_run: 'Abrir faixa de limites de fornecedores',
    panel_limits: 'Limites de fornecedores',
    panel_settings: 'Limites de fornecedores',
    command_refresh: 'Atualizar limites de fornecedores',
    perm_connections_use_reason:
      'Listar fornecedores ligados e ler os respetivos instantâneos de quota.',
    perm_network_connect_reason:
      'Ler o saldo da conta DeepSeek a partir de api.deepseek.com.',
    perm_secrets_use_reason:
      'Autorizar o pedido de saldo com uma referência opaca de segredo aplicada pelo anfitrião. A extensão nunca vê o segredo.',
    setting_compact_window_label: 'Janela na vista compacta',
    setting_warn_at_label: 'Limiar de aviso (%)',
    setting_deepseek_ref_label: 'Referência de segredo do DeepSeek',
    setting_deepseek_ref_help:
      'ID de referência opaca de segredo gerido pelo Rox; chaves em texto simples são rejeitadas.',
    setting_deepseek_budget_label:
      'Orçamento de carregamento do DeepSeek (USD)',
    window_weekly: 'Semanal',
    window_five_hour: 'Cinco horas',
    value_unknown: 'Desconhecido',
    value_left: '{{percent}}% restante',
    value_resets: 'Repõe {{time}}',
    value_last_update: 'Última atualização: {{time}}',
    value_never: 'nunca',
    value_source: 'Origem: {{source}}',
    level_normal: 'Normal',
    level_warn: 'Aviso',
    level_critical: 'Crítico',
    level_unknown: 'Desconhecido',
    error_key_rejected: 'O fornecedor rejeitou a credencial.',
    error_no_permission:
      'O acesso à rede ou ao segredo para este fornecedor não está concedido.',
    error_unreachable:
      'O fornecedor não respondeu. A mostrar a última leitura conhecida.',
    diag_no_permissions:
      'Não estão concedidas permissões de leitura de fornecedores.',
    diag_raw_secret_rejected:
      'A referência configurada parece uma chave de API em texto simples em vez de uma referência opaca ao segredo.',
    ui_refresh_done: 'Limites de fornecedores atualizados',
    ui_no_providers: 'Nenhum fornecedor ligado configurado',
  },
  extRalphLoops: {
    card_name: 'Ciclos Ralph',
    card_summary: 'Um novo subagente para cada iteração.',
    card_description:
      'Peça um ciclo Ralph com um objetivo. O Rox inicia um novo agente para cada ronda apenas com o objetivo e o relatório delimitado anterior. O ciclo termina com a conclusão, um bloqueio, o limite de rondas ou uma paragem antecipada.',
    help_overview:
      'A conclusão baseia-se no relatório do agente de trabalho. Cada ronda inicia uma sessão de agente isolada e conta para o orçamento global de rondas.',
    listing_task: 'Executar iterações Ralph com agentes novos',
    listing_example:
      'Execute duas passagens explícitas com sessões de subagente distintas, aplicação de orçamento global e paragem antecipada.',
    listing_cap_fresh_agent: 'Nova sessão de subagente isolada em cada ronda',
    listing_cap_budget:
      'Limite global de rondas e relatórios de passagem delimitados',
    listing_cap_stop:
      'A paragem antecipada interrompe a ronda ativa e impede novas passagens',
    listing_first_run: 'Parar ciclo Ralph ativo',
    kw_ralph: 'ralph',
    kw_loop: 'ciclo',
    kw_iteration: 'iteração',
    kw_stop: 'parar',
    tool_ralph_title: 'Executar ciclo Ralph',
    tool_ralph_report_title: 'Submeter relatório de ronda Ralph',
    command_stop_ralph: 'Parar ciclo Ralph',
    panel_settings: 'Ciclos Ralph',
    perm_sessions_read_reason:
      'Ler informações da sessão de origem e relatórios de ronda.',
    perm_sessions_start_reason:
      'Iniciar uma nova sessão de agente por ronda até ao limite configurado.',
    perm_sessions_write_reason:
      'Parar sessões de ronda ativas iniciadas por este ciclo.',
    perm_agents_delegate_reason:
      'Delegar rondas de iteração isoladas a partir da sessão atual.',
    'setting_max-rounds_label': 'Limite de rondas',
    'setting_max-rounds_help':
      'Número predefinido de rondas e teto máximo que qualquer pedido individual pode solicitar (1-256).',
    'setting_max-handoff-chars_label':
      'Comprimento máximo do relatório de passagem (caracteres)',
    'setting_max-handoff-chars_help':
      'Maior relatório estruturado passado entre rondas consecutivas.',
    'setting_max-result-chars_label':
      'Comprimento máximo do resultado final (caracteres)',
    'setting_max-result-chars_help':
      'Limite máximo do resultado final serializado do Ralph.',
    'setting_agent-id_label': 'Agente da ronda',
    'setting_agent-id_help':
      'Deixe vazio para utilizar o agente da sessão de origem.',
    ui_status_running: 'Em execução (ronda {{rounds}})',
    ui_status_complete: 'Concluído (rondas: {{rounds}})',
    ui_status_blocked: 'Bloqueado (rondas: {{rounds}})',
    'ui_status_budget-limited': 'Limite de rondas atingido: {{rounds}}',
    ui_status_aborted: 'Parado na ronda {{rounds}}',
    'ui_status_round-failed': 'A ronda {{rounds}} falhou sem relatório',
    ui_agents_started: 'Novas sessões iniciadas: {{count}}',
    ui_stop: 'Parar',
    ui_stop_requested: 'Paragem pedida para o ciclo Ralph ativo.',
    ui_no_active_run: 'Não existe nenhum ciclo Ralph ativo para parar.',
    aria_ralph_card: 'Estado de execução do ciclo Ralph',
    aria_stop_ralph: 'Parar este ciclo Ralph',
    aria_settings_page: 'Definições de Ciclos Ralph',
    diag_sessions_read_missing: 'A permissão sessions.read foi revogada.',
    diag_sessions_start_missing: 'A permissão sessions.start foi revogada.',
    diag_sessions_write_missing: 'A permissão sessions.write foi revogada.',
    diag_max_rounds_invalid:
      'O limite de rondas tem de ser um número inteiro entre 1 e 256.',
    error_round_failed: 'A ronda {{round}} terminou sem relatório.',
    error_invalid_result:
      'Uma ronda devolveu um relatório que não corresponde ao esquema.',
    error_args_invalid:
      'O objetivo está vazio ou o limite de rondas está fora de 1..{{max}}.',
    error_aborted: 'O ciclo Ralph foi parado.',
  },
  extReadAloud: {
    card_name: 'Ler em voz alta',
    card_summary:
      'Ouça uma única resposta do assistente e pare a reprodução em qualquer momento.',
    card_description:
      'Adiciona os controlos Ler em voz alta e Parar leitura para respostas concluídas do assistente. Apenas o texto visível da única resposta selecionada é enviado ao sintetizador — mensagens vizinhas, blocos de código, tabelas, chamadas de ferramentas, raciocínio e campos ocultos nunca são enviados.',
    help_overview:
      'As vozes do dispositivo mantêm a síntese de voz na sua máquina. As vozes na nuvem do Rox requerem permissão explícita.',
    listing_first_run: 'Parar a leitura em voz alta atual',
    action_read: 'Ler em voz alta',
    action_stop: 'Parar leitura',
    panel_settings: 'Ler em voz alta',
    tool_plan_title: 'Planear segmentos de voz para uma mensagem',
    perm_messages_read_reason:
      'Ler o texto visível da única resposta do assistente selecionada.',
    perm_connections_use_reason:
      'Sintetizar voz utilizando as vozes na nuvem do Rox quando ativado.',
    setting_synthesizer_label: 'Origem da voz',
    setting_voice_label: 'Voz',
    setting_segment_seconds_label: 'Duração pretendida do segmento (segundos)',
    synth_device: 'Este dispositivo',
    synth_cloud: 'Nuvem do Rox',
    error_permission:
      'A leitura está desativada. Permita o acesso à resposta selecionada.',
    error_unavailable:
      'Nenhuma voz de leitura está disponível neste dispositivo.',
    error_synthesis:
      'A síntese de voz falhou. Clique novamente para tentar de novo.',
    diag_missing_message_read:
      'A permissão messages.read não está concedida; a leitura em voz alta não consegue ler respostas.',
    ui_stopped: 'Leitura em voz alta parada',
    ui_started: 'A ler a resposta em voz alta',
  },
  extRussianGlossary: {
    card_name: 'Explicações em russo',
    card_summary:
      'Glossário local de russo para comandos e dicas de extensões de terceiros com comparação entre original e russo.',
    card_description:
      'Apresenta uma explicação local em russo ao lado do texto original em inglês para descrições, comandos e dicas de extensões de terceiros. Comandos, opções, caminhos e nomes de produtos permanecem inalterados. O russo integrado do Rox não depende desta extensão e nunca são enviados registos, campos, mensagens ou código para qualquer tradutor.',
    help_overview:
      'Esta extensão declara zero permissões de rede. Todas as consultas ao glossário permanecem locais no seu perfil.',
    listing_first_run: 'Abrir Glossário de russo',
    panel_glossary: 'Explicações em russo',
    panel_settings: 'Explicações em russo',
    command_lookup: 'Consultar explicação em russo',
    tool_glossary_lookup_title: 'Consultar entrada do glossário de russo',
    setting_enabled_label:
      'Mostrar explicações em russo em cartões de terceiros',
    'setting_show-original-first_label':
      'Mostrar texto original antes da redação em russo',
    setting_preserve_label: 'Nomes adicionais a manter inalterados',
    setting_preserve_help:
      'Um identificador ou nome de marca por linha (máx. 2000 caracteres).',
    ui_original_label: 'Original',
    ui_russian_label: 'Explicação em russo',
    ui_no_translation: 'Ainda sem explicação local em russo',
    ui_privacy_note:
      'Apenas glossário local: zero acesso à rede; registos, campos, mensagens e código são excluídos.',
    error_not_eligible:
      'Origem excluída: registos, campos de formulário, mensagens de conversa e código nunca são traduzidos.',
    error_fragment_lost:
      'A redação em russo omitiu um comando ou nome protegido e foi rejeitada.',
    error_entry_too_long:
      'O texto do glossário está limitado a 2400 caracteres.',
    diag_disabled_by_setting:
      'As explicações em russo estão em pausa nas definições da extensão.',
  },
  extSessionCollab: {
    card_name: 'Sessões partilhadas',
    card_summary:
      'Partilha de sessões de agentes só de leitura, com escrita limitada e criação de cópia.',
    card_description:
      'Partilhe uma sessão de agente com um colega de equipa com acesso só de leitura ou escrita limitada e controle em separado se pode criar a própria cópia. Revogar o acesso fecha o respetivo fluxo e bloqueia imediatamente uma nova entrada.',
    help_overview:
      'Abra "Colaborar" numa sessão de que é proprietário para gerir níveis de acesso, permissão de cópia e histórico de auditoria. Desativar a extensão remove os controlos de colaboração, mantendo intactas a partilha base e as cópias existentes.',
    listing_first_run: 'Criar a minha cópia de uma sessão partilhada',
    action_collaborate: 'Colaborar',
    panel_collab: 'Colaboração da sessão',
    panel_settings: 'Sessões partilhadas',
    command_fork_session: 'Criar a minha cópia (Fork da sessão)',
    keyword_fork: 'fork',
    keyword_share: 'partilhar',
    tool_collab_status_title: 'Verificar estado de colaboração',
    perm_sessions_read_reason: 'Ler a sessão e listar quem tem acesso a ela.',
    perm_sessions_write_reason:
      'Atualizar níveis de partilha, revogar acessos ou submeter prompts com escrita limitada.',
    perm_sessions_start_reason:
      'Criar a sua própria cópia de uma sessão partilhada quando o fork é permitido.',
    'setting_default-tier_label': 'Nível de acesso predefinido',
    'setting_default-tier_help':
      'Nível de acesso inicial ao partilhar uma sessão.',
    'setting_allow-fork-by-default_label':
      'Permitir criar cópia por predefinição',
    'setting_allow-fork-by-default_help':
      'Indica se as novas partilhas permitem aos colegas de equipa fazer fork do histórico concluído.',
    'setting_share-ttl-hours_label': 'Validade predefinida da partilha (horas)',
    'setting_share-ttl-hours_help':
      'Horas até uma partilha expirar automaticamente (0 significa sem validade, máx. 720).',
    'setting_max-active-shares_label': 'Máximo de partilhas ativas por sessão',
    'setting_max-active-shares_help':
      'Limite máximo de colaboradores ativos por sessão, de 1 a 100.',
    tier_view: 'Só de leitura',
    tier_write: 'Escrita limitada',
    switch_fork: 'Permitir criar uma cópia',
    action_grant: 'Partilhar acesso',
    action_fork: 'Criar a minha cópia',
    action_revoke: 'Revogar acesso',
    ui_user_placeholder: 'ID de utilizador do colaborador…',
    ui_user_aria: 'ID de utilizador do colaborador',
    ui_shares_heading: 'Colaboradores ativos',
    ui_no_shares: 'Não existem partilhas ativas para esta sessão.',
    ui_audit_heading: 'Registo de auditoria de acessos',
    ui_no_audit: 'Ainda não foram registados eventos de auditoria.',
    ui_open_session_first:
      'Abra uma sessão de agente para gerir a colaboração.',
    ui_fork_allowed_badge: 'Fork permitido',
    ui_fork_blocked_badge: 'Fork desativado',
    ui_diag_ok: 'As sessões partilhadas estão a funcionar corretamente.',
    error_write_refused: 'Esta partilha é só de leitura.',
    error_fork_refused: 'O proprietário não permitiu cópias.',
    error_revoked: 'O acesso a esta sessão foi revogado.',
    error_expired: 'Esta partilha expirou.',
    error_permission_denied:
      'Faltam permissões de sessão necessárias para a colaboração.',
    error_invalid_settings:
      'As definições de colaboração estão fora dos limites permitidos.',
  },
  extSessionEnvironment: {
    card_name: 'Ambiente da sessão',
    card_summary:
      'Execute as chamadas de ferramentas de uma sessão num anfitrião SSH na lista de permissões numa pasta escolhida.',
    card_description:
      'Adiciona um seletor de anfitrião SSH e de diretório de trabalho às sessões de agentes. Os aliases de anfitriões têm de constar explicitamente da lista de permissões e as respetivas chaves SSH têm de estar fixadas. Em caso de desligamento, as chamadas de ferramentas falham de forma limpa e nada recorre à execução local.',
    help_overview:
      'Adicione aliases de anfitriões SSH e impressões digitais SHA256 nas definições. Se a ligação SSH cair, a sessão permanece fixada a esse anfitrião e recusa a execução até voltar a ligar ou até limpar a seleção.',
    listing_first_run: 'Inspecionar painel de ambiente da sessão',
    adapter_ssh_env: 'Executor de ambiente de sessão SSH',
    action_choose_env: 'Escolher ambiente SSH',
    panel_environment: 'Ambiente da sessão',
    panel_settings: 'Anfitriões SSH',
    perm_sessions_read_reason:
      'Ler a sessão de agente ativa e a respetiva seleção de ambiente.',
    perm_sessions_write_reason:
      'Registar o anfitrião SSH e o diretório escolhidos na sessão.',
    perm_process_launch_reason:
      'Invocar o cliente OpenSSH local no computador emparelhado.',
    perm_network_connect_reason:
      'Abrir uma ligação SSH apenas para anfitriões na lista de permissões.',
    perm_files_read_reason:
      'Ler aliases de anfitriões da sua configuração SSH quando pedido.',
    setting_hosts_label: 'Aliases de anfitriões SSH permitidos',
    setting_hosts_help:
      'Aliases SSH permitidos para seleção, separados por vírgulas. Vazio significa nenhum.',
    setting_host_keys_label: 'Chaves de anfitriões SSH fixadas',
    setting_host_keys_help:
      'Entradas host=SHA256:... separadas por ponto e vírgula.',
    setting_connect_timeout_label: 'Tempo limite de ligação (ms)',
    label_local_machine: 'Máquina local',
    ui_host: 'Anfitrião: {{host}}',
    ui_cwd: 'Diretório: {{cwd}}',
    ui_status_connected: 'Ligado',
    ui_status_disconnected: 'Desligado (sem alternativa local)',
    ui_status_revoked: 'Concessão revogada',
    error_unreachable:
      'Não é possível alcançar {{host}}. Nada foi executado localmente.',
    error_host_key:
      'A chave SSH de {{host}} é desconhecida ou foi alterada. Verifique primeiro a impressão digital.',
    error_not_directory: '{{host}} não tem esse diretório.',
    error_unknown_host:
      'O anfitrião {{host}} não consta da lista de permissões.',
    diag_no_hosts: 'Ainda não há anfitriões SSH na lista de permissões.',
    diag_missing_ssh_perms:
      'As permissões de execução SSH (process.launch / network.connect) não estão concedidas.',
    ui_selected_toast: 'Ambiente da sessão atualizado',
  },
  extSessionHandoff: {
    card_name: 'Passagem de sessão',
    card_summary:
      'Passe uma parte selecionada de uma sessão para outro agente ou máquina, com ligação ao original.',
    card_description:
      'Continue o trabalho numa nova sessão noutro fornecedor ou máquina. Escolha o intervalo de turnos, reveja o que é incluído e excluído e confirme. Repetir não cria duplicados, e credenciais ou ficheiros sem autorização são sempre excluídos.',
    help_overview:
      'A pré-visualização mostra todas as credenciais excluídas e anexos inacessíveis antes de confirmar a transferência.',
    listing_first_run: 'Iniciar passagem de sessão',
    panel_handoff: 'Passar sessão',
    panel_settings: 'Passagem de sessão',
    action_handoff_up_to_here: 'Passar até aqui',
    command_start_handoff: 'Passar intervalo da sessão',
    keyword_handoff: 'passagem',
    keyword_transfer: 'transferir',
    tool_preview_title: 'Pré-visualizar passagem de sessão',
    tool_start_title: 'Iniciar passagem de sessão confirmada',
    perm_sessions_read_reason:
      'Ler o intervalo de turnos selecionado da sessão de origem para criar o documento de passagem.',
    perm_sessions_start_reason:
      'Abrir a sessão de destino no agente ou máquina escolhidos.',
    perm_files_read_reason:
      'Anexar ficheiros do intervalo selecionado que tem autorização para abrir.',
    'setting_default-target-agent_label': 'Agente de destino predefinido',
    'setting_include-tool-output_label':
      'Incluir saída de ferramentas no documento de passagem',
    'setting_max-document-chars_label':
      'Tamanho máximo do documento de passagem (caracteres)',
    'setting_require-explicit-confirmation_label':
      'Exigir confirmação explícita antes de criar a sessão de destino',
    preview_title: 'Rever a passagem',
    preview_excluded: 'Excluído',
    preview_confirm: 'Confirmar passagem',
    status_created: 'Passada',
    status_picked_up: 'Recebida',
    status_failed: 'Não recebida',
    card_from: 'Continuada a partir de {{session}}',
    card_to: 'Continuada em {{session}}',
    excluded_credential: 'Parece uma credencial',
    excluded_no_access: 'Sem acesso a este ficheiro',
    excluded_too_large: 'Cortado para caber no limite de tamanho do documento',
    error_confirmation_required:
      'É necessária confirmação explícita do utilizador antes da passagem.',
    error_permission_denied: 'A extensão não tem permissão para esta passagem.',
  },
  extSessionResume: {
    card_name: 'Retoma de sessão',
    card_summary: 'Continua um turno interrompido por um reinício.',
    card_description:
      'Quando um reinício interrompe um agente a meio de um turno, o Rox continua esse turno automaticamente uma vez. Se o mesmo turno falhar uma segunda vez, o Rox pede confirmação manual explícita para evitar qualquer ciclo infinito.',
    help_overview:
      'A retoma automática é executada no máximo uma vez por cadeia de interrupções. Após uma segunda falha, escolhe que sessões continuar ou dispensar.',
    listing_task: 'Recuperar turnos interrompidos após um reinício',
    listing_example:
      'Retome automaticamente um turno interrompido uma vez e peça confirmação após uma segunda falha.',
    listing_cap_auto_once:
      'Recuperação automática idempotente uma única vez após um reinício',
    listing_cap_no_loop:
      'A segunda falha exige confirmação manual explícita (sem ciclo infinito)',
    listing_cap_recovery_card:
      'Cartão de recuperação para continuar sessões selecionadas ou dispensá-las',
    listing_first_run: 'Continuar sessões interrompidas',
    kw_resume: 'retomar',
    kw_recovery: 'recuperação',
    kw_restart: 'reinício',
    tool_resume_status_title: 'Estado da retoma de sessão',
    panel_recovery: 'Sessões interrompidas',
    panel_settings: 'Retoma de sessão',
    command_continue_interrupted: 'Continuar sessões interrompidas',
    perm_sessions_read_reason:
      'Encontrar sessões cujo último turno foi interrompido por um reinício.',
    perm_sessions_write_reason:
      'Enviar um prompt de continuação para retomar uma sessão interrompida.',
    setting_policy_label: 'Após um reinício',
    setting_policy_help:
      'O que fazer quando um turno de sessão é interrompido pela primeira vez.',
    setting_policy_resume: 'Continuar automaticamente uma vez',
    setting_policy_ask: 'Perguntar-me antes de continuar',
    setting_policy_off: 'Não fazer nada',
    'setting_repeat-policy_label': 'Após uma segunda falha',
    'setting_repeat-policy_help':
      'O que fazer se um turno retomado for interrompido novamente.',
    'setting_repeat-policy_ask': 'Exigir confirmação explícita',
    'setting_repeat-policy_off': 'Parar e limpar marcador',
    setting_concurrency_label: 'Restaurações simultâneas',
    setting_concurrency_help:
      'Número máximo de sessões interrompidas retomadas em simultâneo (1-4).',
    'setting_selection-limit_label': 'Limite de seleção individual',
    'setting_selection-limit_help':
      'Máximo de sessões listadas individualmente no cartão de recuperação (1-50).',
    ui_card_title: 'Continuar sessões interrompidas?',
    ui_card_continue: 'Continuar selecionadas',
    ui_card_dismiss: 'Não continuar',
    ui_no_interrupted: 'Não há sessões interrompidas a aguardar recuperação.',
    ui_resume_confirmed:
      'Sessões selecionadas colocadas em fila para continuar.',
    ui_resume_dismissed: 'Sessões interrompidas dispensadas.',
    'ui_status_awaiting-decision': 'A aguardar confirmação',
    ui_status_queued: 'Em fila',
    ui_status_resuming: 'A continuar',
    ui_status_resumed: 'Continuada',
    ui_status_failed: 'Não foi possível continuar',
    aria_recovery_card: 'Cartão de decisão de recuperação de sessões',
    aria_recovery_panel: 'Painel lateral de sessões interrompidas',
    aria_settings_page: 'Definições de Retoma de sessão',
    aria_select_session: 'Selecionar sessão {{title}} para continuar',
    aria_continue_selected: 'Continuar sessões interrompidas selecionadas',
    aria_dismiss_all: 'Não continuar sessões interrompidas',
    diag_sessions_read_missing: 'A permissão sessions.read foi revogada.',
    diag_sessions_write_missing:
      'A permissão sessions.write foi revogada; não é possível retomar sessões.',
    diag_concurrency_invalid:
      'As restaurações simultâneas têm de ser um número inteiro entre 1 e 4.',
    error_busy: 'A sessão já está em execução.',
    error_failed: 'Não foi possível continuar: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Pesquisa de sessões',
    card_summary:
      'Encontre sessões de agentes anteriores por frase, dentro do seu acesso.',
    card_description:
      'Permite-lhe e ao agente pesquisar sessões anteriores por frase e ir diretamente para a mensagem correspondente. Os resultados e as sugestões de preenchimento automático provêm apenas das sessões que já pode abrir.',
    help_overview:
      'Utilize o comando de pesquisa ou deixe o agente chamar as ferramentas de pesquisa de sessões. Sessões alheias nunca aparecem nos resultados nem nas sugestões, e a pesquisa integrada do Rox continua disponível se desativar a extensão.',
    listing_first_run: 'Abrir pesquisa de sessões',
    panel_results: 'Pesquisa de sessões',
    panel_settings: 'Pesquisa de sessões',
    command_open_search: 'Pesquisar sessões anteriores',
    keyword_search: 'pesquisar',
    keyword_history: 'histórico',
    tool_session_search_title: 'Pesquisar sessões anteriores',
    tool_session_event_search_title: 'Pesquisar mensagens da sessão',
    tool_session_event_read_title: 'Ler mensagem correspondente',
    perm_sessions_read_reason:
      'Encontrar mensagens anteriores por frase nas sessões que já pode abrir.',
    'setting_max-search-results_label': 'Máximo de resultados',
    'setting_max-search-results_help':
      'Limite máximo de correspondências devolvidas por pesquisa, de 1 a 100.',
    'setting_search-timeout-ms_label': 'Tempo limite da pesquisa (ms)',
    'setting_search-timeout-ms_help':
      'Tempo máximo de espera pelos resultados da pesquisa, de 1000 a 30000 ms.',
    setting_scope_label: 'Âmbito da pesquisa',
    setting_scope_help:
      'Limite as correspondências ao projeto atual ou pesquise em todas as sessões que pode abrir.',
    setting_scope_same_project: 'Apenas o mesmo projeto',
    setting_scope_all_accessible: 'Todas as sessões acessíveis',
    'setting_highlight-context-lines_label':
      'Linhas de contexto em torno da correspondência',
    'setting_highlight-context-lines_help':
      'Número de linhas circundantes mostradas nas pré-visualizações, de 1 a 10.',
    ui_query_placeholder: 'Pesquisar mensagens em sessões anteriores…',
    ui_query_aria: 'Pesquisar sessões anteriores por frase',
    ui_search_button: 'Pesquisar',
    ui_suggestions_label: 'Sugestões',
    ui_results_count: '{{count}} correspondências',
    ui_jump_to_message: 'Ir para a mensagem',
    ui_selected_message: 'Mensagem selecionada {{messageId}} em {{sessionId}}',
    ui_empty_results: 'Nada encontrado. Refine a frase ou alargue o âmbito.',
    ui_capped_results: 'Demasiados resultados. Refine a frase.',
    ui_recent_queries: 'Pesquisas recentes',
    ui_clear_recent: 'Limpar pesquisas recentes',
    ui_scope_badge: 'Âmbito: {{scope}}',
    ui_diag_ok: 'A pesquisa de sessões está a funcionar corretamente.',
    error_not_found: 'Nada encontrado ou sessão indisponível.',
    error_permission_denied:
      'É necessária permissão de leitura de sessões para pesquisar sessões anteriores.',
    error_invalid_settings:
      'As definições de pesquisa estão fora dos limites permitidos.',
  },
  extSharedNotes: {
    card_name: 'Notas Partilhadas',
    card_summary:
      'Edite notas Markdown nas conversas e reveja as edições dos agentes antes de serem aplicadas.',
    card_description:
      'Adiciona um cartão de nota Markdown editável às conversas e um painel lateral de propostas. Os agentes propõem edições por bloco em vez de substituírem diretamente. Vários participantes podem aceitar propostas independentes e desfazer a última edição sem perder as restantes.',
    help_overview:
      'Abra uma nota ou peça a um agente para propor alterações. Aceite, rejeite, desfaça ou refaça cada edição de bloco de forma independente.',
    listing_first_run: 'Abrir notas partilhadas',
    panel_proposals: 'Propostas de edição',
    panel_settings: 'Notas Partilhadas',
    action_review_proposals: 'Rever propostas de edição',
    command_open_notes: 'Abrir notas partilhadas',
    tool_notes_read_title: 'Ler nota partilhada',
    tool_notes_propose_title: 'Propor edição de nota',
    tool_notes_resolve_title: 'Resolver proposta de nota',
    perm_sessions_read_reason:
      'Ler o contexto da sessão ativa para anexar cartões de notas e verificar o acesso.',
    perm_messages_write_reason:
      'Inserir ou atualizar o cartão da nota partilhada dentro da conversa.',
    perm_documents_read_reason:
      'Ler documentos Markdown para calcular diffs por bloco para as propostas.',
    perm_documents_write_reason:
      'Aplicar uma edição proposta a um documento apenas depois de a aceitar.',
    'setting_agent-edits-require-review_label':
      'As edições de agentes requerem revisão',
    'setting_agent-edits-require-review_help':
      'Manter as alterações dos agentes como propostas até um participante as aceitar.',
    'setting_autosave-delay-ms_label': 'Atraso de gravação automática (ms)',
    'setting_max-proposal-bytes_label': 'Tamanho máximo da proposta (bytes)',
    ui_accept: 'Aceitar',
    ui_reject: 'Rejeitar',
    ui_undo: 'Desfazer',
    ui_redo: 'Refazer',
    ui_status_pending: 'Proposta',
    ui_status_accepted: 'Aceite',
    ui_status_rejected: 'Rejeitada',
    ui_status_undone: 'Desfeita',
    ui_empty: 'Ainda não existem propostas de edição para esta nota',
    ui_resolved_by: 'Resolvida por {{actor}}',
    error_proposal_stale:
      'A nota foi alterada depois de esta proposta ter sido criada.',
    error_proposal_not_pending: 'Esta proposta já não está pendente.',
    error_version_conflict:
      'A proposta foi alterada. Recarregue-a antes de continuar.',
    error_nothing_to_undo:
      'Esta proposta não tem qualquer alteração aceite para desfazer.',
    error_undo_conflict:
      'Uma edição posterior modificou o mesmo bloco. O desfazer seletivo está bloqueado.',
    error_forbidden: 'Não tem permissão de edição para esta nota.',
    error_proposal_too_large:
      'A proposta excede o limite de tamanho configurado.',
    diag_missing_sessions_read:
      'Notas Partilhadas requer sessions.read para determinar o contexto da nota.',
  },
  extSideChat: {
    card_name: 'Conversa lateral',
    card_summary: 'Ramifique a conversa na mensagem atual e continue ao lado.',
    card_description:
      'O comando /side copia a conversa até à mensagem atual para uma conversa lateral ao lado do diálogo principal. Responda na ramificação lateral e regresse em qualquer altura sem modificar o diálogo principal.',
    help_overview:
      'Execute /side ou escolha "Ramificar aqui" numa mensagem. A conversa lateral mantém uma ligação para a mensagem de origem; desativar a extensão fecha o painel lateral mantendo intactas as conversas criadas.',
    listing_first_run: 'Iniciar uma conversa lateral (/side)',
    command_side: 'Conversa lateral (/side)',
    keyword_side: 'lateral',
    keyword_branch: 'ramificar',
    action_branch_here: 'Ramificar aqui para conversa lateral',
    panel_side_pane: 'Conversa lateral',
    panel_side_list: 'Conversas laterais',
    panel_settings: 'Conversa lateral',
    tool_side_branch_title: 'Ramificar para conversa lateral',
    perm_sessions_read_reason:
      'Ler o histórico da conversa de origem até à mensagem de ramificação.',
    perm_sessions_start_reason:
      'Criar uma nova conversa lateral da sua propriedade.',
    perm_sessions_write_reason:
      'Enviar respostas na conversa lateral sem alterar o diálogo principal.',
    'setting_list-visible-rows_label': 'Linhas visíveis na lista lateral',
    'setting_list-visible-rows_help':
      'Quantas conversas laterais são mostradas antes de deslocar, de 1 a 25.',
    'setting_auto-focus-side_label': 'Focar o painel lateral após /side',
    'setting_auto-focus-side_help':
      'Mover automaticamente o foco do cursor para o compositor da conversa lateral.',
    'setting_max-links-per-source_label':
      'Máximo de ramificações laterais por conversa',
    'setting_max-links-per-source_help':
      'Limite de ligações laterais guardadas por conversa de origem, de 1 a 100.',
    ui_backlink: 'Ramificada de {{sourceId}} na mensagem {{messageId}}',
    ui_return_main: 'Voltar ao diálogo principal',
    ui_reply_placeholder: 'Responder na conversa lateral…',
    ui_reply_aria: 'Mensagem de resposta na conversa lateral',
    ui_send_reply: 'Enviar',
    ui_empty_list:
      'Ainda não existem conversas laterais ramificadas deste diálogo.',
    ui_open_side: 'Abrir',
    ui_no_active_side:
      'Execute /side numa mensagem da conversa para abrir uma ramificação lateral.',
    ui_diag_ok: 'A conversa lateral está a funcionar corretamente.',
    error_no_turn:
      'Esta conversa não tem mensagens a partir das quais ramificar.',
    error_side_source:
      'Uma conversa lateral não pode iniciar outra conversa lateral.',
    error_subagent_source:
      'Uma conversa de subagente não pode iniciar uma conversa lateral.',
    error_create_failed:
      'Não foi possível criar a conversa lateral. Tente novamente.',
    error_permission_denied:
      'Faltam permissões de sessão necessárias para conversas laterais.',
    error_invalid_settings:
      'As definições da conversa lateral estão fora dos limites permitidos.',
  },
  extSpecialists: {
    card_name: 'Especialistas',
    card_summary:
      'Catálogo independente de assistentes especialistas com conversas isoladas, papéis em projetos e memória pessoal.',
    card_description:
      'Crie especialistas dedicados para domínios de trabalho recorrentes. Cada especialista mantém instruções isoladas, memória privada, projetos associados e a sua própria lista de conversas. Desativar a extensão repõe a navegação normal de Agentes, preservando todas as conversas e os dados guardados.',
    help_overview:
      'Desativar Especialistas repõe a navegação normal sem perder conversas nem memórias dos especialistas. Eliminar os dados da extensão apaga os registos guardados dos especialistas em separado.',
    listing_first_run: 'Abrir Especialistas',
    panel_specialists: 'Especialistas',
    panel_settings: 'Especialistas',
    action_assign_specialist: 'Atribuir a especialista',
    command_new_specialist: 'Criar especialista',
    tool_read_state_title: 'Ler estado do especialista',
    tool_update_state_title: 'Atualizar estado do especialista',
    perm_sessions_read_reason:
      'Listar e isolar conversas de agentes por especialista.',
    perm_sessions_write_reason:
      'Associar e arquivar conversas pertencentes a um especialista.',
    perm_sessions_start_reason:
      'Iniciar novas conversas com as instruções do especialista selecionado.',
    perm_profile_read_reason:
      'Manter os catálogos e as memórias dos especialistas restritos ao perfil ativo.',
    'setting_auto-complete-days_label':
      'Marcar conversas inativas de especialistas como concluídas após (dias)',
    'setting_auto-archive-enabled_label':
      'Arquivar automaticamente conversas concluídas',
    'setting_auto-archive-days_label':
      'Arquivar conversas concluídas após (dias)',
    ui_empty: 'Ainda não foram criados especialistas neste perfil',
    ui_projects: 'Projetos associados',
    ui_conversations: 'Conversas',
    error_project_already_owned:
      'Este projeto já tem um especialista proprietário.',
    error_state_conflict:
      'O estado do especialista foi alterado em simultâneo. Recarregue e tente novamente.',
    error_memory_full:
      'A memória do especialista está limitada a 3000 caracteres.',
    error_settings_invalid_json:
      'As definições do especialista têm de ser um objeto JSON válido.',
    error_session_unbound:
      'Esta conversa não está associada a nenhum especialista.',
    diag_missing_sessions_read:
      'Especialistas requer sessions.read para isolar conversas por especialista.',
  },
  extSubagentClaudeCode: {
    card_name: 'Subagente Claude Code',
    card_summary: 'Delegue uma tarefa ao Claude Code.',
    card_description:
      'Entregue uma tarefa autónoma a uma nova execução não persistida do Claude Code na pasta da sessão. As delegações não partilham histórico e o stderr nunca entra na sessão.',
    help_overview:
      'Cada tarefa é executada uma única vez num novo processo sem persistência de sessão. As tarefas não partilham histórico. Os ficheiros alterados antes de um cancelamento não são restaurados.',
    listing_task: 'Delegar uma tarefa ao Claude Code',
    listing_example:
      'Execute duas delegações isoladas do Claude Code sem histórico partilhado e sem fuga de stderr.',
    listing_cap_one_shot: 'Novo processo não persistido por tarefa delegada',
    listing_cap_no_history: 'Zero histórico partilhado e zero fuga de stderr',
    listing_cap_isolation:
      'Recusa de autenticação clara; sem tokens do Rox nem acesso adicional a dados',
    listing_first_run: 'Cancelar delegação ativa do Claude Code',
    kw_claude: 'claude',
    kw_subagent: 'subagente',
    kw_delegate: 'delegar',
    kw_cancel: 'cancelar',
    tool_subagent_claude_code_title: 'Subagente Claude Code',
    adapter_claude_title: 'Adaptador CLI sem interface do Claude Code',
    command_cancel_delegation: 'Cancelar delegação do Claude Code',
    panel_settings: 'Subagente Claude Code',
    perm_sessions_read_reason:
      'Verificar o acesso à sessão de origem e registar a linhagem de delegação.',
    perm_process_launch_reason:
      'Iniciar a CLI do Claude Code na lista de permissões na sua máquina para cada tarefa delegada.',
    perm_agents_delegate_reason:
      'Delegar uma tarefa autónoma a partir da sessão atual do agente.',
    'setting_executable-path_label': 'Caminho para a CLI do Claude Code',
    'setting_executable-path_help':
      'Tem de apontar para um binário claude na lista de permissões na máquina da sessão.',
    setting_model_label: 'Modelo',
    setting_model_help:
      'Deixe vazio para utilizar as definições nativas de modelo do Claude Code.',
    'setting_permission-mode_label': 'Modo de permissão',
    'setting_permission-mode_help':
      'Modo de permissão não interativo para execuções sem interface do Claude Code.',
    'setting_permission-mode_dont-ask':
      'Recusar tudo o que ainda não esteja permitido',
    'setting_permission-mode_accept-edits':
      'Aceitar edições de ficheiros, recusar outros pedidos',
    'setting_permission-mode_auto':
      'Deixar o classificador do Claude Code decidir',
    'setting_permission-mode_plan': 'Apenas planear e devolver o plano',
    'setting_permission-mode_bypass':
      'Ignorar verificações de permissão (requer permissão de ignorar na máquina)',
    'setting_dispose-grace-ms_label':
      'Período de tolerância de encerramento (ms)',
    'setting_dispose-grace-ms_help':
      'Tempo de espera antes de terminar forçadamente um processo Claude Code cancelado (500-30000).',
    ui_status_running: 'Em execução',
    ui_status_completed: 'Concluído',
    ui_status_error: 'Falhou',
    ui_status_aborted: 'Cancelado',
    ui_cancel: 'Cancelar',
    ui_cancel_requested:
      'Cancelamento pedido para a tarefa delegada do Claude Code.',
    ui_no_active_delegation:
      'Não existe qualquer delegação ativa do Claude Code para cancelar.',
    aria_delegation_card: 'Resultado da delegação do subagente Claude Code',
    aria_cancel_delegation: 'Cancelar esta tarefa delegada do Claude Code',
    aria_settings_page: 'Definições do subagente Claude Code',
    diag_sessions_read_missing: 'A permissão sessions.read foi revogada.',
    diag_process_launch_missing:
      'A permissão process.launch não está concedida nesta máquina.',
    diag_executable_invalid:
      'O caminho do executável tem de apontar para a CLI claude na lista de permissões.',
    diag_grace_invalid:
      'O período de tolerância de encerramento tem de estar entre 500 e 30000 ms.',
    error_executable_missing:
      'A CLI do Claude Code não foi encontrada em {{path}}.',
    error_not_signed_in:
      'O Claude Code não tem sessão iniciada nesta máquina. Inicie sessão e tente novamente.',
    error_failed:
      'O Claude Code parou antes de dar uma resposta ({{stage}}, {{category}}).',
    error_aborted: 'A tarefa delegada do Claude Code foi cancelada.',
    error_executor_unavailable: 'Esta sessão não tem nenhuma máquina ligada.',
  },
  extSubagentCodex: {
    card_name: 'Subagente Codex',
    card_summary:
      'Delegue uma tarefa ao Codex através do respetivo app-server.',
    card_description:
      'Entregue uma tarefa autónoma a uma nova execução do Codex na pasta da sessão. A sessão recebe de volta apenas a resposta final ou uma breve nota de falha. O Codex utiliza o seu próprio início de sessão e as suas definições.',
    help_overview:
      'Cada tarefa é executada uma única vez num encadeamento efémero do Codex. Não há seguimento nem retoma. Cancelar interrompe apenas a tarefa delegada.',
    listing_task: 'Delegar uma tarefa ao Codex',
    listing_example:
      'Execute uma tarefa focada num encadeamento efémero do Codex e devolva apenas a resposta final.',
    listing_cap_one_shot:
      'Encadeamento efémero de execução única no app-server por tarefa',
    listing_cap_cancel: 'Cancelar interrompe apenas a execução delegada',
    listing_cap_isolation:
      'Nenhum token do Rox nem acesso adicional a dados é passado ao processo filho',
    listing_first_run: 'Cancelar delegação ativa do Codex',
    kw_codex: 'codex',
    kw_subagent: 'subagente',
    kw_delegate: 'delegar',
    kw_cancel: 'cancelar',
    tool_subagent_codex_title: 'Subagente Codex',
    adapter_codex_title: 'Adaptador app-server da CLI do Codex',
    command_cancel_delegation: 'Cancelar delegação do Codex',
    panel_settings: 'Subagente Codex',
    perm_sessions_read_reason:
      'Verificar o acesso à sessão de origem e registar a linhagem de delegação.',
    perm_process_launch_reason:
      'Iniciar a CLI do Codex na lista de permissões na sua máquina para cada tarefa delegada.',
    perm_agents_delegate_reason:
      'Delegar uma tarefa autónoma a partir da sessão atual do agente.',
    'setting_executable-path_label': 'Caminho para a CLI do Codex',
    'setting_executable-path_help':
      'Tem de apontar para um binário codex na lista de permissões na máquina da sessão.',
    setting_model_label: 'Modelo',
    setting_model_help:
      'Deixe vazio para utilizar as definições nativas de modelo do Codex.',
    'setting_permission-mode_label': 'Modo de aprovação',
    'setting_permission-mode_help':
      'Política de aprovação não interativa passada a Codex thread/start.',
    'setting_permission-mode_never':
      'Nunca perguntar (ações bloqueadas falham no Codex)',
    'setting_permission-mode_approve':
      'Deixar o Codex rever os próprios pedidos',
    'setting_permission-mode_bypass':
      'Ignorar aprovações e sandbox (requer permissão de ignorar na máquina)',
    'setting_dispose-grace-ms_label':
      'Período de tolerância de encerramento (ms)',
    'setting_dispose-grace-ms_help':
      'Tempo de espera antes de terminar forçadamente um processo Codex cancelado (500-30000).',
    ui_status_running: 'Em execução',
    ui_status_completed: 'Concluído',
    ui_status_error: 'Falhou',
    ui_status_aborted: 'Cancelado',
    ui_cancel: 'Cancelar',
    ui_cancel_requested: 'Cancelamento pedido para a tarefa delegada do Codex.',
    ui_no_active_delegation:
      'Não existe qualquer delegação ativa do Codex para cancelar.',
    aria_delegation_card: 'Resultado da delegação do subagente Codex',
    aria_cancel_delegation: 'Cancelar esta tarefa delegada do Codex',
    aria_settings_page: 'Definições do subagente Codex',
    diag_sessions_read_missing: 'A permissão sessions.read foi revogada.',
    diag_process_launch_missing:
      'A permissão process.launch não está concedida nesta máquina.',
    diag_executable_invalid:
      'O caminho do executável tem de apontar para a CLI codex na lista de permissões.',
    diag_grace_invalid:
      'O período de tolerância de encerramento tem de estar entre 500 e 30000 ms.',
    error_executable_missing: 'A CLI do Codex não foi encontrada em {{path}}.',
    error_not_signed_in:
      'O Codex não tem sessão iniciada nesta máquina. Execute codex login e tente novamente.',
    error_failed:
      'O Codex parou antes de dar uma resposta ({{stage}}, {{category}}).',
    error_aborted: 'A tarefa delegada do Codex foi cancelada.',
    error_executor_unavailable: 'Esta sessão não tem nenhuma máquina ligada.',
  },
  extTeamTasks: {
    card_name: 'Tarefas de Equipa',
    card_summary:
      'Delegue uma tarefa a um agente a partir de uma predefinição e acompanhe a execução na tarefa.',
    card_description:
      'Adiciona uma ação Delegar com predefinições reutilizáveis, um painel de execuções de agentes associadas em cada tarefa e uma ação que abre o resultado da execução ao lado da tarefa. Uma delegação inicia uma execução.',
    listing_task: 'Delegar tarefas a agentes',
    listing_first_run: 'Delegar a tarefa atual',
    action_delegate_task: 'Delegar ao agente',
    action_attach_to_task: 'Anexar à tarefa aberta',
    action_open_result_beside: 'Abrir resultado ao lado',
    action_detach: 'Desassociar',
    panel_task_runs: 'Execuções de agentes',
    panel_empty: 'Ainda não existem execuções de agentes nesta tarefa.',
    panel_presets: 'Predefinições de delegação',
    presets_empty: 'Ainda não existem predefinições.',
    command_delegate_current_task: 'Delegar tarefa atual ao agente',
    setting_delegation_presets_label: 'Predefinições de delegação',
    setting_delegation_presets_help:
      'Cada predefinição indica um agente colega de equipa e instruções opcionais. Delegar utiliza a primeira predefinição.',
    setting_advance_status_label:
      'Mover a tarefa para Em curso quando delegada',
    perm_tasks_read_reason:
      'Mostrar a tarefa e as respetivas execuções de agentes associadas.',
    perm_tasks_write_reason:
      'Alterar o estado da tarefa e associar execuções à tarefa.',
    perm_sessions_read_reason:
      'Mostrar o estado da execução em tempo real na tarefa.',
    perm_sessions_start_reason:
      'Iniciar uma execução de agente para uma tarefa delegada.',
    status_starting: 'A iniciar',
    status_working: 'A trabalhar',
    status_idle: 'Inativo',
    status_completed: 'Concluído',
    status_failed: 'Falhou',
    toast_delegated: 'Delegada com a predefinição {{preset}}',
    toast_attached: 'Sessão anexada à tarefa',
    error_preset_not_found:
      'Crie primeiro uma predefinição de delegação nas definições.',
    error_no_current_task: 'Abra primeiro uma tarefa.',
    error_session_not_attached:
      'Esta tarefa ainda não tem nenhuma execução de agente.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Leia documentos e tabelas do Tencent Docs no Rox através do servidor MCP oficial.',
    card_description:
      'Ligue a sua conta Tencent Docs. O agente lê os documentos e as tabelas que pode abrir. A edição permanece desativada até mudar o modo de acesso para leitura e escrita.',
    listing_first_run: 'Ligar Tencent Docs',
    account_title: 'Conta Tencent Docs',
    tool_read_table_title: 'Ler tabela do Tencent Docs',
    tool_call_tool_title: 'Chamar ferramenta MCP do Tencent Docs',
    action_connect: 'Ligar Tencent Docs',
    action_reconnect: 'Ligar novamente',
    action_sign_out: 'Terminar sessão',
    action_retry: 'Tentar novamente',
    action_cancel: 'Cancelar',
    action_open: 'Abrir página de autorização',
    status_connected: 'Ligado',
    status_disconnected: 'Não ligado',
    status_connecting: 'A ligar',
    status_reconnect: 'Voltar a ligar',
    status_unavailable: 'Indisponível',
    mode_read_only: 'Só de leitura',
    mode_read_write: 'Leitura e escrita',
    setting_access_mode_label: 'Modo de acesso',
    setting_access_mode_help:
      'O modo só de leitura bloqueia todas as ferramentas de edição antes de qualquer chamada à API sair do Rox.',
    perm_network_reason:
      'Aceder ao servidor MCP oficial do Tencent Docs em docs.qq.com.',
    perm_read_reason: 'Ler documentos e tabelas que a sua conta pode abrir.',
    perm_connect_reason:
      'Iniciar sessão no Tencent Docs através da sua ligação MCP do Rox.',
    error_read_only:
      'O modo só de leitura está ativo. A edição foi interrompida antes de qualquer pedido ao Tencent Docs.',
    error_unknown_tool:
      'Esta ferramenta não está classificada como só de leitura, pelo que o modo só de leitura a bloqueia.',
    error_auth_incomplete: 'A autorização não foi concluída. Tente novamente.',
    error_unavailable: 'Não é possível alcançar o Tencent Docs neste momento.',
    help_sign_out:
      'Terminar sessão elimina a autorização guardada no Rox. O Tencent Docs não disponibiliza um endpoint de revogação, pelo que deve remover também a aplicação nas definições do Tencent Docs.',
    help_browser: 'Conclua a autorização num navegador neste computador.',
  },
  extThemeCheck: {
    card_name: 'Verificação de Tema',
    card_summary:
      'Pré-visualize tokens de design do Rox, superfícies, estados e contraste WCAG sem alterar o tema principal.',
    card_description:
      'Apresenta os tokens semânticos do Rox, superfícies de exemplo e estados interativos juntamente com os rácios de contraste WCAG para cada par. A definição do seu tema ativo nunca é modificada; fechar a pré-visualização repõe todos os tokens originais.',
    help_overview:
      'Feche o painel de pré-visualização ou desative a extensão para repor imediatamente o seu tema original.',
    listing_first_run: 'Abrir Verificação de Tema',
    panel_theme_check: 'Verificação de Tema',
    panel_settings: 'Verificação de Tema',
    command_open_theme_check: 'Abrir Verificação de Tema',
    perm_profile_read_reason:
      'Ler o catálogo de temas do perfil para pré-visualizar tokens e calcular contrastes.',
    setting_threshold_label: 'Limiar de contraste',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label':
      'Pré-visualizar em toda a janela atual',
    'setting_apply-preview-to-app_help':
      'Pré-visualizar temporariamente os tokens na raiz da janela até o painel ser fechado.',
    'setting_include-large-text_label':
      'Verificar também pares de texto grande (3.0:1)',
    ui_surfaces: 'Superfícies e estados',
    ui_token_sheet: 'Folha de contraste de tokens',
    ui_problems: 'Problemas de contraste',
    ui_no_problems: 'Todos os pares de tokens verificados cumprem o limiar',
    ui_low_contrast: 'Baixo contraste: {{ratio}} de {{threshold}} exigido',
    ui_close_preview: 'Fechar pré-visualização',
    error_theme_invalid:
      'Este tema falhou a validação ThemeV3 e não pode ser pré-visualizado.',
    error_color_unparsed: 'Não foi possível analisar este valor de cor.',
    error_owner_conflict:
      'Outra sessão de pré-visualização detém atualmente a pré-visualização da janela.',
    diag_preview_stuck:
      'Uma pré-visualização ativa ainda estava aberta e pode ser reposta em segurança.',
  },
  extVoiceInput: {
    card_name: 'Entrada de voz',
    card_summary:
      'Dite para qualquer rascunho utilizando reconhecimento local ou transcrição consentida na nuvem do Rox.',
    card_description:
      'Adiciona seleção de fornecedor (reconhecedor local do computador ou nuvem do Rox /dictation/transcribe), seletor de microfone e transcrição de ficheiros de áudio para o seu rascunho ativo. Sem a sua permissão, o microfone permanece desligado e nenhum áudio sai do seu dispositivo.',
    help_overview:
      'O fornecedor é escolhido antes de a gravação começar e nunca muda silenciosamente para a nuvem se o reconhecimento local falhar.',
    listing_first_run: 'Transcrever um ficheiro de áudio para o rascunho',
    panel_settings: 'Entrada de voz',
    command_transcribe_file: 'Transcrever ficheiro de áudio para o rascunho',
    action_dictate: 'Ditar para o rascunho',
    adapter_local_recognizer: 'Reconhecedor local de voz',
    perm_files_read_reason:
      'Ler um ficheiro de áudio escolhido pelo utilizador para transcrição.',
    perm_network_connect_reason:
      'Enviar áudio para /dictation/transcribe apenas com o seu consentimento explícito para a nuvem.',
    perm_connections_use_reason:
      'Utilizar o endpoint consentido de ditado na nuvem do Rox.',
    perm_profile_read_reason:
      'Ler as preferências de entrada de voz do perfil.',
    setting_provider_label: 'Fornecedor de reconhecimento',
    setting_language_label: 'Idioma (ISO 639-1 ou automático)',
    setting_device_label: 'Dispositivo de microfone',
    setting_cloud_consent_label:
      'Permitir o carregamento de áudio para a nuvem do Rox (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Desativado por predefinição. Sem consentimento, o áudio nunca sai do seu dispositivo.',
    provider_auto: 'Automático (local primeiro)',
    provider_local: 'Neste computador',
    provider_cloud: 'Nuvem do Rox',
    error_permission_microphone:
      'O acesso ao microfone está desativado. Permita-o para ditar.',
    error_permission_upload:
      'O carregamento de áudio para a nuvem está desativado. Conceda consentimento ou mude para reconhecimento local.',
    error_recording_too_long: 'A gravação excede o limite de 299 segundos.',
    error_recording_too_large: 'A gravação excede o limite de 8 MiB.',
    error_model_missing: 'O modelo local de voz ainda não está preparado.',
    diag_no_provider_ready:
      'Nem o modelo local nem o carregamento consentido para a nuvem estão ativados.',
    ui_transcript_inserted: 'Transcrição inserida no rascunho',
  },
  extWorkCost: {
    card_name: 'Custo do trabalho',
    card_summary:
      'Custo de um passo, de uma sessão inteira e das respetivas tarefas filhas.',
    card_description:
      'Mostra quanto custou cada passo de uma sessão de agente, o total da sessão e o total com as tarefas filhas. Cada valor indica a versão da tarifa e a moeda, separando os tokens em cache. Uma tarefa filha partilhada é contada uma única vez. Os modelos sem preço conhecido são assinalados explicitamente como sem preço.',
    help_overview:
      'Os valores provêm estritamente dos registos de utilização e das tarifas efetivas do Rox. Não constituem uma fatura.',
    listing_first_run: 'Abrir custo do trabalho',
    panel_cost: 'Custo do trabalho',
    panel_settings: 'Custo do trabalho',
    action_show_cost: 'Mostrar custo do trabalho',
    tool_cost_status_title: 'Inspecionar custo do trabalho da sessão',
    perm_sessions_read_reason:
      'Ler os registos de utilização da sua sessão de agente, a versão efetiva da tarifa e as ligações a sessões filhas.',
    perm_profile_read_reason:
      'Ler os metadados de tarifário do perfil e as preferências de moeda de apresentação.',
    'setting_show-chip_label': 'Mostrar indicador de custo',
    'setting_chip-shows_label': 'O indicador mostra',
    'setting_chip-shows_total_step': 'Total e último passo',
    'setting_chip-shows_total': 'Apenas total',
    'setting_display-currency_label': 'Moeda de apresentação',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Taxa de câmbio para USD (manual)',
    'setting_session-budget-usd_label': 'Orçamento da sessão (USD)',
    'setting_budget-includes-children_label':
      'Incluir tarefas filhas no orçamento',
    'setting_budget-alerts_label': 'Alertas de orçamento aos 80% e 100%',
    'setting_show-cache-split_label':
      'Mostrar discriminação de custo de tokens em cache',
    label_unpriced: 'Preço desconhecido',
    label_partial: 'Parcial: algumas chamadas não têm preço',
    label_tariff_version: 'Versão da tarifa {{version}}',
    label_session_total: 'Sessão: {{amount}} {{currency}}',
    label_family_total: 'Com filhas: {{amount}} {{currency}}',
    label_cache_split:
      'Cache leitura {{read}} / escrita {{write}} {{currency}}',
    error_permission_denied:
      'O acesso aos registos de utilização não está concedido.',
    error_pricing_unavailable:
      'Não foi possível ler a tarifa. A mostrar tokens sem custo.',
  },
  extWorkProgress: {
    card_name: 'Progresso do trabalho',
    card_summary:
      'Árvore de tarefas e relatórios periódicos para o trabalho dos agentes.',
    card_description:
      'Mostra em que está o agente a trabalhar e o que já concluiu. A árvore de tarefas e a barra de progresso acompanham a sessão. Os relatórios periódicos registam o que mudou em cada período.',
    help_overview:
      'O agente publica a respetiva árvore de tarefas com uma ferramenta e marca tarefas como concluídas à medida que trabalha. O plano de sessão de um agente de programação aparece na mesma árvore. Os relatórios permanecem desativados até ativar a secção Relatórios.',
    listing_first_run: 'Abrir o painel de progresso',
    part_reports: 'Relatórios periódicos',
    panel_progress: 'Progresso',
    panel_settings: 'Progresso do trabalho',
    command_open_panel: 'Abrir progresso do trabalho',
    tool_progress_plan_title: 'Publicar árvore de tarefas',
    tool_progress_update_title: 'Atualizar estado da tarefa',
    tool_progress_read_title: 'Ler árvore de tarefas',
    perm_sessions_read_reason:
      'Verificar se pode abrir a sessão e ler o respetivo plano.',
    perm_model_call_reason:
      'Redigir um breve relatório por período com o modelo da sessão. Faturado ao proprietário da sessão. Utilizado apenas quando Relatórios periódicos está ativo.',
    'setting_report-intervals_label': 'Intervalos de relatório (minutos)',
    'setting_report-intervals_help':
      'Um a cinco valores, por ordem crescente, de 15 a 10080.',
    'setting_max-tasks_label': 'Tarefas por sessão',
    'setting_max-tasks_help':
      'Limite máximo de tarefas na árvore de uma sessão, de 1 a 1000.',
    'setting_auto-open_label':
      'Abrir o painel quando uma sessão receber uma árvore de tarefas',
    ui_empty: 'Ainda não existe árvore de tarefas para esta sessão',
    ui_progress: '{{done}} de {{total}} concluídas',
    ui_percent: '{{percent}}%',
    ui_reports: 'Relatórios',
    ui_no_reports: 'Ainda sem relatórios',
    ui_report_period: '{{level}}: {{start}} a {{end}}',
    ui_status_pending: 'Pendente',
    ui_status_active: 'Em curso',
    ui_status_done: 'Concluída',
    ui_status_blocked: 'Bloqueada',
    ui_status_retired: 'Retirada',
    ui_intervals_invalid: 'Utilize um a cinco valores crescentes de 15 a 10080',
    ui_save: 'Guardar',
    ui_saved: 'Guardado',
    ui_open_session_first:
      'Abra uma sessão de agente para ver o respetivo progresso',
    error_not_found: 'Sessão não encontrada ou indisponível para si',
    error_permission_denied: 'Falta uma permissão à extensão para esta ação',
  },
  extWorkspaceEditor: {
    card_name: 'Editor do espaço de trabalho',
    card_summary:
      'Árvore de ficheiros, pesquisa, separadores e gravação segura para a cópia de trabalho de uma sessão.',
    card_description:
      'Abra a cópia de trabalho subjacente a uma sessão de agente. Explore a árvore de ficheiros, pesquise texto nos ficheiros, mantenha ficheiros em separadores e edite-os. A gravação verifica a revisão do ficheiro e para se outra pessoa o tiver alterado.',
    help_revision: 'Cada gravação compara o ficheiro com a versão que abriu.',
    listing_first_run: 'Pesquisar nos ficheiros do espaço de trabalho',
    panel_workspace_files: 'Ficheiros do espaço de trabalho',
    panel_workspace_browser: 'Explorador do espaço de trabalho',
    panel_settings: 'Definições do Editor do espaço de trabalho',
    command_search_in_files: 'Pesquisar nos ficheiros do espaço de trabalho',
    command_go_to_file: 'Ir para ficheiro do espaço de trabalho',
    action_open_in_editor: 'Abrir no editor',
    action_save: 'Guardar',
    tool_workspace_files_title: 'Ficheiros do espaço de trabalho',
    adapter_workspace_files:
      'Adaptador de execução de Ficheiros do espaço de trabalho',
    perm_sessions_read_reason:
      'Identificar a sessão ativa e a respetiva cópia de trabalho.',
    perm_files_read_reason:
      'Mostrar a árvore de ficheiros do espaço de trabalho da sessão, abrir ficheiros e pesquisar o respetivo texto.',
    perm_files_write_reason:
      'Guardar um ficheiro no espaço de trabalho da sessão quando a revisão ainda corresponder.',
    'setting_excluded-directories_label': 'Diretórios excluídos',
    'setting_show-hidden_label': 'Mostrar ficheiros ocultos (dotfiles)',
    label_editor_buffer: 'Conteúdo do ficheiro',
    state_no_open_file:
      'Selecione um ficheiro na árvore do espaço de trabalho para o abrir.',
    conflict_title: 'O ficheiro foi alterado no disco',
    conflict_body: 'Alguém alterou este ficheiro depois de o ter aberto.',
    conflict_reload: 'Recarregar',
    conflict_overwrite: 'Substituir',
    error_path_escape: 'Este caminho encontra-se fora do espaço de trabalho.',
    error_too_large: 'Ficheiros com mais de 4 MB abrem em modo só de leitura.',
    error_search_truncated: 'A pesquisa parou nas 2000 ocorrências.',
    error_regex_timeout:
      'Este padrão demorou demasiado tempo e foi interrompido.',
  },
  extensionHost: {
    off: 'Esta extensão está desativada',
    failed: 'A extensão falhou',
    textVersionShow: 'Mostrar versão de texto',
    textVersionHide: 'Ocultar versão de texto',
  },
  extensions: {
    title: 'Extensões',
    tabBrowse: 'Explorar',
    tabInstalled: 'Instaladas',
    tabUpdates: 'Atualizações',
    tabProfiles: 'Perfis',
    tabsLabel: 'Secções de Extensões',
    back: 'Voltar',
    searchPlaceholder: 'Pesquisar por nome ou tarefa',
    searchLabel: 'Pesquisar extensões',
    collectionsLabel: 'Coleções',
    collectionAll: 'Todas as extensões',
    collectionAgents: 'Trabalho com agentes',
    collectionDocsAndTasks: 'Documentos e tarefas',
    collectionDevAndDiagnostics: 'Desenvolvimento e diagnóstico',
    resultsCount: {
      one: '{{count}} extensão',
      many: '{{count}} extensões',
      other: '{{count}} extensões',
    },
    cardActions: 'Ações para {{name}}',
    stateRevoked: 'Revogada',
    stateNoAccess: 'Sem acesso',
    stateUnsupported: 'Não suportada neste dispositivo',
    stateNotInstalled: 'Não instalada',
    stateFaulty: 'Não está a funcionar',
    stateRestartPending: 'Reinício pendente',
    stateNeedsConnection: 'Requer ligação',
    stateUpdateAvailable: 'Atualização disponível',
    stateInstalledOff: 'Desativada',
    stateActive: 'Ativa',
    install: 'Instalar',
    installNamed: 'Instalar {{name}}',
    enable: 'Ativar',
    enableNamed: 'Ativar {{name}}',
    disable: 'Desativar',
    enabledToggle: '{{name}} está ativa neste perfil',
    connect: 'Ligar',
    connectNamed: 'Ligar {{name}}',
    update: 'Atualizar',
    updateNamed: 'Atualizar {{name}}',
    restart: 'Reiniciar o Rox',
    open: 'Abrir',
    openNamed: 'Abrir {{name}}',
    remove: 'Remover',
    removeNamed: 'Remover {{name}}',
    rollback: 'Restaurar versão anterior',
    rollbackTo: 'Reverter para {{version}}',
    recheck: 'Verificar novamente',
    recheckNamed: 'Verificar {{name}} novamente',
    retry: 'Tentar novamente',
    cancel: 'Cancelar',
    close: 'Fechar',
    requestAccess: 'Pedir acesso a um administrador',
    sectionWhat: 'O que faz',
    task: 'Tarefa que resolve',
    example: 'Exemplo',
    sectionCapabilities: 'Capacidades e limites de plataforma',
    platformsCaption: 'Onde funciona',
    columnPlatform: 'Plataforma',
    columnSupport: 'Suporte',
    supportFull: 'Funciona plenamente',
    supportPartial: 'Funciona com limites',
    supportNone: 'Não funciona',
    platformWeb: 'Web',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Permissões',
    sectionSettings: 'Definições',
    permissionsHint:
      'As permissões permitem que a extensão aja com os seus direitos. Nunca obtém direitos que não possua.',
    permissionReason: 'Motivo: {{reason}}',
    permissionScope: 'Âmbito: {{scope}}',
    permissionRequired: 'Obrigatória',
    permissionOptional: 'Opcional',
    permissionGranted: 'Concedida',
    permissionNotGranted: 'Não concedida',
    permissionRevoked: 'Revogada',
    permissionDenied: 'Recusada',
    permissionPending: 'A aguardar consentimento',
    permissionRevoke: 'Revogar',
    permissionRevokeNamed: 'Revogar “{{permission}}” de {{name}}',
    noPermissions: 'Não necessita de permissões',
    sectionDependencies: 'Dependências e ligações',
    noDependencies: 'Sem dependências nem ligações',
    connectionRequired: '{{name}}: ligação obrigatória',
    dependencyOptional: '{{name}} (opcional)',
    sectionVersions: 'Versões e alterações',
    versionCurrent: 'Instalada',
    versionRevoked: 'Revogada',
    firstRelease: 'Primeira versão',
    publishedOn: 'Publicada em {{date}}',
    sectionSource: 'Origem',
    publisher: 'Editor da adaptação',
    publisherVerified: 'Editor verificado',
    origin: 'Baseada em',
    originCleanRoom: 'Escrita a partir de uma descrição funcional',
    originOriginal: 'Escrita para o Rox',
    license: 'Licença',
    version: 'Versão',
    contentHash: 'Hash da versão',
    signatureVerified: 'Assinatura verificada',
    signatureUnverified:
      'Assinatura não verificada. A instalação está bloqueada.',
    sectionHealth: 'Estado e diagnósticos',
    healthOk: 'A funcionar',
    healthDegraded: 'A funcionar com problemas',
    healthFailed: 'Não está a funcionar',
    healthLastCheck: 'Última verificação {{time}}',
    healthErrorCode: 'Código de erro {{code}}',
    lastOperation: 'Última operação {{id}}: {{status}}',
    unsupportedBanner:
      'Esta extensão não funciona neste dispositivo: {{reason}}',
    unsupportedNoReason: 'Esta extensão não funciona neste dispositivo.',
    revokedBanner: 'Esta versão foi revogada: {{reason}}',
    policyBlocked: 'A sua organização não permite esta extensão',
    planInstallTitle: 'Instalar {{name}} no perfil {{profile}}',
    planEnableTitle: 'Ativar {{name}} no perfil {{profile}}',
    planDisableTitle: 'Desativar {{name}} no perfil {{profile}}',
    planUpdateTitle: 'Atualizar {{name}} no perfil {{profile}}',
    planRollbackTitle: 'Restaurar a versão anterior de {{name}}',
    planRemoveTitle: 'Remover {{name}} do perfil {{profile}}',
    planLoading: 'A preparar o plano de alterações…',
    planNewDependencies: 'Também instala',
    planPermissionsAdded: 'Novas permissões',
    planPermissionsRemoved: 'Permissões que deixam de ser utilizadas',
    planWidens:
      'Permissões mais amplas. É necessário novamente o seu consentimento.',
    planConsent: 'Autorizo estas permissões no perfil {{profile}}',
    planAffectsSessions: 'Aplica-se a todas as sessões deste perfil',
    planAffectsAgents: {
      one: '{{count}} agente utiliza este perfil',
      many: '{{count}} agentes utilizam este perfil',
      other: '{{count}} agentes utilizam este perfil',
    },
    planRestartRequired: 'O Rox tem de reiniciar para concluir',
    planNoRestart: 'Não é necessário reiniciar',
    planDataKept:
      'Os seus documentos, sessões e disposição mantêm-se. Os dados da extensão são eliminados apenas por uma ação separada.',
    planBlocked: 'Esta alteração não pode ser aplicada: {{reason}}',
    confirmInstall: 'Instalar',
    confirmEnable: 'Ativar',
    confirmDisable: 'Desativar',
    confirmUpdate: 'Atualizar',
    confirmRollback: 'Restaurar',
    confirmRemove: 'Remover',
    progressApplying: 'A aplicar a alteração…',
    resultInstalled: '{{name}} está instalada',
    resultEnabled: '{{name}} está ativa',
    resultDisabled: '{{name}} está desativada. Deixa de receber eventos.',
    resultUpdated: '{{name}} atualizada para {{version}}',
    resultRolledBack: '{{name}} voltou à versão {{version}}',
    resultRemoved:
      '{{name}} removida. Os respetivos dados permanecem até os eliminar.',
    resultRestartPending: 'Guardado. Reinicie o Rox para concluir.',
    resultRestored: 'A alteração falhou. A versão {{version}} foi restaurada.',
    resultFailed: 'A alteração falhou: {{reason}}',
    resultRefused: 'A alteração foi recusada: {{reason}}',
    resultCancelled: 'A alteração foi cancelada',
    resultUnknown: 'O resultado é desconhecido. O serviço não respondeu.',
    checkStatus: 'Verificar estado',
    confirmRevokeTitle: 'Revogar esta permissão?',
    confirmRevokeBody:
      '{{name}} perde imediatamente este acesso. As funcionalidades que dele dependem deixam de funcionar.',
    revokeDone: 'Permissão revogada. Novos pedidos são recusados.',
    revokeFailed: 'Não foi possível revogar a permissão: {{reason}}',
    profileLabel: 'Perfil',
    profileInUse: 'Utilizado pelas suas sessões',
    profilePersonal: 'Pessoal',
    profileTeam: 'Equipa',
    profileExtensionsCount: {
      one: '{{count}} extensão ativa',
      many: '{{count}} extensões ativas',
      other: '{{count}} extensões ativas',
    },
    profileManage: 'Gerir este perfil',
    profilesEmpty: 'Sem perfis',
    loading: 'A carregar extensões…',
    emptyBrowseTitle: 'O catálogo está vazio',
    emptyInstalledTitle: 'Sem extensões neste perfil',
    emptyInstalledBody: 'Explore o catálogo para adicionar uma.',
    emptyUpdatesTitle: 'Está tudo atualizado',
    emptySearchTitle: 'Nenhuma extensão corresponde a “{{query}}”',
    loadFailed: 'Não foi possível carregar o catálogo.',
    refreshFailed:
      'Não foi possível atualizar. A mostrar resultados anteriores.',
    detailLoadFailed: 'Não foi possível carregar esta extensão.',
    detailNotFound: 'Esta extensão não está no catálogo',
    error_forbidden: 'Não tem permissão para alterar este perfil',
    error_not_found: 'Não encontrado',
    error_policy_denied: 'A sua organização não permite esta ação',
    error_consent_missing: 'Falta o consentimento ou o plano foi alterado',
    error_program_cannot_consent: 'Apenas uma pessoa pode dar consentimento',
    error_plan_stale: 'O perfil foi alterado. Reveja o plano novamente.',
    error_plan_expired: 'O plano expirou. Reveja-o novamente.',
    error_release_revoked: 'Esta versão foi revogada',
    error_release_not_bundled: 'Esta versão não consta desta compilação do Rox',
    error_platform_unsupported: 'Não suportada neste dispositivo',
    error_rox_too_old: 'Requer uma versão mais recente do Rox',
    error_has_dependents: 'Outras extensões dependem dela',
    error_no_previous_version: 'Não existe versão anterior para restaurar',
    error_operation_in_progress:
      'Está outra alteração em curso. Tente novamente em breve.',
    error_not_installed: 'Não instalada neste perfil',
    error_unknown_package: 'Extensão desconhecida',
    error_activation_failed: 'A extensão não iniciou',
    error_health_check_failed: 'A verificação de estado falhou',
    error_restore_failed: 'Não foi possível restaurar a versão anterior',
    error_idempotency_key_reused:
      'Este pedido já foi utilizado para outra alteração',
    error_unreachable: 'Sem resposta do Rox',
    error_invalid_response: 'Resposta inesperada do Rox',
    error_unknown: 'Algo correu mal',
  },
} as const;
