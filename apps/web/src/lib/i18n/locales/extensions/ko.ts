// Localized extension namespaces for `ko` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: '확장 프로그램',
  persistListFilters: '목록 필터 유지',
  persistListFiltersDescription:
    '이 기기에서 새로고침해도 목록 필터와 마지막으로 선택한 탭을 유지합니다.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: '{{series}} 차트',
    choiceReadOnly: '답장에서 답변하세요.',
    choiceSend: '보내기',
    choiceSending: '보내는 중…',
    choiceSent: '보냄',
    choiceTooLate: '에이전트가 더 이상 이 답변을 기다리지 않습니다.',
    choiceFailed: '보내지 못했습니다. 다시 시도하세요.',
    textVersionShow: '텍스트 버전 보기',
    textVersionHide: '텍스트 버전 숨기기',
  },
  extActionReview: {
    card_name: '작업 검토',
    card_summary: '도구 호출 전 모델의 위험 권장 사항을 제공합니다.',
    card_description:
      '에이전트가 도구를 실행하기 전에 모델이 호출 내용을 요청과 비교하여 위험도를 평가합니다. 위험한 호출은 사용자의 확인을 기다립니다. 호스트 정책이 항상 우선하므로 긍정적인 권장 사항이라도 금지된 작업을 허용할 수 없습니다.',
    help_overview:
      '검토할 때마다 추가 모델 요청이 한 번 발생합니다. 호스트 규칙은 항상 검토자보다 우선하므로 모델이 허용을 권장하더라도 금지된 쓰기는 계속 차단됩니다.',
    listing_task: '실행 전 위험한 도구 호출 검토',
    listing_example:
      '위험한 쓰기는 소유자 승인을 위해 보류하면서 호스트 정책 거부는 절대 우회되지 않도록 보장합니다.',
    listing_cap_advise: '도구 실행 전 권고 위험 분류(낮음, 보통, 높음)',
    listing_cap_hold: '선택적 보류로 위험한 호출을 소유자 확인으로 전환',
    listing_cap_host_wins:
      '호스트 정책 항상 우선: 모델 허용으로 호스트 거부를 우회할 수 없음',
    listing_first_run: '작업 검토 패널 열기',
    kw_review: '검토',
    kw_safety: '안전',
    kw_approval: '승인',
    tool_review_status_title: '작업 검토 상태',
    panel_review: '작업 검토',
    panel_settings: '작업 검토',
    perm_sessions_read_reason:
      '위험 평가를 위해 대기 중인 도구 호출과 세션 컨텍스트를 검사합니다.',
    perm_model_call_reason:
      '도구 실행 전 모델에 권고 위험 권장 사항을 요청합니다.',
    setting_mode_label: '위험한 호출 처리 방식',
    setting_mode_help:
      '거부 권장 시 안내만 표시할지, 확인을 위해 호출을 보류할지 선택합니다.',
    setting_mode_recommend: '권장 사항만 표시',
    setting_mode_hold: '권장 사항 표시 후 확인 요청',
    'setting_reviewed-tools_label': '검토할 도구',
    'setting_reviewed-tools_help':
      '검토 대상을 쓰기/외부 호출로 제한하거나 모든 도구 호출을 검토합니다.',
    'setting_reviewed-tools_write': '쓰기 및 외부 도구만',
    'setting_reviewed-tools_all': '모든 도구 호출',
    'setting_fail-closed_label': '검토자 실패 시 소유자에게 묻기',
    'setting_fail-closed_help':
      '켜면 검토자 응답이 잘못되었거나 시간 초과된 경우 소유자 확인을 위해 호출을 보류합니다.',
    ui_no_reviews: '이 세션에서 아직 검토된 도구 호출이 없습니다.',
    ui_host_wins_note:
      '호스트 보안 규칙이 항상 적용됩니다. 모델이 허용해도 금지된 작업은 해제되지 않습니다.',
    ui_effective_run: '허용됨',
    ui_effective_prompt: '확인 대기 중',
    ui_effective_refuse: '호스트 정책에 의해 차단됨',
    aria_review_card: '작업 검토 판정 요약',
    aria_review_panel: '작업 검토 사이드 패널',
    aria_settings_page: '작업 검토 설정',
    diag_sessions_read_missing: 'sessions.read 권한이 해지되었습니다.',
    diag_model_call_missing:
      'model.call 권한이 해지되어 작업 검토에서 호출을 평가할 수 없습니다.',
    error_failed:
      '검토가 완료되지 않았습니다. 호출이 사용자의 확인을 기다립니다.',
    error_denied: '검토에서 이 호출을 권장하지 않았습니다: {{reason}}',
  },
  extActivityBoard: {
    card_name: '활동 보드',
    card_summary:
      '프로젝트 전반의 진행 중인 작업을 실행기 상태, 완료 여부 및 데이터 최신성과 함께 표시합니다.',
    card_description:
      '프로젝트 전반의 에이전트 작업을 한 보드에서 확인합니다. 각 카드에는 세션 상태, 런타임 상태, 주의 항목 및 완료 결과가 표시됩니다. 데이터 소스 연결이 끊어지면 허위 성공을 표시하지 않고 마지막 확인 시점을 명확히 보여 줍니다.',
    help_overview:
      '오래된 카드는 소스 연결이 끊어지기 전의 마지막 확인 상태를 표시합니다. 다시 연결하면 중복 없이 모든 세션을 동기화합니다.',
    listing_first_run: '활동 보드 열기',
    panel_board: '활동 보드',
    panel_session_board: '세션 활동',
    panel_settings: '활동 보드',
    action_dismiss_attention: '주의 알림 닫기',
    command_open_board: '활동 보드 열기',
    keyword_board: '보드',
    keyword_status: '상태',
    tool_show_title: '활동 보드 스냅샷 표시',
    perm_sessions_read_reason: '볼 수 있는 세션의 상태와 완료 결과를 읽습니다.',
    perm_tasks_read_reason:
      '활성 세션에 연결된 작업과 프로젝트 그룹을 읽습니다.',
    perm_profile_read_reason:
      '프로필의 세션에 대한 실행기 런타임 상태를 읽습니다.',
    'setting_stale-after-seconds_label': '데이터 오래됨 표시 기준(초)',
    'setting_stale-after-seconds_help':
      '카드가 오래됨으로 표시되기까지 소스 확인이 없는 시간(초)입니다(15~900).',
    'setting_group-by_label': '그룹화 기준',
    'setting_group-by_project': '프로젝트',
    'setting_group-by_executor': '실행기',
    'setting_group-by_status': '상태',
    'setting_recent-completed-limit_label': '최근 완료된 카드 수',
    'setting_show-offline-executors_label': '카드에 오프라인 실행기 표시',
    column_working: '작업 중',
    column_attention: '주의 필요',
    column_completed: '완료됨',
    column_failed: '실패',
    freshness_live: '실시간',
    freshness_stale: '{{time}} 이후 오래됨',
    freshness_recovering: '업데이트 중',
    executor_connected: '연결됨',
    executor_offline: '오프라인',
    executor_reconnecting: '재연결 중',
    ui_empty: '활성 또는 최근 에이전트 세션이 없습니다.',
    error_source_lost:
      '연결이 끊어졌습니다. 마지막으로 확인된 상태를 표시합니다.',
    error_permission_denied: '확장 프로그램에 세션 읽기 권한이 없습니다.',
  },
  extAgentBrowser: {
    card_name: '에이전트 브라우저',
    card_summary:
      '에이전트가 격리된 브라우저를 제어하고 대화에 실시간 미리 보기를 표시합니다.',
    card_description:
      '에이전트가 사용자가 선택한 런타임에서 격리된 브라우저를 열고 페이지 작업을 실행하며 스크린샷을 캡처해 실시간 미리 보기 카드로 표시합니다. 언제든 제어권을 넘겨받거나 해지할 수 있습니다. 세션은 30분 동안 활동이 없으면 닫힙니다.',
    help_overview:
      "에이전트에게 허용된 페이지를 열어 달라고 요청하세요. '제어권 가져오기' 및 '제어 해지' 동작이 포함된 실시간 미리 보기 카드가 대화에 표시됩니다.",
    listing_first_run: '모든 활성 브라우저 세션 해지',
    tool_open_title: '격리된 브라우저 열기',
    tool_run_title: '브라우저 작업 실행',
    tool_preview_title: '미리 보기 프레임 캡처',
    tool_close_title: '브라우저 세션 닫기',
    action_revoke: '제어 해지',
    action_take_over: '제어권 가져오기',
    command_revoke_all: '모든 브라우저 제어 해지',
    panel_settings: '에이전트 브라우저',
    adapter_browser_host: '격리된 브라우저 실행기',
    perm_sessions_read_reason:
      '각 브라우저 세션을 소유 에이전트 세션에 바인딩합니다.',
    perm_computer_control_reason:
      '선택한 런타임에서 격리된 브라우저를 시작하고 제어합니다.',
    perm_process_launch_reason:
      '선택한 런타임에서 격리된 Chromium 프로세스를 실행합니다.',
    perm_network_connect_reason: '사용자가 허용한 호스트만 엽니다.',
    perm_files_write_reason:
      '브라우저 세션이 닫힐 때까지 임시 스크린샷을 저장합니다.',
    setting_allowed_hosts_label: '허용된 호스트',
    setting_allowed_hosts_help:
      '브라우저가 방문할 수 있는 쉼표로 구분된 호스트 이름입니다(예: 127.0.0.1, localhost).',
    setting_idle_timeout_label: '유휴 제한 시간(분)',
    setting_run_timeout_label: '작업 제한 시간(초)',
    setting_preview_enabled_label: '채팅에 실시간 미리 보기 프레임 표시',
    state_live: '실시간',
    state_ended: '종료됨',
    state_revoked: '해지됨',
    state_unavailable: '사용 불가',
    ui_frame_sequence: '프레임 #{{seq}}',
    ui_no_frame: '미리 보기 프레임을 사용할 수 없음',
    ui_revoked_notice:
      '제어가 해지되었습니다. 더 이상 브라우저 작업이 실행되지 않습니다.',
    ui_takeover_notice: '이 브라우저 세션의 제어권을 가져왔습니다.',
    diag_missing_control: '브라우저 제어 권한이 부여되지 않았습니다.',
    diag_missing_hosts: '허용된 호스트가 구성되어 있지 않습니다.',
    error_control_revoked:
      '제어가 해지되었습니다. 계속하려면 새 세션을 여세요.',
    error_host_not_allowed: '이 호스트는 허용 목록에 없습니다.',
    error_browser_missing: '이 런타임에서 Chromium 브라우저를 찾지 못했습니다.',
    error_session_not_owned:
      '이 브라우저 세션은 다른 에이전트 세션에 속해 있습니다.',
  },
  extAgentGraph: {
    card_name: '에이전트 그래프',
    card_summary: '작업, 세션, 도구 호출 및 하위 에이전트의 실시간 지도입니다.',
    card_description:
      '작업, 세션, 도구 호출 및 하위 에이전트 간의 실시간 연결을 표시합니다. 아무 노드나 열어 원본으로 이동할 수 있습니다. 열 수 없는 세션과 브랜치는 표시되지 않습니다.',
    help_overview:
      '작업이나 세션 옆에서 에이전트 그래프를 열어 실시간 하위 에이전트와 도구 실행을 확인하세요. 아무 노드나 클릭하면 세부 정보를 보고 원본으로 이동할 수 있습니다.',
    listing_task:
      '작업, 에이전트 세션, 도구 호출 및 하위 에이전트가 실시간으로 연결되는 흐름을 추적합니다.',
    listing_example:
      '작업 실행을 열어 해당 세션, 도구 호출, 위임된 하위 에이전트 실행을 하나의 트리로 확인합니다.',
    listing_first_run: '에이전트 그래프 열기',
    cap_live_graph: '실시간 작업, 세션, 도구 호출 및 하위 에이전트 그래프',
    cap_jump_source: '모든 노드에서 원본 세션이나 작업으로 바로 이동',
    cap_visibility_filter: '비공개 세션 및 브랜치에 대한 엄격한 표시 필터링',
    keyword_graph: '그래프',
    keyword_subagents: '하위 에이전트',
    keyword_lineage: '계보',
    panel_graph: '에이전트 그래프',
    panel_overview: '에이전트 그래프 개요',
    panel_settings: '에이전트 그래프',
    action_open_graph: '에이전트 그래프에서 열기',
    action_open_source: '원본 열기',
    command_open_graph: '에이전트 그래프 열기',
    perm_sessions_read_reason:
      '그래프를 그리기 위해 볼 수 있는 세션, 도구 호출 및 하위 에이전트를 읽습니다.',
    perm_tasks_read_reason: '세션을 시작한 작업을 표시합니다.',
    'setting_window-hours_label': '개요 기간(시간)',
    'setting_window-hours_help':
      '개요에 포함할 최근 세션의 시간 범위입니다(1~168).',
    'setting_max-sessions_label': '개요에 표시할 세션 수',
    'setting_max-sessions_help':
      '개요 그래프에 표시할 최대 세션 수입니다(1~100).',
    'setting_turns-per-session_label': '세션당 턴 수',
    'setting_turns-per-session_help': '세션당 표시할 최근 턴 수입니다(1~20).',
    'setting_color-by_label': '색상 기준',
    'setting_color-by_help':
      '노드 색상을 유형별 또는 실시간 상태별로 표시할지 선택합니다.',
    'setting_color-by_type': '노드 유형',
    'setting_color-by_status': '실시간 상태',
    kind_task: '작업',
    kind_session: '세션',
    kind_turn: '턴',
    kind_tool: '도구 호출',
    kind_subagent: '하위 에이전트',
    kind_more: '이전 단계',
    status_running: '실행 중',
    status_waiting: '대기 중',
    status_queued: '대기열에 있음',
    status_done: '완료',
    status_failed: '실패',
    status_cancelled: '취소됨',
    status_idle: '유휴',
    ui_empty: '아직 표시할 수 있는 에이전트 활동이 없습니다.',
    ui_filter_all: '모든 노드',
    ui_filter_active: '활성 항목만',
    ui_zoom_in: '확대',
    ui_zoom_out: '축소',
    ui_node_count: '노드 {{count}}개',
    ui_earlier_steps: '이전 단계: +{{count}}',
    ui_click_to_show: '클릭하여 펼치기',
    state_truncated: '그래프가 잘렸습니다(노드 한도: {{count}}).',
    help_collapsed:
      '완료된 턴은 접힌 상태로 시작합니다. 노드를 펼쳐 단계를 확인하세요.',
    error_no_permission: '그래프에 에이전트 세션 읽기 권한이 필요합니다.',
    error_no_task_permission: '그래프에 작업 읽기 권한이 필요합니다.',
    error_load_failed: '그래프에서 원본을 열지 못했습니다. 다시 시도하세요.',
    error_source_unavailable: '원본 개체를 사용할 수 없습니다.',
    aria_graph_region: '에이전트 그래프 패널',
    aria_graph_canvas: '에이전트 그래프 다이어그램',
    aria_toggle_active: '활성 노드 필터 전환',
    aria_toggle_color: '노드 색상 모드 전환',
    aria_zoom_in: '그래프 확대',
    aria_zoom_out: '그래프 축소',
    aria_select_node: '{{label}} 노드 검사',
    aria_node_details: '선택한 노드 세부 정보',
    aria_open_source: '원본 개체 열기',
    aria_settings_region: '에이전트 그래프 설정',
  },
  extAgentSessionInspector: {
    card_name: '인스펙터',
    card_summary: '엄격한 시크릿 마스킹이 적용된 세션 통계 및 진단 도구입니다.',
    card_description:
      'Rox가 에이전트 세션에 대해 기록한 내용을 보여 줍니다. 턴과 단계별로 그룹화된 이벤트, 이벤트별 실패 위치, 토큰·캐시·지연 시간·모델 시간·도구 시간에 대한 턴별 통계를 확인할 수 있습니다. 시크릿은 UI와 내보내기에서 숨겨지며 타인의 세션에는 액세스할 수 없습니다.',
    help_overview:
      '액세스할 수 있는 모든 에이전트 세션 옆에서 인스펙터를 여세요. 이벤트와 통계 사이를 전환하거나, 이벤트 유형으로 필터링해 실패를 찾거나, 마스킹된 진단 JSON을 내보낼 수 있습니다.',
    listing_task:
      '에이전트 세션의 실패를 진단하고 턴별 토큰 및 지연 시간 통계를 검사합니다.',
    listing_example:
      '3턴 세션을 "tool"로 필터링하여 실패한 호출을 찾고 해당 턴과 단계 계보를 검사합니다.',
    listing_first_run: '인스펙터 열기',
    cap_events_log:
      '유형 필터 및 실패 위치 찾기가 포함된 턴·단계별 이벤트 로그',
    cap_statistics:
      '턴별 통계: 토큰, 캐시 적중률, 첫 토큰 지연 시간, 모델 및 도구 시간',
    cap_redacted_export: 'UI 및 JSON 진단 내보내기에서의 다층 시크릿 마스킹',
    keyword_inspector: '인스펙터',
    keyword_diagnostics: '진단',
    keyword_statistics: '통계',
    panel_inspector: '인스펙터',
    panel_settings: '인스펙터',
    action_open_inspector: '인스펙터에서 열기',
    action_export: '진단 내보내기',
    action_locate_failure: '실패 위치 찾기',
    command_export_diagnostics: '세션 진단 내보내기',
    tool_inspect_session_title: '세션 진단 검사',
    perm_sessions_read_reason:
      '이미 열 수 있는 세션의 마스킹된 이벤트와 통계를 표시합니다.',
    'setting_default-view_label': '기본 탭',
    'setting_default-view_help':
      '인스펙터를 열 때 이벤트 또는 통계 중 어느 탭으로 시작할지 선택합니다.',
    'setting_extra-redaction-patterns_label': '추가 마스킹 패턴',
    'setting_extra-redaction-patterns_help':
      '호스트 마스킹 규칙 위에 추가로 적용되는 정규식 패턴이며 기본 규칙을 끌 수는 없습니다.',
    view_events: '이벤트',
    view_statistics: '통계',
    filter_type: '유형별 필터',
    filter_failures_only: '실패만 보기',
    status_ok: '정상',
    status_running: '실행 중',
    status_failed: '실패',
    status_cancelled: '취소됨',
    ui_turn_step: '턴 {{turn}} · 단계 {{step}}',
    ui_ancestry: '턴 {{turn}} / 단계 {{step}}',
    ui_open_session_first: '이벤트와 통계를 검사하려면 에이전트 세션을 여세요.',
    ui_no_events: '이 세션에 기록된 일치 이벤트가 없습니다.',
    col_turn: '턴',
    col_steps: '단계',
    col_tokens: '토큰',
    col_cache: '캐시',
    col_first_token: '첫 토큰',
    col_model_ms: '모델',
    col_tool_ms: '도구',
    col_errors: '오류',
    toast_export_ready:
      '마스킹된 진단 JSON을 다운로드하려면 세션에서 인스펙터를 여세요.',
    redacted: '[숨김]',
    help_redaction:
      '시크릿, 헤더, 원본 도구 인수 및 메타데이터는 화면과 내보내기에서 숨겨집니다.',
    error_no_access: '이 세션에 대한 액세스 권한이 없습니다.',
    error_no_permission: '인스펙터에 에이전트 세션 읽기 권한이 필요합니다.',
    aria_inspector_region: '세션 인스펙터 패널',
    aria_settings_region: '세션 인스펙터 설정',
    aria_view_tabs: '인스펙터 보기',
    aria_tab_events: '세션 이벤트 표시',
    aria_tab_statistics: '세션 통계 표시',
    aria_locate_failure: '첫 번째 실패 이벤트로 이동',
    aria_export_diagnostics: '마스킹된 진단 JSON 내보내기',
    aria_failures_only: '실패한 이벤트만 표시',
    aria_select_event: '턴 {{turn}} 단계 {{step}}의 {{type}} 이벤트 선택',
    aria_event_detail: '선택한 이벤트 세부 정보 및 계보',
    aria_stats_table: '턴별 세션 통계',
  },
  extAgentTerminals: {
    card_name: '에이전트 터미널',
    card_summary: '에이전트의 터미널을 확인하고 직접 제어합니다.',
    card_description:
      '도구 호출 사이에도 열려 있는 터미널을 에이전트에 제공하고 세션 옆 탭으로 표시합니다. 출력을 지켜보고 제어권을 가져오거나 명령을 중지할 수 있습니다. 다른 프로필에서는 스트림을 볼 수 없습니다.',
    help_passwords:
      '에이전트가 비밀번호를 입력하도록 두지 마세요. 직접 입력하세요.',
    listing_first_run: '에이전트 터미널 열기',
    panel_terminals: '에이전트 터미널',
    panel_settings: '에이전트 터미널 설정',
    action_take_over: '제어권 가져오기',
    action_stop: '중지',
    adapter_terminal: '에이전트 터미널 PTY 실행기 어댑터',
    tool_open_title: '터미널 열기',
    tool_send_title: '터미널로 보내기',
    tool_read_title: '터미널 출력 읽기',
    tool_signal_title: '터미널에 시그널 보내기',
    tool_close_title: '터미널 닫기',
    tool_list_title: '터미널 목록 보기',
    perm_sessions_read_reason:
      '터미널을 활성 세션 및 소유자 프로필과 연결합니다.',
    perm_process_launch_reason: '세션 머신에서 셸을 시작합니다.',
    'setting_max-agent-terminals_label': '최대 열린 터미널 수',
    'setting_max-read-bytes_label': '최대 읽기 버퍼(바이트)',
    'setting_idle-silence-ms_label': '유휴 무출력 구간(ms)',
    'setting_timeout-ms_label': '명령 대기 제한 시간(ms)',
    setting_cols_label: '터미널 열 수',
    setting_rows_label: '터미널 행 수',
    badge_agent_control: '에이전트 제어',
    badge_user_control: '사용자 제어',
    label_terminal_output: '터미널 출력',
    state_no_terminals: '이 세션에 활성 터미널이 없습니다.',
    toast_stopped: '터미널이 중지되었습니다.',
    error_taken_over:
      '사용자가 이 터미널을 제어 중입니다. 에이전트는 읽기만 할 수 있습니다.',
    error_limit: '터미널 한도에 도달했습니다. 먼저 하나를 닫으세요.',
    error_not_found: '터미널을 찾지 못했습니다.',
  },
  extAgentTraces: {
    card_name: '에이전트 트레이스',
    card_summary:
      '시크릿 마스킹이 적용된 도구 호출, 대기, 오류 및 하위 에이전트 타임라인입니다.',
    card_description:
      '에이전트가 각 턴에서 도구 호출, 사용자 대기, 오류 및 하위 에이전트에 시간을 어디에 쓰는지 확인합니다. 스팬을 필터링하고, 가장 긴 중첩 호출을 찾아내고, 턴을 비교하며, 마스킹된 OTLP JSON 또는 HTML로 내보낼 수 있습니다.',
    help_overview:
      '볼 수 있는 모든 에이전트 세션에서 트레이스 패널을 열어 단계별 합계를 검사하고, 가장 느린 중첩 호출을 찾고, 민감 정보가 제거된 타임라인을 내보내세요.',
    listing_task:
      '에이전트 턴이 도구, 대기, 오류 및 하위 에이전트에 시간을 어떻게 썼는지 검사합니다.',
    listing_example:
      '겹치는 세 개의 도구 호출 중 가장 느린 호출을 찾고 마스킹된 트레이스 스냅샷을 내보냅니다.',
    listing_first_run: '에이전트 트레이스 열기',
    cap_waterfall: '단계별 내역과 구간 합집합이 포함된 턴 워터폴',
    cap_slowest_call: '가장 긴 중첩 호출 자동 강조 표시',
    cap_redacted_export: 'UI, OTLP JSON 및 HTML 내보내기에서 시크릿 제거',
    keyword_traces: '트레이스',
    keyword_waterfall: '워터폴',
    keyword_otlp: 'otlp',
    panel_trace: '트레이스',
    panel_overview: '트레이스',
    panel_settings: '에이전트 트레이스',
    action_trace_session: '이 세션 추적',
    action_export_otlp: 'OTLP JSON 내보내기',
    action_export_html: 'HTML 스냅샷 내보내기',
    command_open_traces: '에이전트 트레이스 열기',
    tool_agent_traces_title: '에이전트 트레이스 검사',
    perm_sessions_read_reason:
      '타임라인을 구성하기 위해 열 수 있는 세션의 마스킹된 로그 투영을 읽습니다.',
    perm_network_connect_reason:
      '선택 사항: 마스킹된 OTLP 트레이스를 구성한 수집기 호스트로 전송합니다.',
    'setting_redaction-patterns_label': '추가 마스킹 패턴',
    'setting_redaction-patterns_help':
      '기본 시크릿 규칙 위에 추가되는 쉼표 또는 줄바꿈으로 구분된 정규식 패턴입니다.',
    'setting_export-includes-arguments_label': '내보내기에 마스킹된 인수 포함',
    'setting_export-includes-arguments_help':
      '기본값은 꺼짐입니다. 켜더라도 감지된 모든 시크릿은 [redacted]로 대체됩니다.',
    'setting_otlp-endpoint_label': 'OTLP/HTTP 트레이스 엔드포인트',
    'setting_otlp-endpoint_help':
      '자동 턴 내보내기를 위한 선택적 수집기 URL입니다.',
    'setting_auto-export_label': '완료된 턴 자동 내보내기',
    'setting_auto-export_help':
      '기본값은 꺼짐입니다. 선택적 network.connect 권한이 필요합니다.',
    phase_waiting: '사용자 대기 중',
    phase_startup: '시작 중',
    phase_compaction: '압축 중',
    phase_tools: '도구',
    phase_subagents: '하위 에이전트',
    phase_writing: '작성 중',
    phase_thinking: '생각 중',
    phase_model: '모델',
    filter_all: '전체',
    filter_tools: '도구',
    filter_subagents: '하위 에이전트',
    filter_waits: '대기',
    filter_errors: '오류',
    label_slowest: '가장 느린 호출',
    ui_turn_label: '턴 #{{index}}',
    ui_compare_none: '비교 안 함',
    ui_compare_heading: '턴 비교',
    ui_filter_placeholder: '스팬 필터링…',
    ui_open_session_first: '트레이스를 검사하려면 에이전트 세션을 여세요.',
    ui_no_turns: '이 세션에 아직 기록된 턴이 없습니다.',
    ui_timing_unavailable:
      '재생된 기록이 감지되어 스팬별 시간이 근사치일 수 있습니다.',
    help_redaction:
      'UI 보기와 내보내기에서는 키, 토큰 및 비밀번호가 [redacted]로 대체됩니다.',
    error_no_permission:
      '에이전트 트레이스에 에이전트 세션 읽기 권한이 필요합니다.',
    error_no_turn: '이 세션에는 해당 턴이 없습니다.',
    error_export_blocked:
      '자동 내보내기를 사용하려면 선택적 network.connect 권한이 필요합니다.',
    error_collector_failed: 'OTLP 수집기가 트레이스를 수락하지 않았습니다.',
    aria_traces_region: '에이전트 트레이스 패널',
    aria_overview_region: '에이전트 트레이스 개요',
    aria_settings_region: '에이전트 트레이스 설정',
    aria_select_turn: '턴 선택',
    aria_compare_turn: '비교할 턴 선택',
    aria_filter_query: '텍스트로 스팬 필터링',
    aria_filter_kind: '범주별로 스팬 필터링',
    aria_export_otlp: '마스킹된 OTLP JSON 내보내기',
    aria_export_html: '마스킹된 HTML 스냅샷 내보내기',
  },
  extCatalogSources: {
    card_name: '카탈로그 소스',
    card_summary:
      '서명된 외부 확장 프로그램 인덱스를 큐레이터 초안 대기열로 가져옵니다.',
    card_description:
      '큐레이터를 위해 서명된 서드파티 확장 프로그램 인덱스 소스를 추가합니다. 검증된 모든 항목은 큐레이터 검토용 초안으로만 준비되며 자동으로 게시되거나 직접 설치되지 않습니다. 이 확장 프로그램을 꺼도 기본 Rox 마켓플레이스는 계속 작동합니다.',
    help_overview:
      '각 소스 URL과 고정된 Ed25519 공개 키를 설정하세요. 서명이 유효하지 않거나 누락된 경우 초안이 생성되기 전에 거부됩니다.',
    listing_first_run: '큐레이터 초안 대기열 열기',
    panel_settings: '카탈로그 소스',
    panel_drafts: '큐레이터 초안(외부)',
    command_import: '서명된 인덱스를 큐레이터 초안으로 가져오기',
    tool_read_title: '카탈로그 소스 및 초안 목록 보기',
    perm_network_connect_reason:
      '서명된 인덱스 파일과 분리된 Ed25519 서명을 다운로드합니다.',
    perm_profile_read_reason:
      '구성된 외부 카탈로그 소스와 준비된 초안을 읽습니다.',
    perm_profile_write_reason:
      '외부 카탈로그 소스 정의와 고정된 공개 키를 저장합니다.',
    perm_catalog_propose_reason:
      '검증된 외부 확장 항목을 게시하거나 설치하지 않고 큐레이터 초안으로 제출합니다.',
    setting_sources_label: '서명된 인덱스 소스',
    setting_sources_help:
      '고정된 Ed25519 공개 키와 짝지어진 HTTPS 인덱스 URL 목록입니다.',
    setting_max_bytes_label: '최대 인덱스 크기(바이트)',
    setting_timeout_label: '가져오기 제한 시간(ms)',
    ui_draft_badge: '초안(큐레이터 검토 필요)',
    ui_no_drafts: '아직 준비된 외부 인덱스 초안이 없습니다',
    ui_source_hash: '콘텐츠 해시: {{hash}}',
    ui_import_requested:
      '서명된 인덱스 가져오기가 큐레이터 초안에 준비되었습니다',
    error_signature_invalid:
      '인덱스 서명이 고정된 키와 일치하지 않습니다. 아무것도 가져오지 않았습니다.',
    error_signature_missing:
      '인덱스에 분리된 서명이 없습니다. 아무것도 가져오지 않았습니다.',
    error_not_curator: '큐레이터만 외부 인덱스를 가져올 수 있습니다.',
    error_fetch_failed: '인덱스를 다운로드하지 못했습니다.',
    error_too_large: '인덱스가 허용된 최대 크기를 초과합니다.',
    diag_no_network:
      '네트워크 권한이 부여되지 않아 외부 인덱스 가져오기가 비활성화되었습니다.',
    diag_invalid_source_url:
      '구성된 소스 URL 중 하나 이상이 유효한 HTTPS 엔드포인트가 아닙니다.',
  },
  extChatStyling: {
    card_name: '대화 스타일링',
    card_summary:
      '라이트 및 다크 테마에서 Rox 디자인 토큰을 사용하는 복원 가능한 메시지·입력창·활동 스타일입니다.',
    card_description:
      'Rox 시맨틱 디자인 토큰만을 기반으로 사용자 메시지, 입력창, 도구 행 및 작업 표시기의 대체 스타일을 제공합니다. 라이트와 다크 테마 모두에서 작동하고 전환 시 초안 입력과 포커스를 유지하며, 끄면 즉시 기본 외관으로 복원됩니다.',
    help_overview:
      '시스템에서 동작 줄이기를 요청하면 애니메이션이 자동으로 꺼집니다. 비활성화하면 남은 속성 없이 기본 스타일로 복원됩니다.',
    listing_first_run: '대화 스타일링 미리 보기',
    panel_style_preview: '대화 스타일링 미리 보기',
    panel_settings: '대화 스타일링',
    command_toggle_styling: '대화 스타일링 전환',
    'setting_user-bubbles_label': '사용자 메시지에 말풍선 사용',
    setting_composer_label: '입력창 스타일',
    setting_composer_default: '표준',
    setting_composer_raised: '부각됨',
    'setting_tool-rows_label': '도구 호출 행',
    'setting_tool-rows_surface': '채워진 표면',
    'setting_tool-rows_outline': '윤곽선',
    'setting_tool-rows_plain': '일반',
    'setting_compact-work-rows_label': '간결한 작업 행',
    'setting_work-indicator_label': '작업 표시기',
    'setting_work-indicator_rox': '표준',
    'setting_work-indicator_grid': '격자',
    'setting_work-indicator_dots': '점',
    'setting_label-shimmer_label': '활성 작업 라벨에 반짝임 효과',
    'setting_code-chips_label': '윤곽선 인라인 코드 칩',
    ui_preview_user_msg: '초안 메시지 미리 보기',
    ui_preview_tool_row: '워크스페이스 검사 실행 중',
    error_variant_invalid:
      '유효하지 않은 스타일 변형이 거부되어 기본 대화 외관이 유지됩니다.',
    diag_variant_unmounted:
      '채팅 스타일링이 켜져 있지만 현재 연결된 채팅 루트가 없습니다.',
  },
  extComputerControl: {
    card_name: '컴퓨터 제어',
    card_summary:
      'macOS 또는 Windows에서 사용자가 선택한 창 하나에서 에이전트가 작업할 수 있게 합니다.',
    card_description:
      '에이전트는 사용자가 선택한 창 하나만 보고 조작할 수 있습니다. 비밀번호, 로그인 화면, 권한 요청 창 및 다른 모든 창에는 접근할 수 없습니다. 액세스를 해지하면 입력이 즉시 중지됩니다.',
    tool_act_title: '선택한 창 조작',
    adapter_desktop_title: '데스크톱 창 제어 어댑터',
    panel_settings: '컴퓨터 제어',
    perm_computer_control_reason:
      '사용자가 선택한 단일 창만 관찰하고 클릭이나 타이핑을 전송합니다.',
    perm_sessions_read_reason: '창 임대를 활성 에이전트 세션에 바인딩합니다.',
    perm_process_launch_reason:
      'macOS 또는 Windows에서 서명된 Rox 데스크톱 도우미를 시작합니다.',
    setting_system_input_label: '시스템 마우스 및 키보드 사용 요청 허용',
    setting_lease_label: '액세스 자동 종료 시간(분)',
    setting_max_hold_label: '최대 마우스 누름 유지 시간(ms)',
    setting_protected_apps_label:
      '에이전트가 절대 접근할 수 없는 추가 앱(쉼표로 구분)',
    setting_screenshot_edge_label: '스크린샷 최대 긴 변 길이(px)',
    picker_title: '에이전트용 창 선택',
    picker_empty: '지금 공유할 수 있는 창이 없습니다.',
    action_grant_window: '선택한 창 공유',
    action_revoke: '액세스 해지',
    action_stop: '컴퓨터 제어 중지',
    status_ready: '창 선택 준비됨',
    error_protected_surface: '이 창은 보호되어 있어 제어할 수 없습니다.',
    error_window_not_selected:
      '에이전트는 사용자가 선택한 창에서만 작업할 수 있습니다.',
    error_secure_field_focused:
      '비밀번호 입력란이 활성화된 동안 입력이 일시 중지됩니다.',
    error_lease_revoked: '액세스가 해지되었습니다. 창을 다시 선택하세요.',
    error_lease_expired: '액세스가 만료되었습니다. 창을 다시 선택하세요.',
    error_session_locked: '화면이 잠겨 있어 컴퓨터 제어가 일시 중지되었습니다.',
    error_helper_unavailable:
      '도우미가 실행되고 있지 않습니다. 확장 프로그램 설정을 여세요.',
    error_os_permission_missing:
      '시스템 설정에서 Rox 도우미에 손쉬운 사용 및 화면 기록 권한을 부여하세요.',
    error_unsupported_platform:
      '컴퓨터 제어는 macOS 및 Windows 데스크톱에서만 작동합니다.',
    help_undo:
      '이미 전달된 입력은 실행 취소할 수 없습니다. 다음 단계 전에 창 상태를 확인하세요.',
  },
  extConnectionsManager: {
    card_name: '연결',
    card_summary: '커넥터와 외부 MCP 서버를 관리합니다.',
    card_description:
      '연결된 앱과 사용자 지정 MCP 서버를 한 페이지에서 관리합니다. 서버를 추가하고, 테스트하고, 켜거나 끄고, 제거할 수 있습니다. 꺼져 있는 서버는 에이전트에 도구를 제공하지 않습니다.',
    help_overview:
      '확장 프로그램을 꺼도 저장된 MCP 서버는 설정에 유지됩니다. 서버를 제거하면 해당 OAuth 권한 부여가 삭제됩니다.',
    listing_first_run: 'MCP 서버 추가',
    page_connections_title: '연결',
    action_add: 'MCP 서버 추가',
    action_test: '연결 테스트',
    action_enable: '켜기',
    action_disable: '끄기',
    action_remove: '제거',
    tool_probe_title: 'MCP 서버 연결 테스트',
    tool_invoke_title: '관리되는 MCP 도구 호출',
    perm_connections_manage_reason:
      'MCP 서버를 조회, 추가, 활성화, 비활성화, 테스트 및 제거합니다.',
    perm_sessions_read_reason: '열린 세션의 연결 상태를 새로 고칩니다.',
    perm_network_connect_reason:
      '주소 가드와 조직 허용 목록을 통과한 저장된 서버를 점검합니다.',
    setting_allowed_hosts_label: '허용된 서버 호스트',
    setting_allowed_hosts_help:
      '쉼표로 구분된 호스트 패턴입니다(예: mcp.example.com, *.example.com). 비워 두면 Rox 주소 가드만 사용합니다.',
    setting_confirm_before_enable_label: '서버를 켜기 전에 확인',
    form_name_label: '서버 이름',
    form_url_label: '서버 URL',
    status_enabled: '켜짐',
    status_disabled: '꺼짐',
    test_ok: '연결되었습니다. 도구: {{count}}개',
    test_failed: '연결하지 못했습니다: {{reason}}',
    ui_empty: '아직 추가된 사용자 지정 MCP 서버가 없습니다.',
    ui_server_added: '{{name}} 서버를 추가했습니다.',
    error_host_not_allowed: '조직에서 이 주소를 허용하지 않습니다.',
    error_name_taken: '이 이름의 서버가 이미 존재합니다.',
    error_conflict: '목록이 변경되었습니다. 확인 후 다시 시도하세요.',
    error_invalid_draft: '서버 이름, URL 및 헤더를 확인하세요.',
    confirm_enable:
      '이 서버는 에이전트가 보낸 요청을 수신하게 됩니다. 켜시겠습니까?',
    diag_missing_permission:
      'MCP 서버를 관리하려면 connections.manage 권한을 부여하세요.',
  },
  extConnectorDingtalk: {
    card_name: 'DingTalk 업무 데이터',
    card_summary: 'dws를 통해 Rox에서 DingTalk 일정을 읽습니다.',
    card_description:
      '컴퓨터에서 dws가 사용하는 DingTalk 계정을 연결합니다. 에이전트가 계정에서 볼 수 있는 일정을 읽습니다. 인증이 거부되면 작업이 중지되며 Rox는 재시도하거나 새 로그인을 시작하지 않습니다. Rox는 dws를 설치하지 않습니다.',
    tool_run_title: 'DingTalk 일정 읽기',
    adapter_cli_title: 'dws 공급자 어댑터',
    setting_bin_dir_label: 'dws가 있는 폴더',
    setting_allow_changes_label: '변경 허용',
    setting_timeout_label: '명령 시간 제한(ms)',
    help_admin:
      '조직 관리자가 DingTalk 개발자 콘솔에서 CLI 액세스를 허용해야 합니다.',
    detail_connected_as: '{{name}}, {{corp}}(으)로 로그인됨',
    account_title: 'DingTalk 계정',
    status_connected: '연결됨',
    status_disconnected: '연결되지 않음',
    status_checking: '확인 중',
    status_unavailable: '사용 불가',
    action_connect: 'DingTalk 연결',
    action_sign_out: '로그아웃',
    action_retry: '다시 시도',
    action_cancel: '취소',
    action_open: '인증 페이지 열기',
    sign_out_body: '이 작업은 해당 컴퓨터의 터미널에서도 CLI를 로그아웃합니다.',
    perm_launch: '선택한 컴퓨터에서 공급업체 CLI인 dws를 실행합니다.',
    perm_read: '계정에서 볼 수 있는 데이터를 읽습니다.',
    perm_write: '사용자가 허용한 후 데이터를 변경합니다.',
    perm_connect: '계정을 로그인하고 로그아웃합니다.',
    help_shared:
      'CLI는 컴퓨터당 하나의 로그인을 유지합니다. Rox와 터미널이 이를 공유합니다.',
    help_disable:
      '확장 프로그램을 끄면 해당 도구, 가이드 및 계정 섹션이 제거됩니다. Rox 문서와 세션은 유지됩니다.',
    error_cli_missing:
      '이 컴퓨터에 dws가 설치되어 있지 않습니다. Rox는 이를 설치하지 않습니다. 직접 설치하거나 설정에서 폴더를 지정하세요.',
    error_cli_not_executable:
      'dws를 찾았지만 실행할 수 없습니다. 파일 권한을 확인하세요.',
    error_platform: '이 컴퓨터 플랫폼에서는 DingTalk이 지원되지 않습니다.',
    error_no_runtime: '먼저 이 확장 프로그램에 사용할 컴퓨터를 선택하세요.',
    error_signed_out:
      'DingTalk이 연결되어 있지 않습니다. 확장 프로그램 페이지에서 연결하세요.',
    error_unverified: 'DingTalk 로그인을 확인하지 못했습니다. 다시 시도하세요.',
    error_auth_denied:
      '인증이 거부되었습니다. 아무것도 기록되지 않았으며 새 로그인이 시작되지 않았습니다.',
    error_change_not_allowed:
      '이 작업은 데이터를 변경합니다. 이 확장 프로그램에서는 변경이 허용되지 않습니다.',
    error_command_failed: '명령 실행에 실패했습니다.',
    error_timeout: '명령이 제한 시간 내에 완료되지 않았습니다.',
    error_output_too_large: '명령이 1 MiB를 초과하는 출력을 반환했습니다.',
    error_revoked: '액세스가 해지되었습니다. 명령이 실행되지 않았습니다.',
  },
  extConnectorFeishu: {
    card_name: 'Feishu / Lark 문서',
    card_summary: 'lark-cli를 통해 Rox에서 Feishu 문서를 읽고 편집합니다.',
    card_description:
      '컴퓨터에서 lark-cli가 이미 사용 중인 Feishu 또는 Lark 계정을 연결합니다. 에이전트가 액세스할 수 있는 문서를 열고, 변경을 허용하면 편집할 수 있습니다. Rox는 lark-cli를 설치하지 않습니다.',
    tool_run_title: 'Feishu 문서 작업 실행',
    adapter_cli_title: 'lark-cli 공급자 어댑터',
    setting_bin_dir_label: 'lark-cli가 있는 폴더',
    setting_allow_changes_label: '변경 허용',
    setting_timeout_label: '명령 시간 제한(ms)',
    settings_link_app: '앱 연결',
    error_no_app:
      'lark-cli에 연결된 Feishu 앱이 없습니다. 먼저 앱을 연결하세요.',
    confirm_replace_app:
      '다른 앱을 연결하면 현재 lark-cli 구성과 로그인 정보가 대체됩니다.',
    account_title: 'Feishu 계정',
    status_connected: '연결됨',
    status_disconnected: '연결되지 않음',
    status_checking: '확인 중',
    status_unavailable: '사용 불가',
    action_connect: 'Feishu 연결',
    action_sign_out: '로그아웃',
    action_retry: '다시 시도',
    action_cancel: '취소',
    action_open: '인증 페이지 열기',
    sign_out_body: '이 작업은 해당 컴퓨터의 터미널에서도 CLI를 로그아웃합니다.',
    perm_launch: '선택한 컴퓨터에서 공급업체 CLI인 lark-cli를 실행합니다.',
    perm_read: '계정에서 볼 수 있는 데이터를 읽습니다.',
    perm_write: '사용자가 허용한 후 데이터를 변경합니다.',
    perm_connect: '계정을 로그인하고 로그아웃합니다.',
    help_shared:
      'CLI는 컴퓨터당 하나의 로그인을 유지합니다. Rox와 터미널이 이를 공유합니다.',
    help_disable:
      '확장 프로그램을 끄면 해당 도구, 가이드 및 계정 섹션이 제거됩니다. Rox 문서와 세션은 유지됩니다.',
    error_cli_missing:
      '이 컴퓨터에 lark-cli가 설치되어 있지 않습니다. Rox는 이를 설치하지 않습니다. 직접 설치하거나 설정에서 폴더를 지정하세요.',
    error_cli_not_executable:
      'lark-cli를 찾았지만 실행할 수 없습니다. 파일 권한을 확인하세요.',
    error_platform: '이 컴퓨터 플랫폼에서는 Feishu가 지원되지 않습니다.',
    error_no_runtime: '먼저 이 확장 프로그램에 사용할 컴퓨터를 선택하세요.',
    error_signed_out:
      'Feishu가 연결되어 있지 않습니다. 확장 프로그램 페이지에서 연결하세요.',
    error_unverified: 'Feishu 로그인을 확인하지 못했습니다. 다시 시도하세요.',
    error_auth_denied:
      '인증이 거부되었습니다. 아무것도 기록되지 않았으며 새 로그인이 시작되지 않았습니다.',
    error_change_not_allowed:
      '이 작업은 데이터를 변경합니다. 이 확장 프로그램에서는 변경이 허용되지 않습니다.',
    error_command_failed: '명령 실행에 실패했습니다.',
    error_timeout: '명령이 제한 시간 내에 완료되지 않았습니다.',
    error_output_too_large: '명령이 1 MiB를 초과하는 출력을 반환했습니다.',
    error_revoked: '액세스가 해지되었습니다. 명령이 실행되지 않았습니다.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary: 'tmeet를 통해 Rox에서 Tencent Meeting 일정을 확인합니다.',
    card_description:
      '컴퓨터에서 tmeet가 사용하는 Tencent Meeting 계정을 연결합니다. 에이전트가 사용자의 시간대로 당일 회의 목록을 표시합니다. 회의를 변경하려면 별도의 허용이 필요합니다. Rox는 tmeet를 설치하지 않습니다.',
    tool_run_title: 'Tencent Meeting 일정 조회 또는 업데이트',
    adapter_cli_title: 'tmeet 공급자 어댑터',
    setting_bin_dir_label: 'tmeet가 있는 폴더',
    setting_allow_changes_label: '변경 허용',
    setting_timeout_label: '명령 시간 제한(ms)',
    setting_time_zone_label: '회의 목록 시간대',
    detail_connected_as: '{{name}}(으)로 로그인됨',
    help_tz: '시간은 Rox 프로필의 시간대로 표시됩니다.',
    account_title: 'Tencent Meeting 계정',
    status_connected: '연결됨',
    status_disconnected: '연결되지 않음',
    status_checking: '확인 중',
    status_unavailable: '사용 불가',
    action_connect: 'Tencent Meeting 연결',
    action_sign_out: '로그아웃',
    action_retry: '다시 시도',
    action_cancel: '취소',
    action_open: '인증 페이지 열기',
    sign_out_body: '이 작업은 해당 컴퓨터의 터미널에서도 CLI를 로그아웃합니다.',
    perm_launch: '선택한 컴퓨터에서 공급업체 CLI인 tmeet를 실행합니다.',
    perm_read: '계정에서 볼 수 있는 데이터를 읽습니다.',
    perm_write: '사용자가 허용한 후 데이터를 변경합니다.',
    perm_connect: '계정을 로그인하고 로그아웃합니다.',
    help_shared:
      'CLI는 컴퓨터당 하나의 로그인을 유지합니다. Rox와 터미널이 이를 공유합니다.',
    help_disable:
      '확장 프로그램을 끄면 해당 도구, 가이드 및 계정 섹션이 제거됩니다. Rox 문서와 세션은 유지됩니다.',
    error_cli_missing:
      '이 컴퓨터에 tmeet가 설치되어 있지 않습니다. Rox는 이를 설치하지 않습니다. 직접 설치하거나 설정에서 폴더를 지정하세요.',
    error_cli_not_executable:
      'tmeet를 찾았지만 실행할 수 없습니다. 파일 권한을 확인하세요.',
    error_platform:
      '이 컴퓨터 플랫폼에서는 Tencent Meeting이 지원되지 않습니다.',
    error_no_runtime: '먼저 이 확장 프로그램에 사용할 컴퓨터를 선택하세요.',
    error_signed_out:
      'Tencent Meeting이 연결되어 있지 않습니다. 확장 프로그램 페이지에서 연결하세요.',
    error_unverified:
      'Tencent Meeting 로그인을 확인하지 못했습니다. 다시 시도하세요.',
    error_auth_denied:
      '인증이 거부되었습니다. 아무것도 기록되지 않았으며 새 로그인이 시작되지 않았습니다.',
    error_change_not_allowed:
      '이 작업은 데이터를 변경합니다. 이 확장 프로그램에서는 변경이 허용되지 않습니다.',
    error_command_failed: '명령 실행에 실패했습니다.',
    error_timeout: '명령이 제한 시간 내에 완료되지 않았습니다.',
    error_output_too_large: '명령이 1 MiB를 초과하는 출력을 반환했습니다.',
    error_revoked: '액세스가 해지되었습니다. 명령이 실행되지 않았습니다.',
  },
  extConnectorWecom: {
    card_name: 'WeCom 디렉터리',
    card_summary: 'wecom-cli를 통해 Rox에서 WeCom 디렉터리의 동료를 찾습니다.',
    card_description:
      '컴퓨터에서 wecom-cli가 사용하는 WeCom 봇을 연결합니다. 에이전트가 이름으로 디렉터리를 검색하여 해당 인원의 부서와 직책을 표시합니다. Rox는 wecom-cli를 설치하지 않습니다.',
    tool_run_title: 'WeCom 디렉터리 검색',
    adapter_cli_title: 'wecom-cli 공급자 어댑터',
    setting_bin_dir_label: 'wecom-cli가 있는 폴더',
    setting_allow_changes_label: '변경 허용',
    setting_timeout_label: '명령 시간 제한(ms)',
    help_no_revoke:
      'wecom-cli는 인증을 해지할 수 없습니다. 연결을 끊으면 Rox의 모든 명령이 즉시 차단됩니다. 컴퓨터의 CLI 로그인은 직접 제거할 때까지 유지됩니다.',
    action_disconnect: '연결 끊기',
    action_change_bot: '봇 변경',
    account_title: 'WeCom 계정',
    status_connected: '연결됨',
    status_disconnected: '연결되지 않음',
    status_checking: '확인 중',
    status_unavailable: '사용 불가',
    action_connect: 'WeCom 연결',
    action_sign_out: '로그아웃',
    action_retry: '다시 시도',
    action_cancel: '취소',
    action_open: '인증 페이지 열기',
    sign_out_body: '이 작업은 해당 컴퓨터의 터미널에서도 CLI를 로그아웃합니다.',
    perm_launch: '선택한 컴퓨터에서 공급업체 CLI인 wecom-cli를 실행합니다.',
    perm_read: '계정에서 볼 수 있는 데이터를 읽습니다.',
    perm_write: '사용자가 허용한 후 데이터를 변경합니다.',
    perm_connect: 'WeCom 계정을 연결하고 연결을 끊습니다.',
    help_shared:
      'CLI는 컴퓨터당 하나의 로그인을 유지합니다. Rox와 터미널이 이를 공유합니다.',
    help_disable:
      '확장 프로그램을 끄면 해당 도구, 가이드 및 계정 섹션이 제거됩니다. Rox 문서와 세션은 유지됩니다.',
    error_cli_missing:
      '이 컴퓨터에 wecom-cli가 설치되어 있지 않습니다. Rox는 이를 설치하지 않습니다. 직접 설치하거나 설정에서 폴더를 지정하세요.',
    error_cli_not_executable:
      'wecom-cli를 찾았지만 실행할 수 없습니다. 파일 권한을 확인하세요.',
    error_platform: '이 컴퓨터 플랫폼에서는 WeCom이 지원되지 않습니다.',
    error_no_runtime: '먼저 이 확장 프로그램에 사용할 컴퓨터를 선택하세요.',
    error_signed_out:
      'WeCom이 연결되어 있지 않습니다. 확장 프로그램 페이지에서 연결하세요.',
    error_unverified: 'WeCom 로그인을 확인하지 못했습니다. 다시 시도하세요.',
    error_auth_denied:
      '인증이 거부되었습니다. 아무것도 기록되지 않았으며 새 로그인이 시작되지 않았습니다.',
    error_change_not_allowed:
      '이 작업은 데이터를 변경합니다. 이 확장 프로그램에서는 변경이 허용되지 않습니다.',
    error_command_failed: '명령 실행에 실패했습니다.',
    error_timeout: '명령이 제한 시간 내에 완료되지 않았습니다.',
    error_output_too_large: '명령이 1 MiB를 초과하는 출력을 반환했습니다.',
    error_revoked: '액세스가 해지되었습니다. 명령이 실행되지 않았습니다.',
  },
  extControlPackage: {
    card_name: '제어 인수 테스트 패키지',
    card_summary:
      '호스트 확장성을 검증하기 위한 명령, 사이드 패널 및 이벤트 핸들러가 포함된 테스트 전용 패키지입니다.',
    card_description:
      '호스트 측 예외 처리 없이 표준 Rox Extension SDK를 통해 연결됩니다. 큐레이션된 50개 카탈로그 적응 항목에서는 제외됩니다.',
    listing_task:
      '명령, 패널 및 이벤트 등록, 권한 확인 및 깔끔한 해제를 검증합니다.',
    listing_example:
      '제어 핑 명령을 실행하고 사이드 패널을 검사하며 이벤트를 두 번 전달한 뒤 패키지를 끕니다.',
    listing_first_run: '제어 핑 실행',
    cap_command: '명령 팔레트 동작 1개 등록',
    cap_panel: '문서 및 작업에 사이드 패널 1개 렌더링',
    cap_event: 'object.opened 및 notification.received를 멱등적으로 처리',
    command_ping: '제어: 핑 검사 실행',
    command_ping_keyword: '제어 핑 인수 테스트',
    panel_title: '제어 패키지 상태',
    panel_no_target: '활성 개체 없음',
    panel_target_label: '대상',
    panel_ping_count_label: '완료된 핑',
    panel_last_marker_label: '마지막 마커',
    panel_event_count_label: '고유 이벤트',
    panel_none: '없음',
    perm_tasks_read_reason:
      '호스트 권한 적용을 증명하기 위해 제어 핑 명령 중 제한된 작업 목록을 읽습니다.',
    setting_marker_prefix_label: '마커 접두사',
    setting_marker_prefix_help:
      '확장 프로그램 저장소의 핑 마커에 기록되는 접두사입니다.',
    toast_ping_done: '제어 핑 {{marker}}(작업 {{count}}개)',
    diag_not_active: '제어 패키지가 활성화되어 있지 않습니다.',
    diag_permission_missing: '필수 tasks.read 기능이 부여되지 않았습니다.',
  },
  extConversationGroups: {
    card_name: '대화 그룹',
    card_summary:
      '대화를 정렬하고 접을 수 있는 섹션으로 그룹화하며 허용된 일괄 작업을 실행합니다.',
    card_description:
      '수동 순서 지정, 정렬 모드 및 접을 수 있는 섹션으로 대화를 정리합니다. 항목별 권한을 확인하면서 선택한 대화에 일괄 작업을 실행하고 부분 결과를 보고합니다. 순서는 프로필별로 재시작 후에도 유지됩니다.',
    help_overview:
      '정렬 순서를 수동으로 전환해 대화를 원하는 순서로 드래그하거나, 여러 대화를 선택해 일괄 작업을 실행하세요.',
    listing_first_run: '대화 그룹 열기',
    panel_groups: '대화 그룹',
    panel_settings: '대화 그룹',
    action_bulk: '대화 일괄 작업',
    command_collapse_all: '모든 대화 섹션 접기',
    perm_sessions_read_reason:
      '정렬 및 그룹화를 위해 열 수 있는 대화 목록을 불러옵니다.',
    perm_sessions_write_reason:
      '권한이 있는 선택 대화를 보관, 복원 또는 표시합니다.',
    perm_profile_read_reason:
      '저장된 순서, 사용자 지정 그룹 및 접힌 섹션을 활성 프로필 범위로 지정합니다.',
    'setting_sort-mode_label': '정렬 순서',
    'setting_sort-mode_manual': '수동',
    'setting_sort-mode_recent': '최근 순',
    'setting_sort-mode_waiting': '대기 시간 긴 순',
    'setting_sort-mode_created': '생성일 순',
    'setting_group-by_label': '그룹화 기준',
    'setting_group-by_none': '없음',
    'setting_group-by_status': '상태',
    'setting_group-by_type': '유형',
    'setting_group-by_custom': '사용자 지정 그룹',
    'setting_confirm-bulk_label': '일괄 작업 실행 전 확인',
    ui_result_partial:
      '완료 {{done}}개, 거부 {{refused}}개, 변경 없음 {{unchanged}}개',
    ui_ungrouped: '그룹 없음',
    ui_empty: '이 섹션에 대화가 없습니다',
    error_no_permission: '이 대화를 수정할 수 없습니다.',
    error_order_not_saved: '대화 순서를 저장하지 못했습니다.',
    diag_missing_sessions_read:
      '대화 목록을 불러오려면 대화 그룹에 sessions.read 권한이 필요합니다.',
    diag_missing_sessions_write:
      'sessions.write 권한이 해지되어 일괄 작업을 사용할 수 없습니다.',
  },
  extConversationTitles: {
    card_name: '대화 흐름 연동 제목',
    card_summary:
      '수동 제목은 유지하면서 주제가 바뀔 때 자동 제목을 새로 고칩니다.',
    card_description:
      '대화 주제가 바뀌면 model.call과 sessions.rename을 사용해 프롬프트에 맞춰 자동 제목을 업데이트합니다. 적절한 제목은 그대로 유지되며 수동으로 편집한 제목은 절대 덮어쓰지 않습니다.',
    help_overview:
      "확장 프로그램을 꺼도 현재 제목은 모두 유지되며 기본 첫 메시지 이름 지정이 계속 작동합니다. 자동 업데이트를 막으려면 '이 제목 유지'를 사용하세요.",
    listing_first_run: '지금 대화 제목 새로 고침',
    command_refresh_title: '지금 제목 새로 고침',
    keyword_title: '제목',
    keyword_rename: '이름 바꾸기',
    action_pin_title: '이 제목 유지',
    panel_settings: '대화 흐름 연동 제목',
    perm_sessions_read_reason:
      '제목을 업데이트해야 하는지 판단하기 위해 프롬프트 메시지를 읽습니다.',
    perm_sessions_write_reason: '제목이 자동 생성된 대화의 이름을 변경합니다.',
    perm_model_call_reason:
      '주제가 바뀔 때 빠른 모델에 간결한 제목을 요청합니다.',
    'setting_target-words_label': '목표 제목 길이(단어 수)',
    'setting_target-words_help': '비CJK 제목의 목표 단어 수입니다(1~20).',
    'setting_target-cjk-characters_label': '목표 제목 길이(CJK 글자 수)',
    'setting_target-cjk-characters_help':
      'CJK 제목의 목표 글자 수입니다(2~40).',
    'setting_max-input-bytes_label': '최대 프롬프트 입력(바이트)',
    'setting_max-input-bytes_help':
      '이 JSON 바이트 제한을 초과하는 대화는 잘리지 않고 건너뜁니다.',
    'setting_max-output-tokens_label': '최대 출력 토큰',
    'setting_max-output-tokens_help':
      '제목 모델 응답의 토큰 상한입니다(8~128).',
    'setting_timeout-ms_label': '모델 제한 시간(ms)',
    'setting_timeout-ms_help':
      '제목 생성 호출 1회의 최대 대기 시간입니다(1000~60000 ms).',
    setting_scope_label: '제목 새로 고침 대상',
    setting_scope_help:
      '클래식 채팅만 포함할지, 클래식 채팅과 에이전트 세션을 모두 포함할지 선택합니다.',
    setting_scope_classic: '클래식 AI 채팅만',
    setting_scope_all: '클래식 AI 채팅 및 에이전트 세션',
    'setting_min-prompts-before-retitle_label':
      '자동 새로 고침 전 최소 프롬프트 수',
    'setting_min-prompts-before-retitle_help':
      '자동 주제 변경 검사를 실행하기 전에 필요한 사용자 프롬프트 수입니다.',
    ui_pinned_badge: '제목 고정됨(수동)',
    ui_generated_badge: '자동 제목',
    ui_title_updated: '제목을 "{{title}}"(으)로 업데이트했습니다',
    ui_title_unchanged: '현재 제목이 여전히 주제와 일치합니다.',
    ui_title_pinned_toast: '자동 업데이트에서 제목을 잠갔습니다.',
    ui_diag_ok: '대화 흐름 연동 제목이 정상 작동 중입니다.',
    error_title_pinned:
      '이 제목은 수동으로 편집되어 자동으로 덮어쓰지 않습니다.',
    error_input_too_large:
      '프롬프트가 바이트 제한을 초과하여 제목이 변경되지 않았습니다.',
    error_not_admitted:
      'AI 사용 할당량에 도달해 자동 제목 기능이 일시 중지되었습니다.',
    error_empty_title: '모델이 비어 있거나 유효하지 않은 제목을 반환했습니다.',
    error_permission_denied:
      '필수 권한(sessions.read, sessions.write, model.call)이 없습니다.',
    error_invalid_settings: '제목 생성 설정이 허용 범위를 벗어났습니다.',
  },
  extDeepseekChatImport: {
    card_name: 'DeepSeek 채팅 가져오기',
    card_summary:
      'DeepSeek 내보내기 ZIP 파일을 선택한 워크스페이스에 업로드합니다.',
    card_description:
      'DeepSeek 웹사이트에서 내보낸 채팅을 가져옵니다. 각 대화는 원래 제목, 질문, 추론 과정, 링크 및 답변과 함께 Rox 채팅으로 생성됩니다. 같은 아카이브를 다시 가져와도 중복되지 않습니다.',
    help_overview: '확장 프로그램을 꺼도 가져온 채팅은 유지됩니다.',
    listing_first_run: 'DeepSeek 채팅 가져오기',
    command_open_import: 'DeepSeek 채팅 가져오기',
    panel_import_title: 'DeepSeek 채팅 가져오기',
    page_settings_title: 'DeepSeek 채팅 가져오기',
    tool_import_status_title: 'DeepSeek 가져오기 상태',
    perm_files_read_reason: '사용자가 선택한 내보내기 ZIP 아카이브를 읽습니다.',
    perm_documents_write_reason:
      '선택한 워크스페이스에 가져온 각 대화마다 채팅 하나를 만듭니다.',
    setting_max_sessions_label: '가져오기당 최대 대화 수',
    setting_max_upload_bytes_label: '최대 아카이브 크기(바이트)',
    setting_max_entry_bytes_label: '최대 항목 크기(바이트)',
    setting_max_zip_entries_label: '최대 ZIP 항목 수',
    setting_max_title_chars_label: '최대 채팅 제목 길이',
    dialog_file: '내보내기 파일',
    dialog_target: '워크스페이스',
    dialog_import: '가져오기',
    dialog_progress: '가져오는 중 {{done}}/{{total}}',
    dialog_result:
      '{{imported}}개 가져옴. 이미 가져온 항목: {{existing}}개. 건너뜀: {{skipped}}개.',
    error_too_large: '아카이브가 크기 제한을 초과합니다.',
    error_unsafe_path:
      '아카이브에 아카이브 외부 경로의 파일이 포함되어 있습니다. 아무것도 가져오지 않았습니다.',
    error_unreadable_archive: '읽을 수 있는 ZIP 아카이브 파일이 아닙니다.',
    error_missing_manifest: '아카이브에 manifest.json이 없습니다.',
    error_missing_index: '아카이브에 chat_session_index.json이 없습니다.',
    error_unsupported_version: '이 내보내기 버전은 지원되지 않습니다.',
    error_no_conversations: '내보내기 파일에 대화가 없습니다.',
    error_target_not_found: '선택한 워크스페이스가 더 이상 존재하지 않습니다.',
    error_busy: '다른 가져오기가 실행 중입니다.',
    error_cancelled: '가져오기가 취소되었습니다.',
  },
  extExternalTaskboard: {
    card_name: '외부 작업 보드',
    card_summary:
      '프로젝트의 GitHub, GitLab, Gitea, Linear 및 Jira 이슈를 목록과 칸반 보드로 봅니다.',
    card_description:
      '외부 트래커 하나를 프로젝트에 연결하고 페이지 매김, 캐싱 및 동기화 상태와 함께 목록이나 칸반 보드 레이아웃으로 이슈를 확인합니다. 연결된 계정을 전환하면 이전 캐시 항목이 즉시 모두 삭제됩니다. v0.1에서는 읽기 전용입니다.',
    help_overview:
      '이 버전은 외부 이슈를 수정하지 않고 읽기만 합니다. 계정을 전환하면 이전 계정의 캐시된 데이터가 삭제됩니다.',
    listing_first_run: '외부 작업 보드 열기',
    panel_board: '외부 작업',
    panel_settings: '외부 작업 보드',
    action_link_source: '외부 트래커 연결',
    command_refresh: '외부 작업 보드 새로 고침',
    keyword_taskboard: '작업 보드',
    keyword_kanban: '칸반',
    tool_list_title: '캐시된 외부 트래커 이슈 목록 보기',
    adapter_source_title: '외부 트래커 HTTP 어댑터',
    perm_tasks_read_reason:
      '외부 트래커를 연결하기 위해 프로젝트 작업 메타데이터를 읽습니다.',
    perm_sessions_read_reason:
      '프로젝트의 에이전트 세션에 캐시된 외부 작업을 제공합니다.',
    perm_connections_use_reason:
      '사용자가 선택한 트래커 연결을 사용하여 외부 이슈를 읽습니다.',
    perm_network_connect_reason:
      '허용된 트래커 호스트(GitHub, GitLab, Gitea, Linear, Jira)의 공식 API를 호출합니다.',
    setting_source_label: '트래커',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'GitHub 리포지토리(owner/repo)',
    'setting_gitlab-project_label': 'GitLab 프로젝트(host/group/project)',
    'setting_gitea-repo_label': 'Gitea 리포지토리(host/owner/repo)',
    'setting_linear-team-key_label': 'Linear 팀 키',
    'setting_jira-base-url_label':
      'Jira 사이트 URL(https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Jira 프로젝트 키',
    'setting_default-layout_label': '기본 레이아웃',
    layout_list: '목록',
    layout_board: '칸반 보드',
    'setting_cache-ttl-minutes_label': '캐시 TTL(분)',
    'setting_max-pages-per-sync_label': '동기화당 최대 페이지 수',
    category_backlog: '백로그',
    category_todo: '할 일',
    category_in_progress: '진행 중',
    category_in_review: '검토 중',
    category_done: '완료',
    status_idle: '유휴',
    status_syncing: '{{page}}페이지 동기화 중',
    status_ok: '동기화됨(이슈 {{count}}개, {{pages}}페이지)',
    status_partial: '부분 동기화됨(이슈 {{count}}개)',
    status_stale: '캐시된 데이터 표시 중(오래됨)',
    status_error: '동기화 실패',
    error_AUTH_REQUIRED: '트래커 계정을 다시 연결하세요.',
    error_HOST_NOT_GRANTED:
      '이 호스트에 대한 액세스 권한이 부여되지 않았습니다.',
    error_RATE_LIMITED:
      '트래커 요청 한도에 도달했습니다. {{seconds}}초 후에 다시 시도하세요.',
    error_PAGINATION_LOOP:
      '트래커가 동일한 페이지 매김 커서를 반복 반환하여 로드를 중지했습니다.',
    error_JIRA_URL_INVALID: 'Jira URL은 HTTPS atlassian.net 주소여야 합니다.',
    error_permission_denied: '확장 프로그램에 작업 액세스 권한이 없습니다.',
    ui_empty: '아직 캐시된 외부 이슈가 없습니다.',
  },
  extGitWorktrees: {
    card_name: 'Git 워크트리',
    card_summary: '세션에서 Git 워크트리를 만들고 전환합니다.',
    card_description:
      '새 브랜치에서의 작업을 요청하면 에이전트가 별도의 Git 워크트리를 만들어 그곳에서 작업을 계속하고 원본 체크아웃으로 돌아올 수 있습니다. 현재 체크아웃은 그대로 유지됩니다.',
    help_overview:
      '확장 프로그램을 끄면 도구가 제거됩니다. 기존 워크트리와 브랜치는 유지됩니다.',
    panel_settings: 'Git 워크트리 설정',
    adapter_worktree: '공유 Git 워크트리 실행기 어댑터',
    tool_enter_title: 'Git 워크트리 진입',
    tool_exit_title: 'Git 워크트리 나가기',
    card_worktree_result: 'Git 워크트리 상태',
    badge_worktree_created: '워크트리 생성됨',
    badge_worktree_entered: '워크트리 진입됨',
    label_path: '경로',
    label_branch: '브랜치',
    label_base_commit: '기준 커밋',
    perm_sessions_read_reason:
      '세션 리포지토리 루트와 워크트리 상태를 읽습니다.',
    perm_sessions_write_reason: '이 세션을 워크트리 안팎으로 이동합니다.',
    perm_process_launch_reason:
      '워크트리를 생성하고 목록을 조회하기 위해 머신에서 Git을 실행합니다.',
    perm_files_write_reason:
      '리포지토리의 .agents/worktrees 아래에 새 체크아웃을 기록합니다.',
    setting_directory_label: '리포지토리 내 워크트리 폴더',
    'setting_name-prefix_label': '생성된 이름의 접두사',
    'setting_retain-on-archive_label': '세션 보관 시 워크트리 유지',
    'setting_timeout-ms_label': 'Git 명령 제한 시간(ms)',
    'setting_max-output-bytes_label': '최대 Git 출력(바이트)',
    error_already_exists:
      '이 이름의 브랜치나 폴더가 이미 존재합니다. 다른 이름을 선택하거나 기존 워크트리에 진입하세요.',
    error_not_found: '이 리포지토리에 해당 이름의 워크트리가 없습니다.',
    error_not_entered: '이 세션은 워크트리 내부에 있지 않습니다.',
    error_invalid_argument:
      '워크트리 이름 또는 시작 리비전이 유효하지 않습니다.',
    error_command_failed:
      'Git에서 오류가 보고되었습니다. 지금까지 생성된 브랜치와 폴더는 유지됩니다.',
    error_timeout:
      'Git이 제한 시간 내에 완료되지 않았습니다. 다시 시도하기 전에 리포지토리를 확인하세요.',
    error_executor_unavailable:
      '이 세션에 연결된 머신이 없습니다. 워크트리를 사용하려면 설정에서 머신을 페어링하세요.',
  },
  extGithubAgent: {
    card_name: '에이전트용 GitHub',
    card_summary:
      '허용된 리포지토리를 연결하고 이슈나 풀 리퀘스트를 선택해 컨텍스트를 에이전트에 전달합니다.',
    card_description:
      '허용한 리포지토리의 이슈와 풀 리퀘스트를 표시합니다. 입력창에서 항목을 선택하거나 선택한 diff 조각을 에이전트 세션에 첨부할 수 있습니다. 리포지토리 허용을 해지하면 검색과 캐시에서 즉시 제거됩니다.',
    help_overview:
      '설정에서 하나 이상의 리포지토리를 허용하세요. 캐시된 이슈와 풀 리퀘스트는 15분마다 동기화되며 허용 목록 범위 내로 유지됩니다.',
    listing_first_run: 'GitHub 항목 열기',
    panel_items: 'GitHub',
    panel_settings: '에이전트용 GitHub',
    action_attach_selection: 'diff 조각 첨부',
    command_pick_item: 'GitHub 이슈 또는 풀 리퀘스트 선택',
    keyword_github: 'github',
    keyword_pr: '풀 리퀘스트',
    tool_list_items_title: 'GitHub 이슈 및 풀 리퀘스트 목록 보기',
    tool_get_item_title: 'GitHub 이슈 또는 풀 리퀘스트 열기',
    tool_send_diff_title: '에이전트에 diff 조각 보내기',
    perm_sessions_read_reason:
      '이슈와 풀 리퀘스트를 연결하기 위해 활성 에이전트 세션을 읽습니다.',
    perm_sessions_start_reason:
      '선택한 이슈, 풀 리퀘스트 또는 diff 조각으로 에이전트 실행을 시작합니다.',
    perm_connections_use_reason:
      '연결된 GitHub 계정을 통해 이슈와 풀 리퀘스트를 읽습니다.',
    perm_network_connect_reason:
      'api.github.com의 GitHub REST API를 호출합니다.',
    'setting_allowed-repos_label': '허용된 리포지토리',
    'setting_allowed-repos_help':
      'owner/repo 항목의 명시적 목록입니다. 비어 있으면 아무것도 동기화하지 않습니다.',
    'setting_sync-issues_label': '이슈 동기화',
    'setting_sync-pull-requests_label': '풀 리퀘스트 동기화',
    'setting_max-diff-lines_label': '최대 diff 조각 줄 수',
    'setting_max-diff-lines_help':
      '첨부되는 diff 조각 하나에 포함되는 최대 줄 수입니다(20~500).',
    ui_empty_allowlist:
      '아직 허용된 리포지토리가 없습니다. 설정에서 리포지토리를 추가하세요.',
    ui_empty_items: '허용된 리포지토리에 캐시된 이슈나 풀 리퀘스트가 없습니다.',
    ui_revoke_repo: '리포지토리 해지',
    ui_send_to_agent: '에이전트에 보내기',
    ui_refresh: '새로 고침',
    ui_diff_attached:
      '{{repo}}#{{number}}에서 {{file}}:{{start}}-{{end}} 첨부됨',
    error_github_not_linked: '먼저 설정에서 GitHub 계정을 연결하세요.',
    error_repository_not_allowed: '이 리포지토리는 허용 목록에 없습니다.',
    error_rate_limited:
      'GitHub 요청 한도에 도달했습니다. 동기화가 자동으로 재개됩니다.',
    error_permission_denied: '확장 프로그램에 이 작업에 대한 권한이 없습니다.',
    diag_no_repos_allowed:
      '허용된 리포지토리가 없습니다. owner/repo 항목을 하나 이상 추가하세요.',
    diag_connection_missing:
      'GitHub 연결 또는 네트워크 액세스 권한이 부여되지 않았습니다.',
  },
  extGitlabMergeRequests: {
    card_name: 'GitLab 패널',
    card_summary: '세션 옆에서 병합 요청 변경 사항과 검사를 확인합니다.',
    card_description:
      '대화 옆에 GitLab 병합 요청을 띄워 두고 상태, 파이프라인 작업 및 현재 HEAD의 diff를 확인합니다. 작업을 격리하기 위해 별도 워크트리에서 세션을 시작할 수 있습니다.',
    help_readonly:
      '버전 1은 읽기 전용입니다. 댓글, 승인 및 병합은 GitLab에서 진행하세요.',
    listing_first_run: 'GitLab 병합 요청 패널 열기',
    panel_gitlab_mr: 'GitLab 병합 요청',
    panel_settings: 'GitLab 패널 설정',
    action_open_mr: '병합 요청 열기',
    action_start_worktree: '워크트리에서 세션 시작',
    action_connect_gitlab: 'GitLab 연결',
    perm_sessions_read_reason:
      '이 세션의 도구 결과에서 병합 요청 링크를 찾습니다.',
    perm_network_connect_reason:
      '지정한 GitLab 호스트에서 병합 요청, diff 및 파이프라인 작업을 읽습니다.',
    perm_secrets_use_reason:
      'GitLab 로그인에 불투명 자격 증명 참조를 사용합니다. 토큰은 암호화되어 저장되며 절대 노출되지 않습니다.',
    setting_hosts_label: 'GitLab 호스트',
    setting_hosts_help:
      '자체 호스팅 호스트를 이름으로 추가하세요(예: gitlab.example.com).',
    'setting_timeout-ms_label': '요청 제한 시간(ms)',
    'setting_max-output-bytes_label': '최대 응답 크기(바이트)',
    'setting_status-batch-size_label': '상태 조회 배치 크기',
    'setting_max-concurrent-requests_label': '최대 동시 요청 수',
    label_ci_checks: 'CI 검사',
    label_changed_files: '변경된 파일',
    state_no_mr_linked: '이 세션에 아직 연결된 GitLab 병합 요청이 없습니다.',
    error_unauthenticated:
      'GitLab이 {{host}}의 로그인을 거부했습니다. GitLab을 다시 연결하세요.',
    error_unavailable: '{{host}}의 GitLab이 응답하지 않습니다.',
    error_worktree_unavailable:
      '워크트리 공급자를 사용할 수 없습니다. Git 워크트리를 활성화하거나 다시 시도하세요.',
    error_not_found: '이 병합 요청이 존재하지 않거나 계정에서 볼 수 없습니다.',
    error_stale:
      '병합 요청이 변경되었습니다. 새 HEAD를 불러오려면 새로 고치세요.',
    error_too_large:
      'diff가 너무 커서 여기에 표시할 수 없습니다. GitLab에서 여세요.',
    error_host_not_configured:
      '{{host}}이(가) GitLab 호스트 목록에 없습니다. 확장 프로그램 설정에서 추가하세요.',
    error_host_conflict: '{{host}}은(는) 이미 GitHub 연동에서 사용 중입니다.',
  },
  extImBots: {
    card_name: 'Feishu/Lark 및 QQ 봇',
    card_summary:
      '메시징 봇을 Rox 에이전트에 연결합니다. 각 채팅은 고유한 세션을 갖습니다.',
    card_description:
      'Feishu, Lark 및 QQ 봇을 원하는 만큼 만드세요. 각 봇은 고유한 불투명 시크릿 참조, 액세스 규칙 및 에이전트를 갖습니다. 모든 봇의 각 채팅은 별도의 기록을 유지하며, 중복 전달이 발생해도 두 번째 답변을 생성하지 않습니다.',
    tool_im_reply_title: '봇 답장 보내기',
    adapter_platform_title: 'IM 봇 플랫폼 어댑터',
    perm_external_connect_reason:
      '각 봇에 대해 메시징 플랫폼과의 연결을 유지합니다.',
    perm_secret_store_reason:
      '값을 읽지 않고 불투명 참조를 통해 각 봇의 시크릿을 적용합니다.',
    perm_sessions_read_reason: '각 봇 채팅에 바인딩된 세션을 검사합니다.',
    perm_sessions_start_reason:
      '선택한 에이전트가 각 봇의 수신 메시지를 처리하도록 합니다.',
    setting_dedup_hours_label: '이벤트 중복 제거 보존 시간(시간)',
    setting_live_channels_label: '실시간 Feishu/Lark 및 QQ 채널 사용',
    page_title: '봇',
    action_add: '봇 추가',
    action_check: '설정 확인',
    action_remove: '봇 제거',
    field_platform: '플랫폼',
    field_app_id: '애플리케이션 ID',
    field_secret: '애플리케이션 시크릿',
    field_access: '봇과 대화할 수 있는 사용자',
    field_access_owner: '나만',
    field_access_everyone: '접근할 수 있는 모든 사용자',
    field_agent: '에이전트',
    state_running: '연결됨',
    state_stopped: '중지됨',
    state_failed: '연결 실패',
    state_simulator: '로컬 시뮬레이터',
    error_conflict: '이 애플리케이션 ID의 봇이 이미 존재합니다.',
    error_configuration: '봇 설정이 불완전합니다.',
    error_unavailable: '이 플랫폼은 사용할 수 없습니다.',
    error_live_disabled:
      '실시간 채널이 꺼져 있습니다. 로컬 시뮬레이터만 실행됩니다.',
    error_uncertain:
      '답변이 전달되지 않았을 수 있습니다. 다시 보내기 전에 채팅을 확인하세요.',
    error_permission: '이 봇의 전송 기능이 꺼져 있습니다.',
    help_sessions:
      '각 봇의 각 채팅에는 고유한 세션이 있습니다. 처음부터 다시 시작하려면 채팅에서 /new를 보내세요.',
  },
  extInteractiveAnswers: {
    card_name: '대화형 답변',
    card_summary: '에이전트 답장 안에 차트와 선택형 질문을 표시합니다.',
    card_description:
      '에이전트가 검증된 뷰에서 렌더링한 차트나 선택형 질문으로 답변합니다. 사용자의 선택은 에이전트에 한 번 전달됩니다. 이 확장 프로그램이 꺼져 있을 때도 모든 카드에 텍스트 버전이 제공됩니다.',
    help_text_version:
      '카드 아래의 텍스트 버전을 열면 카드 없이 동일한 내용을 읽을 수 있습니다.',
    tool_present_title: '대화형 답변 표시',
    perm_sessions_read_reason: '카드가 포함된 에이전트 세션을 읽습니다.',
    perm_sessions_write_reason: '선택한 답변을 에이전트에 다시 보냅니다.',
    'setting_allow-charts_label': '차트 허용',
    'setting_allow-charts_help':
      '끄면 에이전트가 차트 대신 텍스트와 표로 답변합니다.',
    'setting_allow-choices_label': '선택형 질문 허용',
    'setting_allow-choices_help':
      '끄면 에이전트가 텍스트로 질문하고 사용자가 답장으로 답변합니다.',
    error_invalid_input:
      '이 카드는 거부되었습니다. 콘텐츠가 유효하지 않습니다.',
    error_policy_denied: '확장 프로그램 설정에서 이 카드 유형이 꺼져 있습니다.',
    error_too_late: '에이전트가 더 이상 이 답변을 기다리지 않습니다.',
    error_permission_revoked:
      '답변을 보낼 수 없습니다. 확장 프로그램의 세션 쓰기 권한이 해제되었습니다.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: '키로 Linear 이슈를 찾아 카드로 엽니다.',
    card_description:
      'Linear의 공식 MCP 서버를 통해 Linear 계정을 사용합니다. 키로 이슈를 요청하면 제목, 상태 및 담당자가 포함된 카드를 받습니다. 이 버전에서는 읽기 전용입니다.',
    help_overview:
      '확장 프로그램을 꺼도 Linear 연결은 유지됩니다. 설정 → 연동에서 연결을 끊을 수 있습니다.',
    listing_first_run: 'Linear 이슈 열기',
    tool_find_issue_title: '키로 Linear 이슈 찾기',
    page_settings_title: 'Linear',
    action_open_issue: 'Linear 이슈 열기',
    action_open_in_linear: 'Linear에서 열기',
    perm_connections_use_reason:
      '승인한 공식 MCP 연결을 통해 Linear를 호출합니다.',
    perm_sessions_read_reason:
      '세션이 닫히거나 새로 고쳐질 때 캐시된 이슈 상태를 삭제합니다.',
    perm_network_connect_reason:
      'mcp.linear.app의 Linear 호스팅 MCP 엔드포인트에 연결합니다.',
    setting_issue_card_fields_label: '이슈 카드 표시 필드',
    setting_issue_card_fields_help:
      '표시할 필드의 쉼표로 구분된 목록입니다: state, assignee, priority, labels.',
    field_state: '상태',
    field_assignee: '담당자',
    field_priority: '우선순위',
    status_connected: '연결됨',
    error_not_connected:
      'Linear가 연결되어 있지 않습니다. 설정 → 연동에서 연결하세요.',
    error_consent_revoked: '이 확장 프로그램의 Linear 액세스가 해지되었습니다.',
    error_issue_not_found: '계정에서 이 키의 이슈를 볼 수 없습니다.',
    error_invalid_key: 'ENG-123과 같은 키를 입력하세요.',
    error_admin_approval_required:
      'Linear 워크스페이스에서 이 앱에 대한 관리자 승인이 필요합니다.',
    error_upstream_unavailable: '현재 Linear MCP 서버를 사용할 수 없습니다.',
  },
  extMachineFiles: {
    card_name: '머신 파일',
    card_summary:
      '머신에서 허용한 디렉터리의 파일을 탐색하고 업로드하고 이름을 바꿉니다.',
    card_description:
      'Rox 컴퓨터나 페어링된 머신에서 허용한 단일 디렉터리 내부의 파일을 다룹니다. 이어받기가 가능한 청크 단위로 파일을 업로드하고, 이름을 바꾸고, 열고, 세션의 에이전트에 파일을 전달할 수 있습니다.',
    help_grant:
      '디렉터리 하나를 선택하세요. 확장 프로그램은 그 바깥의 어떤 항목도 읽거나 변경할 수 없습니다.',
    listing_first_run: '머신 파일 열기',
    panel_machine_files: '머신 파일',
    panel_session_files: '세션 파일',
    panel_settings: '머신 파일 설정',
    action_open: '파일 열기',
    action_rename: '이름 바꾸기',
    action_send_to_agent: '에이전트에 보내기',
    action_upload: '업로드',
    command_open: '머신 파일 열기',
    adapter_files: '머신 파일 실행기 어댑터',
    perm_sessions_read_reason: '파일 첨부를 받을 세션을 확인합니다.',
    perm_sessions_write_reason:
      '편집할 수 있는 세션의 프롬프트에 선택한 파일을 첨부합니다.',
    perm_files_read_reason:
      '허용된 디렉터리 목록을 불러오고 선택한 파일을 엽니다.',
    perm_files_write_reason:
      '허용된 디렉터리에서 파일을 업로드하고, 항목 이름을 바꾸고, 폴더를 만듭니다.',
    'setting_show-hidden_label': '숨김 파일 표시',
    'setting_chunk-size-bytes_label': '업로드 청크 크기',
    'setting_start-in-session-workspace_label':
      '세션 워크스페이스에서 세션 탭 열기',
    state_empty_directory: '이 디렉터리는 비어 있습니다.',
    toast_renamed: '파일 이름을 변경했습니다.',
    toast_attached_to_agent: '파일을 에이전트 세션에 첨부했습니다.',
    error_path_escape: '이 경로는 허용된 디렉터리 밖에 있습니다.',
    error_grant_revoked: '이 디렉터리에 대한 액세스가 해지되었습니다.',
    error_name_exists: '이 이름의 항목이 이미 존재합니다.',
    error_invalid_name: '이 이름은 사용할 수 없습니다.',
    error_machine_offline: '머신이 오프라인 상태입니다.',
    error_permission_denied: '이 작업을 수행하려면 권한이 필요합니다.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Notion 페이지를 첨부하고 채팅에서 블록을 읽습니다.',
    card_description:
      'Notion의 공식 MCP 서버를 통해 Notion 계정을 사용합니다. 페이지를 첨부한 뒤 해당 블록에 대해 질문할 수 있습니다. Rox는 첨부한 페이지만 읽으며 페이지 콘텐츠를 저장하지 않습니다.',
    help_overview:
      'Notion 페이지를 Rox 문서로 복사하려면 설정 → 연동에서 가져오기를 사용하세요.',
    listing_first_run: 'Notion 페이지 첨부',
    action_attach_page: 'Notion 페이지 첨부',
    action_open_in_notion: 'Notion에서 열기',
    action_remove: '제거',
    tool_read_block_title: 'Notion 블록 읽기',
    page_settings_title: 'Notion',
    settings_attached_pages: '첨부된 페이지',
    ui_no_attached_pages: '아직 첨부된 Notion 페이지가 없습니다.',
    perm_connections_use_reason:
      '승인한 공식 MCP 연결을 통해 Notion을 호출합니다.',
    perm_sessions_read_reason: '세션이 닫힐 때 캐시된 세션 핸들을 삭제합니다.',
    perm_network_connect_reason:
      'mcp.notion.com의 Notion 호스팅 MCP 엔드포인트에 연결합니다.',
    setting_max_block_bytes_label: '최대 블록 크기(바이트)',
    setting_max_block_bytes_help:
      '단일 블록 읽기에서 반환되는 텍스트의 상한입니다(1024~65536).',
    error_not_connected:
      'Notion이 연결되어 있지 않습니다. 설정 → 연동에서 연결하세요.',
    error_consent_revoked: '이 확장 프로그램의 Notion 액세스가 해지되었습니다.',
    error_page_not_found:
      '이 페이지를 찾을 수 없거나 연결과 공유되지 않았습니다.',
    error_page_not_attached: '읽기 전에 페이지를 먼저 첨부하세요.',
    error_block_too_large: '이 블록은 제한 크기를 초과합니다.',
    error_upstream_unavailable: '현재 Notion MCP 서버를 사용할 수 없습니다.',
  },
  extOfficeReadonly: {
    card_name: 'Office 문서(읽기 전용)',
    card_summary:
      '원본 파일을 수정하지 않고 DOCX, XLSX 및 PPTX 파일을 미리 봅니다.',
    card_description:
      '편집이 비활성화되고 동기화 세션이 없는 Word(DOCX), Excel(XLSX), PowerPoint(PPTX) 문서용 읽기 전용 뷰어를 추가합니다. 원본 파일은 절대 변경되지 않습니다. 지원되지 않는 플랫폼에서는 PDF 또는 다운로드 대체 모드가 열립니다.',
    help_overview:
      '읽기 전용 모드에서는 원본 파일에 다시 쓰거나 공동 편집 세션을 시작하지 않습니다.',
    listing_first_run: '로컬 Office 파일을 읽기 전용으로 미리 보기',
    action_open: '읽기 전용으로 열기',
    panel_viewer: 'Office 읽기 전용 뷰어',
    command_open_file: '이 컴퓨터의 Office 파일 보기',
    panel_settings: 'Office 문서',
    tool_inspect_title: 'Office 파일 읽기 전용 검사',
    perm_documents_read_reason:
      '미리 보기를 위해 연 Office 문서의 바이트를 읽습니다.',
    perm_files_read_reason:
      '가져오거나 변경하지 않고 사용자가 선택한 로컬 Office 파일을 읽습니다.',
    setting_default_open_label: 'Office 파일 기본 열기 모드',
    setting_fallback_label: '지원되지 않는 플랫폼의 대체 모드',
    open_ask: '매번 묻기',
    open_readonly: '읽기 전용 미리 보기',
    open_editor: '전체 Rox 편집기',
    fallback_pdf: 'PDF 대체 보기 표시',
    fallback_download: '파일 다운로드 제공',
    badge_readonly: '읽기 전용',
    ui_fallback_banner: '대체 모드({{mode}}) 표시 중: {{reason}}',
    ui_source_hash: '원본 SHA-256: {{hash}}',
    ui_no_document:
      '읽기 전용으로 미리 볼 DOCX, XLSX 또는 PPTX 파일을 선택하세요.',
    error_unsupported_platform:
      '이 플랫폼에서는 기본 Office 뷰어를 실행할 수 없어 대체 모드가 활성화되었습니다.',
    error_unsupported_format: 'DOCX, XLSX 및 PPTX 파일만 지원됩니다.',
    error_render_failed:
      '뷰어가 이 문서를 렌더링하지 못해 대체 모드가 활성화되었습니다.',
    error_permission: '이 파일에 대한 읽기 권한이 부여되지 않았습니다.',
    diag_no_read_permission:
      'documents.read 및 files.read 권한이 모두 부여되지 않았습니다.',
  },
  extProjectMemory: {
    card_name: '프로젝트 메모리',
    card_summary:
      '프로젝트의 모든 에이전트가 공유하는 장기 프로젝트 지식을 출처와 함께 보관합니다.',
    card_description:
      '에이전트가 현재 프로젝트의 메모리에 사실, 결정 및 절차를 저장합니다. 각 기록은 출처와 작성자를 유지합니다. 같은 프로젝트의 모든 에이전트가 이를 조회할 수 있으며 다른 프로젝트에서는 절대 볼 수 없습니다. 삭제된 기록은 이후 모든 조회에서 제외됩니다.',
    help_overview:
      "에이전트에게 사실을 기억하도록 요청하거나 메시지에서 '프로젝트에 기억'을 사용하세요. 메모리는 프로젝트별로 엄격히 격리됩니다.",
    listing_first_run: '프로젝트 메모리 열기',
    panel_memory: '프로젝트 메모리',
    panel_settings: '프로젝트 메모리',
    action_remember: '프로젝트에 기억',
    tool_search_title: '프로젝트 메모리 검색',
    tool_add_title: '프로젝트 메모리 저장',
    tool_get_title: '프로젝트 메모리 기록 읽기',
    tool_forget_title: '프로젝트 메모리 기록 삭제',
    perm_sessions_read_reason:
      '현재 세션의 프로젝트를 확인하고 프로젝트 메모리 카탈로그를 연결합니다.',
    perm_documents_read_reason:
      '프로젝트 내에 메모리를 표시하기 위해 프로젝트 메타데이터를 읽습니다.',
    perm_messages_read_reason: '선택한 메시지 참조를 기록 출처로 캡처합니다.',
    'setting_inject-catalog_label': '에이전트 지침에 메모리 요약 추가',
    'setting_catalog-max-chars_label': '카탈로그 요약 크기 제한(글자 수)',
    'setting_catalog-max-chars_help':
      '에이전트 지침에 삽입되는 최대 글자 수입니다(500~3900).',
    'setting_agents-may-write_label': '에이전트의 기록 저장 허용',
    'setting_max-results_label': '기본 검색 결과 제한',
    'setting_max-results_help':
      '검색 호출당 기본적으로 반환되는 최대 기록 수입니다(5~100).',
    kind_fact: '사실',
    kind_preference: '선호',
    kind_decision: '결정',
    kind_procedure: '절차',
    kind_episode: '사례',
    kind_reference: '참조',
    ui_empty: '아직 프로젝트 메모리 기록이 없습니다.',
    ui_open_project_first: '프로젝트를 열어 해당 메모리를 확인하세요.',
    ui_delete_record: '기록 삭제',
    ui_source_label: '출처: {{source}}',
    error_project_context_required:
      '프로젝트 메모리를 사용하려면 프로젝트를 여세요.',
    error_name_exists: '이 이름의 기록이 프로젝트에 이미 존재합니다.',
    error_not_found_in_scope: '이 프로젝트에서 메모리 기록을 찾지 못했습니다.',
    error_secret_detected:
      '텍스트가 시크릿으로 보입니다. 아무것도 저장되지 않았습니다.',
    error_unsafe_content:
      '텍스트가 프롬프트 인젝션으로 보입니다. 아무것도 저장되지 않았습니다.',
    error_version_conflict:
      '기록이 동시에 변경되었습니다. 다시 읽고 재시도하세요.',
    error_permission_denied: '확장 프로그램에 이 작업에 대한 권한이 없습니다.',
  },
  extProviderLimits: {
    card_name: '공급자 한도',
    card_summary: '공급자별 남은 할당량, 출처 및 초기화 시간을 표시합니다.',
    card_description:
      '연결된 각 공급자의 할당량을 남은 비율, 측정 출처 및 초기화 시간과 함께 간결한 스트립에 나란히 표시합니다. 측정값이 없는 공급자는 임의로 0을 표시하지 않고 알 수 없음 값과 마지막 업데이트 시간을 표시합니다.',
    help_overview:
      "측정값을 받기 전까지 공급자는 '알 수 없음'으로 표시됩니다. API 자격 증명은 불투명 호스트 시크릿 참조로만 참조됩니다.",
    listing_first_run: '공급자 한도 스트립 열기',
    panel_limits: '공급자 한도',
    panel_settings: '공급자 한도',
    command_refresh: '공급자 한도 새로 고침',
    perm_connections_use_reason:
      '연결된 공급자 목록을 불러오고 할당량 스냅샷을 읽습니다.',
    perm_network_connect_reason:
      'api.deepseek.com에서 DeepSeek 계정 잔액을 읽습니다.',
    perm_secrets_use_reason:
      '호스트가 적용하는 불투명 시크릿 참조로 잔액 요청을 인증합니다. 확장 프로그램은 시크릿을 보지 못합니다.',
    setting_compact_window_label: '간결 보기 기간',
    setting_warn_at_label: '경고 임계값(%)',
    setting_deepseek_ref_label: 'DeepSeek 시크릿 참조',
    setting_deepseek_ref_help:
      'Rox에서 관리하는 불투명 시크릿 참조 ID입니다. 원본 키는 거부됩니다.',
    setting_deepseek_budget_label: 'DeepSeek 충전 예산(USD)',
    window_weekly: '주간',
    window_five_hour: '5시간',
    value_unknown: '알 수 없음',
    value_left: '{{percent}}% 남음',
    value_resets: '{{time}}에 초기화',
    value_last_update: '마지막 업데이트: {{time}}',
    value_never: '없음',
    value_source: '출처: {{source}}',
    level_normal: '정상',
    level_warn: '경고',
    level_critical: '위험',
    level_unknown: '알 수 없음',
    error_key_rejected: '공급자가 자격 증명을 거부했습니다.',
    error_no_permission:
      '이 공급자에 대한 네트워크 또는 시크릿 액세스 권한이 부여되지 않았습니다.',
    error_unreachable:
      '공급자가 응답하지 않습니다. 마지막으로 확인된 측정값을 표시합니다.',
    diag_no_permissions: '부여된 공급자 읽기 권한이 없습니다.',
    diag_raw_secret_rejected:
      '구성된 참조가 불투명한 시크릿 참조가 아니라 원본 API 키로 보입니다.',
    ui_refresh_done: '공급자 한도를 새로 고쳤습니다',
    ui_no_providers: '연결된 공급자가 구성되어 있지 않습니다',
  },
  extRalphLoops: {
    card_name: 'Ralph 루프',
    card_summary: '매 반복마다 새 하위 에이전트로 실행합니다.',
    card_description:
      '목표와 함께 Ralph 루프를 요청하세요. Rox는 각 라운드마다 목표와 직전의 제한된 보고서만 전달하여 새 에이전트를 시작합니다. 루프는 완료, 차단, 라운드 제한 도달 또는 조기 중지 시 종료됩니다.',
    help_overview:
      '완료 여부는 작업자 보고서를 기준으로 판단합니다. 각 라운드는 격리된 에이전트 세션을 시작하며 전역 라운드 예산에 포함됩니다.',
    listing_task: '새 에이전트로 Ralph 반복 실행',
    listing_example:
      '별도의 하위 에이전트 세션, 전역 예산 적용 및 조기 중지 기능으로 두 번의 명시적 패스를 실행합니다.',
    listing_cap_fresh_agent: '라운드마다 새 격리 하위 에이전트 세션 시작',
    listing_cap_budget: '전역 라운드 상한 및 크기 제한 인계 보고서',
    listing_cap_stop: '조기 중지 시 활성 라운드를 멈추고 후속 패스 방지',
    listing_first_run: '활성 Ralph 루프 중지',
    kw_ralph: 'ralph',
    kw_loop: '루프',
    kw_iteration: '반복',
    kw_stop: '중지',
    tool_ralph_title: 'Ralph 루프 실행',
    tool_ralph_report_title: 'Ralph 라운드 보고서 제출',
    command_stop_ralph: 'Ralph 루프 중지',
    panel_settings: 'Ralph 루프',
    perm_sessions_read_reason: '호출 세션 정보와 라운드 보고서를 읽습니다.',
    perm_sessions_start_reason:
      '구성된 한도까지 라운드당 새 에이전트 세션 하나를 시작합니다.',
    perm_sessions_write_reason:
      '이 루프가 시작한 활성 라운드 세션을 중지합니다.',
    perm_agents_delegate_reason:
      '현재 세션에서 격리된 반복 라운드를 위임합니다.',
    'setting_max-rounds_label': '라운드 제한',
    'setting_max-rounds_help':
      '기본 라운드 수이자 단일 요청이 요구할 수 있는 최대 상한입니다(1~256).',
    'setting_max-handoff-chars_label': '최대 인계 보고서 길이(글자 수)',
    'setting_max-handoff-chars_help':
      '연속된 라운드 사이에 전달되는 구조화 보고서의 최대 크기입니다.',
    'setting_max-result-chars_label': '최대 최종 결과 길이(글자 수)',
    'setting_max-result-chars_help': '직렬화된 최종 Ralph 결과의 상한입니다.',
    'setting_agent-id_label': '라운드 에이전트',
    'setting_agent-id_help': '비워 두면 호출 세션의 에이전트를 사용합니다.',
    ui_status_running: '실행 중({{rounds}}라운드)',
    ui_status_complete: '완료(라운드: {{rounds}})',
    ui_status_blocked: '차단됨(라운드: {{rounds}})',
    'ui_status_budget-limited': '라운드 한도 도달: {{rounds}}',
    ui_status_aborted: '{{rounds}}라운드에서 중지됨',
    'ui_status_round-failed': '{{rounds}}라운드가 보고서 없이 실패함',
    ui_agents_started: '시작된 새 세션: {{count}}개',
    ui_stop: '중지',
    ui_stop_requested: '활성 Ralph 루프 중지를 요청했습니다.',
    ui_no_active_run: '중지할 활성 Ralph 루프가 없습니다.',
    aria_ralph_card: 'Ralph 루프 실행 상태',
    aria_stop_ralph: '이 Ralph 루프 중지',
    aria_settings_page: 'Ralph 루프 설정',
    diag_sessions_read_missing: 'sessions.read 권한이 해지되었습니다.',
    diag_sessions_start_missing: 'sessions.start 권한이 해지되었습니다.',
    diag_sessions_write_missing: 'sessions.write 권한이 해지되었습니다.',
    diag_max_rounds_invalid: '라운드 제한은 1에서 256 사이의 정수여야 합니다.',
    error_round_failed: '{{round}}라운드가 보고서 없이 종료되었습니다.',
    error_invalid_result:
      '라운드가 스키마와 일치하지 않는 보고서를 반환했습니다.',
    error_args_invalid:
      '목표가 비어 있거나 라운드 한도가 1..{{max}} 범위를 벗어났습니다.',
    error_aborted: 'Ralph 루프가 중지되었습니다.',
  },
  extReadAloud: {
    card_name: '소리 내어 읽기',
    card_summary:
      '어시스턴트 답장 하나를 음성으로 듣고 언제든 재생을 중지합니다.',
    card_description:
      "완료된 어시스턴트 답장에 '소리 내어 읽기'와 '읽기 중지' 제어 버튼을 추가합니다. 선택한 단일 답장의 표시 텍스트만 합성기로 전송되며, 인접 메시지·코드 블록·표·도구 호출·추론·숨김 필드는 절대 전송되지 않습니다.",
    help_overview:
      '기기 음성은 음성 합성을 사용자 컴퓨터 내에서 처리합니다. Rox 클라우드 음성은 명시적 권한이 필요합니다.',
    listing_first_run: '현재 소리 내어 읽기 재생 중지',
    action_read: '소리 내어 읽기',
    action_stop: '읽기 중지',
    panel_settings: '소리 내어 읽기',
    tool_plan_title: '단일 메시지 음성 구간 계획',
    perm_messages_read_reason:
      '선택한 단일 어시스턴트 답장의 표시 텍스트를 읽습니다.',
    perm_connections_use_reason:
      '활성화된 경우 Rox 클라우드 음성으로 음성을 합성합니다.',
    setting_synthesizer_label: '음성 소스',
    setting_voice_label: '음성',
    setting_segment_seconds_label: '목표 구간 길이(초)',
    synth_device: '이 기기',
    synth_cloud: 'Rox 클라우드',
    error_permission:
      '읽기가 꺼져 있습니다. 선택한 답장에 대한 액세스를 허용하세요.',
    error_unavailable: '이 기기에서 사용할 수 있는 음성이 없습니다.',
    error_synthesis: '음성 합성에 실패했습니다. 다시 클릭하여 재시도하세요.',
    diag_missing_message_read:
      'messages.read 권한이 부여되지 않아 소리 내어 읽기에서 답장을 읽을 수 없습니다.',
    ui_stopped: '소리 내어 읽기가 중지되었습니다',
    ui_started: '답장을 소리 내어 읽는 중입니다',
  },
  extRussianGlossary: {
    card_name: '러시아어 해설',
    card_summary:
      '서드파티 확장 프로그램의 명령과 힌트를 원문과 러시아어로 비교해 주는 로컬 러시아어 용어집입니다.',
    card_description:
      '서드파티 확장 프로그램의 설명, 명령 및 힌트에 대해 영어 원문 옆에 로컬 러시아어 해설을 표시합니다. 명령어, 플래그, 경로 및 제품 이름은 그대로 유지됩니다. Rox 내장 러시아어는 이 확장 프로그램에 의존하지 않으며 로그, 필드, 메시지 또는 코드는 어떤 번역기로도 전송되지 않습니다.',
    help_overview:
      '이 확장 프로그램은 네트워크 권한을 전혀 선언하지 않습니다. 모든 용어집 조회는 프로필 내 로컬에서 처리됩니다.',
    listing_first_run: '러시아어 용어집 열기',
    panel_glossary: '러시아어 해설',
    panel_settings: '러시아어 해설',
    command_lookup: '러시아어 해설 찾기',
    tool_glossary_lookup_title: '러시아어 용어집 항목 찾기',
    setting_enabled_label: '서드파티 카드에 러시아어 해설 표시',
    'setting_show-original-first_label': '러시아어 문구보다 원문 먼저 표시',
    setting_preserve_label: '변경하지 않고 유지할 추가 이름',
    setting_preserve_help:
      '한 줄에 식별자 또는 브랜드 이름 하나씩 입력하세요(최대 2,000자).',
    ui_original_label: '원문',
    ui_russian_label: '러시아어 해설',
    ui_no_translation: '아직 로컬 러시아어 해설이 없습니다',
    ui_privacy_note:
      '로컬 용어집 전용: 네트워크 액세스 없음. 로그, 필드, 메시지 및 코드는 제외됩니다.',
    error_not_eligible:
      '제외된 소스: 로그, 양식 필드, 채팅 메시지 및 코드는 절대 번역되지 않습니다.',
    error_fragment_lost:
      '러시아어 문구에서 보호된 명령 또는 이름이 누락되어 거부되었습니다.',
    error_entry_too_long:
      '용어집 텍스트는 최대 2,400자까지 입력할 수 있습니다.',
    diag_disabled_by_setting:
      '확장 프로그램 설정에서 러시아어 해설이 일시 중지되어 있습니다.',
  },
  extSessionCollab: {
    card_name: '공유 세션',
    card_summary:
      '에이전트 세션에 대한 보기 전용, 제한된 쓰기 및 포크 공유 기능을 제공합니다.',
    card_description:
      '보기 전용 또는 제한된 쓰기 액세스로 팀원과 에이전트 세션을 공유하고, 팀원이 자신의 사본을 만들 수 있는지 여부를 별도로 제어합니다. 액세스를 해지하면 스트림이 즉시 닫히고 재진입이 차단됩니다.',
    help_overview:
      "소유한 세션에서 '협업'을 열어 뷰어 등급, 포크 허용 여부 및 감사 기록을 관리하세요. 확장 프로그램을 꺼도 기본 공유와 기존 사본은 유지되면서 협업 제어 기능만 제거됩니다.",
    listing_first_run: '공유 세션의 내 사본 만들기',
    action_collaborate: '협업',
    panel_collab: '세션 협업',
    panel_settings: '공유 세션',
    command_fork_session: '내 사본 만들기(세션 포크)',
    keyword_fork: '포크',
    keyword_share: '공유',
    tool_collab_status_title: '협업 상태 확인',
    perm_sessions_read_reason:
      '세션을 읽고 액세스 권한이 있는 사용자 목록을 확인합니다.',
    perm_sessions_write_reason:
      '공유 등급을 업데이트하거나 액세스를 해지하거나 제한된 쓰기 프롬프트를 제출합니다.',
    perm_sessions_start_reason:
      '포크가 허용된 경우 공유 세션의 내 사본을 만듭니다.',
    'setting_default-tier_label': '기본 액세스 등급',
    'setting_default-tier_help': '세션을 공유할 때의 초기 액세스 수준입니다.',
    'setting_allow-fork-by-default_label': '기본적으로 사본 만들기 허용',
    'setting_allow-fork-by-default_help':
      '새 공유에서 팀원이 완료된 기록을 포크할 수 있는지 여부입니다.',
    'setting_share-ttl-hours_label': '기본 공유 만료 시간(시간)',
    'setting_share-ttl-hours_help':
      '공유가 자동으로 만료되기까지의 시간입니다(0은 만료 없음, 최대 720).',
    'setting_max-active-shares_label': '세션당 최대 활성 공유 수',
    'setting_max-active-shares_help':
      '세션당 활성 협업자 수의 상한입니다(1~100).',
    tier_view: '보기 전용',
    tier_write: '제한된 쓰기',
    switch_fork: '사본 만들기 허용',
    action_grant: '액세스 공유',
    action_fork: '내 사본 만들기',
    action_revoke: '액세스 해지',
    ui_user_placeholder: '협업자 사용자 ID…',
    ui_user_aria: '협업자 사용자 ID',
    ui_shares_heading: '활성 협업자',
    ui_no_shares: '이 세션에 활성 공유가 없습니다.',
    ui_audit_heading: '액세스 감사 로그',
    ui_no_audit: '아직 기록된 감사 이벤트가 없습니다.',
    ui_open_session_first: '협업을 관리하려면 에이전트 세션을 여세요.',
    ui_fork_allowed_badge: '포크 허용',
    ui_fork_blocked_badge: '포크 비활성화',
    ui_diag_ok: '공유 세션이 정상 작동 중입니다.',
    error_write_refused: '이 공유는 보기 전용입니다.',
    error_fork_refused: '소유자가 사본 만들기를 허용하지 않았습니다.',
    error_revoked: '이 세션에 대한 액세스가 해지되었습니다.',
    error_expired: '이 공유가 만료되었습니다.',
    error_permission_denied: '협업에 필요한 세션 권한이 없습니다.',
    error_invalid_settings: '협업 설정이 허용 범위를 벗어났습니다.',
  },
  extSessionEnvironment: {
    card_name: '세션 환경',
    card_summary:
      '허용 목록의 SSH 호스트에서 선택한 디렉터리로 세션의 도구 호출을 실행합니다.',
    card_description:
      '에이전트 세션에 SSH 호스트 및 작업 디렉터리 선택기를 추가합니다. 호스트 별칭은 명시적으로 허용 목록에 등록하고 SSH 키를 고정해야 합니다. 연결이 끊어지면 도구 호출이 깔끔하게 실패하며 로컬 실행으로 절대 대체되지 않습니다.',
    help_overview:
      '설정에서 SSH 호스트 별칭과 SHA256 지문을 추가하세요. SSH 연결이 끊어져도 세션은 해당 호스트에 고정된 상태를 유지하며 다시 연결하거나 직접 해제할 때까지 실행을 거부합니다.',
    listing_first_run: '세션 환경 패널 검사',
    adapter_ssh_env: 'SSH 세션 환경 실행기',
    action_choose_env: 'SSH 환경 선택',
    panel_environment: '세션 환경',
    panel_settings: 'SSH 호스트',
    perm_sessions_read_reason:
      '활성 에이전트 세션과 해당 환경 선택을 읽습니다.',
    perm_sessions_write_reason:
      '선택한 SSH 호스트와 디렉터리를 세션에 기록합니다.',
    perm_process_launch_reason:
      '페어링된 데스크톱 머신에서 로컬 OpenSSH 클라이언트를 호출합니다.',
    perm_network_connect_reason: '허용 목록의 호스트에만 SSH 연결을 엽니다.',
    perm_files_read_reason: '요청 시 SSH 구성에서 호스트 별칭을 읽습니다.',
    setting_hosts_label: '허용된 SSH 호스트 별칭',
    setting_hosts_help:
      '선택할 수 있는 쉼표로 구분된 SSH 별칭입니다. 비워 두면 허용되지 않습니다.',
    setting_host_keys_label: '고정된 SSH 호스트 키',
    setting_host_keys_help: '세미콜론으로 구분된 host=SHA256:... 항목입니다.',
    setting_connect_timeout_label: '연결 제한 시간(ms)',
    label_local_machine: '로컬 머신',
    ui_host: '호스트: {{host}}',
    ui_cwd: '디렉터리: {{cwd}}',
    ui_status_connected: '연결됨',
    ui_status_disconnected: '연결 끊김(로컬 대체 없음)',
    ui_status_revoked: '임대 해지됨',
    error_unreachable:
      '{{host}}에 연결할 수 없습니다. 로컬에서 아무것도 실행되지 않았습니다.',
    error_host_key:
      '{{host}}의 SSH 키를 알 수 없거나 변경되었습니다. 먼저 지문을 확인하세요.',
    error_not_directory: '{{host}}에 해당 디렉터리가 없습니다.',
    error_unknown_host: '{{host}} 호스트가 허용 목록에 없습니다.',
    diag_no_hosts: '아직 허용 목록에 등록된 SSH 호스트가 없습니다.',
    diag_missing_ssh_perms:
      'SSH 실행 권한(process.launch / network.connect)이 부여되지 않았습니다.',
    ui_selected_toast: '세션 환경이 업데이트되었습니다',
  },
  extSessionHandoff: {
    card_name: '세션 인계',
    card_summary:
      '원본 링크와 함께 세션의 선택한 부분을 다른 에이전트나 머신으로 넘깁니다.',
    card_description:
      '다른 공급자나 머신의 새 세션에서 작업을 이어갑니다. 턴 범위를 선택하고 포함 및 제외 항목을 검토한 뒤 확인하세요. 다시 실행해도 중복이 생기지 않으며 자격 증명이나 권한 없는 파일은 항상 제외됩니다.',
    help_overview:
      '전송을 확인하기 전에 미리 보기에서 제외된 모든 자격 증명과 액세스할 수 없는 첨부 파일을 보여 줍니다.',
    listing_first_run: '세션 인계 시작',
    panel_handoff: '인계',
    panel_settings: '세션 인계',
    action_handoff_up_to_here: '여기까지 인계',
    command_start_handoff: '세션 범위 인계',
    keyword_handoff: '인계',
    keyword_transfer: '전달',
    tool_preview_title: '세션 인계 미리 보기',
    tool_start_title: '확인된 세션 인계 시작',
    perm_sessions_read_reason:
      '인계 문서를 작성하기 위해 원본 세션의 선택한 턴 범위를 읽습니다.',
    perm_sessions_start_reason:
      '선택한 에이전트나 머신에서 수신 세션을 엽니다.',
    perm_files_read_reason:
      '선택한 범위에서 열 수 있는 권한이 있는 파일을 첨부합니다.',
    'setting_default-target-agent_label': '기본 대상 에이전트',
    'setting_include-tool-output_label': '인계 문서에 도구 출력 포함',
    'setting_max-document-chars_label': '최대 인계 문서 크기(글자 수)',
    'setting_require-explicit-confirmation_label':
      '대상 세션 생성 전 명시적 확인 필요',
    preview_title: '인계 검토',
    preview_excluded: '제외됨',
    preview_confirm: '인계 확인',
    status_created: '인계됨',
    status_picked_up: '수신됨',
    status_failed: '수신되지 않음',
    card_from: '{{session}}에서 이어짐',
    card_to: '{{session}}에서 계속됨',
    excluded_credential: '자격 증명으로 보임',
    excluded_no_access: '이 파일에 액세스할 수 없음',
    excluded_too_large: '문서 크기 제한에 맞춰 잘림',
    error_confirmation_required:
      '인계하기 전에 사용자의 명시적 확인이 필요합니다.',
    error_permission_denied: '확장 프로그램에 이 인계에 대한 권한이 없습니다.',
  },
  extSessionResume: {
    card_name: '세션 재개',
    card_summary: '재시작으로 중단된 턴을 이어서 진행합니다.',
    card_description:
      '재시작으로 에이전트가 턴 도중 중단되면 Rox가 해당 턴을 자동으로 한 번 이어갑니다. 같은 턴이 두 번째 실패하면 무한 루프를 방지하기 위해 명시적인 수동 확인을 요청합니다.',
    help_overview:
      '자동 재개는 중단 연쇄당 최대 한 번 실행됩니다. 두 번째 실패 이후에는 어떤 세션을 계속할지 또는 닫을지 직접 선택할 수 있습니다.',
    listing_task: '재시작 후 중단된 턴 복구',
    listing_example:
      '중단된 턴을 자동으로 한 번 재개하고 두 번째 실패 후에는 확인을 요청합니다.',
    listing_cap_auto_once: '재시작 후 1회 자동 멱등 복구',
    listing_cap_no_loop:
      '두 번째 실패 시 명시적 수동 확인 필요(무한 루프 방지)',
    listing_cap_recovery_card:
      '선택한 세션을 계속하거나 닫을 수 있는 복구 카드',
    listing_first_run: '중단된 세션 계속하기',
    kw_resume: '재개',
    kw_recovery: '복구',
    kw_restart: '재시작',
    tool_resume_status_title: '세션 재개 상태',
    panel_recovery: '중단된 세션',
    panel_settings: '세션 재개',
    command_continue_interrupted: '중단된 세션 계속하기',
    perm_sessions_read_reason: '마지막 턴이 재시작으로 중단된 세션을 찾습니다.',
    perm_sessions_write_reason:
      '중단된 세션을 재개하기 위해 계속 프롬프트를 한 번 보냅니다.',
    setting_policy_label: '재시작 후 동작',
    setting_policy_help: '세션 턴이 처음 중단되었을 때 수행할 동작입니다.',
    setting_policy_resume: '자동으로 한 번 계속',
    setting_policy_ask: '계속하기 전에 묻기',
    setting_policy_off: '아무것도 하지 않음',
    'setting_repeat-policy_label': '두 번째 실패 후 동작',
    'setting_repeat-policy_help':
      '재개된 턴이 다시 중단되었을 때 수행할 동작입니다.',
    'setting_repeat-policy_ask': '명시적 확인 필요',
    'setting_repeat-policy_off': '중지 및 마커 지우기',
    setting_concurrency_label: '동시 복원 수',
    setting_concurrency_help:
      '동시에 재개되는 중단된 세션의 최대 수입니다(1~4).',
    'setting_selection-limit_label': '개별 선택 한도',
    'setting_selection-limit_help':
      '복구 카드에 개별적으로 표시되는 최대 세션 수입니다(1~50).',
    ui_card_title: '중단된 세션을 계속할까요?',
    ui_card_continue: '선택 항목 계속',
    ui_card_dismiss: '계속하지 않음',
    ui_no_interrupted: '복구를 기다리는 중단된 세션이 없습니다.',
    ui_resume_confirmed: '선택한 세션이 계속되도록 대기열에 추가되었습니다.',
    ui_resume_dismissed: '중단된 세션을 닫았습니다.',
    'ui_status_awaiting-decision': '확인 대기 중',
    ui_status_queued: '대기열에 있음',
    ui_status_resuming: '계속하는 중',
    ui_status_resumed: '계속됨',
    ui_status_failed: '계속하지 못함',
    aria_recovery_card: '세션 복구 결정 카드',
    aria_recovery_panel: '중단된 세션 사이드 패널',
    aria_settings_page: '세션 재개 설정',
    aria_select_session: '계속할 {{title}} 세션 선택',
    aria_continue_selected: '선택한 중단된 세션 계속하기',
    aria_dismiss_all: '중단된 세션 계속하지 않기',
    diag_sessions_read_missing: 'sessions.read 권한이 해지되었습니다.',
    diag_sessions_write_missing:
      'sessions.write 권한이 해지되어 세션을 재개할 수 없습니다.',
    diag_concurrency_invalid: '동시 복원 수는 1에서 4 사이의 정수여야 합니다.',
    error_busy: '세션이 이미 실행 중입니다.',
    error_failed: '계속하지 못했습니다: {{reason}}',
  },
  extSessionSearch: {
    card_name: '세션 검색',
    card_summary: '액세스 범위 내에서 구문으로 이전 에이전트 세션을 찾습니다.',
    card_description:
      '사용자와 에이전트가 구문으로 이전 세션을 검색하고 일치하는 메시지로 바로 이동할 수 있습니다. 검색 결과와 자동 완성 제안은 이미 열 수 있는 세션에서만 가져옵니다.',
    help_overview:
      '검색 명령을 사용하거나 에이전트가 세션 검색 도구를 호출하도록 하세요. 타인의 세션은 결과나 제안에 절대 표시되지 않으며, 확장 프로그램을 꺼도 Rox 기본 검색은 계속 사용할 수 있습니다.',
    listing_first_run: '세션 검색 열기',
    panel_results: '세션 검색',
    panel_settings: '세션 검색',
    command_open_search: '이전 세션 검색',
    keyword_search: '검색',
    keyword_history: '기록',
    tool_session_search_title: '이전 세션 검색',
    tool_session_event_search_title: '세션 메시지 검색',
    tool_session_event_read_title: '일치하는 메시지 읽기',
    perm_sessions_read_reason:
      '이미 열 수 있는 세션에서 구문으로 이전 메시지를 찾습니다.',
    'setting_max-search-results_label': '최대 결과 수',
    'setting_max-search-results_help':
      '쿼리당 반환되는 일치 항목의 상한입니다(1~100).',
    'setting_search-timeout-ms_label': '검색 제한 시간(ms)',
    'setting_search-timeout-ms_help':
      '검색 결과를 기다리는 최대 시간입니다(1000~30000 ms).',
    setting_scope_label: '검색 범위',
    setting_scope_help:
      '일치 항목을 현재 프로젝트로 제한하거나 열 수 있는 모든 세션에서 검색합니다.',
    setting_scope_same_project: '같은 프로젝트만',
    setting_scope_all_accessible: '액세스 가능한 모든 세션',
    'setting_highlight-context-lines_label': '일치 항목 전후 컨텍스트 줄 수',
    'setting_highlight-context-lines_help':
      '미리 보기에 표시되는 주변 줄 수입니다(1~10).',
    ui_query_placeholder: '이전 세션의 메시지 검색…',
    ui_query_aria: '구문으로 이전 세션 검색',
    ui_search_button: '검색',
    ui_suggestions_label: '제안',
    ui_results_count: '일치 {{count}}개',
    ui_jump_to_message: '메시지로 이동',
    ui_selected_message: '{{sessionId}}에서 메시지 {{messageId}} 선택됨',
    ui_empty_results: '결과가 없습니다. 구문을 줄이거나 범위를 넓혀 보세요.',
    ui_capped_results: '결과가 너무 많습니다. 구문을 더 구체적으로 입력하세요.',
    ui_recent_queries: '최근 검색어',
    ui_clear_recent: '최근 검색어 지우기',
    ui_scope_badge: '범위: {{scope}}',
    ui_diag_ok: '세션 검색이 정상 작동 중입니다.',
    error_not_found: '결과가 없거나 세션을 사용할 수 없습니다.',
    error_permission_denied:
      '이전 세션을 검색하려면 세션 읽기 권한이 필요합니다.',
    error_invalid_settings: '검색 설정이 허용 범위를 벗어났습니다.',
  },
  extSharedNotes: {
    card_name: '공유 메모',
    card_summary:
      '대화에서 Markdown 메모를 편집하고 에이전트 편집 내용을 적용 전에 검토합니다.',
    card_description:
      '대화에 편집 가능한 Markdown 메모 카드와 제안 사이드 패널을 추가합니다. 에이전트는 직접 덮어쓰지 않고 블록 단위 편집을 제안합니다. 여러 참여자가 독립적인 제안을 수락하고 다른 변경을 잃지 않으면서 마지막 편집을 실행 취소할 수 있습니다.',
    help_overview:
      '메모를 열거나 에이전트에게 변경을 제안하도록 요청하세요. 각 블록 편집을 개별적으로 수락, 거부, 실행 취소 또는 다시 실행할 수 있습니다.',
    listing_first_run: '공유 메모 열기',
    panel_proposals: '편집 제안',
    panel_settings: '공유 메모',
    action_review_proposals: '편집 제안 검토',
    command_open_notes: '공유 메모 열기',
    tool_notes_read_title: '공유 메모 읽기',
    tool_notes_propose_title: '메모 편집 제안',
    tool_notes_resolve_title: '메모 제안 처리',
    perm_sessions_read_reason:
      '메모 카드를 첨부하고 액세스를 확인하기 위해 활성 세션 컨텍스트를 읽습니다.',
    perm_messages_write_reason:
      '대화 내에 공유 메모 카드를 삽입하거나 업데이트합니다.',
    perm_documents_read_reason:
      '제안용 블록 차이를 계산하기 위해 Markdown 문서를 읽습니다.',
    perm_documents_write_reason:
      '사용자가 수락한 후에만 제안된 편집을 문서에 적용합니다.',
    'setting_agent-edits-require-review_label': '에이전트 편집 시 검토 필요',
    'setting_agent-edits-require-review_help':
      '참여자가 수락할 때까지 에이전트 변경 사항을 제안 상태로 유지합니다.',
    'setting_autosave-delay-ms_label': '자동 저장 지연 시간(ms)',
    'setting_max-proposal-bytes_label': '최대 제안 크기(바이트)',
    ui_accept: '수락',
    ui_reject: '거부',
    ui_undo: '실행 취소',
    ui_redo: '다시 실행',
    ui_status_pending: '제안됨',
    ui_status_accepted: '수락됨',
    ui_status_rejected: '거부됨',
    ui_status_undone: '실행 취소됨',
    ui_empty: '이 메모에 대한 편집 제안이 아직 없습니다',
    ui_resolved_by: '{{actor}}님이 처리함',
    error_proposal_stale: '이 제안이 생성된 후 메모가 변경되었습니다.',
    error_proposal_not_pending: '이 제안은 더 이상 대기 중이 아닙니다.',
    error_version_conflict:
      '제안이 변경되었습니다. 계속하기 전에 다시 불러오세요.',
    error_nothing_to_undo: '이 제안에는 실행 취소할 수락된 변경이 없습니다.',
    error_undo_conflict:
      '이후 편집이 같은 블록을 수정하여 선택적 실행 취소가 차단되었습니다.',
    error_forbidden: '이 메모를 편집할 권한이 없습니다.',
    error_proposal_too_large: '제안이 구성된 크기 제한을 초과합니다.',
    diag_missing_sessions_read:
      '공유 메모에서 메모 컨텍스트를 확인하려면 sessions.read 권한이 필요합니다.',
  },
  extSideChat: {
    card_name: '보조 대화',
    card_summary: '현재 메시지에서 대화를 분기해 옆에서 이어갑니다.',
    card_description:
      '/side 명령은 현재 메시지까지의 대화를 기본 대화 옆의 보조 대화로 복사합니다. 기본 대화를 수정하지 않고 보조 분기에서 답장한 뒤 언제든 돌아올 수 있습니다.',
    help_overview:
      "/side를 실행하거나 메시지에서 '여기서 분기'를 선택하세요. 보조 대화는 원본 메시지로의 링크를 유지하며, 확장 프로그램을 꺼도 생성된 대화는 그대로 남고 보조 창만 닫힙니다.",
    listing_first_run: '보조 대화 시작(/side)',
    command_side: '보조 대화(/side)',
    keyword_side: '보조',
    keyword_branch: '분기',
    action_branch_here: '여기서 보조 대화로 분기',
    panel_side_pane: '보조 대화',
    panel_side_list: '보조 대화 목록',
    panel_settings: '보조 대화',
    tool_side_branch_title: '보조 대화로 분기',
    perm_sessions_read_reason: '분기 메시지까지의 원본 대화 기록을 읽습니다.',
    perm_sessions_start_reason: '사용자가 소유한 새 보조 대화를 만듭니다.',
    perm_sessions_write_reason:
      '기본 대화를 변경하지 않고 보조 대화에서 답장을 보냅니다.',
    'setting_list-visible-rows_label': '보조 목록에 표시할 행 수',
    'setting_list-visible-rows_help':
      '스크롤 전에 표시되는 보조 대화 수입니다(1~25).',
    'setting_auto-focus-side_label': '/side 실행 후 보조 창에 포커스',
    'setting_auto-focus-side_help':
      '보조 대화 입력창으로 커서 포커스를 자동으로 이동합니다.',
    'setting_max-links-per-source_label': '대화당 최대 보조 분기 수',
    'setting_max-links-per-source_help':
      '원본 대화당 저장되는 보조 링크의 한도입니다(1~100).',
    ui_backlink: '{{sourceId}}의 메시지 {{messageId}}에서 분기됨',
    ui_return_main: '기본 대화로 돌아가기',
    ui_reply_placeholder: '보조 대화에 답장 입력…',
    ui_reply_aria: '보조 대화 답장 메시지',
    ui_send_reply: '보내기',
    ui_empty_list: '이 대화에서 분기된 보조 대화가 아직 없습니다.',
    ui_open_side: '열기',
    ui_no_active_side: '보조 분기를 열려면 대화 메시지에서 /side를 실행하세요.',
    ui_diag_ok: '보조 대화가 정상 작동 중입니다.',
    error_no_turn: '이 대화에는 분기할 메시지가 없습니다.',
    error_side_source: '보조 대화에서는 다른 보조 대화를 시작할 수 없습니다.',
    error_subagent_source:
      '하위 에이전트 대화에서는 보조 대화를 시작할 수 없습니다.',
    error_create_failed: '보조 대화를 만들지 못했습니다. 다시 시도하세요.',
    error_permission_denied: '보조 대화에 필요한 세션 권한이 없습니다.',
    error_invalid_settings: '보조 대화 설정이 허용 범위를 벗어났습니다.',
  },
  extSpecialists: {
    card_name: '전문가',
    card_summary:
      '격리된 대화, 프로젝트 역할 및 개인 메모리를 갖춘 전문가 어시스턴트 카탈로그입니다.',
    card_description:
      '반복되는 업무 영역에 맞춘 전용 전문가를 만드세요. 각 전문가는 격리된 지침, 비공개 메모리, 연결된 프로젝트 및 고유한 대화 목록을 유지합니다. 확장 프로그램을 끄면 모든 대화와 저장된 데이터를 보존한 채 표준 에이전트 탐색으로 돌아갑니다.',
    help_overview:
      '전문가를 꺼도 대화나 전문가 메모리를 잃지 않고 표준 탐색으로 복원됩니다. 확장 프로그램 데이터를 삭제하면 저장된 전문가 기록이 별도로 지워집니다.',
    listing_first_run: '전문가 열기',
    panel_specialists: '전문가',
    panel_settings: '전문가',
    action_assign_specialist: '전문가에게 배정',
    command_new_specialist: '전문가 만들기',
    tool_read_state_title: '전문가 상태 읽기',
    tool_update_state_title: '전문가 상태 업데이트',
    perm_sessions_read_reason:
      '전문가별로 에이전트 대화를 나열하고 범위를 지정합니다.',
    perm_sessions_write_reason: '전문가에 속한 대화를 바인딩하고 보관합니다.',
    perm_sessions_start_reason:
      '선택한 전문가의 지침으로 새 대화를 시작합니다.',
    perm_profile_read_reason:
      '전문가 카탈로그와 메모리를 활성 프로필 범위로 유지합니다.',
    'setting_auto-complete-days_label':
      '유휴 전문가 대화를 완료로 표시할 기간(일)',
    'setting_auto-archive-enabled_label': '완료된 대화 자동 보관',
    'setting_auto-archive-days_label': '완료된 대화를 보관할 기간(일)',
    ui_empty: '이 프로필에 아직 생성된 전문가가 없습니다',
    ui_projects: '연결된 프로젝트',
    ui_conversations: '대화',
    error_project_already_owned: '이 프로젝트에는 이미 담당 전문가가 있습니다.',
    error_state_conflict:
      '전문가 상태가 동시에 변경되었습니다. 새로 고침 후 다시 시도하세요.',
    error_memory_full: '전문가 메모리는 최대 3,000자까지 저장할 수 있습니다.',
    error_settings_invalid_json: '전문가 설정은 유효한 JSON 객체여야 합니다.',
    error_session_unbound: '이 대화는 어떤 전문가에도 연결되어 있지 않습니다.',
    diag_missing_sessions_read:
      '전문가별 대화를 격리하려면 전문가에 sessions.read 권한이 필요합니다.',
  },
  extSubagentClaudeCode: {
    card_name: 'Claude Code 하위 에이전트',
    card_summary: '작업 하나를 Claude Code에 위임합니다.',
    card_description:
      '독립적인 작업 하나를 세션 폴더의 새 비지속 Claude Code 실행에 넘깁니다. 위임 간에 기록을 공유하지 않으며 stderr는 세션에 들어가지 않습니다.',
    help_overview:
      '각 작업은 세션 지속성 없이 새 프로세스에서 한 번 실행됩니다. 작업 간에 기록을 공유하지 않으며 취소 전에 변경된 파일은 복원되지 않습니다.',
    listing_task: '작업 하나를 Claude Code에 위임',
    listing_example:
      '기록 공유와 stderr 유출 없이 격리된 Claude Code 위임 2건을 실행합니다.',
    listing_cap_one_shot: '위임된 작업당 새 비지속 프로세스',
    listing_cap_no_history: '기록 공유 없음 및 stderr 유출 없음',
    listing_cap_isolation:
      '명확한 인증 거부, Rox 토큰이나 추가 데이터 액세스 없음',
    listing_first_run: '활성 Claude Code 위임 취소',
    kw_claude: 'claude',
    kw_subagent: '하위 에이전트',
    kw_delegate: '위임',
    kw_cancel: '취소',
    tool_subagent_claude_code_title: 'Claude Code 하위 에이전트',
    adapter_claude_title: 'Claude Code 헤드리스 CLI 어댑터',
    command_cancel_delegation: 'Claude Code 위임 취소',
    panel_settings: 'Claude Code 하위 에이전트',
    perm_sessions_read_reason:
      '호출 세션의 액세스 권한을 확인하고 위임 계보를 기록합니다.',
    perm_process_launch_reason:
      '위임된 각 작업에 대해 컴퓨터에서 허용 목록의 Claude Code CLI를 시작합니다.',
    perm_agents_delegate_reason:
      '현재 에이전트 세션에서 독립적인 작업 하나를 위임합니다.',
    'setting_executable-path_label': 'Claude Code CLI 경로',
    'setting_executable-path_help':
      '세션 머신에 있는 허용 목록의 claude 바이너리를 가리켜야 합니다.',
    setting_model_label: '모델',
    setting_model_help: '비워 두면 Claude Code 기본 모델 설정을 사용합니다.',
    'setting_permission-mode_label': '권한 모드',
    'setting_permission-mode_help':
      'Claude Code 헤드리스 실행을 위한 비대화형 권한 모드입니다.',
    'setting_permission-mode_dont-ask': '이미 허용되지 않은 모든 항목 거부',
    'setting_permission-mode_accept-edits': '파일 편집 수락, 기타 요청 거부',
    'setting_permission-mode_auto': 'Claude Code 분류기가 결정하도록 허용',
    'setting_permission-mode_plan': '계획만 수립하고 계획 반환',
    'setting_permission-mode_bypass': '권한 검사 건너뛰기(머신 권한 우회 필요)',
    'setting_dispose-grace-ms_label': '종료 유예 시간(ms)',
    'setting_dispose-grace-ms_help':
      '취소된 Claude Code 프로세스를 강제 종료하기 전에 대기하는 시간입니다(500~30000).',
    ui_status_running: '실행 중',
    ui_status_completed: '완료됨',
    ui_status_error: '실패',
    ui_status_aborted: '취소됨',
    ui_cancel: '취소',
    ui_cancel_requested: '위임된 Claude Code 작업 취소를 요청했습니다.',
    ui_no_active_delegation: '취소할 활성 Claude Code 위임이 없습니다.',
    aria_delegation_card: 'Claude Code 하위 에이전트 위임 결과',
    aria_cancel_delegation: '이 위임된 Claude Code 작업 취소',
    aria_settings_page: 'Claude Code 하위 에이전트 설정',
    diag_sessions_read_missing: 'sessions.read 권한이 해지되었습니다.',
    diag_process_launch_missing:
      '이 머신에 process.launch 권한이 부여되지 않았습니다.',
    diag_executable_invalid:
      '실행 파일 경로는 허용 목록의 claude CLI를 가리켜야 합니다.',
    diag_grace_invalid: '종료 유예 시간은 500~30000 ms 사이여야 합니다.',
    error_executable_missing: '{{path}}에서 Claude Code CLI를 찾지 못했습니다.',
    error_not_signed_in:
      '이 머신에 Claude Code가 로그인되어 있지 않습니다. 로그인한 후 다시 시도하세요.',
    error_failed:
      'Claude Code가 답변을 제공하기 전에 중지되었습니다({{stage}}, {{category}}).',
    error_aborted: '위임된 Claude Code 작업이 취소되었습니다.',
    error_executor_unavailable: '이 세션에 연결된 머신이 없습니다.',
  },
  extSubagentCodex: {
    card_name: 'Codex 하위 에이전트',
    card_summary: 'app-server를 통해 작업 하나를 Codex에 위임합니다.',
    card_description:
      '독립적인 작업 하나를 세션 폴더의 새 Codex 실행에 넘깁니다. 세션에는 최종 답변 또는 짧은 실패 메모만 반환됩니다. Codex는 자체 로그인과 설정을 사용합니다.',
    help_overview:
      '각 작업은 임시 Codex 스레드에서 한 번 실행됩니다. 후속 대화나 재개는 지원되지 않습니다. 취소하면 위임된 작업만 중지됩니다.',
    listing_task: '작업 하나를 Codex에 위임',
    listing_example:
      '임시 Codex 스레드에서 집중 작업을 실행하고 최종 답변만 반환합니다.',
    listing_cap_one_shot: '작업당 일회성 임시 app-server 스레드',
    listing_cap_cancel: '취소 시 위임된 실행만 중지',
    listing_cap_isolation:
      '하위 프로세스에 Rox 토큰이나 추가 데이터 액세스 전달 없음',
    listing_first_run: '활성 Codex 위임 취소',
    kw_codex: 'codex',
    kw_subagent: '하위 에이전트',
    kw_delegate: '위임',
    kw_cancel: '취소',
    tool_subagent_codex_title: 'Codex 하위 에이전트',
    adapter_codex_title: 'Codex CLI app-server 어댑터',
    command_cancel_delegation: 'Codex 위임 취소',
    panel_settings: 'Codex 하위 에이전트',
    perm_sessions_read_reason:
      '호출 세션의 액세스 권한을 확인하고 위임 계보를 기록합니다.',
    perm_process_launch_reason:
      '위임된 각 작업에 대해 컴퓨터에서 허용 목록의 Codex CLI를 시작합니다.',
    perm_agents_delegate_reason:
      '현재 에이전트 세션에서 독립적인 작업 하나를 위임합니다.',
    'setting_executable-path_label': 'Codex CLI 경로',
    'setting_executable-path_help':
      '세션 머신에 있는 허용 목록의 codex 바이너리를 가리켜야 합니다.',
    setting_model_label: '모델',
    setting_model_help: '비워 두면 Codex 기본 모델 설정을 사용합니다.',
    'setting_permission-mode_label': '승인 모드',
    'setting_permission-mode_help':
      'Codex thread/start에 전달되는 비대화형 승인 정책입니다.',
    'setting_permission-mode_never':
      '묻지 않음(차단된 작업은 Codex 내부에서 실패)',
    'setting_permission-mode_approve': 'Codex가 자체 요청을 검토하도록 허용',
    'setting_permission-mode_bypass':
      '승인 및 샌드박스 건너뛰기(머신 권한 우회 필요)',
    'setting_dispose-grace-ms_label': '종료 유예 시간(ms)',
    'setting_dispose-grace-ms_help':
      '취소된 Codex 프로세스를 강제 종료하기 전에 대기하는 시간입니다(500~30000).',
    ui_status_running: '실행 중',
    ui_status_completed: '완료됨',
    ui_status_error: '실패',
    ui_status_aborted: '취소됨',
    ui_cancel: '취소',
    ui_cancel_requested: '위임된 Codex 작업 취소를 요청했습니다.',
    ui_no_active_delegation: '취소할 활성 Codex 위임이 없습니다.',
    aria_delegation_card: 'Codex 하위 에이전트 위임 결과',
    aria_cancel_delegation: '이 위임된 Codex 작업 취소',
    aria_settings_page: 'Codex 하위 에이전트 설정',
    diag_sessions_read_missing: 'sessions.read 권한이 해지되었습니다.',
    diag_process_launch_missing:
      '이 머신에 process.launch 권한이 부여되지 않았습니다.',
    diag_executable_invalid:
      '실행 파일 경로는 허용 목록의 codex CLI를 가리켜야 합니다.',
    diag_grace_invalid: '종료 유예 시간은 500~30000 ms 사이여야 합니다.',
    error_executable_missing: '{{path}}에서 Codex CLI를 찾지 못했습니다.',
    error_not_signed_in:
      '이 머신에 Codex가 로그인되어 있지 않습니다. codex login을 실행한 후 다시 시도하세요.',
    error_failed:
      'Codex가 답변을 제공하기 전에 중지되었습니다({{stage}}, {{category}}).',
    error_aborted: '위임된 Codex 작업이 취소되었습니다.',
    error_executor_unavailable: '이 세션에 연결된 머신이 없습니다.',
  },
  extTeamTasks: {
    card_name: '팀 작업',
    card_summary:
      '프리셋으로 작업을 에이전트에 위임하고 작업 화면에서 실행을 추적합니다.',
    card_description:
      '재사용 가능한 프리셋을 사용하는 위임 작업, 모든 작업에 연결된 에이전트 실행 패널, 작업 옆에 실행 결과를 여는 동작을 추가합니다. 위임 한 번당 실행 하나가 시작됩니다.',
    listing_task: '작업을 에이전트에 위임',
    listing_first_run: '현재 작업 위임',
    action_delegate_task: '에이전트에 위임',
    action_attach_to_task: '열린 작업에 첨부',
    action_open_result_beside: '옆에 결과 열기',
    action_detach: '연결 해제',
    panel_task_runs: '에이전트 실행',
    panel_empty: '이 작업에 아직 에이전트 실행이 없습니다.',
    panel_presets: '위임 프리셋',
    presets_empty: '아직 프리셋이 없습니다.',
    command_delegate_current_task: '현재 작업을 에이전트에 위임',
    setting_delegation_presets_label: '위임 프리셋',
    setting_delegation_presets_help:
      '각 프리셋은 팀원 에이전트와 선택적 지침을 지정합니다. 위임 시 첫 번째 프리셋이 사용됩니다.',
    setting_advance_status_label: "위임 시 작업을 '진행 중'으로 이동",
    perm_tasks_read_reason: '작업과 연결된 에이전트 실행을 표시합니다.',
    perm_tasks_write_reason: '작업 상태를 변경하고 실행을 작업에 연결합니다.',
    perm_sessions_read_reason: '작업에서 실시간 실행 상태를 표시합니다.',
    perm_sessions_start_reason:
      '위임된 작업에 대해 에이전트 실행 하나를 시작합니다.',
    status_starting: '시작 중',
    status_working: '작업 중',
    status_idle: '유휴',
    status_completed: '완료됨',
    status_failed: '실패',
    toast_delegated: '{{preset}} 프리셋으로 위임됨',
    toast_attached: '세션이 작업에 첨부됨',
    error_preset_not_found: '먼저 설정에서 위임 프리셋을 만드세요.',
    error_no_current_task: '먼저 작업을 여세요.',
    error_session_not_attached: '이 작업에는 아직 에이전트 실행이 없습니다.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      '공식 MCP 서버를 통해 Rox에서 Tencent Docs 문서와 표를 읽습니다.',
    card_description:
      'Tencent Docs 계정을 연결합니다. 에이전트가 열 수 있는 문서와 표를 읽습니다. 액세스 모드를 읽기 및 쓰기로 전환하기 전까지 편집 기능은 꺼져 있습니다.',
    listing_first_run: 'Tencent Docs 연결',
    account_title: 'Tencent Docs 계정',
    tool_read_table_title: 'Tencent Docs 표 읽기',
    tool_call_tool_title: 'Tencent Docs MCP 도구 호출',
    action_connect: 'Tencent Docs 연결',
    action_reconnect: '다시 연결',
    action_sign_out: '로그아웃',
    action_retry: '다시 시도',
    action_cancel: '취소',
    action_open: '인증 페이지 열기',
    status_connected: '연결됨',
    status_disconnected: '연결되지 않음',
    status_connecting: '연결 중',
    status_reconnect: '재연결',
    status_unavailable: '사용 불가',
    mode_read_only: '읽기 전용',
    mode_read_write: '읽기 및 쓰기',
    setting_access_mode_label: '액세스 모드',
    setting_access_mode_help:
      '읽기 전용 모드에서는 API 호출이 Rox를 떠나기 전에 모든 편집 도구를 차단합니다.',
    perm_network_reason:
      'docs.qq.com의 공식 Tencent Docs MCP 서버에 연결합니다.',
    perm_read_reason: '계정에서 열 수 있는 문서와 표를 읽습니다.',
    perm_connect_reason: 'Rox MCP 연결을 통해 Tencent Docs에 로그인합니다.',
    error_read_only:
      '읽기 전용 모드가 켜져 있습니다. Tencent Docs로 요청이 전송되기 전에 편집이 중지되었습니다.',
    error_unknown_tool:
      '이 도구는 읽기 전용으로 분류되지 않아 읽기 전용 모드에서 차단됩니다.',
    error_auth_incomplete: '인증이 완료되지 않았습니다. 다시 시도하세요.',
    error_unavailable: '지금은 Tencent Docs에 연결할 수 없습니다.',
    help_sign_out:
      '로그아웃하면 Rox에 저장된 권한 부여가 삭제됩니다. Tencent Docs는 해지 엔드포인트를 제공하지 않으므로 Tencent Docs 설정에서도 앱을 제거하세요.',
    help_browser: '이 컴퓨터의 브라우저에서 인증을 완료하세요.',
  },
  extThemeCheck: {
    card_name: '테마 검사',
    card_summary:
      '기본 테마를 변경하지 않고 Rox 디자인 토큰, 표면, 상태 및 WCAG 대비를 미리 봅니다.',
    card_description:
      'Rox 시맨틱 토큰, 샘플 표면, 대화형 상태와 각 쌍의 WCAG 대비율을 함께 표시합니다. 활성 테마 설정은 수정되지 않으며 미리 보기를 닫으면 원래 토큰이 모두 복원됩니다.',
    help_overview:
      '미리 보기 패널을 닫거나 확장 프로그램을 끄면 원래 테마가 즉시 복원됩니다.',
    listing_first_run: '테마 검사 열기',
    panel_theme_check: '테마 검사',
    panel_settings: '테마 검사',
    command_open_theme_check: '테마 검사 열기',
    perm_profile_read_reason:
      '토큰을 미리 보고 대비를 계산하기 위해 프로필 테마 카탈로그를 읽습니다.',
    setting_threshold_label: '대비 임계값',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label': '현재 창 전체에서 미리 보기',
    'setting_apply-preview-to-app_help':
      '패널을 닫을 때까지 창 루트에 토큰을 임시로 미리 봅니다.',
    'setting_include-large-text_label': '큰 텍스트 쌍도 검사(3.0:1)',
    ui_surfaces: '표면 및 상태',
    ui_token_sheet: '토큰 대비표',
    ui_problems: '대비 문제',
    ui_no_problems: '검사한 모든 토큰 쌍이 임계값을 충족합니다',
    ui_low_contrast: '낮은 대비: {{ratio}}(기준 {{threshold}})',
    ui_close_preview: '미리 보기 닫기',
    error_theme_invalid:
      '이 테마는 ThemeV3 검증에 실패하여 미리 볼 수 없습니다.',
    error_color_unparsed: '이 색상 값을 구문 분석할 수 없습니다.',
    error_owner_conflict:
      '다른 미리 보기 세션이 현재 창 미리 보기를 사용 중입니다.',
    diag_preview_stuck:
      '활성 미리 보기가 여전히 열려 있으며 안전하게 복원할 수 있습니다.',
  },
  extVoiceInput: {
    card_name: '음성 입력',
    card_summary:
      '로컬 인식 또는 동의한 Rox 클라우드 전사를 사용해 초안에 받아씁니다.',
    card_description:
      '인식 공급자 선택(로컬 데스크톱 인식기 또는 Rox 클라우드 /dictation/transcribe), 마이크 선택기 및 활성 초안으로의 오디오 파일 전사 기능을 추가합니다. 사용자의 허용 없이는 마이크가 꺼진 상태를 유지하며 오디오가 기기 밖으로 전송되지 않습니다.',
    help_overview:
      '공급자는 녹음을 시작하기 전에 선택되며 로컬 인식이 실패해도 자동으로 클라우드로 전환되지 않습니다.',
    listing_first_run: '오디오 파일을 초안으로 전사',
    panel_settings: '음성 입력',
    command_transcribe_file: '오디오 파일을 초안으로 전사',
    action_dictate: '초안에 받아쓰기',
    adapter_local_recognizer: '로컬 음성 인식기',
    perm_files_read_reason:
      '전사를 위해 사용자가 선택한 오디오 파일을 읽습니다.',
    perm_network_connect_reason:
      '명시적인 클라우드 동의가 있는 경우에만 /dictation/transcribe로 오디오를 전송합니다.',
    perm_connections_use_reason:
      '동의한 Rox 클라우드 받아쓰기 엔드포인트를 사용합니다.',
    perm_profile_read_reason: '프로필 음성 입력 기본 설정을 읽습니다.',
    setting_provider_label: '인식 공급자',
    setting_language_label: '언어(ISO 639-1 또는 auto)',
    setting_device_label: '마이크 장치',
    setting_cloud_consent_label:
      'Rox 클라우드(/dictation/transcribe)로 오디오 업로드 허용',
    setting_cloud_consent_help:
      '기본값은 꺼짐입니다. 동의 없이는 오디오가 기기 밖으로 전송되지 않습니다.',
    provider_auto: '자동(로컬 우선)',
    provider_local: '이 컴퓨터에서',
    provider_cloud: 'Rox 클라우드',
    error_permission_microphone:
      '마이크 액세스가 꺼져 있습니다. 받아쓰기를 사용하려면 허용하세요.',
    error_permission_upload:
      '클라우드 오디오 업로드가 꺼져 있습니다. 동의하거나 로컬 인식으로 전환하세요.',
    error_recording_too_long: '녹음이 299초 제한을 초과했습니다.',
    error_recording_too_large: '녹음이 8 MiB 제한을 초과했습니다.',
    error_model_missing: '로컬 음성 모델이 아직 준비되지 않았습니다.',
    diag_no_provider_ready:
      '로컬 모델과 동의된 클라우드 업로드가 모두 비활성화되어 있습니다.',
    ui_transcript_inserted: '전사 내용이 초안에 삽입되었습니다',
  },
  extWorkCost: {
    card_name: '작업 비용',
    card_summary: '각 단계, 전체 세션 및 하위 작업의 비용을 표시합니다.',
    card_description:
      '에이전트 세션의 각 단계 비용, 세션 합계 및 하위 작업을 포함한 합계를 표시합니다. 모든 수치에 요금표 버전과 통화가 표시되며 캐시된 토큰 비용이 구분됩니다. 공유된 하위 작업은 한 번만 계산됩니다. 가격이 알려지지 않은 모델은 가격 미정으로 명시됩니다.',
    help_overview:
      '수치는 Rox 사용량 및 적용 요금 기록만을 기준으로 산출되며 청구서가 아닙니다.',
    listing_first_run: '작업 비용 열기',
    panel_cost: '작업 비용',
    panel_settings: '작업 비용',
    action_show_cost: '작업 비용 표시',
    tool_cost_status_title: '세션 작업 비용 검사',
    perm_sessions_read_reason:
      '에이전트 세션 사용량 기록, 적용 요금표 버전 및 하위 세션 연결을 읽습니다.',
    perm_profile_read_reason:
      '프로필 요금 메타데이터와 표시 통화 설정을 읽습니다.',
    'setting_show-chip_label': '비용 칩 표시',
    'setting_chip-shows_label': '칩 표시 내용',
    'setting_chip-shows_total_step': '합계 및 마지막 단계',
    'setting_chip-shows_total': '합계만',
    'setting_display-currency_label': '표시 통화',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'USD 환율(수동)',
    'setting_session-budget-usd_label': '세션 예산(USD)',
    'setting_budget-includes-children_label': '예산에 하위 작업 포함',
    'setting_budget-alerts_label': '80% 및 100% 도달 시 예산 알림',
    'setting_show-cache-split_label': '캐시된 토큰 비용 구분 표시',
    label_unpriced: '가격 알 수 없음',
    label_partial: '일부: 가격이 없는 호출이 포함되어 있습니다',
    label_tariff_version: '요금표 버전 {{version}}',
    label_session_total: '세션: {{amount}} {{currency}}',
    label_family_total: '하위 작업 포함: {{amount}} {{currency}}',
    label_cache_split: '캐시 읽기 {{read}} / 쓰기 {{write}} {{currency}}',
    error_permission_denied:
      '사용량 기록에 대한 액세스 권한이 부여되지 않았습니다.',
    error_pricing_unavailable:
      '요금표를 읽지 못했습니다. 비용 없이 토큰만 표시합니다.',
  },
  extWorkProgress: {
    card_name: '작업 진행 상황',
    card_summary: '에이전트 작업을 위한 작업 트리와 정기 보고서를 제공합니다.',
    card_description:
      '에이전트가 진행 중인 작업과 완료한 작업을 보여 줍니다. 작업 트리와 진행률 표시줄이 세션을 따라갑니다. 정기 보고서는 각 기간 동안 변경된 내용을 기록합니다.',
    help_overview:
      '에이전트가 도구로 작업 트리를 게시하고 작업을 진행하면서 완료로 표시합니다. 코딩 에이전트의 세션 계획도 같은 트리에 표시됩니다. 보고서 파트를 켜기 전까지 보고서는 꺼져 있습니다.',
    listing_first_run: '진행 상황 패널 열기',
    part_reports: '정기 보고서',
    panel_progress: '진행 상황',
    panel_settings: '작업 진행 상황',
    command_open_panel: '작업 진행 상황 열기',
    tool_progress_plan_title: '작업 트리 게시',
    tool_progress_update_title: '작업 상태 업데이트',
    tool_progress_read_title: '작업 트리 읽기',
    perm_sessions_read_reason: '세션을 열 수 있는지 확인하고 계획을 읽습니다.',
    perm_model_call_reason:
      '세션 모델로 기간별 짧은 보고서를 작성합니다. 비용은 세션 소유자에게 청구되며 정기 보고서가 켜져 있을 때만 사용됩니다.',
    'setting_report-intervals_label': '보고서 간격(분)',
    'setting_report-intervals_help': '15~10080 사이의 오름차순 값 1~5개입니다.',
    'setting_max-tasks_label': '세션당 작업 수',
    'setting_max-tasks_help':
      '하나의 세션 트리에 포함할 수 있는 작업의 상한입니다(1~1000).',
    'setting_auto-open_label': '세션에 작업 트리가 생기면 패널 열기',
    ui_empty: '이 세션에 아직 작업 트리가 없습니다',
    ui_progress: '{{total}}개 중 {{done}}개 완료',
    ui_percent: '{{percent}}%',
    ui_reports: '보고서',
    ui_no_reports: '아직 보고서가 없습니다',
    ui_report_period: '{{level}}: {{start}} ~ {{end}}',
    ui_status_pending: '대기 중',
    ui_status_active: '진행 중',
    ui_status_done: '완료',
    ui_status_blocked: '차단됨',
    ui_status_retired: '종료됨',
    ui_intervals_invalid: '15~10080 사이의 오름차순 값 1~5개를 입력하세요',
    ui_save: '저장',
    ui_saved: '저장됨',
    ui_open_session_first: '진행 상황을 보려면 에이전트 세션을 여세요',
    error_not_found: '세션을 찾을 수 없거나 사용할 수 없습니다',
    error_permission_denied: '확장 프로그램에 이 작업에 필요한 권한이 없습니다',
  },
  extWorkspaceEditor: {
    card_name: '워크스페이스 편집기',
    card_summary:
      '세션의 작업 사본을 위한 파일 트리, 검색, 탭 및 안전한 저장 기능입니다.',
    card_description:
      '에이전트 세션의 작업 사본을 엽니다. 파일 트리를 탐색하고, 파일 전체에서 텍스트를 검색하고, 탭으로 파일을 열어 편집할 수 있습니다. 저장 시 파일 리비전을 확인하여 다른 사용자가 파일을 변경한 경우 저장을 중지합니다.',
    help_revision: '저장할 때마다 파일을 처음 열었을 때의 버전과 비교합니다.',
    listing_first_run: '워크스페이스 파일에서 검색',
    panel_workspace_files: '워크스페이스 파일',
    panel_workspace_browser: '워크스페이스 탐색기',
    panel_settings: '워크스페이스 편집기 설정',
    command_search_in_files: '워크스페이스 파일에서 검색',
    command_go_to_file: '워크스페이스 파일로 이동',
    action_open_in_editor: '편집기에서 열기',
    action_save: '저장',
    tool_workspace_files_title: '워크스페이스 파일',
    adapter_workspace_files: '워크스페이스 파일 실행기 어댑터',
    perm_sessions_read_reason: '활성 세션과 해당 작업 사본을 식별합니다.',
    perm_files_read_reason:
      '세션 워크스페이스의 파일 트리를 표시하고 파일을 열어 텍스트를 검색합니다.',
    perm_files_write_reason:
      '리비전이 여전히 일치하는 경우 세션 워크스페이스에 파일을 저장합니다.',
    'setting_excluded-directories_label': '제외할 디렉터리',
    'setting_show-hidden_label': '점 파일(dotfile) 표시',
    label_editor_buffer: '파일 내용',
    state_no_open_file: '열려면 워크스페이스 트리에서 파일을 선택하세요.',
    conflict_title: '디스크에서 파일이 변경되었습니다',
    conflict_body: '파일을 연 이후에 다른 곳에서 이 파일이 변경되었습니다.',
    conflict_reload: '다시 불러오기',
    conflict_overwrite: '덮어쓰기',
    error_path_escape: '이 경로는 워크스페이스 밖에 있습니다.',
    error_too_large: '4 MB가 넘는 파일은 읽기 전용으로 열립니다.',
    error_search_truncated: '검색이 2,000건에서 중지되었습니다.',
    error_regex_timeout: '이 패턴의 실행 시간이 너무 길어 중지되었습니다.',
  },
  extensionHost: {
    off: '이 확장 프로그램은 꺼져 있습니다',
    failed: '확장 프로그램 오류',
    textVersionShow: '텍스트 버전 보기',
    textVersionHide: '텍스트 버전 숨기기',
  },
  extensions: {
    title: '확장 프로그램',
    tabBrowse: '둘러보기',
    tabInstalled: '설치됨',
    tabUpdates: '업데이트',
    tabProfiles: '프로필',
    tabsLabel: '확장 프로그램 섹션',
    back: '뒤로',
    searchPlaceholder: '이름 또는 작업으로 검색',
    searchLabel: '확장 프로그램 검색',
    collectionsLabel: '컬렉션',
    collectionAll: '모든 확장 프로그램',
    collectionAgents: '에이전트와 작업',
    collectionDocsAndTasks: '문서 및 작업',
    collectionDevAndDiagnostics: '개발 및 진단',
    resultsCount: {
      other: '확장 프로그램 {{count}}개',
    },
    cardActions: '{{name}} 작업',
    stateRevoked: '해지됨',
    stateNoAccess: '액세스 불가',
    stateUnsupported: '이 기기에서 지원되지 않음',
    stateNotInstalled: '설치되지 않음',
    stateFaulty: '작동하지 않음',
    stateRestartPending: '재시작 대기 중',
    stateNeedsConnection: '연결 필요',
    stateUpdateAvailable: '업데이트 가능',
    stateInstalledOff: '꺼짐',
    stateActive: '활성',
    install: '설치',
    installNamed: '{{name}} 설치',
    enable: '켜기',
    enableNamed: '{{name}} 켜기',
    disable: '끄기',
    enabledToggle: '이 프로필에서 {{name}} 켜짐',
    connect: '연결',
    connectNamed: '{{name}} 연결',
    update: '업데이트',
    updateNamed: '{{name}} 업데이트',
    restart: 'Rox 재시작',
    open: '열기',
    openNamed: '{{name}} 열기',
    remove: '제거',
    removeNamed: '{{name}} 제거',
    rollback: '이전 버전 복원',
    rollbackTo: '{{version}} 버전으로 되돌리기',
    recheck: '다시 확인',
    recheckNamed: '{{name}} 다시 확인',
    retry: '다시 시도',
    cancel: '취소',
    close: '닫기',
    requestAccess: '관리자에게 액세스 요청',
    sectionWhat: '기능',
    task: '해결하는 작업',
    example: '예시',
    sectionCapabilities: '기능 및 플랫폼 제한',
    platformsCaption: '지원 환경',
    columnPlatform: '플랫폼',
    columnSupport: '지원 여부',
    supportFull: '완전 지원',
    supportPartial: '제한적 지원',
    supportNone: '지원 안 함',
    platformWeb: '웹',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: '권한',
    sectionSettings: '설정',
    permissionsHint:
      '권한은 확장 프로그램이 사용자의 권한으로 동작할 수 있게 합니다. 사용자에게 없는 권한은 절대 얻지 못합니다.',
    permissionReason: '이유: {{reason}}',
    permissionScope: '범위: {{scope}}',
    permissionRequired: '필수',
    permissionOptional: '선택',
    permissionGranted: '허용됨',
    permissionNotGranted: '허용되지 않음',
    permissionRevoked: '해지됨',
    permissionDenied: '거부됨',
    permissionPending: '동의 대기 중',
    permissionRevoke: '해지',
    permissionRevokeNamed: '{{name}}에서 “{{permission}}” 권한 해지',
    noPermissions: '필요한 권한 없음',
    sectionDependencies: '종속성 및 연결',
    noDependencies: '종속성 또는 연결 없음',
    connectionRequired: '{{name}}: 필수 연결',
    dependencyOptional: '{{name}}(선택)',
    sectionVersions: '버전 및 변경 내역',
    versionCurrent: '설치됨',
    versionRevoked: '해지됨',
    firstRelease: '최초 릴리스',
    publishedOn: '{{date}} 게시됨',
    sectionSource: '출처',
    publisher: '적응 게시자',
    publisherVerified: '인증된 게시자',
    origin: '기반',
    originCleanRoom: '기능 설명을 바탕으로 작성됨',
    originOriginal: 'Rox용으로 작성됨',
    license: '라이선스',
    version: '버전',
    contentHash: '릴리스 해시',
    signatureVerified: '서명 확인됨',
    signatureUnverified: '서명이 확인되지 않아 설치가 차단되었습니다.',
    sectionHealth: '상태 및 진단',
    healthOk: '정상 작동',
    healthDegraded: '문제와 함께 작동 중',
    healthFailed: '작동하지 않음',
    healthLastCheck: '마지막 확인: {{time}}',
    healthErrorCode: '오류 코드 {{code}}',
    lastOperation: '마지막 작업 {{id}}: {{status}}',
    unsupportedBanner:
      '이 확장 프로그램은 이 기기에서 작동하지 않습니다: {{reason}}',
    unsupportedNoReason: '이 확장 프로그램은 이 기기에서 작동하지 않습니다.',
    revokedBanner: '이 릴리스는 해지되었습니다: {{reason}}',
    policyBlocked: '조직에서 이 확장 프로그램을 허용하지 않습니다',
    planInstallTitle: '{{profile}} 프로필에 {{name}} 설치',
    planEnableTitle: '{{profile}} 프로필에서 {{name}} 켜기',
    planDisableTitle: '{{profile}} 프로필에서 {{name}} 끄기',
    planUpdateTitle: '{{profile}} 프로필에서 {{name}} 업데이트',
    planRollbackTitle: '{{name}}의 이전 버전 복원',
    planRemoveTitle: '{{profile}} 프로필에서 {{name}} 제거',
    planLoading: '변경 계획을 준비하는 중…',
    planNewDependencies: '함께 설치됨',
    planPermissionsAdded: '새 권한',
    planPermissionsRemoved: '더 이상 사용하지 않는 권한',
    planWidens: '권한이 확대되었습니다. 다시 동의가 필요합니다.',
    planConsent: '{{profile}} 프로필에서 이 권한을 허용합니다',
    planAffectsSessions: '이 프로필의 모든 세션에 적용됩니다',
    planAffectsAgents: {
      other: '에이전트 {{count}}개가 이 프로필을 사용합니다',
    },
    planRestartRequired: '완료하려면 Rox를 재시작해야 합니다',
    planNoRestart: '재시작이 필요하지 않습니다',
    planDataKept:
      '문서, 세션 및 레이아웃은 그대로 유지됩니다. 확장 프로그램 데이터는 별도 작업으로만 삭제됩니다.',
    planBlocked: '이 변경 사항을 적용할 수 없습니다: {{reason}}',
    confirmInstall: '설치',
    confirmEnable: '켜기',
    confirmDisable: '끄기',
    confirmUpdate: '업데이트',
    confirmRollback: '복원',
    confirmRemove: '제거',
    progressApplying: '변경 사항을 적용하는 중…',
    resultInstalled: '{{name}}이(가) 설치되었습니다',
    resultEnabled: '{{name}}이(가) 켜졌습니다',
    resultDisabled:
      '{{name}}이(가) 꺼졌습니다. 더 이상 이벤트를 수신하지 않습니다.',
    resultUpdated: '{{name}}이(가) {{version}} 버전으로 업데이트되었습니다',
    resultRolledBack: '{{name}}이(가) {{version}} 버전으로 복원되었습니다',
    resultRemoved:
      '{{name}}이(가) 제거되었습니다. 데이터는 직접 삭제할 때까지 유지됩니다.',
    resultRestartPending: '저장되었습니다. 완료하려면 Rox를 재시작하세요.',
    resultRestored: '변경에 실패했습니다. {{version}} 버전으로 복원되었습니다.',
    resultFailed: '변경에 실패했습니다: {{reason}}',
    resultRefused: '변경이 거부되었습니다: {{reason}}',
    resultCancelled: '변경이 취소되었습니다',
    resultUnknown: '결과를 알 수 없습니다. 서비스가 응답하지 않았습니다.',
    checkStatus: '상태 확인',
    confirmRevokeTitle: '이 권한을 해지할까요?',
    confirmRevokeBody:
      '{{name}}이(가) 이 액세스를 즉시 잃습니다. 이 권한이 필요한 기능은 작동을 멈춥니다.',
    revokeDone: '권한이 해지되었습니다. 새 요청은 거부됩니다.',
    revokeFailed: '권한을 해지하지 못했습니다: {{reason}}',
    profileLabel: '프로필',
    profileInUse: '세션에서 사용 중',
    profilePersonal: '개인',
    profileTeam: '팀',
    profileExtensionsCount: {
      other: '확장 프로그램 {{count}}개 켜짐',
    },
    profileManage: '이 프로필 관리',
    profilesEmpty: '프로필 없음',
    loading: '확장 프로그램 불러오는 중…',
    emptyBrowseTitle: '카탈로그가 비어 있습니다',
    emptyInstalledTitle: '이 프로필에 확장 프로그램이 없습니다',
    emptyInstalledBody: '카탈로그를 둘러보고 추가해 보세요.',
    emptyUpdatesTitle: '모든 항목이 최신 상태입니다',
    emptySearchTitle: '“{{query}}”와(과) 일치하는 확장 프로그램이 없습니다',
    loadFailed: '카탈로그를 불러오지 못했습니다.',
    refreshFailed: '새로 고치지 못했습니다. 이전 결과를 표시합니다.',
    detailLoadFailed: '이 확장 프로그램을 불러오지 못했습니다.',
    detailNotFound: '이 확장 프로그램은 카탈로그에 없습니다',
    error_forbidden: '이 프로필을 변경할 권한이 없습니다',
    error_not_found: '찾을 수 없음',
    error_policy_denied: '조직에서 이를 허용하지 않습니다',
    error_consent_missing: '동의가 누락되었거나 계획이 변경되었습니다',
    error_program_cannot_consent: '사람만 동의할 수 있습니다',
    error_plan_stale: '프로필이 변경되었습니다. 계획을 다시 검토하세요.',
    error_plan_expired: '계획이 만료되었습니다. 다시 검토하세요.',
    error_release_revoked: '이 릴리스는 해지되었습니다',
    error_release_not_bundled:
      '이 버전은 현재 Rox 빌드에 포함되어 있지 않습니다',
    error_platform_unsupported: '이 기기에서 지원되지 않습니다',
    error_rox_too_old: '더 최신 버전의 Rox가 필요합니다',
    error_has_dependents: '다른 확장 프로그램이 이 항목에 의존합니다',
    error_no_previous_version: '복원할 이전 버전이 없습니다',
    error_operation_in_progress:
      '다른 변경 작업이 실행 중입니다. 잠시 후 다시 시도하세요.',
    error_not_installed: '이 프로필에 설치되어 있지 않습니다',
    error_unknown_package: '알 수 없는 확장 프로그램입니다',
    error_activation_failed: '확장 프로그램을 시작하지 못했습니다',
    error_health_check_failed: '상태 검사에 실패했습니다',
    error_restore_failed: '이전 버전을 복원하지 못했습니다',
    error_idempotency_key_reused: '이 요청은 이미 다른 변경에 사용되었습니다',
    error_unreachable: 'Rox로부터 응답이 없습니다',
    error_invalid_response: 'Rox로부터 예기치 않은 응답을 받았습니다',
    error_unknown: '문제가 발생했습니다',
  },
} as const;
