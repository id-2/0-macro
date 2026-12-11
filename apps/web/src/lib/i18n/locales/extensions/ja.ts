// Localized extension namespaces for `ja` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: '拡張機能',
  persistListFilters: '一覧フィルターを保持',
  persistListFiltersDescription:
    'このデバイスで再読み込みしても、一覧フィルターと最後に選択したタブを保持します。',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: '{{series}} のグラフ',
    choiceReadOnly: '返信で回答してください。',
    choiceSend: '送信',
    choiceSending: '送信中…',
    choiceSent: '送信済み',
    choiceTooLate: 'エージェントはすでにこの回答を待機していません。',
    choiceFailed: '送信できませんでした。もう一度お試しください。',
    textVersionShow: 'テキスト版を表示',
    textVersionHide: 'テキスト版を非表示',
  },
  extActionReview: {
    card_name: 'アクションレビュー',
    card_summary: 'ツール呼び出し前にモデルによるリスク推奨を表示します。',
    card_description:
      'エージェントがツールを実行する前に、モデルが呼び出し内容とリクエストを比較してリスクを評価します。リスクの高い呼び出しは確認待ちで保留されます。常にホストポリシーが優先されるため、許可の推奨が出ても禁止操作が解除されることはありません。',
    help_overview:
      'レビューごとにモデルリクエストが 1 回追加で発生します。常にホストルールがレビュアーに優先されるため、モデルが許可を推奨しても禁止された書き込みはブロックされたままになります。',
    listing_task: '実行前にリスクの高いツール呼び出しをレビューする',
    listing_example:
      'リスクの高い書き込みを所有者の承認待ちで保留しつつ、ホストポリシーの拒否が絶対に回避されないようにします。',
    listing_cap_advise: 'ツール実行前の参考リスク分類（低・中・高）',
    listing_cap_hold:
      'リスクの高い呼び出しを所有者の確認待ちにするオプションの保留機能',
    listing_cap_host_wins:
      '常にホストポリシーが優先: モデルの許可推奨でホストの拒否を回避不可',
    listing_first_run: 'アクションレビューパネルを開く',
    kw_review: 'レビュー',
    kw_safety: '安全性',
    kw_approval: '承認',
    tool_review_status_title: 'アクションレビュー状況',
    panel_review: 'アクションレビュー',
    panel_settings: 'アクションレビュー',
    perm_sessions_read_reason:
      'リスク評価のため、保留中のツール呼び出しとセッションコンテキストを検査します。',
    perm_model_call_reason:
      'ツール実行前に参考リスク推奨をモデルへ問い合わせます。',
    setting_mode_label: 'リスクの高い呼び出しへの対応',
    setting_mode_help:
      '拒否推奨の際に注記のみを表示するか、確認のため呼び出しを保留するかを選択します。',
    setting_mode_recommend: '推奨のみを表示',
    setting_mode_hold: '推奨を表示して確認を求める',
    'setting_reviewed-tools_label': 'レビュー対象のツール',
    'setting_reviewed-tools_help':
      '書き込み／外部呼び出しのみに限定するか、すべてのツール呼び出しをレビューするかを選択します。',
    'setting_reviewed-tools_write': '書き込みおよび外部ツールのみ',
    'setting_reviewed-tools_all': 'すべてのツール呼び出し',
    'setting_fail-closed_label': 'レビュアー失敗時に所有者へ確認する',
    'setting_fail-closed_help':
      '有効にすると、レビュアーの応答が不正またはタイムアウトした場合に所有者の確認待ちで呼び出しを保留します。',
    ui_no_reviews:
      'このセッションでレビュー済みのツール呼び出しはまだありません。',
    ui_host_wins_note:
      'ホストのセキュリティルールが常に適用されます。モデルの許可推奨によって禁止操作が解除されることはありません。',
    ui_effective_run: '許可',
    ui_effective_prompt: '確認待ちで保留',
    ui_effective_refuse: 'ホストポリシーによりブロック',
    aria_review_card: 'アクションレビューの判定概要',
    aria_review_panel: 'アクションレビューサイドパネル',
    aria_settings_page: 'アクションレビュー設定',
    diag_sessions_read_missing: '権限 sessions.read が取り消されています。',
    diag_model_call_missing:
      '権限 model.call が取り消されているため、アクションレビューは呼び出しを評価できません。',
    error_failed: 'レビューが完了しませんでした。呼び出しは確認待ちです。',
    error_denied:
      'レビューによりこの呼び出しは非推奨と判定されました: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'アクティビティボード',
    card_summary:
      'プロジェクト横断の進行中作業を、実行環境の状態、完了結果、データの鮮度とともに表示します。',
    card_description:
      'プロジェクト全体のエージェント作業を 1 つのボードで確認できます。各カードにはセッションの状態、ランタイムの健全性、要注意項目、完了結果が表示されます。データソースが途切れた場合、誤って成功と表示せず、最後に確認された時刻を明示します。',
    help_overview:
      '鮮度が低下したカードには、ソース切断前に最後に確認された状態が表示されます。再接続すると、重複を生じさせることなくすべてのセッションが整合されます。',
    listing_first_run: 'アクティビティボードを開く',
    panel_board: 'アクティビティボード',
    panel_session_board: 'セッションアクティビティ',
    panel_settings: 'アクティビティボード',
    action_dismiss_attention: '注意通知を閉じる',
    command_open_board: 'アクティビティボードを開く',
    keyword_board: 'ボード',
    keyword_status: 'ステータス',
    tool_show_title: 'アクティビティボードのスナップショットを表示',
    perm_sessions_read_reason:
      '閲覧可能なセッションの状態と完了結果を読み取ります。',
    perm_tasks_read_reason:
      'アクティブなセッションに紐付くタスクとプロジェクト分類を読み取ります。',
    perm_profile_read_reason:
      'プロファイル内のセッションの実行ランタイムの健全性を読み取ります。',
    'setting_stale-after-seconds_label': 'データを古いとみなすまでの秒数',
    'setting_stale-after-seconds_help':
      'ソースからの確認がない状態でカードに古い表示を出すまでの秒数です（15〜900）。',
    'setting_group-by_label': 'グループ化',
    'setting_group-by_project': 'プロジェクト',
    'setting_group-by_executor': '実行環境',
    'setting_group-by_status': 'ステータス',
    'setting_recent-completed-limit_label': '最近完了したカード数',
    'setting_show-offline-executors_label':
      'オフラインの実行環境をカードに表示',
    column_working: '作業中',
    column_attention: '要確認',
    column_completed: '完了',
    column_failed: '失敗',
    freshness_live: '最新',
    freshness_stale: '{{time}} 時点のデータ',
    freshness_recovering: '更新中',
    executor_connected: '接続済み',
    executor_offline: 'オフライン',
    executor_reconnecting: '再接続中',
    ui_empty: 'アクティブまたは最近のエージェントセッションはありません。',
    error_source_lost:
      '接続が失われました。最後に確認された状態を表示しています。',
    error_permission_denied:
      'この拡張機能にはセッションを読み取る権限がありません。',
  },
  extAgentBrowser: {
    card_name: 'エージェントブラウザ',
    card_summary:
      'エージェントに分離ブラウザを操作させ、会話内にライブプレビューを表示します。',
    card_description:
      '選択したランタイム上でエージェントが分離ブラウザを開き、ページ操作やスクリーンショット取得を行ってライブプレビューカードを表示します。いつでも操作を引き継いだり制御を取り消したりできます。30 分間操作がないセッションは自動で閉じられます。',
    help_overview:
      '許可されたページを開くようエージェントに依頼してください。会話内に「引き継ぐ」と「制御を取り消す」ボタン付きのライブプレビューカードが表示されます。',
    listing_first_run: 'アクティブなブラウザセッションをすべて取り消す',
    tool_open_title: '分離ブラウザを開く',
    tool_run_title: 'ブラウザ操作を実行',
    tool_preview_title: 'プレビューフレームを取得',
    tool_close_title: 'ブラウザセッションを閉じる',
    action_revoke: '制御を取り消す',
    action_take_over: '引き継ぐ',
    command_revoke_all: 'すべてのブラウザ制御を取り消す',
    panel_settings: 'エージェントブラウザ',
    adapter_browser_host: '分離ブラウザ実行アダプター',
    perm_sessions_read_reason:
      '各ブラウザセッションを所有するエージェントセッションに紐付けます。',
    perm_computer_control_reason:
      '選択したランタイム上で分離ブラウザを起動して操作します。',
    perm_process_launch_reason:
      '選択したランタイム上で分離 Chromium プロセスを起動します。',
    perm_network_connect_reason: '許可したホストのみを開きます。',
    perm_files_write_reason:
      'ブラウザセッションが閉じるまで一時スクリーンショットを保存します。',
    setting_allowed_hosts_label: '許可されたホスト',
    setting_allowed_hosts_help:
      'ブラウザがアクセスできるホスト名をカンマ区切りで指定します（例: 127.0.0.1, localhost）。',
    setting_idle_timeout_label: 'アイドルタイムアウト（分）',
    setting_run_timeout_label: '操作タイムアウト（秒）',
    setting_preview_enabled_label: 'チャットにライブプレビューフレームを表示',
    state_live: 'ライブ',
    state_ended: '終了',
    state_revoked: '取り消し済み',
    state_unavailable: '利用不可',
    ui_frame_sequence: 'フレーム #{{seq}}',
    ui_no_frame: 'プレビューフレームを利用できません',
    ui_revoked_notice:
      '制御が取り消されました。以降のブラウザ操作は実行されません。',
    ui_takeover_notice: 'このブラウザセッションを引き継ぎました。',
    diag_missing_control: 'ブラウザ制御の権限が付与されていません。',
    diag_missing_hosts: '許可されたホストが設定されていません。',
    error_control_revoked:
      '制御が取り消されました。続行するには新しいセッションを開いてください。',
    error_host_not_allowed: 'このホストは許可リストに含まれていません。',
    error_browser_missing:
      'このランタイムに Chromium ブラウザが見つかりませんでした。',
    error_session_not_owned:
      'このブラウザセッションは別のエージェントセッションに属しています。',
  },
  extAgentGraph: {
    card_name: 'エージェントグラフ',
    card_summary:
      'タスク、セッション、ツール呼び出し、サブエージェントのライブマップです。',
    card_description:
      'タスク、セッション、ツール呼び出し、サブエージェント間のつながりをリアルタイムで表示します。ノードを開くと参照元へ移動できます。開く権限のないセッションやブランチは表示されません。',
    help_overview:
      'タスクやセッションの横にエージェントグラフを開くと、サブエージェントやツールの実行状況をリアルタイムで確認できます。ノードをクリックすると詳細を確認し、参照元へ移動できます。',
    listing_task:
      'タスク、エージェントセッション、ツール呼び出し、サブエージェントのつながりをリアルタイムで追跡します。',
    listing_example:
      'タスク実行を開き、そのセッション、ツール呼び出し、委任されたサブエージェントの実行を 1 つのツリーで確認します。',
    listing_first_run: 'エージェントグラフを開く',
    cap_live_graph:
      'タスク、セッション、ツール呼び出し、サブエージェントのライブグラフ',
    cap_jump_source: '任意のノードから参照元のセッションやタスクへ移動',
    cap_visibility_filter:
      'プライベートセッションおよびブランチの厳格な可視性フィルタリング',
    keyword_graph: 'グラフ',
    keyword_subagents: 'サブエージェント',
    keyword_lineage: '系統',
    panel_graph: 'エージェントグラフ',
    panel_overview: 'エージェントグラフ概要',
    panel_settings: 'エージェントグラフ',
    action_open_graph: 'エージェントグラフで開く',
    action_open_source: '参照元を開く',
    command_open_graph: 'エージェントグラフを開く',
    perm_sessions_read_reason:
      'グラフを描画するため、閲覧可能なセッション、ツール呼び出し、サブエージェントを読み取ります。',
    perm_tasks_read_reason: 'セッションを開始したタスクを表示します。',
    'setting_window-hours_label': '概要の対象期間（時間）',
    'setting_window-hours_help':
      '概要に含める直近セッションの時間範囲です（1〜168）。',
    'setting_max-sessions_label': '概要のセッション数',
    'setting_max-sessions_help':
      '概要グラフに表示する最大セッション数です（1〜100）。',
    'setting_turns-per-session_label': 'セッションあたりのターン数',
    'setting_turns-per-session_help':
      '各セッションで表示する直近ターン数です（1〜20）。',
    'setting_color-by_label': '色分けの基準',
    'setting_color-by_help':
      'ノードを種別で色分けするか、ライブステータスで色分けするかを選択します。',
    'setting_color-by_type': 'ノード種別',
    'setting_color-by_status': 'ライブステータス',
    kind_task: 'タスク',
    kind_session: 'セッション',
    kind_turn: 'ターン',
    kind_tool: 'ツール呼び出し',
    kind_subagent: 'サブエージェント',
    kind_more: '前のステップ',
    status_running: '実行中',
    status_waiting: '待機中',
    status_queued: 'キュー済み',
    status_done: '完了',
    status_failed: '失敗',
    status_cancelled: 'キャンセル済み',
    status_idle: 'アイドル',
    ui_empty: '表示可能なエージェントのアクティビティはまだありません。',
    ui_filter_all: 'すべてのノード',
    ui_filter_active: 'アクティブのみ',
    ui_zoom_in: '拡大',
    ui_zoom_out: '縮小',
    ui_node_count: '{{count}} 個のノード',
    ui_earlier_steps: '以前のステップ: +{{count}}',
    ui_click_to_show: 'クリックして展開',
    state_truncated: 'グラフは省略されています（ノード上限: {{count}}）。',
    help_collapsed:
      '完了したターンは折りたたまれた状態で表示されます。ノードを展開してステップを確認してください。',
    error_no_permission:
      'グラフを表示するにはエージェントセッションの読み取り権限が必要です。',
    error_no_task_permission:
      'グラフを表示するにはタスクの読み取り権限が必要です。',
    error_load_failed:
      'グラフが参照元を開けませんでした。もう一度お試しください。',
    error_source_unavailable: '参照元のオブジェクトは利用できません。',
    aria_graph_region: 'エージェントグラフパネル',
    aria_graph_canvas: 'エージェントグラフ図',
    aria_toggle_active: 'アクティブノードのフィルタを切り替え',
    aria_toggle_color: 'ノードの色分けモードを切り替え',
    aria_zoom_in: 'グラフを拡大',
    aria_zoom_out: 'グラフを縮小',
    aria_select_node: 'ノード {{label}} を検査',
    aria_node_details: '選択したノードの詳細',
    aria_open_source: '参照元オブジェクトを開く',
    aria_settings_region: 'エージェントグラフ設定',
  },
  extAgentSessionInspector: {
    card_name: 'インスペクター',
    card_summary:
      '厳格なシークレットマスク機能を備えたセッションの統計と診断です。',
    card_description:
      'Rox がエージェントセッションについて記録した内容を表示します。ターンとステップごとに整理されたイベント、イベント単位の失敗箇所の特定、さらにトークン、キャッシュ、レイテンシ、モデル時間、ツール時間のターン別統計を確認できます。シークレットは UI とエクスポートの両方で非表示になり、他者のセッションにはアクセスできません。',
    help_overview:
      'アクセス権のあるエージェントセッションの横にインスペクターを開いてください。「イベント」と「統計」を切り替えたり、イベント種別でフィルタして失敗箇所を特定したり、マスク済みの診断 JSON をエクスポートしたりできます。',
    listing_task:
      'エージェントセッションの失敗を診断し、ターンごとのトークン数とレイテンシ統計を検査します。',
    listing_example:
      '3 ターンのセッションを「tool」でフィルタして失敗した呼び出しを特定し、そのターンとステップの系統を検査します。',
    listing_first_run: 'インスペクターを開く',
    cap_events_log:
      '種別フィルタと失敗箇所特定機能付きのターン・ステップ別イベントログ',
    cap_statistics:
      'ターン別統計: トークン数、キャッシュヒット率、初回トークンレイテンシ、モデル時間、ツール時間',
    cap_redacted_export:
      'UI と JSON 診断エクスポートでの多層防御シークレットマスク',
    keyword_inspector: 'インスペクター',
    keyword_diagnostics: '診断',
    keyword_statistics: '統計',
    panel_inspector: 'インスペクター',
    panel_settings: 'インスペクター',
    action_open_inspector: 'インスペクターで開く',
    action_export: '診断をエクスポート',
    action_locate_failure: '失敗箇所へ移動',
    command_export_diagnostics: 'セッション診断をエクスポート',
    tool_inspect_session_title: 'セッション診断を検査',
    perm_sessions_read_reason:
      'すでに開く権限のあるセッションのマスク済みイベントと統計を表示します。',
    'setting_default-view_label': 'デフォルトのタブ',
    'setting_default-view_help':
      'インスペクターを開いたときに「イベント」と「統計」のどちらを表示するか選択します。',
    'setting_extra-redaction-patterns_label': '追加のマスクパターン',
    'setting_extra-redaction-patterns_help':
      'ホストのマスクルールに加えて適用する正規表現パターンです。組み込みルールは無効化できません。',
    view_events: 'イベント',
    view_statistics: '統計',
    filter_type: '種別でフィルタ',
    filter_failures_only: '失敗のみ',
    status_ok: '正常',
    status_running: '実行中',
    status_failed: '失敗',
    status_cancelled: 'キャンセル済み',
    ui_turn_step: 'ターン {{turn}} · ステップ {{step}}',
    ui_ancestry: 'ターン {{turn}} / ステップ {{step}}',
    ui_open_session_first:
      'イベントと統計を検査するにはエージェントセッションを開いてください。',
    ui_no_events: 'このセッションに一致するイベントは記録されていません。',
    col_turn: 'ターン',
    col_steps: 'ステップ数',
    col_tokens: 'トークン',
    col_cache: 'キャッシュ',
    col_first_token: '初回トークン',
    col_model_ms: 'モデル',
    col_tool_ms: 'ツール',
    col_errors: 'エラー',
    toast_export_ready:
      'マスク済みの診断 JSON をダウンロードするには、セッション上でインスペクターを開いてください。',
    redacted: '[非表示]',
    help_redaction:
      'シークレット、ヘッダー、生のツール引数、メタデータは画面表示とエクスポートの両方で非表示になります。',
    error_no_access: 'このセッションへのアクセス権がありません。',
    error_no_permission:
      'インスペクターにはエージェントセッションの読み取り権限が必要です。',
    aria_inspector_region: 'セッションインスペクターパネル',
    aria_settings_region: 'セッションインスペクター設定',
    aria_view_tabs: 'インスペクタービュー',
    aria_tab_events: 'セッションイベントを表示',
    aria_tab_statistics: 'セッション統計を表示',
    aria_locate_failure: '最初の失敗イベントへ移動',
    aria_export_diagnostics: 'マスク済み診断 JSON をエクスポート',
    aria_failures_only: '失敗イベントのみ表示',
    aria_select_event:
      'ターン {{turn}} ステップ {{step}} のイベント {{type}} を選択',
    aria_event_detail: '選択したイベントの詳細と系統',
    aria_stats_table: 'ターン別のセッション統計',
  },
  extAgentTerminals: {
    card_name: 'エージェントターミナル',
    card_summary: 'エージェントのターミナルを監視し、操作を引き継ぎます。',
    card_description:
      'ツール呼び出しの間も開いたままになり、セッションの横にタブとして表示されるターミナルをエージェントに提供します。出力の監視、操作の引き継ぎ、コマンド停止を行えます。他のプロファイルからはストリームが見えません。',
    help_passwords:
      'エージェントにパスワードを入力させないでください。ご自身で入力してください。',
    listing_first_run: 'エージェントターミナルを開く',
    panel_terminals: 'エージェントターミナル',
    panel_settings: 'エージェントターミナル設定',
    action_take_over: '操作を引き継ぐ',
    action_stop: '停止',
    adapter_terminal: 'エージェントターミナル PTY 実行アダプター',
    tool_open_title: 'ターミナルを開く',
    tool_send_title: 'ターミナルに送信',
    tool_read_title: 'ターミナル出力を読み取る',
    tool_signal_title: 'ターミナルにシグナルを送信',
    tool_close_title: 'ターミナルを閉じる',
    tool_list_title: 'ターミナルを一覧表示',
    perm_sessions_read_reason:
      'ターミナルをアクティブなセッションとその所有プロファイルに紐付けます。',
    perm_process_launch_reason: 'セッションのマシン上でシェルを起動します。',
    'setting_max-agent-terminals_label': '同時に開けるターミナルの上限',
    'setting_max-read-bytes_label': '最大読み取りバッファー（バイト）',
    'setting_idle-silence-ms_label': '無出力待機時間（ミリ秒）',
    'setting_timeout-ms_label': 'コマンド待機タイムアウト（ミリ秒）',
    setting_cols_label: 'ターミナル列数',
    setting_rows_label: 'ターミナル行数',
    badge_agent_control: 'エージェント操作中',
    badge_user_control: 'ユーザー操作中',
    label_terminal_output: 'ターミナル出力',
    state_no_terminals: 'このセッションにアクティブなターミナルはありません。',
    toast_stopped: 'ターミナルを停止しました。',
    error_taken_over:
      'このターミナルはあなたが操作中です。エージェントは読み取りのみ可能です。',
    error_limit: 'ターミナルの上限に達しました。先にいずれかを閉じてください。',
    error_not_found: 'ターミナルが見つかりません。',
  },
  extAgentTraces: {
    card_name: 'エージェントトレース',
    card_summary:
      'シークレット除去機能付きのツール呼び出し、待機、エラー、サブエージェントのタイムラインです。',
    card_description:
      '各ターンでエージェントが何に時間を使っているか（ツール呼び出し、ユーザー待機、エラー、サブエージェント）を可視化します。スパンのフィルタリング、最長の重複呼び出しの特定、ターン間の比較、マスク済みの OTLP JSON または HTML のエクスポートが行えます。',
    help_overview:
      '閲覧可能なエージェントセッションでトレースパネルを開くと、フェーズごとの合計時間の確認、最も遅い重複呼び出しの特定、マスク済みタイムラインのエクスポートができます。',
    listing_task:
      'ツール、待機、エラー、サブエージェント全体でエージェントのターンが費やした時間を検査します。',
    listing_example:
      '重複する 3 つのツール呼び出しの中から最も遅いものを特定し、マスク済みのトレーススナップショットをエクスポートします。',
    listing_first_run: 'エージェントトレースを開く',
    cap_waterfall: 'フェーズ内訳と区間和集合付きのターンウォーターフォール',
    cap_slowest_call: '最長の重複呼び出しを自動で強調表示',
    cap_redacted_export: 'UI、OTLP JSON、HTML エクスポートでのシークレット除去',
    keyword_traces: 'トレース',
    keyword_waterfall: 'ウォーターフォール',
    keyword_otlp: 'otlp',
    panel_trace: 'トレース',
    panel_overview: 'トレース一覧',
    panel_settings: 'エージェントトレース',
    action_trace_session: 'このセッションをトレース',
    action_export_otlp: 'OTLP JSON をエクスポート',
    action_export_html: 'HTML スナップショットをエクスポート',
    command_open_traces: 'エージェントトレースを開く',
    tool_agent_traces_title: 'エージェントトレースを検査',
    perm_sessions_read_reason:
      'タイムラインを構築するため、開く権限のあるセッションのマスク済みログ投影を読み取ります。',
    perm_network_connect_reason:
      '任意: マスク済みの OTLP トレースを設定済みのコレクターホストへ送信します。',
    'setting_redaction-patterns_label': '追加のマスクパターン',
    'setting_redaction-patterns_help':
      '組み込みのシークレットルールに加えて適用する正規表現パターン（カンマまたは改行区切り）。',
    'setting_export-includes-arguments_label':
      'エクスポートにマスク済み引数を含める',
    'setting_export-includes-arguments_help':
      'デフォルトはオフです。オンにしても検出されたシークレットはすべて [redacted] に置換されます。',
    'setting_otlp-endpoint_label': 'OTLP/HTTP トレースエンドポイント',
    'setting_otlp-endpoint_help':
      '自動ターンエクスポート用の任意のコレクター URL です。',
    'setting_auto-export_label': '完了したターンを自動エクスポート',
    'setting_auto-export_help':
      'デフォルトはオフです。任意の network.connect 権限が必要です。',
    phase_waiting: 'ユーザー待機中',
    phase_startup: '開始中',
    phase_compaction: '圧縮中',
    phase_tools: 'ツール',
    phase_subagents: 'サブエージェント',
    phase_writing: '出力中',
    phase_thinking: '思考中',
    phase_model: 'モデル',
    filter_all: 'すべて',
    filter_tools: 'ツール',
    filter_subagents: 'サブエージェント',
    filter_waits: '待機',
    filter_errors: 'エラー',
    label_slowest: '最遅の呼び出し',
    ui_turn_label: 'ターン #{{index}}',
    ui_compare_none: '比較なし',
    ui_compare_heading: 'ターン比較',
    ui_filter_placeholder: 'スパンをフィルタ…',
    ui_open_session_first:
      'トレースを検査するにはエージェントセッションを開いてください。',
    ui_no_turns: 'このセッションに記録されたターンはまだありません。',
    ui_timing_unavailable:
      'リプレイされた履歴が検出されました。スパンごとの所要時間は概算になる場合があります。',
    help_redaction:
      'UI 表示とエクスポートでは、鍵、トークン、パスワードが [redacted] に置換されます。',
    error_no_permission:
      'エージェントトレースにはエージェントセッションの読み取り権限が必要です。',
    error_no_turn: 'このセッションには該当するターンがありません。',
    error_export_blocked:
      '自動エクスポートには任意の network.connect 権限が必要です。',
    error_collector_failed: 'OTLP コレクターがトレースを受け入れませんでした。',
    aria_traces_region: 'エージェントトレースパネル',
    aria_overview_region: 'エージェントトレース概要',
    aria_settings_region: 'エージェントトレース設定',
    aria_select_turn: 'ターンを選択',
    aria_compare_turn: '比較するターンを選択',
    aria_filter_query: 'テキストでスパンをフィルタ',
    aria_filter_kind: 'カテゴリでスパンをフィルタ',
    aria_export_otlp: 'マスク済み OTLP JSON をエクスポート',
    aria_export_html: 'マスク済み HTML スナップショットをエクスポート',
  },
  extCatalogSources: {
    card_name: 'カタログソース',
    card_summary:
      '署名済みの外部拡張機能インデックスをキュレーターの下書きキューにインポートします。',
    card_description:
      'キュレーター向けに署名済みのサードパーティ拡張機能インデックスソースを追加します。検証済みの項目はすべてキュレーターのレビュー用下書きとしてのみステージングされ、自動公開や直接インストールは行われません。この拡張機能を無効にしても、メインの Rox Marketplace は引き続き動作します。',
    help_overview:
      '各ソース URL とピン留めした Ed25519 公開鍵を設定してください。署名が無効または欠落している場合、下書きは作成されず拒否されます。',
    listing_first_run: 'キュレーター下書きキューを開く',
    panel_settings: 'カタログソース',
    panel_drafts: 'キュレーター下書き（外部）',
    command_import: '署名済みインデックスをキュレーター下書きにインポート',
    tool_read_title: 'カタログソースと下書きを一覧表示',
    perm_network_connect_reason:
      '署名済みインデックスファイルと分離された Ed25519 署名をダウンロードします。',
    perm_profile_read_reason:
      '設定済みの外部カタログソースとステージングされた下書きを読み取ります。',
    perm_profile_write_reason:
      '外部カタログソースの定義とピン留めした公開鍵を保存します。',
    perm_catalog_propose_reason:
      '検証済みの外部拡張機能エントリを公開・インストールせずにキュレーター下書きとして提出します。',
    setting_sources_label: '署名済みインデックスソース',
    setting_sources_help:
      'ピン留めした Ed25519 公開鍵と対になった HTTPS インデックス URL の一覧です。',
    setting_max_bytes_label: '最大インデックスサイズ（バイト）',
    setting_timeout_label: '取得タイムアウト（ミリ秒）',
    ui_draft_badge: '下書き（キュレーターのレビューが必要）',
    ui_no_drafts: 'ステージングされた外部インデックスの下書きはまだありません',
    ui_source_hash: 'コンテンツハッシュ: {{hash}}',
    ui_import_requested:
      '署名済みインデックスのインポートをキュレーター下書きにステージングしました',
    error_signature_invalid:
      'インデックスの署名がピン留めされた鍵と一致しません。インポートは行われませんでした。',
    error_signature_missing:
      'インデックスに分離署名が付属していません。インポートは行われませんでした。',
    error_not_curator:
      '外部インデックスをインポートできるのはキュレーターのみです。',
    error_fetch_failed: 'インデックスをダウンロードできませんでした。',
    error_too_large: 'インデックスが許可された最大サイズを超えています。',
    diag_no_network:
      'ネットワーク権限が付与されていないため、外部インデックスのインポートは無効になっています。',
    diag_invalid_source_url:
      '設定されたソース URL の一部が有効な HTTPS エンドポイントではありません。',
  },
  extChatStyling: {
    card_name: '会話スタイル',
    card_summary:
      'ライト／ダーク両テーマで Rox デザイントークンを使用した、元に戻せるメッセージ・入力欄・アクティビティのスタイル設定です。',
    card_description:
      'Rox のセマンティックデザイントークンだけを使って、ユーザーメッセージ、入力欄、ツール行、作業インジケーターの別スタイルを提供します。ライトテーマとダークテーマの両方に対応し、切り替え時も下書きやフォーカスを保持します。無効にすると直ちに標準の外観に戻ります。',
    help_overview:
      'システムで視差効果を減らす設定が有効な場合、アニメーションは自動でオフになります。無効化すると属性を一切残さず標準スタイルに戻ります。',
    listing_first_run: '会話スタイルをプレビュー',
    panel_style_preview: '会話スタイルプレビュー',
    panel_settings: '会話スタイル',
    command_toggle_styling: '会話スタイルを切り替え',
    'setting_user-bubbles_label': 'ユーザーメッセージを吹き出し表示にする',
    setting_composer_label: '入力欄スタイル',
    setting_composer_default: '標準',
    setting_composer_raised: '立体',
    'setting_tool-rows_label': 'ツール呼び出し行',
    'setting_tool-rows_surface': '塗りつぶし',
    'setting_tool-rows_outline': '枠線',
    'setting_tool-rows_plain': 'シンプル',
    'setting_compact-work-rows_label': 'コンパクトな作業行',
    'setting_work-indicator_label': '作業インジケーター',
    'setting_work-indicator_rox': '標準',
    'setting_work-indicator_grid': 'グリッド',
    'setting_work-indicator_dots': 'ドット',
    'setting_label-shimmer_label': '作業中ラベルのシマー効果',
    'setting_code-chips_label': '枠線付きインラインコードチップ',
    ui_preview_user_msg: '下書きメッセージのプレビュー',
    ui_preview_tool_row: 'ワークスペースのチェックを実行中',
    error_variant_invalid:
      '無効なスタイルバリアントが拒否されたため、標準の会話表示を維持しました。',
    diag_variant_unmounted:
      '会話スタイルは有効ですが、現在チャットルートが接続されていません。',
  },
  extComputerControl: {
    card_name: 'コンピュータ操作',
    card_summary:
      'macOS または Windows で指定した 1 つのウィンドウ内でのみエージェントに操作させます。',
    card_description:
      'エージェントはあなたが選んだ 1 つのウィンドウのみを閲覧・操作できます。パスワード、サインイン画面、権限プロンプト、その他のウィンドウには一切触れられません。アクセスを取り消すと入力は即座に停止します。',
    tool_act_title: '選択したウィンドウを操作',
    adapter_desktop_title: 'デスクトップウィンドウ操作アダプター',
    panel_settings: 'コンピュータ操作',
    perm_computer_control_reason:
      '選択した 1 つのウィンドウに限定して画面の観察やクリック・入力を送信します。',
    perm_sessions_read_reason:
      'ウィンドウのリースをアクティブなエージェントセッションに紐付けます。',
    perm_process_launch_reason:
      'macOS または Windows で署名済みの Rox デスクトップヘルパーを起動します。',
    setting_system_input_label: 'システムのマウスとキーボードの使用要求を許可',
    setting_lease_label: 'アクセス終了までの時間（分）',
    setting_max_hold_label: 'マウスの最大長押し時間（ミリ秒）',
    setting_protected_apps_label:
      'エージェントに一切触れさせない追加アプリ（カンマ区切り）',
    setting_screenshot_edge_label: 'スクリーンショットの長辺上限（px）',
    picker_title: 'エージェントに共有するウィンドウを選択',
    picker_empty: '現在共有できるウィンドウはありません。',
    action_grant_window: '選択したウィンドウを共有',
    action_revoke: 'アクセスを取り消す',
    action_stop: 'コンピュータ操作を停止',
    status_ready: 'ウィンドウ選択の準備完了',
    error_protected_surface:
      'このウィンドウは保護されているため操作できません。',
    error_window_not_selected:
      'エージェントは選択したウィンドウ内でのみ作業できます。',
    error_secure_field_focused:
      'パスワード入力欄がアクティブな間は入力が一時停止されます。',
    error_lease_revoked:
      'アクセスが取り消されました。もう一度ウィンドウを選択してください。',
    error_lease_expired:
      'アクセスの有効期限が切れました。もう一度ウィンドウを選択してください。',
    error_session_locked:
      '画面がロックされています。コンピュータ操作を一時停止しています。',
    error_helper_unavailable:
      'ヘルパーが実行されていません。拡張機能の設定を開いてください。',
    error_os_permission_missing:
      'システム設定で Rox ヘルパーにアクセシビリティと画面収録の権限を付与してください。',
    error_unsupported_platform:
      'コンピュータ操作は macOS および Windows デスクトップでのみ動作します。',
    help_undo:
      'すでに送信された入力は元に戻せません。次のステップに進む前にウィンドウを確認してください。',
  },
  extConnectionsManager: {
    card_name: '接続',
    card_summary: 'コネクタと外部 MCP サーバーを管理します。',
    card_description:
      '接続済みアプリとカスタム MCP サーバーを 1 ページで管理できます。サーバーの追加、接続テスト、オン／オフ切り替え、削除を行えます。オフになっているサーバーからはエージェントにツールが提供されません。',
    help_overview:
      'この拡張機能を無効にしても、保存済みの MCP サーバーは設定に残ります。サーバーを削除すると OAuth 認可も削除されます。',
    listing_first_run: 'MCP サーバーを追加',
    page_connections_title: '接続',
    action_add: 'MCP サーバーを追加',
    action_test: '接続をテスト',
    action_enable: '有効にする',
    action_disable: '無効にする',
    action_remove: '削除',
    tool_probe_title: 'MCP サーバー接続をテスト',
    tool_invoke_title: '管理対象 MCP ツールを呼び出す',
    perm_connections_manage_reason:
      'MCP サーバーの一覧表示、追加、有効化、無効化、テスト、削除を行います。',
    perm_sessions_read_reason:
      '開いているセッションの接続ステータスを更新します。',
    perm_network_connect_reason:
      'アドレスガードと組織の許可リストを通過した保存済みサーバーをプローブします。',
    setting_allowed_hosts_label: '許可されたサーバーホスト',
    setting_allowed_hosts_help:
      'カンマ区切りのホストパターンです（例: mcp.example.com, *.example.com）。空の場合は Rox アドレスガードのみを使用します。',
    setting_confirm_before_enable_label: 'サーバーを有効にする前に確認する',
    form_name_label: 'サーバー名',
    form_url_label: 'サーバー URL',
    status_enabled: '有効',
    status_disabled: '無効',
    test_ok: '接続しました。ツール数: {{count}}',
    test_failed: '接続できませんでした: {{reason}}',
    ui_empty: 'カスタム MCP サーバーはまだ追加されていません。',
    ui_server_added: 'サーバー {{name}} を追加しました。',
    error_host_not_allowed:
      'お使いの組織ではこのアドレスが許可されていません。',
    error_name_taken: 'この名前のサーバーはすでに存在します。',
    error_conflict:
      '一覧が変更されました。内容を確認してからもう一度お試しください。',
    error_invalid_draft: 'サーバー名、URL、ヘッダーを確認してください。',
    confirm_enable:
      'このサーバーはエージェントからのリクエストを受け取ります。オンにしますか？',
    diag_missing_permission:
      'MCP サーバーを管理するには connections.manage 権限を付与してください。',
  },
  extConnectorDingtalk: {
    card_name: 'DingTalk 業務データ',
    card_summary: 'dws を通じて Rox から DingTalk の予定を読み取ります。',
    card_description:
      'お使いのコンピュータで dws が使用している DingTalk アカウントを接続します。エージェントがアカウントで閲覧可能な予定を読み取ります。認可が拒否された場合は操作を停止し、Rox が再試行したり新しいサインインを開始したりすることはありません。Rox は dws をインストールしません。',
    tool_run_title: 'DingTalk の予定を読み取る',
    adapter_cli_title: 'dws プロバイダーアダプター',
    setting_bin_dir_label: 'dws があるフォルダ',
    setting_allow_changes_label: '変更を許可',
    setting_timeout_label: 'コマンド制限時間（ミリ秒）',
    help_admin:
      '組織の管理者が DingTalk 開発者コンソールで CLI アクセスを許可する必要があります。',
    detail_connected_as: '{{name}}（{{corp}}）としてサインイン中',
    account_title: 'DingTalk アカウント',
    status_connected: '接続済み',
    status_disconnected: '未接続',
    status_checking: '確認中',
    status_unavailable: '利用不可',
    action_connect: 'DingTalk に接続',
    action_sign_out: 'サインアウト',
    action_retry: '再試行',
    action_cancel: 'キャンセル',
    action_open: '認可ページを開く',
    sign_out_body:
      'そのコンピュータ上のターミナルにある CLI からもサインアウトされます。',
    perm_launch: '選択したコンピュータ上でベンダー CLI（dws）を実行します。',
    perm_read: 'アカウントで閲覧できるデータを読み取ります。',
    perm_write: '許可した後にデータを変更します。',
    perm_connect: 'アカウントのサインインとサインアウトを行います。',
    help_shared:
      'CLI はコンピュータごとに 1 つのサインインを保持し、Rox とターミナルで共有します。',
    help_disable:
      'この拡張機能をオフにすると、ツール、ガイド、アカウントセクションが削除されます。Rox のドキュメントとセッションはそのまま残ります。',
    error_cli_missing:
      'このコンピュータに dws がインストールされていません。Rox はインストールを行いません。ご自身でインストールするか、設定でフォルダを指定してください。',
    error_cli_not_executable:
      'dws は見つかりましたが実行できません。ファイルのアクセス権を確認してください。',
    error_platform:
      'DingTalk はこのコンピュータプラットフォームではサポートされていません。',
    error_no_runtime:
      'まずこの拡張機能を実行するコンピュータを選択してください。',
    error_signed_out:
      'DingTalk が接続されていません。拡張機能ページで接続してください。',
    error_unverified:
      'DingTalk のサインインを確認できませんでした。もう一度お試しください。',
    error_auth_denied:
      '認可が拒否されました。書き込みは行われず、新しいサインインも開始されませんでした。',
    error_change_not_allowed:
      'この操作はデータを変更します。この拡張機能では変更が許可されていません。',
    error_command_failed: 'コマンドが失敗しました。',
    error_timeout: 'コマンドが時間内に完了しませんでした。',
    error_output_too_large: 'コマンドの出力が 1 MiB を超えました。',
    error_revoked:
      'アクセスが取り消されました。コマンドは実行されませんでした。',
  },
  extConnectorFeishu: {
    card_name: 'Feishu / Lark ドキュメント',
    card_summary:
      'lark-cli を通じて Rox から Feishu ドキュメントを読み取り・編集します。',
    card_description:
      'お使いのコンピュータで lark-cli がすでに使用している Feishu または Lark アカウントを接続します。エージェントがアクセス可能なドキュメントを開き、変更を許可すると編集もできます。Rox は lark-cli をインストールしません。',
    tool_run_title: 'Feishu ドキュメント操作を実行',
    adapter_cli_title: 'lark-cli プロバイダーアダプター',
    setting_bin_dir_label: 'lark-cli があるフォルダ',
    setting_allow_changes_label: '変更を許可',
    setting_timeout_label: 'コマンド制限時間（ミリ秒）',
    settings_link_app: 'アプリを連携',
    error_no_app:
      'lark-cli に Feishu アプリが連携されていません。先にアプリを連携してください。',
    confirm_replace_app:
      '別のアプリを連携すると、現在の lark-cli 設定とサインイン情報が置き換わります。',
    account_title: 'Feishu アカウント',
    status_connected: '接続済み',
    status_disconnected: '未接続',
    status_checking: '確認中',
    status_unavailable: '利用不可',
    action_connect: 'Feishu に接続',
    action_sign_out: 'サインアウト',
    action_retry: '再試行',
    action_cancel: 'キャンセル',
    action_open: '認可ページを開く',
    sign_out_body:
      'そのコンピュータ上のターミナルにある CLI からもサインアウトされます。',
    perm_launch:
      '選択したコンピュータ上でベンダー CLI（lark-cli）を実行します。',
    perm_read: 'アカウントで閲覧できるデータを読み取ります。',
    perm_write: '許可した後にデータを変更します。',
    perm_connect: 'アカウントのサインインとサインアウトを行います。',
    help_shared:
      'CLI はコンピュータごとに 1 つのサインインを保持し、Rox とターミナルで共有します。',
    help_disable:
      'この拡張機能をオフにすると、ツール、ガイド、アカウントセクションが削除されます。Rox のドキュメントとセッションはそのまま残ります。',
    error_cli_missing:
      'このコンピュータに lark-cli がインストールされていません。Rox はインストールを行いません。ご自身でインストールするか、設定でフォルダを指定してください。',
    error_cli_not_executable:
      'lark-cli は見つかりましたが実行できません。ファイルのアクセス権を確認してください。',
    error_platform:
      'Feishu はこのコンピュータプラットフォームではサポートされていません。',
    error_no_runtime:
      'まずこの拡張機能を実行するコンピュータを選択してください。',
    error_signed_out:
      'Feishu が接続されていません。拡張機能ページで接続してください。',
    error_unverified:
      'Feishu のサインインを確認できませんでした。もう一度お試しください。',
    error_auth_denied:
      '認可が拒否されました。書き込みは行われず、新しいサインインも開始されませんでした。',
    error_change_not_allowed:
      'この操作はデータを変更します。この拡張機能では変更が許可されていません。',
    error_command_failed: 'コマンドが失敗しました。',
    error_timeout: 'コマンドが時間内に完了しませんでした。',
    error_output_too_large: 'コマンドの出力が 1 MiB を超えました。',
    error_revoked:
      'アクセスが取り消されました。コマンドは実行されませんでした。',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary:
      'tmeet を通じて Rox 内で Tencent Meeting の予定を確認します。',
    card_description:
      'お使いのコンピュータで tmeet が使用している Tencent Meeting アカウントを接続します。エージェントがあなたのタイムゾーンで当日の会議一覧を表示します。会議を変更するには別途許可が必要です。Rox は tmeet をインストールしません。',
    tool_run_title: 'Tencent Meeting の予定を一覧表示または更新',
    adapter_cli_title: 'tmeet プロバイダーアダプター',
    setting_bin_dir_label: 'tmeet があるフォルダ',
    setting_allow_changes_label: '変更を許可',
    setting_timeout_label: 'コマンド制限時間（ミリ秒）',
    setting_time_zone_label: '会議一覧のタイムゾーン',
    detail_connected_as: '{{name}} としてサインイン中',
    help_tz: '時刻はお使いの Rox プロファイルのタイムゾーンで表示されます。',
    account_title: 'Tencent Meeting アカウント',
    status_connected: '接続済み',
    status_disconnected: '未接続',
    status_checking: '確認中',
    status_unavailable: '利用不可',
    action_connect: 'Tencent Meeting に接続',
    action_sign_out: 'サインアウト',
    action_retry: '再試行',
    action_cancel: 'キャンセル',
    action_open: '認可ページを開く',
    sign_out_body:
      'そのコンピュータ上のターミナルにある CLI からもサインアウトされます。',
    perm_launch: '選択したコンピュータ上でベンダー CLI（tmeet）を実行します。',
    perm_read: 'アカウントで閲覧できるデータを読み取ります。',
    perm_write: '許可した後にデータを変更します。',
    perm_connect: 'アカウントのサインインとサインアウトを行います。',
    help_shared:
      'CLI はコンピュータごとに 1 つのサインインを保持し、Rox とターミナルで共有します。',
    help_disable:
      'この拡張機能をオフにすると、ツール、ガイド、アカウントセクションが削除されます。Rox のドキュメントとセッションはそのまま残ります。',
    error_cli_missing:
      'このコンピュータに tmeet がインストールされていません。Rox はインストールを行いません。ご自身でインストールするか、設定でフォルダを指定してください。',
    error_cli_not_executable:
      'tmeet は見つかりましたが実行できません。ファイルのアクセス権を確認してください。',
    error_platform:
      'Tencent Meeting はこのコンピュータプラットフォームではサポートされていません。',
    error_no_runtime:
      'まずこの拡張機能を実行するコンピュータを選択してください。',
    error_signed_out:
      'Tencent Meeting が接続されていません。拡張機能ページで接続してください。',
    error_unverified:
      'Tencent Meeting のサインインを確認できませんでした。もう一度お試しください。',
    error_auth_denied:
      '認可が拒否されました。書き込みは行われず、新しいサインインも開始されませんでした。',
    error_change_not_allowed:
      'この操作はデータを変更します。この拡張機能では変更が許可されていません。',
    error_command_failed: 'コマンドが失敗しました。',
    error_timeout: 'コマンドが時間内に完了しませんでした。',
    error_output_too_large: 'コマンドの出力が 1 MiB を超えました。',
    error_revoked:
      'アクセスが取り消されました。コマンドは実行されませんでした。',
  },
  extConnectorWecom: {
    card_name: 'WeCom ディレクトリ',
    card_summary:
      'wecom-cli を通じて Rox から WeCom ディレクトリの同僚を検索します。',
    card_description:
      'お使いのコンピュータで wecom-cli が使用している WeCom ボットを接続します。エージェントが名前でディレクトリを検索し、部署と役職を表示します。Rox は wecom-cli をインストールしません。',
    tool_run_title: 'WeCom ディレクトリを検索',
    adapter_cli_title: 'wecom-cli プロバイダーアダプター',
    setting_bin_dir_label: 'wecom-cli があるフォルダ',
    setting_allow_changes_label: '変更を許可',
    setting_timeout_label: 'コマンド制限時間（ミリ秒）',
    help_no_revoke:
      'wecom-cli は認可を取り消すことができません。接続を解除すると Rox 上のすべてのコマンドが直ちにブロックされます。コンピュータ上の CLI サインインは、ご自身で削除するまで残ります。',
    action_disconnect: '接続を解除',
    action_change_bot: 'ボットを変更',
    account_title: 'WeCom アカウント',
    status_connected: '接続済み',
    status_disconnected: '未接続',
    status_checking: '確認中',
    status_unavailable: '利用不可',
    action_connect: 'WeCom に接続',
    action_sign_out: 'サインアウト',
    action_retry: '再試行',
    action_cancel: 'キャンセル',
    action_open: '認可ページを開く',
    sign_out_body:
      'そのコンピュータ上のターミナルにある CLI からもサインアウトされます。',
    perm_launch:
      '選択したコンピュータ上でベンダー CLI（wecom-cli）を実行します。',
    perm_read: 'アカウントで閲覧できるデータを読み取ります。',
    perm_write: '許可した後にデータを変更します。',
    perm_connect: 'WeCom アカウントの接続と接続解除を行います。',
    help_shared:
      'CLI はコンピュータごとに 1 つのサインインを保持し、Rox とターミナルで共有します。',
    help_disable:
      'この拡張機能をオフにすると、ツール、ガイド、アカウントセクションが削除されます。Rox のドキュメントとセッションはそのまま残ります。',
    error_cli_missing:
      'このコンピュータに wecom-cli がインストールされていません。Rox はインストールを行いません。ご自身でインストールするか、設定でフォルダを指定してください。',
    error_cli_not_executable:
      'wecom-cli は見つかりましたが実行できません。ファイルのアクセス権を確認してください。',
    error_platform:
      'WeCom はこのコンピュータプラットフォームではサポートされていません。',
    error_no_runtime:
      'まずこの拡張機能を実行するコンピュータを選択してください。',
    error_signed_out:
      'WeCom が接続されていません。拡張機能ページで接続してください。',
    error_unverified:
      'WeCom のサインインを確認できませんでした。もう一度お試しください。',
    error_auth_denied:
      '認可が拒否されました。書き込みは行われず、新しいサインインも開始されませんでした。',
    error_change_not_allowed:
      'この操作はデータを変更します。この拡張機能では変更が許可されていません。',
    error_command_failed: 'コマンドが失敗しました。',
    error_timeout: 'コマンドが時間内に完了しませんでした。',
    error_output_too_large: 'コマンドの出力が 1 MiB を超えました。',
    error_revoked:
      'アクセスが取り消されました。コマンドは実行されませんでした。',
  },
  extControlPackage: {
    card_name: 'コントロール受入パッケージ',
    card_summary:
      'ホストの拡張性を検証するためのコマンド、サイドパネル、イベントハンドラーを備えたテスト専用パッケージです。',
    card_description:
      'ホスト側の特別な例外処理を使わず、標準の Rox Extension SDK のみで接続します。50 件の厳選カタログ対応からは除外されています。',
    listing_task:
      'コマンド、パネル、イベントの登録、権限チェック、クリーンな終了処理を検証します。',
    listing_example:
      'コントロール ping コマンドを実行し、サイドパネルを確認し、イベントを 2 回配信してからパッケージを無効化します。',
    listing_first_run: 'コントロール ping を実行',
    cap_command: 'コマンドパレットのアクションを 1 つ登録',
    cap_panel: 'ドキュメントとタスク上にサイドパネルを 1 つ描画',
    cap_event: 'object.opened と notification.received をべき等に処理',
    command_ping: 'コントロール: ping チェックを実行',
    command_ping_keyword: 'コントロール ping 受入',
    panel_title: 'コントロールパッケージ状態',
    panel_no_target: 'アクティブなオブジェクトなし',
    panel_target_label: '対象',
    panel_ping_count_label: '完了した ping 数',
    panel_last_marker_label: '最後のマーカー',
    panel_event_count_label: '一意のイベント数',
    panel_none: 'なし',
    perm_tasks_read_reason:
      'ホストの権限適用を実証するため、コントロール ping コマンド実行時に件数制限付きのタスク一覧を読み取ります。',
    setting_marker_prefix_label: 'マーカーのプレフィックス',
    setting_marker_prefix_help:
      '拡張機能ストレージ内の ping マーカーに書き込まれるプレフィックスです。',
    toast_ping_done: 'コントロール ping {{marker}}（{{count}} 件のタスク）',
    diag_not_active: 'コントロールパッケージはアクティブではありません。',
    diag_permission_missing:
      '必要な tasks.read ケイパビリティが付与されていません。',
  },
  extConversationGroups: {
    card_name: '会話グループ',
    card_summary:
      '会話を並び替えて折りたたみ可能なセクションにまとめ、権限の範囲内で一括操作を行います。',
    card_description:
      '手動の並び替え、ソートモード、折りたたみ可能なセクションで会話を整理します。選択した複数の会話に対して項目ごとに権限を確認しながら一括操作を実行し、部分的な結果も報告します。並び順はプロファイルごとに再起動後も保持されます。',
    help_overview:
      '並び順を「手動」に切り替えるとドラッグで自由に並べ替えられます。複数の会話を選択すると一括操作を行えます。',
    listing_first_run: '会話グループを開く',
    panel_groups: '会話グループ',
    panel_settings: '会話グループ',
    action_bulk: '会話の一括操作',
    command_collapse_all: 'すべての会話セクションを折りたたむ',
    perm_sessions_read_reason:
      '並び替えとグループ化のため、開く権限のある会話を一覧表示します。',
    perm_sessions_write_reason:
      '権限のある選択済みの会話をアーカイブ、復元、またはマークします。',
    perm_profile_read_reason:
      '保存された並び順、カスタムグループ、折りたたみ状態をアクティブなプロファイルに紐付けます。',
    'setting_sort-mode_label': '並び順',
    'setting_sort-mode_manual': '手動',
    'setting_sort-mode_recent': '最新順',
    'setting_sort-mode_waiting': '待機時間が長い順',
    'setting_sort-mode_created': '作成日時順',
    'setting_group-by_label': 'グループ化',
    'setting_group-by_none': 'なし',
    'setting_group-by_status': 'ステータス',
    'setting_group-by_type': '種類',
    'setting_group-by_custom': 'カスタムグループ',
    'setting_confirm-bulk_label': '一括操作の実行前に確認する',
    ui_result_partial:
      '完了 {{done}} 件、拒否 {{refused}} 件、変更なし {{unchanged}} 件',
    ui_ungrouped: '未分類',
    ui_empty: 'このセクションに会話はありません',
    error_no_permission: 'この会話は変更できません。',
    error_order_not_saved: '会話の並び順を保存できませんでした。',
    diag_missing_sessions_read:
      '会話グループが会話を一覧表示するには sessions.read が必要です。',
    diag_missing_sessions_write:
      'sessions.write が取り消されているため、一括操作は利用できません。',
  },
  extConversationTitles: {
    card_name: '会話連動タイトル',
    card_summary:
      '手動タイトルを保持したまま、話題の変化に合わせて自動タイトルを更新します。',
    card_description:
      '会話の話題が変わると、model.call と sessions.rename を使ってプロンプトから自動タイトルを更新します。適切なタイトルはそのまま維持され、手動で編集したタイトルが上書きされることはありません。',
    help_overview:
      'この拡張機能を無効にしても現在のタイトルはすべて保持され、組み込みの初回メッセージ命名も継続します。「このタイトルを固定」を使うと自動更新からロックできます。',
    listing_first_run: '会話タイトルを今すぐ更新',
    command_refresh_title: 'タイトルを今すぐ更新',
    keyword_title: 'タイトル',
    keyword_rename: '名前変更',
    action_pin_title: 'このタイトルを固定',
    panel_settings: '会話連動タイトル',
    perm_sessions_read_reason:
      'タイトルを更新すべきか判断するため、プロンプトメッセージを読み取ります。',
    perm_sessions_write_reason:
      '自動生成されたタイトルを持つ会話の名前を変更します。',
    perm_model_call_reason:
      '話題が変わったときに高速なモデルへ簡潔なタイトルを問い合わせます。',
    'setting_target-words_label': '目標タイトル長（単語数）',
    'setting_target-words_help': '非 CJK タイトルの目標単語数です（1〜20）。',
    'setting_target-cjk-characters_label': '目標タイトル長（CJK 文字数）',
    'setting_target-cjk-characters_help':
      'CJK タイトルの目標文字数です（2〜40）。',
    'setting_max-input-bytes_label': '最大プロンプト入力（バイト）',
    'setting_max-input-bytes_help':
      'この JSON バイト上限を超える会話は切り詰めずにスキップされます。',
    'setting_max-output-tokens_label': '最大出力トークン数',
    'setting_max-output-tokens_help':
      'タイトル生成モデル応答のトークン上限です（8〜128）。',
    'setting_timeout-ms_label': 'モデルタイムアウト（ミリ秒）',
    'setting_timeout-ms_help':
      '1 回のタイトル生成呼び出しの最大待機時間です（1000〜60000 ミリ秒）。',
    setting_scope_label: 'タイトルを更新する対象',
    setting_scope_help:
      '通常のチャットのみか、通常のチャットとエージェントセッションの両方かを選択します。',
    setting_scope_classic: '通常の AI チャットのみ',
    setting_scope_all: '通常の AI チャットとエージェントセッション',
    'setting_min-prompts-before-retitle_label': '自動更新前の最小プロンプト数',
    'setting_min-prompts-before-retitle_help':
      '話題変化の自動チェックを実行する前に必要なユーザープロンプト数です。',
    ui_pinned_badge: 'タイトル固定（手動）',
    ui_generated_badge: '自動タイトル',
    ui_title_updated: 'タイトルを「{{title}}」に更新しました',
    ui_title_unchanged: '現在のタイトルは引き続き話題に合っています。',
    ui_title_pinned_toast: 'タイトルを自動更新からロックしました。',
    ui_diag_ok: '会話連動タイトルは正常です。',
    error_title_pinned:
      'このタイトルは手動で編集されているため、自動で上書きされません。',
    error_input_too_large:
      'プロンプトがバイト上限を超えているため、タイトルは変更されませんでした。',
    error_not_admitted:
      'AI 使用量クォータに達したため、自動タイトルは一時停止しています。',
    error_empty_title: 'モデルが空または無効なタイトルを返しました。',
    error_permission_denied:
      '必要な権限（sessions.read、sessions.write、model.call）が不足しています。',
    error_invalid_settings: 'タイトル生成の設定が許可範囲外です。',
  },
  extDeepseekChatImport: {
    card_name: 'DeepSeek チャットのインポート',
    card_summary:
      'DeepSeek のエクスポート ZIP を選択したワークスペースにアップロードします。',
    card_description:
      'DeepSeek のウェブサイトからエクスポートしたチャットをインポートします。各会話は元のタイトル、質問、推論、リンク、回答を保持したまま Rox チャットになります。同じアーカイブを再度インポートしても重複は作成されません。',
    help_overview:
      'この拡張機能を無効にしても、インポート済みのチャットは残ります。',
    listing_first_run: 'DeepSeek チャットをインポート',
    command_open_import: 'DeepSeek チャットをインポート',
    panel_import_title: 'DeepSeek チャットをインポート',
    page_settings_title: 'DeepSeek チャットのインポート',
    tool_import_status_title: 'DeepSeek インポート状況',
    perm_files_read_reason:
      '選択したエクスポート ZIP アーカイブを読み取ります。',
    perm_documents_write_reason:
      '選択したワークスペースに、インポートした会話ごとのチャットを作成します。',
    setting_max_sessions_label: '1 回のインポートあたりの最大会話数',
    setting_max_upload_bytes_label: '最大アーカイブサイズ（バイト）',
    setting_max_entry_bytes_label: '最大エントリサイズ（バイト）',
    setting_max_zip_entries_label: '最大 ZIP エントリ数',
    setting_max_title_chars_label: 'チャットタイトルの最大文字数',
    dialog_file: 'エクスポートファイル',
    dialog_target: 'ワークスペース',
    dialog_import: 'インポート',
    dialog_progress: 'インポート中 {{done}}/{{total}}',
    dialog_result:
      '{{imported}} 件インポートしました。既存: {{existing}} 件、スキップ: {{skipped}} 件。',
    error_too_large: 'アーカイブがサイズ上限を超えています。',
    error_unsafe_path:
      'アーカイブ外のファイルパスが含まれているため、インポートは行われませんでした。',
    error_unreadable_archive: '読み取り可能な ZIP アーカイブではありません。',
    error_missing_manifest: 'アーカイブに manifest.json がありません。',
    error_missing_index: 'アーカイブに chat_session_index.json がありません。',
    error_unsupported_version:
      'このエクスポートバージョンはサポートされていません。',
    error_no_conversations: 'エクスポートに会話が含まれていません。',
    error_target_not_found: '選択したワークスペースはすでに存在しません。',
    error_busy: '別のインポートが実行中です。',
    error_cancelled: 'インポートはキャンセルされました。',
  },
  extExternalTaskboard: {
    card_name: '外部タスクボード',
    card_summary:
      'プロジェクトの GitHub、GitLab、Gitea、Linear、Jira の課題をリストとカンバンボードで表示します。',
    card_description:
      '1 つの外部トラッカーをプロジェクトに紐付け、ページネーション、キャッシュ、同期状態付きでリストまたはカンバンボード表示します。接続アカウントを切り替えると古いキャッシュ行は直ちに消去されます。v0.1 では読み取り専用です。',
    help_overview:
      'このバージョンでは外部の課題を変更せずに読み取ります。アカウントを切り替えると、前のアカウントのキャッシュデータは完全に消去されます。',
    listing_first_run: '外部タスクボードを開く',
    panel_board: '外部タスク',
    panel_settings: '外部タスクボード',
    action_link_source: '外部トラッカーを連携',
    command_refresh: '外部タスクボードを更新',
    keyword_taskboard: 'タスクボード',
    keyword_kanban: 'カンバン',
    tool_list_title: 'キャッシュ済みの外部トラッカー課題を一覧表示',
    adapter_source_title: '外部トラッカー HTTP アダプター',
    perm_tasks_read_reason:
      '外部トラッカーを紐付けるため、プロジェクトのタスクメタデータを読み取ります。',
    perm_sessions_read_reason:
      'キャッシュされた外部タスクをプロジェクト内のエージェントセッションに提供します。',
    perm_connections_use_reason:
      'ユーザーが選択したトラッカー接続を使って外部の課題を読み取ります。',
    perm_network_connect_reason:
      '許可されたトラッカーホスト（GitHub、GitLab、Gitea、Linear、Jira）の公式 API を呼び出します。',
    setting_source_label: 'トラッカー',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'GitHub リポジトリ（owner/repo）',
    'setting_gitlab-project_label': 'GitLab プロジェクト（host/group/project）',
    'setting_gitea-repo_label': 'Gitea リポジトリ（host/owner/repo）',
    'setting_linear-team-key_label': 'Linear チームキー',
    'setting_jira-base-url_label':
      'Jira サイト URL（https://<site>.atlassian.net）',
    'setting_jira-project-key_label': 'Jira プロジェクトキー',
    'setting_default-layout_label': 'デフォルトレイアウト',
    layout_list: 'リスト',
    layout_board: 'カンバンボード',
    'setting_cache-ttl-minutes_label': 'キャッシュ有効期限（分）',
    'setting_max-pages-per-sync_label': '同期あたりの最大ページ数',
    category_backlog: 'バックログ',
    category_todo: '未着手',
    category_in_progress: '進行中',
    category_in_review: 'レビュー中',
    category_done: '完了',
    status_idle: 'アイドル',
    status_syncing: 'ページ {{page}} を同期中',
    status_ok: '同期済み（{{count}} 件の課題、{{pages}} ページ）',
    status_partial: '一部同期済み（{{count}} 件の課題）',
    status_stale: 'キャッシュデータを表示中（古い可能性あり）',
    status_error: '同期に失敗しました',
    error_AUTH_REQUIRED: 'トラッカーアカウントをもう一度接続してください。',
    error_HOST_NOT_GRANTED: 'このホストへのアクセスが許可されていません。',
    error_RATE_LIMITED:
      'トラッカーのレート制限に達しました。{{seconds}} 秒後に再試行してください。',
    error_PAGINATION_LOOP:
      'トラッカーが同じページネーションカーソルを繰り返したため、読み込みを停止しました。',
    error_JIRA_URL_INVALID:
      'Jira の URL は HTTPS の atlassian.net アドレスである必要があります。',
    error_permission_denied:
      'この拡張機能にはタスクへアクセスする権限がありません。',
    ui_empty: 'キャッシュされた外部の課題はまだありません。',
  },
  extGitWorktrees: {
    card_name: 'Git worktrees',
    card_summary: 'セッションから Git worktree を作成して切り替えます。',
    card_description:
      '新しいブランチでの作業を依頼すると、エージェントが独立した Git worktree を作成してそこで作業を続け、必要に応じて元のチェックアウトへ戻れます。現在のチェックアウトはそのまま保たれます。',
    help_overview:
      'この拡張機能を無効にするとツールが削除されます。既存の worktree とブランチはそのまま残ります。',
    panel_settings: 'Git worktrees 設定',
    adapter_worktree: '共有 Git worktree 実行アダプター',
    tool_enter_title: 'Git worktree に入る',
    tool_exit_title: 'Git worktree から出る',
    card_worktree_result: 'Git worktree の状態',
    badge_worktree_created: 'worktree を作成しました',
    badge_worktree_entered: 'worktree に入りました',
    label_path: 'パス',
    label_branch: 'ブランチ',
    label_base_commit: 'ベースコミット',
    perm_sessions_read_reason:
      'セッションのリポジトリルートと worktree の状態を読み取ります。',
    perm_sessions_write_reason:
      'このセッションを worktree 内へ移動し、元の場所へ戻します。',
    perm_process_launch_reason:
      'お使いのマシン上で Git を実行して worktree を作成および一覧表示します。',
    perm_files_write_reason:
      'リポジトリ内の .agents/worktrees 配下に新しいチェックアウトを書き込みます。',
    setting_directory_label: 'リポジトリ内の worktree フォルダ',
    'setting_name-prefix_label': '自動生成名のプレフィックス',
    'setting_retain-on-archive_label':
      'セッションのアーカイブ時に worktree を保持',
    'setting_timeout-ms_label': 'Git コマンドタイムアウト（ミリ秒）',
    'setting_max-output-bytes_label': 'Git 出力の上限（バイト）',
    error_already_exists:
      'この名前のブランチまたはフォルダはすでに存在します。別の名前を選ぶか、既存の worktree に入ってください。',
    error_not_found: 'このリポジトリにはその名前の worktree が存在しません。',
    error_not_entered: 'このセッションは worktree 内にありません。',
    error_invalid_argument:
      'worktree 名または開始リビジョンが有効ではありません。',
    error_command_failed:
      'Git がエラーを報告しました。ここまでに作成されたブランチとフォルダは保持されます。',
    error_timeout:
      'Git が時間内に完了しませんでした。再試行する前にリポジトリを確認してください。',
    error_executor_unavailable:
      'このセッションに接続されたマシンがありません。worktree を使用するには設定でマシンをペアリングしてください。',
  },
  extGithubAgent: {
    card_name: 'エージェント向け GitHub',
    card_summary:
      '許可したリポジトリを接続し、Issue やプルリクエストを選んでコンテキストをエージェントに渡します。',
    card_description:
      '許可したリポジトリの Issue とプルリクエストを表示します。入力欄で項目を選択したり、選んだ差分の一部をエージェントセッションに添付したりできます。リポジトリの許可を取り消すと、検索とキャッシュから即座に削除されます。',
    help_overview:
      '設定で少なくとも 1 つのリポジトリを許可してください。キャッシュされた Issue とプルリクエストは 15 分ごとに同期され、許可リストの範囲内にとどまります。',
    listing_first_run: 'GitHub 項目を開く',
    panel_items: 'GitHub',
    panel_settings: 'エージェント向け GitHub',
    action_attach_selection: '差分フラグメントを添付',
    command_pick_item: 'GitHub の Issue またはプルリクエストを選択',
    keyword_github: 'github',
    keyword_pr: 'プルリクエスト',
    tool_list_items_title: 'GitHub の Issue とプルリクエストを一覧表示',
    tool_get_item_title: 'GitHub の Issue またはプルリクエストを開く',
    tool_send_diff_title: '差分フラグメントをエージェントへ送信',
    perm_sessions_read_reason:
      'Issue やプルリクエストを紐付けるため、アクティブなエージェントセッションを読み取ります。',
    perm_sessions_start_reason:
      '選択した Issue、プルリクエスト、または差分フラグメントを使ってエージェント実行を開始します。',
    perm_connections_use_reason:
      '連携済みの GitHub アカウントを通じて Issue とプルリクエストを読み取ります。',
    perm_network_connect_reason:
      'api.github.com の GitHub REST API を呼び出します。',
    'setting_allowed-repos_label': '許可されたリポジトリ',
    'setting_allowed-repos_help':
      'owner/repo 形式の明示的なリストです。空の場合は何も同期されません。',
    'setting_sync-issues_label': 'Issue を同期',
    'setting_sync-pull-requests_label': 'プルリクエストを同期',
    'setting_max-diff-lines_label': '差分フラグメントの最大行数',
    'setting_max-diff-lines_help':
      '1 つの添付差分フラグメントに含める最大行数です（20〜500）。',
    ui_empty_allowlist:
      '許可されたリポジトリがまだありません。設定でリポジトリを追加してください。',
    ui_empty_items:
      '許可されたリポジトリにキャッシュ済みの Issue やプルリクエストはありません。',
    ui_revoke_repo: 'リポジトリの許可を取り消す',
    ui_send_to_agent: 'エージェントへ送信',
    ui_refresh: '更新',
    ui_diff_attached:
      '{{repo}}#{{number}} から {{file}}:{{start}}-{{end}} を添付しました',
    error_github_not_linked: 'まず設定で GitHub アカウントを接続してください。',
    error_repository_not_allowed:
      'このリポジトリは許可リストに含まれていません。',
    error_rate_limited:
      'GitHub のレート制限に達しました。同期は自動で再開されます。',
    error_permission_denied:
      'この拡張機能にはこの操作を実行する権限がありません。',
    diag_no_repos_allowed:
      '許可されたリポジトリがありません。owner/repo エントリを 1 件以上追加してください。',
    diag_connection_missing:
      'GitHub 接続またはネットワークアクセスが許可されていません。',
  },
  extGitlabMergeRequests: {
    card_name: 'GitLab パネル',
    card_summary:
      'セッションの横にマージリクエストの変更とチェック結果を表示します。',
    card_description:
      '会話の横に GitLab マージリクエストを表示し、ステータス、パイプラインジョブ、現在のヘッドの差分を確認できます。タスクを分離するため別の worktree でセッションを開始することもできます。',
    help_readonly:
      'バージョン 1 は読み取り専用です。コメント、承認、マージは GitLab 上で行ってください。',
    listing_first_run: 'GitLab マージリクエストパネルを開く',
    panel_gitlab_mr: 'GitLab マージリクエスト',
    panel_settings: 'GitLab パネル設定',
    action_open_mr: 'マージリクエストを開く',
    action_start_worktree: 'worktree でセッションを開始',
    action_connect_gitlab: 'GitLab に接続',
    perm_sessions_read_reason:
      'このセッションのツール結果からマージリクエストのリンクを検出します。',
    perm_network_connect_reason:
      '登録した GitLab ホストからマージリクエスト、差分、パイプラインジョブを読み取ります。',
    perm_secrets_use_reason:
      'GitLab サインインに不透明な認証情報参照を使用します。トークンは暗号化して保存され、露出することはありません。',
    setting_hosts_label: 'GitLab ホスト',
    setting_hosts_help:
      'セルフマネージドホストをホスト名で追加します（例: gitlab.example.com）。',
    'setting_timeout-ms_label': 'リクエストタイムアウト（ミリ秒）',
    'setting_max-output-bytes_label': '最大レスポンスサイズ（バイト）',
    'setting_status-batch-size_label': 'ステータスクエリのバッチサイズ',
    'setting_max-concurrent-requests_label': '最大同時リクエスト数',
    label_ci_checks: 'CI チェック',
    label_changed_files: '変更ファイル',
    state_no_mr_linked:
      'このセッションに紐付いた GitLab マージリクエストはまだありません。',
    error_unauthenticated:
      'GitLab が {{host}} へのサインインを拒否しました。もう一度 GitLab に接続してください。',
    error_unavailable: '{{host}} の GitLab から応答がありませんでした。',
    error_worktree_unavailable:
      'ワークツリープロバイダーが利用できません。Git ワークツリーを有効にするか、もう一度お試しください。',
    error_not_found:
      'このマージリクエストは存在しないか、アカウントから閲覧できません。',
    error_stale:
      'マージリクエストが変更されました。更新して最新のヘッドを読み込んでください。',
    error_too_large:
      'この差分は大きすぎるためここで表示できません。GitLab で開いてください。',
    error_host_not_configured:
      '{{host}} は GitLab ホスト一覧に含まれていません。拡張機能の設定で追加してください。',
    error_host_conflict:
      '{{host}} はすでに GitHub 連携によって処理されています。',
  },
  extImBots: {
    card_name: 'Feishu/Lark および QQ ボット',
    card_summary:
      'メッセージングボットを Rox エージェントに接続します。チャットごとに専用のセッションが割り当てられます。',
    card_description:
      'Feishu、Lark、QQ のボットをいくつでも作成できます。各ボットは独自の不透明なシークレット参照、アクセスルール、担当エージェントを持ちます。ボットのチャットごとに履歴が分離され、再送されても重複回答は生成されません。',
    tool_im_reply_title: 'ボットの返信を送信',
    adapter_platform_title: 'IM ボットプラットフォームアダプター',
    perm_external_connect_reason:
      '各ボットのメッセージングプラットフォームへの接続を維持します。',
    perm_secret_store_reason:
      '値を読み取ることなく不透明な参照を通じて各ボットのシークレットを適用します。',
    perm_sessions_read_reason:
      '各ボットのチャットに紐付いたセッションを検査します。',
    perm_sessions_start_reason:
      '選択したエージェントに各ボットの受信メッセージを処理させます。',
    setting_dedup_hours_label: 'イベント重複排除の保持期間（時間）',
    setting_live_channels_label:
      '本番の Feishu/Lark および QQ チャンネルを有効にする',
    page_title: 'ボット',
    action_add: 'ボットを追加',
    action_check: '設定を確認',
    action_remove: 'ボットを削除',
    field_platform: 'プラットフォーム',
    field_app_id: 'アプリケーション ID',
    field_secret: 'アプリケーションシークレット',
    field_access: 'ボットと話せるユーザー',
    field_access_owner: '自分のみ',
    field_access_everyone: 'アクセスできる全員',
    field_agent: 'エージェント',
    state_running: '接続済み',
    state_stopped: '停止',
    state_failed: '接続失敗',
    state_simulator: 'ローカルシミュレーター',
    error_conflict: 'このアプリケーション ID のボットはすでに存在します。',
    error_configuration: 'ボットの設定が不完全です。',
    error_unavailable: 'このプラットフォームは利用できません。',
    error_live_disabled:
      '本番チャンネルはオフになっています。ローカルシミュレーターのみ動作します。',
    error_uncertain:
      '回答が届いていない可能性があります。再送信する前にチャットを確認してください。',
    error_permission: 'このボットでは送信がオフになっています。',
    help_sessions:
      '各ボットのチャットごとに独立したセッションがあります。最初からやり直すにはチャットで /new を送信してください。',
  },
  extInteractiveAnswers: {
    card_name: 'インタラクティブ回答',
    card_summary: 'エージェントの返信内にグラフや選択肢付き質問を表示します。',
    card_description:
      'エージェントが検証済みビューから描画されたグラフや選択肢付き質問で回答します。選択した内容は一度だけエージェントに返されます。すべてのカードにはテキスト版があり、この拡張機能がオフのときも確認できます。',
    help_text_version:
      'カードの下にあるテキスト版を開くと、カードなしで同じ内容を読めます。',
    tool_present_title: 'インタラクティブ回答を表示',
    perm_sessions_read_reason:
      'カードを保持するエージェントセッションを読み取ります。',
    perm_sessions_write_reason: '選択した回答をエージェントに返送します。',
    'setting_allow-charts_label': 'グラフを許可',
    'setting_allow-charts_help':
      'オフにすると、エージェントはグラフの代わりにテキストと表で回答します。',
    'setting_allow-choices_label': '選択肢付き質問を許可',
    'setting_allow-choices_help':
      'オフにすると、エージェントはテキストで質問し、返信で回答する形式になります。',
    error_invalid_input: '内容が有効でないため、このカードは拒否されました。',
    error_policy_denied:
      'このカードタイプは拡張機能の設定でオフになっています。',
    error_too_late: 'エージェントはすでにこの回答を待機していません。',
    error_permission_revoked:
      '回答を送信できません。拡張機能がセッションへの書き込み権限を失いました。',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'キーで Linear の課題を検索し、カードとして開きます。',
    card_description:
      'Linear 公式 MCP サーバー経由で Linear アカウントを使用します。キーで課題を問い合わせると、タイトル、ステータス、担当者を含むカードが表示されます。このバージョンでは読み取り専用です。',
    help_overview:
      'この拡張機能を無効にしても Linear との接続は維持されます。接続を解除するには「設定 → 連携」から行ってください。',
    listing_first_run: 'Linear の課題を開く',
    tool_find_issue_title: 'キーで Linear の課題を検索',
    page_settings_title: 'Linear',
    action_open_issue: 'Linear の課題を開く',
    action_open_in_linear: 'Linear で開く',
    perm_connections_use_reason:
      '認可済みの公式 MCP 接続を通じて Linear を呼び出します。',
    perm_sessions_read_reason:
      'セッションを閉じるか更新したときにキャッシュされた課題の状態を破棄します。',
    perm_network_connect_reason:
      'mcp.linear.app にある Linear のホスト型 MCP エンドポイントへ接続します。',
    setting_issue_card_fields_label: '課題カードのフィールド',
    setting_issue_card_fields_help:
      '表示するフィールドをカンマ区切りで指定します（state, assignee, priority, labels）。',
    field_state: 'ステータス',
    field_assignee: '担当者',
    field_priority: '優先度',
    status_connected: '接続済み',
    error_not_connected:
      'Linear が接続されていません。「設定 → 連携」から接続してください。',
    error_consent_revoked:
      'この拡張機能に対する Linear へのアクセスが取り消されました。',
    error_issue_not_found: 'このキーの課題はアカウントから閲覧できません。',
    error_invalid_key: 'ENG-123 のようなキーを入力してください。',
    error_admin_approval_required:
      'このアプリを使うには Linear ワークスペースの管理者による承認が必要です。',
    error_upstream_unavailable: 'Linear MCP サーバーは現在利用できません。',
  },
  extMachineFiles: {
    card_name: 'マシンファイル',
    card_summary:
      'マシン上で許可したディレクトリ内のファイルを閲覧、アップロード、名前変更します。',
    card_description:
      'Rox コンピュータまたはペアリングされたマシン上の許可した 1 つのディレクトリ内でファイルを操作できます。再開可能なチャンク単位でのアップロード、名前変更、閲覧、セッションのエージェントへのファイル送信が可能です。',
    help_grant:
      'ディレクトリを 1 つ選択してください。拡張機能はその外部を読み取ったり変更したりできません。',
    listing_first_run: 'マシンファイルを開く',
    panel_machine_files: 'マシンファイル',
    panel_session_files: 'セッションファイル',
    panel_settings: 'マシンファイル設定',
    action_open: 'ファイルを開く',
    action_rename: '名前を変更',
    action_send_to_agent: 'エージェントへ送信',
    action_upload: 'アップロード',
    command_open: 'マシンファイルを開く',
    adapter_files: 'マシンファイル実行アダプター',
    perm_sessions_read_reason: 'ファイル添付を受け取るセッションを確認します。',
    perm_sessions_write_reason:
      '選択したファイルを編集可能なセッションのプロンプトに添付します。',
    perm_files_read_reason:
      '許可されたディレクトリを一覧表示し、選択したファイルを開きます。',
    perm_files_write_reason:
      '許可されたディレクトリ内でファイルのアップロード、項目の名前変更、フォルダ作成を行います。',
    'setting_show-hidden_label': '隠しファイルを表示',
    'setting_chunk-size-bytes_label': 'アップロードのチャンクサイズ',
    'setting_start-in-session-workspace_label':
      'セッションタブをセッションのワークスペースで開く',
    state_empty_directory: 'このディレクトリは空です。',
    toast_renamed: 'ファイル名を変更しました。',
    toast_attached_to_agent: 'ファイルをエージェントセッションに添付しました。',
    error_path_escape: 'このパスは許可されたディレクトリの外にあります。',
    error_grant_revoked: 'このディレクトリへのアクセスが取り消されました。',
    error_name_exists: 'この名前の項目はすでに存在します。',
    error_invalid_name: 'この名前は使用できません。',
    error_machine_offline: 'マシンがオフラインです。',
    error_permission_denied: 'この操作を実行するには権限が必要です。',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Notion ページを添付してチャット内でブロックを読み取ります。',
    card_description:
      'Notion 公式 MCP サーバー経由で Notion アカウントを使用します。ページを添付すると、そのブロックについて質問できます。Rox が読み取るのは添付したページのみで、ページ内容は保存しません。',
    help_overview:
      'Notion ページを Rox ドキュメントにコピーするには、「設定 → 連携」のインポートを使用してください。',
    listing_first_run: 'Notion ページを添付',
    action_attach_page: 'Notion ページを添付',
    action_open_in_notion: 'Notion で開く',
    action_remove: '削除',
    tool_read_block_title: 'Notion ブロックを読み取る',
    page_settings_title: 'Notion',
    settings_attached_pages: '添付済みページ',
    ui_no_attached_pages: '添付された Notion ページはまだありません。',
    perm_connections_use_reason:
      '認可済みの公式 MCP 接続を通じて Notion を呼び出します。',
    perm_sessions_read_reason:
      'セッションを閉じたときにキャッシュされたセッションハンドルを破棄します。',
    perm_network_connect_reason:
      'mcp.notion.com にある Notion のホスト型 MCP エンドポイントへ接続します。',
    setting_max_block_bytes_label: '最大ブロックサイズ（バイト）',
    setting_max_block_bytes_help:
      '1 回のブロック読み取りで返されるテキストサイズの上限です（1024〜65536）。',
    error_not_connected:
      'Notion が接続されていません。「設定 → 連携」から接続してください。',
    error_consent_revoked:
      'この拡張機能に対する Notion へのアクセスが取り消されました。',
    error_page_not_found:
      'このページが見つからないか、接続先と共有されていません。',
    error_page_not_attached: '読み取る前にページを添付してください。',
    error_block_too_large: 'このブロックは上限サイズを超えています。',
    error_upstream_unavailable: 'Notion MCP サーバーは現在利用できません。',
  },
  extOfficeReadonly: {
    card_name: 'Office ドキュメント（読み取り専用）',
    card_summary:
      '元のファイルを変更せずに DOCX、XLSX、PPTX ファイルをプレビューします。',
    card_description:
      '編集機能や同期セッションを無効にした状態で Word（DOCX）、Excel（XLSX）、PowerPoint（PPTX）ドキュメントを閲覧できる読み取り専用ビューアーを追加します。元のファイルは一切変更されません。非対応プラットフォームでは PDF またはダウンロードのフォールバックを開きます。',
    help_overview:
      '読み取り専用モードでは元のファイルへの書き戻しや共同編集セッションの開始は一切行われません。',
    listing_first_run: 'ローカルの Office ファイルを読み取り専用でプレビュー',
    action_open: '読み取り専用で開く',
    panel_viewer: 'Office 読み取り専用ビューアー',
    command_open_file: 'このコンピュータの Office ファイルを表示',
    panel_settings: 'Office ドキュメント',
    tool_inspect_title: 'Office ファイルを読み取り専用で検査',
    perm_documents_read_reason:
      'プレビュー用に開いた Office ドキュメントのバイトデータを読み取ります。',
    perm_files_read_reason:
      'ユーザーが選択したローカル Office ファイルをインポートや変更なしで読み取ります。',
    setting_default_open_label: 'Office ファイルのデフォルト表示モード',
    setting_fallback_label: '非対応プラットフォームでのフォールバックモード',
    open_ask: '毎回確認する',
    open_readonly: '読み取り専用プレビュー',
    open_editor: 'フル Rox エディター',
    fallback_pdf: 'PDF フォールバックを表示',
    fallback_download: 'ファイルのダウンロードを提供',
    badge_readonly: '読み取り専用',
    ui_fallback_banner: 'フォールバックモード（{{mode}}）で表示中: {{reason}}',
    ui_source_hash: '元の SHA-256: {{hash}}',
    ui_no_document:
      '読み取り専用でプレビューする DOCX、XLSX、または PPTX ファイルを選択してください。',
    error_unsupported_platform:
      'このプラットフォームではネイティブ Office ビューアーを実行できないため、フォールバックモードが有効です。',
    error_unsupported_format:
      '対応しているのは DOCX、XLSX、PPTX ファイルのみです。',
    error_render_failed:
      'ビューアーがこのドキュメントを描画できなかったため、フォールバックモードが有効です。',
    error_permission: 'このファイルの読み取りアクセス権が付与されていません。',
    diag_no_read_permission:
      'documents.read と files.read のいずれも付与されていません。',
  },
  extProjectMemory: {
    card_name: 'プロジェクトメモリ',
    card_summary:
      '出典付きの長期プロジェクト知識を保存し、プロジェクト内の全エージェントで共有します。',
    card_description:
      'エージェントが事実、意思決定、手順を現在のプロジェクトのメモリに保存します。各レコードには出典と作成者が記録されます。同じプロジェクトのどのエージェントからでも取得できますが、隣接するプロジェクトからは見えません。削除されたレコードは今後の検索からすべて除外されます。',
    help_overview:
      'エージェントに事実を記憶するよう依頼するか、メッセージで「プロジェクトに記憶」を使用してください。メモリはプロジェクトごとに厳格に分離されます。',
    listing_first_run: 'プロジェクトメモリを開く',
    panel_memory: 'プロジェクトメモリ',
    panel_settings: 'プロジェクトメモリ',
    action_remember: 'プロジェクトに記憶',
    tool_search_title: 'プロジェクトメモリを検索',
    tool_add_title: 'プロジェクトメモリに保存',
    tool_get_title: 'プロジェクトメモリのレコードを読み取る',
    tool_forget_title: 'プロジェクトメモリのレコードを削除',
    perm_sessions_read_reason:
      '現在のセッションのプロジェクトを特定し、プロジェクトメモリカタログを添付します。',
    perm_documents_read_reason:
      'プロジェクト内でメモリを表示するため、プロジェクトのメタデータを読み取ります。',
    perm_messages_read_reason:
      '選択したメッセージ参照をレコードの出典として記録します。',
    'setting_inject-catalog_label': 'エージェントの指示にメモリの概要を追加',
    'setting_catalog-max-chars_label': 'カタログ概要の文字数上限',
    'setting_catalog-max-chars_help':
      'エージェントの指示に挿入する最大文字数です（500〜3900）。',
    'setting_agents-may-write_label': 'エージェントによるレコード保存を許可',
    'setting_max-results_label': 'デフォルトの検索結果上限',
    'setting_max-results_help':
      '1 回の検索呼び出しでデフォルトで返す最大レコード数です（5〜100）。',
    kind_fact: '事実',
    kind_preference: '設定・好み',
    kind_decision: '意思決定',
    kind_procedure: '手順',
    kind_episode: 'エピソード',
    kind_reference: '参照',
    ui_empty: 'プロジェクトメモリのレコードはまだありません。',
    ui_open_project_first: 'メモリを表示するにはプロジェクトを開いてください。',
    ui_delete_record: 'レコードを削除',
    ui_source_label: '出典: {{source}}',
    error_project_context_required:
      'プロジェクトメモリを使用するにはプロジェクトを開いてください。',
    error_name_exists: 'この名前のレコードはプロジェクト内にすでに存在します。',
    error_not_found_in_scope:
      'このプロジェクト内にメモリレコードが見つかりませんでした。',
    error_secret_detected:
      'テキストがシークレットのように見えるため、保存されませんでした。',
    error_unsafe_content:
      'テキストがプロンプトインジェクションのように見えるため、保存されませんでした。',
    error_version_conflict:
      'レコードが同時に変更されました。再読み込みしてからもう一度お試しください。',
    error_permission_denied:
      'この拡張機能にはこの操作を実行する権限がありません。',
  },
  extProviderLimits: {
    card_name: 'プロバイダー上限',
    card_summary:
      'プロバイダーごとの残量クォータ、取得元、リセット時刻を表示します。',
    card_description:
      '接続済みの各プロバイダーのクォータをコンパクトなストリップに並べて表示し、残量割合、取得元、リセット時刻を確認できます。取得値がないプロバイダーは 0 として捏造せず、不明と最終更新時刻を表示します。',
    help_overview:
      '取得値を受信するまでプロバイダーは「不明」と表示されます。API 認証情報はホストが管理する不透明なシークレット参照経由でのみ使用されます。',
    listing_first_run: 'プロバイダー上限ストリップを開く',
    panel_limits: 'プロバイダー上限',
    panel_settings: 'プロバイダー上限',
    command_refresh: 'プロバイダー上限を更新',
    perm_connections_use_reason:
      '接続済みプロバイダーを一覧表示し、クォータのスナップショットを読み取ります。',
    perm_network_connect_reason:
      'api.deepseek.com から DeepSeek アカウント残高を読み取ります。',
    perm_secrets_use_reason:
      'ホストが適用する不透明なシークレット参照で残高リクエストを認可します。拡張機能がシークレット自体を見ることはありません。',
    setting_compact_window_label: 'コンパクト表示の期間',
    setting_warn_at_label: '警告しきい値（%）',
    setting_deepseek_ref_label: 'DeepSeek シークレット参照',
    setting_deepseek_ref_help:
      'Rox が管理する不透明なシークレット参照 ID です。生のキーは拒否されます。',
    setting_deepseek_budget_label: 'DeepSeek チャージ予算（USD）',
    window_weekly: '週間',
    window_five_hour: '5 時間',
    value_unknown: '不明',
    value_left: '残り {{percent}}%',
    value_resets: 'リセット: {{time}}',
    value_last_update: '最終更新: {{time}}',
    value_never: 'なし',
    value_source: '取得元: {{source}}',
    level_normal: '正常',
    level_warn: '警告',
    level_critical: '重大',
    level_unknown: '不明',
    error_key_rejected: 'プロバイダーが認証情報を拒否しました。',
    error_no_permission:
      'このプロバイダーに対するネットワークまたはシークレットのアクセス権限が付与されていません。',
    error_unreachable:
      'プロバイダーから応答がありません。最後に取得した値を表示しています。',
    diag_no_permissions: 'プロバイダー読み取り権限が付与されていません。',
    diag_raw_secret_rejected:
      '設定された参照は不透明なシークレット参照ではなく生の API キーのように見えます。',
    ui_refresh_done: 'プロバイダー上限を更新しました',
    ui_no_providers: '接続済みのプロバイダーが設定されていません',
  },
  extRalphLoops: {
    card_name: 'Ralph ループ',
    card_summary: '反復ごとに新しいサブエージェントを起動します。',
    card_description:
      '目標を指定して Ralph ループを開始します。Rox は各ラウンドで目標と前回の制限付きレポートだけを渡して新しいエージェントを起動します。ループは完了、ブロッカー、ラウンド上限、または途中停止で終了します。',
    help_overview:
      '完了判定はワーカーのレポートに基づきます。各ラウンドでは分離されたエージェントセッションが起動され、全体のラウンド予算に計上されます。',
    listing_task: '新規エージェントによる Ralph 反復を実行する',
    listing_example:
      '独立したサブエージェントセッション、全体の予算制限、途中停止付きで明示的な 2 パスを実行します。',
    listing_cap_fresh_agent:
      'ラウンドごとに分離された新規サブエージェントセッションを起動',
    listing_cap_budget: '全体のラウンド上限とサイズ制限付き引き継ぎレポート',
    listing_cap_stop: '途中停止で実行中のラウンドを止め、以降のパスを防止',
    listing_first_run: '実行中の Ralph ループを停止',
    kw_ralph: 'ralph',
    kw_loop: 'ループ',
    kw_iteration: '反復',
    kw_stop: '停止',
    tool_ralph_title: 'Ralph ループを実行',
    tool_ralph_report_title: 'Ralph ラウンドレポートを提出',
    command_stop_ralph: 'Ralph ループを停止',
    panel_settings: 'Ralph ループ',
    perm_sessions_read_reason:
      '呼び出し元セッションの情報とラウンドレポートを読み取ります。',
    perm_sessions_start_reason:
      '設定された上限までラウンドごとに 1 つの新規エージェントセッションを開始します。',
    perm_sessions_write_reason:
      'このループで開始されたアクティブなラウンドセッションを停止します。',
    perm_agents_delegate_reason:
      '現在のセッションから分離された反復ラウンドを委任します。',
    'setting_max-rounds_label': 'ラウンド上限',
    'setting_max-rounds_help':
      'デフォルトのラウンド数と、1 回のリクエストで指定できる最大上限です（1〜256）。',
    'setting_max-handoff-chars_label': '引き継ぎレポートの最大文字数',
    'setting_max-handoff-chars_help':
      '連続するラウンド間で渡される構造化レポートの最大サイズです。',
    'setting_max-result-chars_label': '最終結果の最大文字数',
    'setting_max-result-chars_help':
      'シリアライズされた最終 Ralph 結果の上限です。',
    'setting_agent-id_label': 'ラウンド担当エージェント',
    'setting_agent-id_help':
      '空のままにすると呼び出し元セッションのエージェントを使用します。',
    ui_status_running: '実行中（ラウンド {{rounds}}）',
    ui_status_complete: '完了（ラウンド数: {{rounds}}）',
    ui_status_blocked: 'ブロック（ラウンド数: {{rounds}}）',
    'ui_status_budget-limited': 'ラウンド上限に到達: {{rounds}}',
    ui_status_aborted: 'ラウンド {{rounds}} で停止',
    'ui_status_round-failed': 'ラウンド {{rounds}} がレポートなしで失敗',
    ui_agents_started: '開始した新規セッション数: {{count}}',
    ui_stop: '停止',
    ui_stop_requested: '実行中の Ralph ループの停止を要求しました。',
    ui_no_active_run: '停止できるアクティブな Ralph ループはありません。',
    aria_ralph_card: 'Ralph ループの実行状況',
    aria_stop_ralph: 'この Ralph ループを停止',
    aria_settings_page: 'Ralph ループ設定',
    diag_sessions_read_missing: '権限 sessions.read が取り消されています。',
    diag_sessions_start_missing: '権限 sessions.start が取り消されています。',
    diag_sessions_write_missing: '権限 sessions.write が取り消されています。',
    diag_max_rounds_invalid: 'ラウンド上限は 1〜256 の整数で指定してください。',
    error_round_failed: 'ラウンド {{round}} はレポートなしで終了しました。',
    error_invalid_result:
      'ラウンドから返されたレポートがスキーマに一致しません。',
    error_args_invalid:
      '目標が空であるか、ラウンド上限が 1..{{max}} の範囲外です。',
    error_aborted: 'Ralph ループは停止されました。',
  },
  extReadAloud: {
    card_name: '読み上げ',
    card_summary:
      'アシスタントの返信を 1 件ずつ音声で再生し、いつでも停止できます。',
    card_description:
      '完了したアシスタントの返信に「読み上げ」と「読み上げを停止」ボタンを追加します。音声合成エンジンに送信されるのは選択した 1 件の返信の表示テキストのみで、前後のメッセージ、コードブロック、表、ツール呼び出し、推論、非表示フィールドは一切送信されません。',
    help_overview:
      'デバイス音声を使うと音声合成が端末内で完結します。Rox クラウド音声には明示的な許可が必要です。',
    listing_first_run: '現在の読み上げ再生を停止',
    action_read: '読み上げ',
    action_stop: '読み上げを停止',
    panel_settings: '読み上げ',
    tool_plan_title: '1 件のメッセージの音声セグメントを計画',
    perm_messages_read_reason:
      '選択した 1 件のアシスタント返信の表示テキストを読み取ります。',
    perm_connections_use_reason:
      '有効時に Rox クラウド音声を使って音声を合成します。',
    setting_synthesizer_label: '音声ソース',
    setting_voice_label: '音声',
    setting_segment_seconds_label: '目標セグメント長（秒）',
    synth_device: 'このデバイス',
    synth_cloud: 'Rox クラウド',
    error_permission:
      '読み上げがオフになっています。選択した返信へのアクセスを許可してください。',
    error_unavailable: 'このデバイスで利用できる音声がありません。',
    error_synthesis:
      '音声合成に失敗しました。もう一度クリックして再試行してください。',
    diag_missing_message_read:
      '権限 messages.read が付与されていないため、返信を読み上げられません。',
    ui_stopped: '読み上げを停止しました',
    ui_started: '返信を読み上げています',
  },
  extRussianGlossary: {
    card_name: 'ロシア語解説',
    card_summary:
      'サードパーティ拡張機能のコマンドやヒント向けのローカルロシア語用語集（原文との対照表示付き）。',
    card_description:
      'サードパーティ拡張機能の説明、コマンド、ヒントについて、英語の原文と並べてローカルのロシア語解説を表示します。コマンド、フラグ、パス、製品名はそのまま維持されます。Rox 組み込みのロシア語表示はこの拡張機能に依存せず、ログ、入力欄、メッセージ、コードが外部の翻訳サービスへ送信されることは一切ありません。',
    help_overview:
      'この拡張機能はネットワーク権限を一切宣言しません。用語集の検索はすべてプロファイル内でローカルに完結します。',
    listing_first_run: 'ロシア語用語集を開く',
    panel_glossary: 'ロシア語解説',
    panel_settings: 'ロシア語解説',
    command_lookup: 'ロシア語解説を検索',
    tool_glossary_lookup_title: 'ロシア語用語集のエントリを検索',
    setting_enabled_label: 'サードパーティカードにロシア語解説を表示',
    'setting_show-original-first_label': 'ロシア語表現の前に原文を表示',
    setting_preserve_label: '変更せずに保持する追加名称',
    setting_preserve_help:
      '1 行に 1 つの識別子またはブランド名を指定します（最大 2,000 文字）。',
    ui_original_label: '原文',
    ui_russian_label: 'ロシア語解説',
    ui_no_translation: 'ローカルのロシア語解説はまだありません',
    ui_privacy_note:
      'ローカル用語集のみ: ネットワークアクセスなし。ログ、入力欄、メッセージ、コードは対象外です。',
    error_not_eligible:
      '対象外のソースです。ログ、フォーム項目、チャットメッセージ、コードは翻訳されません。',
    error_fragment_lost:
      '保護されたコマンドまたは名称が欠落したため、ロシア語表現が拒否されました。',
    error_entry_too_long: '用語集のテキストは 2,400 文字までです。',
    diag_disabled_by_setting:
      'ロシア語解説は拡張機能の設定で一時停止されています。',
  },
  extSessionCollab: {
    card_name: '共有セッション',
    card_summary:
      'エージェントセッションの閲覧専用、制限付き書き込み、フォーク共有を行います。',
    card_description:
      '閲覧専用または制限付き書き込みのアクセス権でエージェントセッションをチームメンバーと共有し、各自のコピーを作成できるかも個別に制御できます。アクセスを取り消すとストリームが直ちに閉じられ、再参加もブロックされます。',
    help_overview:
      '所有しているセッションで「コラボレーション」を開くと、閲覧者レベル、フォーク許可、監査履歴を管理できます。この拡張機能を無効にするとコラボレーション操作は非表示になりますが、基本の共有と既存のコピーはそのまま残ります。',
    listing_first_run: '共有セッションの自分のコピーを作成',
    action_collaborate: 'コラボレーション',
    panel_collab: 'セッションコラボレーション',
    panel_settings: '共有セッション',
    command_fork_session: '自分のコピーを作成（セッションをフォーク）',
    keyword_fork: 'フォーク',
    keyword_share: '共有',
    tool_collab_status_title: 'コラボレーション状況を確認',
    perm_sessions_read_reason:
      'セッションを読み取り、アクセス権を持つユーザーを一覧表示します。',
    perm_sessions_write_reason:
      '共有レベルの更新、アクセス取り消し、または制限付き書き込みプロンプトの送信を行います。',
    perm_sessions_start_reason:
      'フォークが許可されている場合、共有セッションの自分のコピーを作成します。',
    'setting_default-tier_label': 'デフォルトのアクセスレベル',
    'setting_default-tier_help':
      'セッションを共有する際の初期アクセスレベルです。',
    'setting_allow-fork-by-default_label': 'デフォルトでコピー作成を許可',
    'setting_allow-fork-by-default_help':
      '新しい共有でチームメンバーが完了済み履歴をフォークできるかどうかを設定します。',
    'setting_share-ttl-hours_label': 'デフォルトの共有有効期限（時間）',
    'setting_share-ttl-hours_help':
      '共有が自動的に期限切れになるまでの時間です（0 は無期限、最大 720）。',
    'setting_max-active-shares_label': 'セッションあたりの最大アクティブ共有数',
    'setting_max-active-shares_help':
      '1 セッションあたりのアクティブな共同作業者の上限です（1〜100）。',
    tier_view: '閲覧のみ',
    tier_write: '制限付き書き込み',
    switch_fork: 'コピー作成を許可',
    action_grant: 'アクセスを共有',
    action_fork: '自分のコピーを作成',
    action_revoke: 'アクセスを取り消す',
    ui_user_placeholder: '共同作業者のユーザー ID…',
    ui_user_aria: '共同作業者のユーザー ID',
    ui_shares_heading: 'アクティブな共同作業者',
    ui_no_shares: 'このセッションにアクティブな共有はありません。',
    ui_audit_heading: 'アクセス監査ログ',
    ui_no_audit: '記録された監査イベントはまだありません。',
    ui_open_session_first:
      'コラボレーションを管理するにはエージェントセッションを開いてください。',
    ui_fork_allowed_badge: 'フォーク許可',
    ui_fork_blocked_badge: 'フォーク不可',
    ui_diag_ok: '共有セッションは正常です。',
    error_write_refused: 'この共有は閲覧のみです。',
    error_fork_refused: '所有者がコピーの作成を許可していません。',
    error_revoked: 'このセッションへのアクセスは取り消されました。',
    error_expired: 'この共有は期限切れです。',
    error_permission_denied:
      'コラボレーションに必要なセッション権限がありません。',
    error_invalid_settings: 'コラボレーション設定が許可範囲外です。',
  },
  extSessionEnvironment: {
    card_name: 'セッション環境',
    card_summary:
      '許可リスト登録済みの SSH ホスト上の指定ディレクトリでセッションのツール呼び出しを実行します。',
    card_description:
      'エージェントセッションに SSH ホストと作業ディレクトリの選択機能を追加します。ホストエイリアスは明示的に許可リストへ登録し、SSH 鍵をピン留めする必要があります。切断された場合、ツール呼び出しは確実に失敗し、ローカル実行にフォールバックすることはありません。',
    help_overview:
      '設定で SSH ホストエイリアスと SHA256 フィンガープリントを追加してください。SSH 接続が切れてもセッションはそのホストに固定されたままとなり、再接続するか手動で解除するまで実行を拒否します。',
    listing_first_run: 'セッション環境パネルを検査',
    adapter_ssh_env: 'SSH セッション環境実行アダプター',
    action_choose_env: 'SSH 環境を選択',
    panel_environment: 'セッション環境',
    panel_settings: 'SSH ホスト',
    perm_sessions_read_reason:
      'アクティブなエージェントセッションと環境選択を読み取ります。',
    perm_sessions_write_reason:
      '選択した SSH ホストとディレクトリをセッションに記録します。',
    perm_process_launch_reason:
      'ペアリングされたデスクトップマシン上のローカル OpenSSH クライアントを起動します。',
    perm_network_connect_reason:
      '許可リストに登録されたホストへのみ SSH 接続を開きます。',
    perm_files_read_reason:
      '要求に応じて SSH 設定からホストエイリアスを読み取ります。',
    setting_hosts_label: '許可された SSH ホストエイリアス',
    setting_hosts_help:
      '選択を許可する SSH エイリアスをカンマ区切りで指定します。空の場合はすべて不許可になります。',
    setting_host_keys_label: 'ピン留めされた SSH ホスト鍵',
    setting_host_keys_help:
      'host=SHA256:... 形式のエントリをセミコロン区切りで指定します。',
    setting_connect_timeout_label: '接続タイムアウト（ミリ秒）',
    label_local_machine: 'ローカルマシン',
    ui_host: 'ホスト: {{host}}',
    ui_cwd: 'ディレクトリ: {{cwd}}',
    ui_status_connected: '接続済み',
    ui_status_disconnected: '切断（ローカルフォールバックなし）',
    ui_status_revoked: 'リース取り消し済み',
    error_unreachable:
      '{{host}} に到達できません。ローカルでは何も実行されませんでした。',
    error_host_key:
      '{{host}} の SSH 鍵が不明または変更されています。先にフィンガープリントを確認してください。',
    error_not_directory: '{{host}} にそのディレクトリは存在しません。',
    error_unknown_host: 'ホスト {{host}} は許可リストに含まれていません。',
    diag_no_hosts: '許可リストに登録された SSH ホストがまだありません。',
    diag_missing_ssh_perms:
      'SSH 実行権限（process.launch / network.connect）が付与されていません。',
    ui_selected_toast: 'セッション環境を更新しました',
  },
  extSessionHandoff: {
    card_name: 'セッション引き継ぎ',
    card_summary:
      'セッションの選択した部分を元のリンク付きで別のエージェントやマシンに引き継ぎます。',
    card_description:
      '別のプロバイダーやマシン上の新しいセッションで作業を継続できます。ターン範囲を選び、含まれる項目と除外される項目を確認してから確定します。再実行しても重複は作成されず、認証情報や未認可ファイルは常に除外されます。',
    help_overview:
      '転送を確定する前に、除外された認証情報とアクセスできない添付ファイルがすべてプレビューに表示されます。',
    listing_first_run: 'セッション引き継ぎを開始',
    panel_handoff: '引き継ぎ',
    panel_settings: 'セッション引き継ぎ',
    action_handoff_up_to_here: 'ここまでを引き継ぐ',
    command_start_handoff: 'セッション範囲を引き継ぐ',
    keyword_handoff: '引き継ぎ',
    keyword_transfer: '転送',
    tool_preview_title: 'セッション引き継ぎをプレビュー',
    tool_start_title: '確認済みのセッション引き継ぎを開始',
    perm_sessions_read_reason:
      '引き継ぎドキュメントを作成するため、引き継ぎ元セッションの選択されたターン範囲を読み取ります。',
    perm_sessions_start_reason:
      '選択したエージェントまたはマシン上で引き継ぎ先セッションを開きます。',
    perm_files_read_reason:
      '選択した範囲から開く権限のあるファイルを添付します。',
    'setting_default-target-agent_label': 'デフォルトの引き継ぎ先エージェント',
    'setting_include-tool-output_label':
      '引き継ぎドキュメントにツール出力を含める',
    'setting_max-document-chars_label': '引き継ぎドキュメントの最大文字数',
    'setting_require-explicit-confirmation_label':
      '引き継ぎ先セッション作成前に明示的な確認を必須にする',
    preview_title: '引き継ぎ内容を確認',
    preview_excluded: '除外項目',
    preview_confirm: '引き継ぎを確定',
    status_created: '引き継ぎ済み',
    status_picked_up: '受け取り済み',
    status_failed: '未受け取り',
    card_from: '{{session}} から引き継ぎ',
    card_to: '{{session}} で継続',
    excluded_credential: '認証情報のように見えます',
    excluded_no_access: 'このファイルへのアクセス権がありません',
    excluded_too_large: 'ドキュメントの文字数上限に合わせて切り詰められました',
    error_confirmation_required:
      '引き継ぎ前にユーザーによる明示的な確認が必要です。',
    error_permission_denied:
      'この拡張機能にはこの引き継ぎを実行する権限がありません。',
  },
  extSessionResume: {
    card_name: 'セッション再開',
    card_summary: '再起動で中断されたターンを続行します。',
    card_description:
      '再起動によってエージェントのターンが途中で中断された場合、Rox はそのターンを 1 回だけ自動で続行します。同じターンが 2 度目に失敗した場合は無限ループを防ぐため、明示的な手動確認を求めます。',
    help_overview:
      '自動再開は 1 つの連続中断につき最大 1 回のみ実行されます。2 度目の失敗後は、どのセッションを続行するか無視するかを選択できます。',
    listing_task: '再起動後に中断されたターンを復元する',
    listing_example:
      '中断されたターンを 1 回だけ自動再開し、2 度目の失敗後は確認を求めます。',
    listing_cap_auto_once: '再起動後に 1 回だけべき等に自動復元',
    listing_cap_no_loop:
      '2 度目の失敗時は明示的な手動確認を必須化（無限ループを防止）',
    listing_cap_recovery_card:
      '選択したセッションを続行または無視できる復元カード',
    listing_first_run: '中断されたセッションを続行',
    kw_resume: '再開',
    kw_recovery: '復元',
    kw_restart: '再起動',
    tool_resume_status_title: 'セッション再開ステータス',
    panel_recovery: '中断されたセッション',
    panel_settings: 'セッション再開',
    command_continue_interrupted: '中断されたセッションを続行',
    perm_sessions_read_reason:
      '再起動で直前のターンが中断されたセッションを検出します。',
    perm_sessions_write_reason:
      '中断されたセッションを再開するため続行プロンプトを 1 回送信します。',
    setting_policy_label: '再起動後の動作',
    setting_policy_help: 'セッションのターンが初めて中断されたときの動作です。',
    setting_policy_resume: '1 回だけ自動で続行する',
    setting_policy_ask: '続行する前に確認する',
    setting_policy_off: '何もしない',
    'setting_repeat-policy_label': '2 度目の失敗後の動作',
    'setting_repeat-policy_help':
      '再開したターンが再び中断されたときの動作です。',
    'setting_repeat-policy_ask': '明示的な確認を求める',
    'setting_repeat-policy_off': '停止してマーカーをクリア',
    setting_concurrency_label: '同時復元数',
    setting_concurrency_help:
      '同時に再開する中断セッションの最大数です（1〜4）。',
    'setting_selection-limit_label': '個別選択の上限',
    'setting_selection-limit_help':
      '復元カードに個別表示するセッションの最大数です（1〜50）。',
    ui_card_title: '中断されたセッションを続行しますか？',
    ui_card_continue: '選択したセッションを続行',
    ui_card_dismiss: '続行しない',
    ui_no_interrupted: '復元待ちの中断セッションはありません。',
    ui_resume_confirmed: '選択したセッションを続行キューに追加しました。',
    ui_resume_dismissed: '中断されたセッションを無視しました。',
    'ui_status_awaiting-decision': '確認待ち',
    ui_status_queued: 'キュー済み',
    ui_status_resuming: '続行中',
    ui_status_resumed: '続行済み',
    ui_status_failed: '続行できませんでした',
    aria_recovery_card: 'セッション復元判断カード',
    aria_recovery_panel: '中断されたセッションのサイドパネル',
    aria_settings_page: 'セッション再開設定',
    aria_select_session: '続行するセッション {{title}} を選択',
    aria_continue_selected: '選択した中断セッションを続行',
    aria_dismiss_all: '中断されたセッションを続行しない',
    diag_sessions_read_missing: '権限 sessions.read が取り消されています。',
    diag_sessions_write_missing:
      '権限 sessions.write が取り消されているため、セッションを再開できません。',
    diag_concurrency_invalid: '同時復元数は 1〜4 の整数で指定してください。',
    error_busy: 'このセッションはすでに実行中です。',
    error_failed: '続行できませんでした: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'セッション検索',
    card_summary:
      'アクセス権のある過去のエージェントセッションをフレーズで検索します。',
    card_description:
      'ユーザーとエージェントが過去のセッションをフレーズで検索し、一致したメッセージへ直接移動できるようにします。検索結果とオートコンプリート候補は、すでに開く権限のあるセッションからのみ表示されます。',
    help_overview:
      '検索コマンドを使うか、エージェントにセッション検索ツールを呼び出させてください。他者のセッションが結果や候補に表示されることはありません。無効にしても Rox 組み込みの検索は引き続き利用できます。',
    listing_first_run: 'セッション検索を開く',
    panel_results: 'セッション検索',
    panel_settings: 'セッション検索',
    command_open_search: '過去のセッションを検索',
    keyword_search: '検索',
    keyword_history: '履歴',
    tool_session_search_title: '過去のセッションを検索',
    tool_session_event_search_title: 'セッションメッセージを検索',
    tool_session_event_read_title: '一致したメッセージを読み取る',
    perm_sessions_read_reason:
      'すでに開く権限のあるセッションからフレーズで過去のメッセージを検索します。',
    'setting_max-search-results_label': '最大検索結果数',
    'setting_max-search-results_help':
      'クエリあたりに返す一致件数の上限です（1〜100）。',
    'setting_search-timeout-ms_label': '検索タイムアウト（ミリ秒）',
    'setting_search-timeout-ms_help':
      '検索結果の最大待機時間です（1000〜30000 ミリ秒）。',
    setting_scope_label: '検索範囲',
    setting_scope_help:
      '現在のプロジェクト内に限定するか、開く権限のあるすべてのセッションを検索するかを選択します。',
    setting_scope_same_project: '同じプロジェクトのみ',
    setting_scope_all_accessible: 'アクセス可能なすべてのセッション',
    'setting_highlight-context-lines_label': '一致箇所の前後の文脈行数',
    'setting_highlight-context-lines_help':
      'プレビューに表示する前後の行数です（1〜10）。',
    ui_query_placeholder: '過去のセッション内のメッセージを検索…',
    ui_query_aria: '過去のセッションをフレーズで検索',
    ui_search_button: '検索',
    ui_suggestions_label: '候補',
    ui_results_count: '{{count}} 件一致',
    ui_jump_to_message: 'メッセージへ移動',
    ui_selected_message:
      '{{sessionId}} 内のメッセージ {{messageId}} を選択しました',
    ui_empty_results:
      '見つかりませんでした。フレーズを絞り込むか、検索範囲を広げてください。',
    ui_capped_results: '結果が多すぎます。フレーズを絞り込んでください。',
    ui_recent_queries: '最近の検索',
    ui_clear_recent: '最近の検索をクリア',
    ui_scope_badge: '範囲: {{scope}}',
    ui_diag_ok: 'セッション検索は正常です。',
    error_not_found: '見つからないか、セッションが利用できません。',
    error_permission_denied:
      '過去のセッションを検索するにはセッションの読み取り権限が必要です。',
    error_invalid_settings: '検索設定が許可範囲外です。',
  },
  extSharedNotes: {
    card_name: '共有ノート',
    card_summary:
      '会話内で Markdown ノートを編集し、エージェントの編集案を適用前にレビューします。',
    card_description:
      '会話に編集可能な Markdown ノートカードと編集提案サイドパネルを追加します。エージェントは直接上書きせずブロック単位の編集を提案します。複数の参加者が独立した提案を承認でき、他の変更を失うことなく直前の編集を元に戻せます。',
    help_overview:
      'ノートを開くか、エージェントに変更の提案を依頼してください。各ブロック編集は個別に承認、却下、元に戻す、やり直しができます。',
    listing_first_run: '共有ノートを開く',
    panel_proposals: '編集提案',
    panel_settings: '共有ノート',
    action_review_proposals: '編集提案をレビュー',
    command_open_notes: '共有ノートを開く',
    tool_notes_read_title: '共有ノートを読み取る',
    tool_notes_propose_title: 'ノートの編集を提案',
    tool_notes_resolve_title: 'ノートの編集提案を解決',
    perm_sessions_read_reason:
      'ノートカードを添付してアクセス権を確認するため、アクティブなセッションコンテキストを読み取ります。',
    perm_messages_write_reason:
      '会話内に共有ノートカードを挿入または更新します。',
    perm_documents_read_reason:
      '提案用のブロック差分を計算するため、Markdown ドキュメントを読み取ります。',
    perm_documents_write_reason:
      '承認された後にのみ、提案された編集をドキュメントへ適用します。',
    'setting_agent-edits-require-review_label':
      'エージェントの編集にレビューを必須にする',
    'setting_agent-edits-require-review_help':
      '参加者が承認するまで、エージェントの変更を提案のまま保持します。',
    'setting_autosave-delay-ms_label': '自動保存の遅延（ミリ秒）',
    'setting_max-proposal-bytes_label': '最大提案サイズ（バイト）',
    ui_accept: '承認',
    ui_reject: '却下',
    ui_undo: '元に戻す',
    ui_redo: 'やり直し',
    ui_status_pending: '提案中',
    ui_status_accepted: '承認済み',
    ui_status_rejected: '却下済み',
    ui_status_undone: '取り消し済み',
    ui_empty: 'このノートへの編集提案はまだありません',
    ui_resolved_by: '{{actor}} が解決',
    error_proposal_stale: 'この提案の作成後にノートが変更されました。',
    error_proposal_not_pending: 'この提案はすでに保留中ではありません。',
    error_version_conflict:
      '提案が変更されました。続行する前に再読み込みしてください。',
    error_nothing_to_undo: 'この提案には元に戻せる承認済み変更がありません。',
    error_undo_conflict:
      '後の編集で同じブロックが変更されたため、選択的な取り消しはブロックされました。',
    error_forbidden: 'このノートの編集権限がありません。',
    error_proposal_too_large: '提案が設定されたサイズ上限を超えています。',
    diag_missing_sessions_read:
      '共有ノートがノートのコンテキストを解決するには sessions.read が必要です。',
  },
  extSideChat: {
    card_name: 'サイド会話',
    card_summary: '現在のメッセージから会話を分岐し、隣で続けます。',
    card_description:
      '/side コマンドを使うと、現在のメッセージまでの会話をメインの対話の隣にあるサイド会話にコピーします。メインの対話を変更せずにサイドブランチで返信し、いつでも戻れます。',
    help_overview:
      '/side を実行するか、メッセージで「ここから分岐」を選択してください。サイド会話には元のメッセージへのリンクが残ります。拡張機能を無効にするとサイドペインは閉じますが、作成された会話はそのまま残ります。',
    listing_first_run: 'サイド会話を開始（/side）',
    command_side: 'サイド会話（/side）',
    keyword_side: 'サイド',
    keyword_branch: '分岐',
    action_branch_here: 'ここからサイド会話へ分岐',
    panel_side_pane: 'サイド会話',
    panel_side_list: 'サイド会話一覧',
    panel_settings: 'サイド会話',
    tool_side_branch_title: 'サイド会話へ分岐',
    perm_sessions_read_reason:
      '分岐元のメッセージまでの会話履歴を読み取ります。',
    perm_sessions_start_reason:
      'あなたが所有する新しいサイド会話を作成します。',
    perm_sessions_write_reason:
      'メインの対話を変更せずにサイド会話で返信を送信します。',
    'setting_list-visible-rows_label': 'サイド一覧の表示行数',
    'setting_list-visible-rows_help':
      'スクロール前に表示するサイド会話の件数です（1〜25）。',
    'setting_auto-focus-side_label': '/side の後にサイドペインへフォーカス',
    'setting_auto-focus-side_help':
      'サイド会話の入力欄へ自動的にカーソルフォーカスを移動します。',
    'setting_max-links-per-source_label': '会話あたりの最大サイド分岐数',
    'setting_max-links-per-source_help':
      '元の会話ごとに保存するサイドリンク数の上限です（1〜100）。',
    ui_backlink: '{{sourceId}} のメッセージ {{messageId}} から分岐',
    ui_return_main: 'メインの対話に戻る',
    ui_reply_placeholder: 'サイド会話で返信…',
    ui_reply_aria: 'サイド会話の返信メッセージ',
    ui_send_reply: '送信',
    ui_empty_list: 'この対話から分岐したサイド会話はまだありません。',
    ui_open_side: '開く',
    ui_no_active_side:
      'サイドブランチを開くには会話のメッセージ上で /side を実行してください。',
    ui_diag_ok: 'サイド会話は正常です。',
    error_no_turn: 'この会話には分岐元となるメッセージがありません。',
    error_side_source:
      'サイド会話から別のサイド会話を開始することはできません。',
    error_subagent_source:
      'サブエージェントの会話からサイド会話を開始することはできません。',
    error_create_failed:
      'サイド会話を作成できませんでした。もう一度お試しください。',
    error_permission_denied: 'サイド会話に必要なセッション権限がありません。',
    error_invalid_settings: 'サイド会話の設定が許可範囲外です。',
  },
  extSpecialists: {
    card_name: 'スペシャリスト',
    card_summary:
      '独立した会話、プロジェクトロール、個人メモリを持つ専門アシスタントの独立カタログです。',
    card_description:
      '繰り返しの業務領域向けに専用のスペシャリストを作成できます。各スペシャリストは独立した指示、プライベートメモリ、連携プロジェクト、専用の会話一覧を保持します。この拡張機能を無効にしても、すべての会話と保存データを保持したまま標準のエージェントナビゲーションに戻ります。',
    help_overview:
      'スペシャリストを無効にしても、会話やスペシャリストのメモリを失うことなく標準のナビゲーションに戻ります。拡張機能データを削除すると、保存されたスペシャリストのレコードが個別に消去されます。',
    listing_first_run: 'スペシャリストを開く',
    panel_specialists: 'スペシャリスト',
    panel_settings: 'スペシャリスト',
    action_assign_specialist: 'スペシャリストに割り当て',
    command_new_specialist: 'スペシャリストを作成',
    tool_read_state_title: 'スペシャリストの状態を読み取る',
    tool_update_state_title: 'スペシャリストの状態を更新',
    perm_sessions_read_reason:
      'スペシャリストごとにエージェントの会話を一覧表示およびスコープ分けします。',
    perm_sessions_write_reason:
      'スペシャリストに属する会話を紐付けたりアーカイブしたりします。',
    perm_sessions_start_reason:
      '選択したスペシャリストの指示で新しい会話を開始します。',
    perm_profile_read_reason:
      'スペシャリストのカタログとメモリをアクティブなプロファイルに紐付けます。',
    'setting_auto-complete-days_label':
      'アイドル状態のスペシャリスト会話を完了とする日数',
    'setting_auto-archive-enabled_label': '完了した会話を自動でアーカイブする',
    'setting_auto-archive-days_label': '完了した会話をアーカイブするまでの日数',
    ui_empty: 'このプロファイルにはまだスペシャリストが作成されていません',
    ui_projects: '連携プロジェクト',
    ui_conversations: '会話',
    error_project_already_owned:
      'このプロジェクトにはすでに担当スペシャリストが割り当てられています。',
    error_state_conflict:
      'スペシャリストの状態が同時に変更されました。再読み込みしてからもう一度お試しください。',
    error_memory_full: 'スペシャリストのメモリは 3,000 文字までです。',
    error_settings_invalid_json:
      'スペシャリスト設定は有効な JSON オブジェクトである必要があります。',
    error_session_unbound: 'この会話はどのスペシャリストにも紐付いていません。',
    diag_missing_sessions_read:
      'スペシャリストごとの会話を分離するには sessions.read が必要です。',
  },
  extSubagentClaudeCode: {
    card_name: 'Claude Code サブエージェント',
    card_summary: '1 つのタスクを Claude Code に委任します。',
    card_description:
      '自己完結した 1 つのタスクをセッションフォルダ内の非永続な新規 Claude Code 実行へ引き渡します。委任間で履歴は共有されず、stderr がセッションに入ることもありません。',
    help_overview:
      '各タスクはセッション永続化なしの新規プロセスで 1 回だけ実行されます。タスク間で履歴は共有されません。キャンセル前に変更されたファイルは元に戻りません。',
    listing_task: '1 つのタスクを Claude Code に委任する',
    listing_example:
      '履歴の共有や stderr の漏出なしで、分離された 2 つの Claude Code 委任を実行します。',
    listing_cap_one_shot: '委任タスクごとに非永続の新規プロセスを実行',
    listing_cap_no_history: '履歴の共有ゼロ、stderr の漏出ゼロ',
    listing_cap_isolation:
      '明確な認証拒否、Rox トークンや余分なデータアクセスなし',
    listing_first_run: '実行中の Claude Code 委任をキャンセル',
    kw_claude: 'claude',
    kw_subagent: 'サブエージェント',
    kw_delegate: '委任',
    kw_cancel: 'キャンセル',
    tool_subagent_claude_code_title: 'Claude Code サブエージェント',
    adapter_claude_title: 'Claude Code ヘッドレス CLI アダプター',
    command_cancel_delegation: 'Claude Code 委任をキャンセル',
    panel_settings: 'Claude Code サブエージェント',
    perm_sessions_read_reason:
      '呼び出し元セッションへのアクセス権を確認し、委任の系統を記録します。',
    perm_process_launch_reason:
      '委任された各タスクについて、お使いのマシン上の許可リストに登録された Claude Code CLI を起動します。',
    perm_agents_delegate_reason:
      '現在のエージェントセッションから自己完結したタスクを 1 つ委任します。',
    'setting_executable-path_label': 'Claude Code CLI のパス',
    'setting_executable-path_help':
      'セッションのマシン上にある許可リスト登録済みの claude バイナリを指定する必要があります。',
    setting_model_label: 'モデル',
    setting_model_help:
      '空のままにすると Claude Code ネイティブのモデル設定を使用します。',
    'setting_permission-mode_label': '権限モード',
    'setting_permission-mode_help':
      'Claude Code ヘッドレス実行用の非対話型権限モードです。',
    'setting_permission-mode_dont-ask':
      'すでに許可されていない操作をすべて拒否',
    'setting_permission-mode_accept-edits':
      'ファイル編集のみ許可し、他の要求は拒否',
    'setting_permission-mode_auto': 'Claude Code 分類器に判断を委ねる',
    'setting_permission-mode_plan': '計画のみ作成して返す',
    'setting_permission-mode_bypass':
      '権限チェックをスキップ（マシン権限バイパスが必要）',
    'setting_dispose-grace-ms_label': '終了猶予期間（ミリ秒）',
    'setting_dispose-grace-ms_help':
      'キャンセルされた Claude Code プロセスを強制終了するまでの待機時間です（500〜30000）。',
    ui_status_running: '実行中',
    ui_status_completed: '完了',
    ui_status_error: '失敗',
    ui_status_aborted: 'キャンセル済み',
    ui_cancel: 'キャンセル',
    ui_cancel_requested:
      '委任された Claude Code タスクのキャンセルを要求しました。',
    ui_no_active_delegation:
      'キャンセルできるアクティブな Claude Code 委任はありません。',
    aria_delegation_card: 'Claude Code サブエージェントの委任結果',
    aria_cancel_delegation: 'この委任された Claude Code タスクをキャンセル',
    aria_settings_page: 'Claude Code サブエージェント設定',
    diag_sessions_read_missing: '権限 sessions.read が取り消されています。',
    diag_process_launch_missing:
      'このマシンで権限 process.launch が付与されていません。',
    diag_executable_invalid:
      '実行ファイルパスは許可リストに登録された claude CLI を指す必要があります。',
    diag_grace_invalid:
      '終了猶予期間は 500〜30000 ミリ秒の間で指定してください。',
    error_executable_missing:
      '{{path}} に Claude Code CLI が見つかりませんでした。',
    error_not_signed_in:
      'このマシンで Claude Code にサインインしていません。サインインしてから再試行してください。',
    error_failed:
      'Claude Code は回答を返す前に停止しました（{{stage}}、{{category}}）。',
    error_aborted: '委任された Claude Code タスクはキャンセルされました。',
    error_executor_unavailable:
      'このセッションに接続されたマシンがありません。',
  },
  extSubagentCodex: {
    card_name: 'Codex サブエージェント',
    card_summary: 'app-server を通じて 1 つのタスクを Codex に委任します。',
    card_description:
      '自己完結した 1 つのタスクをセッションフォルダ内の新しい Codex 実行へ引き渡します。セッションには最終回答または短い失敗メモのみが返されます。Codex は独自のサインインと設定を使用します。',
    help_overview:
      '各タスクは一時的な Codex スレッドで 1 回だけ実行されます。フォローアップや再開はありません。キャンセルすると委任されたタスクのみが停止します。',
    listing_task: '1 つのタスクを Codex に委任する',
    listing_example:
      '一時的な Codex スレッドで単一タスクを実行し、最終回答のみを返します。',
    listing_cap_one_shot:
      'タスクごとに使い捨ての一時 app-server スレッドを実行',
    listing_cap_cancel: 'キャンセルで委任された実行のみを停止',
    listing_cap_isolation:
      'Rox トークンや余分なデータアクセスを子プロセスに渡さない',
    listing_first_run: '実行中の Codex 委任をキャンセル',
    kw_codex: 'codex',
    kw_subagent: 'サブエージェント',
    kw_delegate: '委任',
    kw_cancel: 'キャンセル',
    tool_subagent_codex_title: 'Codex サブエージェント',
    adapter_codex_title: 'Codex CLI app-server アダプター',
    command_cancel_delegation: 'Codex 委任をキャンセル',
    panel_settings: 'Codex サブエージェント',
    perm_sessions_read_reason:
      '呼び出し元セッションへのアクセス権を確認し、委任の系統を記録します。',
    perm_process_launch_reason:
      '委任された各タスクについて、お使いのマシン上の許可リストに登録された Codex CLI を起動します。',
    perm_agents_delegate_reason:
      '現在のエージェントセッションから自己完結したタスクを 1 つ委任します。',
    'setting_executable-path_label': 'Codex CLI のパス',
    'setting_executable-path_help':
      'セッションのマシン上にある許可リスト登録済みの codex バイナリを指定する必要があります。',
    setting_model_label: 'モデル',
    setting_model_help:
      '空のままにすると Codex ネイティブのモデル設定を使用します。',
    'setting_permission-mode_label': '承認モード',
    'setting_permission-mode_help':
      'Codex の thread/start に渡される非対話型の承認ポリシーです。',
    'setting_permission-mode_never':
      '確認しない（ブロックされた操作は Codex 内で失敗）',
    'setting_permission-mode_approve': 'Codex 自身にリクエストを審査させる',
    'setting_permission-mode_bypass':
      '承認とサンドボックスをスキップ（マシン権限バイパスが必要）',
    'setting_dispose-grace-ms_label': '終了猶予期間（ミリ秒）',
    'setting_dispose-grace-ms_help':
      'キャンセルされた Codex プロセスを強制終了するまでの待機時間です（500〜30000）。',
    ui_status_running: '実行中',
    ui_status_completed: '完了',
    ui_status_error: '失敗',
    ui_status_aborted: 'キャンセル済み',
    ui_cancel: 'キャンセル',
    ui_cancel_requested: '委任された Codex タスクのキャンセルを要求しました。',
    ui_no_active_delegation:
      'キャンセルできるアクティブな Codex 委任はありません。',
    aria_delegation_card: 'Codex サブエージェントの委任結果',
    aria_cancel_delegation: 'この委任された Codex タスクをキャンセル',
    aria_settings_page: 'Codex サブエージェント設定',
    diag_sessions_read_missing: '権限 sessions.read が取り消されています。',
    diag_process_launch_missing:
      'このマシンで権限 process.launch が付与されていません。',
    diag_executable_invalid:
      '実行ファイルパスは許可リストに登録された codex CLI を指す必要があります。',
    diag_grace_invalid:
      '終了猶予期間は 500〜30000 ミリ秒の間で指定してください。',
    error_executable_missing: '{{path}} に Codex CLI が見つかりませんでした。',
    error_not_signed_in:
      'このマシンで Codex にサインインしていません。codex login を実行して再試行してください。',
    error_failed:
      'Codex は回答を返す前に停止しました（{{stage}}、{{category}}）。',
    error_aborted: '委任された Codex タスクはキャンセルされました。',
    error_executor_unavailable:
      'このセッションに接続されたマシンがありません。',
  },
  extTeamTasks: {
    card_name: 'チームタスク',
    card_summary:
      'プリセットからタスクをエージェントに委任し、タスク上で実行を追跡します。',
    card_description:
      '再利用可能なプリセット付きの「委任」アクション、各タスクに紐付くエージェント実行パネル、タスクの横に実行結果を開くアクションを追加します。1 回の委任で 1 回の実行が開始されます。',
    listing_task: 'タスクをエージェントに委任する',
    listing_first_run: '現在のタスクを委任',
    action_delegate_task: 'エージェントに委任',
    action_attach_to_task: '開いているタスクに紐付け',
    action_open_result_beside: '結果を横に開く',
    action_detach: '紐付けを解除',
    panel_task_runs: 'エージェント実行',
    panel_empty: 'このタスクにエージェント実行はまだありません。',
    panel_presets: '委任プリセット',
    presets_empty: 'プリセットはまだありません。',
    command_delegate_current_task: '現在のタスクをエージェントに委任',
    setting_delegation_presets_label: '委任プリセット',
    setting_delegation_presets_help:
      '各プリセットでは担当エージェントと任意の指示を指定します。「委任」は先頭のプリセットを使用します。',
    setting_advance_status_label: '委任時にタスクを「進行中」へ移動',
    perm_tasks_read_reason: 'タスクと紐付くエージェント実行を表示します。',
    perm_tasks_write_reason:
      'タスクのステータスを変更し、実行をタスクに紐付けます。',
    perm_sessions_read_reason: 'タスク上でライブの実行ステータスを表示します。',
    perm_sessions_start_reason:
      '委任されたタスクに対してエージェント実行を 1 回開始します。',
    status_starting: '開始中',
    status_working: '作業中',
    status_idle: 'アイドル',
    status_completed: '完了',
    status_failed: '失敗',
    toast_delegated: 'プリセット {{preset}} で委任しました',
    toast_attached: 'セッションをタスクに紐付けました',
    error_preset_not_found: '先に設定で委任プリセットを作成してください。',
    error_no_current_task: '先にタスクを開いてください。',
    error_session_not_attached:
      'このタスクにはまだエージェント実行がありません。',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      '公式 MCP サーバーを通じて Rox 内で Tencent Docs のドキュメントとテーブルを読み取ります。',
    card_description:
      'Tencent Docs アカウントを接続すると、エージェントが閲覧可能なドキュメントやテーブルを読み取れます。アクセスモードを読み取りおよび書き込みに切り替えるまで、編集はオフのままです。',
    listing_first_run: 'Tencent Docs に接続',
    account_title: 'Tencent Docs アカウント',
    tool_read_table_title: 'Tencent Docs のテーブルを読み取る',
    tool_call_tool_title: 'Tencent Docs MCP ツールを呼び出す',
    action_connect: 'Tencent Docs に接続',
    action_reconnect: '再接続',
    action_sign_out: 'サインアウト',
    action_retry: '再試行',
    action_cancel: 'キャンセル',
    action_open: '認可ページを開く',
    status_connected: '接続済み',
    status_disconnected: '未接続',
    status_connecting: '接続中',
    status_reconnect: '再接続が必要',
    status_unavailable: '利用不可',
    mode_read_only: '読み取り専用',
    mode_read_write: '読み取りおよび書き込み',
    setting_access_mode_label: 'アクセスモード',
    setting_access_mode_help:
      '読み取り専用では、API 呼び出しが Rox から送信される前にすべての編集ツールがブロックされます。',
    perm_network_reason:
      'docs.qq.com にある Tencent Docs 公式 MCP サーバーへ接続します。',
    perm_read_reason:
      'アカウントで開けるドキュメントとテーブルを読み取ります。',
    perm_connect_reason:
      'Rox の MCP 接続を通じて Tencent Docs にサインインします。',
    error_read_only:
      '読み取り専用モードがオンです。Tencent Docs へのリクエスト前に編集が停止されました。',
    error_unknown_tool:
      'このツールは読み取り専用として分類されていないため、読み取り専用モードではブロックされます。',
    error_auth_incomplete: '認可が完了しませんでした。もう一度お試しください。',
    error_unavailable: '現在 Tencent Docs に接続できません。',
    help_sign_out:
      'サインアウトすると Rox に保存された認可が削除されます。Tencent Docs は取り消しエンドポイントを提供していないため、Tencent Docs の設定側でもアプリを削除してください。',
    help_browser: 'このコンピュータのブラウザで認可を完了してください。',
  },
  extThemeCheck: {
    card_name: 'テーマチェック',
    card_summary:
      'メインテーマを変更せずに Rox のデザイントークン、サーフェス、状態、WCAG コントラストをプレビューします。',
    card_description:
      'Rox のセマンティックトークン、サンプルサーフェス、インタラクティブ状態とともに、各ペアの WCAG コントラスト比を表示します。現在有効なテーマ設定は一切変更されず、プレビューを閉じるとすべての元のトークンが復元されます。',
    help_overview:
      'プレビューパネルを閉じるか拡張機能を無効にすると、元のテーマが即座に復元されます。',
    listing_first_run: 'テーマチェックを開く',
    panel_theme_check: 'テーマチェック',
    panel_settings: 'テーマチェック',
    command_open_theme_check: 'テーマチェックを開く',
    perm_profile_read_reason:
      'トークンをプレビューしてコントラストを計算するため、プロファイルのテーマカタログを読み取ります。',
    setting_threshold_label: 'コントラストしきい値',
    setting_threshold_aa45: 'WCAG AA（4.5:1）',
    setting_threshold_aaa70: 'WCAG AAA（7.0:1）',
    'setting_apply-preview-to-app_label': '現在のウィンドウ全体でプレビュー',
    'setting_apply-preview-to-app_help':
      'パネルを閉じるまでウィンドウルート上でトークンを一時的にプレビューします。',
    'setting_include-large-text_label': '大きな文字のペアもチェック（3.0:1）',
    ui_surfaces: 'サーフェスと状態',
    ui_token_sheet: 'トークンコントラスト一覧',
    ui_problems: 'コントラストの問題',
    ui_no_problems:
      'チェックしたすべてのトークンペアがしきい値を満たしています',
    ui_low_contrast: 'コントラスト不足: 必要 {{threshold}} に対し {{ratio}}',
    ui_close_preview: 'プレビューを閉じる',
    error_theme_invalid:
      'このテーマは ThemeV3 の検証に失敗したためプレビューできません。',
    error_color_unparsed: 'この色の値を解析できませんでした。',
    error_owner_conflict:
      '別のプレビューセッションが現在ウィンドウプレビューを使用しています。',
    diag_preview_stuck:
      'アクティブなプレビューが開いたままですが、安全に復元できます。',
  },
  extVoiceInput: {
    card_name: '音声入力',
    card_summary:
      'ローカル認識または同意済みの Rox クラウド文字起こしで任意の下書きに音声入力します。',
    card_description:
      'プロバイダー選択（ローカルデスクトップ認識または Rox クラウド /dictation/transcribe）、マイク選択、音声ファイルからのアクティブな下書きへの文字起こし機能を追加します。許可しない限りマイクはオフのままで、音声がデバイスの外へ送信されることはありません。',
    help_overview:
      'プロバイダーは録音開始前に選択され、ローカル認識に失敗しても無断でクラウドへ切り替わることはありません。',
    listing_first_run: '音声ファイルを下書きに文字起こし',
    panel_settings: '音声入力',
    command_transcribe_file: '音声ファイルを下書きに文字起こし',
    action_dictate: '下書きに音声入力',
    adapter_local_recognizer: 'ローカル音声認識エンジン',
    perm_files_read_reason:
      '文字起こしのためユーザーが選択した音声ファイルを読み取ります。',
    perm_network_connect_reason:
      '明示的なクラウド同意がある場合にのみ /dictation/transcribe へ音声を送信します。',
    perm_connections_use_reason:
      '同意済みの Rox クラウド音声入力エンドポイントを使用します。',
    perm_profile_read_reason: 'プロファイルの音声入力設定を読み取ります。',
    setting_provider_label: '認識プロバイダー',
    setting_language_label: '言語（ISO 639-1 または auto）',
    setting_device_label: 'マイクデバイス',
    setting_cloud_consent_label:
      'Rox クラウド（/dictation/transcribe）への音声アップロードを許可',
    setting_cloud_consent_help:
      'デフォルトはオフです。同意がなければ音声はデバイスの外へ送信されません。',
    provider_auto: '自動（ローカル優先）',
    provider_local: 'このコンピュータ上',
    provider_cloud: 'Rox クラウド',
    error_permission_microphone:
      'マイクへのアクセスがオフになっています。音声入力するには許可してください。',
    error_permission_upload:
      'クラウドへの音声アップロードがオフです。同意を付与するかローカル認識に切り替えてください。',
    error_recording_too_long: '録音が上限の 299 秒を超えています。',
    error_recording_too_large: '録音が上限の 8 MiB を超えています。',
    error_model_missing: 'ローカル音声モデルがまだ準備できていません。',
    diag_no_provider_ready:
      'ローカルモデルと同意済みクラウドアップロードのいずれも有効になっていません。',
    ui_transcript_inserted: '文字起こしを下書きに挿入しました',
  },
  extWorkCost: {
    card_name: '作業コスト',
    card_summary:
      '各ステップ、セッション全体、および子タスクのコストを表示します。',
    card_description:
      'エージェントセッションの各ステップのコスト、セッション合計、子タスク込みの合計を表示します。すべての数値に料金表バージョンと通貨を明記し、キャッシュ済みトークンの内訳も表示します。共有された子タスクは 1 回だけ計上されます。価格不明のモデルは明示的に価格不明として表示されます。',
    help_overview:
      '数値はすべて Rox の使用量と適用料金レコードのみに基づいています。請求書ではありません。',
    listing_first_run: '作業コストを開く',
    panel_cost: '作業コスト',
    panel_settings: '作業コスト',
    action_show_cost: '作業コストを表示',
    tool_cost_status_title: 'セッションの作業コストを検査',
    perm_sessions_read_reason:
      'エージェントセッションの使用量レコード、適用料金表バージョン、子セッションのリンクを読み取ります。',
    perm_profile_read_reason:
      'プロファイルの料金メタデータと表示通貨の設定を読み取ります。',
    'setting_show-chip_label': 'コストチップを表示',
    'setting_chip-shows_label': 'チップの表示内容',
    'setting_chip-shows_total_step': '合計と直前のステップ',
    'setting_chip-shows_total': '合計のみ',
    'setting_display-currency_label': '表示通貨',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'USD に対する為替レート（手動）',
    'setting_session-budget-usd_label': 'セッション予算（USD）',
    'setting_budget-includes-children_label': '子タスクを予算に含める',
    'setting_budget-alerts_label': '80% と 100% で予算アラートを通知',
    'setting_show-cache-split_label':
      'キャッシュ済みトークンのコスト内訳を表示',
    label_unpriced: '価格不明',
    label_partial: '一部のみ: 価格未設定の呼び出しがあります',
    label_tariff_version: '料金表バージョン {{version}}',
    label_session_total: 'セッション: {{amount}} {{currency}}',
    label_family_total: '子タスク込み: {{amount}} {{currency}}',
    label_cache_split:
      'キャッシュ読み取り {{read}} / 書き込み {{write}} {{currency}}',
    error_permission_denied: '使用量レコードへのアクセスが許可されていません。',
    error_pricing_unavailable:
      '料金表を読み取れませんでした。コストなしでトークン数を表示しています。',
  },
  extWorkProgress: {
    card_name: '作業の進捗',
    card_summary: 'エージェント作業のタスクツリーと定期レポートです。',
    card_description:
      'エージェントが現在取り組んでいる内容と完了した内容を表示します。タスクツリーと進捗バーがセッションに連動し、定期レポートが各期間の変更内容を記録します。',
    help_overview:
      'エージェントがツールでタスクツリーを公開し、作業を進めながらタスクを完了にしていきます。コーディングエージェントのセッション計画も同じツリーに表示されます。レポートは「定期レポート」パートをオンにするまでオフになっています。',
    listing_first_run: '進捗パネルを開く',
    part_reports: '定期レポート',
    panel_progress: '進捗',
    panel_settings: '作業の進捗',
    command_open_panel: '作業の進捗を開く',
    tool_progress_plan_title: 'タスクツリーを公開',
    tool_progress_update_title: 'タスクのステータスを更新',
    tool_progress_read_title: 'タスクツリーを読み取る',
    perm_sessions_read_reason:
      'セッションを開く権限を確認し、その計画を読み取ります。',
    perm_model_call_reason:
      'セッションのモデルを使って期間ごとの短いレポートを作成します。セッション所有者に課金され、「定期レポート」がオンの場合のみ使用されます。',
    'setting_report-intervals_label': 'レポート間隔（分）',
    'setting_report-intervals_help':
      '15〜10080 の範囲で昇順に 1〜5 個の値を指定します。',
    'setting_max-tasks_label': 'セッションあたりのタスク数',
    'setting_max-tasks_help':
      '1 つのセッションツリーに含めるタスクの上限です（1〜1000）。',
    'setting_auto-open_label':
      'セッションにタスクツリーができたときにパネルを自動で開く',
    ui_empty: 'このセッションにはまだタスクツリーがありません',
    ui_progress: '{{total}} 件中 {{done}} 件完了',
    ui_percent: '{{percent}}%',
    ui_reports: 'レポート',
    ui_no_reports: 'レポートはまだありません',
    ui_report_period: '{{level}}: {{start}} 〜 {{end}}',
    ui_status_pending: '未着手',
    ui_status_active: '進行中',
    ui_status_done: '完了',
    ui_status_blocked: 'ブロック中',
    ui_status_retired: '終了済み',
    ui_intervals_invalid:
      '15〜10080 の範囲で昇順に 1〜5 個の値を指定してください',
    ui_save: '保存',
    ui_saved: '保存しました',
    ui_open_session_first:
      '進捗を確認するにはエージェントセッションを開いてください',
    error_not_found: 'セッションが見つからないか、アクセスできません',
    error_permission_denied: 'この拡張機能にはこの操作に必要な権限がありません',
  },
  extWorkspaceEditor: {
    card_name: 'ワークスペースエディター',
    card_summary:
      'セッションの作業コピー向けのファイルツリー、検索、タブ、安全な保存機能です。',
    card_description:
      'エージェントセッションの作業コピーを開きます。ファイルツリーの閲覧、複数ファイル横断のテキスト検索、タブでのファイル管理と編集を行えます。保存時にファイルのリビジョンを確認し、他の誰かが変更していた場合は保存を停止します。',
    help_revision:
      '保存のたびに、ファイルを開いた時点のバージョンと比較します。',
    listing_first_run: 'ワークスペースファイル内を検索',
    panel_workspace_files: 'ワークスペースファイル',
    panel_workspace_browser: 'ワークスペースブラウザー',
    panel_settings: 'ワークスペースエディター設定',
    command_search_in_files: 'ワークスペースファイル内を検索',
    command_go_to_file: 'ワークスペースファイルへ移動',
    action_open_in_editor: 'エディターで開く',
    action_save: '保存',
    tool_workspace_files_title: 'ワークスペースファイル',
    adapter_workspace_files: 'ワークスペースファイル実行アダプター',
    perm_sessions_read_reason:
      'アクティブなセッションとその作業コピーを特定します。',
    perm_files_read_reason:
      'セッションワークスペースのファイルツリー表示、ファイル閲覧、テキスト検索を行います。',
    perm_files_write_reason:
      'リビジョンが一致している場合にのみセッションワークスペース内のファイルを保存します。',
    'setting_excluded-directories_label': '除外するディレクトリ',
    'setting_show-hidden_label': 'ドットファイルを表示',
    label_editor_buffer: 'ファイル内容',
    state_no_open_file:
      'ワークスペースツリーからファイルを選択して開いてください。',
    conflict_title: 'ディスク上のファイルが変更されました',
    conflict_body: 'このファイルを開いた後に他の誰かが変更しました。',
    conflict_reload: '再読み込み',
    conflict_overwrite: '上書き',
    error_path_escape: 'このパスはワークスペースの外にあります。',
    error_too_large: '4 MB を超えるファイルは読み取り専用で開きます。',
    error_search_truncated: '検索は 2,000 件の一致で停止しました。',
    error_regex_timeout: 'このパターンは処理時間が長すぎたため停止されました。',
  },
  extensionHost: {
    off: 'この拡張機能はオフです',
    failed: '拡張機能でエラーが発生しました',
    textVersionShow: 'テキスト版を表示',
    textVersionHide: 'テキスト版を非表示',
  },
  extensions: {
    title: '拡張機能',
    tabBrowse: '探す',
    tabInstalled: 'インストール済み',
    tabUpdates: 'アップデート',
    tabProfiles: 'プロファイル',
    tabsLabel: '拡張機能セクション',
    back: '戻る',
    searchPlaceholder: '名前やタスクで検索',
    searchLabel: '拡張機能を検索',
    collectionsLabel: 'コレクション',
    collectionAll: 'すべての拡張機能',
    collectionAgents: 'エージェントとの作業',
    collectionDocsAndTasks: 'ドキュメントとタスク',
    collectionDevAndDiagnostics: '開発と診断',
    resultsCount: {
      other: '{{count}} 件の拡張機能',
    },
    cardActions: '{{name}} の操作',
    stateRevoked: '取り消し済み',
    stateNoAccess: 'アクセス権なし',
    stateUnsupported: 'このデバイスでは非対応',
    stateNotInstalled: '未インストール',
    stateFaulty: '動作不良',
    stateRestartPending: '再起動待ち',
    stateNeedsConnection: '接続が必要',
    stateUpdateAvailable: 'アップデートあり',
    stateInstalledOff: 'オフ',
    stateActive: '有効',
    install: 'インストール',
    installNamed: '{{name}} をインストール',
    enable: 'オンにする',
    enableNamed: '{{name}} をオンにする',
    disable: 'オフにする',
    enabledToggle: '{{name}} はこのプロファイルでオンです',
    connect: '接続',
    connectNamed: '{{name}} に接続',
    update: 'アップデート',
    updateNamed: '{{name}} をアップデート',
    restart: 'Rox を再起動',
    open: '開く',
    openNamed: '{{name}} を開く',
    remove: '削除',
    removeNamed: '{{name}} を削除',
    rollback: '前のバージョンに戻す',
    rollbackTo: '{{version}} へロールバック',
    recheck: '再確認',
    recheckNamed: '{{name}} を再確認',
    retry: '再試行',
    cancel: 'キャンセル',
    close: '閉じる',
    requestAccess: '管理者にアクセスを依頼',
    sectionWhat: 'できること',
    task: '解決するタスク',
    example: '使用例',
    sectionCapabilities: '機能とプラットフォーム制限',
    platformsCaption: '動作する環境',
    columnPlatform: 'プラットフォーム',
    columnSupport: '対応状況',
    supportFull: '完全対応',
    supportPartial: '一部制限あり',
    supportNone: '非対応',
    platformWeb: 'Web',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: '権限',
    sectionSettings: '設定',
    permissionsHint:
      '権限はあなたの権利の範囲内で拡張機能が動作することを許可します。あなたが持っていない権利を拡張機能が得ることはありません。',
    permissionReason: '理由: {{reason}}',
    permissionScope: '範囲: {{scope}}',
    permissionRequired: '必須',
    permissionOptional: '任意',
    permissionGranted: '許可済み',
    permissionNotGranted: '未許可',
    permissionRevoked: '取り消し済み',
    permissionDenied: '拒否済み',
    permissionPending: '同意待ち',
    permissionRevoke: '取り消す',
    permissionRevokeNamed: '{{name}} から「{{permission}}」を取り消す',
    noPermissions: '必要な権限はありません',
    sectionDependencies: '依存関係と接続',
    noDependencies: '依存関係や接続はありません',
    connectionRequired: '{{name}}: 必須の接続',
    dependencyOptional: '{{name}}（任意）',
    sectionVersions: 'バージョンと変更履歴',
    versionCurrent: 'インストール済み',
    versionRevoked: '取り消し済み',
    firstRelease: '初回リリース',
    publishedOn: '{{date}} 公開',
    sectionSource: 'ソース',
    publisher: 'アダプテーション発行元',
    publisherVerified: '認証済み発行元',
    origin: 'ベース',
    originCleanRoom: '機能仕様から独自実装',
    originOriginal: 'Rox 向けに開発',
    license: 'ライセンス',
    version: 'バージョン',
    contentHash: 'リリースハッシュ',
    signatureVerified: '署名検証済み',
    signatureUnverified:
      '署名が未検証です。インストールはブロックされています。',
    sectionHealth: 'ステータスと診断',
    healthOk: '正常に動作中',
    healthDegraded: '問題が発生中',
    healthFailed: '動作していません',
    healthLastCheck: '最終確認: {{time}}',
    healthErrorCode: 'エラーコード {{code}}',
    lastOperation: '最後の操作 {{id}}: {{status}}',
    unsupportedBanner: 'この拡張機能はこのデバイスでは動作しません: {{reason}}',
    unsupportedNoReason: 'この拡張機能はこのデバイスでは動作しません。',
    revokedBanner: 'このリリースは取り消されました: {{reason}}',
    policyBlocked: 'お使いの組織ではこの拡張機能が許可されていません',
    planInstallTitle: 'プロファイル「{{profile}}」に {{name}} をインストール',
    planEnableTitle: 'プロファイル「{{profile}}」で {{name}} をオンにする',
    planDisableTitle: 'プロファイル「{{profile}}」で {{name}} をオフにする',
    planUpdateTitle: 'プロファイル「{{profile}}」の {{name}} をアップデート',
    planRollbackTitle: '{{name}} を前のバージョンに戻す',
    planRemoveTitle: 'プロファイル「{{profile}}」から {{name}} を削除',
    planLoading: '変更計画を準備しています…',
    planNewDependencies: 'あわせてインストール',
    planPermissionsAdded: '新しい権限',
    planPermissionsRemoved: '不要になる権限',
    planWidens: '権限が広がるため、再度同意が必要です。',
    planConsent: 'プロファイル「{{profile}}」でこれらの権限を許可します',
    planAffectsSessions: 'このプロファイルのすべてのセッションに適用されます',
    planAffectsAgents: {
      other: '{{count}} 個のエージェントがこのプロファイルを使用しています',
    },
    planRestartRequired: '完了するには Rox の再起動が必要です',
    planNoRestart: '再起動は不要です',
    planDataKept:
      'ドキュメント、セッション、レイアウトは維持されます。拡張機能データは別の操作でのみ削除されます。',
    planBlocked: 'この変更は適用できません: {{reason}}',
    confirmInstall: 'インストール',
    confirmEnable: 'オンにする',
    confirmDisable: 'オフにする',
    confirmUpdate: 'アップデート',
    confirmRollback: '戻す',
    confirmRemove: '削除',
    progressApplying: '変更を適用しています…',
    resultInstalled: '{{name}} をインストールしました',
    resultEnabled: '{{name}} をオンにしました',
    resultDisabled: '{{name}} をオフにしました。以降イベントを受け取りません。',
    resultUpdated: '{{name}} を {{version}} にアップデートしました',
    resultRolledBack: '{{name}} をバージョン {{version}} に戻しました',
    resultRemoved:
      '{{name}} を削除しました。データは手動で削除するまで残ります。',
    resultRestartPending:
      '保存しました。完了するには Rox を再起動してください。',
    resultRestored:
      '変更に失敗したため、バージョン {{version}} に復元しました。',
    resultFailed: '変更に失敗しました: {{reason}}',
    resultRefused: '変更が拒否されました: {{reason}}',
    resultCancelled: '変更はキャンセルされました',
    resultUnknown: '結果が不明です。サービスから応答がありませんでした。',
    checkStatus: 'ステータスを確認',
    confirmRevokeTitle: 'この権限を取り消しますか？',
    confirmRevokeBody:
      '{{name}} はこのアクセス権を直ちに失い、必要とする機能は動作しなくなります。',
    revokeDone: '権限を取り消しました。新しいリクエストは拒否されます。',
    revokeFailed: '権限を取り消せませんでした: {{reason}}',
    profileLabel: 'プロファイル',
    profileInUse: 'セッションで使用中',
    profilePersonal: '個人',
    profileTeam: 'チーム',
    profileExtensionsCount: {
      other: '{{count}} 件の拡張機能がオン',
    },
    profileManage: 'このプロファイルを管理',
    profilesEmpty: 'プロファイルがありません',
    loading: '拡張機能を読み込んでいます…',
    emptyBrowseTitle: 'カタログが空です',
    emptyInstalledTitle: 'このプロファイルに拡張機能はありません',
    emptyInstalledBody: 'カタログから追加してください。',
    emptyUpdatesTitle: 'すべて最新です',
    emptySearchTitle: '「{{query}}」に一致する拡張機能はありません',
    loadFailed: 'カタログを読み込めませんでした。',
    refreshFailed: '更新できませんでした。以前の結果を表示しています。',
    detailLoadFailed: 'この拡張機能を読み込めませんでした。',
    detailNotFound: 'この拡張機能はカタログにありません',
    error_forbidden: 'このプロファイルを変更する権限がありません',
    error_not_found: '見つかりませんでした',
    error_policy_denied: 'お使いの組織ではこの操作が許可されていません',
    error_consent_missing: '同意が不足しているか、計画が変更されました',
    error_program_cannot_consent: '同意できるのは人のみです',
    error_plan_stale:
      'プロファイルが変更されました。計画をもう一度確認してください。',
    error_plan_expired:
      '計画の有効期限が切れました。もう一度確認してください。',
    error_release_revoked: 'このリリースは取り消されました',
    error_release_not_bundled:
      'このバージョンは現在の Rox ビルドに含まれていません',
    error_platform_unsupported: 'このデバイスでは非対応です',
    error_rox_too_old: 'より新しい Rox が必要です',
    error_has_dependents: '他の拡張機能がこれに依存しています',
    error_no_previous_version: '戻せる前のバージョンがありません',
    error_operation_in_progress:
      '別の変更が実行中です。しばらくしてからもう一度お試しください。',
    error_not_installed: 'このプロファイルにインストールされていません',
    error_unknown_package: '不明な拡張機能です',
    error_activation_failed: '拡張機能を起動できませんでした',
    error_health_check_failed: 'ヘルスチェックに失敗しました',
    error_restore_failed: '前のバージョンを復元できませんでした',
    error_idempotency_key_reused:
      'このリクエストはすでに別の変更で使用されています',
    error_unreachable: 'Rox から応答がありません',
    error_invalid_response: 'Rox から予期しない応答が返されました',
    error_unknown: '問題が発生しました',
  },
} as const;
