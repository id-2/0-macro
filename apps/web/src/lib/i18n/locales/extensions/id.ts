// Localized extension namespaces for `id` (54 namespaces, 2034 keys + settingsNav.tabExtensions).
export const settingsNavAdditions = {
  tabExtensions: 'Ekstensi',
  persistListFilters: 'Pertahankan filter daftar',
  persistListFiltersDescription:
    'Simpan filter daftar dan tab terakhir yang dipilih saat memuat ulang di perangkat ini.',
} as const;

export const extensionNamespaces = {
  dynamicUiWidgets: {
    chartLabel: 'Grafik {{series}}',
    choiceReadOnly: 'Jawab di balasan Anda.',
    choiceSend: 'Kirim',
    choiceSending: 'Mengirim…',
    choiceSent: 'Terkirim',
    choiceTooLate: 'Agen tidak lagi menunggu jawaban ini.',
    choiceFailed: 'Tidak dapat mengirim. Coba lagi.',
    textVersionShow: 'Tampilkan versi teks',
    textVersionHide: 'Sembunyikan versi teks',
  },
  extActionReview: {
    card_name: 'Tinjauan tindakan',
    card_summary: 'Rekomendasi risiko dari model sebelum panggilan alat.',
    card_description:
      'Sebelum agen menjalankan alat, model membandingkan panggilan tersebut dengan permintaan Anda dan menilai risikonya. Panggilan berisiko menunggu konfirmasi Anda. Kebijakan host selalu menentukan: rekomendasi positif tidak pernah membuka tindakan yang dilarang.',
    help_overview:
      'Setiap tinjauan membuat satu permintaan model tambahan. Aturan host selalu mengesampingkan peninjau: penulisan terlarang tetap diblokir meskipun model merekomendasikan izinkan.',
    listing_task: 'Tinjau panggilan alat berisiko sebelum dijalankan',
    listing_example:
      'Tahan penulisan berisiko untuk persetujuan pemilik sambil menjamin penolakan kebijakan host tidak pernah dapat dilewati.',
    listing_cap_advise:
      'Klasifikasi risiko sebagai saran (rendah, sedang, tinggi) sebelum eksekusi alat',
    listing_cap_hold:
      'Penahanan opsional mengubah panggilan berisiko menjadi konfirmasi pemilik',
    listing_cap_host_wins:
      'Kebijakan host selalu menang: izin dari model tidak pernah melewati penolakan host',
    listing_first_run: 'Buka panel tinjauan tindakan',
    kw_review: 'tinjauan',
    kw_safety: 'keamanan',
    kw_approval: 'persetujuan',
    tool_review_status_title: 'Status tinjauan tindakan',
    panel_review: 'Tinjauan tindakan',
    panel_settings: 'Tinjauan tindakan',
    perm_sessions_read_reason:
      'Memeriksa panggilan alat yang tertunda dan konteks sesi untuk evaluasi risiko.',
    perm_model_call_reason:
      'Meminta model memberikan rekomendasi risiko sebelum eksekusi alat.',
    setting_mode_label: 'Tindakan untuk panggilan berisiko',
    setting_mode_help:
      'Pilih apakah rekomendasi penolakan hanya menampilkan catatan atau menahan panggilan untuk konfirmasi.',
    setting_mode_recommend: 'Tampilkan rekomendasi saja',
    setting_mode_hold: 'Tampilkan rekomendasi dan tanya saya',
    'setting_reviewed-tools_label': 'Alat yang ditinjau',
    'setting_reviewed-tools_help':
      'Batasi tinjauan hanya pada panggilan tulis/eksternal atau tinjau setiap panggilan alat.',
    'setting_reviewed-tools_write': 'Hanya alat tulis dan eksternal',
    'setting_reviewed-tools_all': 'Semua panggilan alat',
    'setting_fail-closed_label': 'Tanya pemilik jika peninjau gagal',
    'setting_fail-closed_help':
      'Jika aktif, respons peninjau yang rusak atau habis waktu akan menahan panggilan untuk konfirmasi pemilik.',
    ui_no_reviews: 'Belum ada panggilan alat yang ditinjau di sesi ini.',
    ui_host_wins_note:
      'Aturan keamanan host selalu berlaku. Izin dari model tidak pernah membuka tindakan yang dilarang.',
    ui_effective_run: 'Diizinkan',
    ui_effective_prompt: 'Ditahan untuk konfirmasi',
    ui_effective_refuse: 'Diblokir oleh kebijakan host',
    aria_review_card: 'Ringkasan keputusan tinjauan tindakan',
    aria_review_panel: 'Panel samping tinjauan tindakan',
    aria_settings_page: 'Setelan tinjauan tindakan',
    diag_sessions_read_missing: 'Izin sessions.read dicabut.',
    diag_model_call_missing:
      'Izin model.call dicabut; tinjauan tindakan tidak dapat mengevaluasi panggilan.',
    error_failed: 'Tinjauan tidak selesai. Panggilan menunggu konfirmasi Anda.',
    error_denied:
      'Tinjauan menyarankan untuk menolak panggilan ini: {{reason}}',
  },
  extActivityBoard: {
    card_name: 'Papan aktivitas',
    card_summary:
      'Pekerjaan yang sedang berlangsung di seluruh proyek, beserta status eksekutor, penyelesaian, dan kesegaran data.',
    card_description:
      'Lihat pekerjaan agen di seluruh proyek Anda pada satu papan. Setiap kartu menampilkan status sesi, kesehatan runtime, item yang perlu perhatian, dan hasil penyelesaian. Saat sumber data terputus, kartu terlihat jelas menunjukkan kapan terakhir kali dikonfirmasi tanpa status sukses palsu.',
    help_overview:
      'Kartu usang menampilkan status terakhir yang dikonfirmasi sebelum sumber terputus. Menyambungkan ulang menyelaraskan setiap sesi tanpa duplikat.',
    listing_first_run: 'Buka papan aktivitas',
    panel_board: 'Papan aktivitas',
    panel_session_board: 'Aktivitas sesi',
    panel_settings: 'Papan aktivitas',
    action_dismiss_attention: 'Abaikan pemberitahuan perhatian',
    command_open_board: 'Buka papan aktivitas',
    keyword_board: 'papan',
    keyword_status: 'status',
    tool_show_title: 'Tampilkan cuplikan papan aktivitas',
    perm_sessions_read_reason:
      'Membaca status dan hasil penyelesaian sesi yang dapat Anda lihat.',
    perm_tasks_read_reason:
      'Membaca tugas tertaut dan pengelompokan proyek untuk sesi aktif.',
    perm_profile_read_reason:
      'Membaca kesehatan runtime eksekutor untuk sesi di profil Anda.',
    'setting_stale-after-seconds_label': 'Tandai data usang setelah (detik)',
    'setting_stale-after-seconds_help':
      'Detik tanpa konfirmasi sumber sebelum kartu ditandai usang (15 hingga 900).',
    'setting_group-by_label': 'Kelompokkan berdasarkan',
    'setting_group-by_project': 'Proyek',
    'setting_group-by_executor': 'Eksekutor',
    'setting_group-by_status': 'Status',
    'setting_recent-completed-limit_label': 'Kartu yang baru selesai',
    'setting_show-offline-executors_label':
      'Tampilkan eksekutor luring di kartu',
    column_working: 'Bekerja',
    column_attention: 'Perlu perhatian',
    column_completed: 'Selesai',
    column_failed: 'Gagal',
    freshness_live: 'Langsung',
    freshness_stale: 'Usang sejak {{time}}',
    freshness_recovering: 'Memperbarui',
    executor_connected: 'Terhubung',
    executor_offline: 'Luring',
    executor_reconnecting: 'Menyambung ulang',
    ui_empty: 'Tidak ada sesi agen yang aktif atau terbaru.',
    error_source_lost:
      'Koneksi terputus. Menampilkan status terakhir yang dikonfirmasi.',
    error_permission_denied: 'Ekstensi tidak memiliki izin untuk membaca sesi.',
  },
  extAgentBrowser: {
    card_name: 'Peramban Agen',
    card_summary:
      'Biarkan agen mengendalikan peramban terisolasi dan menampilkan pratinjau langsung di percakapan.',
    card_description:
      'Agen membuka peramban terisolasi di runtime pilihan Anda, menjalankan tindakan halaman, mengambil tangkapan layar, dan menampilkan kartu pratinjau langsung. Anda dapat mengambil alih atau mencabut kontrol kapan saja. Sesi ditutup setelah 30 menit tidak aktif.',
    help_overview:
      'Minta agen membuka halaman yang diizinkan. Kartu pratinjau langsung muncul di percakapan dengan tindakan Ambil alih dan Cabut kontrol.',
    listing_first_run: 'Cabut semua sesi peramban aktif',
    tool_open_title: 'Buka peramban terisolasi',
    tool_run_title: 'Jalankan tindakan peramban',
    tool_preview_title: 'Ambil bingkai pratinjau',
    tool_close_title: 'Tutup sesi peramban',
    action_revoke: 'Cabut kontrol',
    action_take_over: 'Ambil alih',
    command_revoke_all: 'Cabut semua kontrol peramban',
    panel_settings: 'Peramban Agen',
    adapter_browser_host: 'Eksekutor peramban terisolasi',
    perm_sessions_read_reason:
      'Mengikat setiap sesi peramban ke sesi agen pemiliknya.',
    perm_computer_control_reason:
      'Memulai dan mengendalikan peramban terisolasi pada runtime terpilih.',
    perm_process_launch_reason:
      'Menjalankan proses Chromium terisolasi pada runtime terpilih.',
    perm_network_connect_reason: 'Hanya membuka host yang Anda izinkan.',
    perm_files_write_reason:
      'Menyimpan tangkapan layar sementara hingga sesi peramban ditutup.',
    setting_allowed_hosts_label: 'Host yang diizinkan',
    setting_allowed_hosts_help:
      'Nama host dipisahkan koma yang boleh dikunjungi peramban (misalnya 127.0.0.1, localhost).',
    setting_idle_timeout_label: 'Batas waktu siaga (menit)',
    setting_run_timeout_label: 'Batas waktu tindakan (detik)',
    setting_preview_enabled_label:
      'Tampilkan bingkai pratinjau langsung di obrolan',
    state_live: 'Langsung',
    state_ended: 'Berakhir',
    state_revoked: 'Dicabut',
    state_unavailable: 'Tidak tersedia',
    ui_frame_sequence: 'Bingkai #{{seq}}',
    ui_no_frame: 'Bingkai pratinjau tidak tersedia',
    ui_revoked_notice:
      'Kontrol dicabut. Tidak ada tindakan peramban lanjutan yang akan dijalankan.',
    ui_takeover_notice: 'Anda mengambil alih sesi peramban ini.',
    diag_missing_control: 'Izin kontrol peramban tidak diberikan.',
    diag_missing_hosts: 'Belum ada host yang diizinkan yang dikonfigurasi.',
    error_control_revoked: 'Kontrol dicabut. Buka sesi baru untuk melanjutkan.',
    error_host_not_allowed: 'Host ini tidak ada dalam daftar izin.',
    error_browser_missing:
      'Tidak ditemukan peramban Chromium pada runtime ini.',
    error_session_not_owned: 'Sesi peramban ini milik sesi agen lain.',
  },
  extAgentGraph: {
    card_name: 'Grafik agen',
    card_summary: 'Peta langsung tugas, sesi, panggilan alat, dan subagen.',
    card_description:
      'Menampilkan tautan langsung antara tugas, sesi, panggilan alat, dan subagen. Buka node mana pun untuk melompat ke sumbernya. Sesi dan cabang yang tidak dapat Anda buka tidak akan pernah ditampilkan.',
    help_overview:
      'Buka Grafik agen di samping tugas atau sesi untuk memantau subagen dan eksekusi alat secara langsung. Klik node mana pun untuk memeriksa detail dan melompat ke sumbernya.',
    listing_task:
      'Pantau bagaimana tugas, sesi agen, panggilan alat, dan subagen terhubung secara waktu nyata.',
    listing_example:
      'Buka eksekusi tugas untuk melihat sesi, panggilan alat, dan eksekusi subagen yang didelegasikan dalam satu pohon.',
    listing_first_run: 'Buka Grafik agen',
    cap_live_graph: 'Grafik langsung tugas, sesi, panggilan alat, dan subagen',
    cap_jump_source: 'Lompat dari node mana pun ke sesi atau tugas sumbernya',
    cap_visibility_filter:
      'Pemfilteran visibilitas ketat untuk sesi dan cabang pribadi',
    keyword_graph: 'grafik',
    keyword_subagents: 'subagen',
    keyword_lineage: 'silsilah',
    panel_graph: 'Grafik agen',
    panel_overview: 'Ringkasan grafik agen',
    panel_settings: 'Grafik agen',
    action_open_graph: 'Buka di Grafik agen',
    action_open_source: 'Buka sumber',
    command_open_graph: 'Buka Grafik agen',
    perm_sessions_read_reason:
      'Membaca sesi, panggilan alat, dan subagen yang terlihat untuk menggambar grafik.',
    perm_tasks_read_reason: 'Menampilkan tugas mana yang memulai sebuah sesi.',
    'setting_window-hours_label': 'Rentang ringkasan (jam)',
    'setting_window-hours_help':
      'Berapa jam sesi terbaru yang disertakan dalam ringkasan (1 hingga 168).',
    'setting_max-sessions_label': 'Sesi dalam ringkasan',
    'setting_max-sessions_help':
      'Jumlah maksimum sesi yang ditampilkan dalam grafik ringkasan (1 hingga 100).',
    'setting_turns-per-session_label': 'Giliran per sesi',
    'setting_turns-per-session_help':
      'Berapa banyak giliran terbaru yang ditampilkan per sesi (1 hingga 20).',
    'setting_color-by_label': 'Warnai berdasarkan',
    'setting_color-by_help':
      'Pilih apakah node diwarnai berdasarkan jenis atau status langsung.',
    'setting_color-by_type': 'Jenis node',
    'setting_color-by_status': 'Status langsung',
    kind_task: 'Tugas',
    kind_session: 'Sesi',
    kind_turn: 'Giliran',
    kind_tool: 'Panggilan alat',
    kind_subagent: 'Subagen',
    kind_more: 'Langkah sebelumnya',
    status_running: 'Berjalan',
    status_waiting: 'Menunggu',
    status_queued: 'Dalam antrean',
    status_done: 'Selesai',
    status_failed: 'Gagal',
    status_cancelled: 'Dibatalkan',
    status_idle: 'Siaga',
    ui_empty: 'Belum ada aktivitas agen yang terlihat.',
    ui_filter_all: 'Semua node',
    ui_filter_active: 'Hanya yang aktif',
    ui_zoom_in: 'Perbesar',
    ui_zoom_out: 'Perkecil',
    ui_node_count: '{{count}} node',
    ui_earlier_steps: 'Langkah sebelumnya: +{{count}}',
    ui_click_to_show: 'Klik untuk meluaskan',
    state_truncated: 'Graf dipotong (batas simpul: {{count}}).',
    help_collapsed:
      'Giliran yang sudah selesai dimulai dalam keadaan diciutkan. Luaskan node untuk memeriksa langkah-langkahnya.',
    error_no_permission: 'Grafik memerlukan izin untuk membaca sesi agen.',
    error_no_task_permission: 'Grafik memerlukan izin untuk membaca tugas.',
    error_load_failed: 'Grafik tidak dapat membuka sumber. Coba lagi.',
    error_source_unavailable: 'Objek sumber tidak tersedia.',
    aria_graph_region: 'Panel grafik agen',
    aria_graph_canvas: 'Diagram grafik agen',
    aria_toggle_active: 'Alihkan filter node aktif',
    aria_toggle_color: 'Ganti mode pewarnaan node',
    aria_zoom_in: 'Perbesar grafik',
    aria_zoom_out: 'Perkecil grafik',
    aria_select_node: 'Periksa node {{label}}',
    aria_node_details: 'Detail node terpilih',
    aria_open_source: 'Buka objek sumber',
    aria_settings_region: 'Setelan grafik agen',
  },
  extAgentSessionInspector: {
    card_name: 'Inspektor',
    card_summary:
      'Statistik dan diagnostik sesi dengan penyamaran rahasia yang ketat.',
    card_description:
      'Menampilkan apa yang dicatat Rox untuk sesi agen: peristiwa dikelompokkan per giliran dan langkah, lokasi kegagalan berdasarkan peristiwa, serta statistik per giliran untuk token, cache, latensi, waktu model, dan waktu alat. Rahasia disembunyikan di UI dan ekspor. Sesi milik orang lain tetap tidak dapat diakses.',
    help_overview:
      'Buka Inspektor di samping sesi agen mana pun yang dapat Anda akses. Beralih antara Peristiwa dan Statistik, filter berdasarkan jenis peristiwa untuk menemukan kegagalan, atau ekspor JSON diagnostik tersamarkan.',
    listing_task:
      'Diagnosis kegagalan dan periksa statistik token serta latensi per giliran untuk sesi agen.',
    listing_example:
      'Filter sesi 3 giliran berdasarkan "tool" untuk menemukan panggilan yang gagal dan memeriksa riwayat giliran serta langkahnya.',
    listing_first_run: 'Buka Inspektor',
    cap_events_log:
      'Peristiwa dikelompokkan per giliran dan langkah dengan filter jenis dan pelacak kegagalan',
    cap_statistics:
      'Statistik per giliran: token, rasio hit cache, latensi token pertama, waktu model dan alat',
    cap_redacted_export:
      'Penyamaran rahasia berlapis di UI dan ekspor diagnostik JSON',
    keyword_inspector: 'inspektor',
    keyword_diagnostics: 'diagnostik',
    keyword_statistics: 'statistik',
    panel_inspector: 'Inspektor',
    panel_settings: 'Inspektor',
    action_open_inspector: 'Buka di Inspektor',
    action_export: 'Ekspor diagnostik',
    action_locate_failure: 'Temukan kegagalan',
    command_export_diagnostics: 'Ekspor diagnostik sesi',
    tool_inspect_session_title: 'Periksa diagnostik sesi',
    perm_sessions_read_reason:
      'Menampilkan peristiwa dan statistik tersamarkan untuk sesi yang sudah dapat Anda buka.',
    'setting_default-view_label': 'Tab bawaan',
    'setting_default-view_help':
      'Pilih apakah Inspektor dibuka pada Peristiwa atau Statistik.',
    'setting_extra-redaction-patterns_label': 'Pola penyamaran tambahan',
    'setting_extra-redaction-patterns_help':
      'Pola regex tambahan yang diterapkan di atas aturan penyamaran host; tidak dapat menonaktifkan aturan bawaan.',
    view_events: 'Peristiwa',
    view_statistics: 'Statistik',
    filter_type: 'Filter berdasarkan jenis',
    filter_failures_only: 'Hanya kegagalan',
    status_ok: 'OK',
    status_running: 'Berjalan',
    status_failed: 'Gagal',
    status_cancelled: 'Dibatalkan',
    ui_turn_step: 'Giliran {{turn}} · Langkah {{step}}',
    ui_ancestry: 'Giliran {{turn}} / Langkah {{step}}',
    ui_open_session_first:
      'Buka sesi agen untuk memeriksa peristiwa dan statistiknya.',
    ui_no_events: 'Tidak ada peristiwa yang cocok tercatat untuk sesi ini.',
    col_turn: 'Giliran',
    col_steps: 'Langkah',
    col_tokens: 'Token',
    col_cache: 'Cache',
    col_first_token: 'Token pertama',
    col_model_ms: 'Model',
    col_tool_ms: 'Alat',
    col_errors: 'Kesalahan',
    toast_export_ready:
      'Buka Inspektor pada sebuah sesi untuk mengunduh JSON diagnostik tersamarkan.',
    redacted: '[disembunyikan]',
    help_redaction:
      'Rahasia, header, argumen alat mentah, dan metadata disembunyikan di tampilan dan ekspor.',
    error_no_access: 'Anda tidak memiliki akses ke sesi ini.',
    error_no_permission: 'Inspektor memerlukan izin untuk membaca sesi agen.',
    aria_inspector_region: 'Panel inspektor sesi',
    aria_settings_region: 'Setelan inspektor sesi',
    aria_view_tabs: 'Tampilan inspektor',
    aria_tab_events: 'Tampilkan peristiwa sesi',
    aria_tab_statistics: 'Tampilkan statistik sesi',
    aria_locate_failure: 'Lompat ke peristiwa gagal pertama',
    aria_export_diagnostics: 'Ekspor JSON diagnostik tersamarkan',
    aria_failures_only: 'Tampilkan peristiwa gagal saja',
    aria_select_event:
      'Pilih peristiwa {{type}} pada giliran {{turn}} langkah {{step}}',
    aria_event_detail: 'Detail dan silsilah peristiwa terpilih',
    aria_stats_table: 'Statistik sesi per giliran',
  },
  extAgentTerminals: {
    card_name: 'Terminal agen',
    card_summary: 'Pantau terminal agen dan ambil alih kendali.',
    card_description:
      'Memberi agen terminal yang tetap terbuka di antara panggilan alat dan muncul sebagai tab di samping sesi. Anda dapat memantau outputnya, mengambil alih kendali, dan menghentikan perintah. Profil lain tidak melihat alirannya.',
    help_passwords:
      'Jangan pernah biarkan agen mengetik kata sandi. Masukkan sendiri.',
    listing_first_run: 'Buka terminal agen',
    panel_terminals: 'Terminal agen',
    panel_settings: 'Setelan terminal agen',
    action_take_over: 'Ambil kendali',
    action_stop: 'Hentikan',
    adapter_terminal: 'Adaptor eksekutor PTY terminal agen',
    tool_open_title: 'Buka terminal',
    tool_send_title: 'Kirim ke terminal',
    tool_read_title: 'Baca output terminal',
    tool_signal_title: 'Kirim sinyal ke terminal',
    tool_close_title: 'Tutup terminal',
    tool_list_title: 'Daftar terminal',
    perm_sessions_read_reason:
      'Mengaitkan terminal dengan sesi aktif dan profil pemiliknya.',
    perm_process_launch_reason: 'Menjalankan shell di mesin sesi.',
    'setting_max-agent-terminals_label': 'Jumlah maksimum terminal terbuka',
    'setting_max-read-bytes_label': 'Buffer baca maksimum (byte)',
    'setting_idle-silence-ms_label': 'Jendela hening siaga (ms)',
    'setting_timeout-ms_label': 'Batas waktu tunggu perintah (ms)',
    setting_cols_label: 'Kolom terminal',
    setting_rows_label: 'Baris terminal',
    badge_agent_control: 'Kendali agen',
    badge_user_control: 'Kendali pengguna',
    label_terminal_output: 'Output terminal',
    state_no_terminals: 'Tidak ada terminal aktif untuk sesi ini.',
    toast_stopped: 'Terminal dihentikan.',
    error_taken_over:
      'Anda mengendalikan terminal ini. Agen hanya dapat membacanya.',
    error_limit: 'Batas terminal tercapai. Tutup salah satu terlebih dahulu.',
    error_not_found: 'Terminal tidak ditemukan.',
  },
  extAgentTraces: {
    card_name: 'Jejak agen',
    card_summary:
      'Linimasa panggilan alat, penungguan, kesalahan, dan subagen dengan penyamaran rahasia.',
    card_description:
      'Lihat ke mana agen menghabiskan waktu di setiap giliran: panggilan alat, menunggu Anda, kesalahan, dan subagen. Filter span, temukan panggilan tumpang tindih terlama, bandingkan giliran, dan ekspor OTLP JSON atau HTML yang telah disamarkan.',
    help_overview:
      'Buka panel Jejak pada sesi agen mana pun yang terlihat untuk memeriksa total fase, menemukan panggilan tumpang tindih terlambat, dan mengekspor linimasa yang telah dibersihkan.',
    listing_task:
      'Periksa ke mana giliran agen menghabiskan waktu di antara alat, penungguan, kesalahan, dan subagen.',
    listing_example:
      'Temukan yang paling lambat dari tiga panggilan alat tumpang tindih dan ekspor cuplikan jejak yang telah disamarkan.',
    listing_first_run: 'Buka Jejak agen',
    cap_waterfall:
      'Waterfall giliran dengan rincian fase dan gabungan interval',
    cap_slowest_call: 'Sorotan otomatis untuk panggilan tumpang tindih terlama',
    cap_redacted_export:
      'Penyamaran rahasia di UI serta ekspor OTLP JSON dan HTML',
    keyword_traces: 'jejak',
    keyword_waterfall: 'waterfall',
    keyword_otlp: 'otlp',
    panel_trace: 'Jejak',
    panel_overview: 'Jejak',
    panel_settings: 'Jejak agen',
    action_trace_session: 'Lacak sesi ini',
    action_export_otlp: 'Ekspor OTLP JSON',
    action_export_html: 'Ekspor cuplikan HTML',
    command_open_traces: 'Buka Jejak agen',
    tool_agent_traces_title: 'Periksa jejak agen',
    perm_sessions_read_reason:
      'Membaca proyeksi log tersamarkan dari sesi yang dapat Anda buka untuk menyusun linimasa.',
    perm_network_connect_reason:
      'Opsional: kirim jejak OTLP tersamarkan ke host kolektor yang Anda konfigurasikan.',
    'setting_redaction-patterns_label': 'Pola penyamaran tambahan',
    'setting_redaction-patterns_help':
      'Pola regex dipisahkan koma atau baris baru yang ditambahkan di atas aturan rahasia bawaan.',
    'setting_export-includes-arguments_label':
      'Sertakan argumen tersamarkan dalam ekspor',
    'setting_export-includes-arguments_help':
      'Nonaktif secara bawaan. Bahkan saat aktif, semua rahasia terdeteksi diganti dengan [redacted].',
    'setting_otlp-endpoint_label': 'Endpoint jejak OTLP/HTTP',
    'setting_otlp-endpoint_help':
      'URL kolektor opsional untuk ekspor giliran otomatis.',
    'setting_auto-export_label': 'Ekspor otomatis giliran yang selesai',
    'setting_auto-export_help':
      'Nonaktif secara bawaan. Memerlukan izin opsional network.connect.',
    phase_waiting: 'Menunggu Anda',
    phase_startup: 'Memulai',
    phase_compaction: 'Pemadatan',
    phase_tools: 'Alat',
    phase_subagents: 'Subagen',
    phase_writing: 'Menulis',
    phase_thinking: 'Berpikir',
    phase_model: 'Model',
    filter_all: 'Semua',
    filter_tools: 'Alat',
    filter_subagents: 'Subagen',
    filter_waits: 'Penungguan',
    filter_errors: 'Kesalahan',
    label_slowest: 'Panggilan terlambat',
    ui_turn_label: 'Giliran #{{index}}',
    ui_compare_none: 'Tanpa perbandingan',
    ui_compare_heading: 'Perbandingan giliran',
    ui_filter_placeholder: 'Filter span…',
    ui_open_session_first: 'Buka sesi agen untuk memeriksa jejaknya.',
    ui_no_turns: 'Belum ada giliran yang tercatat untuk sesi ini.',
    ui_timing_unavailable:
      'Riwayat pemutaran ulang terdeteksi: waktu per span mungkin berupa perkiraan.',
    help_redaction:
      'Tampilan UI dan ekspor mengganti kunci, token, dan kata sandi dengan [redacted].',
    error_no_permission: 'Jejak agen memerlukan izin untuk membaca sesi agen.',
    error_no_turn: 'Sesi ini tidak memiliki giliran tersebut.',
    error_export_blocked:
      'Ekspor otomatis memerlukan izin opsional network.connect.',
    error_collector_failed: 'Kolektor OTLP tidak menerima jejak tersebut.',
    aria_traces_region: 'Panel jejak agen',
    aria_overview_region: 'Ringkasan jejak agen',
    aria_settings_region: 'Setelan jejak agen',
    aria_select_turn: 'Pilih giliran',
    aria_compare_turn: 'Pilih giliran untuk dibandingkan',
    aria_filter_query: 'Filter span berdasarkan teks',
    aria_filter_kind: 'Filter span berdasarkan kategori',
    aria_export_otlp: 'Ekspor OTLP JSON tersamarkan',
    aria_export_html: 'Ekspor cuplikan HTML tersamarkan',
  },
  extCatalogSources: {
    card_name: 'Sumber katalog',
    card_summary:
      'Impor indeks ekstensi eksternal bertanda tangan ke antrean draf kurator.',
    card_description:
      'Menambahkan sumber indeks ekstensi pihak ketiga bertanda tangan untuk kurator. Setiap entri terverifikasi disiapkan secara ketat sebagai draf untuk ditinjau kurator — tidak ada yang diterbitkan otomatis atau dapat diinstal langsung. Menonaktifkan ekstensi ini tetap menjaga Rox Marketplace utama berfungsi.',
    help_overview:
      'Konfigurasikan setiap URL sumber dengan kunci publik Ed25519 yang disematkan. Tanda tangan yang tidak valid atau tidak ada akan ditolak sebelum draf dibuat.',
    listing_first_run: 'Buka antrean draf kurator',
    panel_settings: 'Sumber katalog',
    panel_drafts: 'Draf kurator (eksternal)',
    command_import: 'Impor indeks bertanda tangan ke draf kurator',
    tool_read_title: 'Daftar sumber katalog dan draf',
    perm_network_connect_reason:
      'Mengunduh berkas indeks bertanda tangan beserta tanda tangan Ed25519 terpisahnya.',
    perm_profile_read_reason:
      'Membaca sumber katalog eksternal yang dikonfigurasi dan draf yang disiapkan.',
    perm_profile_write_reason:
      'Menyimpan definisi sumber katalog eksternal dan kunci publik yang disematkan.',
    perm_catalog_propose_reason:
      'Ajukan entri ekstensi eksternal terverifikasi sebagai draf kurator tanpa memublikasikan atau memasangnya.',
    setting_sources_label: 'Sumber indeks bertanda tangan',
    setting_sources_help:
      'Daftar URL indeks HTTPS yang dipasangkan dengan kunci publik Ed25519 yang disematkan.',
    setting_max_bytes_label: 'Ukuran indeks maksimum (byte)',
    setting_timeout_label: 'Batas waktu pengambilan (ms)',
    ui_draft_badge: 'Draf (perlu tinjauan kurator)',
    ui_no_drafts: 'Belum ada draf indeks eksternal yang disiapkan',
    ui_source_hash: 'Hash konten: {{hash}}',
    ui_import_requested:
      'Impor indeks bertanda tangan disiapkan ke draf kurator',
    error_signature_invalid:
      'Tanda tangan indeks tidak cocok dengan kunci yang disematkan. Tidak ada yang diimpor.',
    error_signature_missing:
      'Indeks tidak memiliki tanda tangan terpisah. Tidak ada yang diimpor.',
    error_not_curator: 'Hanya kurator yang dapat mengimpor indeks eksternal.',
    error_fetch_failed: 'Indeks tidak dapat diunduh.',
    error_too_large: 'Indeks melebihi ukuran maksimum yang diizinkan.',
    diag_no_network:
      'Izin jaringan tidak diberikan; impor indeks eksternal dinonaktifkan.',
    diag_invalid_source_url:
      'Satu atau beberapa URL sumber yang dikonfigurasi bukan endpoint HTTPS yang valid.',
  },
  extChatStyling: {
    card_name: 'Gaya Percakapan',
    card_summary:
      'Gaya pesan, kolom tulis, dan aktivitas yang dapat dikembalikan menggunakan token desain Rox pada tema terang dan gelap.',
    card_description:
      'Menawarkan gaya alternatif untuk pesan pengguna, kolom tulis, baris alat, dan indikator kerja yang dibangun secara ketat di atas token desain semantik Rox. Berfungsi di tema terang maupun gelap, mempertahankan draf dan fokus lintas pengalihan, serta langsung memulihkan tampilan bawaan saat dinonaktifkan.',
    help_overview:
      'Animasi mati otomatis saat sistem Anda meminta pengurangan gerakan. Menonaktifkan akan memulihkan gaya bawaan tanpa atribut tersisa.',
    listing_first_run: 'Pratinjau Gaya Percakapan',
    panel_style_preview: 'Pratinjau Gaya Percakapan',
    panel_settings: 'Gaya Percakapan',
    command_toggle_styling: 'Alihkan gaya percakapan',
    'setting_user-bubbles_label': 'Gelembung untuk pesan pengguna',
    setting_composer_label: 'Gaya kolom tulis',
    setting_composer_default: 'Standar',
    setting_composer_raised: 'Terangkat',
    'setting_tool-rows_label': 'Baris panggilan alat',
    'setting_tool-rows_surface': 'Permukaan terisi',
    'setting_tool-rows_outline': 'Garis tepi',
    'setting_tool-rows_plain': 'Polos',
    'setting_compact-work-rows_label': 'Baris kerja ringkas',
    'setting_work-indicator_label': 'Indikator kerja',
    'setting_work-indicator_rox': 'Standar',
    'setting_work-indicator_grid': 'Kisi',
    'setting_work-indicator_dots': 'Titik',
    'setting_label-shimmer_label': 'Kilau pada label kerja aktif',
    'setting_code-chips_label': 'Chip kode sebaris bergaris tepi',
    ui_preview_user_msg: 'Pratinjau draf pesan',
    ui_preview_tool_row: 'Menjalankan pemeriksaan di ruang kerja',
    error_variant_invalid:
      'Varian gaya tidak valid ditolak; tampilan percakapan bawaan dipertahankan.',
    diag_variant_unmounted:
      'Gaya obrolan aktif tetapi belum ada root obrolan yang terpasang.',
  },
  extComputerControl: {
    card_name: 'Kontrol komputer',
    card_summary:
      'Biarkan agen bekerja di satu jendela pilihan Anda di macOS atau Windows.',
    card_description:
      'Agen hanya dapat melihat dan mengoperasikan jendela yang Anda pilih. Kata sandi, layar masuk, permintaan izin, dan jendela lainnya tetap di luar jangkauan. Mencabut akses langsung menghentikan input.',
    tool_act_title: 'Operasikan jendela terpilih',
    adapter_desktop_title: 'Adaptor kontrol jendela desktop',
    panel_settings: 'Kontrol komputer',
    perm_computer_control_reason:
      'Mengamati dan mengirim klik atau ketikan hanya ke satu jendela yang Anda pilih.',
    perm_sessions_read_reason:
      'Mengikat sewa akses jendela ke sesi agen aktif.',
    perm_process_launch_reason:
      'Menjalankan pembantu desktop Rox bertanda tangan di macOS atau Windows.',
    setting_system_input_label:
      'Izinkan permintaan untuk menggunakan mouse dan papan ketik sistem',
    setting_lease_label: 'Akses berakhir setelah (menit)',
    setting_max_hold_label: 'Durasi tahan mouse maksimum (ms)',
    setting_protected_apps_label:
      'Aplikasi tambahan yang tidak boleh disentuh agen (dipisahkan koma)',
    setting_screenshot_edge_label: 'Sisi panjang maksimum tangkapan layar (px)',
    picker_title: 'Pilih jendela untuk agen',
    picker_empty: 'Tidak ada jendela yang dapat dibagikan saat ini.',
    action_grant_window: 'Bagikan jendela terpilih',
    action_revoke: 'Cabut akses',
    action_stop: 'Hentikan kontrol komputer',
    status_ready: 'Siap untuk pemilihan jendela',
    error_protected_surface:
      'Jendela ini dilindungi dan tidak dapat dikendalikan.',
    error_window_not_selected:
      'Agen hanya dapat bekerja di jendela yang Anda pilih.',
    error_secure_field_focused: 'Input dijeda saat kolom kata sandi aktif.',
    error_lease_revoked: 'Akses telah dicabut. Pilih jendela lagi.',
    error_lease_expired: 'Akses kedaluwarsa. Pilih jendela lagi.',
    error_session_locked: 'Layar terkunci. Kontrol komputer dijeda.',
    error_helper_unavailable: 'Pembantu tidak berjalan. Buka setelan ekstensi.',
    error_os_permission_missing:
      'Berikan izin Aksesibilitas dan Perekaman Layar kepada pembantu Rox di setelan sistem.',
    error_unsupported_platform:
      'Kontrol komputer hanya bekerja di desktop macOS dan Windows.',
    help_undo:
      'Input yang sudah terkirim tidak dapat diurungkan. Periksa jendela sebelum langkah berikutnya.',
  },
  extConnectionsManager: {
    card_name: 'Koneksi',
    card_summary: 'Kelola konektor dan server MCP eksternal.',
    card_description:
      'Satu halaman untuk aplikasi terhubung dan server MCP kustom Anda. Tambahkan server, uji, aktifkan atau nonaktifkan, dan hapus. Server yang nonaktif tidak memberikan alat apa pun kepada agen.',
    help_overview:
      'Menonaktifkan ekstensi tetap menyimpan server MCP Anda di Setelan. Menghapus server akan menghapus izin OAuth-nya.',
    listing_first_run: 'Tambah server MCP',
    page_connections_title: 'Koneksi',
    action_add: 'Tambah server MCP',
    action_test: 'Uji koneksi',
    action_enable: 'Aktifkan',
    action_disable: 'Nonaktifkan',
    action_remove: 'Hapus',
    tool_probe_title: 'Uji koneksi server MCP',
    tool_invoke_title: 'Panggil alat MCP terkelola',
    perm_connections_manage_reason:
      'Menampilkan, menambahkan, mengaktifkan, menonaktifkan, menguji, dan menghapus server MCP Anda.',
    perm_sessions_read_reason:
      'Menyegarkan status koneksi untuk sesi yang terbuka.',
    perm_network_connect_reason:
      'Memeriksa server tersimpan yang lolos pelindung alamat dan daftar izin organisasi.',
    setting_allowed_hosts_label: 'Host server yang diizinkan',
    setting_allowed_hosts_help:
      'Pola host dipisahkan koma (mis. mcp.example.com, *.example.com). Jika kosong, hanya pelindung alamat Rox yang digunakan.',
    setting_confirm_before_enable_label:
      'Konfirmasi sebelum mengaktifkan server',
    form_name_label: 'Nama server',
    form_url_label: 'URL server',
    status_enabled: 'Aktif',
    status_disabled: 'Nonaktif',
    test_ok: 'Terhubung. Alat: {{count}}',
    test_failed: 'Tidak dapat terhubung: {{reason}}',
    ui_empty: 'Belum ada server MCP kustom yang ditambahkan.',
    ui_server_added: 'Server {{name}} ditambahkan.',
    error_host_not_allowed: 'Organisasi Anda tidak mengizinkan alamat ini.',
    error_name_taken: 'Server dengan nama ini sudah ada.',
    error_conflict: 'Daftar telah berubah. Tinjau kembali lalu coba lagi.',
    error_invalid_draft: 'Periksa nama server, URL, dan header.',
    confirm_enable:
      'Server ini akan menerima permintaan yang dibuat oleh agen Anda. Aktifkan?',
    diag_missing_permission:
      'Berikan izin connections.manage untuk mengelola server MCP.',
  },
  extConnectorDingtalk: {
    card_name: 'Data kerja DingTalk',
    card_summary: 'Baca jadwal DingTalk Anda dari Rox melalui dws.',
    card_description:
      'Hubungkan akun DingTalk yang digunakan dws di komputer Anda. Agen membaca jadwal yang dapat dilihat akun Anda. Otorisasi yang ditolak menghentikan tindakan: Rox tidak mencoba ulang dan tidak memulai sesi masuk baru. Rox tidak menginstal dws.',
    tool_run_title: 'Baca jadwal DingTalk',
    adapter_cli_title: 'Adaptor penyedia dws',
    setting_bin_dir_label: 'Folder berisi dws',
    setting_allow_changes_label: 'Izinkan perubahan',
    setting_timeout_label: 'Batas waktu perintah (ms)',
    help_admin:
      'Administrator organisasi Anda harus mengizinkan akses CLI di konsol pengembang DingTalk.',
    detail_connected_as: 'Masuk sebagai {{name}}, {{corp}}',
    account_title: 'Akun DingTalk',
    status_connected: 'Terhubung',
    status_disconnected: 'Tidak terhubung',
    status_checking: 'Memeriksa',
    status_unavailable: 'Tidak tersedia',
    action_connect: 'Hubungkan DingTalk',
    action_sign_out: 'Keluar',
    action_retry: 'Coba lagi',
    action_cancel: 'Batal',
    action_open: 'Buka halaman otorisasi',
    sign_out_body:
      'Tindakan ini juga mengeluarkan CLI di terminal Anda sendiri pada komputer tersebut.',
    perm_launch: 'Menjalankan CLI vendor dws di komputer yang dipilih.',
    perm_read: 'Membaca data yang dapat dilihat akun Anda.',
    perm_write: 'Mengubah data setelah Anda mengizinkannya.',
    perm_connect: 'Masuk dan keluar dari akun.',
    help_shared:
      'CLI menyimpan satu sesi masuk per komputer. Rox dan terminal Anda berbagi sesi tersebut.',
    help_disable:
      'Menonaktifkan ekstensi akan menghapus alat, panduan, dan bagian akunnya. Dokumen dan sesi Rox Anda tetap ada.',
    error_cli_missing:
      'dws tidak terinstal di komputer ini. Rox tidak menginstalnya. Instal sendiri atau atur foldernya di Setelan.',
    error_cli_not_executable:
      'dws ditemukan tetapi tidak dapat dijalankan. Periksa izin berkas.',
    error_platform: 'DingTalk tidak didukung di platform komputer ini.',
    error_no_runtime: 'Pilih komputer untuk ekstensi ini terlebih dahulu.',
    error_signed_out:
      'DingTalk tidak terhubung. Hubungkan di halaman ekstensi.',
    error_unverified:
      'Sesi masuk DingTalk tidak dapat dikonfirmasi. Coba lagi.',
    error_auth_denied:
      'Otorisasi ditolak. Tidak ada yang ditulis dan tidak ada sesi masuk baru yang dimulai.',
    error_change_not_allowed:
      'Tindakan ini mengubah data. Perubahan tidak diizinkan untuk ekstensi ini.',
    error_command_failed: 'Perintah gagal.',
    error_timeout: 'Perintah tidak selesai tepat waktu.',
    error_output_too_large: 'Perintah mengembalikan lebih dari 1 MiB.',
    error_revoked: 'Akses telah dicabut. Perintah tidak dijalankan.',
  },
  extConnectorFeishu: {
    card_name: 'Dokumen Feishu / Lark',
    card_summary: 'Baca dan edit dokumen Feishu dari Rox melalui lark-cli.',
    card_description:
      'Hubungkan akun Feishu atau Lark yang sudah digunakan lark-cli di komputer Anda. Agen membuka dokumen yang dapat Anda akses dan, setelah Anda mengizinkan perubahan, mengeditnya. Rox tidak menginstal lark-cli.',
    tool_run_title: 'Jalankan tindakan dokumen Feishu',
    adapter_cli_title: 'Adaptor penyedia lark-cli',
    setting_bin_dir_label: 'Folder berisi lark-cli',
    setting_allow_changes_label: 'Izinkan perubahan',
    setting_timeout_label: 'Batas waktu perintah (ms)',
    settings_link_app: 'Tautkan aplikasi',
    error_no_app:
      'Belum ada aplikasi Feishu yang ditautkan di lark-cli. Tautkan aplikasi terlebih dahulu.',
    confirm_replace_app:
      'Menautkan aplikasi lain akan mengganti konfigurasi lark-cli saat ini beserta sesi masuknya.',
    account_title: 'Akun Feishu',
    status_connected: 'Terhubung',
    status_disconnected: 'Tidak terhubung',
    status_checking: 'Memeriksa',
    status_unavailable: 'Tidak tersedia',
    action_connect: 'Hubungkan Feishu',
    action_sign_out: 'Keluar',
    action_retry: 'Coba lagi',
    action_cancel: 'Batal',
    action_open: 'Buka halaman otorisasi',
    sign_out_body:
      'Tindakan ini juga mengeluarkan CLI di terminal Anda sendiri pada komputer tersebut.',
    perm_launch: 'Menjalankan CLI vendor lark-cli di komputer yang dipilih.',
    perm_read: 'Membaca data yang dapat dilihat akun Anda.',
    perm_write: 'Mengubah data setelah Anda mengizinkannya.',
    perm_connect: 'Masuk dan keluar dari akun.',
    help_shared:
      'CLI menyimpan satu sesi masuk per komputer. Rox dan terminal Anda berbagi sesi tersebut.',
    help_disable:
      'Menonaktifkan ekstensi akan menghapus alat, panduan, dan bagian akunnya. Dokumen dan sesi Rox Anda tetap ada.',
    error_cli_missing:
      'lark-cli tidak terinstal di komputer ini. Rox tidak menginstalnya. Instal sendiri atau atur foldernya di Setelan.',
    error_cli_not_executable:
      'lark-cli ditemukan tetapi tidak dapat dijalankan. Periksa izin berkas.',
    error_platform: 'Feishu tidak didukung di platform komputer ini.',
    error_no_runtime: 'Pilih komputer untuk ekstensi ini terlebih dahulu.',
    error_signed_out: 'Feishu tidak terhubung. Hubungkan di halaman ekstensi.',
    error_unverified: 'Sesi masuk Feishu tidak dapat dikonfirmasi. Coba lagi.',
    error_auth_denied:
      'Otorisasi ditolak. Tidak ada yang ditulis dan tidak ada sesi masuk baru yang dimulai.',
    error_change_not_allowed:
      'Tindakan ini mengubah data. Perubahan tidak diizinkan untuk ekstensi ini.',
    error_command_failed: 'Perintah gagal.',
    error_timeout: 'Perintah tidak selesai tepat waktu.',
    error_output_too_large: 'Perintah mengembalikan lebih dari 1 MiB.',
    error_revoked: 'Akses telah dicabut. Perintah tidak dijalankan.',
  },
  extConnectorTencentMeeting: {
    card_name: 'Tencent Meeting',
    card_summary: 'Lihat jadwal Tencent Meeting Anda di Rox melalui tmeet.',
    card_description:
      'Hubungkan akun Tencent Meeting yang digunakan tmeet di komputer Anda. Agen menampilkan daftar rapat hari ini dalam zona waktu Anda. Mengubah rapat memerlukan izin terpisah Anda. Rox tidak menginstal tmeet.',
    tool_run_title: 'Tampilkan atau perbarui jadwal Tencent Meeting',
    adapter_cli_title: 'Adaptor penyedia tmeet',
    setting_bin_dir_label: 'Folder berisi tmeet',
    setting_allow_changes_label: 'Izinkan perubahan',
    setting_timeout_label: 'Batas waktu perintah (ms)',
    setting_time_zone_label: 'Zona waktu untuk daftar rapat',
    detail_connected_as: 'Masuk sebagai {{name}}',
    help_tz: 'Waktu ditampilkan dalam zona waktu profil Rox Anda.',
    account_title: 'Akun Tencent Meeting',
    status_connected: 'Terhubung',
    status_disconnected: 'Tidak terhubung',
    status_checking: 'Memeriksa',
    status_unavailable: 'Tidak tersedia',
    action_connect: 'Hubungkan Tencent Meeting',
    action_sign_out: 'Keluar',
    action_retry: 'Coba lagi',
    action_cancel: 'Batal',
    action_open: 'Buka halaman otorisasi',
    sign_out_body:
      'Tindakan ini juga mengeluarkan CLI di terminal Anda sendiri pada komputer tersebut.',
    perm_launch: 'Menjalankan CLI vendor tmeet di komputer yang dipilih.',
    perm_read: 'Membaca data yang dapat dilihat akun Anda.',
    perm_write: 'Mengubah data setelah Anda mengizinkannya.',
    perm_connect: 'Masuk dan keluar dari akun.',
    help_shared:
      'CLI menyimpan satu sesi masuk per komputer. Rox dan terminal Anda berbagi sesi tersebut.',
    help_disable:
      'Menonaktifkan ekstensi akan menghapus alat, panduan, dan bagian akunnya. Dokumen dan sesi Rox Anda tetap ada.',
    error_cli_missing:
      'tmeet tidak terinstal di komputer ini. Rox tidak menginstalnya. Instal sendiri atau atur foldernya di Setelan.',
    error_cli_not_executable:
      'tmeet ditemukan tetapi tidak dapat dijalankan. Periksa izin berkas.',
    error_platform: 'Tencent Meeting tidak didukung di platform komputer ini.',
    error_no_runtime: 'Pilih komputer untuk ekstensi ini terlebih dahulu.',
    error_signed_out:
      'Tencent Meeting tidak terhubung. Hubungkan di halaman ekstensi.',
    error_unverified:
      'Sesi masuk Tencent Meeting tidak dapat dikonfirmasi. Coba lagi.',
    error_auth_denied:
      'Otorisasi ditolak. Tidak ada yang ditulis dan tidak ada sesi masuk baru yang dimulai.',
    error_change_not_allowed:
      'Tindakan ini mengubah data. Perubahan tidak diizinkan untuk ekstensi ini.',
    error_command_failed: 'Perintah gagal.',
    error_timeout: 'Perintah tidak selesai tepat waktu.',
    error_output_too_large: 'Perintah mengembalikan lebih dari 1 MiB.',
    error_revoked: 'Akses telah dicabut. Perintah tidak dijalankan.',
  },
  extConnectorWecom: {
    card_name: 'Direktori WeCom',
    card_summary:
      'Cari rekan kerja di direktori WeCom dari Rox melalui wecom-cli.',
    card_description:
      'Hubungkan bot WeCom yang digunakan wecom-cli di komputer Anda. Agen mencari direktori berdasarkan nama dan menampilkan departemen serta jabatan orang tersebut. Rox tidak menginstal wecom-cli.',
    tool_run_title: 'Cari direktori WeCom',
    adapter_cli_title: 'Adaptor penyedia wecom-cli',
    setting_bin_dir_label: 'Folder berisi wecom-cli',
    setting_allow_changes_label: 'Izinkan perubahan',
    setting_timeout_label: 'Batas waktu perintah (ms)',
    help_no_revoke:
      'wecom-cli tidak dapat mencabut otorisasinya. Memutuskan koneksi akan langsung memblokir setiap perintah di Rox. Sesi masuk CLI di komputer tetap aktif sampai Anda menghapusnya sendiri.',
    action_disconnect: 'Putuskan koneksi',
    action_change_bot: 'Ganti bot',
    account_title: 'Akun WeCom',
    status_connected: 'Terhubung',
    status_disconnected: 'Tidak terhubung',
    status_checking: 'Memeriksa',
    status_unavailable: 'Tidak tersedia',
    action_connect: 'Hubungkan WeCom',
    action_sign_out: 'Keluar',
    action_retry: 'Coba lagi',
    action_cancel: 'Batal',
    action_open: 'Buka halaman otorisasi',
    sign_out_body:
      'Tindakan ini juga mengeluarkan CLI di terminal Anda sendiri pada komputer tersebut.',
    perm_launch: 'Menjalankan CLI vendor wecom-cli di komputer yang dipilih.',
    perm_read: 'Membaca data yang dapat dilihat akun Anda.',
    perm_write: 'Mengubah data setelah Anda mengizinkannya.',
    perm_connect: 'Menghubungkan dan memutuskan akun WeCom.',
    help_shared:
      'CLI menyimpan satu sesi masuk per komputer. Rox dan terminal Anda berbagi sesi tersebut.',
    help_disable:
      'Menonaktifkan ekstensi akan menghapus alat, panduan, dan bagian akunnya. Dokumen dan sesi Rox Anda tetap ada.',
    error_cli_missing:
      'wecom-cli tidak terinstal di komputer ini. Rox tidak menginstalnya. Instal sendiri atau atur foldernya di Setelan.',
    error_cli_not_executable:
      'wecom-cli ditemukan tetapi tidak dapat dijalankan. Periksa izin berkas.',
    error_platform: 'WeCom tidak didukung di platform komputer ini.',
    error_no_runtime: 'Pilih komputer untuk ekstensi ini terlebih dahulu.',
    error_signed_out: 'WeCom tidak terhubung. Hubungkan di halaman ekstensi.',
    error_unverified: 'Sesi masuk WeCom tidak dapat dikonfirmasi. Coba lagi.',
    error_auth_denied:
      'Otorisasi ditolak. Tidak ada yang ditulis dan tidak ada sesi masuk baru yang dimulai.',
    error_change_not_allowed:
      'Tindakan ini mengubah data. Perubahan tidak diizinkan untuk ekstensi ini.',
    error_command_failed: 'Perintah gagal.',
    error_timeout: 'Perintah tidak selesai tepat waktu.',
    error_output_too_large: 'Perintah mengembalikan lebih dari 1 MiB.',
    error_revoked: 'Akses telah dicabut. Perintah tidak dijalankan.',
  },
  extControlPackage: {
    card_name: 'Paket penerimaan kontrol',
    card_summary:
      'Paket khusus pengujian dengan perintah, panel samping, dan penangan peristiwa untuk memverifikasi ekstensibilitas host.',
    card_description:
      'Terhubung melalui Rox Extension SDK standar tanpa pengecualian khusus di sisi host. Dikecualikan dari 50 adaptasi katalog terkurasi.',
    listing_task:
      'Verifikasi pendaftaran perintah, panel, dan peristiwa, pemeriksaan izin, serta pembersihan bersih.',
    listing_example:
      'Jalankan perintah ping kontrol, periksa panel samping, kirim peristiwa dua kali, dan nonaktifkan paket.',
    listing_first_run: 'Jalankan ping kontrol',
    cap_command: 'Mendaftarkan satu tindakan palet perintah',
    cap_panel: 'Menampilkan satu panel samping pada dokumen dan tugas',
    cap_event:
      'Menangani object.opened dan notification.received secara idempoten',
    command_ping: 'Kontrol: jalankan pemeriksaan ping',
    command_ping_keyword: 'kontrol ping penerimaan',
    panel_title: 'Status paket kontrol',
    panel_no_target: 'Tidak ada objek aktif',
    panel_target_label: 'Target',
    panel_ping_count_label: 'Ping selesai',
    panel_last_marker_label: 'Penanda terakhir',
    panel_event_count_label: 'Peristiwa unik',
    panel_none: 'Tidak ada',
    perm_tasks_read_reason:
      'Membaca daftar tugas terbatas saat perintah ping kontrol dijalankan untuk membuktikan penegakan izin host.',
    setting_marker_prefix_label: 'Awalan penanda',
    setting_marker_prefix_help:
      'Awalan yang ditulis ke penanda ping di penyimpanan ekstensi.',
    toast_ping_done: 'Ping kontrol {{marker}} ({{count}} tugas)',
    diag_not_active: 'Paket kontrol tidak aktif.',
    diag_permission_missing:
      'Kapabilitas tasks.read yang diperlukan tidak diberikan.',
  },
  extConversationGroups: {
    card_name: 'Grup Percakapan',
    card_summary:
      'Urutkan dan kelompokkan percakapan ke dalam bagian yang dapat diciutkan dengan tindakan massal berizin.',
    card_description:
      'Mengatur percakapan dengan pengurutan manual, mode sortir, dan bagian yang dapat diciutkan. Menjalankan tindakan massal di seluruh percakapan terpilih sambil memeriksa izin per item dan melaporkan hasil sebagian. Urutan tersimpan lintas mulai ulang per profil.',
    help_overview:
      'Ubah urutan sortir ke Manual untuk menyeret percakapan ke urutan kustom, atau pilih beberapa percakapan untuk tindakan massal.',
    listing_first_run: 'Buka Grup Percakapan',
    panel_groups: 'Grup Percakapan',
    panel_settings: 'Grup Percakapan',
    action_bulk: 'Tindakan percakapan massal',
    command_collapse_all: 'Ciutkan semua bagian percakapan',
    perm_sessions_read_reason:
      'Menampilkan daftar percakapan yang dapat Anda buka untuk mengurutkan dan mengelompokkannya.',
    perm_sessions_write_reason:
      'Mengarsipkan, memulihkan, atau menandai percakapan terpilih yang izinnya Anda miliki.',
    perm_profile_read_reason:
      'Membatasi urutan tersimpan, grup kustom, dan bagian diciutkan pada profil aktif.',
    'setting_sort-mode_label': 'Urutan sortir',
    'setting_sort-mode_manual': 'Manual',
    'setting_sort-mode_recent': 'Terbaru',
    'setting_sort-mode_waiting': 'Menunggu terlama',
    'setting_sort-mode_created': 'Tanggal dibuat',
    'setting_group-by_label': 'Kelompokkan berdasarkan',
    'setting_group-by_none': 'Tidak ada',
    'setting_group-by_status': 'Status',
    'setting_group-by_type': 'Jenis',
    'setting_group-by_custom': 'Grup kustom',
    'setting_confirm-bulk_label':
      'Tanyakan sebelum menjalankan tindakan massal',
    ui_result_partial:
      '{{done}} selesai, {{refused}} ditolak, {{unchanged}} tidak berubah',
    ui_ungrouped: 'Tanpa grup',
    ui_empty: 'Tidak ada percakapan di bagian ini',
    error_no_permission: 'Anda tidak dapat mengubah percakapan ini.',
    error_order_not_saved: 'Tidak dapat menyimpan urutan percakapan.',
    diag_missing_sessions_read:
      'Grup Percakapan memerlukan sessions.read untuk menampilkan percakapan.',
    diag_missing_sessions_write:
      'Tindakan massal tidak tersedia karena sessions.write dicabut.',
  },
  extConversationTitles: {
    card_name: 'Judul mengikuti percakapan',
    card_summary:
      'Perbarui judul otomatis saat topik berubah sambil mempertahankan judul manual.',
    card_description:
      'Saat topik percakapan berubah, judul otomatisnya diperbarui dari prompt Anda menggunakan model.call dan sessions.rename. Judul yang sudah sesuai tetap dipertahankan kata demi kata, dan judul yang diedit manual tidak pernah ditimpa.',
    help_overview:
      'Menonaktifkan ekstensi mempertahankan semua judul saat ini dan membiarkan penamaan pesan pertama bawaan tetap aktif. Gunakan "Pertahankan judul ini" untuk mengunci judul mana pun dari pembaruan otomatis.',
    listing_first_run: 'Segarkan judul percakapan sekarang',
    command_refresh_title: 'Segarkan judul sekarang',
    keyword_title: 'judul',
    keyword_rename: 'ubah nama',
    action_pin_title: 'Pertahankan judul ini',
    panel_settings: 'Judul mengikuti percakapan',
    perm_sessions_read_reason:
      'Membaca pesan prompt Anda untuk memutuskan apakah judul perlu diperbarui.',
    perm_sessions_write_reason:
      'Mengubah nama percakapan yang judulnya dibuat secara otomatis.',
    perm_model_call_reason:
      'Meminta model cepat untuk judul ringkas saat topik berubah.',
    'setting_target-words_label': 'Target panjang judul (kata)',
    'setting_target-words_help':
      'Target jumlah kata untuk judul non-CJK, dari 1 hingga 20.',
    'setting_target-cjk-characters_label':
      'Target panjang judul (karakter CJK)',
    'setting_target-cjk-characters_help':
      'Target jumlah karakter untuk judul CJK, dari 2 hingga 40.',
    'setting_max-input-bytes_label': 'Input prompt maksimum (byte)',
    'setting_max-input-bytes_help':
      'Percakapan yang melebihi batas byte JSON ini dilewati tanpa pemotongan.',
    'setting_max-output-tokens_label': 'Token output maksimum',
    'setting_max-output-tokens_help':
      'Batas token untuk respons model judul, dari 8 hingga 128.',
    'setting_timeout-ms_label': 'Batas waktu model (ms)',
    'setting_timeout-ms_help':
      'Waktu tunggu maksimum untuk satu panggilan pembuatan judul, dari 1000 hingga 60000 ms.',
    setting_scope_label: 'Tempat judul disegarkan',
    setting_scope_help:
      'Pilih obrolan AI klasik saja atau obrolan AI klasik dan sesi agen.',
    setting_scope_classic: 'Hanya obrolan AI klasik',
    setting_scope_all: 'Obrolan AI klasik dan sesi agen',
    'setting_min-prompts-before-retitle_label':
      'Prompt minimum sebelum penyegaran otomatis',
    'setting_min-prompts-before-retitle_help':
      'Jumlah prompt pengguna yang diperlukan sebelum pemeriksaan perubahan topik otomatis berjalan.',
    ui_pinned_badge: 'Judul disematkan (manual)',
    ui_generated_badge: 'Judul otomatis',
    ui_title_updated: 'Judul diperbarui menjadi "{{title}}"',
    ui_title_unchanged: 'Judul saat ini masih sesuai dengan topik.',
    ui_title_pinned_toast: 'Judul dikunci terhadap pembaruan otomatis.',
    ui_diag_ok: 'Judul mengikuti percakapan dalam kondisi sehat.',
    error_title_pinned:
      'Judul ini diedit secara manual dan tidak pernah ditimpa otomatis.',
    error_input_too_large: 'Prompt melebihi batas byte. Judul tidak berubah.',
    error_not_admitted: 'Judul otomatis dijeda: kuota penggunaan AI tercapai.',
    error_empty_title: 'Model mengembalikan judul kosong atau tidak valid.',
    error_permission_denied:
      'Izin yang diperlukan (sessions.read, sessions.write, model.call) tidak tersedia.',
    error_invalid_settings:
      'Setelan pembuatan judul berada di luar batas yang diizinkan.',
  },
  extDeepseekChatImport: {
    card_name: 'Impor obrolan DeepSeek',
    card_summary: 'Unggah ZIP ekspor DeepSeek ke ruang kerja pilihan Anda.',
    card_description:
      'Impor obrolan yang Anda ekspor dari situs web DeepSeek. Setiap percakapan menjadi obrolan Rox dengan judul asli, pertanyaan, penalaran, tautan, dan jawabannya. Mengimpor arsip yang sama lagi tidak menambahkan duplikat.',
    help_overview:
      'Menonaktifkan ekstensi tetap mempertahankan obrolan yang telah diimpor.',
    listing_first_run: 'Impor obrolan DeepSeek',
    command_open_import: 'Impor obrolan DeepSeek',
    panel_import_title: 'Impor obrolan DeepSeek',
    page_settings_title: 'Impor obrolan DeepSeek',
    tool_import_status_title: 'Status impor DeepSeek',
    perm_files_read_reason: 'Membaca arsip ZIP ekspor yang Anda pilih.',
    perm_documents_write_reason:
      'Membuat satu obrolan untuk setiap percakapan yang diimpor di ruang kerja pilihan Anda.',
    setting_max_sessions_label: 'Percakapan maksimum per impor',
    setting_max_upload_bytes_label: 'Ukuran arsip maksimum (byte)',
    setting_max_entry_bytes_label: 'Ukuran entri maksimum (byte)',
    setting_max_zip_entries_label: 'Entri ZIP maksimum',
    setting_max_title_chars_label: 'Panjang judul obrolan maksimum',
    dialog_file: 'Berkas ekspor',
    dialog_target: 'Ruang kerja',
    dialog_import: 'Impor',
    dialog_progress: 'Mengimpor {{done}}/{{total}}',
    dialog_result:
      'Diimpor {{imported}}. Sudah ada: {{existing}}. Dilewati: {{skipped}}.',
    error_too_large: 'Arsip melebihi batas ukuran.',
    error_unsafe_path:
      'Arsip berisi jalur berkas di luar arsip. Tidak ada yang diimpor.',
    error_unreadable_archive: 'Berkas bukan arsip ZIP yang dapat dibaca.',
    error_missing_manifest: 'Arsip tidak memiliki manifest.json.',
    error_missing_index: 'Arsip tidak memiliki chat_session_index.json.',
    error_unsupported_version: 'Versi ekspor ini tidak didukung.',
    error_no_conversations: 'Ekspor tidak memuat percakapan apa pun.',
    error_target_not_found: 'Ruang kerja yang dipilih tidak lagi ada.',
    error_busy: 'Impor lain sedang berjalan.',
    error_cancelled: 'Impor dibatalkan.',
  },
  extExternalTaskboard: {
    card_name: 'Papan tugas eksternal',
    card_summary:
      'Issue GitHub, GitLab, Gitea, Linear, dan Jira dari sebuah proyek dalam bentuk daftar dan papan kanban.',
    card_description:
      'Ikatkan satu pelacak eksternal ke sebuah proyek dan lihat issue-nya dalam tata letak daftar atau papan kanban dengan paginasi, cache, dan status sinkronisasi. Mengganti akun terhubung langsung menghapus semua baris cache lama. Hanya-baca di v0.1.',
    help_overview:
      'Versi ini membaca issue eksternal tanpa mengubahnya. Mengganti akun menghapus data cache dari akun sebelumnya.',
    listing_first_run: 'Buka papan tugas eksternal',
    panel_board: 'Tugas eksternal',
    panel_settings: 'Papan tugas eksternal',
    action_link_source: 'Tautkan pelacak eksternal',
    command_refresh: 'Segarkan papan tugas eksternal',
    keyword_taskboard: 'papan tugas',
    keyword_kanban: 'kanban',
    tool_list_title: 'Daftar issue pelacak eksternal dalam cache',
    adapter_source_title: 'Adaptor HTTP pelacak eksternal',
    perm_tasks_read_reason:
      'Membaca metadata tugas proyek untuk mengikat pelacak eksternal.',
    perm_sessions_read_reason:
      'Menyediakan tugas eksternal dalam cache ke sesi agen di proyek.',
    perm_connections_use_reason:
      'Membaca issue eksternal menggunakan koneksi pelacak yang dipilih pengguna.',
    perm_network_connect_reason:
      'Memanggil API resmi dari host pelacak yang diizinkan (GitHub, GitLab, Gitea, Linear, Jira).',
    setting_source_label: 'Pelacak',
    source_github: 'GitHub',
    source_gitlab: 'GitLab',
    source_gitea: 'Gitea',
    source_linear: 'Linear',
    source_jira: 'Jira',
    'setting_github-repo_label': 'Repositori GitHub (owner/repo)',
    'setting_gitlab-project_label': 'Proyek GitLab (host/group/project)',
    'setting_gitea-repo_label': 'Repositori Gitea (host/owner/repo)',
    'setting_linear-team-key_label': 'Kunci tim Linear',
    'setting_jira-base-url_label':
      'URL situs Jira (https://<site>.atlassian.net)',
    'setting_jira-project-key_label': 'Kunci proyek Jira',
    'setting_default-layout_label': 'Tata letak bawaan',
    layout_list: 'Daftar',
    layout_board: 'Papan kanban',
    'setting_cache-ttl-minutes_label': 'TTL cache (menit)',
    'setting_max-pages-per-sync_label': 'Halaman maksimum per sinkronisasi',
    category_backlog: 'Backlog',
    category_todo: 'Akan dikerjakan',
    category_in_progress: 'Sedang dikerjakan',
    category_in_review: 'Sedang ditinjau',
    category_done: 'Selesai',
    status_idle: 'Siaga',
    status_syncing: 'Menyinkronkan halaman {{page}}',
    status_ok: 'Tersinkron ({{count}} issue, {{pages}} halaman)',
    status_partial: 'Tersinkron sebagian ({{count}} issue)',
    status_stale: 'Menampilkan data cache (usang)',
    status_error: 'Sinkronisasi gagal',
    error_AUTH_REQUIRED: 'Hubungkan kembali akun pelacak.',
    error_HOST_NOT_GRANTED: 'Akses ke host ini tidak diberikan.',
    error_RATE_LIMITED:
      'Batas laju pelacak tercapai. Coba lagi setelah {{seconds}} dtk.',
    error_PAGINATION_LOOP:
      'Pelacak mengulang kursor paginasi. Pemuatan dihentikan.',
    error_JIRA_URL_INVALID: 'URL Jira harus berupa alamat HTTPS atlassian.net.',
    error_permission_denied:
      'Ekstensi tidak memiliki izin untuk mengakses tugas.',
    ui_empty: 'Belum ada issue eksternal dalam cache.',
  },
  extGitWorktrees: {
    card_name: 'Git worktrees',
    card_summary: 'Buat dan beralih antar Git worktree dari dalam sesi.',
    card_description:
      'Minta pekerjaan pada cabang baru. Agen membuat Git worktree terpisah, melanjutkannya di sana, dan dapat kembali ke checkout sumber. Checkout Anda saat ini tetap seperti semula.',
    help_overview:
      'Menonaktifkan ekstensi akan menghapus alatnya. Worktree dan cabang yang ada tetap dipertahankan.',
    panel_settings: 'Setelan Git worktrees',
    adapter_worktree: 'Adaptor eksekutor Git worktree bersama',
    tool_enter_title: 'Masuk ke Git worktree',
    tool_exit_title: 'Keluar dari Git worktree',
    card_worktree_result: 'Status Git worktree',
    badge_worktree_created: 'Worktree dibuat',
    badge_worktree_entered: 'Masuk ke worktree',
    label_path: 'Jalur',
    label_branch: 'Cabang',
    label_base_commit: 'Commit dasar',
    perm_sessions_read_reason:
      'Membaca root repositori sesi dan status worktree.',
    perm_sessions_write_reason:
      'Memindahkan sesi ini ke dalam worktree dan kembali lagi.',
    perm_process_launch_reason:
      'Menjalankan Git di mesin Anda untuk membuat dan menampilkan daftar worktree.',
    perm_files_write_reason:
      'Menulis checkout baru di bawah .agents/worktrees dalam repositori.',
    setting_directory_label: 'Folder worktree di dalam repositori',
    'setting_name-prefix_label': 'Awalan untuk nama yang dihasilkan',
    'setting_retain-on-archive_label':
      'Pertahankan worktree saat sesi diarsipkan',
    'setting_timeout-ms_label': 'Batas waktu perintah Git (ms)',
    'setting_max-output-bytes_label': 'Output Git maksimum (byte)',
    error_already_exists:
      'Cabang atau folder dengan nama ini sudah ada. Pilih nama lain atau masuk ke worktree yang ada.',
    error_not_found: 'Tidak ada worktree dengan nama ini di repositori ini.',
    error_not_entered: 'Sesi ini tidak berada di dalam worktree.',
    error_invalid_argument: 'Nama worktree atau revisi awal tidak valid.',
    error_command_failed:
      'Git melaporkan kesalahan. Cabang dan folder yang sudah dibuat tetap dipertahankan.',
    error_timeout:
      'Git tidak selesai tepat waktu. Periksa repositori sebelum mencoba lagi.',
    error_executor_unavailable:
      'Sesi ini tidak memiliki mesin terhubung. Pasangkan mesin di Setelan untuk menggunakan worktree.',
  },
  extGithubAgent: {
    card_name: 'GitHub untuk Agen',
    card_summary:
      'Hubungkan repositori yang diizinkan, pilih issue atau pull request, dan serahkan konteksnya ke agen.',
    card_description:
      'Menampilkan issue dan pull request dari repositori yang Anda izinkan. Pilih satu di kolom tulis atau lampirkan fragmen diff terpilih ke sesi agen. Mencabut repositori langsung menghapusnya dari pencarian dan cache.',
    help_overview:
      'Izinkan setidaknya satu repositori di Setelan. Issue dan pull request dalam cache disinkronkan setiap 15 menit dan tetap terbatas pada daftar izin.',
    listing_first_run: 'Buka item GitHub',
    panel_items: 'GitHub',
    panel_settings: 'GitHub untuk Agen',
    action_attach_selection: 'Lampirkan fragmen diff',
    command_pick_item: 'Pilih issue atau pull request GitHub',
    keyword_github: 'github',
    keyword_pr: 'pull request',
    tool_list_items_title: 'Daftar issue dan pull request GitHub',
    tool_get_item_title: 'Buka issue atau pull request GitHub',
    tool_send_diff_title: 'Kirim fragmen diff ke agen',
    perm_sessions_read_reason:
      'Membaca sesi agen aktif untuk menautkan issue dan pull request.',
    perm_sessions_start_reason:
      'Memulai eksekusi agen dengan issue, pull request, atau fragmen diff terpilih.',
    perm_connections_use_reason:
      'Membaca issue dan pull request melalui akun GitHub tertaut Anda.',
    perm_network_connect_reason: 'Memanggil GitHub REST API di api.github.com.',
    'setting_allowed-repos_label': 'Repositori yang diizinkan',
    'setting_allowed-repos_help':
      'Daftar eksplisit entri owner/repo. Daftar kosong tidak menyinkronkan apa pun.',
    'setting_sync-issues_label': 'Sinkronkan issue',
    'setting_sync-pull-requests_label': 'Sinkronkan pull request',
    'setting_max-diff-lines_label': 'Baris fragmen diff maksimum',
    'setting_max-diff-lines_help':
      'Jumlah baris maksimum dalam satu fragmen diff terlampir (20 hingga 500).',
    ui_empty_allowlist:
      'Belum ada repositori yang diizinkan. Tambahkan repositori di Setelan.',
    ui_empty_items:
      'Tidak ada issue atau pull request dalam cache untuk repositori yang diizinkan.',
    ui_revoke_repo: 'Cabut repositori',
    ui_send_to_agent: 'Kirim ke agen',
    ui_refresh: 'Segarkan',
    ui_diff_attached:
      'Terlampir {{file}}:{{start}}-{{end}} dari {{repo}}#{{number}}',
    error_github_not_linked:
      'Hubungkan akun GitHub Anda di Setelan terlebih dahulu.',
    error_repository_not_allowed: 'Repositori ini tidak ada dalam daftar izin.',
    error_rate_limited:
      'Batas laju GitHub tercapai. Sinkronisasi dilanjutkan otomatis.',
    error_permission_denied: 'Ekstensi tidak memiliki izin untuk tindakan ini.',
    diag_no_repos_allowed:
      'Tidak ada repositori yang diizinkan. Tambahkan minimal satu entri owner/repo.',
    diag_connection_missing:
      'Koneksi GitHub atau akses jaringan tidak diberikan.',
  },
  extGitlabMergeRequests: {
    card_name: 'Panel GitLab',
    card_summary: 'Perubahan dan pemeriksaan merge request di samping sesi.',
    card_description:
      'Tampilkan merge request GitLab di samping percakapan Anda. Lihat statusnya, job pipeline, dan diff pada head saat ini. Mulai sesi di worktree terpisah untuk mengisolasi tugas.',
    help_readonly:
      'Versi 1 bersifat hanya-baca. Beri komentar, setujui, dan gabungkan di GitLab.',
    listing_first_run: 'Buka panel merge request GitLab',
    panel_gitlab_mr: 'Merge request GitLab',
    panel_settings: 'Setelan panel GitLab',
    action_open_mr: 'Buka merge request',
    action_start_worktree: 'Mulai sesi di worktree',
    action_connect_gitlab: 'Hubungkan GitLab',
    perm_sessions_read_reason:
      'Menemukan tautan merge request dalam hasil alat sesi ini.',
    perm_network_connect_reason:
      'Membaca merge request, diff, dan job pipeline dari host GitLab yang Anda cantumkan.',
    perm_secrets_use_reason:
      'Menggunakan referensi kredensial buram untuk masuk GitLab. Token disimpan terenkripsi dan tidak pernah terekspos.',
    setting_hosts_label: 'Host GitLab',
    setting_hosts_help:
      'Tambahkan host kelolaan sendiri berdasarkan nama, misalnya gitlab.example.com.',
    'setting_timeout-ms_label': 'Batas waktu permintaan (ms)',
    'setting_max-output-bytes_label': 'Ukuran respons maksimum (byte)',
    'setting_status-batch-size_label': 'Ukuran batch kueri status',
    'setting_max-concurrent-requests_label': 'Permintaan serentak maksimum',
    label_ci_checks: 'Pemeriksaan CI',
    label_changed_files: 'Berkas yang diubah',
    state_no_mr_linked:
      'Belum ada merge request GitLab yang ditautkan ke sesi ini.',
    error_unauthenticated:
      'GitLab menolak sesi masuk untuk {{host}}. Hubungkan GitLab lagi.',
    error_unavailable: 'GitLab di {{host}} tidak menjawab.',
    error_worktree_unavailable:
      'Penyedia worktree tidak tersedia. Aktifkan Git worktree atau coba lagi.',
    error_not_found:
      'Merge request ini tidak ada atau akun Anda tidak dapat melihatnya.',
    error_stale:
      'Merge request telah berubah. Segarkan untuk memuat head baru.',
    error_too_large:
      'Diff ini terlalu besar untuk ditampilkan di sini. Buka di GitLab.',
    error_host_not_configured:
      '{{host}} tidak ada dalam daftar host GitLab. Tambahkan di setelan ekstensi.',
    error_host_conflict: '{{host}} sudah dilayani oleh integrasi GitHub.',
  },
  extImBots: {
    card_name: 'Bot Feishu/Lark dan QQ',
    card_summary:
      'Hubungkan bot perpesanan ke agen Rox. Setiap obrolan mendapatkan sesinya sendiri.',
    card_description:
      'Buat bot Feishu, Lark, dan QQ sebanyak apa pun. Setiap bot memiliki referensi rahasia buram sendiri, aturan akses sendiri, dan agen sendiri. Setiap obrolan dari setiap bot memiliki riwayat terpisah, dan pengiriman berulang tidak pernah menghasilkan jawaban kedua.',
    tool_im_reply_title: 'Kirim balasan bot',
    adapter_platform_title: 'Adaptor platform bot IM',
    perm_external_connect_reason:
      'Menjaga koneksi ke platform perpesanan untuk setiap bot.',
    perm_secret_store_reason:
      'Menerapkan rahasia setiap bot melalui referensi buram tanpa membaca nilainya.',
    perm_sessions_read_reason:
      'Memeriksa sesi yang terikat ke setiap obrolan bot.',
    perm_sessions_start_reason:
      'Membiarkan agen terpilih menangani pesan masuk untuk setiap bot.',
    setting_dedup_hours_label: 'Retensi deduplikasi peristiwa (jam)',
    setting_live_channels_label: 'Aktifkan Saluran Feishu/Lark dan QQ langsung',
    page_title: 'Bot',
    action_add: 'Tambah bot',
    action_check: 'Periksa penyiapan',
    action_remove: 'Hapus bot',
    field_platform: 'Platform',
    field_app_id: 'ID Aplikasi',
    field_secret: 'Rahasia aplikasi',
    field_access: 'Siapa yang dapat berbicara dengan bot',
    field_access_owner: 'Hanya saya',
    field_access_everyone: 'Siapa saja yang dapat menjangkaunya',
    field_agent: 'Agen',
    state_running: 'Terhubung',
    state_stopped: 'Dihentikan',
    state_failed: 'Koneksi gagal',
    state_simulator: 'Simulator lokal',
    error_conflict: 'Bot dengan ID aplikasi ini sudah ada.',
    error_configuration: 'Setelan bot belum lengkap.',
    error_unavailable: 'Platform ini tidak tersedia.',
    error_live_disabled:
      'Saluran langsung sedang nonaktif. Hanya simulator lokal yang berjalan.',
    error_uncertain:
      'Jawaban mungkin belum terkirim. Periksa obrolan sebelum mengirim lagi.',
    error_permission: 'Pengiriman dinonaktifkan untuk bot ini.',
    help_sessions:
      'Setiap obrolan dari setiap bot memiliki sesinya sendiri. Kirim /new di obrolan untuk memulai dari awal.',
  },
  extInteractiveAnswers: {
    card_name: 'Jawaban interaktif',
    card_summary: 'Grafik dan pertanyaan beropsi di dalam balasan agen.',
    card_description:
      'Agen menjawab dengan grafik atau pertanyaan beropsi yang digambar dari tampilan terverifikasi. Pilihan Anda dikirim kembali ke agen satu kali. Setiap kartu memiliki versi teks, termasuk saat ekstensi ini nonaktif.',
    help_text_version:
      'Buka versi teks di bawah kartu untuk membaca konten yang sama tanpa kartu.',
    tool_present_title: 'Tampilkan jawaban interaktif',
    perm_sessions_read_reason: 'Membaca sesi agen yang memuat kartu.',
    perm_sessions_write_reason:
      'Mengirim jawaban pilihan Anda kembali ke agen.',
    'setting_allow-charts_label': 'Izinkan grafik',
    'setting_allow-charts_help':
      'Jika nonaktif, agen menjawab dengan teks dan tabel alih-alih grafik.',
    'setting_allow-choices_label': 'Izinkan pertanyaan beropsi',
    'setting_allow-choices_help':
      'Jika nonaktif, agen bertanya dalam bentuk teks dan Anda menjawab melalui balasan Anda.',
    error_invalid_input: 'Kartu ini ditolak: kontennya tidak valid.',
    error_policy_denied: 'Jenis kartu ini dinonaktifkan di setelan ekstensi.',
    error_too_late: 'Agen tidak lagi menunggu jawaban ini.',
    error_permission_revoked:
      'Jawaban tidak dapat dikirim: ekstensi kehilangan izin untuk menulis ke sesi.',
  },
  extLinear: {
    card_name: 'Linear',
    card_summary: 'Cari issue Linear berdasarkan kunci dan buka sebagai kartu.',
    card_description:
      'Menggunakan akun Linear Anda melalui server MCP resmi Linear. Minta issue berdasarkan kuncinya untuk mendapatkan kartu berisi judul, status, dan penanggung jawab. Hanya-baca di versi ini.',
    help_overview:
      'Menonaktifkan ekstensi tetap mempertahankan koneksi Linear Anda. Putuskan koneksi di Setelan → Integrasi.',
    listing_first_run: 'Buka issue Linear',
    tool_find_issue_title: 'Cari issue Linear berdasarkan kunci',
    page_settings_title: 'Linear',
    action_open_issue: 'Buka issue Linear',
    action_open_in_linear: 'Buka di Linear',
    perm_connections_use_reason:
      'Memanggil Linear melalui koneksi MCP resmi yang Anda otorisasi.',
    perm_sessions_read_reason:
      'Menghapus status issue dalam cache saat sesi ditutup atau disegarkan.',
    perm_network_connect_reason:
      'Menghubungi endpoint MCP terkelola Linear di mcp.linear.app.',
    setting_issue_card_fields_label: 'Bidang pada kartu issue',
    setting_issue_card_fields_help:
      'Daftar bidang dipisahkan koma untuk ditampilkan: state, assignee, priority, labels.',
    field_state: 'Status',
    field_assignee: 'Penanggung jawab',
    field_priority: 'Prioritas',
    status_connected: 'Terhubung',
    error_not_connected:
      'Linear tidak terhubung. Hubungkan di Setelan → Integrasi.',
    error_consent_revoked: 'Akses ke Linear telah dicabut untuk ekstensi ini.',
    error_issue_not_found:
      'Tidak ada issue dengan kunci ini yang terlihat oleh akun Anda.',
    error_invalid_key: 'Masukkan kunci seperti ENG-123.',
    error_admin_approval_required:
      'Ruang kerja Linear Anda memerlukan persetujuan admin untuk aplikasi ini.',
    error_upstream_unavailable: 'Server MCP Linear saat ini tidak tersedia.',
  },
  extMachineFiles: {
    card_name: 'Berkas mesin',
    card_summary:
      'Jelajahi, unggah, dan ubah nama berkas di direktori yang Anda izinkan pada sebuah mesin.',
    card_description:
      'Bekerja dengan berkas di komputer Rox atau mesin yang dipasangkan di dalam satu direktori yang Anda izinkan. Unggah berkas dalam potongan yang dapat dilanjutkan, ubah namanya, buka, dan teruskan berkas ke agen sesi.',
    help_grant:
      'Pilih satu direktori. Ekstensi tidak dapat membaca atau mengubah apa pun di luar direktori tersebut.',
    listing_first_run: 'Buka Berkas mesin',
    panel_machine_files: 'Berkas mesin',
    panel_session_files: 'Berkas sesi',
    panel_settings: 'Setelan Berkas mesin',
    action_open: 'Buka berkas',
    action_rename: 'Ubah nama',
    action_send_to_agent: 'Kirim ke agen',
    action_upload: 'Unggah',
    command_open: 'Buka Berkas mesin',
    adapter_files: 'Adaptor eksekutor berkas mesin',
    perm_sessions_read_reason:
      'Memeriksa sesi mana yang menerima lampiran berkas.',
    perm_sessions_write_reason:
      'Melampirkan berkas yang Anda pilih ke prompt sesi yang dapat Anda edit.',
    perm_files_read_reason:
      'Menampilkan isi direktori yang diizinkan dan membuka berkas yang Anda pilih.',
    perm_files_write_reason:
      'Mengunggah berkas, mengubah nama entri, dan membuat folder di direktori yang diizinkan.',
    'setting_show-hidden_label': 'Tampilkan berkas tersembunyi',
    'setting_chunk-size-bytes_label': 'Ukuran potongan unggahan',
    'setting_start-in-session-workspace_label':
      'Buka tab sesi di ruang kerja sesi',
    state_empty_directory: 'Direktori ini kosong.',
    toast_renamed: 'Nama berkas diubah.',
    toast_attached_to_agent: 'Berkas dilampirkan ke sesi agen.',
    error_path_escape: 'Jalur ini berada di luar direktori yang diizinkan.',
    error_grant_revoked: 'Akses ke direktori ini telah dicabut.',
    error_name_exists: 'Entri dengan nama ini sudah ada.',
    error_invalid_name: 'Nama ini tidak diizinkan.',
    error_machine_offline: 'Mesin sedang luring.',
    error_permission_denied: 'Izin diperlukan untuk melakukan tindakan ini.',
  },
  extNotion: {
    card_name: 'Notion',
    card_summary: 'Lampirkan halaman Notion dan baca bloknya di obrolan.',
    card_description:
      'Menggunakan akun Notion Anda melalui server MCP resmi Notion. Lampirkan halaman, lalu tanyakan tentang bloknya. Rox hanya membaca halaman yang Anda lampirkan dan tidak menyimpan konten halaman.',
    help_overview:
      'Untuk menyalin halaman Notion ke dokumen Rox, gunakan Impor di Setelan → Integrasi.',
    listing_first_run: 'Lampirkan halaman Notion',
    action_attach_page: 'Lampirkan halaman Notion',
    action_open_in_notion: 'Buka di Notion',
    action_remove: 'Hapus',
    tool_read_block_title: 'Baca blok Notion',
    page_settings_title: 'Notion',
    settings_attached_pages: 'Halaman terlampir',
    ui_no_attached_pages: 'Belum ada halaman Notion yang dilampirkan.',
    perm_connections_use_reason:
      'Memanggil Notion melalui koneksi MCP resmi yang Anda otorisasi.',
    perm_sessions_read_reason:
      'Menghapus pegangan sesi dalam cache saat sesi ditutup.',
    perm_network_connect_reason:
      'Menghubungi endpoint MCP terkelola Notion di mcp.notion.com.',
    setting_max_block_bytes_label: 'Ukuran blok maksimum (byte)',
    setting_max_block_bytes_help:
      'Batas atas teks yang dikembalikan untuk satu pembacaan blok (1024 hingga 65536).',
    error_not_connected:
      'Notion tidak terhubung. Hubungkan di Setelan → Integrasi.',
    error_consent_revoked: 'Akses ke Notion telah dicabut untuk ekstensi ini.',
    error_page_not_found:
      'Halaman ini tidak ditemukan atau tidak dibagikan dengan koneksi Anda.',
    error_page_not_attached: 'Lampirkan halaman sebelum membacanya.',
    error_block_too_large: 'Blok ini lebih besar daripada batas.',
    error_upstream_unavailable: 'Server MCP Notion saat ini tidak tersedia.',
  },
  extOfficeReadonly: {
    card_name: 'Dokumen Office (hanya baca)',
    card_summary:
      'Pratinjau berkas DOCX, XLSX, dan PPTX tanpa mengubah berkas sumber.',
    card_description:
      'Menambahkan penampil hanya-baca untuk dokumen Word (DOCX), Excel (XLSX), dan PowerPoint (PPTX) dengan pengeditan dinonaktifkan dan tanpa sesi sinkronisasi. Berkas sumber tetap benar-benar tidak berubah. Platform yang tidak didukung membuka PDF atau opsi unduh cadangan.',
    help_overview:
      'Mode hanya baca tidak pernah menulis kembali ke berkas sumber atau memulai sesi pengeditan kolaboratif.',
    listing_first_run: 'Pratinjau berkas Office lokal hanya-baca',
    action_open: 'Buka hanya baca',
    panel_viewer: 'Penampil hanya-baca Office',
    command_open_file: 'Lihat berkas Office dari komputer ini',
    panel_settings: 'Dokumen Office',
    tool_inspect_title: 'Periksa berkas Office hanya-baca',
    perm_documents_read_reason:
      'Membaca byte dokumen Office yang Anda buka untuk pratinjau.',
    perm_files_read_reason:
      'Membaca berkas Office lokal pilihan pengguna tanpa mengimpor atau mengubahnya.',
    setting_default_open_label: 'Mode buka bawaan untuk berkas Office',
    setting_fallback_label: 'Mode cadangan pada platform yang tidak didukung',
    open_ask: 'Tanyakan setiap kali',
    open_readonly: 'Pratinjau hanya-baca',
    open_editor: 'Editor Rox penuh',
    fallback_pdf: 'Tampilkan cadangan PDF',
    fallback_download: 'Tawarkan unduhan berkas',
    badge_readonly: 'Hanya baca',
    ui_fallback_banner: 'Menampilkan mode cadangan ({{mode}}): {{reason}}',
    ui_source_hash: 'SHA-256 sumber: {{hash}}',
    ui_no_document:
      'Pilih berkas DOCX, XLSX, atau PPTX untuk pratinjau hanya-baca.',
    error_unsupported_platform:
      'Platform ini tidak dapat menjalankan penampil Office bawaan. Mode cadangan aktif.',
    error_unsupported_format:
      'Hanya berkas DOCX, XLSX, dan PPTX yang didukung.',
    error_render_failed:
      'Penampil gagal merender dokumen ini. Mode cadangan aktif.',
    error_permission: 'Akses baca ke berkas ini tidak diberikan.',
    diag_no_read_permission:
      'Baik documents.read maupun files.read tidak diberikan.',
  },
  extProjectMemory: {
    card_name: 'Memori Proyek',
    card_summary:
      'Simpan pengetahuan proyek jangka panjang beserta sumbernya, dibagikan ke setiap agen di proyek tersebut.',
    card_description:
      'Agen menyimpan fakta, keputusan, dan prosedur ke memori proyek saat ini. Setiap catatan menyimpan sumber dan penulisnya. Agen mana pun dalam proyek yang sama dapat mengambilnya; proyek lain tidak pernah melihatnya. Catatan yang dihapus dikecualikan dari semua pengambilan berikutnya.',
    help_overview:
      'Minta agen mengingat fakta atau gunakan Ingat di proyek pada sebuah pesan. Memori diisolasi secara ketat per proyek.',
    listing_first_run: 'Buka memori proyek',
    panel_memory: 'Memori proyek',
    panel_settings: 'Memori Proyek',
    action_remember: 'Ingat di proyek',
    tool_search_title: 'Cari memori proyek',
    tool_add_title: 'Simpan memori proyek',
    tool_get_title: 'Baca catatan memori proyek',
    tool_forget_title: 'Hapus catatan memori proyek',
    perm_sessions_read_reason:
      'Menentukan proyek sesi saat ini dan melampirkan katalog memori proyek.',
    perm_documents_read_reason:
      'Membaca metadata proyek untuk menampilkan memori di dalam proyek.',
    perm_messages_read_reason:
      'Mengambil referensi pesan terpilih sebagai asal catatan.',
    'setting_inject-catalog_label':
      'Tambahkan ringkasan memori ke instruksi agen',
    'setting_catalog-max-chars_label':
      'Batas ukuran ringkasan katalog (karakter)',
    'setting_catalog-max-chars_help':
      'Jumlah maksimum karakter yang disisipkan ke instruksi agen (500 hingga 3900).',
    'setting_agents-may-write_label': 'Agen boleh menyimpan catatan',
    'setting_max-results_label': 'Batas hasil pencarian bawaan',
    'setting_max-results_help':
      'Jumlah maksimum catatan yang dikembalikan per panggilan pencarian secara bawaan (5 hingga 100).',
    kind_fact: 'Fakta',
    kind_preference: 'Preferensi',
    kind_decision: 'Keputusan',
    kind_procedure: 'Prosedur',
    kind_episode: 'Episode',
    kind_reference: 'Referensi',
    ui_empty: 'Belum ada catatan memori proyek.',
    ui_open_project_first: 'Buka proyek untuk melihat memorinya.',
    ui_delete_record: 'Hapus catatan',
    ui_source_label: 'Sumber: {{source}}',
    error_project_context_required:
      'Buka proyek untuk menggunakan memori proyek.',
    error_name_exists: 'Catatan dengan nama ini sudah ada di proyek.',
    error_not_found_in_scope: 'Catatan memori tidak ditemukan di proyek ini.',
    error_secret_detected:
      'Teks terlihat seperti rahasia. Tidak ada yang disimpan.',
    error_unsafe_content:
      'Teks terlihat seperti injeksi prompt. Tidak ada yang disimpan.',
    error_version_conflict:
      'Catatan berubah secara bersamaan. Baca lagi lalu coba kembali.',
    error_permission_denied: 'Ekstensi tidak memiliki izin untuk tindakan ini.',
  },
  extProviderLimits: {
    card_name: 'Batas penyedia',
    card_summary: 'Sisa kuota, sumber, dan waktu reset per penyedia.',
    card_description:
      'Menampilkan kuota setiap penyedia terhubung secara berdampingan dalam bilah ringkas dengan persentase tersisa, sumber pembacaan, dan waktu reset. Saat penyedia belum memiliki pembacaan, nilai yang ditampilkan adalah tidak diketahui dan waktu pembaruan terakhir, bukan angka nol buatan.',
    help_overview:
      'Penyedia menampilkan Tidak diketahui sampai pembacaan diterima. Kredensial API hanya dirujuk melalui referensi rahasia host buram.',
    listing_first_run: 'Buka bilah batas penyedia',
    panel_limits: 'Batas penyedia',
    panel_settings: 'Batas penyedia',
    command_refresh: 'Segarkan batas penyedia',
    perm_connections_use_reason:
      'Menampilkan daftar penyedia terhubung dan membaca cuplikan kuotanya.',
    perm_network_connect_reason:
      'Membaca saldo akun DeepSeek dari api.deepseek.com.',
    perm_secrets_use_reason:
      'Mengotorisasi permintaan saldo dengan referensi rahasia buram yang diterapkan oleh host. Ekstensi tidak pernah melihat rahasianya.',
    setting_compact_window_label: 'Jendela dalam tampilan ringkas',
    setting_warn_at_label: 'Ambang peringatan (%)',
    setting_deepseek_ref_label: 'Referensi rahasia DeepSeek',
    setting_deepseek_ref_help:
      'ID referensi rahasia buram yang dikelola oleh Rox; kunci mentah ditolak.',
    setting_deepseek_budget_label: 'Anggaran isi ulang DeepSeek (USD)',
    window_weekly: 'Mingguan',
    window_five_hour: 'Lima jam',
    value_unknown: 'Tidak diketahui',
    value_left: 'Tersisa {{percent}}%',
    value_resets: 'Reset {{time}}',
    value_last_update: 'Pembaruan terakhir: {{time}}',
    value_never: 'tidak pernah',
    value_source: 'Sumber: {{source}}',
    level_normal: 'Normal',
    level_warn: 'Peringatan',
    level_critical: 'Kritis',
    level_unknown: 'Tidak diketahui',
    error_key_rejected: 'Penyedia menolak kredensial.',
    error_no_permission:
      'Akses jaringan atau rahasia untuk penyedia ini tidak diberikan.',
    error_unreachable:
      'Penyedia tidak menjawab. Menampilkan pembacaan terakhir yang diketahui.',
    diag_no_permissions: 'Tidak ada izin pembacaan penyedia yang diberikan.',
    diag_raw_secret_rejected:
      'Referensi yang dikonfigurasi terlihat seperti kunci API mentah, bukan referensi rahasia buram.',
    ui_refresh_done: 'Batas penyedia disegarkan',
    ui_no_providers: 'Tidak ada penyedia terhubung yang dikonfigurasi',
  },
  extRalphLoops: {
    card_name: 'Loop Ralph',
    card_summary: 'Subagen baru untuk setiap iterasi.',
    card_description:
      'Minta loop Ralph dengan suatu tujuan. Rox memulai agen baru untuk setiap putaran hanya dengan tujuan dan laporan terbatas sebelumnya. Loop berakhir saat selesai, terhalang, mencapai batas putaran, atau dihentikan lebih awal.',
    help_overview:
      'Penyelesaian didasarkan pada laporan pekerja. Setiap putaran memulai sesi agen terisolasi dan dihitung terhadap anggaran putaran global.',
    listing_task: 'Jalankan iterasi Ralph dengan agen baru',
    listing_example:
      'Jalankan dua putaran eksplisit dengan sesi subagen terpisah, penegakan anggaran global, dan penghentian awal.',
    listing_cap_fresh_agent: 'Sesi subagen terisolasi baru pada setiap putaran',
    listing_cap_budget:
      'Batas putaran global dan laporan serah terima terbatas',
    listing_cap_stop:
      'Penghentian awal menghentikan putaran aktif dan mencegah putaran berikutnya',
    listing_first_run: 'Hentikan loop Ralph aktif',
    kw_ralph: 'ralph',
    kw_loop: 'loop',
    kw_iteration: 'iterasi',
    kw_stop: 'henti',
    tool_ralph_title: 'Jalankan loop Ralph',
    tool_ralph_report_title: 'Kirim laporan putaran Ralph',
    command_stop_ralph: 'Hentikan loop Ralph',
    panel_settings: 'Loop Ralph',
    perm_sessions_read_reason:
      'Membaca info sesi pemanggil dan laporan putaran.',
    perm_sessions_start_reason:
      'Memulai satu sesi agen baru per putaran hingga batas yang dikonfigurasi.',
    perm_sessions_write_reason:
      'Menghentikan sesi putaran aktif yang dimulai oleh loop ini.',
    perm_agents_delegate_reason:
      'Mendelegasikan putaran iterasi terisolasi dari sesi saat ini.',
    'setting_max-rounds_label': 'Batas putaran',
    'setting_max-rounds_help':
      'Jumlah putaran bawaan dan batas maksimum yang dapat diminta oleh satu permintaan (1-256).',
    'setting_max-handoff-chars_label':
      'Panjang maksimum laporan serah terima (karakter)',
    'setting_max-handoff-chars_help':
      'Laporan terstruktur terbesar yang diteruskan antar putaran berurutan.',
    'setting_max-result-chars_label': 'Panjang maksimum hasil akhir (karakter)',
    'setting_max-result-chars_help':
      'Batas atas hasil akhir Ralph yang diserialisasi.',
    'setting_agent-id_label': 'Agen putaran',
    'setting_agent-id_help':
      'Biarkan kosong untuk menggunakan agen sesi pemanggil.',
    ui_status_running: 'Berjalan (putaran {{rounds}})',
    ui_status_complete: 'Selesai (putaran: {{rounds}})',
    ui_status_blocked: 'Terhambat (putaran: {{rounds}})',
    'ui_status_budget-limited': 'Batas putaran tercapai: {{rounds}}',
    ui_status_aborted: 'Dihentikan pada putaran {{rounds}}',
    'ui_status_round-failed': 'Putaran {{rounds}} gagal tanpa laporan',
    ui_agents_started: 'Sesi baru dimulai: {{count}}',
    ui_stop: 'Hentikan',
    ui_stop_requested: 'Penghentian diminta untuk loop Ralph aktif.',
    ui_no_active_run: 'Tidak ada loop Ralph aktif untuk dihentikan.',
    aria_ralph_card: 'Status eksekusi loop Ralph',
    aria_stop_ralph: 'Hentikan loop Ralph ini',
    aria_settings_page: 'Setelan loop Ralph',
    diag_sessions_read_missing: 'Izin sessions.read dicabut.',
    diag_sessions_start_missing: 'Izin sessions.start dicabut.',
    diag_sessions_write_missing: 'Izin sessions.write dicabut.',
    diag_max_rounds_invalid:
      'Batas putaran harus berupa bilangan bulat antara 1 dan 256.',
    error_round_failed: 'Putaran {{round}} berakhir tanpa laporan.',
    error_invalid_result:
      'Sebuah putaran mengembalikan laporan yang tidak sesuai dengan skema.',
    error_args_invalid:
      'Tujuan kosong atau batas putaran berada di luar 1..{{max}}.',
    error_aborted: 'Loop Ralph dihentikan.',
  },
  extReadAloud: {
    card_name: 'Bacakan dengan suara',
    card_summary:
      'Dengarkan satu balasan asisten dan hentikan pemutaran kapan saja.',
    card_description:
      'Menambahkan kontrol Bacakan dengan suara dan Hentikan pembacaan untuk balasan asisten yang selesai. Hanya teks terlihat dari satu balasan terpilih yang dikirim ke penyintesis — pesan sekitar, blok kode, tabel, panggilan alat, penalaran, dan bidang tersembunyi tidak pernah dikirim.',
    help_overview:
      'Suara perangkat menjaga sintesis ucapan tetap di mesin Anda. Suara cloud Rox memerlukan izin eksplisit.',
    listing_first_run: 'Hentikan pemutaran pembacaan suara saat ini',
    action_read: 'Bacakan dengan suara',
    action_stop: 'Hentikan pembacaan',
    panel_settings: 'Bacakan dengan suara',
    tool_plan_title: 'Rencanakan segmen ucapan untuk satu pesan',
    perm_messages_read_reason:
      'Membaca teks terlihat dari satu balasan asisten yang Anda pilih.',
    perm_connections_use_reason:
      'Menyintesis ucapan menggunakan suara cloud Rox saat diaktifkan.',
    setting_synthesizer_label: 'Sumber suara',
    setting_voice_label: 'Suara',
    setting_segment_seconds_label: 'Target panjang segmen (detik)',
    synth_device: 'Perangkat ini',
    synth_cloud: 'Cloud Rox',
    error_permission: 'Pembacaan nonaktif. Izinkan akses ke balasan terpilih.',
    error_unavailable: 'Tidak ada suara ucapan yang tersedia di perangkat ini.',
    error_synthesis: 'Sintesis ucapan gagal. Klik lagi untuk mencoba kembali.',
    diag_missing_message_read:
      'Izin messages.read tidak diberikan; bacakan dengan suara tidak dapat membaca balasan.',
    ui_stopped: 'Pembacaan suara dihentikan',
    ui_started: 'Membacakan balasan dengan suara',
  },
  extRussianGlossary: {
    card_name: 'Penjelasan Bahasa Rusia',
    card_summary:
      'Glosarium bahasa Rusia lokal untuk perintah dan petunjuk ekstensi pihak ketiga dengan perbandingan asli vs bahasa Rusia.',
    card_description:
      'Menampilkan penjelasan bahasa Rusia lokal di samping teks bahasa Inggris asli untuk deskripsi, perintah, dan petunjuk ekstensi pihak ketiga. Perintah, flag, jalur, dan nama produk tetap tidak berubah. Bahasa Rusia bawaan Rox tidak bergantung pada ekstensi ini, dan tidak ada log, bidang, pesan, atau kode yang pernah dikirim ke penerjemah mana pun.',
    help_overview:
      'Ekstensi ini tidak meminta izin jaringan sama sekali. Semua pencarian glosarium tetap lokal di profil Anda.',
    listing_first_run: 'Buka Glosarium Bahasa Rusia',
    panel_glossary: 'Penjelasan Bahasa Rusia',
    panel_settings: 'Penjelasan Bahasa Rusia',
    command_lookup: 'Cari penjelasan bahasa Rusia',
    tool_glossary_lookup_title: 'Cari entri glosarium bahasa Rusia',
    setting_enabled_label:
      'Tampilkan penjelasan bahasa Rusia pada kartu pihak ketiga',
    'setting_show-original-first_label':
      'Tampilkan teks asli sebelum teks bahasa Rusia',
    setting_preserve_label: 'Nama tambahan yang dipertahankan tidak berubah',
    setting_preserve_help:
      'Satu pengidentifikasi atau nama merek per baris (maks 2.000 karakter).',
    ui_original_label: 'Asli',
    ui_russian_label: 'Penjelasan bahasa Rusia',
    ui_no_translation: 'Belum ada penjelasan bahasa Rusia lokal',
    ui_privacy_note:
      'Hanya glosarium lokal: tanpa akses jaringan; log, bidang, pesan, dan kode dikecualikan.',
    error_not_eligible:
      'Sumber dikecualikan: log, bidang formulir, pesan obrolan, dan kode tidak pernah diterjemahkan.',
    error_fragment_lost:
      'Teks bahasa Rusia menghilangkan perintah atau nama yang dilindungi sehingga ditolak.',
    error_entry_too_long: 'Teks glosarium dibatasi hingga 2.400 karakter.',
    diag_disabled_by_setting:
      'Penjelasan bahasa Rusia dijeda di setelan ekstensi.',
  },
  extSessionCollab: {
    card_name: 'Sesi bersama',
    card_summary:
      'Berbagi sesi agen dengan akses lihat-saja, tulis terbatas, dan fork.',
    card_description:
      'Bagikan sesi agen dengan rekan tim menggunakan akses lihat-saja atau tulis terbatas, dan atur secara terpisah apakah mereka boleh membuat salinan sendiri. Mencabut akses langsung menutup aliran mereka dan memblokir masuk ulang.',
    help_overview:
      'Buka "Berkolaborasi" pada sesi milik Anda untuk mengelola tingkat akses pemirsa, izin fork, dan riwayat audit. Menonaktifkan ekstensi akan menghapus kontrol kolaborasi sambil tetap mempertahankan berbagi dasar dan salinan yang ada.',
    listing_first_run: 'Buat salinan saya dari sesi bersama',
    action_collaborate: 'Berkolaborasi',
    panel_collab: 'Kolaborasi sesi',
    panel_settings: 'Sesi bersama',
    command_fork_session: 'Buat salinan saya (Fork sesi)',
    keyword_fork: 'fork',
    keyword_share: 'bagikan',
    tool_collab_status_title: 'Periksa status kolaborasi',
    perm_sessions_read_reason:
      'Membaca sesi dan menampilkan daftar siapa saja yang memiliki akses.',
    perm_sessions_write_reason:
      'Memperbarui tingkat berbagi, mencabut akses, atau mengirim prompt tulis terbatas.',
    perm_sessions_start_reason:
      'Membuat salinan sesi bersama milik Anda sendiri saat fork diizinkan.',
    'setting_default-tier_label': 'Tingkat akses bawaan',
    'setting_default-tier_help': 'Level akses awal saat membagikan sesi.',
    'setting_allow-fork-by-default_label':
      'Izinkan pembuatan salinan secara bawaan',
    'setting_allow-fork-by-default_help':
      'Apakah berbagi baru mengizinkan rekan tim melakukan fork pada riwayat yang telah selesai.',
    'setting_share-ttl-hours_label': 'Masa berlaku berbagi bawaan (jam)',
    'setting_share-ttl-hours_help':
      'Jam hingga berbagi kedaluwarsa otomatis (0 berarti tanpa batas waktu, maks 720).',
    'setting_max-active-shares_label': 'Jumlah berbagi aktif maksimum per sesi',
    'setting_max-active-shares_help':
      'Batas atas kolaborator aktif per sesi, dari 1 hingga 100.',
    tier_view: 'Lihat saja',
    tier_write: 'Tulis terbatas',
    switch_fork: 'Izinkan membuat salinan',
    action_grant: 'Bagikan akses',
    action_fork: 'Buat salinan saya',
    action_revoke: 'Cabut akses',
    ui_user_placeholder: 'ID pengguna kolaborator…',
    ui_user_aria: 'ID pengguna kolaborator',
    ui_shares_heading: 'Kolaborator aktif',
    ui_no_shares: 'Tidak ada berbagi aktif untuk sesi ini.',
    ui_audit_heading: 'Log audit akses',
    ui_no_audit: 'Belum ada peristiwa audit yang tercatat.',
    ui_open_session_first: 'Buka sesi agen untuk mengelola kolaborasi.',
    ui_fork_allowed_badge: 'Fork diizinkan',
    ui_fork_blocked_badge: 'Fork dinonaktifkan',
    ui_diag_ok: 'Sesi bersama dalam kondisi sehat.',
    error_write_refused: 'Berbagi ini hanya untuk dilihat.',
    error_fork_refused: 'Pemilik tidak mengizinkan salinan.',
    error_revoked: 'Akses ke sesi ini telah dicabut.',
    error_expired: 'Berbagi ini telah kedaluwarsa.',
    error_permission_denied:
      'Izin sesi yang diperlukan untuk kolaborasi tidak tersedia.',
    error_invalid_settings:
      'Setelan kolaborasi berada di luar batas yang diizinkan.',
  },
  extSessionEnvironment: {
    card_name: 'Lingkungan sesi',
    card_summary:
      'Jalankan panggilan alat sesi di host SSH yang masuk daftar izin pada direktori pilihan.',
    card_description:
      'Menambahkan pemilih host SSH dan direktori kerja ke sesi agen. Alias host harus masuk daftar izin secara eksplisit dan kunci SSH-nya disematkan. Saat koneksi terputus, panggilan alat gagal dengan aman dan tidak pernah beralih ke eksekusi lokal.',
    help_overview:
      'Tambahkan alias host SSH dan sidik jari SHA256 di Setelan. Jika tautan SSH terputus, sesi tetap terikat pada host tersebut dan menolak eksekusi sampai terhubung kembali atau Anda hapus.',
    listing_first_run: 'Periksa panel lingkungan sesi',
    adapter_ssh_env: 'Eksekutor lingkungan sesi SSH',
    action_choose_env: 'Pilih lingkungan SSH',
    panel_environment: 'Lingkungan sesi',
    panel_settings: 'Host SSH',
    perm_sessions_read_reason:
      'Membaca sesi agen aktif beserta pilihan lingkungannya.',
    perm_sessions_write_reason:
      'Mencatat host SSH dan direktori terpilih pada sesi.',
    perm_process_launch_reason:
      'Memanggil klien OpenSSH lokal pada mesin desktop yang dipasangkan.',
    perm_network_connect_reason:
      'Membuka koneksi SSH hanya ke host yang masuk daftar izin.',
    perm_files_read_reason:
      'Membaca alias host dari konfigurasi SSH Anda saat diminta.',
    setting_hosts_label: 'Alias host SSH yang diizinkan',
    setting_hosts_help:
      'Alias SSH dipisahkan koma yang diizinkan untuk dipilih. Kosong berarti tidak ada.',
    setting_host_keys_label: 'Kunci host SSH yang disematkan',
    setting_host_keys_help: 'Entri host=SHA256:... dipisahkan titik koma.',
    setting_connect_timeout_label: 'Batas waktu koneksi (ms)',
    label_local_machine: 'Mesin lokal',
    ui_host: 'Host: {{host}}',
    ui_cwd: 'Direktori: {{cwd}}',
    ui_status_connected: 'Terhubung',
    ui_status_disconnected: 'Terputus (tanpa fallback lokal)',
    ui_status_revoked: 'Sewa akses dicabut',
    error_unreachable:
      'Tidak dapat menjangkau {{host}}. Tidak ada yang dijalankan secara lokal.',
    error_host_key:
      'Kunci SSH milik {{host}} tidak dikenal atau berubah. Verifikasi sidik jarinya terlebih dahulu.',
    error_not_directory: '{{host}} tidak memiliki direktori tersebut.',
    error_unknown_host: 'Host {{host}} tidak ada dalam daftar izin.',
    diag_no_hosts: 'Belum ada host SSH yang masuk daftar izin.',
    diag_missing_ssh_perms:
      'Izin eksekusi SSH (process.launch / network.connect) tidak diberikan.',
    ui_selected_toast: 'Lingkungan sesi diperbarui',
  },
  extSessionHandoff: {
    card_name: 'Serah terima sesi',
    card_summary:
      'Teruskan bagian sesi terpilih ke agen atau mesin lain, dengan tautan ke aslinya.',
    card_description:
      'Lanjutkan pekerjaan di sesi baru pada penyedia atau mesin lain. Pilih rentang giliran, tinjau apa yang disertakan dan dikecualikan, lalu konfirmasi. Mengulang tindakan tidak membuat duplikat, dan kredensial atau berkas tanpa izin selalu dikecualikan.',
    help_overview:
      'Pratinjau menampilkan setiap kredensial yang dikecualikan dan lampiran yang tidak dapat diakses sebelum Anda mengonfirmasi transfer.',
    listing_first_run: 'Mulai serah terima sesi',
    panel_handoff: 'Serah terima',
    panel_settings: 'Serah terima sesi',
    action_handoff_up_to_here: 'Serah terima sampai di sini',
    command_start_handoff: 'Serah terima rentang sesi',
    keyword_handoff: 'serah terima',
    keyword_transfer: 'transfer',
    tool_preview_title: 'Pratinjau serah terima sesi',
    tool_start_title: 'Mulai serah terima sesi terkonfirmasi',
    perm_sessions_read_reason:
      'Membaca rentang giliran terpilih dari sesi sumber untuk menyusun dokumen serah terima.',
    perm_sessions_start_reason:
      'Membuka sesi penerima pada agen atau mesin yang dipilih.',
    perm_files_read_reason:
      'Melampirkan berkas dari rentang terpilih yang Anda berwenang untuk membukanya.',
    'setting_default-target-agent_label': 'Agen target bawaan',
    'setting_include-tool-output_label':
      'Sertakan output alat dalam dokumen serah terima',
    'setting_max-document-chars_label':
      'Ukuran maksimum dokumen serah terima (karakter)',
    'setting_require-explicit-confirmation_label':
      'Wajibkan konfirmasi eksplisit sebelum membuat sesi target',
    preview_title: 'Tinjau serah terima',
    preview_excluded: 'Dikecualikan',
    preview_confirm: 'Konfirmasi serah terima',
    status_created: 'Diserahterimakan',
    status_picked_up: 'Diambil',
    status_failed: 'Tidak diambil',
    card_from: 'Dilanjutkan dari {{session}}',
    card_to: 'Dilanjutkan di {{session}}',
    excluded_credential: 'Terlihat seperti kredensial',
    excluded_no_access: 'Tidak ada akses ke berkas ini',
    excluded_too_large: 'Dipangkas agar sesuai batas ukuran dokumen',
    error_confirmation_required:
      'Konfirmasi eksplisit pengguna diperlukan sebelum serah terima.',
    error_permission_denied:
      'Ekstensi tidak memiliki izin untuk serah terima ini.',
  },
  extSessionResume: {
    card_name: 'Lanjutkan sesi',
    card_summary: 'Melanjutkan giliran yang terputus oleh mulai ulang.',
    card_description:
      'Saat mulai ulang memutus agen di tengah giliran, Rox melanjutkan giliran itu satu kali secara otomatis. Jika giliran yang sama gagal untuk kedua kalinya, Rox meminta konfirmasi manual eksplisit agar perulangan tanpa batas tidak terjadi.',
    help_overview:
      'Lanjutkan otomatis berjalan paling banyak satu kali per rangkaian gangguan. Setelah kegagalan kedua, Anda memilih sesi mana yang dilanjutkan atau diabaikan.',
    listing_task: 'Pulihkan giliran yang terputus setelah mulai ulang',
    listing_example:
      'Lanjutkan otomatis giliran yang terputus sekali dan minta konfirmasi setelah kegagalan kedua.',
    listing_cap_auto_once:
      'Pemulihan idempoten otomatis satu kali setelah mulai ulang',
    listing_cap_no_loop:
      'Kegagalan kedua memerlukan konfirmasi manual eksplisit (tanpa loop tak terbatas)',
    listing_cap_recovery_card:
      'Kartu pemulihan untuk melanjutkan sesi terpilih atau mengabaikannya',
    listing_first_run: 'Lanjutkan sesi yang terputus',
    kw_resume: 'lanjutkan',
    kw_recovery: 'pemulihan',
    kw_restart: 'mulai ulang',
    tool_resume_status_title: 'Status lanjutkan sesi',
    panel_recovery: 'Sesi yang terputus',
    panel_settings: 'Lanjutkan sesi',
    command_continue_interrupted: 'Lanjutkan sesi yang terputus',
    perm_sessions_read_reason:
      'Menemukan sesi yang giliran terakhirnya terputus oleh mulai ulang.',
    perm_sessions_write_reason:
      'Mengirim satu prompt lanjutan untuk melanjutkan sesi yang terputus.',
    setting_policy_label: 'Setelah mulai ulang',
    setting_policy_help:
      'Apa yang dilakukan saat giliran sesi terputus untuk pertama kalinya.',
    setting_policy_resume: 'Lanjutkan otomatis sekali',
    setting_policy_ask: 'Tanya saya sebelum melanjutkan',
    setting_policy_off: 'Jangan lakukan apa pun',
    'setting_repeat-policy_label': 'Setelah kegagalan kedua',
    'setting_repeat-policy_help':
      'Apa yang dilakukan jika giliran yang dilanjutkan terputus lagi.',
    'setting_repeat-policy_ask': 'Wajibkan konfirmasi eksplisit',
    'setting_repeat-policy_off': 'Hentikan dan hapus penanda',
    setting_concurrency_label: 'Pemulihan serentak',
    setting_concurrency_help:
      'Jumlah maksimum sesi terputus yang dilanjutkan secara bersamaan (1-4).',
    'setting_selection-limit_label': 'Batas pemilihan individual',
    'setting_selection-limit_help':
      'Jumlah maksimum sesi yang dicantumkan satu per satu pada kartu pemulihan (1-50).',
    ui_card_title: 'Lanjutkan sesi yang terputus?',
    ui_card_continue: 'Lanjutkan terpilih',
    ui_card_dismiss: 'Jangan lanjutkan',
    ui_no_interrupted: 'Tidak ada sesi terputus yang menunggu pemulihan.',
    ui_resume_confirmed:
      'Sesi terpilih dimasukkan ke antrean untuk dilanjutkan.',
    ui_resume_dismissed: 'Sesi terputus diabaikan.',
    'ui_status_awaiting-decision': 'Menunggu konfirmasi',
    ui_status_queued: 'Dalam antrean',
    ui_status_resuming: 'Melanjutkan',
    ui_status_resumed: 'Dilanjutkan',
    ui_status_failed: 'Tidak dapat dilanjutkan',
    aria_recovery_card: 'Kartu keputusan pemulihan sesi',
    aria_recovery_panel: 'Panel samping sesi yang terputus',
    aria_settings_page: 'Setelan lanjutkan sesi',
    aria_select_session: 'Pilih sesi {{title}} untuk dilanjutkan',
    aria_continue_selected: 'Lanjutkan sesi terputus terpilih',
    aria_dismiss_all: 'Jangan lanjutkan sesi yang terputus',
    diag_sessions_read_missing: 'Izin sessions.read dicabut.',
    diag_sessions_write_missing:
      'Izin sessions.write dicabut; sesi tidak dapat dilanjutkan.',
    diag_concurrency_invalid:
      'Pemulihan serentak harus berupa bilangan bulat antara 1 dan 4.',
    error_busy: 'Sesi sudah sedang berjalan.',
    error_failed: 'Tidak dapat dilanjutkan: {{reason}}',
  },
  extSessionSearch: {
    card_name: 'Pencarian sesi',
    card_summary:
      'Cari sesi agen sebelumnya berdasarkan frasa, dalam batas akses Anda.',
    card_description:
      'Memungkinkan Anda dan agen mencari sesi sebelumnya berdasarkan frasa dan langsung melompat ke pesan yang cocok. Hasil dan saran pelengkapan otomatis hanya berasal dari sesi yang sudah dapat Anda buka.',
    help_overview:
      'Gunakan perintah pencarian atau biarkan agen memanggil alat pencarian sesi. Sesi milik orang lain tidak pernah muncul di hasil atau saran, dan pencarian bawaan Rox tetap tersedia jika dinonaktifkan.',
    listing_first_run: 'Buka pencarian sesi',
    panel_results: 'Pencarian sesi',
    panel_settings: 'Pencarian sesi',
    command_open_search: 'Cari sesi terdahulu',
    keyword_search: 'cari',
    keyword_history: 'riwayat',
    tool_session_search_title: 'Cari sesi terdahulu',
    tool_session_event_search_title: 'Cari pesan sesi',
    tool_session_event_read_title: 'Baca pesan yang cocok',
    perm_sessions_read_reason:
      'Mencari pesan terdahulu berdasarkan frasa di sesi yang sudah dapat Anda buka.',
    'setting_max-search-results_label': 'Hasil maksimum',
    'setting_max-search-results_help':
      'Batas atas kecocokan yang dikembalikan per kueri, dari 1 hingga 100.',
    'setting_search-timeout-ms_label': 'Batas waktu pencarian (ms)',
    'setting_search-timeout-ms_help':
      'Waktu tunggu maksimum untuk hasil pencarian, dari 1000 hingga 30000 ms.',
    setting_scope_label: 'Cakupan pencarian',
    setting_scope_help:
      'Batasi kecocokan pada proyek saat ini atau cari di semua sesi yang dapat Anda buka.',
    setting_scope_same_project: 'Hanya proyek yang sama',
    setting_scope_all_accessible: 'Semua sesi yang dapat diakses',
    'setting_highlight-context-lines_label':
      'Baris konteks di sekitar kecocokan',
    'setting_highlight-context-lines_help':
      'Jumlah baris sekitar yang ditampilkan dalam pratinjau, dari 1 hingga 10.',
    ui_query_placeholder: 'Cari pesan di sesi terdahulu…',
    ui_query_aria: 'Cari sesi terdahulu berdasarkan frasa',
    ui_search_button: 'Cari',
    ui_suggestions_label: 'Saran',
    ui_results_count: '{{count}} kecocokan',
    ui_jump_to_message: 'Lompat ke pesan',
    ui_selected_message: 'Pesan terpilih {{messageId}} di {{sessionId}}',
    ui_empty_results:
      'Tidak ditemukan apa pun. Persempit frasa atau perluas cakupan.',
    ui_capped_results: 'Terlalu banyak hasil. Persempit frasa.',
    ui_recent_queries: 'Pencarian terbaru',
    ui_clear_recent: 'Hapus pencarian terbaru',
    ui_scope_badge: 'Cakupan: {{scope}}',
    ui_diag_ok: 'Pencarian sesi dalam kondisi sehat.',
    error_not_found: 'Tidak ditemukan atau sesi tidak tersedia.',
    error_permission_denied:
      'Izin membaca sesi diperlukan untuk mencari sesi terdahulu.',
    error_invalid_settings:
      'Setelan pencarian berada di luar batas yang diizinkan.',
  },
  extSharedNotes: {
    card_name: 'Catatan Bersama',
    card_summary:
      'Edit catatan Markdown di percakapan dan tinjau suntingan agen sebelum diterapkan.',
    card_description:
      'Menambahkan kartu catatan Markdown yang dapat diedit ke percakapan serta panel samping usulan. Agen mengusulkan suntingan per blok alih-alih langsung menimpa. Beberapa peserta dapat menerima usulan terpisah dan mengurungkan suntingan terakhir tanpa menghilangkan suntingan lain.',
    help_overview:
      'Buka catatan atau minta agen mengusulkan perubahan. Terima, tolak, urungkan, atau ulangi setiap suntingan blok secara terpisah.',
    listing_first_run: 'Buka catatan bersama',
    panel_proposals: 'Usulan suntingan',
    panel_settings: 'Catatan Bersama',
    action_review_proposals: 'Tinjau usulan suntingan',
    command_open_notes: 'Buka catatan bersama',
    tool_notes_read_title: 'Baca catatan bersama',
    tool_notes_propose_title: 'Usulkan suntingan catatan',
    tool_notes_resolve_title: 'Selesaikan usulan catatan',
    perm_sessions_read_reason:
      'Membaca konteks sesi aktif untuk melampirkan kartu catatan dan memeriksa akses.',
    perm_messages_write_reason:
      'Menyisipkan atau memperbarui kartu catatan bersama di dalam percakapan.',
    perm_documents_read_reason:
      'Membaca dokumen Markdown untuk menghitung diff blok bagi usulan.',
    perm_documents_write_reason:
      'Menerapkan suntingan yang diusulkan ke dokumen hanya setelah Anda menerimanya.',
    'setting_agent-edits-require-review_label': 'Suntingan agen perlu ditinjau',
    'setting_agent-edits-require-review_help':
      'Simpan perubahan agen sebagai usulan sampai seorang peserta menerimanya.',
    'setting_autosave-delay-ms_label': 'Jeda simpan otomatis (ms)',
    'setting_max-proposal-bytes_label': 'Ukuran usulan maksimum (byte)',
    ui_accept: 'Terima',
    ui_reject: 'Tolak',
    ui_undo: 'Urungkan',
    ui_redo: 'Ulangi',
    ui_status_pending: 'Diusulkan',
    ui_status_accepted: 'Diterima',
    ui_status_rejected: 'Ditolak',
    ui_status_undone: 'Diurungkan',
    ui_empty: 'Belum ada usulan suntingan untuk catatan ini',
    ui_resolved_by: 'Diselesaikan oleh {{actor}}',
    error_proposal_stale: 'Catatan telah berubah setelah usulan ini dibuat.',
    error_proposal_not_pending: 'Usulan ini tidak lagi menunggu keputusan.',
    error_version_conflict:
      'Usulan telah berubah. Muat ulang sebelum melanjutkan.',
    error_nothing_to_undo:
      'Usulan ini tidak memiliki perubahan diterima yang dapat diurungkan.',
    error_undo_conflict:
      'Suntingan berikutnya mengubah blok yang sama. Pengurungan selektif diblokir.',
    error_forbidden: 'Anda tidak memiliki izin edit untuk catatan ini.',
    error_proposal_too_large:
      'Usulan melebihi batas ukuran yang dikonfigurasi.',
    diag_missing_sessions_read:
      'Catatan Bersama memerlukan sessions.read untuk menentukan konteks catatan.',
  },
  extSideChat: {
    card_name: 'Percakapan sampingan',
    card_summary:
      'Cabangkan percakapan pada pesan saat ini dan lanjutkan di sampingnya.',
    card_description:
      'Perintah /side menyalin percakapan hingga pesan saat ini ke percakapan sampingan di samping dialog utama. Balas di cabang sampingan dan kembali kapan saja tanpa mengubah dialog utama.',
    help_overview:
      'Jalankan /side atau pilih "Cabangkan di sini" pada sebuah pesan. Percakapan sampingan menyimpan tautan ke pesan sumber; menonaktifkan ekstensi akan menutup panel samping sambil membiarkan percakapan yang dibuat tetap utuh.',
    listing_first_run: 'Mulai percakapan sampingan (/side)',
    command_side: 'Percakapan sampingan (/side)',
    keyword_side: 'sampingan',
    keyword_branch: 'cabang',
    action_branch_here: 'Cabangkan di sini ke percakapan sampingan',
    panel_side_pane: 'Percakapan sampingan',
    panel_side_list: 'Percakapan sampingan',
    panel_settings: 'Percakapan sampingan',
    tool_side_branch_title: 'Cabangkan ke percakapan sampingan',
    perm_sessions_read_reason:
      'Membaca riwayat percakapan sumber hingga pesan percabangan.',
    perm_sessions_start_reason: 'Membuat percakapan sampingan baru milik Anda.',
    perm_sessions_write_reason:
      'Mengirim balasan di percakapan sampingan tanpa mengubah dialog utama.',
    'setting_list-visible-rows_label': 'Baris terlihat di daftar sampingan',
    'setting_list-visible-rows_help':
      'Berapa banyak percakapan sampingan yang ditampilkan sebelum bergulir, dari 1 hingga 25.',
    'setting_auto-focus-side_label': 'Fokuskan panel samping setelah /side',
    'setting_auto-focus-side_help':
      'Pindahkan fokus kursor secara otomatis ke kolom tulis percakapan sampingan.',
    'setting_max-links-per-source_label':
      'Cabang sampingan maksimum per percakapan',
    'setting_max-links-per-source_help':
      'Batas tautan sampingan tersimpan per percakapan sumber, dari 1 hingga 100.',
    ui_backlink: 'Dicabangkan dari {{sourceId}} pada pesan {{messageId}}',
    ui_return_main: 'Kembali ke dialog utama',
    ui_reply_placeholder: 'Balas di percakapan sampingan…',
    ui_reply_aria: 'Pesan balasan di percakapan sampingan',
    ui_send_reply: 'Kirim',
    ui_empty_list:
      'Belum ada percakapan sampingan yang dicabangkan dari dialog ini.',
    ui_open_side: 'Buka',
    ui_no_active_side:
      'Jalankan /side pada pesan percakapan untuk membuka cabang sampingan.',
    ui_diag_ok: 'Percakapan sampingan dalam kondisi sehat.',
    error_no_turn: 'Percakapan ini belum memiliki pesan untuk dicabangkan.',
    error_side_source:
      'Percakapan sampingan tidak dapat memulai percakapan sampingan lain.',
    error_subagent_source:
      'Percakapan subagen tidak dapat memulai percakapan sampingan.',
    error_create_failed: 'Tidak dapat membuat percakapan sampingan. Coba lagi.',
    error_permission_denied:
      'Izin sesi yang diperlukan untuk percakapan sampingan tidak tersedia.',
    error_invalid_settings:
      'Setelan percakapan sampingan berada di luar batas yang diizinkan.',
  },
  extSpecialists: {
    card_name: 'Spesialis',
    card_summary:
      'Katalog independen asisten spesialis dengan percakapan terisolasi, peran proyek, dan memori pribadi.',
    card_description:
      'Buat spesialis khusus untuk bidang pekerjaan berulang. Setiap spesialis menyimpan instruksi terisolasi, memori pribadi, proyek tertaut, dan daftar percakapannya sendiri. Menonaktifkan ekstensi memulihkan navigasi Agen standar sambil mempertahankan semua percakapan dan data tersimpan.',
    help_overview:
      'Menonaktifkan Spesialis memulihkan navigasi standar tanpa kehilangan percakapan atau memori spesialis. Menghapus data ekstensi akan menghapus catatan spesialis tersimpan secara terpisah.',
    listing_first_run: 'Buka Spesialis',
    panel_specialists: 'Spesialis',
    panel_settings: 'Spesialis',
    action_assign_specialist: 'Tetapkan ke spesialis',
    command_new_specialist: 'Buat spesialis',
    tool_read_state_title: 'Baca status spesialis',
    tool_update_state_title: 'Perbarui status spesialis',
    perm_sessions_read_reason:
      'Menampilkan daftar dan membatasi percakapan agen per spesialis.',
    perm_sessions_write_reason:
      'Mengikat dan mengarsipkan percakapan milik seorang spesialis.',
    perm_sessions_start_reason:
      'Memulai percakapan baru dengan instruksi spesialis terpilih.',
    perm_profile_read_reason:
      'Menjaga katalog dan memori spesialis tetap terbatas pada profil aktif.',
    'setting_auto-complete-days_label':
      'Tandai percakapan spesialis siaga sebagai selesai setelah (hari)',
    'setting_auto-archive-enabled_label':
      'Arsipkan percakapan selesai secara otomatis',
    'setting_auto-archive-days_label':
      'Arsipkan percakapan selesai setelah (hari)',
    ui_empty: 'Belum ada spesialis yang dibuat di profil ini',
    ui_projects: 'Proyek tertaut',
    ui_conversations: 'Percakapan',
    error_project_already_owned: 'Proyek ini sudah memiliki spesialis pemilik.',
    error_state_conflict:
      'Status spesialis berubah secara bersamaan. Muat ulang lalu coba lagi.',
    error_memory_full: 'Memori spesialis dibatasi hingga 3.000 karakter.',
    error_settings_invalid_json:
      'Setelan spesialis harus berupa objek JSON yang valid.',
    error_session_unbound:
      'Percakapan ini tidak terikat ke spesialis mana pun.',
    diag_missing_sessions_read:
      'Spesialis memerlukan sessions.read untuk mengisolasi percakapan per spesialis.',
  },
  extSubagentClaudeCode: {
    card_name: 'Subagen Claude Code',
    card_summary: 'Delegasikan satu tugas ke Claude Code.',
    card_description:
      'Serahkan satu tugas mandiri ke eksekusi Claude Code baru tanpa persistensi di folder sesi. Delegasi tidak berbagi riwayat dan stderr tidak pernah masuk ke sesi.',
    help_overview:
      'Setiap tugas berjalan sekali dalam proses baru tanpa persistensi sesi. Tugas tidak berbagi riwayat. Berkas yang diubah sebelum pembatalan tidak dipulihkan.',
    listing_task: 'Delegasikan satu tugas ke Claude Code',
    listing_example:
      'Jalankan dua delegasi Claude Code terisolasi tanpa berbagi riwayat dan tanpa kebocoran stderr.',
    listing_cap_one_shot:
      'Proses baru tanpa persistensi per tugas yang didelegasikan',
    listing_cap_no_history: 'Tanpa riwayat bersama dan tanpa kebocoran stderr',
    listing_cap_isolation:
      'Penolakan autentikasi yang jelas; tanpa token Rox atau akses data ekstra',
    listing_first_run: 'Batalkan delegasi Claude Code aktif',
    kw_claude: 'claude',
    kw_subagent: 'subagen',
    kw_delegate: 'delegasi',
    kw_cancel: 'batal',
    tool_subagent_claude_code_title: 'Subagen Claude Code',
    adapter_claude_title: 'Adaptor CLI headless Claude Code',
    command_cancel_delegation: 'Batalkan delegasi Claude Code',
    panel_settings: 'Subagen Claude Code',
    perm_sessions_read_reason:
      'Memeriksa akses ke sesi pemanggil dan mencatat silsilah delegasi.',
    perm_process_launch_reason:
      'Menjalankan Claude Code CLI yang masuk daftar izin di mesin Anda untuk setiap tugas yang didelegasikan.',
    perm_agents_delegate_reason:
      'Mendelegasikan satu tugas mandiri dari sesi agen saat ini.',
    'setting_executable-path_label': 'Jalur ke Claude Code CLI',
    'setting_executable-path_help':
      'Harus mengarah ke biner claude yang masuk daftar izin di mesin sesi.',
    setting_model_label: 'Model',
    setting_model_help:
      'Biarkan kosong untuk menggunakan setelan model bawaan Claude Code.',
    'setting_permission-mode_label': 'Mode izin',
    'setting_permission-mode_help':
      'Mode izin non-interaktif untuk eksekusi headless Claude Code.',
    'setting_permission-mode_dont-ask': 'Tolak apa pun yang belum diizinkan',
    'setting_permission-mode_accept-edits':
      'Terima suntingan berkas, tolak permintaan lain',
    'setting_permission-mode_auto':
      'Biarkan pengklasifikasi Claude Code memutuskan',
    'setting_permission-mode_plan': 'Rencanakan saja dan kembalikan rencananya',
    'setting_permission-mode_bypass':
      'Lewati pemeriksaan izin (memerlukan pintasan izin mesin)',
    'setting_dispose-grace-ms_label': 'Masa tenggang penghentian (ms)',
    'setting_dispose-grace-ms_help':
      'Waktu tunggu sebelum menghentikan paksa proses Claude Code yang dibatalkan (500-30000).',
    ui_status_running: 'Berjalan',
    ui_status_completed: 'Selesai',
    ui_status_error: 'Gagal',
    ui_status_aborted: 'Dibatalkan',
    ui_cancel: 'Batal',
    ui_cancel_requested:
      'Pembatalan diminta untuk tugas Claude Code yang didelegasikan.',
    ui_no_active_delegation:
      'Tidak ada delegasi Claude Code aktif untuk dibatalkan.',
    aria_delegation_card: 'Hasil delegasi subagen Claude Code',
    aria_cancel_delegation: 'Batalkan tugas Claude Code yang didelegasikan ini',
    aria_settings_page: 'Setelan subagen Claude Code',
    diag_sessions_read_missing: 'Izin sessions.read dicabut.',
    diag_process_launch_missing:
      'Izin process.launch tidak diberikan di mesin ini.',
    diag_executable_invalid:
      'Jalur eksekusi harus menargetkan claude CLI yang masuk daftar izin.',
    diag_grace_invalid:
      'Masa tenggang penghentian harus antara 500 dan 30000 ms.',
    error_executable_missing: 'Claude Code CLI tidak ditemukan di {{path}}.',
    error_not_signed_in:
      'Claude Code belum masuk di mesin ini. Masuk terlebih dahulu, lalu coba lagi.',
    error_failed:
      'Claude Code berhenti sebelum memberikan jawaban ({{stage}}, {{category}}).',
    error_aborted: 'Tugas Claude Code yang didelegasikan dibatalkan.',
    error_executor_unavailable: 'Sesi ini tidak memiliki mesin terhubung.',
  },
  extSubagentCodex: {
    card_name: 'Subagen Codex',
    card_summary:
      'Delegasikan satu tugas ke Codex melalui app-server miliknya.',
    card_description:
      'Serahkan satu tugas mandiri ke eksekusi Codex baru di folder sesi. Sesi hanya menerima jawaban akhir atau catatan kegagalan singkat. Codex menggunakan sesi masuk dan setelannya sendiri.',
    help_overview:
      'Setiap tugas berjalan sekali dalam thread Codex sementara. Tidak ada tindak lanjut dan tidak ada lanjutkan. Pembatalan hanya menghentikan tugas yang didelegasikan.',
    listing_task: 'Delegasikan satu tugas ke Codex',
    listing_example:
      'Jalankan tugas terfokus di thread Codex sementara dan kembalikan hanya jawaban akhirnya.',
    listing_cap_one_shot:
      'Satu thread app-server sementara sekali jalan per tugas',
    listing_cap_cancel: 'Batal hanya menghentikan eksekusi yang didelegasikan',
    listing_cap_isolation:
      'Tidak ada token Rox atau akses data ekstra yang diteruskan ke anak',
    listing_first_run: 'Batalkan delegasi Codex aktif',
    kw_codex: 'codex',
    kw_subagent: 'subagen',
    kw_delegate: 'delegasi',
    kw_cancel: 'batal',
    tool_subagent_codex_title: 'Subagen Codex',
    adapter_codex_title: 'Adaptor app-server Codex CLI',
    command_cancel_delegation: 'Batalkan delegasi Codex',
    panel_settings: 'Subagen Codex',
    perm_sessions_read_reason:
      'Memeriksa akses ke sesi pemanggil dan mencatat silsilah delegasi.',
    perm_process_launch_reason:
      'Menjalankan Codex CLI yang masuk daftar izin di mesin Anda untuk setiap tugas yang didelegasikan.',
    perm_agents_delegate_reason:
      'Mendelegasikan satu tugas mandiri dari sesi agen saat ini.',
    'setting_executable-path_label': 'Jalur ke Codex CLI',
    'setting_executable-path_help':
      'Harus mengarah ke biner codex yang masuk daftar izin di mesin sesi.',
    setting_model_label: 'Model',
    setting_model_help:
      'Biarkan kosong untuk menggunakan setelan model bawaan Codex.',
    'setting_permission-mode_label': 'Mode persetujuan',
    'setting_permission-mode_help':
      'Kebijakan persetujuan non-interaktif yang diteruskan ke Codex thread/start.',
    'setting_permission-mode_never':
      'Jangan pernah tanya (tindakan terblokir gagal di dalam Codex)',
    'setting_permission-mode_approve':
      'Biarkan Codex meninjau permintaannya sendiri',
    'setting_permission-mode_bypass':
      'Lewati persetujuan dan sandbox (memerlukan pintasan izin mesin)',
    'setting_dispose-grace-ms_label': 'Masa tenggang penghentian (ms)',
    'setting_dispose-grace-ms_help':
      'Waktu tunggu sebelum menghentikan paksa proses Codex yang dibatalkan (500-30000).',
    ui_status_running: 'Berjalan',
    ui_status_completed: 'Selesai',
    ui_status_error: 'Gagal',
    ui_status_aborted: 'Dibatalkan',
    ui_cancel: 'Batal',
    ui_cancel_requested:
      'Pembatalan diminta untuk tugas Codex yang didelegasikan.',
    ui_no_active_delegation: 'Tidak ada delegasi Codex aktif untuk dibatalkan.',
    aria_delegation_card: 'Hasil delegasi subagen Codex',
    aria_cancel_delegation: 'Batalkan tugas Codex yang didelegasikan ini',
    aria_settings_page: 'Setelan subagen Codex',
    diag_sessions_read_missing: 'Izin sessions.read dicabut.',
    diag_process_launch_missing:
      'Izin process.launch tidak diberikan di mesin ini.',
    diag_executable_invalid:
      'Jalur eksekusi harus menargetkan codex CLI yang masuk daftar izin.',
    diag_grace_invalid:
      'Masa tenggang penghentian harus antara 500 dan 30000 ms.',
    error_executable_missing: 'Codex CLI tidak ditemukan di {{path}}.',
    error_not_signed_in:
      'Codex belum masuk di mesin ini. Jalankan codex login lalu coba lagi.',
    error_failed:
      'Codex berhenti sebelum memberikan jawaban ({{stage}}, {{category}}).',
    error_aborted: 'Tugas Codex yang didelegasikan dibatalkan.',
    error_executor_unavailable: 'Sesi ini tidak memiliki mesin terhubung.',
  },
  extTeamTasks: {
    card_name: 'Tugas Tim',
    card_summary:
      'Delegasikan tugas ke agen dari preset dan pantau eksekusinya pada tugas tersebut.',
    card_description:
      'Menambahkan tindakan Delegasikan dengan preset yang dapat digunakan ulang, panel eksekusi agen tertaut di setiap tugas, dan tindakan untuk membuka hasil eksekusi di samping tugas. Satu delegasi memulai satu eksekusi.',
    listing_task: 'Delegasikan tugas ke agen',
    listing_first_run: 'Delegasikan tugas saat ini',
    action_delegate_task: 'Delegasikan ke agen',
    action_attach_to_task: 'Lampirkan ke tugas terbuka',
    action_open_result_beside: 'Buka hasil di samping',
    action_detach: 'Lepaskan',
    panel_task_runs: 'Eksekusi agen',
    panel_empty: 'Belum ada eksekusi agen pada tugas ini.',
    panel_presets: 'Preset delegasi',
    presets_empty: 'Belum ada preset.',
    command_delegate_current_task: 'Delegasikan tugas saat ini ke agen',
    setting_delegation_presets_label: 'Preset delegasi',
    setting_delegation_presets_help:
      'Setiap preset menentukan rekan agen dan instruksi opsional. Delegasikan menggunakan preset pertama.',
    setting_advance_status_label:
      'Pindahkan tugas ke Sedang dikerjakan saat didelegasikan',
    perm_tasks_read_reason:
      'Menampilkan tugas beserta eksekusi agen yang tertaut dengannya.',
    perm_tasks_write_reason:
      'Mengubah status tugas dan menautkan eksekusi ke tugas.',
    perm_sessions_read_reason:
      'Menampilkan status eksekusi langsung pada tugas.',
    perm_sessions_start_reason:
      'Memulai satu eksekusi agen untuk tugas yang didelegasikan.',
    status_starting: 'Memulai',
    status_working: 'Bekerja',
    status_idle: 'Siaga',
    status_completed: 'Selesai',
    status_failed: 'Gagal',
    toast_delegated: 'Didelegasikan dengan preset {{preset}}',
    toast_attached: 'Sesi dilampirkan ke tugas',
    error_preset_not_found: 'Buat preset delegasi di Setelan terlebih dahulu.',
    error_no_current_task: 'Buka tugas terlebih dahulu.',
    error_session_not_attached: 'Tugas ini belum memiliki eksekusi agen.',
  },
  extTencentDocs: {
    card_name: 'Tencent Docs',
    card_summary:
      'Baca dokumen dan tabel Tencent Docs di Rox melalui server MCP resmi.',
    card_description:
      'Hubungkan akun Tencent Docs Anda. Agen membaca dokumen dan tabel yang dapat Anda buka. Pengeditan tetap nonaktif sampai Anda mengganti mode akses ke baca dan tulis.',
    listing_first_run: 'Hubungkan Tencent Docs',
    account_title: 'Akun Tencent Docs',
    tool_read_table_title: 'Baca tabel Tencent Docs',
    tool_call_tool_title: 'Panggil alat MCP Tencent Docs',
    action_connect: 'Hubungkan Tencent Docs',
    action_reconnect: 'Hubungkan lagi',
    action_sign_out: 'Keluar',
    action_retry: 'Coba lagi',
    action_cancel: 'Batal',
    action_open: 'Buka halaman otorisasi',
    status_connected: 'Terhubung',
    status_disconnected: 'Tidak terhubung',
    status_connecting: 'Menghubungkan',
    status_reconnect: 'Hubungkan ulang',
    status_unavailable: 'Tidak tersedia',
    mode_read_only: 'Hanya baca',
    mode_read_write: 'Baca dan tulis',
    setting_access_mode_label: 'Mode akses',
    setting_access_mode_help:
      'Mode hanya baca memblokir semua alat edit sebelum panggilan API apa pun meninggalkan Rox.',
    perm_network_reason:
      'Menghubungi server MCP resmi Tencent Docs di docs.qq.com.',
    perm_read_reason: 'Membaca dokumen dan tabel yang dapat dibuka akun Anda.',
    perm_connect_reason: 'Masuk ke Tencent Docs melalui koneksi MCP Rox Anda.',
    error_read_only:
      'Mode hanya baca aktif. Pengeditan dihentikan sebelum permintaan apa pun dikirim ke Tencent Docs.',
    error_unknown_tool:
      'Alat ini tidak diklasifikasikan sebagai hanya-baca, sehingga mode hanya baca memblokirnya.',
    error_auth_incomplete: 'Otorisasi belum selesai. Coba lagi.',
    error_unavailable: 'Tencent Docs tidak dapat dijangkau saat ini.',
    help_sign_out:
      'Keluar akan menghapus izin yang tersimpan di Rox. Tencent Docs tidak menyediakan endpoint pencabutan, jadi hapus juga aplikasinya di setelan Tencent Docs Anda.',
    help_browser: 'Selesaikan otorisasi di peramban pada komputer ini.',
  },
  extThemeCheck: {
    card_name: 'Pemeriksa Tema',
    card_summary:
      'Pratinjau token desain Rox, permukaan, status, dan kontras WCAG tanpa mengubah tema utama Anda.',
    card_description:
      'Menampilkan token semantik Rox, contoh permukaan, dan status interaktif beserta rasio kontras WCAG untuk setiap pasangan. Setelan tema aktif Anda tidak pernah diubah; menutup pratinjau memulihkan semua token asli.',
    help_overview:
      'Tutup panel pratinjau atau nonaktifkan ekstensi untuk segera memulihkan tema asli Anda.',
    listing_first_run: 'Buka Pemeriksa Tema',
    panel_theme_check: 'Pemeriksa Tema',
    panel_settings: 'Pemeriksa Tema',
    command_open_theme_check: 'Buka Pemeriksa Tema',
    perm_profile_read_reason:
      'Membaca katalog tema profil untuk mempratinjau token dan menghitung kontras.',
    setting_threshold_label: 'Ambang kontras',
    setting_threshold_aa45: 'WCAG AA (4.5:1)',
    setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
    'setting_apply-preview-to-app_label':
      'Pratinjau di seluruh jendela saat ini',
    'setting_apply-preview-to-app_help':
      'Pratinjau token sementara pada root jendela sampai panel ditutup.',
    'setting_include-large-text_label':
      'Periksa juga pasangan teks besar (3.0:1)',
    ui_surfaces: 'Permukaan dan status',
    ui_token_sheet: 'Lembar kontras token',
    ui_problems: 'Masalah kontras',
    ui_no_problems: 'Semua pasangan token yang diperiksa memenuhi ambang',
    ui_low_contrast:
      'Kontras rendah: {{ratio}} dari {{threshold}} yang disyaratkan',
    ui_close_preview: 'Tutup pratinjau',
    error_theme_invalid:
      'Tema ini gagal validasi ThemeV3 dan tidak dapat dipratinjau.',
    error_color_unparsed: 'Nilai warna ini tidak dapat diurai.',
    error_owner_conflict:
      'Sesi pratinjau lain sedang menggunakan pratinjau jendela.',
    diag_preview_stuck:
      'Pratinjau aktif masih terbuka dan dapat dipulihkan dengan aman.',
  },
  extVoiceInput: {
    card_name: 'Input suara',
    card_summary:
      'Dikte ke draf mana pun menggunakan pengenalan lokal atau transkripsi cloud Rox dengan persetujuan.',
    card_description:
      'Menambahkan pilihan penyedia (pengenal desktop lokal atau cloud Rox /dictation/transcribe), pemilih mikrofon, dan transkripsi berkas audio ke draf aktif Anda. Tanpa izin Anda, mikrofon tetap mati dan tidak ada audio yang meninggalkan perangkat Anda.',
    help_overview:
      'Penyedia dipilih sebelum perekaman dimulai dan tidak pernah beralih diam-diam ke cloud jika pengenalan lokal gagal.',
    listing_first_run: 'Transkripsikan berkas audio ke draf',
    panel_settings: 'Input suara',
    command_transcribe_file: 'Transkripsikan berkas audio ke draf',
    action_dictate: 'Dikte ke draf',
    adapter_local_recognizer: 'Pengenal ucapan lokal',
    perm_files_read_reason:
      'Membaca berkas audio pilihan pengguna untuk transkripsi.',
    perm_network_connect_reason:
      'Mengirim audio ke /dictation/transcribe hanya dengan persetujuan cloud eksplisit Anda.',
    perm_connections_use_reason:
      'Menggunakan endpoint dikte cloud Rox yang telah disetujui.',
    perm_profile_read_reason: 'Membaca preferensi input suara profil.',
    setting_provider_label: 'Penyedia pengenalan',
    setting_language_label: 'Bahasa (ISO 639-1 atau auto)',
    setting_device_label: 'Perangkat mikrofon',
    setting_cloud_consent_label:
      'Izinkan pengunggahan audio ke cloud Rox (/dictation/transcribe)',
    setting_cloud_consent_help:
      'Nonaktif secara bawaan. Tanpa persetujuan, audio tidak pernah meninggalkan perangkat Anda.',
    provider_auto: 'Otomatis (lokal terlebih dahulu)',
    provider_local: 'Di komputer ini',
    provider_cloud: 'Cloud Rox',
    error_permission_microphone:
      'Akses mikrofon nonaktif. Izinkan untuk mendikte.',
    error_permission_upload:
      'Unggahan audio cloud nonaktif. Berikan persetujuan atau beralih ke pengenalan lokal.',
    error_recording_too_long: 'Rekaman melebihi batas 299 detik.',
    error_recording_too_large: 'Rekaman melebihi batas 8 MiB.',
    error_model_missing: 'Model ucapan lokal belum disiapkan.',
    diag_no_provider_ready:
      'Baik model lokal maupun unggahan cloud berizin belum diaktifkan.',
    ui_transcript_inserted: 'Transkrip disisipkan ke draf',
  },
  extWorkCost: {
    card_name: 'Biaya kerja',
    card_summary: 'Biaya satu langkah, keseluruhan sesi, dan tugas anaknya.',
    card_description:
      'Menampilkan biaya setiap langkah sesi agen, total sesi, dan total beserta tugas anak. Setiap angka mencantumkan versi tarif serta mata uang dan memisahkan token cache. Tugas anak bersama hanya dihitung sekali. Model tanpa harga yang diketahui ditandai secara eksplisit sebagai tanpa harga.',
    help_overview:
      'Angka berasal ketat dari catatan penggunaan Rox dan harga berlaku. Ini bukan faktur.',
    listing_first_run: 'Buka biaya kerja',
    panel_cost: 'Biaya kerja',
    panel_settings: 'Biaya kerja',
    action_show_cost: 'Tampilkan biaya kerja',
    tool_cost_status_title: 'Periksa biaya kerja sesi',
    perm_sessions_read_reason:
      'Membaca catatan penggunaan sesi agen Anda, versi tarif berlaku, dan tautan sesi anak.',
    perm_profile_read_reason:
      'Membaca metadata harga profil dan preferensi mata uang tampilan.',
    'setting_show-chip_label': 'Tampilkan chip biaya',
    'setting_chip-shows_label': 'Chip menampilkan',
    'setting_chip-shows_total_step': 'Total dan langkah terakhir',
    'setting_chip-shows_total': 'Total saja',
    'setting_display-currency_label': 'Mata uang tampilan',
    currency_usd: 'USD',
    currency_rub: 'RUB',
    currency_eur: 'EUR',
    'setting_exchange-rate_label': 'Nilai tukar ke USD (manual)',
    'setting_session-budget-usd_label': 'Anggaran sesi (USD)',
    'setting_budget-includes-children_label':
      'Hitung tugas anak dalam anggaran',
    'setting_budget-alerts_label': 'Peringatan anggaran pada 80% dan 100%',
    'setting_show-cache-split_label': 'Tampilkan rincian biaya token cache',
    label_unpriced: 'Harga tidak diketahui',
    label_partial: 'Sebagian: beberapa panggilan tidak memiliki harga',
    label_tariff_version: 'Versi tarif {{version}}',
    label_session_total: 'Sesi: {{amount}} {{currency}}',
    label_family_total: 'Dengan anak: {{amount}} {{currency}}',
    label_cache_split: 'Baca cache {{read}} / tulis {{write}} {{currency}}',
    error_permission_denied: 'Akses ke catatan penggunaan tidak diberikan.',
    error_pricing_unavailable:
      'Tarif tidak dapat dibaca. Menampilkan token tanpa biaya.',
  },
  extWorkProgress: {
    card_name: 'Progres kerja',
    card_summary: 'Pohon tugas dan laporan berkala untuk pekerjaan agen.',
    card_description:
      'Menampilkan apa yang sedang dikerjakan agen dan apa yang sudah selesai. Pohon tugas dan bilah progres mengikuti sesi. Laporan berkala mencatat perubahan pada setiap periode.',
    help_overview:
      'Agen menerbitkan pohon tugasnya dengan alat dan menandai tugas selesai saat bekerja. Rencana sesi agen pemrograman muncul di pohon yang sama. Laporan nonaktif sampai Anda mengaktifkan bagian Laporan.',
    listing_first_run: 'Buka panel progres',
    part_reports: 'Laporan berkala',
    panel_progress: 'Progres',
    panel_settings: 'Progres kerja',
    command_open_panel: 'Buka progres kerja',
    tool_progress_plan_title: 'Terbitkan pohon tugas',
    tool_progress_update_title: 'Perbarui status tugas',
    tool_progress_read_title: 'Baca pohon tugas',
    perm_sessions_read_reason:
      'Memeriksa apakah Anda dapat membuka sesi dan membaca rencananya.',
    perm_model_call_reason:
      'Menulis laporan singkat per periode dengan model sesi. Ditagihkan ke pemilik sesi. Hanya digunakan saat Laporan berkala aktif.',
    'setting_report-intervals_label': 'Interval laporan (menit)',
    'setting_report-intervals_help':
      'Satu hingga lima nilai berurutan naik, dari 15 hingga 10080.',
    'setting_max-tasks_label': 'Tugas per sesi',
    'setting_max-tasks_help':
      'Batas atas tugas dalam satu pohon sesi, 1 hingga 1000.',
    'setting_auto-open_label': 'Buka panel saat sesi mendapatkan pohon tugas',
    ui_empty: 'Belum ada pohon tugas untuk sesi ini',
    ui_progress: '{{done}} dari {{total}} selesai',
    ui_percent: '{{percent}}%',
    ui_reports: 'Laporan',
    ui_no_reports: 'Belum ada laporan',
    ui_report_period: '{{level}}: {{start}} sampai {{end}}',
    ui_status_pending: 'Tertunda',
    ui_status_active: 'Sedang dikerjakan',
    ui_status_done: 'Selesai',
    ui_status_blocked: 'Terhalang',
    ui_status_retired: 'Dihentikan',
    ui_intervals_invalid:
      'Gunakan satu hingga lima nilai berurutan naik dari 15 hingga 10080',
    ui_save: 'Simpan',
    ui_saved: 'Tersimpan',
    ui_open_session_first: 'Buka sesi agen untuk melihat progresnya',
    error_not_found: 'Sesi tidak ditemukan atau tidak tersedia untuk Anda',
    error_permission_denied: 'Ekstensi tidak memiliki izin untuk ini',
  },
  extWorkspaceEditor: {
    card_name: 'Editor ruang kerja',
    card_summary:
      'Pohon berkas, pencarian, tab, dan penyimpanan aman untuk salinan kerja sesi.',
    card_description:
      'Buka salinan kerja di balik sesi agen. Jelajahi pohon berkas, cari teks di seluruh berkas, simpan berkas di tab, dan edit. Penyimpanan memeriksa revisi berkas dan berhenti jika orang lain telah mengubah berkas tersebut.',
    help_revision:
      'Setiap penyimpanan membandingkan berkas dengan versi yang Anda buka.',
    listing_first_run: 'Cari di berkas ruang kerja',
    panel_workspace_files: 'Berkas ruang kerja',
    panel_workspace_browser: 'Peramban ruang kerja',
    panel_settings: 'Setelan editor ruang kerja',
    command_search_in_files: 'Cari di berkas ruang kerja',
    command_go_to_file: 'Buka berkas ruang kerja',
    action_open_in_editor: 'Buka di editor',
    action_save: 'Simpan',
    tool_workspace_files_title: 'Berkas ruang kerja',
    adapter_workspace_files: 'Adaptor eksekutor berkas ruang kerja',
    perm_sessions_read_reason:
      'Mengidentifikasi sesi aktif dan salinan kerjanya.',
    perm_files_read_reason:
      'Menampilkan pohon berkas ruang kerja sesi, membuka berkas, dan mencari teksnya.',
    perm_files_write_reason:
      'Menyimpan berkas di ruang kerja sesi saat revisinya masih cocok.',
    'setting_excluded-directories_label': 'Direktori yang dikecualikan',
    'setting_show-hidden_label': 'Tampilkan dotfile',
    label_editor_buffer: 'Konten berkas',
    state_no_open_file: 'Pilih berkas dari pohon ruang kerja untuk membukanya.',
    conflict_title: 'Berkas berubah di disk',
    conflict_body: 'Seseorang mengubah berkas ini setelah Anda membukanya.',
    conflict_reload: 'Muat ulang',
    conflict_overwrite: 'Timpa',
    error_path_escape: 'Jalur ini berada di luar ruang kerja.',
    error_too_large: 'Berkas di atas 4 MB dibuka sebagai hanya-baca.',
    error_search_truncated: 'Pencarian dihentikan pada 2.000 hasil.',
    error_regex_timeout: 'Pola ini memakan waktu terlalu lama dan dihentikan.',
  },
  extensionHost: {
    off: 'Ekstensi ini nonaktif',
    failed: 'Ekstensi gagal',
    textVersionShow: 'Tampilkan versi teks',
    textVersionHide: 'Sembunyikan versi teks',
  },
  extensions: {
    title: 'Ekstensi',
    tabBrowse: 'Jelajahi',
    tabInstalled: 'Terinstal',
    tabUpdates: 'Pembaruan',
    tabProfiles: 'Profil',
    tabsLabel: 'Bagian Ekstensi',
    back: 'Kembali',
    searchPlaceholder: 'Cari menurut nama atau tugas',
    searchLabel: 'Cari ekstensi',
    collectionsLabel: 'Koleksi',
    collectionAll: 'Semua ekstensi',
    collectionAgents: 'Bekerja dengan agen',
    collectionDocsAndTasks: 'Dokumen dan tugas',
    collectionDevAndDiagnostics: 'Pengembangan dan diagnostik',
    resultsCount: {
      other: '{{count}} ekstensi',
    },
    cardActions: 'Tindakan untuk {{name}}',
    stateRevoked: 'Dicabut',
    stateNoAccess: 'Tidak ada akses',
    stateUnsupported: 'Tidak didukung di perangkat ini',
    stateNotInstalled: 'Belum terinstal',
    stateFaulty: 'Tidak berfungsi',
    stateRestartPending: 'Menunggu mulai ulang',
    stateNeedsConnection: 'Perlu koneksi',
    stateUpdateAvailable: 'Pembaruan tersedia',
    stateInstalledOff: 'Nonaktif',
    stateActive: 'Aktif',
    install: 'Instal',
    installNamed: 'Instal {{name}}',
    enable: 'Aktifkan',
    enableNamed: 'Aktifkan {{name}}',
    disable: 'Nonaktifkan',
    enabledToggle: '{{name}} aktif di profil ini',
    connect: 'Hubungkan',
    connectNamed: 'Hubungkan {{name}}',
    update: 'Perbarui',
    updateNamed: 'Perbarui {{name}}',
    restart: 'Mulai ulang Rox',
    open: 'Buka',
    openNamed: 'Buka {{name}}',
    remove: 'Hapus',
    removeNamed: 'Hapus {{name}}',
    rollback: 'Pulihkan versi sebelumnya',
    rollbackTo: 'Kembalikan ke {{version}}',
    recheck: 'Periksa lagi',
    recheckNamed: 'Periksa {{name}} lagi',
    retry: 'Coba lagi',
    cancel: 'Batal',
    close: 'Tutup',
    requestAccess: 'Minta akses ke admin',
    sectionWhat: 'Fungsinya',
    task: 'Tugas yang diselesaikan',
    example: 'Contoh',
    sectionCapabilities: 'Kemampuan dan batasan platform',
    platformsCaption: 'Tempat berjalannya',
    columnPlatform: 'Platform',
    columnSupport: 'Dukungan',
    supportFull: 'Berfungsi penuh',
    supportPartial: 'Berfungsi dengan batasan',
    supportNone: 'Tidak berfungsi',
    platformWeb: 'Web',
    platformMacos: 'macOS',
    platformWindows: 'Windows',
    platformLinux: 'Linux',
    platformIos: 'iOS',
    platformAndroid: 'Android',
    sectionPermissions: 'Izin',
    sectionSettings: 'Setelan',
    permissionsHint:
      'Izin memungkinkan ekstensi bertindak dengan hak Anda. Ekstensi tidak pernah mendapatkan hak yang tidak Anda miliki.',
    permissionReason: 'Alasan: {{reason}}',
    permissionScope: 'Cakupan: {{scope}}',
    permissionRequired: 'Wajib',
    permissionOptional: 'Opsional',
    permissionGranted: 'Diberikan',
    permissionNotGranted: 'Belum diberikan',
    permissionRevoked: 'Dicabut',
    permissionDenied: 'Ditolak',
    permissionPending: 'Menunggu persetujuan',
    permissionRevoke: 'Cabut',
    permissionRevokeNamed: 'Cabut “{{permission}}” dari {{name}}',
    noPermissions: 'Tidak memerlukan izin',
    sectionDependencies: 'Dependensi dan koneksi',
    noDependencies: 'Tidak ada dependensi atau koneksi',
    connectionRequired: '{{name}}: koneksi wajib',
    dependencyOptional: '{{name}} (opsional)',
    sectionVersions: 'Versi dan perubahan',
    versionCurrent: 'Terinstal',
    versionRevoked: 'Dicabut',
    firstRelease: 'Rilis pertama',
    publishedOn: 'Diterbitkan {{date}}',
    sectionSource: 'Sumber',
    publisher: 'Penerbit adaptasi',
    publisherVerified: 'Penerbit terverifikasi',
    origin: 'Berdasarkan',
    originCleanRoom: 'Ditulis dari deskripsi fungsional',
    originOriginal: 'Ditulis untuk Rox',
    license: 'Lisensi',
    version: 'Versi',
    contentHash: 'Hash rilis',
    signatureVerified: 'Tanda tangan terverifikasi',
    signatureUnverified:
      'Tanda tangan tidak terverifikasi. Instalasi diblokir.',
    sectionHealth: 'Status dan diagnostik',
    healthOk: 'Berfungsi',
    healthDegraded: 'Berfungsi dengan masalah',
    healthFailed: 'Tidak berfungsi',
    healthLastCheck: 'Terakhir diperiksa {{time}}',
    healthErrorCode: 'Kode kesalahan {{code}}',
    lastOperation: 'Operasi terakhir {{id}}: {{status}}',
    unsupportedBanner:
      'Ekstensi ini tidak berfungsi di perangkat ini: {{reason}}',
    unsupportedNoReason: 'Ekstensi ini tidak berfungsi di perangkat ini.',
    revokedBanner: 'Rilis ini telah dicabut: {{reason}}',
    policyBlocked: 'Organisasi Anda tidak mengizinkan ekstensi ini',
    planInstallTitle: 'Instal {{name}} di profil {{profile}}',
    planEnableTitle: 'Aktifkan {{name}} di profil {{profile}}',
    planDisableTitle: 'Nonaktifkan {{name}} di profil {{profile}}',
    planUpdateTitle: 'Perbarui {{name}} di profil {{profile}}',
    planRollbackTitle: 'Pulihkan versi sebelumnya dari {{name}}',
    planRemoveTitle: 'Hapus {{name}} dari profil {{profile}}',
    planLoading: 'Menyiapkan rencana perubahan…',
    planNewDependencies: 'Juga menginstal',
    planPermissionsAdded: 'Izin baru',
    planPermissionsRemoved: 'Izin yang tidak lagi digunakan',
    planWidens: 'Izin lebih luas. Persetujuan Anda diperlukan lagi.',
    planConsent: 'Saya mengizinkan izin ini di profil {{profile}}',
    planAffectsSessions: 'Berlaku untuk setiap sesi pada profil ini',
    planAffectsAgents: {
      other: '{{count}} agen menggunakan profil ini',
    },
    planRestartRequired: 'Rox harus dimulai ulang untuk menyelesaikan',
    planNoRestart: 'Tidak perlu mulai ulang',
    planDataKept:
      'Dokumen, sesi, dan tata letak Anda tetap ada. Data ekstensi hanya dihapus melalui tindakan terpisah.',
    planBlocked: 'Perubahan ini tidak dapat diterapkan: {{reason}}',
    confirmInstall: 'Instal',
    confirmEnable: 'Aktifkan',
    confirmDisable: 'Nonaktifkan',
    confirmUpdate: 'Perbarui',
    confirmRollback: 'Pulihkan',
    confirmRemove: 'Hapus',
    progressApplying: 'Menerapkan perubahan…',
    resultInstalled: '{{name}} telah terinstal',
    resultEnabled: '{{name}} telah aktif',
    resultDisabled:
      '{{name}} telah nonaktif. Ekstensi tidak lagi menerima peristiwa.',
    resultUpdated: '{{name}} diperbarui ke {{version}}',
    resultRolledBack: '{{name}} kembali ke versi {{version}}',
    resultRemoved:
      '{{name}} dihapus. Datanya tetap ada sampai Anda menghapusnya.',
    resultRestartPending: 'Tersimpan. Mulai ulang Rox untuk menyelesaikan.',
    resultRestored: 'Perubahan gagal. Versi {{version}} telah dipulihkan.',
    resultFailed: 'Perubahan gagal: {{reason}}',
    resultRefused: 'Perubahan ditolak: {{reason}}',
    resultCancelled: 'Perubahan dibatalkan',
    resultUnknown: 'Hasil tidak diketahui. Layanan tidak menjawab.',
    checkStatus: 'Periksa status',
    confirmRevokeTitle: 'Cabut izin ini?',
    confirmRevokeBody:
      '{{name}} langsung kehilangan akses ini. Fitur yang memerlukannya akan berhenti berfungsi.',
    revokeDone: 'Izin dicabut. Permintaan baru ditolak.',
    revokeFailed: 'Tidak dapat mencabut izin: {{reason}}',
    profileLabel: 'Profil',
    profileInUse: 'Digunakan oleh sesi Anda',
    profilePersonal: 'Pribadi',
    profileTeam: 'Tim',
    profileExtensionsCount: {
      other: '{{count}} ekstensi aktif',
    },
    profileManage: 'Kelola profil ini',
    profilesEmpty: 'Tidak ada profil',
    loading: 'Memuat ekstensi…',
    emptyBrowseTitle: 'Katalog kosong',
    emptyInstalledTitle: 'Tidak ada ekstensi di profil ini',
    emptyInstalledBody: 'Jelajahi katalog untuk menambahkannya.',
    emptyUpdatesTitle: 'Semuanya sudah mutakhir',
    emptySearchTitle: 'Tidak ada ekstensi yang cocok dengan “{{query}}”',
    loadFailed: 'Tidak dapat memuat katalog.',
    refreshFailed: 'Tidak dapat menyegarkan. Menampilkan hasil sebelumnya.',
    detailLoadFailed: 'Tidak dapat memuat ekstensi ini.',
    detailNotFound: 'Ekstensi ini tidak ada di katalog',
    error_forbidden: 'Anda tidak diizinkan mengubah profil ini',
    error_not_found: 'Tidak ditemukan',
    error_policy_denied: 'Organisasi Anda tidak mengizinkan ini',
    error_consent_missing: 'Persetujuan tidak ada atau rencana telah berubah',
    error_program_cannot_consent:
      'Hanya manusia yang dapat memberikan persetujuan',
    error_plan_stale: 'Profil telah berubah. Tinjau rencana lagi.',
    error_plan_expired: 'Rencana telah kedaluwarsa. Tinjau lagi.',
    error_release_revoked: 'Rilis ini telah dicabut',
    error_release_not_bundled: 'Versi ini tidak ada di build Rox ini',
    error_platform_unsupported: 'Tidak didukung di perangkat ini',
    error_rox_too_old: 'Memerlukan Rox yang lebih baru',
    error_has_dependents: 'Ekstensi lain bergantung padanya',
    error_no_previous_version: 'Tidak ada versi sebelumnya untuk dipulihkan',
    error_operation_in_progress:
      'Perubahan lain sedang berjalan. Coba lagi sebentar lagi.',
    error_not_installed: 'Belum terinstal di profil ini',
    error_unknown_package: 'Ekstensi tidak dikenal',
    error_activation_failed: 'Ekstensi tidak dapat dimulai',
    error_health_check_failed: 'Pemeriksaan kesehatan gagal',
    error_restore_failed: 'Versi sebelumnya tidak dapat dipulihkan',
    error_idempotency_key_reused:
      'Permintaan ini sudah digunakan untuk perubahan lain',
    error_unreachable: 'Tidak ada jawaban dari Rox',
    error_invalid_response: 'Jawaban tak terduga dari Rox',
    error_unknown: 'Terjadi kesalahan',
  },
} as const;
