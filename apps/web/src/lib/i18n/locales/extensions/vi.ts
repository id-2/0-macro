// Localized extension namespaces for `vi` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Tiện ích mở rộng',
  persistListFilters: 'Giữ bộ lọc danh sách',
  persistListFiltersDescription:
    'Giữ lại bộ lọc danh sách và tab đã chọn gần nhất sau khi tải lại trên thiết bị này.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Biểu đồ của {{series}}',
    choiceReadOnly: 'Trả lời trong tin nhắn của bạn.',
    choiceSend: 'Gửi',
    choiceSending: 'Đang gửi…',
    choiceSent: 'Đã gửi',
    choiceTooLate: 'Tác nhân không còn chờ câu trả lời này nữa.',
    choiceFailed: 'Không thể gửi. Hãy thử lại.',
    textVersionShow: 'Hiện bản văn bản',
    textVersionHide: 'Ẩn bản văn bản',
  },
  extActionReview: {
    card_name: 'Đánh giá hành động',
    card_summary: 'Khuyến nghị mức độ rủi ro từ mô hình trước khi gọi công cụ.',
    card_description:
      'Trước khi tác nhân chạy một công cụ, một mô hình sẽ đối chiếu lệnh gọi với yêu cầu của bạn và đánh giá mức độ rủi ro. Lệnh gọi rủi ro sẽ chờ bạn xác nhận. Chính sách của hệ thống luôn là quyết định cuối cùng: khuyến nghị cho phép không bao giờ mở khóa hành động bị cấm.',
    help_overview:
      'Mỗi lần đánh giá sẽ thực hiện thêm một yêu cầu mô hình. Quy tắc của hệ thống luôn ưu tiên hơn trình đánh giá: thao tác ghi bị cấm vẫn bị chặn ngay cả khi mô hình khuyến nghị cho phép.',
    listing_task: 'Đánh giá các lệnh gọi công cụ rủi ro trước khi thực thi',
    listing_example:
      'Giữ lại thao tác ghi rủi ro để chủ sở hữu phê duyệt, đồng thời bảo đảm các lệnh từ chối của hệ thống không bao giờ bị vượt qua.',
    listing_cap_advise:
      'Phân loại rủi ro tham khảo (thấp, trung bình, cao) trước khi chạy công cụ',
    listing_cap_hold:
      'Tùy chọn tạm giữ chuyển lệnh gọi rủi ro sang bước xác nhận của chủ sở hữu',
    listing_cap_host_wins:
      'Chính sách hệ thống luôn quyết định: mô hình cho phép không bao giờ vượt qua từ chối của hệ thống',
    listing_first_run: 'Mở khung Đánh giá hành động',
    kw_review: 'đánh giá',
    kw_safety: 'an toàn',
    kw_approval: 'phê duyệt',
    tool_review_status_title: 'Trạng thái đánh giá hành động',
    panel_review: 'Đánh giá hành động',
    panel_settings: 'Đánh giá hành động',
    perm_sessions_read_reason:
      'Kiểm tra các lệnh gọi công cụ đang chờ và ngữ cảnh phiên để đánh giá rủi ro.',
    perm_model_call_reason:
      'Hỏi mô hình để nhận khuyến nghị rủi ro tham khảo trước khi thực thi công cụ.',
    setting_mode_label: 'Xử lý lệnh gọi rủi ro',
    setting_mode_help:
      'Chọn xem khuyến nghị từ chối chỉ hiển thị ghi chú hay tạm giữ lệnh gọi để chờ xác nhận.',
    setting_mode_recommend: 'Chỉ hiển thị khuyến nghị',
    setting_mode_hold: 'Hiển thị khuyến nghị và hỏi tôi',
    'setting_reviewed-tools_label': 'Công cụ cần đánh giá',
    'setting_reviewed-tools_help':
      'Giới hạn đánh giá ở các lệnh ghi/bên ngoài hoặc đánh giá mọi lệnh gọi công cụ.',
    'setting_reviewed-tools_write': 'Chỉ công cụ ghi và bên ngoài',
    'setting_reviewed-tools_all': 'Tất cả lệnh gọi công cụ',
    'setting_fail-closed_label': 'Hỏi chủ sở hữu nếu trình đánh giá gặp lỗi',
    'setting_fail-closed_help':
      'Khi bật, phản hồi lỗi định dạng hoặc quá thời gian từ trình đánh giá sẽ giữ lệnh gọi để chủ sở hữu xác nhận.',
    ui_no_reviews:
      'Chưa có lệnh gọi công cụ nào được đánh giá trong phiên này.',
    ui_host_wins_note:
      'Quy tắc bảo mật của hệ thống luôn được áp dụng. Khuyến nghị cho phép từ mô hình không bao giờ mở khóa hành động bị cấm.',
    ui_effective_run: 'Được phép',
    ui_effective_prompt: 'Tạm giữ chờ xác nhận',
    ui_effective_refuse: 'Bị chặn bởi chính sách hệ thống',
    aria_review_card: 'Tóm tắt kết quả đánh giá hành động',
    aria_review_panel: 'Khung bên Đánh giá hành động',
    aria_settings_page: 'Cài đặt Đánh giá hành động',
    diag_sessions_read_missing: 'Quyền sessions.read đã bị thu hồi.',
    diag_model_call_missing:
      'Quyền model.call đã bị thu hồi; Đánh giá hành động không thể kiểm tra lệnh gọi.',
    error_failed:
      'Quá trình đánh giá chưa hoàn tất. Lệnh gọi đang chờ bạn xác nhận.',
    error_denied:
      'Đánh giá khuyến nghị không thực hiện lệnh gọi này: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Bảng hoạt động',
    card_summary:
      'Công việc đang chạy trên các dự án, kèm trạng thái trình thực thi, mức hoàn tất và độ mới dữ liệu.',
    card_description:
      'Theo dõi hoạt động của tác nhân trên các dự án của bạn tại một bảng duy nhất. Mỗi thẻ hiển thị trạng thái phiên, tình trạng môi trường chạy, mục cần chú ý và kết quả hoàn tất. Khi nguồn dữ liệu bị ngắt, thẻ hiển thị rõ thời điểm xác nhận gần nhất mà không báo thành công giả.',
    help_overview:
      'Thẻ dữ liệu cũ hiển thị trạng thái được xác nhận gần nhất trước khi mất nguồn. Kết nối lại sẽ đối soát mọi phiên mà không tạo trùng lặp.',
    listing_first_run: 'Mở bảng hoạt động',
    panel_board: 'Bảng hoạt động',
    panel_session_board: 'Hoạt động phiên',
    panel_settings: 'Bảng hoạt động',
    action_dismiss_attention: 'Bỏ qua thông báo cần chú ý',
    command_open_board: 'Mở bảng hoạt động',
    keyword_board: 'bảng',
    keyword_status: 'trạng thái',
    tool_show_title: 'Hiển thị bản chụp bảng hoạt động',
    perm_sessions_read_reason:
      'Đọc trạng thái và kết quả hoàn tất của các phiên bạn có quyền xem.',
    perm_tasks_read_reason:
      'Đọc các công việc liên kết và nhóm dự án cho các phiên đang hoạt động.',
    perm_profile_read_reason:
      'Đọc tình trạng môi trường thực thi cho các phiên trong hồ sơ của bạn.',
    'setting_stale-after-seconds_label': 'Đánh dấu dữ liệu cũ sau (giây)',
    'setting_stale-after-seconds_help':
      'Số giây không có xác nhận từ nguồn trước khi thẻ báo cũ (15 đến 900).',
    'setting_group-by_label': 'Nhóm theo',
    'setting_group-by_project': 'Dự án',
    'setting_group-by_executor': 'Trình thực thi',
    'setting_group-by_status': 'Trạng thái',
    'setting_recent-completed-limit_label': 'Số thẻ hoàn tất gần đây',
    'setting_show-offline-executors_label':
      'Hiển thị trình thực thi ngoại tuyến trên thẻ',
    column_working: 'Đang xử lý',
    column_attention: 'Cần chú ý',
    column_completed: 'Hoàn tất',
    column_failed: 'Thất bại',
    freshness_live: 'Trực tiếp',
    freshness_stale: 'Cũ từ {{time}}',
    freshness_recovering: 'Đang cập nhật',
    executor_connected: 'Đã kết nối',
    executor_offline: 'Ngoại tuyến',
    executor_reconnecting: 'Đang kết nối lại',
    ui_empty: 'Không có phiên tác nhân nào đang hoạt động hoặc gần đây.',
    error_source_lost:
      'Mất kết nối. Đang hiển thị trạng thái xác nhận gần nhất.',
    error_permission_denied: 'Tiện ích mở rộng không có quyền đọc phiên.',
  },
  extAgentBrowser: {
    card_name: 'Trình duyệt tác nhân',
    card_summary:
      'Cho phép tác nhân điều khiển trình duyệt cô lập và hiển thị bản xem trước trực tiếp trong cuộc trò chuyện.',
    card_description:
      'Tác nhân mở một trình duyệt cô lập trên môi trường chạy bạn chọn, thực hiện thao tác trên trang, chụp ảnh màn hình và hiển thị thẻ xem trước trực tiếp. Bạn có thể tiếp quản hoặc thu hồi quyền điều khiển bất cứ lúc nào. Phiên tự đóng sau 30 phút không hoạt động.',
    help_overview:
      'Yêu cầu tác nhân mở một trang được phép. Thẻ xem trước trực tiếp sẽ xuất hiện trong cuộc trò chuyện với các nút Tiếp quản và Thu hồi điều khiển.',
    listing_first_run: 'Thu hồi tất cả phiên trình duyệt đang hoạt động',
    tool_open_title: 'Mở trình duyệt cô lập',
    tool_run_title: 'Chạy thao tác trình duyệt',
    tool_preview_title: 'Chụp khung xem trước',
    tool_close_title: 'Đóng phiên trình duyệt',
    action_revoke: 'Thu hồi điều khiển',
    action_take_over: 'Tiếp quản',
    command_revoke_all: 'Thu hồi toàn bộ quyền điều khiển trình duyệt',
    panel_settings: 'Trình duyệt tác nhân',
    adapter_browser_host: 'Trình thực thi trình duyệt cô lập',
    perm_sessions_read_reason:
      'Gắn mỗi phiên trình duyệt vào phiên tác nhân sở hữu nó.',
    perm_computer_control_reason:
      'Khởi chạy và điều khiển trình duyệt cô lập trên môi trường chạy đã chọn.',
    perm_process_launch_reason:
      'Khởi chạy tiến trình Chromium cô lập trên môi trường chạy đã chọn.',
    perm_network_connect_reason: 'Chỉ mở các máy chủ bạn cho phép.',
    perm_files_write_reason:
      'Lưu ảnh chụp màn hình tạm thời cho đến khi phiên trình duyệt đóng.',
    setting_allowed_hosts_label: 'Máy chủ được phép',
    setting_allowed_hosts_help:
      'Các tên máy chủ trình duyệt được phép truy cập, phân tách bằng dấu phẩy (ví dụ: 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Thời gian chờ nhàn rỗi (phút)',
    setting_run_timeout_label: 'Thời gian chờ thao tác (giây)',
    setting_preview_enabled_label:
      'Hiển thị khung xem trước trực tiếp trong cuộc trò chuyện',
    state_live: 'Trực tiếp',
    state_ended: 'Đã kết thúc',
    state_revoked: 'Đã thu hồi',
    state_unavailable: 'Không khả dụng',
    ui_frame_sequence: 'Khung hình #{{seq}}',
    ui_no_frame: 'Khung xem trước không khả dụng',
    ui_revoked_notice:
      'Quyền điều khiển đã bị thu hồi. Không có thao tác trình duyệt nào khác được chạy.',
    ui_takeover_notice: 'Bạn đã tiếp quản phiên trình duyệt này.',
    diag_missing_control: 'Chưa cấp quyền điều khiển trình duyệt.',
    diag_missing_hosts: 'Chưa cấu hình máy chủ được phép nào.',
    error_control_revoked:
      'Quyền điều khiển đã bị thu hồi. Hãy mở phiên mới để tiếp tục.',
    error_host_not_allowed: 'Máy chủ này không có trong danh sách cho phép.',
    error_browser_missing:
      'Không tìm thấy trình duyệt Chromium trên môi trường chạy này.',
    error_session_not_owned:
      'Phiên trình duyệt này thuộc về một phiên tác nhân khác.',
  },
  extAgentGraph: {
    card_name: 'Sơ đồ tác nhân',
    card_summary:
      'Bản đồ trực tiếp các công việc, phiên, lệnh gọi công cụ và tác nhân phụ.',
    card_description:
      'Hiển thị liên kết trực tiếp giữa các công việc, phiên, lệnh gọi công cụ và tác nhân phụ. Mở bất kỳ nút nào để chuyển thẳng đến nguồn của nó. Các phiên và nhánh mà bạn không thể mở sẽ không bao giờ hiển thị.',
    help_overview:
      'Mở Sơ đồ tác nhân cạnh một công việc hoặc phiên để theo dõi trực tiếp các tác nhân phụ và lượt chạy công cụ. Nhấp vào bất kỳ nút nào để xem chi tiết và chuyển tới nguồn.',
    listing_task:
      'Theo dõi cách các công việc, phiên tác nhân, lệnh gọi công cụ và tác nhân phụ kết nối với nhau theo thời gian thực.',
    listing_example:
      'Mở một lượt chạy công việc để xem phiên, các lệnh gọi công cụ và tác nhân phụ được ủy quyền trong cùng một cây.',
    listing_first_run: 'Mở Sơ đồ tác nhân',
    cap_live_graph:
      'Sơ đồ trực tiếp công việc, phiên, lệnh gọi công cụ và tác nhân phụ',
    cap_jump_source: 'Chuyển từ bất kỳ nút nào đến phiên hoặc công việc nguồn',
    cap_visibility_filter:
      'Lọc quyền hiển thị nghiêm ngặt cho phiên và nhánh riêng tư',
    keyword_graph: 'sơ đồ',
    keyword_subagents: 'tác nhân phụ',
    keyword_lineage: 'phả hệ',
    panel_graph: 'Sơ đồ tác nhân',
    panel_overview: 'Tổng quan Sơ đồ tác nhân',
    panel_settings: 'Sơ đồ tác nhân',
    action_open_graph: 'Mở trong Sơ đồ tác nhân',
    action_open_source: 'Mở nguồn',
    command_open_graph: 'Mở Sơ đồ tác nhân',
    perm_sessions_read_reason:
      'Đọc các phiên hiển thị, lệnh gọi công cụ và tác nhân phụ để vẽ sơ đồ.',
    perm_tasks_read_reason: 'Hiển thị công việc nào đã khởi chạy phiên.',
    'setting_window-hours_label': 'Khung thời gian tổng quan (giờ)',
    'setting_window-hours_help':
      'Số giờ của các phiên gần đây được đưa vào tổng quan (từ 1 đến 168).',
    'setting_max-sessions_label': 'Số phiên trong tổng quan',
    'setting_max-sessions_help':
      'Số phiên tối đa hiển thị trong sơ đồ tổng quan (từ 1 đến 100).',
    'setting_turns-per-session_label': 'Số lượt mỗi phiên',
    'setting_turns-per-session_help':
      'Số lượt gần đây nhất hiển thị cho mỗi phiên (từ 1 đến 20).',
    'setting_color-by_label': 'Tô màu theo',
    'setting_color-by_help':
      'Chọn tô màu nút theo loại nút hay theo trạng thái trực tiếp.',
    'setting_color-by_type': 'Loại nút',
    'setting_color-by_status': 'Trạng thái trực tiếp',
    kind_task: 'Công việc',
    kind_session: 'Phiên',
    kind_turn: 'Lượt',
    kind_tool: 'Lệnh gọi công cụ',
    kind_subagent: 'Tác nhân phụ',
    kind_more: 'Các bước trước đó',
    status_running: 'Đang chạy',
    status_waiting: 'Đang chờ',
    status_queued: 'Đang xếp hàng',
    status_done: 'Hoàn tất',
    status_failed: 'Thất bại',
    status_cancelled: 'Đã hủy',
    status_idle: 'Nhàn rỗi',
    ui_empty: 'Chưa có hoạt động tác nhân nào hiển thị.',
    ui_filter_all: 'Tất cả nút',
    ui_filter_active: 'Chỉ nút đang hoạt động',
    ui_zoom_in: 'Phóng to',
    ui_zoom_out: 'Thu nhỏ',
    ui_node_count: '{{count}} nút',
    ui_earlier_steps: 'Bước trước đó: +{{count}}',
    ui_click_to_show: 'Nhấp để mở rộng',
    state_truncated: 'Đồ thị đã bị cắt bớt (giới hạn nút: {{count}}).',
    help_collapsed:
      'Các lượt đã hoàn tất sẽ mặc định thu gọn. Mở rộng một nút để kiểm tra các bước bên trong.',
    error_no_permission: 'Sơ đồ cần quyền đọc các phiên tác nhân.',
    error_no_task_permission: 'Sơ đồ cần quyền đọc công việc.',
    error_load_failed: 'Sơ đồ không thể mở nguồn. Hãy thử lại.',
    error_source_unavailable: 'Đối tượng nguồn không khả dụng.',
    aria_graph_region: 'Khung Sơ đồ tác nhân',
    aria_graph_canvas: 'Biểu đồ Sơ đồ tác nhân',
    aria_toggle_active: 'Bật/tắt bộ lọc nút đang hoạt động',
    aria_toggle_color: 'Chuyển chế độ tô màu nút',
    aria_zoom_in: 'Phóng to sơ đồ',
    aria_zoom_out: 'Thu nhỏ sơ đồ',
    aria_select_node: 'Kiểm tra nút {{label}}',
    aria_node_details: 'Chi tiết nút đã chọn',
    aria_open_source: 'Mở đối tượng nguồn',
    aria_settings_region: 'Cài đặt Sơ đồ tác nhân',
  },
  extAgentSessionInspector: {
    card_name: 'Trình kiểm tra',
    card_summary:
      'Thống kê và chẩn đoán phiên với cơ chế ẩn thông tin bí mật nghiêm ngặt.',
    card_description:
      'Hiển thị những gì Rox ghi nhận cho một phiên tác nhân: sự kiện nhóm theo lượt và bước, vị trí lỗi theo sự kiện và thống kê từng lượt về token, bộ nhớ đệm, độ trễ, thời gian mô hình và thời gian công cụ. Thông tin bí mật bị ẩn cả trên giao diện lẫn khi xuất. Phiên của người khác vẫn không thể truy cập.',
    help_overview:
      'Mở Trình kiểm tra cạnh bất kỳ phiên tác nhân nào bạn có quyền truy cập. Chuyển giữa Sự kiện và Thống kê, lọc theo loại sự kiện để khoanh vùng lỗi hoặc xuất tệp chẩn đoán JSON đã ẩn bí mật.',
    listing_task:
      'Chẩn đoán lỗi và kiểm tra thống kê token, độ trễ theo từng lượt cho một phiên tác nhân.',
    listing_example:
      'Lọc phiên 3 lượt theo "tool" để xác định lệnh gọi thất bại và kiểm tra nguồn gốc lượt và bước của nó.',
    listing_first_run: 'Mở Trình kiểm tra',
    cap_events_log:
      'Sự kiện nhóm theo lượt và bước kèm bộ lọc loại và định vị lỗi',
    cap_statistics:
      'Thống kê từng lượt: token, tỷ lệ trúng bộ nhớ đệm, độ trễ token đầu tiên, thời gian mô hình và công cụ',
    cap_redacted_export:
      'Ẩn bí mật nhiều lớp trên giao diện và bản xuất chẩn đoán JSON',
    keyword_inspector: 'trình kiểm tra',
    keyword_diagnostics: 'chẩn đoán',
    keyword_statistics: 'thống kê',
    panel_inspector: 'Trình kiểm tra',
    panel_settings: 'Trình kiểm tra',
    action_open_inspector: 'Mở trong Trình kiểm tra',
    action_export: 'Xuất chẩn đoán',
    action_locate_failure: 'Định vị lỗi',
    command_export_diagnostics: 'Xuất chẩn đoán phiên',
    tool_inspect_session_title: 'Kiểm tra chẩn đoán phiên',
    perm_sessions_read_reason:
      'Hiển thị sự kiện đã ẩn bí mật và thống kê cho các phiên bạn đã có quyền mở.',
    'setting_default-view_label': 'Thẻ mặc định',
    'setting_default-view_help':
      'Chọn mở Trình kiểm tra ở mục Sự kiện hay Thống kê.',
    'setting_extra-redaction-patterns_label': 'Mẫu ẩn dữ liệu bổ sung',
    'setting_extra-redaction-patterns_help':
      'Biểu thức chính quy áp dụng thêm bên cạnh quy tắc ẩn của hệ thống; không thể tắt quy tắc mặc định.',
    view_events: 'Sự kiện',
    view_statistics: 'Thống kê',
    filter_type: 'Lọc theo loại',
    filter_failures_only: 'Chỉ hiển thị lỗi',
    status_ok: 'Ổn',
    status_running: 'Đang chạy',
    status_failed: 'Thất bại',
    status_cancelled: 'Đã hủy',
    ui_turn_step: 'Lượt {{turn}} · Bước {{step}}',
    ui_ancestry: 'Lượt {{turn}} / Bước {{step}}',
    ui_open_session_first:
      'Mở một phiên tác nhân để kiểm tra sự kiện và thống kê của nó.',
    ui_no_events: 'Không có sự kiện khớp nào được ghi nhận cho phiên này.',
    col_turn: 'Lượt',
    col_steps: 'Bước',
    col_tokens: 'Token',
    col_cache: 'Bộ nhớ đệm',
    col_first_token: 'Token đầu',
    col_model_ms: 'Mô hình',
    col_tool_ms: 'Công cụ',
    col_errors: 'Lỗi',
    toast_export_ready:
      'Mở Trình kiểm tra trên một phiên để tải xuống tệp chẩn đoán JSON đã ẩn bí mật.',
    redacted: '[đã ẩn]',
    help_redaction:
      'Thông tin bí mật, tiêu đề (header), tham số công cụ thô và siêu dữ liệu đều bị ẩn trên giao diện và bản xuất.',
    error_no_access: 'Bạn không có quyền truy cập phiên này.',
    error_no_permission: 'Trình kiểm tra cần quyền đọc các phiên tác nhân.',
    aria_inspector_region: 'Khung Trình kiểm tra phiên',
    aria_settings_region: 'Cài đặt Trình kiểm tra phiên',
    aria_view_tabs: 'Chế độ xem Trình kiểm tra',
    aria_tab_events: 'Hiển thị sự kiện phiên',
    aria_tab_statistics: 'Hiển thị thống kê phiên',
    aria_locate_failure: 'Chuyển tới sự kiện lỗi đầu tiên',
    aria_export_diagnostics: 'Xuất tệp chẩn đoán JSON đã ẩn bí mật',
    aria_failures_only: 'Chỉ hiển thị các sự kiện thất bại',
    aria_select_event: 'Chọn sự kiện {{type}} tại lượt {{turn}} bước {{step}}',
    aria_event_detail: 'Chi tiết và nguồn gốc sự kiện đã chọn',
    aria_stats_table: 'Bảng thống kê phiên theo từng lượt',
  },
  extAgentTerminals: {
    card_name: 'Cửa sổ lệnh tác nhân',
    card_summary:
      'Theo dõi các cửa sổ lệnh của tác nhân và giành quyền điều khiển.',
    card_description:
      'Cung cấp cho tác nhân các cửa sổ lệnh duy trì trạng thái mở giữa các lệnh gọi công cụ và hiển thị dạng thẻ cạnh phiên. Bạn có thể theo dõi đầu ra, giành quyền điều khiển và dừng lệnh. Các hồ sơ khác không thấy luồng này.',
    help_passwords: 'Không bao giờ để tác nhân nhập mật khẩu. Hãy tự nhập lấy.',
    listing_first_run: 'Mở cửa sổ lệnh tác nhân',
    panel_terminals: 'Cửa sổ lệnh tác nhân',
    panel_settings: 'Cài đặt Cửa sổ lệnh tác nhân',
    action_take_over: 'Giành quyền điều khiển',
    action_stop: 'Dừng',
    adapter_terminal: 'Trình chuyển đổi thực thi PTY cửa sổ lệnh tác nhân',
    tool_open_title: 'Mở cửa sổ lệnh',
    tool_send_title: 'Gửi vào cửa sổ lệnh',
    tool_read_title: 'Đọc đầu ra cửa sổ lệnh',
    tool_signal_title: 'Gửi tín hiệu tới cửa sổ lệnh',
    tool_close_title: 'Đóng cửa sổ lệnh',
    tool_list_title: 'Liệt kê cửa sổ lệnh',
    perm_sessions_read_reason:
      'Liên kết cửa sổ lệnh với phiên đang hoạt động và hồ sơ chủ sở hữu.',
    perm_process_launch_reason: 'Khởi chạy shell trên máy của phiên.',
    'setting_max-agent-terminals_label': 'Số cửa sổ lệnh mở tối đa',
    'setting_max-read-bytes_label': 'Bộ đệm đọc tối đa (byte)',
    'setting_idle-silence-ms_label': 'Khoảng im lặng nhàn rỗi (ms)',
    'setting_timeout-ms_label': 'Thời gian chờ lệnh (ms)',
    setting_cols_label: 'Số cột cửa sổ lệnh',
    setting_rows_label: 'Số dòng cửa sổ lệnh',
    badge_agent_control: 'Tác nhân điều khiển',
    badge_user_control: 'Người dùng điều khiển',
    label_terminal_output: 'Đầu ra cửa sổ lệnh',
    state_no_terminals:
      'Không có cửa sổ lệnh nào đang hoạt động cho phiên này.',
    toast_stopped: 'Đã dừng cửa sổ lệnh.',
    error_taken_over:
      'Bạn đang điều khiển cửa sổ lệnh này. Tác nhân chỉ có thể đọc.',
    error_limit: 'Đã đạt giới hạn cửa sổ lệnh. Hãy đóng bớt trước.',
    error_not_found: 'Không tìm thấy cửa sổ lệnh.',
  },
  extAgentTraces: {
    card_name: 'Dấu vết tác nhân',
    card_summary:
      'Dòng thời gian lệnh gọi công cụ, thời gian chờ, lỗi và tác nhân phụ kèm ẩn thông tin bí mật.',
    card_description:
      'Xem tác nhân dành thời gian vào đâu trong mỗi lượt: gọi công cụ, chờ bạn phản hồi, lỗi và tác nhân phụ. Lọc các khoảng thời gian, xác định lệnh gọi chồng chéo lâu nhất, so sánh các lượt và xuất tệp OTLP JSON hoặc HTML đã ẩn dữ liệu nhạy cảm.',
    help_overview:
      'Mở khung Dấu vết trên bất kỳ phiên tác nhân hiển thị nào để kiểm tra tổng thời gian từng giai đoạn, tìm lệnh gọi chồng chéo chậm nhất và xuất dòng thời gian đã làm sạch bí mật.',
    listing_task:
      'Kiểm tra thời gian mỗi lượt tác nhân phân bổ qua công cụ, thời gian chờ, lỗi và tác nhân phụ.',
    listing_example:
      'Tìm lệnh gọi chậm nhất trong ba lệnh gọi công cụ chồng chéo và xuất bản chụp dấu vết đã ẩn bí mật.',
    listing_first_run: 'Mở Dấu vết tác nhân',
    cap_waterfall:
      'Biểu đồ thác nước theo lượt với phân tích giai đoạn và hợp nhất khoảng thời gian',
    cap_slowest_call: 'Tự động tô sáng lệnh gọi chồng chéo lâu nhất',
    cap_redacted_export:
      'Ẩn thông tin bí mật trong giao diện, bản xuất OTLP JSON và HTML',
    keyword_traces: 'dấu vết',
    keyword_waterfall: 'thác nước',
    keyword_otlp: 'otlp',
    panel_trace: 'Dấu vết',
    panel_overview: 'Dấu vết',
    panel_settings: 'Dấu vết tác nhân',
    action_trace_session: 'Theo dõi dấu vết phiên này',
    action_export_otlp: 'Xuất OTLP JSON',
    action_export_html: 'Xuất bản chụp HTML',
    command_open_traces: 'Mở Dấu vết tác nhân',
    tool_agent_traces_title: 'Kiểm tra dấu vết tác nhân',
    perm_sessions_read_reason:
      'Đọc bản chiếu nhật ký đã ẩn bí mật của các phiên bạn có thể mở để dựng dòng thời gian.',
    perm_network_connect_reason:
      'Tùy chọn: gửi dấu vết OTLP đã ẩn bí mật tới máy chủ thu thập do bạn cấu hình.',
    'setting_redaction-patterns_label': 'Mẫu ẩn dữ liệu bổ sung',
    'setting_redaction-patterns_help':
      'Các biểu thức chính quy phân tách bằng dấu phẩy hoặc xuống dòng, áp dụng bổ sung cùng quy tắc ẩn bí mật có sẵn.',
    'setting_export-includes-arguments_label':
      'Bao gồm tham số đã ẩn bí mật khi xuất',
    'setting_export-includes-arguments_help':
      'Mặc định tắt. Ngay cả khi bật, mọi thông tin bí mật phát hiện được đều bị thay bằng [redacted].',
    'setting_otlp-endpoint_label': 'Điểm cuối dấu vết OTLP/HTTP',
    'setting_otlp-endpoint_help':
      'URL máy chủ thu thập tùy chọn để tự động xuất lượt.',
    'setting_auto-export_label': 'Tự động xuất các lượt đã hoàn tất',
    'setting_auto-export_help':
      'Mặc định tắt. Yêu cầu quyền network.connect tùy chọn.',
    phase_waiting: 'Đang chờ bạn',
    phase_startup: 'Đang khởi động',
    phase_compaction: 'Đang nén ngữ cảnh',
    phase_tools: 'Công cụ',
    phase_subagents: 'Tác nhân phụ',
    phase_writing: 'Đang viết',
    phase_thinking: 'Đang suy luận',
    phase_model: 'Mô hình',
    filter_all: 'Tất cả',
    filter_tools: 'Công cụ',
    filter_subagents: 'Tác nhân phụ',
    filter_waits: 'Thời gian chờ',
    filter_errors: 'Lỗi',
    label_slowest: 'Lệnh gọi chậm nhất',
    ui_turn_label: 'Lượt #{{index}}',
    ui_compare_none: 'Không so sánh',
    ui_compare_heading: 'So sánh lượt',
    ui_filter_placeholder: 'Lọc khoảng dấu vết…',
    ui_open_session_first:
      'Mở một phiên tác nhân để kiểm tra dấu vết của phiên đó.',
    ui_no_turns: 'Chưa có lượt nào được ghi nhận cho phiên này.',
    ui_timing_unavailable:
      'Phát hiện lịch sử phát lại: thời lượng từng khoảng có thể chỉ mang tính ước lượng.',
    help_redaction:
      'Chế độ xem và bản xuất sẽ thay thế khóa, token và mật khẩu bằng [redacted].',
    error_no_permission: 'Dấu vết tác nhân cần quyền đọc các phiên tác nhân.',
    error_no_turn: 'Phiên này không có lượt đó.',
    error_export_blocked: 'Tự động xuất cần quyền network.connect tùy chọn.',
    error_collector_failed: 'Máy chủ thu thập OTLP không chấp nhận dấu vết.',
    aria_traces_region: 'Khung Dấu vết tác nhân',
    aria_overview_region: 'Tổng quan Dấu vết tác nhân',
    aria_settings_region: 'Cài đặt Dấu vết tác nhân',
    aria_select_turn: 'Chọn lượt',
    aria_compare_turn: 'Chọn lượt để so sánh',
    aria_filter_query: 'Lọc khoảng dấu vết theo văn bản',
    aria_filter_kind: 'Lọc khoảng dấu vết theo danh mục',
    aria_export_otlp: 'Xuất OTLP JSON đã ẩn bí mật',
    aria_export_html: 'Xuất bản chụp HTML đã ẩn bí mật',
  },
  extCatalogSources: {
    card_name: 'Nguồn danh mục',
    card_summary:
      'Nhập chỉ mục tiện ích mở rộng bên ngoài có chữ ký vào hàng đợi bản nháp của người kiểm duyệt.',
    card_description:
      'Thêm các nguồn chỉ mục tiện ích mở rộng của bên thứ ba có chữ ký cho người kiểm duyệt. Mọi mục đã xác minh đều chỉ được đưa vào dạng bản nháp để người kiểm duyệt xem xét — không có mục nào được tự động phát hành hoặc cài đặt trực tiếp. Khi tắt tiện ích mở rộng này, Rox Marketplace chính vẫn hoạt động bình thường.',
    help_overview:
      'Cấu hình từng URL nguồn cùng khóa công khai Ed25519 đã ghim. Chữ ký không hợp lệ hoặc bị thiếu sẽ bị từ chối trước khi tạo bất kỳ bản nháp nào.',
    listing_first_run: 'Mở hàng đợi bản nháp kiểm duyệt',
    panel_settings: 'Nguồn danh mục',
    panel_drafts: 'Bản nháp kiểm duyệt (bên ngoài)',
    command_import: 'Nhập chỉ mục có chữ ký vào bản nháp kiểm duyệt',
    tool_read_title: 'Liệt kê nguồn danh mục và bản nháp',
    perm_network_connect_reason:
      'Tải tệp chỉ mục có chữ ký và chữ ký Ed25519 tách rời của nó.',
    perm_profile_read_reason:
      'Đọc các nguồn danh mục bên ngoài đã cấu hình và các bản nháp đang chờ.',
    perm_profile_write_reason:
      'Lưu định nghĩa nguồn danh mục bên ngoài và các khóa công khai đã ghim.',
    perm_catalog_propose_reason:
      'Gửi các mục tiện ích bên ngoài đã xác minh dưới dạng bản nháp kiểm duyệt mà không xuất bản hoặc cài đặt.',
    setting_sources_label: 'Nguồn chỉ mục có chữ ký',
    setting_sources_help:
      'Danh sách URL chỉ mục HTTPS đi kèm khóa công khai Ed25519 đã ghim.',
    setting_max_bytes_label: 'Kích thước chỉ mục tối đa (byte)',
    setting_timeout_label: 'Thời gian chờ tải (ms)',
    ui_draft_badge: 'Bản nháp (cần kiểm duyệt)',
    ui_no_drafts: 'Chưa có bản nháp chỉ mục bên ngoài nào được đưa vào',
    ui_source_hash: 'Mã băm nội dung: {{hash}}',
    ui_import_requested:
      'Đã đưa bản nhập chỉ mục có chữ ký vào bản nháp kiểm duyệt',
    error_signature_invalid:
      'Chữ ký chỉ mục không khớp với khóa đã ghim. Không có dữ liệu nào được nhập.',
    error_signature_missing:
      'Chỉ mục không có chữ ký tách rời. Không có dữ liệu nào được nhập.',
    error_not_curator:
      'Chỉ người kiểm duyệt mới có thể nhập chỉ mục bên ngoài.',
    error_fetch_failed: 'Không thể tải chỉ mục.',
    error_too_large: 'Chỉ mục vượt quá kích thước tối đa cho phép.',
    diag_no_network:
      'Chưa cấp quyền mạng; tính năng nhập chỉ mục bên ngoài đang bị vô hiệu hóa.',
    diag_invalid_source_url:
      'Một hoặc nhiều URL nguồn đã cấu hình không phải là điểm cuối HTTPS hợp lệ.',
  },
  extChatStyling: {
    card_name: 'Kiểu dáng cuộc trò chuyện',
    card_summary:
      'Tùy biến kiểu tin nhắn, khung soạn thảo và chỉ báo hoạt động bằng token thiết kế Rox trên cả giao diện sáng và tối, dễ dàng hoàn nguyên.',
    card_description:
      'Cung cấp giao diện thay thế cho tin nhắn người dùng, khung soạn thảo, dòng lệnh gọi công cụ và chỉ báo hoạt động được xây dựng hoàn toàn trên token thiết kế ngữ nghĩa Rox. Hoạt động trên cả giao diện sáng và tối, giữ nguyên bản nháp và vị trí con trỏ khi bật/tắt, và khôi phục ngay giao diện mặc định khi tắt.',
    help_overview:
      'Hiệu ứng chuyển động tự động tắt khi hệ thống yêu cầu giảm chuyển động. Tắt tiện ích sẽ khôi phục hoàn toàn kiểu mặc định mà không để lại thuộc tính dư thừa.',
    listing_first_run: 'Xem trước Kiểu dáng cuộc trò chuyện',
    panel_style_preview: 'Xem trước Kiểu dáng cuộc trò chuyện',
    panel_settings: 'Kiểu dáng cuộc trò chuyện',
    command_toggle_styling: 'Bật/tắt kiểu dáng cuộc trò chuyện',
    'setting_user-bubbles_label': 'Bong bóng cho tin nhắn người dùng',
    setting_composer_label: 'Kiểu khung soạn thảo',
    setting_composer_default: 'Tiêu chuẩn',
    setting_composer_raised: 'Nổi khối',
    'setting_tool-rows_label': 'Dòng lệnh gọi công cụ',
    'setting_tool-rows_surface': 'Nền phủ đầy',
    'setting_tool-rows_outline': 'Viền nét',
    'setting_tool-rows_plain': 'Đơn giản',
    'setting_compact-work-rows_label': 'Dòng hoạt động thu gọn',
    'setting_work-indicator_label': 'Chỉ báo hoạt động',
    'setting_work-indicator_rox': 'Tiêu chuẩn',
    'setting_work-indicator_grid': 'Lưới',
    'setting_work-indicator_dots': 'Dấu chấm',
    'setting_label-shimmer_label': 'Hiệu ứng lấp lánh trên nhãn đang hoạt động',
    'setting_code-chips_label': 'Thẻ mã nội tuyến có viền',
    ui_preview_user_msg: 'Xem trước tin nhắn nháp',
    ui_preview_tool_row: 'Đang chạy kiểm tra trên không gian làm việc',
    error_variant_invalid:
      'Biến thể kiểu dáng không hợp lệ đã bị từ chối; giữ nguyên giao diện trò chuyện mặc định.',
    diag_variant_unmounted:
      'Kiểu dáng trò chuyện đang bật nhưng hiện chưa gắn với vùng gốc trò chuyện nào.',
  },
  extComputerControl: {
    card_name: 'Điều khiển máy tính',
    card_summary:
      'Cho phép tác nhân thao tác trong một cửa sổ bạn chọn trên macOS hoặc Windows.',
    card_description:
      'Tác nhân chỉ có thể nhìn thấy và thao tác trong đúng một cửa sổ bạn chọn. Mật khẩu, màn hình đăng nhập, hộp thoại cấp quyền và mọi cửa sổ khác đều nằm ngoài tầm truy cập. Thu hồi quyền sẽ dừng thao tác nhập ngay lập tức.',
    tool_act_title: 'Thao tác trên cửa sổ đã chọn',
    adapter_desktop_title: 'Trình chuyển đổi điều khiển cửa sổ máy tính',
    panel_settings: 'Điều khiển máy tính',
    perm_computer_control_reason:
      'Quan sát và gửi thao tác nhấp chuột hoặc gõ phím chỉ tới đúng một cửa sổ bạn chọn.',
    perm_sessions_read_reason:
      'Gắn quyền điều khiển cửa sổ vào phiên tác nhân đang hoạt động.',
    perm_process_launch_reason:
      'Khởi chạy trình hỗ trợ máy tính để bàn Rox có chữ ký trên macOS hoặc Windows.',
    setting_system_input_label:
      'Cho phép yêu cầu sử dụng chuột và bàn phím hệ thống',
    setting_lease_label: 'Quyền truy cập kết thúc sau (phút)',
    setting_max_hold_label: 'Thời gian giữ chuột tối đa (ms)',
    setting_protected_apps_label:
      'Ứng dụng bổ sung mà tác nhân không bao giờ được chạm vào (phân tách bằng dấu phẩy)',
    setting_screenshot_edge_label: 'Cạnh dài tối đa của ảnh chụp màn hình (px)',
    picker_title: 'Chọn cửa sổ cho tác nhân',
    picker_empty: 'Hiện không có cửa sổ nào có thể chia sẻ.',
    action_grant_window: 'Chia sẻ cửa sổ đã chọn',
    action_revoke: 'Thu hồi quyền truy cập',
    action_stop: 'Dừng điều khiển máy tính',
    status_ready: 'Sẵn sàng chọn cửa sổ',
    error_protected_surface: 'Cửa sổ này được bảo vệ và không thể điều khiển.',
    error_window_not_selected:
      'Tác nhân chỉ có thể làm việc trong cửa sổ bạn đã chọn.',
    error_secure_field_focused:
      'Thao tác nhập tạm dừng khi một trường mật khẩu đang được chọn.',
    error_lease_revoked: 'Quyền truy cập đã bị thu hồi. Hãy chọn lại cửa sổ.',
    error_lease_expired: 'Quyền truy cập đã hết hạn. Hãy chọn lại cửa sổ.',
    error_session_locked:
      'Màn hình đang khóa. Điều khiển máy tính đã tạm dừng.',
    error_helper_unavailable:
      'Trình hỗ trợ không chạy. Hãy mở cài đặt tiện ích mở rộng.',
    error_os_permission_missing:
      'Cấp quyền Trợ năng và Ghi màn hình cho trình hỗ trợ Rox trong cài đặt hệ thống.',
    error_unsupported_platform:
      'Điều khiển máy tính chỉ hoạt động trên máy tính macOS và Windows.',
    help_undo:
      'Các thao tác nhập đã gửi không thể hoàn tác. Hãy kiểm tra cửa sổ trước bước tiếp theo.',
  },
  extConnectionsManager: {
    card_name: 'Kết nối',
    card_summary: 'Quản lý trình kết nối và máy chủ MCP bên ngoài.',
    card_description:
      'Một trang duy nhất cho các ứng dụng đã kết nối và máy chủ MCP tùy chỉnh của bạn. Thêm máy chủ, kiểm tra kết nối, bật hoặc tắt và gỡ bỏ máy chủ. Máy chủ đang tắt sẽ không cung cấp công cụ nào cho tác nhân.',
    help_overview:
      'Tắt tiện ích mở rộng vẫn giữ lại các máy chủ MCP đã lưu trong Cài đặt. Gỡ bỏ máy chủ sẽ xóa quyền cấp OAuth của máy chủ đó.',
    listing_first_run: 'Thêm máy chủ MCP',
    page_connections_title: 'Kết nối',
    action_add: 'Thêm máy chủ MCP',
    action_test: 'Kiểm tra kết nối',
    action_enable: 'Bật',
    action_disable: 'Tắt',
    action_remove: 'Gỡ bỏ',
    tool_probe_title: 'Kiểm tra kết nối máy chủ MCP',
    tool_invoke_title: 'Gọi công cụ MCP được quản lý',
    perm_connections_manage_reason:
      'Liệt kê, thêm, bật, tắt, kiểm tra và gỡ bỏ máy chủ MCP của bạn.',
    perm_sessions_read_reason:
      'Làm mới trạng thái kết nối cho các phiên đang mở.',
    perm_network_connect_reason:
      'Kiểm tra các máy chủ đã lưu đáp ứng bộ lọc địa chỉ và danh sách cho phép của tổ chức.',
    setting_allowed_hosts_label: 'Máy chủ được phép',
    setting_allowed_hosts_help:
      'Các mẫu tên miền phân tách bằng dấu phẩy (ví dụ: mcp.example.com, *.example.com). Để trống để chỉ dùng bộ lọc địa chỉ của Rox.',
    setting_confirm_before_enable_label: 'Xác nhận trước khi bật máy chủ',
    form_name_label: 'Tên máy chủ',
    form_url_label: 'URL máy chủ',
    status_enabled: 'Đang bật',
    status_disabled: 'Đang tắt',
    test_ok: 'Đã kết nối. Công cụ: {{count}}',
    test_failed: 'Không thể kết nối: {{reason}}',
    ui_empty: 'Chưa thêm máy chủ MCP tùy chỉnh nào.',
    ui_server_added: 'Đã thêm máy chủ {{name}}.',
    error_host_not_allowed: 'Tổ chức của bạn không cho phép địa chỉ này.',
    error_name_taken: 'Đã có máy chủ dùng tên này.',
    error_conflict: 'Danh sách đã thay đổi. Hãy xem lại và thử lại.',
    error_invalid_draft:
      'Hãy kiểm tra lại tên máy chủ, URL và các tiêu đề (header).',
    confirm_enable:
      'Máy chủ này sẽ nhận yêu cầu từ các tác nhân của bạn. Bật máy chủ này?',
    diag_missing_permission:
      'Cấp quyền connections.manage để quản lý máy chủ MCP.',
  },
  extConnectorDingtalk: {
    card_name: 'Dữ liệu công việc DingTalk',
    card_summary: 'Đọc lịch trình DingTalk của bạn từ Rox thông qua dws.',
    card_description:
      'Kết nối tài khoản DingTalk mà dws đang dùng trên máy tính của bạn. Tác nhân đọc lịch trình mà tài khoản của bạn có thể xem. Từ chối ủy quyền sẽ dừng thao tác ngay: Rox không thử lại và không khởi tạo phiên đăng nhập mới. Rox không cài đặt dws.',
    tool_run_title: 'Đọc lịch trình DingTalk',
    adapter_cli_title: 'Trình chuyển đổi nhà cung cấp dws',
    setting_bin_dir_label: 'Thư mục chứa dws',
    setting_allow_changes_label: 'Cho phép thay đổi',
    setting_timeout_label: 'Giới hạn thời gian lệnh (ms)',
    help_admin:
      'Quản trị viên tổ chức của bạn phải cho phép truy cập CLI trong bảng điều khiển nhà phát triển DingTalk.',
    detail_connected_as: 'Đã đăng nhập với tên {{name}}, {{corp}}',
    account_title: 'Tài khoản DingTalk',
    status_connected: 'Đã kết nối',
    status_disconnected: 'Chưa kết nối',
    status_checking: 'Đang kiểm tra',
    status_unavailable: 'Không khả dụng',
    action_connect: 'Kết nối DingTalk',
    action_sign_out: 'Đăng xuất',
    action_retry: 'Thử lại',
    action_cancel: 'Hủy',
    action_open: 'Mở trang ủy quyền',
    sign_out_body:
      'Thao tác này cũng đăng xuất CLI trong cửa sổ dòng lệnh của bạn trên máy tính đó.',
    perm_launch: 'Chạy công cụ CLI của nhà cung cấp dws trên máy tính đã chọn.',
    perm_read: 'Đọc dữ liệu mà tài khoản của bạn có thể xem.',
    perm_write: 'Thay đổi dữ liệu sau khi bạn cho phép.',
    perm_connect: 'Đăng nhập và đăng xuất tài khoản.',
    help_shared:
      'CLI chỉ giữ một phiên đăng nhập trên mỗi máy tính. Rox và cửa sổ dòng lệnh của bạn dùng chung phiên này.',
    help_disable:
      'Tắt tiện ích mở rộng sẽ gỡ bỏ công cụ, hướng dẫn và mục tài khoản của nó. Tài liệu và phiên Rox của bạn vẫn được giữ nguyên.',
    error_cli_missing:
      'dws chưa được cài đặt trên máy tính này. Rox không cài đặt công cụ này. Hãy tự cài đặt hoặc chọn thư mục trong Cài đặt.',
    error_cli_not_executable:
      'Đã tìm thấy dws nhưng không thể chạy. Hãy kiểm tra quyền thực thi của tệp.',
    error_platform: 'DingTalk không được hỗ trợ trên nền tảng máy tính này.',
    error_no_runtime: 'Hãy chọn máy tính cho tiện ích mở rộng này trước.',
    error_signed_out:
      'DingTalk chưa được kết nối. Hãy kết nối trên trang tiện ích mở rộng.',
    error_unverified:
      'Không thể xác nhận phiên đăng nhập DingTalk. Hãy thử lại.',
    error_auth_denied:
      'Ủy quyền đã bị từ chối. Không có dữ liệu nào được ghi và không có phiên đăng nhập mới nào được bắt đầu.',
    error_change_not_allowed:
      'Thao tác này thay đổi dữ liệu. Tiện ích mở rộng này không được phép thực hiện thay đổi.',
    error_command_failed: 'Lệnh thất bại.',
    error_timeout: 'Lệnh không hoàn tất kịp thời gian.',
    error_output_too_large: 'Lệnh trả về dữ liệu lớn hơn 1 MiB.',
    error_revoked: 'Quyền truy cập đã bị thu hồi. Lệnh chưa được chạy.',
  },
  extConnectorFeishu: {
    card_name: 'Tài liệu Feishu / Lark',
    card_summary: 'Đọc và chỉnh sửa tài liệu Feishu từ Rox thông qua lark-cli.',
    card_description:
      'Kết nối tài khoản Feishu hoặc Lark mà lark-cli đang dùng trên máy tính của bạn. Tác nhân mở các tài liệu bạn có quyền truy cập và sau khi bạn cho phép thay đổi, có thể chỉnh sửa chúng. Rox không cài đặt lark-cli.',
    tool_run_title: 'Chạy thao tác tài liệu Feishu',
    adapter_cli_title: 'Trình chuyển đổi nhà cung cấp lark-cli',
    setting_bin_dir_label: 'Thư mục chứa lark-cli',
    setting_allow_changes_label: 'Cho phép thay đổi',
    setting_timeout_label: 'Giới hạn thời gian lệnh (ms)',
    settings_link_app: 'Liên kết ứng dụng',
    error_no_app:
      'Chưa có ứng dụng Feishu nào được liên kết trong lark-cli. Hãy liên kết ứng dụng trước.',
    confirm_replace_app:
      'Liên kết ứng dụng khác sẽ thay thế cấu hình lark-cli hiện tại cùng các phiên đăng nhập của nó.',
    account_title: 'Tài khoản Feishu',
    status_connected: 'Đã kết nối',
    status_disconnected: 'Chưa kết nối',
    status_checking: 'Đang kiểm tra',
    status_unavailable: 'Không khả dụng',
    action_connect: 'Kết nối Feishu',
    action_sign_out: 'Đăng xuất',
    action_retry: 'Thử lại',
    action_cancel: 'Hủy',
    action_open: 'Mở trang ủy quyền',
    sign_out_body:
      'Thao tác này cũng đăng xuất CLI trong cửa sổ dòng lệnh của bạn trên máy tính đó.',
    perm_launch:
      'Chạy công cụ CLI của nhà cung cấp lark-cli trên máy tính đã chọn.',
    perm_read: 'Đọc dữ liệu mà tài khoản của bạn có thể xem.',
    perm_write: 'Thay đổi dữ liệu sau khi bạn cho phép.',
    perm_connect: 'Đăng nhập và đăng xuất tài khoản.',
    help_shared:
      'CLI chỉ giữ một phiên đăng nhập trên mỗi máy tính. Rox và cửa sổ dòng lệnh của bạn dùng chung phiên này.',
    help_disable:
      'Tắt tiện ích mở rộng sẽ gỡ bỏ công cụ, hướng dẫn và mục tài khoản của nó. Tài liệu và phiên Rox của bạn vẫn được giữ nguyên.',
    error_cli_missing:
      'lark-cli chưa được cài đặt trên máy tính này. Rox không cài đặt công cụ này. Hãy tự cài đặt hoặc chọn thư mục trong Cài đặt.',
    error_cli_not_executable:
      'Đã tìm thấy lark-cli nhưng không thể chạy. Hãy kiểm tra quyền thực thi của tệp.',
    error_platform: 'Feishu không được hỗ trợ trên nền tảng máy tính này.',
    error_no_runtime: 'Hãy chọn máy tính cho tiện ích mở rộng này trước.',
    error_signed_out:
      'Feishu chưa được kết nối. Hãy kết nối trên trang tiện ích mở rộng.',
    error_unverified: 'Không thể xác nhận phiên đăng nhập Feishu. Hãy thử lại.',
    error_auth_denied:
      'Ủy quyền đã bị từ chối. Không có dữ liệu nào được ghi và không có phiên đăng nhập mới nào được bắt đầu.',
    error_change_not_allowed:
      'Thao tác này thay đổi dữ liệu. Tiện ích mở rộng này không được phép thực hiện thay đổi.',
    error_command_failed: 'Lệnh thất bại.',
    error_timeout: 'Lệnh không hoàn tất kịp thời gian.',
    error_output_too_large: 'Lệnh trả về dữ liệu lớn hơn 1 MiB.',
    error_revoked: 'Quyền truy cập đã bị thu hồi. Lệnh chưa được chạy.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary:
      'Xem lịch họp Tencent Meeting của bạn trong Rox thông qua tmeet.',
    card_description:
      'Kết nối tài khoản Tencent Meeting mà tmeet đang dùng trên máy tính của bạn. Tác nhân liệt kê các cuộc họp trong ngày theo múi giờ của bạn. Thay đổi cuộc họp cần sự cho phép riêng của bạn. Rox không cài đặt tmeet.',
    tool_run_title: 'Liệt kê hoặc cập nhật lịch Tencent Meeting',
    adapter_cli_title: 'Trình chuyển đổi nhà cung cấp tmeet',
    setting_bin_dir_label: 'Thư mục chứa tmeet',
    setting_allow_changes_label: 'Cho phép thay đổi',
    setting_timeout_label: 'Giới hạn thời gian lệnh (ms)',
    setting_time_zone_label: 'Múi giờ cho danh sách cuộc họp',
    detail_connected_as: 'Đã đăng nhập với tên {{name}}',
    help_tz: 'Thời gian được hiển thị theo múi giờ trong hồ sơ Rox của bạn.',
    account_title: 'Tài khoản Tencent Meeting',
    status_connected: 'Đã kết nối',
    status_disconnected: 'Chưa kết nối',
    status_checking: 'Đang kiểm tra',
    status_unavailable: 'Không khả dụng',
    action_connect: 'Kết nối Tencent Meeting',
    action_sign_out: 'Đăng xuất',
    action_retry: 'Thử lại',
    action_cancel: 'Hủy',
    action_open: 'Mở trang ủy quyền',
    sign_out_body:
      'Thao tác này cũng đăng xuất CLI trong cửa sổ dòng lệnh của bạn trên máy tính đó.',
    perm_launch:
      'Chạy công cụ CLI của nhà cung cấp tmeet trên máy tính đã chọn.',
    perm_read: 'Đọc dữ liệu mà tài khoản của bạn có thể xem.',
    perm_write: 'Thay đổi dữ liệu sau khi bạn cho phép.',
    perm_connect: 'Đăng nhập và đăng xuất tài khoản.',
    help_shared:
      'CLI chỉ giữ một phiên đăng nhập trên mỗi máy tính. Rox và cửa sổ dòng lệnh của bạn dùng chung phiên này.',
    help_disable:
      'Tắt tiện ích mở rộng sẽ gỡ bỏ công cụ, hướng dẫn và mục tài khoản của nó. Tài liệu và phiên Rox của bạn vẫn được giữ nguyên.',
    error_cli_missing:
      'tmeet chưa được cài đặt trên máy tính này. Rox không cài đặt công cụ này. Hãy tự cài đặt hoặc chọn thư mục trong Cài đặt.',
    error_cli_not_executable:
      'Đã tìm thấy tmeet nhưng không thể chạy. Hãy kiểm tra quyền thực thi của tệp.',
    error_platform:
      'Tencent Meeting không được hỗ trợ trên nền tảng máy tính này.',
    error_no_runtime: 'Hãy chọn máy tính cho tiện ích mở rộng này trước.',
    error_signed_out:
      'Tencent Meeting chưa được kết nối. Hãy kết nối trên trang tiện ích mở rộng.',
    error_unverified:
      'Không thể xác nhận phiên đăng nhập Tencent Meeting. Hãy thử lại.',
    error_auth_denied:
      'Ủy quyền đã bị từ chối. Không có dữ liệu nào được ghi và không có phiên đăng nhập mới nào được bắt đầu.',
    error_change_not_allowed:
      'Thao tác này thay đổi dữ liệu. Tiện ích mở rộng này không được phép thực hiện thay đổi.',
    error_command_failed: 'Lệnh thất bại.',
    error_timeout: 'Lệnh không hoàn tất kịp thời gian.',
    error_output_too_large: 'Lệnh trả về dữ liệu lớn hơn 1 MiB.',
    error_revoked: 'Quyền truy cập đã bị thu hồi. Lệnh chưa được chạy.',
  },
  extConnectorWecom: {
    card_name: 'Danh bạ WeCom',
    card_summary:
      'Tìm đồng nghiệp trong danh bạ WeCom từ Rox thông qua wecom-cli.',
    card_description:
      'Kết nối bot WeCom mà wecom-cli đang sử dụng trên máy tính của bạn. Tác nhân tìm kiếm danh bạ theo tên và hiển thị phòng ban, chức danh của người đó. Rox không cài đặt wecom-cli.',
    tool_run_title: 'Tìm trong danh bạ WeCom',
    adapter_cli_title: 'Trình chuyển đổi nhà cung cấp wecom-cli',
    setting_bin_dir_label: 'Thư mục chứa wecom-cli',
    setting_allow_changes_label: 'Cho phép thay đổi',
    setting_timeout_label: 'Giới hạn thời gian lệnh (ms)',
    help_no_revoke:
      'wecom-cli không thể thu hồi ủy quyền của chính nó. Ngắt kết nối sẽ chặn ngay lập tức mọi lệnh trong Rox. Phiên đăng nhập CLI trên máy tính vẫn còn cho đến khi bạn tự gỡ bỏ.',
    action_disconnect: 'Ngắt kết nối',
    action_change_bot: 'Đổi bot',
    account_title: 'Tài khoản WeCom',
    status_connected: 'Đã kết nối',
    status_disconnected: 'Chưa kết nối',
    status_checking: 'Đang kiểm tra',
    status_unavailable: 'Không khả dụng',
    action_connect: 'Kết nối WeCom',
    action_sign_out: 'Đăng xuất',
    action_retry: 'Thử lại',
    action_cancel: 'Hủy',
    action_open: 'Mở trang ủy quyền',
    sign_out_body:
      'Thao tác này cũng đăng xuất CLI trong cửa sổ dòng lệnh của bạn trên máy tính đó.',
    perm_launch:
      'Chạy công cụ CLI của nhà cung cấp wecom-cli trên máy tính đã chọn.',
    perm_read: 'Đọc dữ liệu mà tài khoản của bạn có thể xem.',
    perm_write: 'Thay đổi dữ liệu sau khi bạn cho phép.',
    perm_connect: 'Kết nối và ngắt kết nối tài khoản WeCom.',
    help_shared:
      'CLI chỉ giữ một phiên đăng nhập trên mỗi máy tính. Rox và cửa sổ dòng lệnh của bạn dùng chung phiên này.',
    help_disable:
      'Tắt tiện ích mở rộng sẽ gỡ bỏ công cụ, hướng dẫn và mục tài khoản của nó. Tài liệu và phiên Rox của bạn vẫn được giữ nguyên.',
    error_cli_missing:
      'wecom-cli chưa được cài đặt trên máy tính này. Rox không cài đặt công cụ này. Hãy tự cài đặt hoặc chọn thư mục trong Cài đặt.',
    error_cli_not_executable:
      'Đã tìm thấy wecom-cli nhưng không thể chạy. Hãy kiểm tra quyền thực thi của tệp.',
    error_platform: 'WeCom không được hỗ trợ trên nền tảng máy tính này.',
    error_no_runtime: 'Hãy chọn máy tính cho tiện ích mở rộng này trước.',
    error_signed_out:
      'WeCom chưa được kết nối. Hãy kết nối trên trang tiện ích mở rộng.',
    error_unverified: 'Không thể xác nhận phiên đăng nhập WeCom. Hãy thử lại.',
    error_auth_denied:
      'Ủy quyền đã bị từ chối. Không có dữ liệu nào được ghi và không có phiên đăng nhập mới nào được bắt đầu.',
    error_change_not_allowed:
      'Thao tác này thay đổi dữ liệu. Tiện ích mở rộng này không được phép thực hiện thay đổi.',
    error_command_failed: 'Lệnh thất bại.',
    error_timeout: 'Lệnh không hoàn tất kịp thời gian.',
    error_output_too_large: 'Lệnh trả về dữ liệu lớn hơn 1 MiB.',
    error_revoked: 'Quyền truy cập đã bị thu hồi. Lệnh chưa được chạy.',
  },
  extControlPackage: {
    card_name: 'Gói nghiệm thu kiểm soát',
    card_summary:
      'Gói chỉ dùng để kiểm thử gồm một lệnh, một khung bên và một trình xử lý sự kiện nhằm xác minh khả năng mở rộng của hệ thống.',
    card_description:
      'Kết nối qua Rox Extension SDK tiêu chuẩn mà không có bất kỳ ngoại lệ riêng nào phía máy chủ. Không nằm trong 50 bản chuyển thể danh mục tuyển chọn.',
    listing_task:
      'Xác minh việc đăng ký lệnh, khung bên, sự kiện, kiểm tra quyền và tháo gỡ sạch sẽ.',
    listing_example:
      'Chạy lệnh ping kiểm soát, kiểm tra khung bên, gửi một sự kiện hai lần rồi tắt gói.',
    listing_first_run: 'Chạy ping kiểm soát',
    cap_command: 'Đăng ký một thao tác trong bảng lệnh',
    cap_panel: 'Hiển thị một khung bên trên tài liệu và công việc',
    cap_event: 'Xử lý object.opened và notification.received một cách lũy đẳng',
    command_ping: 'Kiểm soát: chạy kiểm tra ping',
    command_ping_keyword: 'kiểm soát ping nghiệm thu',
    panel_title: 'Trạng thái gói kiểm soát',
    panel_no_target: 'Không có đối tượng đang hoạt động',
    panel_target_label: 'Đối tượng đích',
    panel_ping_count_label: 'Số lần ping hoàn tất',
    panel_last_marker_label: 'Dấu gần nhất',
    panel_event_count_label: 'Sự kiện duy nhất',
    panel_none: 'Không có',
    perm_tasks_read_reason:
      'Đọc danh sách công việc có giới hạn trong lệnh ping kiểm soát để chứng minh cơ chế thực thi quyền của hệ thống.',
    setting_marker_prefix_label: 'Tiền tố dấu',
    setting_marker_prefix_help:
      'Tiền tố được ghi vào dấu ping trong bộ nhớ của tiện ích mở rộng.',
    toast_ping_done: 'Ping kiểm soát {{marker}} ({{count}} công việc)',
    diag_not_active: 'Gói kiểm soát chưa được kích hoạt.',
    diag_permission_missing: 'Chưa cấp quyền tasks.read bắt buộc.',
  },
  extConversationGroups: {
    card_name: 'Nhóm cuộc trò chuyện',
    card_summary:
      'Sắp xếp và gom nhóm cuộc trò chuyện thành các mục thu gọn kèm thao tác hàng loạt theo đúng quyền.',
    card_description:
      'Tổ chức cuộc trò chuyện bằng thứ tự thủ công, chế độ sắp xếp và các mục có thể thu gọn. Chạy thao tác hàng loạt trên các cuộc trò chuyện đã chọn, đồng thời kiểm tra quyền từng mục và báo cáo kết quả từng phần. Thứ tự được lưu bền vững qua các lần khởi động lại theo từng hồ sơ.',
    help_overview:
      'Chuyển thứ tự sắp xếp sang Thủ công để kéo cuộc trò chuyện theo thứ tự tùy ý, hoặc chọn nhiều cuộc trò chuyện để thực hiện thao tác hàng loạt.',
    listing_first_run: 'Mở Nhóm cuộc trò chuyện',
    panel_groups: 'Nhóm cuộc trò chuyện',
    panel_settings: 'Nhóm cuộc trò chuyện',
    action_bulk: 'Thao tác hàng loạt cho cuộc trò chuyện',
    command_collapse_all: 'Thu gọn tất cả mục cuộc trò chuyện',
    perm_sessions_read_reason:
      'Liệt kê các cuộc trò chuyện bạn có thể mở để sắp xếp và gom nhóm.',
    perm_sessions_write_reason:
      'Lưu trữ, khôi phục hoặc đánh dấu các cuộc trò chuyện đã chọn nơi bạn có quyền.',
    perm_profile_read_reason:
      'Giới hạn thứ tự đã lưu, nhóm tùy chỉnh và trạng thái thu gọn trong hồ sơ đang hoạt động.',
    'setting_sort-mode_label': 'Thứ tự sắp xếp',
    'setting_sort-mode_manual': 'Thủ công',
    'setting_sort-mode_recent': 'Gần đây nhất',
    'setting_sort-mode_waiting': 'Chờ lâu nhất',
    'setting_sort-mode_created': 'Ngày tạo',
    'setting_group-by_label': 'Nhóm theo',
    'setting_group-by_none': 'Không nhóm',
    'setting_group-by_status': 'Trạng thái',
    'setting_group-by_type': 'Loại',
    'setting_group-by_custom': 'Nhóm tùy chỉnh',
    'setting_confirm-bulk_label': 'Hỏi trước khi chạy thao tác hàng loạt',
    ui_result_partial:
      '{{done}} hoàn tất, {{refused}} bị từ chối, {{unchanged}} không đổi',
    ui_ungrouped: 'Chưa phân nhóm',
    ui_empty: 'Không có cuộc trò chuyện nào trong mục này',
    error_no_permission: 'Bạn không thể sửa đổi cuộc trò chuyện này.',
    error_order_not_saved: 'Không thể lưu thứ tự cuộc trò chuyện.',
    diag_missing_sessions_read:
      'Nhóm cuộc trò chuyện cần quyền sessions.read để liệt kê cuộc trò chuyện.',
    diag_missing_sessions_write:
      'Thao tác hàng loạt không khả dụng vì quyền sessions.write đã bị thu hồi.',
  },
  extConversationTitles: {
    card_name: 'Tiêu đề theo diễn biến cuộc trò chuyện',
    card_summary:
      'Tự làm mới tiêu đề tự động khi chủ đề thay đổi trong khi vẫn giữ nguyên tiêu đề đặt thủ công.',
    card_description:
      'Khi chủ đề của cuộc trò chuyện thay đổi, tiêu đề tự động sẽ được cập nhật dựa trên các câu nhắc của bạn bằng model.call và sessions.rename. Tiêu đề vẫn phù hợp sẽ được giữ nguyên từng chữ, còn tiêu đề sửa thủ công không bao giờ bị ghi đè.',
    help_overview:
      'Tắt tiện ích mở rộng sẽ giữ nguyên mọi tiêu đề hiện có và để tính năng đặt tên theo tin nhắn đầu tiên mặc định hoạt động. Dùng "Giữ tiêu đề này" để khóa bất kỳ tiêu đề nào khỏi cập nhật tự động.',
    listing_first_run: 'Làm mới tiêu đề cuộc trò chuyện ngay',
    command_refresh_title: 'Làm mới tiêu đề ngay',
    keyword_title: 'tiêu đề',
    keyword_rename: 'đổi tên',
    action_pin_title: 'Giữ tiêu đề này',
    panel_settings: 'Tiêu đề theo diễn biến cuộc trò chuyện',
    perm_sessions_read_reason:
      'Đọc các tin nhắn câu nhắc của bạn để quyết định có nên cập nhật tiêu đề không.',
    perm_sessions_write_reason:
      'Đổi tên các cuộc trò chuyện có tiêu đề được tạo tự động.',
    perm_model_call_reason:
      'Hỏi một mô hình nhanh để tạo tiêu đề ngắn gọn khi chủ đề thay đổi.',
    'setting_target-words_label': 'Độ dài tiêu đề mục tiêu (từ)',
    'setting_target-words_help':
      'Số từ mục tiêu cho tiêu đề không dùng chữ CJK, từ 1 đến 20.',
    'setting_target-cjk-characters_label':
      'Độ dài tiêu đề mục tiêu (ký tự CJK)',
    'setting_target-cjk-characters_help':
      'Số ký tự mục tiêu cho tiêu đề chữ CJK, từ 2 đến 40.',
    'setting_max-input-bytes_label': 'Đầu vào câu nhắc tối đa (byte)',
    'setting_max-input-bytes_help':
      'Các cuộc trò chuyện vượt giới hạn byte JSON này sẽ được bỏ qua mà không cắt bớt.',
    'setting_max-output-tokens_label': 'Số token đầu ra tối đa',
    'setting_max-output-tokens_help':
      'Giới hạn token cho phản hồi của mô hình tạo tiêu đề, từ 8 đến 128.',
    'setting_timeout-ms_label': 'Thời gian chờ mô hình (ms)',
    'setting_timeout-ms_help':
      'Thời gian chờ tối đa cho một lần tạo tiêu đề, từ 1000 đến 60000 ms.',
    setting_scope_label: 'Nơi làm mới tiêu đề',
    setting_scope_help:
      'Chọn chỉ áp dụng cho trò chuyện AI cổ điển hoặc cả trò chuyện AI cổ điển và phiên tác nhân.',
    setting_scope_classic: 'Chỉ trò chuyện AI cổ điển',
    setting_scope_all: 'Trò chuyện AI cổ điển và phiên tác nhân',
    'setting_min-prompts-before-retitle_label':
      'Số câu nhắc tối thiểu trước khi tự làm mới',
    'setting_min-prompts-before-retitle_help':
      'Số câu nhắc người dùng cần có trước khi chạy kiểm tra thay đổi chủ đề tự động.',
    ui_pinned_badge: 'Tiêu đề đã ghim (thủ công)',
    ui_generated_badge: 'Tiêu đề tự động',
    ui_title_updated: 'Đã cập nhật tiêu đề thành "{{title}}"',
    ui_title_unchanged: 'Tiêu đề hiện tại vẫn phù hợp với chủ đề.',
    ui_title_pinned_toast: 'Đã khóa tiêu đề khỏi cập nhật tự động.',
    ui_diag_ok:
      'Tiêu đề theo diễn biến cuộc trò chuyện đang hoạt động bình thường.',
    error_title_pinned:
      'Tiêu đề này đã được chỉnh sửa thủ công và không bao giờ bị ghi đè tự động.',
    error_input_too_large:
      'Các câu nhắc vượt quá giới hạn byte. Tiêu đề được giữ nguyên.',
    error_not_admitted:
      'Tiêu đề tự động đang tạm dừng: đã đạt hạn mức sử dụng AI.',
    error_empty_title: 'Mô hình trả về tiêu đề trống hoặc không hợp lệ.',
    error_permission_denied:
      'Thiếu các quyền bắt buộc (sessions.read, sessions.write, model.call).',
    error_invalid_settings: 'Cài đặt tạo tiêu đề nằm ngoài phạm vi cho phép.',
  },
  extDeepseekChatImport: {
    card_name: 'Nhập trò chuyện DeepSeek',
    card_summary:
      'Tải lên tệp ZIP xuất từ DeepSeek vào không gian làm việc bạn chọn.',
    card_description:
      'Nhập các cuộc trò chuyện bạn đã xuất từ trang web DeepSeek. Mỗi cuộc trò chuyện trở thành một cuộc trò chuyện Rox với đầy đủ tiêu đề gốc, câu hỏi, lập luận, liên kết và câu trả lời. Nhập lại cùng một tệp lưu trữ sẽ không tạo bản trùng lặp.',
    help_overview:
      'Tắt tiện ích mở rộng vẫn giữ lại các cuộc trò chuyện đã nhập.',
    listing_first_run: 'Nhập trò chuyện DeepSeek',
    command_open_import: 'Nhập trò chuyện DeepSeek',
    panel_import_title: 'Nhập trò chuyện DeepSeek',
    page_settings_title: 'Nhập trò chuyện DeepSeek',
    tool_import_status_title: 'Trạng thái nhập DeepSeek',
    perm_files_read_reason: 'Đọc tệp lưu trữ ZIP xuất ra mà bạn chọn.',
    perm_documents_write_reason:
      'Tạo một cuộc trò chuyện cho mỗi hội thoại được nhập trong không gian làm việc bạn chọn.',
    setting_max_sessions_label: 'Số cuộc trò chuyện tối đa mỗi lần nhập',
    setting_max_upload_bytes_label: 'Kích thước tệp lưu trữ tối đa (byte)',
    setting_max_entry_bytes_label: 'Kích thước mục tối đa (byte)',
    setting_max_zip_entries_label: 'Số mục ZIP tối đa',
    setting_max_title_chars_label: 'Độ dài tiêu đề cuộc trò chuyện tối đa',
    dialog_file: 'Tệp xuất',
    dialog_target: 'Không gian làm việc',
    dialog_import: 'Nhập',
    dialog_progress: 'Đang nhập {{done}}/{{total}}',
    dialog_result:
      'Đã nhập {{imported}}. Đã tồn tại: {{existing}}. Bỏ qua: {{skipped}}.',
    error_too_large: 'Tệp lưu trữ vượt quá giới hạn kích thước.',
    error_unsafe_path:
      'Tệp lưu trữ chứa đường dẫn tệp nằm ngoài phạm vi lưu trữ. Không có gì được nhập.',
    error_unreadable_archive:
      'Tệp không phải là tệp lưu trữ ZIP có thể đọc được.',
    error_missing_manifest: 'Tệp lưu trữ không có manifest.json.',
    error_missing_index: 'Tệp lưu trữ không có chat_session_index.json.',
    error_unsupported_version: 'Phiên bản tệp xuất này không được hỗ trợ.',
    error_no_conversations: 'Tệp xuất không liệt kê cuộc trò chuyện nào.',
    error_target_not_found: 'Không gian làm việc đã chọn không còn tồn tại.',
    error_busy: 'Một tiến trình nhập khác đang chạy.',
    error_cancelled: 'Quá trình nhập đã bị hủy.',
  },
  extExternalTaskboard: {
    card_name: 'Bảng công việc bên ngoài',
    card_summary:
      'Xem các mục công việc từ GitHub, GitLab, Gitea, Linear và Jira của dự án dưới dạng danh sách và bảng kanban.',
    card_description:
      'Gắn một trình theo dõi bên ngoài vào dự án và xem các mục của nó theo bố cục danh sách hoặc bảng kanban với phân trang, bộ nhớ đệm và trạng thái đồng bộ. Khi đổi tài khoản kết nối, toàn bộ dữ liệu đệm cũ sẽ bị xóa ngay lập tức. Chỉ đọc trong phiên bản v0.1.',
    help_overview:
      'Phiên bản này chỉ đọc các mục bên ngoài mà không chỉnh sửa chúng. Đổi tài khoản sẽ xóa sạch dữ liệu đệm của tài khoản trước đó.',
    listing_first_run: 'Mở bảng công việc bên ngoài',
    panel_board: 'Công việc bên ngoài',
    panel_settings: 'Bảng công việc bên ngoài',
    action_link_source: 'Liên kết trình theo dõi bên ngoài',
    command_refresh: 'Làm mới bảng công việc bên ngoài',
    keyword_taskboard: 'bảng công việc',
    keyword_kanban: 'kanban',
    tool_list_title:
      'Liệt kê các mục trình theo dõi bên ngoài trong bộ nhớ đệm',
    adapter_source_title: 'Trình chuyển đổi HTTP trình theo dõi bên ngoài',
    perm_tasks_read_reason:
      'Đọc siêu dữ liệu công việc của dự án để liên kết trình theo dõi bên ngoài.',
    perm_sessions_read_reason:
      'Cung cấp các công việc bên ngoài trong bộ nhớ đệm cho các phiên tác nhân trong dự án.',
    perm_connections_use_reason:
      'Đọc các mục bên ngoài bằng kết nối trình theo dõi do người dùng chọn.',
    perm_network_connect_reason:
      'Gọi API chính thức của các máy chủ trình theo dõi được cấp phép (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Trình theo dõi',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'Kho lưu trữ GitHub (owner/repo)',
    'setting_gitlab-project_label': 'Dự án GitLab (host/group/project)',
    'setting_gitea-repo_label': 'Kho lưu trữ Gitea (host/owner/repo)',
    'setting_linear-team-key_label': 'Mã nhóm Linear',
    'setting_jira-base-url_label':
      'URL trang Jira (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Mã dự án Jira',
    'setting_default-layout_label': 'Bố cục mặc định',
    layout_list: 'Danh sách',
    layout_board: 'Bảng Kanban',
    'setting_cache-ttl-minutes_label': 'Thời gian lưu bộ nhớ đệm (phút)',
    'setting_max-pages-per-sync_label': 'Số trang tối đa mỗi lần đồng bộ',
    category_backlog: 'Tồn đọng',
    category_todo: 'Cần làm',
    category_in_progress: 'Đang thực hiện',
    category_in_review: 'Đang xem xét',
    category_done: 'Hoàn tất',
    status_idle: 'Nhàn rỗi',
    status_syncing: 'Đang đồng bộ trang {{page}}',
    status_ok: 'Đã đồng bộ ({{count}} mục, {{pages}} trang)',
    status_partial: 'Đã đồng bộ một phần ({{count}} mục)',
    status_stale: 'Đang hiển thị dữ liệu đệm (cũ)',
    status_error: 'Đồng bộ thất bại',
    error_AUTH_REQUIRED: 'Hãy kết nối lại tài khoản trình theo dõi.',
    error_HOST_NOT_GRANTED: 'Quyền truy cập vào máy chủ này chưa được cấp.',
    error_RATE_LIMITED:
      'Đã chạm giới hạn tần suất của trình theo dõi. Thử lại sau {{seconds}} giây.',
    error_PAGINATION_LOOP:
      'Trình theo dõi lặp lại con trỏ phân trang. Đã dừng tải.',
    error_JIRA_URL_INVALID:
      'URL Jira phải là một địa chỉ HTTPS trên atlassian.net.',
    error_permission_denied:
      'Tiện ích mở rộng không có quyền truy cập công việc.',
    ui_empty: 'Chưa có mục bên ngoài nào trong bộ nhớ đệm.',
  },
  extGitWorktrees: {
    card_name: 'Git worktree',
    card_summary: 'Tạo và chuyển đổi Git worktree ngay từ phiên.',
    card_description:
      'Yêu cầu làm việc trên một nhánh mới. Tác nhân sẽ tạo một Git worktree riêng, tiếp tục làm việc tại đó và có thể quay lại bản sao nguồn. Bản sao làm việc hiện tại của bạn vẫn giữ nguyên.',
    help_overview:
      'Tắt tiện ích mở rộng sẽ gỡ các công cụ. Các worktree và nhánh hiện có vẫn được giữ nguyên.',
    panel_settings: 'Cài đặt Git worktree',
    adapter_worktree: 'Trình chuyển đổi thực thi Git worktree dùng chung',
    tool_enter_title: 'Vào Git worktree',
    tool_exit_title: 'Thoát Git worktree',
    card_worktree_result: 'Trạng thái Git worktree',
    badge_worktree_created: 'Đã tạo worktree',
    badge_worktree_entered: 'Đã vào worktree',
    label_path: 'Đường dẫn',
    label_branch: 'Nhánh',
    label_base_commit: 'Commit gốc',
    perm_sessions_read_reason:
      'Đọc thư mục gốc kho lưu trữ của phiên và trạng thái worktree.',
    perm_sessions_write_reason:
      'Chuyển phiên này vào worktree và quay trở lại.',
    perm_process_launch_reason:
      'Chạy Git trên máy của bạn để tạo và liệt kê các worktree.',
    perm_files_write_reason:
      'Ghi bản sao làm việc mới vào thư mục .agents/worktrees trong kho lưu trữ.',
    setting_directory_label: 'Thư mục worktree trong kho lưu trữ',
    'setting_name-prefix_label': 'Tiền tố cho tên tự tạo',
    'setting_retain-on-archive_label':
      'Giữ lại worktree khi phiên được lưu trữ',
    'setting_timeout-ms_label': 'Thời gian chờ lệnh Git (ms)',
    'setting_max-output-bytes_label': 'Đầu ra Git tối đa (byte)',
    error_already_exists:
      'Đã tồn tại nhánh hoặc thư mục có tên này. Hãy chọn tên khác hoặc vào worktree hiện có.',
    error_not_found: 'Không có worktree nào mang tên này trong kho lưu trữ.',
    error_not_entered: 'Phiên này hiện không nằm trong worktree nào.',
    error_invalid_argument: 'Tên worktree hoặc bản ghi gốc không hợp lệ.',
    error_command_failed:
      'Git báo lỗi. Nhánh và thư mục đã tạo tới thời điểm này vẫn được giữ lại.',
    error_timeout:
      'Git không hoàn tất kịp thời gian. Hãy kiểm tra kho lưu trữ trước khi thử lại.',
    error_executor_unavailable:
      'Phiên này chưa kết nối với máy nào. Hãy ghép nối một máy trong Cài đặt để dùng worktree.',
  },
  extGithubAgent: {
    card_name: 'GitHub cho Tác nhân',
    card_summary:
      'Kết nối kho lưu trữ được phép, chọn issue hoặc pull request rồi chuyển ngữ cảnh cho tác nhân.',
    card_description:
      'Hiển thị các issue và pull request từ những kho lưu trữ bạn cho phép. Chọn một mục ngay trong khung soạn thảo hoặc đính kèm một đoạn diff đã chọn vào phiên tác nhân. Thu hồi kho lưu trữ sẽ xóa nó khỏi tìm kiếm và bộ nhớ đệm ngay lập tức.',
    help_overview:
      'Cho phép ít nhất một kho lưu trữ trong Cài đặt. Các issue và pull request trong bộ nhớ đệm sẽ đồng bộ mỗi 15 phút và chỉ nằm trong danh sách cho phép.',
    listing_first_run: 'Mở mục GitHub',
    panel_items: 'GitHub',
    panel_settings: 'GitHub cho Tác nhân',
    action_attach_selection: 'Đính kèm đoạn diff',
    command_pick_item: 'Chọn issue hoặc pull request GitHub',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Liệt kê issue và pull request GitHub',
    tool_get_item_title: 'Mở issue hoặc pull request GitHub',
    tool_send_diff_title: 'Gửi đoạn diff cho tác nhân',
    perm_sessions_read_reason:
      'Đọc phiên tác nhân đang hoạt động để liên kết issue và pull request.',
    perm_sessions_start_reason:
      'Bắt đầu một lượt chạy tác nhân với issue, pull request hoặc đoạn diff đã chọn.',
    perm_connections_use_reason:
      'Đọc issue và pull request thông qua tài khoản GitHub đã liên kết của bạn.',
    perm_network_connect_reason: 'Gọi GitHub REST API tại api.github.com.',
    'setting_allowed-repos_label': 'Kho lưu trữ được phép',
    'setting_allowed-repos_help':
      'Danh sách tường minh các mục owner/repo. Danh sách trống sẽ không đồng bộ gì.',
    'setting_sync-issues_label': 'Đồng bộ issue',
    'setting_sync-pull-requests_label': 'Đồng bộ pull request',
    'setting_max-diff-lines_label': 'Số dòng đoạn diff tối đa',
    'setting_max-diff-lines_help':
      'Số dòng tối đa trong một đoạn diff đính kèm (20 đến 500).',
    ui_empty_allowlist:
      'Chưa có kho lưu trữ nào được phép. Hãy thêm kho lưu trữ trong Cài đặt.',
    ui_empty_items:
      'Không có issue hoặc pull request nào trong bộ nhớ đệm cho các kho lưu trữ được phép.',
    ui_revoke_repo: 'Thu hồi kho lưu trữ',
    ui_send_to_agent: 'Gửi cho tác nhân',
    ui_refresh: 'Làm mới',
    ui_diff_attached:
      'Đã đính kèm {{file}}:{{start}}-{{end}} từ {{repo}}#{{number}}',
    error_github_not_linked:
      'Hãy kết nối tài khoản GitHub của bạn trong Cài đặt trước.',
    error_repository_not_allowed:
      'Kho lưu trữ này không có trong danh sách cho phép.',
    error_rate_limited:
      'Đã chạm giới hạn tần suất GitHub. Quá trình đồng bộ sẽ tự tiếp tục.',
    error_permission_denied:
      'Tiện ích mở rộng không có quyền thực hiện thao tác này.',
    diag_no_repos_allowed:
      'Chưa có kho lưu trữ nào được phép. Hãy thêm ít nhất một mục owner/repo.',
    diag_connection_missing:
      'Chưa cấp quyền kết nối GitHub hoặc quyền truy cập mạng.',
  },
  extGitlabMergeRequests: {
    card_name: 'Khung GitLab',
    card_summary: 'Các thay đổi và kiểm tra của merge request ngay cạnh phiên.',
    card_description:
      'Đặt một merge request GitLab ngay cạnh cuộc trò chuyện của bạn. Xem trạng thái, các tác vụ pipeline và bản diff ở nhánh hiện tại. Khởi chạy phiên trong một worktree riêng để tách biệt công việc.',
    help_readonly:
      'Phiên bản 1 chỉ hỗ trợ đọc. Hãy bình luận, phê duyệt và hợp nhất trực tiếp trên GitLab.',
    listing_first_run: 'Mở khung merge request GitLab',
    panel_gitlab_mr: 'Merge request GitLab',
    panel_settings: 'Cài đặt khung GitLab',
    action_open_mr: 'Mở merge request',
    action_start_worktree: 'Bắt đầu phiên trong worktree',
    action_connect_gitlab: 'Kết nối GitLab',
    perm_sessions_read_reason:
      'Tìm các liên kết merge request trong kết quả công cụ của phiên này.',
    perm_network_connect_reason:
      'Đọc merge request, bản diff và tác vụ pipeline từ các máy chủ GitLab bạn liệt kê.',
    perm_secrets_use_reason:
      'Dùng tham chiếu thông tin xác thực ẩn để đăng nhập GitLab. Token được lưu ở dạng mã hóa và không bao giờ lộ ra.',
    setting_hosts_label: 'Máy chủ GitLab',
    setting_hosts_help:
      'Thêm máy chủ tự vận hành theo tên miền, ví dụ gitlab.example.com.',
    'setting_timeout-ms_label': 'Thời gian chờ yêu cầu (ms)',
    'setting_max-output-bytes_label': 'Kích thước phản hồi tối đa (byte)',
    'setting_status-batch-size_label': 'Kích thước lô truy vấn trạng thái',
    'setting_max-concurrent-requests_label': 'Số yêu cầu đồng thời tối đa',
    label_ci_checks: 'Kiểm tra CI',
    label_changed_files: 'Tệp đã thay đổi',
    state_no_mr_linked:
      'Chưa có merge request GitLab nào được liên kết với phiên này.',
    error_unauthenticated:
      'GitLab đã từ chối đăng nhập cho {{host}}. Hãy kết nối lại GitLab.',
    error_unavailable: 'GitLab tại {{host}} không phản hồi.',
    error_worktree_unavailable:
      'Nhà cung cấp worktree hiện không khả dụng. Hãy bật Git worktrees hoặc thử lại.',
    error_not_found:
      'Merge request này không tồn tại hoặc tài khoản của bạn không xem được.',
    error_stale:
      'Merge request đã thay đổi. Hãy làm mới để tải bản cập nhật mới nhất.',
    error_too_large:
      'Bản diff này quá lớn để hiển thị tại đây. Hãy mở trong GitLab.',
    error_host_not_configured:
      '{{host}} không có trong danh sách máy chủ GitLab. Hãy thêm vào phần cài đặt tiện ích mở rộng.',
    error_host_conflict: '{{host}} hiện đã được tích hợp GitHub sử dụng.',
  },
  extImBots: {
    card_name: 'Bot Feishu/Lark và QQ',
    card_summary:
      'Kết nối bot nhắn tin với tác nhân Rox. Mỗi cuộc trò chuyện có phiên riêng.',
    card_description:
      'Tạo không giới hạn số lượng bot Feishu, Lark và QQ. Mỗi bot có tham chiếu bí mật ẩn riêng, quy tắc truy cập riêng và tác nhân riêng. Mỗi cuộc trò chuyện của từng bot có lịch sử tách biệt, và tin nhắn gửi lặp lại không bao giờ sinh ra câu trả lời thứ hai.',
    tool_im_reply_title: 'Gửi phản hồi bot',
    adapter_platform_title: 'Trình chuyển đổi nền tảng bot nhắn tin',
    perm_external_connect_reason:
      'Duy trì kết nối tới nền tảng nhắn tin cho từng bot.',
    perm_secret_store_reason:
      'Áp dụng bí mật của từng bot qua tham chiếu ẩn mà không đọc giá trị bí mật.',
    perm_sessions_read_reason:
      'Kiểm tra các phiên được gắn với từng cuộc trò chuyện bot.',
    perm_sessions_start_reason:
      'Để tác nhân đã chọn xử lý tin nhắn đến cho từng bot.',
    setting_dedup_hours_label: 'Thời gian lưu khử trùng lặp sự kiện (giờ)',
    setting_live_channels_label: 'Bật các kênh Feishu/Lark và QQ trực tiếp',
    page_title: 'Bot',
    action_add: 'Thêm bot',
    action_check: 'Kiểm tra thiết lập',
    action_remove: 'Gỡ bỏ bot',
    field_platform: 'Nền tảng',
    field_app_id: 'ID ứng dụng',
    field_secret: 'Khóa bí mật ứng dụng',
    field_access: 'Ai có thể trò chuyện với bot',
    field_access_owner: 'Chỉ mình tôi',
    field_access_everyone: 'Mọi người có thể liên hệ',
    field_agent: 'Tác nhân',
    state_running: 'Đã kết nối',
    state_stopped: 'Đã dừng',
    state_failed: 'Kết nối thất bại',
    state_simulator: 'Trình mô phỏng cục bộ',
    error_conflict: 'Đã tồn tại bot dùng ID ứng dụng này.',
    error_configuration: 'Cài đặt bot chưa đầy đủ.',
    error_unavailable: 'Nền tảng này không khả dụng.',
    error_live_disabled:
      'Các kênh trực tiếp đang tắt. Chỉ trình mô phỏng cục bộ hoạt động.',
    error_uncertain:
      'Câu trả lời có thể chưa được gửi đi. Hãy kiểm tra cuộc trò chuyện trước khi gửi lại.',
    error_permission: 'Tính năng gửi tin đang tắt cho bot này.',
    help_sessions:
      'Mỗi cuộc trò chuyện của từng bot có phiên riêng. Gửi /new trong cuộc trò chuyện để bắt đầu lại.',
  },
  extInteractiveAnswers: {
    card_name: 'Câu trả lời tương tác',
    card_summary:
      'Biểu đồ và câu hỏi có tùy chọn ngay trong phản hồi của tác nhân.',
    card_description:
      'Tác nhân trả lời bằng biểu đồ hoặc câu hỏi có tùy chọn, hiển thị trong giao diện đã được kiểm duyệt. Lựa chọn của bạn sẽ gửi về tác nhân một lần. Mọi thẻ đều có bản văn bản, kể cả khi tiện ích mở rộng này đang tắt.',
    help_text_version:
      'Mở bản văn bản bên dưới thẻ để đọc cùng nội dung mà không cần hiển thị thẻ.',
    tool_present_title: 'Hiển thị câu trả lời tương tác',
    perm_sessions_read_reason: 'Đọc phiên tác nhân chứa thẻ.',
    perm_sessions_write_reason: 'Gửi câu trả lời bạn chọn trở lại tác nhân.',
    'setting_allow-charts_label': 'Cho phép biểu đồ',
    'setting_allow-charts_help':
      'Khi tắt, tác nhân sẽ trả lời bằng văn bản và bảng thay vì biểu đồ.',
    'setting_allow-choices_label': 'Cho phép câu hỏi có tùy chọn',
    'setting_allow-choices_help':
      'Khi tắt, tác nhân sẽ hỏi bằng văn bản và bạn trả lời trong tin nhắn của mình.',
    error_invalid_input: 'Thẻ này bị từ chối: nội dung không hợp lệ.',
    error_policy_denied:
      'Loại thẻ này đang bị tắt trong cài đặt tiện ích mở rộng.',
    error_too_late: 'Tác nhân không còn chờ câu trả lời này nữa.',
    error_permission_revoked:
      'Không thể gửi câu trả lời: tiện ích mở rộng đã mất quyền ghi vào phiên.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'Tìm mục Linear theo mã và mở chúng dưới dạng thẻ.',
    card_description:
      'Sử dụng tài khoản Linear của bạn thông qua máy chủ MCP chính thức của Linear. Tìm một mục theo mã và nhận thẻ chứa tiêu đề, trạng thái và người phụ trách. Chỉ đọc trong phiên bản này.',
    help_overview:
      'Tắt tiện ích mở rộng vẫn giữ kết nối Linear của bạn. Để ngắt kết nối, vào Cài đặt → Tích hợp.',
    listing_first_run: 'Mở một mục Linear',
    tool_find_issue_title: 'Tìm mục Linear theo mã',
    page_settings_title: 'Linear',
    action_open_issue: 'Mở mục Linear',
    action_open_in_linear: 'Mở trong Linear',
    perm_connections_use_reason:
      'Gọi Linear thông qua kết nối MCP chính thức mà bạn đã ủy quyền.',
    perm_sessions_read_reason:
      'Xóa trạng thái mục trong bộ nhớ đệm khi phiên đóng hoặc làm mới.',
    perm_network_connect_reason:
      'Kết nối tới điểm cuối MCP của Linear tại mcp.linear.app.',
    setting_issue_card_fields_label: 'Các trường trên thẻ mục',
    setting_issue_card_fields_help:
      'Danh sách trường hiển thị phân tách bằng dấu phẩy: state, assignee, priority, labels.',
    field_state: 'Trạng thái',
    field_assignee: 'Người phụ trách',
    field_priority: 'Độ ưu tiên',
    status_connected: 'Đã kết nối',
    error_not_connected:
      'Linear chưa được kết nối. Hãy kết nối trong Cài đặt → Tích hợp.',
    error_consent_revoked:
      'Quyền truy cập Linear đã bị thu hồi đối với tiện ích mở rộng này.',
    error_issue_not_found: 'Tài khoản của bạn không thấy mục nào có mã này.',
    error_invalid_key: 'Nhập mã theo định dạng như ENG-123.',
    error_admin_approval_required:
      'Không gian làm việc Linear của bạn yêu cầu quản trị viên phê duyệt ứng dụng này.',
    error_upstream_unavailable: 'Máy chủ MCP của Linear hiện không khả dụng.',
  },
  extMachineFiles: {
    card_name: 'Tệp trên máy',
    card_summary:
      'Duyệt, tải lên và đổi tên tệp trong một thư mục bạn cấp quyền trên máy.',
    card_description:
      'Làm việc với tệp trên máy tính Rox hoặc máy đã ghép nối bên trong đúng một thư mục bạn cấp quyền. Tải tệp lên theo từng phần có thể tiếp tục, đổi tên, mở tệp và chuyển tệp cho tác nhân của phiên.',
    help_grant:
      'Chọn một thư mục. Tiện ích mở rộng không thể đọc hay thay đổi bất cứ thứ gì bên ngoài thư mục đó.',
    listing_first_run: 'Mở Tệp trên máy',
    panel_machine_files: 'Tệp trên máy',
    panel_session_files: 'Tệp của phiên',
    panel_settings: 'Cài đặt Tệp trên máy',
    action_open: 'Mở tệp',
    action_rename: 'Đổi tên',
    action_send_to_agent: 'Gửi cho tác nhân',
    action_upload: 'Tải lên',
    command_open: 'Mở Tệp trên máy',
    adapter_files: 'Trình chuyển đổi thực thi Tệp trên máy',
    perm_sessions_read_reason: 'Kiểm tra phiên nào sẽ nhận tệp đính kèm.',
    perm_sessions_write_reason:
      'Đính kèm tệp bạn chọn vào câu nhắc của phiên bạn có quyền chỉnh sửa.',
    perm_files_read_reason:
      'Liệt kê thư mục được cấp quyền và mở các tệp bạn chọn.',
    perm_files_write_reason:
      'Tải tệp lên, đổi tên mục và tạo thư mục trong thư mục được cấp quyền.',
    'setting_show-hidden_label': 'Hiển thị tệp ẩn',
    'setting_chunk-size-bytes_label': 'Kích thước mảnh tải lên',
    'setting_start-in-session-workspace_label':
      'Mở thẻ phiên trong không gian làm việc của phiên',
    state_empty_directory: 'Thư mục này trống.',
    toast_renamed: 'Đã đổi tên tệp.',
    toast_attached_to_agent: 'Đã đính kèm tệp vào phiên tác nhân.',
    error_path_escape: 'Đường dẫn này nằm ngoài thư mục được cấp quyền.',
    error_grant_revoked: 'Quyền truy cập thư mục này đã bị thu hồi.',
    error_name_exists: 'Đã tồn tại một mục mang tên này.',
    error_invalid_name: 'Tên này không được phép.',
    error_machine_offline: 'Máy đang ngoại tuyến.',
    error_permission_denied: 'Cần cấp quyền để thực hiện thao tác này.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary:
      'Đính kèm trang Notion và đọc các khối nội dung trong cuộc trò chuyện.',
    card_description:
      'Sử dụng tài khoản Notion của bạn thông qua máy chủ MCP chính thức của Notion. Đính kèm một trang rồi hỏi về các khối bên trong. Rox chỉ đọc những trang bạn đã đính kèm và không lưu trữ nội dung trang.',
    help_overview:
      'Để sao chép trang Notion thành tài liệu Rox, hãy dùng Nhập trong Cài đặt → Tích hợp.',
    listing_first_run: 'Đính kèm trang Notion',
    action_attach_page: 'Đính kèm trang Notion',
    action_open_in_notion: 'Mở trong Notion',
    action_remove: 'Gỡ bỏ',
    tool_read_block_title: 'Đọc khối Notion',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Các trang đã đính kèm',
    ui_no_attached_pages: 'Chưa đính kèm trang Notion nào.',
    perm_connections_use_reason:
      'Gọi Notion thông qua kết nối MCP chính thức mà bạn đã ủy quyền.',
    perm_sessions_read_reason: 'Xóa bộ đệm tham chiếu phiên khi phiên đóng.',
    perm_network_connect_reason:
      'Kết nối tới điểm cuối MCP của Notion tại mcp.notion.com.',
    setting_max_block_bytes_label: 'Kích thước khối tối đa (byte)',
    setting_max_block_bytes_help:
      'Giới hạn trên về lượng văn bản trả về cho mỗi lần đọc khối (từ 1024 đến 65536).',
    error_not_connected:
      'Notion chưa được kết nối. Hãy kết nối trong Cài đặt → Tích hợp.',
    error_consent_revoked:
      'Quyền truy cập Notion đã bị thu hồi đối với tiện ích mở rộng này.',
    error_page_not_found:
      'Không tìm thấy trang này hoặc trang chưa được chia sẻ với kết nối của bạn.',
    error_page_not_attached: 'Hãy đính kèm trang trước khi đọc.',
    error_block_too_large: 'Khối này lớn hơn giới hạn cho phép.',
    error_upstream_unavailable: 'Máy chủ MCP của Notion hiện không khả dụng.',
  },
  extOfficeReadonly: {
    card_name: 'Tài liệu Office (chỉ đọc)',
    card_summary:
      'Xem trước tệp DOCX, XLSX và PPTX mà không làm thay đổi tệp nguồn.',
    card_description:
      'Thêm trình xem chỉ đọc cho tài liệu Word (DOCX), Excel (XLSX) và PowerPoint (PPTX) với tính năng chỉnh sửa bị tắt và không tạo phiên đồng bộ. Tệp nguồn hoàn toàn không bị thay đổi. Trên nền tảng chưa hỗ trợ, hệ thống sẽ mở chế độ dự phòng PDF hoặc tải xuống.',
    help_overview:
      'Chế độ chỉ đọc không bao giờ ghi ngược vào tệp nguồn hay mở phiên chỉnh sửa cộng tác.',
    listing_first_run: 'Xem trước tệp Office cục bộ ở chế độ chỉ đọc',
    action_open: 'Mở chỉ đọc',
    panel_viewer: 'Trình xem Office chỉ đọc',
    command_open_file: 'Xem tệp Office từ máy tính này',
    panel_settings: 'Tài liệu Office',
    tool_inspect_title: 'Kiểm tra tệp Office ở chế độ chỉ đọc',
    perm_documents_read_reason:
      'Đọc dữ liệu của tài liệu Office bạn mở để xem trước.',
    perm_files_read_reason:
      'Đọc tệp Office cục bộ do người dùng chọn mà không nhập hay thay đổi tệp.',
    setting_default_open_label: 'Chế độ mở mặc định cho tệp Office',
    setting_fallback_label: 'Chế độ dự phòng trên nền tảng không hỗ trợ',
    open_ask: 'Hỏi mỗi lần',
    open_readonly: 'Xem trước chỉ đọc',
    open_editor: 'Trình chỉnh sửa Rox đầy đủ',
    fallback_pdf: 'Hiển thị bản dự phòng PDF',
    fallback_download: 'Cho phép tải tệp xuống',
    badge_readonly: 'Chỉ đọc',
    ui_fallback_banner: 'Đang hiển thị chế độ dự phòng ({{mode}}): {{reason}}',
    ui_source_hash: 'Mã SHA-256 nguồn: {{hash}}',
    ui_no_document:
      'Chọn tệp DOCX, XLSX hoặc PPTX để xem trước ở chế độ chỉ đọc.',
    error_unsupported_platform:
      'Nền tảng này không thể chạy trình xem Office gốc. Chế độ dự phòng đang hoạt động.',
    error_unsupported_format: 'Chỉ hỗ trợ các tệp DOCX, XLSX và PPTX.',
    error_render_failed:
      'Trình xem không thể hiển thị tài liệu này. Chế độ dự phòng đang hoạt động.',
    error_permission: 'Chưa cấp quyền đọc cho tệp này.',
    diag_no_read_permission: 'Chưa cấp cả quyền documents.read lẫn files.read.',
  },
  extProjectMemory: {
    card_name: 'Bộ nhớ Dự án',
    card_summary:
      'Lưu giữ tri thức dài hạn của dự án kèm nguồn gốc, chia sẻ cho mọi tác nhân trong dự án.',
    card_description:
      'Các tác nhân lưu thông tin sự kiện, quyết định và quy trình vào bộ nhớ của dự án hiện tại. Mỗi bản ghi đều giữ lại nguồn gốc và tác giả. Mọi tác nhân trong cùng dự án đều có thể truy xuất; các dự án khác không bao giờ nhìn thấy. Các bản ghi đã xóa sẽ bị loại khỏi mọi lần truy xuất về sau.',
    help_overview:
      'Yêu cầu tác nhân ghi nhớ một thông tin hoặc dùng Ghi nhớ vào dự án trên một tin nhắn. Bộ nhớ được cô lập nghiêm ngặt theo từng dự án.',
    listing_first_run: 'Mở bộ nhớ dự án',
    panel_memory: 'Bộ nhớ dự án',
    panel_settings: 'Bộ nhớ Dự án',
    action_remember: 'Ghi nhớ vào dự án',
    tool_search_title: 'Tìm trong bộ nhớ dự án',
    tool_add_title: 'Lưu vào bộ nhớ dự án',
    tool_get_title: 'Đọc bản ghi bộ nhớ dự án',
    tool_forget_title: 'Xóa bản ghi bộ nhớ dự án',
    perm_sessions_read_reason:
      'Xác định dự án của phiên hiện tại và đính kèm danh mục bộ nhớ dự án.',
    perm_documents_read_reason:
      'Đọc siêu dữ liệu dự án để hiển thị bộ nhớ bên trong dự án.',
    perm_messages_read_reason:
      'Lấy tham chiếu tin nhắn đã chọn làm nguồn gốc bản ghi.',
    'setting_inject-catalog_label':
      'Thêm tóm tắt bộ nhớ vào hướng dẫn tác nhân',
    'setting_catalog-max-chars_label':
      'Giới hạn kích thước tóm tắt danh mục (ký tự)',
    'setting_catalog-max-chars_help':
      'Số ký tự tối đa chèn vào hướng dẫn tác nhân (từ 500 đến 3900).',
    'setting_agents-may-write_label': 'Cho phép tác nhân lưu bản ghi',
    'setting_max-results_label': 'Giới hạn kết quả tìm kiếm mặc định',
    'setting_max-results_help':
      'Số bản ghi tối đa trả về cho mỗi lần tìm kiếm theo mặc định (từ 5 đến 100).',
    kind_fact: 'Sự kiện',
    kind_preference: 'Tùy chọn',
    kind_decision: 'Quyết định',
    kind_procedure: 'Quy trình',
    kind_episode: 'Tình huống',
    kind_reference: 'Tham chiếu',
    ui_empty: 'Chưa có bản ghi bộ nhớ dự án nào.',
    ui_open_project_first: 'Mở một dự án để xem bộ nhớ của dự án đó.',
    ui_delete_record: 'Xóa bản ghi',
    ui_source_label: 'Nguồn: {{source}}',
    error_project_context_required: 'Mở một dự án để sử dụng bộ nhớ dự án.',
    error_name_exists: 'Đã có bản ghi mang tên này trong dự án.',
    error_not_found_in_scope: 'Không tìm thấy bản ghi bộ nhớ trong dự án này.',
    error_secret_detected:
      'Nội dung trông giống thông tin bí mật. Không có gì được lưu.',
    error_unsafe_content:
      'Nội dung trông giống một lệnh chèn câu nhắc độc hại. Không có gì được lưu.',
    error_version_conflict:
      'Bản ghi đã thay đổi đồng thời. Hãy đọc lại rồi thử lại.',
    error_permission_denied:
      'Tiện ích mở rộng không có quyền thực hiện thao tác này.',
  },
  extProviderLimits: {
    card_name: 'Hạn mức nhà cung cấp',
    card_summary:
      'Hạn mức còn lại, nguồn dữ liệu và thời điểm đặt lại theo từng nhà cung cấp.',
    card_description:
      'Hiển thị song song hạn mức của từng nhà cung cấp đã kết nối trong một thanh gọn với tỷ lệ phần trăm còn lại, nguồn đọc và thời điểm đặt lại. Khi nhà cung cấp chưa có dữ liệu đọc, hệ thống hiển thị giá trị không rõ cùng thời điểm cập nhật gần nhất thay vì tự điền số 0.',
    help_overview:
      'Nhà cung cấp sẽ hiển thị Không rõ cho đến khi nhận được dữ liệu. Thông tin xác thực API chỉ được tham chiếu qua tham chiếu bí mật ẩn của hệ thống.',
    listing_first_run: 'Mở thanh hạn mức nhà cung cấp',
    panel_limits: 'Hạn mức nhà cung cấp',
    panel_settings: 'Hạn mức nhà cung cấp',
    command_refresh: 'Làm mới hạn mức nhà cung cấp',
    perm_connections_use_reason:
      'Liệt kê các nhà cung cấp đã kết nối và đọc bản chụp hạn mức của họ.',
    perm_network_connect_reason:
      'Đọc số dư tài khoản DeepSeek từ api.deepseek.com.',
    perm_secrets_use_reason:
      'Xác thực yêu cầu kiểm tra số dư bằng tham chiếu bí mật ẩn do hệ thống áp dụng. Tiện ích mở rộng không bao giờ thấy khóa bí mật.',
    setting_compact_window_label: 'Khung thời gian ở chế độ thu gọn',
    setting_warn_at_label: 'Ngưỡng cảnh báo (%)',
    setting_deepseek_ref_label: 'Tham chiếu bí mật DeepSeek',
    setting_deepseek_ref_help:
      'ID tham chiếu bí mật ẩn do Rox quản lý; khóa thô sẽ bị từ chối.',
    setting_deepseek_budget_label: 'Ngân sách nạp thêm DeepSeek (USD)',
    window_weekly: 'Hàng tuần',
    window_five_hour: '5 giờ',
    value_unknown: 'Không rõ',
    value_left: 'Còn {{percent}}%',
    value_resets: 'Đặt lại lúc {{time}}',
    value_last_update: 'Cập nhật lần cuối: {{time}}',
    value_never: 'chưa bao giờ',
    value_source: 'Nguồn: {{source}}',
    level_normal: 'Bình thường',
    level_warn: 'Cảnh báo',
    level_critical: 'Nguy cấp',
    level_unknown: 'Không rõ',
    error_key_rejected: 'Nhà cung cấp đã từ chối thông tin xác thực.',
    error_no_permission:
      'Chưa cấp quyền mạng hoặc quyền bí mật cho nhà cung cấp này.',
    error_unreachable:
      'Nhà cung cấp không phản hồi. Đang hiển thị số liệu gần nhất.',
    diag_no_permissions: 'Chưa cấp quyền đọc thông tin nhà cung cấp nào.',
    diag_raw_secret_rejected:
      'Tham chiếu đã cấu hình trông giống khóa API thô thay vì một tham chiếu bí mật ẩn.',
    ui_refresh_done: 'Đã làm mới hạn mức nhà cung cấp',
    ui_no_providers: 'Chưa cấu hình nhà cung cấp kết nối nào',
  },
  extRalphLoops: {
    card_name: 'Vòng lặp Ralph',
    card_summary: 'Một tác nhân phụ mới cho mỗi vòng lặp.',
    card_description:
      'Khởi tạo vòng lặp Ralph với một mục tiêu. Rox khởi chạy một tác nhân mới cho mỗi vòng, chỉ truyền mục tiêu và báo cáo giới hạn của vòng trước đó. Vòng lặp kết thúc khi hoàn tất, gặp trở ngại, chạm giới hạn vòng hoặc dừng sớm.',
    help_overview:
      'Trạng thái hoàn tất dựa trên báo cáo của tác nhân xử lý. Mỗi vòng chạy một phiên tác nhân độc lập và được tính vào ngân sách vòng tổng thể.',
    listing_task: 'Chạy các vòng lặp Ralph với tác nhân mới mỗi lượt',
    listing_example:
      'Chạy hai lượt tường minh với các phiên tác nhân phụ riêng biệt, áp dụng ngân sách chung và hỗ trợ dừng sớm.',
    listing_cap_fresh_agent:
      'Phiên tác nhân phụ độc lập hoàn toàn mới ở mỗi vòng',
    listing_cap_budget:
      'Giới hạn số vòng chung và báo cáo bàn giao có kiểm soát dung lượng',
    listing_cap_stop: 'Dừng sớm ngắt vòng đang chạy và ngăn các lượt tiếp theo',
    listing_first_run: 'Dừng vòng lặp Ralph đang chạy',
    kw_ralph: 'ralph',
    kw_loop: 'vòng lặp',
    kw_iteration: 'lượt lặp',
    kw_stop: 'dừng',
    tool_ralph_title: 'Chạy vòng lặp Ralph',
    tool_ralph_report_title: 'Gửi báo cáo vòng Ralph',
    command_stop_ralph: 'Dừng vòng lặp Ralph',
    panel_settings: 'Vòng lặp Ralph',
    perm_sessions_read_reason: 'Đọc thông tin phiên gọi và báo cáo các vòng.',
    perm_sessions_start_reason:
      'Khởi chạy một phiên tác nhân mới cho mỗi vòng trong giới hạn đã cấu hình.',
    perm_sessions_write_reason:
      'Dừng các phiên vòng đang chạy do vòng lặp này khởi tạo.',
    perm_agents_delegate_reason:
      'Ủy quyền các vòng lặp độc lập từ phiên hiện tại.',
    'setting_max-rounds_label': 'Giới hạn số vòng',
    'setting_max-rounds_help':
      'Số vòng mặc định và mức trần tối đa cho mỗi yêu cầu (1-256).',
    'setting_max-handoff-chars_label': 'Độ dài tối đa báo cáo bàn giao (ký tự)',
    'setting_max-handoff-chars_help':
      'Báo cáo có cấu trúc lớn nhất được truyền giữa hai vòng liên tiếp.',
    'setting_max-result-chars_label': 'Độ dài tối đa kết quả cuối cùng (ký tự)',
    'setting_max-result-chars_help':
      'Giới hạn trên cho kết quả Ralph đã tuần tự hóa cuối cùng.',
    'setting_agent-id_label': 'Tác nhân chạy vòng',
    'setting_agent-id_help': 'Để trống để dùng tác nhân của phiên gọi.',
    ui_status_running: 'Đang chạy (vòng {{rounds}})',
    ui_status_complete: 'Hoàn tất (vòng: {{rounds}})',
    ui_status_blocked: 'Bị chặn (vòng: {{rounds}})',
    'ui_status_budget-limited': 'Đã đạt giới hạn vòng: {{rounds}}',
    ui_status_aborted: 'Đã dừng ở vòng {{rounds}}',
    'ui_status_round-failed': 'Vòng {{rounds}} thất bại mà không có báo cáo',
    ui_agents_started: 'Phiên mới đã khởi chạy: {{count}}',
    ui_stop: 'Dừng',
    ui_stop_requested: 'Đã gửi yêu cầu dừng vòng lặp Ralph đang chạy.',
    ui_no_active_run: 'Không có vòng lặp Ralph nào đang chạy để dừng.',
    aria_ralph_card: 'Trạng thái chạy vòng lặp Ralph',
    aria_stop_ralph: 'Dừng vòng lặp Ralph này',
    aria_settings_page: 'Cài đặt Vòng lặp Ralph',
    diag_sessions_read_missing: 'Quyền sessions.read đã bị thu hồi.',
    diag_sessions_start_missing: 'Quyền sessions.start đã bị thu hồi.',
    diag_sessions_write_missing: 'Quyền sessions.write đã bị thu hồi.',
    diag_max_rounds_invalid: 'Giới hạn số vòng phải là số nguyên từ 1 đến 256.',
    error_round_failed: 'Vòng {{round}} kết thúc mà không có báo cáo.',
    error_invalid_result: 'Một vòng đã trả về báo cáo không khớp với lược đồ.',
    error_args_invalid:
      'Mục tiêu trống hoặc giới hạn vòng nằm ngoài khoảng 1..{{max}}.',
    error_aborted: 'Vòng lặp Ralph đã bị dừng.',
  },
  extReadAloud: {
    card_name: 'Đọc to',
    card_summary: 'Nghe từng phản hồi của trợ lý và dừng phát bất cứ lúc nào.',
    card_description:
      'Thêm các nút Đọc to và Dừng đọc cho các phản hồi đã hoàn tất của trợ lý. Chỉ phần văn bản hiển thị của đúng phản hồi được chọn mới gửi đến trình tổng hợp giọng nói — các tin nhắn xung quanh, khối mã, bảng, lệnh gọi công cụ, phần suy luận và trường ẩn không bao giờ được gửi đi.',
    help_overview:
      'Giọng đọc trên thiết bị giữ toàn bộ quá trình tổng hợp giọng nói ngay trên máy bạn. Giọng đọc đám mây Rox cần sự cho phép rõ ràng.',
    listing_first_run: 'Dừng phát đọc to hiện tại',
    action_read: 'Đọc to',
    action_stop: 'Dừng đọc',
    panel_settings: 'Đọc to',
    tool_plan_title: 'Lập kế hoạch đoạn giọng nói cho một tin nhắn',
    perm_messages_read_reason:
      'Đọc phần văn bản hiển thị của đúng phản hồi trợ lý bạn chọn.',
    perm_connections_use_reason:
      'Tổng hợp giọng nói bằng giọng đọc đám mây Rox khi được bật.',
    setting_synthesizer_label: 'Nguồn giọng nói',
    setting_voice_label: 'Giọng đọc',
    setting_segment_seconds_label: 'Độ dài đoạn mục tiêu (giây)',
    synth_device: 'Thiết bị này',
    synth_cloud: 'Đám mây Rox',
    error_permission:
      'Tính năng đọc đang tắt. Hãy cấp quyền truy cập phản hồi đã chọn.',
    error_unavailable: 'Không có giọng đọc nào khả dụng trên thiết bị này.',
    error_synthesis: 'Tổng hợp giọng nói thất bại. Nhấp lại để thử lại.',
    diag_missing_message_read:
      'Chưa cấp quyền messages.read; tính năng Đọc to không thể đọc phản hồi.',
    ui_stopped: 'Đã dừng đọc to',
    ui_started: 'Đang đọc to phản hồi',
  },
  extRussianGlossary: {
    card_name: 'Giải thích tiếng Nga',
    card_summary:
      'Bảng thuật ngữ tiếng Nga cục bộ cho lệnh và gợi ý của tiện ích mở rộng bên thứ ba kèm đối chiếu bản gốc và tiếng Nga.',
    card_description:
      'Hiển thị lời giải thích tiếng Nga cục bộ cạnh nguyên văn tiếng Anh cho mô tả, lệnh và gợi ý của tiện ích mở rộng bên thứ ba. Lệnh, cờ tham số, đường dẫn và tên sản phẩm được giữ nguyên. Tiếng Nga tích hợp của Rox không phụ thuộc vào tiện ích này và không bao giờ gửi nhật ký, trường dữ liệu, tin nhắn hay mã nguồn ra dịch vụ dịch nào.',
    help_overview:
      'Tiện ích mở rộng này không khai báo bất kỳ quyền mạng nào. Mọi tra cứu thuật ngữ đều diễn ra cục bộ trong hồ sơ của bạn.',
    listing_first_run: 'Mở Bảng thuật ngữ tiếng Nga',
    panel_glossary: 'Giải thích tiếng Nga',
    panel_settings: 'Giải thích tiếng Nga',
    command_lookup: 'Tra cứu giải thích tiếng Nga',
    tool_glossary_lookup_title: 'Tra cứu mục bảng thuật ngữ tiếng Nga',
    setting_enabled_label:
      'Hiển thị giải thích tiếng Nga trên thẻ tiện ích bên thứ ba',
    'setting_show-original-first_label':
      'Hiển thị nguyên văn trước lời giải thích tiếng Nga',
    setting_preserve_label: 'Tên bổ sung cần giữ nguyên',
    setting_preserve_help:
      'Mỗi dòng một định danh hoặc tên thương hiệu (tối đa 2.000 ký tự).',
    ui_original_label: 'Nguyên văn',
    ui_russian_label: 'Giải thích tiếng Nga',
    ui_no_translation: 'Chưa có giải thích tiếng Nga cục bộ',
    ui_privacy_note:
      'Chỉ bảng thuật ngữ cục bộ: không truy cập mạng; loại trừ nhật ký, trường biểu mẫu, tin nhắn và mã nguồn.',
    error_not_eligible:
      'Nguồn bị loại trừ: nhật ký, trường biểu mẫu, tin nhắn trò chuyện và mã nguồn không bao giờ được dịch.',
    error_fragment_lost:
      'Bản tiếng Nga đã làm mất lệnh hoặc tên được bảo vệ nên bị từ chối.',
    error_entry_too_long: 'Nội dung mục thuật ngữ được giới hạn ở 2.400 ký tự.',
    diag_disabled_by_setting:
      'Giải thích tiếng Nga đang tạm dừng trong cài đặt tiện ích mở rộng.',
  },
  extSessionCollab: {
    card_name: 'Phiên chia sẻ',
    card_summary:
      'Chia sẻ phiên tác nhân với quyền chỉ xem, ghi giới hạn và tạo bản sao.',
    card_description:
      'Chia sẻ phiên tác nhân với đồng đội ở chế độ chỉ xem hoặc ghi giới hạn, đồng thời kiểm soát riêng xem họ có được tạo bản sao của riêng mình không. Thu hồi quyền truy cập sẽ đóng luồng của họ và chặn truy cập lại ngay lập tức.',
    help_overview:
      'Mở "Cộng tác" trên phiên do bạn sở hữu để quản lý mức quyền xem, quyền tạo bản sao và lịch sử kiểm tra. Tắt tiện ích mở rộng sẽ gỡ các điều khiển cộng tác nhưng vẫn giữ nguyên chia sẻ cơ bản và các bản sao hiện có.',
    listing_first_run: 'Tạo bản sao của tôi từ phiên chia sẻ',
    action_collaborate: 'Cộng tác',
    panel_collab: 'Cộng tác phiên',
    panel_settings: 'Phiên chia sẻ',
    command_fork_session: 'Tạo bản sao của tôi (Tách nhánh phiên)',
    keyword_fork: 'tách nhánh',
    keyword_share: 'chia sẻ',
    tool_collab_status_title: 'Kiểm tra trạng thái cộng tác',
    perm_sessions_read_reason:
      'Đọc phiên và liệt kê những người có quyền truy cập.',
    perm_sessions_write_reason:
      'Cập nhật mức chia sẻ, thu hồi quyền truy cập hoặc gửi câu nhắc ở chế độ ghi giới hạn.',
    perm_sessions_start_reason:
      'Tạo bản sao của riêng bạn từ phiên chia sẻ khi tính năng tách nhánh được phép.',
    'setting_default-tier_label': 'Mức truy cập mặc định',
    'setting_default-tier_help':
      'Mức quyền truy cập ban đầu khi chia sẻ một phiên.',
    'setting_allow-fork-by-default_label': 'Mặc định cho phép tạo bản sao',
    'setting_allow-fork-by-default_help':
      'Cho phép hay không việc các lượt chia sẻ mới cho đồng đội tách nhánh từ lịch sử đã hoàn tất.',
    'setting_share-ttl-hours_label': 'Thời hạn chia sẻ mặc định (giờ)',
    'setting_share-ttl-hours_help':
      'Số giờ trước khi lượt chia sẻ tự động hết hạn (0 là không hết hạn, tối đa 720).',
    'setting_max-active-shares_label':
      'Số lượt chia sẻ hoạt động tối đa mỗi phiên',
    'setting_max-active-shares_help':
      'Giới hạn trên về số người cộng tác đang hoạt động cho mỗi phiên, từ 1 đến 100.',
    tier_view: 'Chỉ xem',
    tier_write: 'Ghi giới hạn',
    switch_fork: 'Cho phép tạo bản sao',
    action_grant: 'Chia sẻ quyền truy cập',
    action_fork: 'Tạo bản sao của tôi',
    action_revoke: 'Thu hồi quyền truy cập',
    ui_user_placeholder: 'ID người dùng cộng tác…',
    ui_user_aria: 'ID người dùng cộng tác',
    ui_shares_heading: 'Người cộng tác đang hoạt động',
    ui_no_shares: 'Chưa có lượt chia sẻ nào đang hoạt động cho phiên này.',
    ui_audit_heading: 'Nhật ký kiểm tra truy cập',
    ui_no_audit: 'Chưa ghi nhận sự kiện kiểm tra nào.',
    ui_open_session_first: 'Mở một phiên tác nhân để quản lý cộng tác.',
    ui_fork_allowed_badge: 'Cho phép tạo bản sao',
    ui_fork_blocked_badge: 'Tắt tạo bản sao',
    ui_diag_ok: 'Phiên chia sẻ đang hoạt động bình thường.',
    error_write_refused: 'Lượt chia sẻ này chỉ có quyền xem.',
    error_fork_refused: 'Chủ sở hữu không cho phép tạo bản sao.',
    error_revoked: 'Quyền truy cập vào phiên này đã bị thu hồi.',
    error_expired: 'Lượt chia sẻ này đã hết hạn.',
    error_permission_denied: 'Thiếu các quyền phiên cần thiết để cộng tác.',
    error_invalid_settings: 'Cài đặt cộng tác nằm ngoài phạm vi cho phép.',
  },
  extSessionEnvironment: {
    card_name: 'Môi trường phiên',
    card_summary:
      'Chạy các lệnh gọi công cụ của phiên trên máy chủ SSH được phép tại thư mục đã chọn.',
    card_description:
      'Thêm bộ chọn máy chủ SSH và thư mục làm việc vào phiên tác nhân. Tên bí danh máy chủ phải nằm rõ trong danh sách cho phép và khóa SSH của chúng phải được ghim. Khi mất kết nối, lệnh gọi công cụ sẽ dừng gọn gàng và không bao giờ tự chuyển sang chạy cục bộ.',
    help_overview:
      'Thêm tên bí danh máy chủ SSH và dấu vân tay SHA256 trong Cài đặt. Nếu kết nối SSH bị ngắt, phiên vẫn gắn chặt với máy chủ đó và từ chối thực thi cho đến khi kết nối lại hoặc bạn gỡ bỏ.',
    listing_first_run: 'Kiểm tra khung môi trường phiên',
    adapter_ssh_env: 'Trình thực thi môi trường phiên SSH',
    action_choose_env: 'Chọn môi trường SSH',
    panel_environment: 'Môi trường phiên',
    panel_settings: 'Máy chủ SSH',
    perm_sessions_read_reason:
      'Đọc phiên tác nhân đang hoạt động và lựa chọn môi trường của nó.',
    perm_sessions_write_reason:
      'Ghi nhận máy chủ SSH và thư mục đã chọn cho phiên.',
    perm_process_launch_reason:
      'Gọi ứng dụng khách OpenSSH cục bộ trên máy tính để bàn đã ghép nối.',
    perm_network_connect_reason:
      'Chỉ mở kết nối SSH tới các máy chủ nằm trong danh sách cho phép.',
    perm_files_read_reason:
      'Đọc tên bí danh máy chủ từ tệp cấu hình SSH của bạn khi được yêu cầu.',
    setting_hosts_label: 'Tên bí danh máy chủ SSH được phép',
    setting_hosts_help:
      'Các bí danh SSH được phép chọn, phân tách bằng dấu phẩy. Để trống nghĩa là không cho phép máy chủ nào.',
    setting_host_keys_label: 'Khóa máy chủ SSH đã ghim',
    setting_host_keys_help:
      'Các mục dạng host=SHA256:... phân tách bằng dấu chấm phẩy.',
    setting_connect_timeout_label: 'Thời gian chờ kết nối (ms)',
    label_local_machine: 'Máy cục bộ',
    ui_host: 'Máy chủ: {{host}}',
    ui_cwd: 'Thư mục: {{cwd}}',
    ui_status_connected: 'Đã kết nối',
    ui_status_disconnected: 'Mất kết nối (không tự chạy cục bộ)',
    ui_status_revoked: 'Đã thu hồi phiên cấp phép',
    error_unreachable:
      'Không thể kết nối tới {{host}}. Không có lệnh nào được chạy cục bộ.',
    error_host_key:
      'Khóa SSH của {{host}} chưa được biết hoặc đã thay đổi. Hãy xác minh dấu vân tay trước.',
    error_not_directory: '{{host}} không có thư mục này.',
    error_unknown_host: 'Máy chủ {{host}} không có trong danh sách cho phép.',
    diag_no_hosts: 'Chưa có máy chủ SSH nào trong danh sách cho phép.',
    diag_missing_ssh_perms:
      'Chưa cấp quyền thực thi SSH (process.launch / network.connect).',
    ui_selected_toast: 'Đã cập nhật môi trường phiên',
  },
  extSessionHandoff: {
    card_name: 'Bàn giao phiên',
    card_summary:
      'Chuyển một phần đã chọn của phiên sang tác nhân hoặc máy khác, kèm liên kết về bản gốc.',
    card_description:
      'Tiếp tục công việc trong một phiên mới trên nhà cung cấp hoặc máy khác. Chọn khoảng lượt, xem lại những gì được đưa vào và loại trừ rồi xác nhận. Thực hiện lại không tạo bản trùng lặp, còn thông tin xác thực và tệp không có quyền luôn bị loại trừ.',
    help_overview:
      'Bản xem trước hiển thị mọi thông tin xác thực bị loại trừ và tệp đính kèm không truy cập được trước khi bạn xác nhận chuyển giao.',
    listing_first_run: 'Bắt đầu bàn giao phiên',
    panel_handoff: 'Bàn giao',
    panel_settings: 'Bàn giao phiên',
    action_handoff_up_to_here: 'Bàn giao đến đây',
    command_start_handoff: 'Bàn giao khoảng phiên',
    keyword_handoff: 'bàn giao',
    keyword_transfer: 'chuyển giao',
    tool_preview_title: 'Xem trước bàn giao phiên',
    tool_start_title: 'Bắt đầu bàn giao phiên đã xác nhận',
    perm_sessions_read_reason:
      'Đọc khoảng lượt đã chọn của phiên nguồn để tạo tài liệu bàn giao.',
    perm_sessions_start_reason:
      'Mở phiên tiếp nhận trên tác nhân hoặc máy đã chọn.',
    perm_files_read_reason:
      'Đính kèm các tệp trong khoảng đã chọn mà bạn có quyền mở.',
    'setting_default-target-agent_label': 'Tác nhân đích mặc định',
    'setting_include-tool-output_label':
      'Bao gồm đầu ra công cụ trong tài liệu bàn giao',
    'setting_max-document-chars_label':
      'Kích thước tài liệu bàn giao tối đa (ký tự)',
    'setting_require-explicit-confirmation_label':
      'Yêu cầu xác nhận rõ ràng trước khi tạo phiên đích',
    preview_title: 'Xem lại nội dung bàn giao',
    preview_excluded: 'Đã loại trừ',
    preview_confirm: 'Xác nhận bàn giao',
    status_created: 'Đã bàn giao',
    status_picked_up: 'Đã tiếp nhận',
    status_failed: 'Chưa được tiếp nhận',
    card_from: 'Tiếp tục từ {{session}}',
    card_to: 'Tiếp tục trong {{session}}',
    excluded_credential: 'Trông giống thông tin xác thực',
    excluded_no_access: 'Không có quyền truy cập tệp này',
    excluded_too_large: 'Đã cắt bớt để vừa giới hạn kích thước tài liệu',
    error_confirmation_required:
      'Cần sự xác nhận rõ ràng của người dùng trước khi bàn giao.',
    error_permission_denied:
      'Tiện ích mở rộng không có quyền thực hiện bàn giao này.',
  },
  extSessionResume: {
    card_name: 'Khôi phục phiên',
    card_summary: 'Tiếp tục lượt xử lý bị gián đoạn do khởi động lại.',
    card_description:
      'Khi quá trình khởi động lại làm gián đoạn tác nhân giữa chừng, Rox sẽ tự động tiếp tục lượt đó một lần. Nếu cùng lượt đó lỗi lần thứ hai, Rox sẽ yêu cầu xác nhận thủ công rõ ràng để tránh vòng lặp vô hạn.',
    help_overview:
      'Tự động tiếp tục chạy tối đa một lần cho mỗi chuỗi gián đoạn. Sau lần lỗi thứ hai, bạn chọn phiên nào cần tiếp tục hoặc bỏ qua.',
    listing_task: 'Khôi phục các lượt bị gián đoạn sau khi khởi động lại',
    listing_example:
      'Tự động tiếp tục một lượt bị gián đoạn một lần và hỏi xác nhận sau lần lỗi thứ hai.',
    listing_cap_auto_once:
      'Tự động khôi phục lũy đẳng một lần sau khi khởi động lại',
    listing_cap_no_loop:
      'Lần lỗi thứ hai yêu cầu xác nhận thủ công rõ ràng (không lặp vô hạn)',
    listing_cap_recovery_card:
      'Thẻ khôi phục để tiếp tục các phiên đã chọn hoặc bỏ qua chúng',
    listing_first_run: 'Tiếp tục các phiên bị gián đoạn',
    kw_resume: 'tiếp tục',
    kw_recovery: 'khôi phục',
    kw_restart: 'khởi động lại',
    tool_resume_status_title: 'Trạng thái khôi phục phiên',
    panel_recovery: 'Phiên bị gián đoạn',
    panel_settings: 'Khôi phục phiên',
    command_continue_interrupted: 'Tiếp tục các phiên bị gián đoạn',
    perm_sessions_read_reason:
      'Tìm các phiên có lượt gần nhất bị gián đoạn do khởi động lại.',
    perm_sessions_write_reason:
      'Gửi một câu nhắc tiếp nối để khôi phục phiên bị gián đoạn.',
    setting_policy_label: 'Sau khi khởi động lại',
    setting_policy_help:
      'Hành động khi lượt của phiên bị gián đoạn lần đầu tiên.',
    setting_policy_resume: 'Tự động tiếp tục một lần',
    setting_policy_ask: 'Hỏi tôi trước khi tiếp tục',
    setting_policy_off: 'Không làm gì',
    'setting_repeat-policy_label': 'Sau lần lỗi thứ hai',
    'setting_repeat-policy_help':
      'Hành động nếu lượt vừa khôi phục lại tiếp tục bị gián đoạn.',
    'setting_repeat-policy_ask': 'Yêu cầu xác nhận rõ ràng',
    'setting_repeat-policy_off': 'Dừng và xóa dấu',
    setting_concurrency_label: 'Số phiên khôi phục đồng thời',
    setting_concurrency_help:
      'Số phiên bị gián đoạn tối đa được tiếp tục cùng lúc (1-4).',
    'setting_selection-limit_label': 'Giới hạn chọn riêng lẻ',
    'setting_selection-limit_help':
      'Số phiên tối đa liệt kê riêng lẻ trong thẻ khôi phục (1-50).',
    ui_card_title: 'Tiếp tục các phiên bị gián đoạn?',
    ui_card_continue: 'Tiếp tục mục đã chọn',
    ui_card_dismiss: 'Không tiếp tục',
    ui_no_interrupted: 'Không có phiên bị gián đoạn nào đang chờ khôi phục.',
    ui_resume_confirmed:
      'Các phiên đã chọn đã được đưa vào hàng đợi để tiếp tục.',
    ui_resume_dismissed: 'Đã bỏ qua các phiên bị gián đoạn.',
    'ui_status_awaiting-decision': 'Đang chờ xác nhận',
    ui_status_queued: 'Đang xếp hàng',
    ui_status_resuming: 'Đang tiếp tục',
    ui_status_resumed: 'Đã tiếp tục',
    ui_status_failed: 'Không thể tiếp tục',
    aria_recovery_card: 'Thẻ quyết định khôi phục phiên',
    aria_recovery_panel: 'Khung bên Phiên bị gián đoạn',
    aria_settings_page: 'Cài đặt Khôi phục phiên',
    aria_select_session: 'Chọn phiên {{title}} để tiếp tục',
    aria_continue_selected: 'Tiếp tục các phiên bị gián đoạn đã chọn',
    aria_dismiss_all: 'Không tiếp tục các phiên bị gián đoạn',
    diag_sessions_read_missing: 'Quyền sessions.read đã bị thu hồi.',
    diag_sessions_write_missing:
      'Quyền sessions.write đã bị thu hồi; không thể khôi phục phiên.',
    diag_concurrency_invalid:
      'Số phiên khôi phục đồng thời phải là số nguyên từ 1 đến 4.',
    error_busy: 'Phiên đang chạy sẵn rồi.',
    error_failed: 'Không thể tiếp tục: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Tìm kiếm phiên',
    card_summary:
      'Tìm lại các phiên tác nhân trước đây theo cụm từ trong phạm vi quyền truy cập của bạn.',
    card_description:
      'Giúp bạn và tác nhân tìm kiếm các phiên trước đây theo cụm từ và nhảy thẳng tới tin nhắn khớp. Kết quả và gợi ý tự động hoàn thành chỉ lấy từ những phiên bạn vốn đã có quyền mở.',
    help_overview:
      'Dùng lệnh tìm kiếm hoặc để tác nhân gọi công cụ tìm kiếm phiên. Phiên của người khác không bao giờ xuất hiện trong kết quả hay gợi ý, và tính năng tìm kiếm tích hợp của Rox vẫn hoạt động nếu tiện ích này bị tắt.',
    listing_first_run: 'Mở tìm kiếm phiên',
    panel_results: 'Tìm kiếm phiên',
    panel_settings: 'Tìm kiếm phiên',
    command_open_search: 'Tìm trong các phiên trước',
    keyword_search: 'tìm kiếm',
    keyword_history: 'lịch sử',
    tool_session_search_title: 'Tìm trong các phiên trước',
    tool_session_event_search_title: 'Tìm tin nhắn trong phiên',
    tool_session_event_read_title: 'Đọc tin nhắn khớp',
    perm_sessions_read_reason:
      'Tìm các tin nhắn trước đây theo cụm từ trong những phiên bạn đã có quyền mở.',
    'setting_max-search-results_label': 'Số kết quả tối đa',
    'setting_max-search-results_help':
      'Giới hạn trên số kết quả khớp trả về cho mỗi truy vấn, từ 1 đến 100.',
    'setting_search-timeout-ms_label': 'Thời gian chờ tìm kiếm (ms)',
    'setting_search-timeout-ms_help':
      'Thời gian chờ tối đa để nhận kết quả tìm kiếm, từ 1000 đến 30000 ms.',
    setting_scope_label: 'Phạm vi tìm kiếm',
    setting_scope_help:
      'Giới hạn kết quả khớp trong dự án hiện tại hoặc tìm trên toàn bộ các phiên bạn có thể mở.',
    setting_scope_same_project: 'Chỉ trong cùng dự án',
    setting_scope_all_accessible: 'Tất cả phiên có thể truy cập',
    'setting_highlight-context-lines_label': 'Số dòng ngữ cảnh quanh kết quả',
    'setting_highlight-context-lines_help':
      'Số dòng xung quanh hiển thị trong bản xem trước, từ 1 đến 10.',
    ui_query_placeholder: 'Tìm tin nhắn trong các phiên trước…',
    ui_query_aria: 'Tìm trong các phiên trước theo cụm từ',
    ui_search_button: 'Tìm kiếm',
    ui_suggestions_label: 'Gợi ý',
    ui_results_count: '{{count}} kết quả khớp',
    ui_jump_to_message: 'Chuyển tới tin nhắn',
    ui_selected_message: 'Đã chọn tin nhắn {{messageId}} trong {{sessionId}}',
    ui_empty_results:
      'Không tìm thấy gì. Hãy thu hẹp cụm từ hoặc mở rộng phạm vi.',
    ui_capped_results: 'Quá nhiều kết quả. Hãy thu hẹp cụm từ.',
    ui_recent_queries: 'Tìm kiếm gần đây',
    ui_clear_recent: 'Xóa tìm kiếm gần đây',
    ui_scope_badge: 'Phạm vi: {{scope}}',
    ui_diag_ok: 'Tìm kiếm phiên đang hoạt động bình thường.',
    error_not_found: 'Không tìm thấy hoặc phiên không khả dụng.',
    error_permission_denied: 'Cần quyền đọc phiên để tìm kiếm các phiên trước.',
    error_invalid_settings: 'Cài đặt tìm kiếm nằm ngoài phạm vi cho phép.',
  },
  extSharedNotes: {
    card_name: 'Ghi chú dùng chung',
    card_summary:
      'Chỉnh sửa ghi chú Markdown ngay trong cuộc trò chuyện và xem xét đề xuất sửa của tác nhân trước khi áp dụng.',
    card_description:
      'Thêm thẻ ghi chú Markdown có thể chỉnh sửa vào cuộc trò chuyện cùng khung bên dành cho các đề xuất chỉnh sửa. Tác nhân đề xuất thay đổi theo từng khối thay vì ghi đè trực tiếp. Nhiều người tham gia có thể chấp nhận các đề xuất độc lập và hoàn tác lần sửa gần nhất mà không làm mất thay đổi khác.',
    help_overview:
      'Mở ghi chú hoặc yêu cầu tác nhân đề xuất thay đổi. Chấp nhận, từ chối, hoàn tác hoặc làm lại độc lập từng thay đổi theo khối.',
    listing_first_run: 'Mở ghi chú dùng chung',
    panel_proposals: 'Đề xuất chỉnh sửa',
    panel_settings: 'Ghi chú dùng chung',
    action_review_proposals: 'Xem xét đề xuất chỉnh sửa',
    command_open_notes: 'Mở ghi chú dùng chung',
    tool_notes_read_title: 'Đọc ghi chú dùng chung',
    tool_notes_propose_title: 'Đề xuất chỉnh sửa ghi chú',
    tool_notes_resolve_title: 'Xử lý đề xuất ghi chú',
    perm_sessions_read_reason:
      'Đọc ngữ cảnh phiên đang hoạt động để gắn thẻ ghi chú và kiểm tra quyền truy cập.',
    perm_messages_write_reason:
      'Chèn hoặc cập nhật thẻ ghi chú dùng chung bên trong cuộc trò chuyện.',
    perm_documents_read_reason:
      'Đọc tài liệu Markdown để tính toán khác biệt theo khối cho các đề xuất.',
    perm_documents_write_reason:
      'Chỉ áp dụng chỉnh sửa được đề xuất vào tài liệu sau khi bạn chấp nhận.',
    'setting_agent-edits-require-review_label':
      'Chỉnh sửa của tác nhân cần xem xét',
    'setting_agent-edits-require-review_help':
      'Giữ thay đổi của tác nhân ở dạng đề xuất cho đến khi có người tham gia chấp nhận.',
    'setting_autosave-delay-ms_label': 'Độ trễ tự động lưu (ms)',
    'setting_max-proposal-bytes_label': 'Kích thước đề xuất tối đa (byte)',
    ui_accept: 'Chấp nhận',
    ui_reject: 'Từ chối',
    ui_undo: 'Hoàn tác',
    ui_redo: 'Làm lại',
    ui_status_pending: 'Đã đề xuất',
    ui_status_accepted: 'Đã chấp nhận',
    ui_status_rejected: 'Đã từ chối',
    ui_status_undone: 'Đã hoàn tác',
    ui_empty: 'Chưa có đề xuất chỉnh sửa nào cho ghi chú này',
    ui_resolved_by: 'Được xử lý bởi {{actor}}',
    error_proposal_stale: 'Ghi chú đã thay đổi sau khi đề xuất này được tạo.',
    error_proposal_not_pending: 'Đề xuất này không còn ở trạng thái chờ xử lý.',
    error_version_conflict:
      'Đề xuất đã thay đổi. Hãy tải lại trước khi tiếp tục.',
    error_nothing_to_undo:
      'Đề xuất này không có thay đổi đã chấp nhận nào để hoàn tác.',
    error_undo_conflict:
      'Một chỉnh sửa sau đó đã thay đổi cùng khối này. Không thể hoàn tác chọn lọc.',
    error_forbidden: 'Bạn không có quyền chỉnh sửa ghi chú này.',
    error_proposal_too_large:
      'Đề xuất vượt quá giới hạn kích thước đã cấu hình.',
    diag_missing_sessions_read:
      'Ghi chú dùng chung cần quyền sessions.read để xác định ngữ cảnh ghi chú.',
  },
  extSideChat: {
    card_name: 'Trò chuyện phụ',
    card_summary:
      'Tách nhánh cuộc trò chuyện tại tin nhắn hiện tại và tiếp tục ngay bên cạnh.',
    card_description:
      'Lệnh /side sao chép cuộc trò chuyện đến tin nhắn hiện tại thành một cuộc trò chuyện phụ bên cạnh hội thoại chính. Trả lời ở nhánh phụ và quay lại bất cứ lúc nào mà không làm thay đổi hội thoại chính.',
    help_overview:
      'Chạy /side hoặc chọn "Tách nhánh tại đây" trên một tin nhắn. Cuộc trò chuyện phụ giữ liên kết về tin nhắn nguồn; tắt tiện ích mở rộng sẽ đóng khung phụ nhưng vẫn giữ nguyên các cuộc trò chuyện đã tạo.',
    listing_first_run: 'Bắt đầu trò chuyện phụ (/side)',
    command_side: 'Trò chuyện phụ (/side)',
    keyword_side: 'phụ',
    keyword_branch: 'nhánh',
    action_branch_here: 'Tách nhánh tại đây sang trò chuyện phụ',
    panel_side_pane: 'Trò chuyện phụ',
    panel_side_list: 'Các cuộc trò chuyện phụ',
    panel_settings: 'Trò chuyện phụ',
    tool_side_branch_title: 'Tách nhánh sang trò chuyện phụ',
    perm_sessions_read_reason:
      'Đọc lịch sử cuộc trò chuyện nguồn cho đến tin nhắn tách nhánh.',
    perm_sessions_start_reason:
      'Tạo cuộc trò chuyện phụ mới thuộc sở hữu của bạn.',
    perm_sessions_write_reason:
      'Gửi phản hồi trong cuộc trò chuyện phụ mà không thay đổi hội thoại chính.',
    'setting_list-visible-rows_label': 'Số dòng hiển thị trong danh sách phụ',
    'setting_list-visible-rows_help':
      'Số cuộc trò chuyện phụ hiển thị trước khi phải cuộn, từ 1 đến 25.',
    'setting_auto-focus-side_label':
      'Tự động đặt con trỏ vào khung phụ sau /side',
    'setting_auto-focus-side_help':
      'Tự động chuyển con trỏ vào ô soạn thảo của cuộc trò chuyện phụ.',
    'setting_max-links-per-source_label':
      'Số nhánh phụ tối đa mỗi cuộc trò chuyện',
    'setting_max-links-per-source_help':
      'Giới hạn số liên kết nhánh phụ lưu cho mỗi cuộc trò chuyện nguồn, từ 1 đến 100.',
    ui_backlink: 'Tách nhánh từ {{sourceId}} tại tin nhắn {{messageId}}',
    ui_return_main: 'Quay lại hội thoại chính',
    ui_reply_placeholder: 'Trả lời trong cuộc trò chuyện phụ…',
    ui_reply_aria: 'Tin nhắn trả lời trong cuộc trò chuyện phụ',
    ui_send_reply: 'Gửi',
    ui_empty_list:
      'Chưa có cuộc trò chuyện phụ nào được tách từ hội thoại này.',
    ui_open_side: 'Mở',
    ui_no_active_side:
      'Chạy /side trên một tin nhắn để mở nhánh trò chuyện phụ.',
    ui_diag_ok: 'Trò chuyện phụ đang hoạt động bình thường.',
    error_no_turn: 'Cuộc trò chuyện này chưa có tin nhắn nào để tách nhánh.',
    error_side_source:
      'Một cuộc trò chuyện phụ không thể tạo thêm cuộc trò chuyện phụ khác.',
    error_subagent_source:
      'Cuộc trò chuyện của tác nhân phụ không thể tạo cuộc trò chuyện phụ.',
    error_create_failed: 'Không thể tạo cuộc trò chuyện phụ. Hãy thử lại.',
    error_permission_denied:
      'Thiếu các quyền phiên cần thiết cho cuộc trò chuyện phụ.',
    error_invalid_settings:
      'Cài đặt trò chuyện phụ nằm ngoài phạm vi cho phép.',
  },
  extSpecialists: {
    card_name: 'Chuyên gia',
    card_summary:
      'Danh mục trợ lý chuyên gia độc lập với cuộc trò chuyện tách biệt, vai trò dự án và bộ nhớ riêng.',
    card_description:
      'Tạo các chuyên gia chuyên biệt cho những mảng công việc lặp lại. Mỗi chuyên gia giữ hướng dẫn riêng, bộ nhớ riêng tư, các dự án liên kết và danh sách cuộc trò chuyện riêng. Tắt tiện ích mở rộng sẽ khôi phục điều hướng Tác nhân tiêu chuẩn mà vẫn giữ toàn bộ cuộc trò chuyện và dữ liệu đã lưu.',
    help_overview:
      'Tắt Chuyên gia sẽ khôi phục điều hướng tiêu chuẩn mà không làm mất cuộc trò chuyện hay bộ nhớ chuyên gia. Xóa dữ liệu tiện ích mở rộng sẽ xóa riêng các bản ghi chuyên gia đã lưu.',
    listing_first_run: 'Mở Chuyên gia',
    panel_specialists: 'Chuyên gia',
    panel_settings: 'Chuyên gia',
    action_assign_specialist: 'Giao cho chuyên gia',
    command_new_specialist: 'Tạo chuyên gia',
    tool_read_state_title: 'Đọc trạng thái chuyên gia',
    tool_update_state_title: 'Cập nhật trạng thái chuyên gia',
    perm_sessions_read_reason:
      'Liệt kê và phân tách cuộc trò chuyện tác nhân theo từng chuyên gia.',
    perm_sessions_write_reason:
      'Gắn và lưu trữ các cuộc trò chuyện thuộc về một chuyên gia.',
    perm_sessions_start_reason:
      'Bắt đầu cuộc trò chuyện mới với hướng dẫn của chuyên gia đã chọn.',
    perm_profile_read_reason:
      'Giới hạn danh mục và bộ nhớ chuyên gia trong hồ sơ đang hoạt động.',
    'setting_auto-complete-days_label':
      'Đánh dấu hoàn tất cuộc trò chuyện chuyên gia nhàn rỗi sau (ngày)',
    'setting_auto-archive-enabled_label':
      'Tự động lưu trữ cuộc trò chuyện đã hoàn tất',
    'setting_auto-archive-days_label':
      'Lưu trữ cuộc trò chuyện đã hoàn tất sau (ngày)',
    ui_empty: 'Chưa có chuyên gia nào được tạo trong hồ sơ này',
    ui_projects: 'Dự án liên kết',
    ui_conversations: 'Cuộc trò chuyện',
    error_project_already_owned: 'Dự án này đã có một chuyên gia phụ trách.',
    error_state_conflict:
      'Trạng thái chuyên gia đã thay đổi đồng thời. Hãy tải lại và thử lại.',
    error_memory_full: 'Bộ nhớ chuyên gia được giới hạn ở 3.000 ký tự.',
    error_settings_invalid_json:
      'Cài đặt chuyên gia phải là một đối tượng JSON hợp lệ.',
    error_session_unbound:
      'Cuộc trò chuyện này chưa được gắn với chuyên gia nào.',
    diag_missing_sessions_read:
      'Chuyên gia cần quyền sessions.read để tách biệt cuộc trò chuyện theo từng chuyên gia.',
  },
  extSubagentClaudeCode: {
    card_name: 'Tác nhân phụ Claude Code',
    card_summary: 'Ủy quyền một công việc cho Claude Code.',
    card_description:
      'Giao một công việc độc lập cho một lượt chạy Claude Code mới không lưu phiên trong thư mục của phiên. Các lượt ủy quyền không chia sẻ lịch sử và stderr không bao giờ lọt vào phiên.',
    help_overview:
      'Mỗi công việc chạy một lần trong tiến trình mới không lưu trạng thái phiên. Các công việc không chia sẻ lịch sử. Tệp đã sửa trước khi hủy sẽ không được hoàn nguyên.',
    listing_task: 'Ủy quyền một công việc cho Claude Code',
    listing_example:
      'Chạy hai lượt ủy quyền Claude Code độc lập không chia sẻ lịch sử và không rò rỉ stderr.',
    listing_cap_one_shot:
      'Tiến trình mới không lưu phiên cho mỗi công việc được ủy quyền',
    listing_cap_no_history: 'Không chia sẻ lịch sử và không rò rỉ stderr',
    listing_cap_isolation:
      'Từ chối xác thực rõ ràng; không truyền token Rox hay quyền truy cập dữ liệu bổ sung',
    listing_first_run: 'Hủy ủy quyền Claude Code đang chạy',
    kw_claude: 'claude',
    kw_subagent: 'tác nhân phụ',
    kw_delegate: 'ủy quyền',
    kw_cancel: 'hủy',
    tool_subagent_claude_code_title: 'Tác nhân phụ Claude Code',
    adapter_claude_title: 'Trình chuyển đổi Claude Code CLI không giao diện',
    command_cancel_delegation: 'Hủy ủy quyền Claude Code',
    panel_settings: 'Tác nhân phụ Claude Code',
    perm_sessions_read_reason:
      'Kiểm tra quyền truy cập vào phiên gọi và ghi nhận phả hệ ủy quyền.',
    perm_process_launch_reason:
      'Khởi chạy Claude Code CLI trong danh sách cho phép trên máy của bạn cho mỗi công việc được ủy quyền.',
    perm_agents_delegate_reason:
      'Ủy quyền một công việc độc lập từ phiên tác nhân hiện tại.',
    'setting_executable-path_label': 'Đường dẫn đến Claude Code CLI',
    'setting_executable-path_help':
      'Phải trỏ tới tệp thực thi claude nằm trong danh sách cho phép trên máy chạy phiên.',
    setting_model_label: 'Mô hình',
    setting_model_help:
      'Để trống để dùng cài đặt mô hình mặc định của Claude Code.',
    'setting_permission-mode_label': 'Chế độ cấp quyền',
    'setting_permission-mode_help':
      'Chế độ cấp quyền không tương tác cho lượt chạy Claude Code không giao diện.',
    'setting_permission-mode_dont-ask':
      'Từ chối mọi thứ chưa được cho phép sẵn',
    'setting_permission-mode_accept-edits':
      'Chấp nhận sửa tệp, từ chối yêu cầu khác',
    'setting_permission-mode_auto':
      'Để bộ phân loại của Claude Code quyết định',
    'setting_permission-mode_plan': 'Chỉ lập kế hoạch và trả về kế hoạch',
    'setting_permission-mode_bypass':
      'Bỏ qua kiểm tra quyền (cần quyền bỏ qua kiểm tra trên máy)',
    'setting_dispose-grace-ms_label': 'Thời gian chờ tắt tiến trình (ms)',
    'setting_dispose-grace-ms_help':
      'Thời gian chờ trước khi buộc dừng tiến trình Claude Code đã hủy (500-30000).',
    ui_status_running: 'Đang chạy',
    ui_status_completed: 'Hoàn tất',
    ui_status_error: 'Thất bại',
    ui_status_aborted: 'Đã hủy',
    ui_cancel: 'Hủy',
    ui_cancel_requested:
      'Đã gửi yêu cầu hủy công việc Claude Code được ủy quyền.',
    ui_no_active_delegation:
      'Không có lượt ủy quyền Claude Code nào đang chạy để hủy.',
    aria_delegation_card: 'Kết quả ủy quyền tác nhân phụ Claude Code',
    aria_cancel_delegation: 'Hủy công việc Claude Code được ủy quyền này',
    aria_settings_page: 'Cài đặt Tác nhân phụ Claude Code',
    diag_sessions_read_missing: 'Quyền sessions.read đã bị thu hồi.',
    diag_process_launch_missing:
      'Quyền process.launch chưa được cấp trên máy này.',
    diag_executable_invalid:
      'Đường dẫn thực thi phải trỏ tới claude CLI nằm trong danh sách cho phép.',
    diag_grace_invalid:
      'Thời gian chờ tắt tiến trình phải nằm trong khoảng 500 đến 30000 ms.',
    error_executable_missing: 'Không tìm thấy Claude Code CLI tại {{path}}.',
    error_not_signed_in:
      'Claude Code chưa đăng nhập trên máy này. Hãy đăng nhập rồi thử lại.',
    error_failed:
      'Claude Code đã dừng trước khi đưa ra câu trả lời ({{stage}}, {{category}}).',
    error_aborted: 'Công việc Claude Code được ủy quyền đã bị hủy.',
    error_executor_unavailable: 'Phiên này chưa kết nối với máy nào.',
  },
  extSubagentCodex: {
    card_name: 'Tác nhân phụ Codex',
    card_summary:
      'Ủy quyền một công việc cho Codex thông qua app-server của nó.',
    card_description:
      'Giao một công việc độc lập cho một lượt chạy Codex mới trong thư mục của phiên. Phiên chỉ nhận lại câu trả lời cuối cùng hoặc ghi chú lỗi ngắn gọn. Codex sử dụng phiên đăng nhập và cài đặt riêng của nó.',
    help_overview:
      'Mỗi công việc chạy một lần trong luồng Codex tạm thời. Không có tiếp nối hay khôi phục. Hủy chỉ dừng công việc được ủy quyền.',
    listing_task: 'Ủy quyền một công việc cho Codex',
    listing_example:
      'Chạy một công việc tập trung trong luồng Codex tạm thời và chỉ trả về câu trả lời cuối cùng.',
    listing_cap_one_shot:
      'Một luồng app-server tạm thời chạy một lần cho mỗi công việc',
    listing_cap_cancel: 'Hủy chỉ dừng lượt chạy được ủy quyền',
    listing_cap_isolation:
      'Không truyền token Rox hay quyền truy cập dữ liệu bổ sung sang tiến trình con',
    listing_first_run: 'Hủy ủy quyền Codex đang chạy',
    kw_codex: 'codex',
    kw_subagent: 'tác nhân phụ',
    kw_delegate: 'ủy quyền',
    kw_cancel: 'hủy',
    tool_subagent_codex_title: 'Tác nhân phụ Codex',
    adapter_codex_title: 'Trình chuyển đổi app-server Codex CLI',
    command_cancel_delegation: 'Hủy ủy quyền Codex',
    panel_settings: 'Tác nhân phụ Codex',
    perm_sessions_read_reason:
      'Kiểm tra quyền truy cập vào phiên gọi và ghi nhận phả hệ ủy quyền.',
    perm_process_launch_reason:
      'Khởi chạy Codex CLI trong danh sách cho phép trên máy của bạn cho mỗi công việc được ủy quyền.',
    perm_agents_delegate_reason:
      'Ủy quyền một công việc độc lập từ phiên tác nhân hiện tại.',
    'setting_executable-path_label': 'Đường dẫn đến Codex CLI',
    'setting_executable-path_help':
      'Phải trỏ tới tệp thực thi codex nằm trong danh sách cho phép trên máy chạy phiên.',
    setting_model_label: 'Mô hình',
    setting_model_help: 'Để trống để dùng cài đặt mô hình mặc định của Codex.',
    'setting_permission-mode_label': 'Chế độ phê duyệt',
    'setting_permission-mode_help':
      'Chính sách phê duyệt không tương tác truyền vào Codex thread/start.',
    'setting_permission-mode_never':
      'Không bao giờ hỏi (hành động bị chặn sẽ thất bại trong Codex)',
    'setting_permission-mode_approve': 'Để Codex tự xem xét yêu cầu của nó',
    'setting_permission-mode_bypass':
      'Bỏ qua phê duyệt và hộp cát (cần quyền bỏ qua kiểm tra trên máy)',
    'setting_dispose-grace-ms_label': 'Thời gian chờ tắt tiến trình (ms)',
    'setting_dispose-grace-ms_help':
      'Thời gian chờ trước khi buộc dừng tiến trình Codex đã hủy (500-30000).',
    ui_status_running: 'Đang chạy',
    ui_status_completed: 'Hoàn tất',
    ui_status_error: 'Thất bại',
    ui_status_aborted: 'Đã hủy',
    ui_cancel: 'Hủy',
    ui_cancel_requested: 'Đã gửi yêu cầu hủy công việc Codex được ủy quyền.',
    ui_no_active_delegation:
      'Không có lượt ủy quyền Codex nào đang chạy để hủy.',
    aria_delegation_card: 'Kết quả ủy quyền tác nhân phụ Codex',
    aria_cancel_delegation: 'Hủy công việc Codex được ủy quyền này',
    aria_settings_page: 'Cài đặt Tác nhân phụ Codex',
    diag_sessions_read_missing: 'Quyền sessions.read đã bị thu hồi.',
    diag_process_launch_missing:
      'Quyền process.launch chưa được cấp trên máy này.',
    diag_executable_invalid:
      'Đường dẫn thực thi phải trỏ tới codex CLI nằm trong danh sách cho phép.',
    diag_grace_invalid:
      'Thời gian chờ tắt tiến trình phải nằm trong khoảng 500 đến 30000 ms.',
    error_executable_missing: 'Không tìm thấy Codex CLI tại {{path}}.',
    error_not_signed_in:
      'Codex chưa đăng nhập trên máy này. Hãy chạy codex login rồi thử lại.',
    error_failed:
      'Codex đã dừng trước khi đưa ra câu trả lời ({{stage}}, {{category}}).',
    error_aborted: 'Công việc Codex được ủy quyền đã bị hủy.',
    error_executor_unavailable: 'Phiên này chưa kết nối với máy nào.',
  },
  extTeamTasks: {
    card_name: 'Công việc nhóm',
    card_summary:
      'Ủy quyền công việc cho tác nhân từ mẫu thiết lập sẵn và theo dõi lượt chạy ngay trên công việc.',
    card_description:
      'Thêm thao tác Ủy quyền với các mẫu thiết lập dùng lại được, một khung liệt kê các lượt chạy tác nhân liên kết trên mỗi công việc và thao tác mở kết quả ngay cạnh công việc. Mỗi lần ủy quyền khởi chạy một lượt.',
    listing_task: 'Ủy quyền công việc cho tác nhân',
    listing_first_run: 'Ủy quyền công việc hiện tại',
    action_delegate_task: 'Ủy quyền cho tác nhân',
    action_attach_to_task: 'Gắn vào công việc đang mở',
    action_open_result_beside: 'Mở kết quả bên cạnh',
    action_detach: 'Gỡ liên kết',
    panel_task_runs: 'Lượt chạy tác nhân',
    panel_empty: 'Chưa có lượt chạy tác nhân nào trên công việc này.',
    panel_presets: 'Mẫu ủy quyền',
    presets_empty: 'Chưa có mẫu nào.',
    command_delegate_current_task: 'Ủy quyền công việc hiện tại cho tác nhân',
    setting_delegation_presets_label: 'Mẫu ủy quyền',
    setting_delegation_presets_help:
      'Mỗi mẫu chỉ định một tác nhân đồng đội và hướng dẫn tùy chọn. Nút Ủy quyền sẽ dùng mẫu đầu tiên.',
    setting_advance_status_label:
      'Chuyển công việc sang Đang thực hiện khi ủy quyền',
    perm_tasks_read_reason:
      'Hiển thị công việc và các lượt chạy tác nhân liên kết.',
    perm_tasks_write_reason:
      'Thay đổi trạng thái công việc và liên kết lượt chạy với công việc.',
    perm_sessions_read_reason:
      'Hiển thị trạng thái chạy trực tiếp trên công việc.',
    perm_sessions_start_reason:
      'Khởi chạy một lượt tác nhân cho công việc được ủy quyền.',
    status_starting: 'Đang khởi chạy',
    status_working: 'Đang xử lý',
    status_idle: 'Nhàn rỗi',
    status_completed: 'Hoàn tất',
    status_failed: 'Thất bại',
    toast_delegated: 'Đã ủy quyền bằng mẫu {{preset}}',
    toast_attached: 'Đã gắn phiên vào công việc',
    error_preset_not_found: 'Hãy tạo một mẫu ủy quyền trong Cài đặt trước.',
    error_no_current_task: 'Hãy mở một công việc trước.',
    error_session_not_attached: 'Công việc này chưa có lượt chạy tác nhân nào.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Đọc tài liệu và bảng tính Tencent Docs trong Rox thông qua máy chủ MCP chính thức.',
    card_description:
      'Kết nối tài khoản Tencent Docs của bạn. Tác nhân đọc các tài liệu và bảng mà bạn có thể mở. Quyền chỉnh sửa vẫn tắt cho đến khi bạn chuyển chế độ truy cập sang đọc và ghi.',
    listing_first_run: 'Kết nối Tencent Docs',
    account_title: 'Tài khoản Tencent Docs',
    tool_read_table_title: 'Đọc bảng Tencent Docs',
    tool_call_tool_title: 'Gọi công cụ MCP Tencent Docs',
    action_connect: 'Kết nối Tencent Docs',
    action_reconnect: 'Kết nối lại',
    action_sign_out: 'Đăng xuất',
    action_retry: 'Thử lại',
    action_cancel: 'Hủy',
    action_open: 'Mở trang ủy quyền',
    status_connected: 'Đã kết nối',
    status_disconnected: 'Chưa kết nối',
    status_connecting: 'Đang kết nối',
    status_reconnect: 'Kết nối lại',
    status_unavailable: 'Không khả dụng',
    mode_read_only: 'Chỉ đọc',
    mode_read_write: 'Đọc và ghi',
    setting_access_mode_label: 'Chế độ truy cập',
    setting_access_mode_help:
      'Chế độ chỉ đọc sẽ chặn mọi công cụ chỉnh sửa trước khi bất kỳ lệnh gọi API nào rời khỏi Rox.',
    perm_network_reason:
      'Kết nối tới máy chủ MCP chính thức của Tencent Docs tại docs.qq.com.',
    perm_read_reason:
      'Đọc các tài liệu và bảng mà tài khoản của bạn có thể mở.',
    perm_connect_reason:
      'Đăng nhập Tencent Docs thông qua kết nối MCP Rox của bạn.',
    error_read_only:
      'Chế độ chỉ đọc đang bật. Thao tác chỉnh sửa đã bị dừng trước khi gửi bất kỳ yêu cầu nào đến Tencent Docs.',
    error_unknown_tool:
      'Công cụ này không được phân loại là chỉ đọc, nên chế độ chỉ đọc đã chặn nó.',
    error_auth_incomplete: 'Quá trình ủy quyền chưa hoàn tất. Hãy thử lại.',
    error_unavailable: 'Hiện không thể kết nối tới Tencent Docs.',
    help_sign_out:
      'Đăng xuất sẽ xóa quyền cấp lưu trong Rox. Vì Tencent Docs không cung cấp điểm cuối thu hồi quyền, hãy gỡ ứng dụng trong cài đặt Tencent Docs của bạn nữa.',
    help_browser: 'Hoàn tất ủy quyền trong trình duyệt trên máy tính này.',
  },
  extThemeCheck: {
    card_name: 'Kiểm tra giao diện',
    card_summary:
      'Xem trước token thiết kế Rox, bề mặt, trạng thái và độ tương phản WCAG mà không đổi giao diện chính.',
    card_description:
      'Hiển thị token ngữ nghĩa Rox, các bề mặt mẫu và trạng thái tương tác kèm tỷ lệ tương phản WCAG cho từng cặp. Cài đặt giao diện đang dùng của bạn không bao giờ bị sửa đổi; đóng bản xem trước sẽ khôi phục toàn bộ token gốc.',
    help_overview:
      'Đóng khung xem trước hoặc tắt tiện ích mở rộng để khôi phục ngay giao diện gốc của bạn.',
    listing_first_run: 'Mở Kiểm tra giao diện',
    panel_theme_check: 'Kiểm tra giao diện',
    panel_settings: 'Kiểm tra giao diện',
    command_open_theme_check: 'Mở Kiểm tra giao diện',
    perm_profile_read_reason:
      'Đọc danh mục giao diện của hồ sơ để xem trước token và tính độ tương phản.',
    setting_threshold_label: 'Ngưỡng tương phản',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label':
      'Xem trước trên toàn bộ cửa sổ hiện tại',
    'setting_apply-preview-to-app_help':
      'Tạm thời áp dụng xem trước token lên gốc cửa sổ cho đến khi đóng khung.',
    'setting_include-large-text_label': 'Kiểm tra cả cặp chữ cỡ lớn (3.0:1)',
    ui_surfaces: 'Bề mặt và trạng thái',
    ui_token_sheet: 'Bảng tương phản token',
    ui_problems: 'Vấn đề tương phản',
    ui_no_problems: 'Tất cả cặp token đã kiểm tra đều đạt ngưỡng',
    ui_low_contrast:
      'Tương phản thấp: {{ratio}} so với mức yêu cầu {{threshold}}',
    ui_close_preview: 'Đóng xem trước',
    error_theme_invalid:
      'Giao diện này không vượt qua kiểm tra ThemeV3 nên không thể xem trước.',
    error_color_unparsed: 'Không thể phân tích giá trị màu này.',
    error_owner_conflict:
      'Một phiên xem trước khác hiện đang chiếm quyền xem trước cửa sổ.',
    diag_preview_stuck:
      'Một bản xem trước vẫn còn mở và có thể khôi phục an toàn.',
  },
  extVoiceInput: {
    card_name: 'Nhập bằng giọng nói',
    card_summary:
      'Đọc chính tả vào bất kỳ bản nháp nào bằng nhận dạng cục bộ hoặc chép lời đám mây Rox có chấp thuận.',
    card_description:
      'Thêm lựa chọn nhà cung cấp (trình nhận dạng cục bộ trên máy tính hoặc đám mây Rox /dictation/transcribe), bộ chọn micro và chép lời tệp âm thanh vào bản nháp đang mở. Nếu không có sự cho phép của bạn, micro vẫn tắt và không có âm thanh nào rời khỏi thiết bị.',
    help_overview:
      'Nhà cung cấp được chọn trước khi bắt đầu ghi âm và không bao giờ âm thầm chuyển sang đám mây nếu nhận dạng cục bộ thất bại.',
    listing_first_run: 'Chép lời tệp âm thanh vào bản nháp',
    panel_settings: 'Nhập bằng giọng nói',
    command_transcribe_file: 'Chép lời tệp âm thanh vào bản nháp',
    action_dictate: 'Đọc chính tả vào bản nháp',
    adapter_local_recognizer: 'Trình nhận dạng giọng nói cục bộ',
    perm_files_read_reason: 'Đọc tệp âm thanh do người dùng chọn để chép lời.',
    perm_network_connect_reason:
      'Chỉ gửi âm thanh tới /dictation/transcribe khi có sự chấp thuận đám mây rõ ràng của bạn.',
    perm_connections_use_reason:
      'Sử dụng điểm cuối đọc chính tả đám mây Rox đã được chấp thuận.',
    perm_profile_read_reason: 'Đọc tùy chọn nhập giọng nói của hồ sơ.',
    setting_provider_label: 'Nhà cung cấp nhận dạng',
    setting_language_label: 'Ngôn ngữ (ISO 639-1 hoặc auto)',
    setting_device_label: 'Thiết bị micro',
    setting_cloud_consent_label:
      'Cho phép tải âm thanh lên đám mây Rox (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Mặc định tắt. Nếu chưa chấp thuận, âm thanh không bao giờ rời khỏi thiết bị của bạn.',
    provider_auto: 'Tự động (ưu tiên cục bộ)',
    provider_local: 'Trên máy tính này',
    provider_cloud: 'Đám mây Rox',
    error_permission_microphone:
      'Quyền truy cập micro đang tắt. Hãy cho phép để đọc chính tả.',
    error_permission_upload:
      'Tải âm thanh lên đám mây đang tắt. Hãy cấp chấp thuận hoặc chuyển sang nhận dạng cục bộ.',
    error_recording_too_long: 'Bản ghi vượt quá giới hạn 299 giây.',
    error_recording_too_large: 'Bản ghi vượt quá giới hạn 8 MiB.',
    error_model_missing: 'Mô hình giọng nói cục bộ chưa được chuẩn bị.',
    diag_no_provider_ready:
      'Chưa bật mô hình cục bộ hay quyền tải lên đám mây được chấp thuận.',
    ui_transcript_inserted: 'Đã chèn bản chép lời vào bản nháp',
  },
  extWorkCost: {
    card_name: 'Chi phí công việc',
    card_summary:
      'Chi phí của từng bước, toàn bộ phiên và các công việc con của phiên.',
    card_description:
      'Hiển thị chi phí của từng bước trong phiên tác nhân, tổng chi phí phiên và tổng gồm cả công việc con. Mọi con số đều ghi rõ phiên bản biểu phí, đơn vị tiền tệ và tách riêng token từ bộ nhớ đệm. Công việc con dùng chung chỉ được tính một lần. Mô hình chưa rõ giá được đánh dấu rõ ràng là chưa có giá.',
    help_overview:
      'Số liệu được lấy hoàn toàn từ bản ghi mức sử dụng và bảng giá hiện hành của Rox. Đây không phải hóa đơn thanh toán.',
    listing_first_run: 'Mở chi phí công việc',
    panel_cost: 'Chi phí công việc',
    panel_settings: 'Chi phí công việc',
    action_show_cost: 'Xem chi phí công việc',
    tool_cost_status_title: 'Kiểm tra chi phí công việc của phiên',
    perm_sessions_read_reason:
      'Đọc bản ghi mức sử dụng phiên tác nhân, phiên bản biểu phí hiện hành và liên kết phiên con.',
    perm_profile_read_reason:
      'Đọc siêu dữ liệu bảng giá hồ sơ và tùy chọn tiền tệ hiển thị.',
    'setting_show-chip_label': 'Hiển thị thẻ chi phí',
    'setting_chip-shows_label': 'Nội dung thẻ hiển thị',
    'setting_chip-shows_total_step': 'Tổng và bước gần nhất',
    'setting_chip-shows_total': 'Chỉ tổng chi phí',
    'setting_display-currency_label': 'Tiền tệ hiển thị',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Tỷ giá so với USD (thủ công)',
    'setting_session-budget-usd_label': 'Ngân sách phiên (USD)',
    'setting_budget-includes-children_label':
      'Tính cả công việc con vào ngân sách',
    'setting_budget-alerts_label': 'Cảnh báo ngân sách ở mức 80% và 100%',
    'setting_show-cache-split_label':
      'Hiển thị chi tiết chi phí token bộ nhớ đệm',
    label_unpriced: 'Chưa rõ giá',
    label_partial: 'Một phần: vài lệnh gọi chưa có giá',
    label_tariff_version: 'Phiên bản biểu phí {{version}}',
    label_session_total: 'Phiên: {{amount}} {{currency}}',
    label_family_total: 'Gồm công việc con: {{amount}} {{currency}}',
    label_cache_split: 'Đọc bộ nhớ đệm {{read}} / ghi {{write}} {{currency}}',
    error_permission_denied: 'Chưa cấp quyền truy cập bản ghi mức sử dụng.',
    error_pricing_unavailable:
      'Không thể đọc biểu phí. Đang hiển thị số token mà không có chi phí.',
  },
  extWorkProgress: {
    card_name: 'Tiến độ công việc',
    card_summary:
      'Cây công việc và báo cáo định kỳ cho quá trình làm việc của tác nhân.',
    card_description:
      'Hiển thị những gì tác nhân đang làm và đã hoàn thành. Cây công việc và thanh tiến độ bám sát phiên. Báo cáo định kỳ ghi lại những gì đã thay đổi trong từng giai đoạn.',
    help_overview:
      'Tác nhân công bố cây công việc bằng công cụ và đánh dấu hoàn tất khi thực hiện. Kế hoạch phiên của tác nhân lập trình cũng hiển thị trong cùng cây này. Báo cáo sẽ tắt cho đến khi bạn bật phần Báo cáo định kỳ.',
    listing_first_run: 'Mở khung tiến độ',
    part_reports: 'Báo cáo định kỳ',
    panel_progress: 'Tiến độ',
    panel_settings: 'Tiến độ công việc',
    command_open_panel: 'Mở tiến độ công việc',
    tool_progress_plan_title: 'Công bố cây công việc',
    tool_progress_update_title: 'Cập nhật trạng thái công việc',
    tool_progress_read_title: 'Đọc cây công việc',
    perm_sessions_read_reason:
      'Kiểm tra rằng bạn có thể mở phiên và đọc kế hoạch của phiên đó.',
    perm_model_call_reason:
      'Viết báo cáo ngắn theo từng giai đoạn bằng mô hình của phiên. Chi phí tính cho chủ sở hữu phiên. Chỉ dùng khi bật Báo cáo định kỳ.',
    'setting_report-intervals_label': 'Chu kỳ báo cáo (phút)',
    'setting_report-intervals_help':
      'Một đến năm giá trị tăng dần, từ 15 đến 10080.',
    'setting_max-tasks_label': 'Số công việc mỗi phiên',
    'setting_max-tasks_help':
      'Giới hạn trên về số công việc trong một cây phiên, từ 1 đến 1000.',
    'setting_auto-open_label': 'Tự mở khung khi phiên có cây công việc',
    ui_empty: 'Chưa có cây công việc nào cho phiên này',
    ui_progress: 'Đã xong {{done}}/{{total}}',
    ui_percent: '{{percent}}%',
    ui_reports: 'Báo cáo',
    ui_no_reports: 'Chưa có báo cáo nào',
    ui_report_period: '{{level}}: {{start}} đến {{end}}',
    ui_status_pending: 'Đang chờ',
    ui_status_active: 'Đang thực hiện',
    ui_status_done: 'Hoàn tất',
    ui_status_blocked: 'Bị chặn',
    ui_status_retired: 'Đã ngừng',
    ui_intervals_invalid:
      'Dùng từ một đến năm giá trị tăng dần trong khoảng 15 đến 10080',
    ui_save: 'Lưu',
    ui_saved: 'Đã lưu',
    ui_open_session_first: 'Mở một phiên tác nhân để xem tiến độ',
    error_not_found: 'Không tìm thấy phiên hoặc bạn không có quyền truy cập',
    error_permission_denied: 'Tiện ích mở rộng thiếu quyền cho thao tác này',
  },
  extWorkspaceEditor: {
    card_name: 'Trình chỉnh sửa không gian làm việc',
    card_summary:
      'Cây tệp, tìm kiếm, thẻ mở và lưu an toàn cho bản sao làm việc của phiên.',
    card_description:
      'Mở bản sao làm việc phía sau một phiên tác nhân. Duyệt cây tệp, tìm văn bản trên nhiều tệp, giữ tệp theo thẻ và chỉnh sửa trực tiếp. Mỗi lần lưu sẽ kiểm tra phiên bản tệp và dừng lại nếu người khác đã sửa tệp đó.',
    help_revision: 'Mỗi lần lưu sẽ so sánh tệp với phiên bản mà bạn đã mở.',
    listing_first_run: 'Tìm trong tệp không gian làm việc',
    panel_workspace_files: 'Tệp không gian làm việc',
    panel_workspace_browser: 'Trình duyệt không gian làm việc',
    panel_settings: 'Cài đặt Trình chỉnh sửa không gian làm việc',
    command_search_in_files: 'Tìm trong tệp không gian làm việc',
    command_go_to_file: 'Đi tới tệp không gian làm việc',
    action_open_in_editor: 'Mở trong trình chỉnh sửa',
    action_save: 'Lưu',
    tool_workspace_files_title: 'Tệp không gian làm việc',
    adapter_workspace_files:
      'Trình chuyển đổi thực thi Tệp không gian làm việc',
    perm_sessions_read_reason:
      'Xác định phiên đang hoạt động và bản sao làm việc của phiên đó.',
    perm_files_read_reason:
      'Hiển thị cây tệp của không gian làm việc phiên, mở tệp và tìm kiếm văn bản trong tệp.',
    perm_files_write_reason:
      'Lưu tệp trong không gian làm việc phiên khi phiên bản của tệp vẫn khớp.',
    'setting_excluded-directories_label': 'Thư mục loại trừ',
    'setting_show-hidden_label': 'Hiển thị tệp ẩn bắt đầu bằng dấu chấm',
    label_editor_buffer: 'Nội dung tệp',
    state_no_open_file: 'Chọn một tệp từ cây không gian làm việc để mở.',
    conflict_title: 'Tệp đã thay đổi trên đĩa',
    conflict_body: 'Ai đó đã thay đổi tệp này sau khi bạn mở nó.',
    conflict_reload: 'Tải lại',
    conflict_overwrite: 'Ghi đè',
    error_path_escape: 'Đường dẫn này nằm ngoài không gian làm việc.',
    error_too_large: 'Tệp lớn hơn 4 MB sẽ mở ở chế độ chỉ đọc.',
    error_search_truncated: 'Tìm kiếm dừng lại ở 2.000 kết quả.',
    error_regex_timeout:
      'Mẫu tìm kiếm này mất quá nhiều thời gian và đã bị dừng.',
  },
  extensionHost: {
    off: 'Tiện ích mở rộng này đang tắt',
    failed: 'Tiện ích mở rộng gặp lỗi',
    textVersionShow: 'Hiện bản văn bản',
    textVersionHide: 'Ẩn bản văn bản',
  },
  extensions: {
    title: 'Tiện ích mở rộng',
    tabBrowse: 'Khám phá',
    tabInstalled: 'Đã cài đặt',
    tabUpdates: 'Cập nhật',
    tabProfiles: 'Hồ sơ',
    tabsLabel: 'Các mục Tiện ích mở rộng',
    back: 'Quay lại',
    searchPlaceholder: 'Tìm theo tên hoặc công việc',
    searchLabel: 'Tìm tiện ích mở rộng',
    collectionsLabel: 'Bộ sưu tập',
    collectionAll: 'Tất cả tiện ích mở rộng',
    collectionAgents: 'Làm việc với tác nhân',
    collectionDocsAndTasks: 'Tài liệu và nhiệm vụ',
    collectionDevAndDiagnostics: 'Phát triển và chẩn đoán',
    resultsCount: {
      other: '{{count}} tiện ích mở rộng',
    },
    cardActions: 'Thao tác cho {{name}}',
    stateRevoked: 'Đã thu hồi',
    stateNoAccess: 'Không có quyền truy cập',
    stateUnsupported: 'Không hỗ trợ trên thiết bị này',
    stateNotInstalled: 'Chưa cài đặt',
    stateFaulty: 'Không hoạt động',
    stateRestartPending: 'Chờ khởi động lại',
    stateNeedsConnection: 'Cần kết nối',
    stateUpdateAvailable: 'Có bản cập nhật',
    stateInstalledOff: 'Đang tắt',
    stateActive: 'Đang hoạt động',
    install: 'Cài đặt',
    installNamed: 'Cài đặt {{name}}',
    enable: 'Bật',
    enableNamed: 'Bật {{name}}',
    disable: 'Tắt',
    enabledToggle: '{{name}} đang bật trong hồ sơ này',
    connect: 'Kết nối',
    connectNamed: 'Kết nối {{name}}',
    update: 'Cập nhật',
    updateNamed: 'Cập nhật {{name}}',
    restart: 'Khởi động lại Rox',
    open: 'Mở',
    openNamed: 'Mở {{name}}',
    remove: 'Gỡ bỏ',
    removeNamed: 'Gỡ bỏ {{name}}',
    rollback: 'Khôi phục phiên bản trước',
    rollbackTo: 'Quay lại phiên bản {{version}}',
    recheck: 'Kiểm tra lại',
    recheckNamed: 'Kiểm tra lại {{name}}',
    retry: 'Thử lại',
    cancel: 'Hủy',
    close: 'Đóng',
    requestAccess: 'Yêu cầu quản trị viên cấp quyền',
    sectionWhat: 'Tính năng',
    task: 'Công việc giải quyết',
    example: 'Ví dụ',
    sectionCapabilities: 'Khả năng và giới hạn nền tảng',
    platformsCaption: 'Nơi hoạt động',
    columnPlatform: 'Nền tảng',
    columnSupport: 'Hỗ trợ',
    supportFull: 'Hoạt động đầy đủ',
    supportPartial: 'Hoạt động có giới hạn',
    supportNone: 'Không hoạt động',
    platformWeb: 'Web',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Quyền hạn',
    sectionSettings: 'Cài đặt',
    permissionsHint:
      'Quyền hạn cho phép tiện ích mở rộng hành động với quyền của bạn. Nó không bao giờ có những quyền mà bạn không có.',
    permissionReason: 'Lý do: {{reason}}',
    permissionScope: 'Phạm vi: {{scope}}',
    permissionRequired: 'Bắt buộc',
    permissionOptional: 'Tùy chọn',
    permissionGranted: 'Đã cấp',
    permissionNotGranted: 'Chưa cấp',
    permissionRevoked: 'Đã thu hồi',
    permissionDenied: 'Bị từ chối',
    permissionPending: 'Đang chờ chấp thuận',
    permissionRevoke: 'Thu hồi',
    permissionRevokeNamed: 'Thu hồi quyền “{{permission}}” khỏi {{name}}',
    noPermissions: 'Không cần quyền nào',
    sectionDependencies: 'Phụ thuộc và kết nối',
    noDependencies: 'Không có phụ thuộc hay kết nối',
    connectionRequired: '{{name}}: kết nối bắt buộc',
    dependencyOptional: '{{name}} (tùy chọn)',
    sectionVersions: 'Phiên bản và thay đổi',
    versionCurrent: 'Đã cài đặt',
    versionRevoked: 'Đã thu hồi',
    firstRelease: 'Bản phát hành đầu tiên',
    publishedOn: 'Phát hành ngày {{date}}',
    sectionSource: 'Nguồn',
    publisher: 'Nhà phát hành bản chuyển thể',
    publisherVerified: 'Nhà phát hành đã xác minh',
    origin: 'Dựa trên',
    originCleanRoom: 'Viết từ mô tả chức năng',
    originOriginal: 'Viết cho Rox',
    license: 'Giấy phép',
    version: 'Phiên bản',
    contentHash: 'Mã băm bản phát hành',
    signatureVerified: 'Đã xác minh chữ ký',
    signatureUnverified: 'Chưa xác minh được chữ ký. Đã chặn cài đặt.',
    sectionHealth: 'Trạng thái và chẩn đoán',
    healthOk: 'Đang hoạt động',
    healthDegraded: 'Hoạt động có sự cố',
    healthFailed: 'Không hoạt động',
    healthLastCheck: 'Kiểm tra lần cuối lúc {{time}}',
    healthErrorCode: 'Mã lỗi {{code}}',
    lastOperation: 'Thao tác gần nhất {{id}}: {{status}}',
    unsupportedBanner:
      'Tiện ích mở rộng này không hoạt động trên thiết bị này: {{reason}}',
    unsupportedNoReason:
      'Tiện ích mở rộng này không hoạt động trên thiết bị này.',
    revokedBanner: 'Bản phát hành này đã bị thu hồi: {{reason}}',
    policyBlocked: 'Tổ chức của bạn không cho phép tiện ích mở rộng này',
    planInstallTitle: 'Cài đặt {{name}} vào hồ sơ {{profile}}',
    planEnableTitle: 'Bật {{name}} trong hồ sơ {{profile}}',
    planDisableTitle: 'Tắt {{name}} trong hồ sơ {{profile}}',
    planUpdateTitle: 'Cập nhật {{name}} trong hồ sơ {{profile}}',
    planRollbackTitle: 'Khôi phục phiên bản trước của {{name}}',
    planRemoveTitle: 'Gỡ bỏ {{name}} khỏi hồ sơ {{profile}}',
    planLoading: 'Đang chuẩn bị kế hoạch thay đổi…',
    planNewDependencies: 'Cài đặt kèm theo',
    planPermissionsAdded: 'Quyền mới',
    planPermissionsRemoved: 'Quyền không còn sử dụng',
    planWidens: 'Phạm vi quyền mở rộng hơn. Cần bạn chấp thuận lại.',
    planConsent: 'Tôi cho phép các quyền này trong hồ sơ {{profile}}',
    planAffectsSessions: 'Áp dụng cho mọi phiên của hồ sơ này',
    planAffectsAgents: {
      other: '{{count}} tác nhân đang dùng hồ sơ này',
    },
    planRestartRequired: 'Cần khởi động lại Rox để hoàn tất',
    planNoRestart: 'Không cần khởi động lại',
    planDataKept:
      'Tài liệu, phiên và bố cục của bạn vẫn được giữ nguyên. Dữ liệu của tiện ích mở rộng chỉ bị xóa qua một thao tác riêng.',
    planBlocked: 'Không thể áp dụng thay đổi này: {{reason}}',
    confirmInstall: 'Cài đặt',
    confirmEnable: 'Bật',
    confirmDisable: 'Tắt',
    confirmUpdate: 'Cập nhật',
    confirmRollback: 'Khôi phục',
    confirmRemove: 'Gỡ bỏ',
    progressApplying: 'Đang áp dụng thay đổi…',
    resultInstalled: 'Đã cài đặt {{name}}',
    resultEnabled: 'Đã bật {{name}}',
    resultDisabled: 'Đã tắt {{name}}. Tiện ích không còn nhận sự kiện nữa.',
    resultUpdated: 'Đã cập nhật {{name}} lên phiên bản {{version}}',
    resultRolledBack: '{{name}} đã quay lại phiên bản {{version}}',
    resultRemoved:
      'Đã gỡ bỏ {{name}}. Dữ liệu của tiện ích vẫn được giữ lại cho đến khi bạn xóa.',
    resultRestartPending: 'Đã lưu. Khởi động lại Rox để hoàn tất.',
    resultRestored: 'Thay đổi thất bại. Đã khôi phục phiên bản {{version}}.',
    resultFailed: 'Thay đổi thất bại: {{reason}}',
    resultRefused: 'Thay đổi bị từ chối: {{reason}}',
    resultCancelled: 'Thay đổi đã bị hủy',
    resultUnknown: 'Không rõ kết quả. Dịch vụ không phản hồi.',
    checkStatus: 'Kiểm tra trạng thái',
    confirmRevokeTitle: 'Thu hồi quyền này?',
    confirmRevokeBody:
      '{{name}} sẽ mất quyền truy cập này ngay lập tức. Các tính năng cần quyền này sẽ ngừng hoạt động.',
    revokeDone: 'Đã thu hồi quyền. Các yêu cầu mới sẽ bị từ chối.',
    revokeFailed: 'Không thể thu hồi quyền: {{reason}}',
    profileLabel: 'Hồ sơ',
    profileInUse: 'Đang được các phiên của bạn sử dụng',
    profilePersonal: 'Cá nhân',
    profileTeam: 'Nhóm',
    profileExtensionsCount: {
      other: '{{count}} tiện ích mở rộng đang bật',
    },
    profileManage: 'Quản lý hồ sơ này',
    profilesEmpty: 'Không có hồ sơ nào',
    loading: 'Đang tải tiện ích mở rộng…',
    emptyBrowseTitle: 'Danh mục trống',
    emptyInstalledTitle: 'Chưa có tiện ích mở rộng nào trong hồ sơ này',
    emptyInstalledBody: 'Khám phá danh mục để thêm tiện ích.',
    emptyUpdatesTitle: 'Mọi thứ đều đã mới nhất',
    emptySearchTitle: 'Không có tiện ích mở rộng nào khớp với “{{query}}”',
    loadFailed: 'Không thể tải danh mục.',
    refreshFailed: 'Không thể làm mới. Đang hiển thị kết quả trước đó.',
    detailLoadFailed: 'Không thể tải tiện ích mở rộng này.',
    detailNotFound: 'Tiện ích mở rộng này không có trong danh mục',
    error_forbidden: 'Bạn không có quyền thay đổi hồ sơ này',
    error_not_found: 'Không tìm thấy',
    error_policy_denied: 'Tổ chức của bạn không cho phép thao tác này',
    error_consent_missing: 'Thiếu chấp thuận hoặc kế hoạch đã thay đổi',
    error_program_cannot_consent: 'Chỉ con người mới có thể cấp chấp thuận',
    error_plan_stale: 'Hồ sơ đã thay đổi. Hãy xem lại kế hoạch.',
    error_plan_expired: 'Kế hoạch đã hết hạn. Hãy xem lại.',
    error_release_revoked: 'Bản phát hành này đã bị thu hồi',
    error_release_not_bundled:
      'Phiên bản này không có trong bản dựng Rox hiện tại',
    error_platform_unsupported: 'Không hỗ trợ trên thiết bị này',
    error_rox_too_old: 'Cần phiên bản Rox mới hơn',
    error_has_dependents: 'Có tiện ích mở rộng khác phụ thuộc vào tiện ích này',
    error_no_previous_version: 'Không có phiên bản trước để khôi phục',
    error_operation_in_progress:
      'Một thay đổi khác đang chạy. Hãy thử lại sau giây lát.',
    error_not_installed: 'Chưa được cài đặt trong hồ sơ này',
    error_unknown_package: 'Tiện ích mở rộng không xác định',
    error_activation_failed: 'Tiện ích mở rộng không thể khởi chạy',
    error_health_check_failed: 'Kiểm tra tình trạng thất bại',
    error_restore_failed: 'Không thể khôi phục phiên bản trước',
    error_idempotency_key_reused:
      'Yêu cầu này đã được dùng cho một thay đổi khác',
    error_unreachable: 'Không có phản hồi từ Rox',
    error_invalid_response: 'Phản hồi không mong đợi từ Rox',
    error_unknown: 'Đã xảy ra lỗi',
  },
} as const;
