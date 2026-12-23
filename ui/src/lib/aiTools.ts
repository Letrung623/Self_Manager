/** What an AI change was, in words for the toast. Reads are never shown. */
const LABELS: Record<string, string> = {
  add_task: 'đã thêm một việc',
  update_task: 'đã sửa một việc',
  move_task: 'đã chuyển ô một việc',
  complete_task: 'đã đánh dấu xong một việc',
  restore_task: 'đã hoàn lại một việc',
  delete_task: 'đã xóa một việc',
  serve_penalty: 'đã ghi nhận một hình phạt',
  add_small_task: 'đã thêm một việc nhỏ',
  update_small_task: 'đã sửa một việc nhỏ',
  set_small_task_done: 'đã tick một việc nhỏ',
  undo_last_tick: 'đã hoàn tác lần tick gần nhất',
  reorder_small_task: 'đã đổi thứ tự việc nhỏ',
  delete_small_task: 'đã xóa một việc nhỏ',
  start_timer: 'đã chạy Pomodoro',
  select_timer_part: 'đã đổi phần Pomodoro',
  pause_timer: 'đã tạm dừng Pomodoro',
  reset_timer_phase: 'đã quay lại đầu phiên Pomodoro',
  create_timetable: 'đã tạo một thời khóa biểu',
  rename_timetable: 'đã đổi tên thời khóa biểu',
  activate_timetable: 'đã kích hoạt một thời khóa biểu',
  delete_timetable: 'đã xóa một thời khóa biểu',
  save_event: 'đã sửa thời khóa biểu',
  delete_event: 'đã xóa một sự kiện',
  save_category: 'đã sửa đầu việc',
  delete_category: 'đã xóa một đầu việc',
  save_roadmap_item: 'đã sửa lộ trình',
  place_roadmap_item: 'đã xếp lịch lộ trình',
  delete_roadmap_item: 'đã xóa một mục lộ trình',
  save_goal: 'đã sửa mục tiêu',
  set_goal_achieved: 'đã đổi trạng thái mục tiêu',
  goal_to_task: 'đã tạo việc từ mục tiêu',
  delete_goal: 'đã xóa mục tiêu',
  update_settings: 'đã đổi cài đặt',
  ask_user_to_save_backup: 'nhờ lưu bản dự phòng',
  ask_user_to_restore_backup: 'nhờ khôi phục bản dự phòng',
  ask_user_to_save_error_report: 'nhờ xuất báo cáo lỗi',
  ask_user_to_import_timetable_file: 'nhờ nhập thời khóa biểu từ file'
};

/** Told once per AI app, when Self Manager connected it by itself. */
export function aiLinkedText({ linked, restart }: { linked: string[]; restart: string[] }): string {
  const again = restart.length ? ` Hãy tắt hẳn rồi mở lại ${restart.join(', ')} để dùng.` : '';
  return `🤖 Đã tự kết nối với ${linked.join(', ')}.${again}`;
}

export function aiToolLabel(tool: string): string {
  return LABELS[tool] ?? `đã dùng ${tool}`;
}

/** Dialog requests already ask the user in a window, so they get no toast of their own. */
export function aiToolToasts(tool: string): boolean {
  return !tool.startsWith('ask_user_to_');
}
