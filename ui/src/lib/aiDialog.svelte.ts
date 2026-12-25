import { askConfirm } from './uiState.svelte';

/** Dialogs an outside AI (over MCP) may ask the app to open. The user finishes them. */
export type AiDialog = 'backup_export' | 'backup_restore' | 'error_report' | 'timetable_import';

export interface AiDialogRequest {
  dialog: AiDialog;
  client: string;
}

const DIALOGS: AiDialog[] = ['backup_export', 'backup_restore', 'error_report', 'timetable_import'];

export const aiDialogState = $state<{ pending: AiDialogRequest | null }>({ pending: null });

/** Reads the `ai_dialog_request` event payload; anything unexpected is dropped. */
export function parseAiDialogRequest(payload: unknown): AiDialogRequest | null {
  const p = payload as { dialog?: unknown; client?: unknown } | null;
  if (!p || typeof p.dialog !== 'string' || !DIALOGS.includes(p.dialog as AiDialog)) return null;
  const client = typeof p.client === 'string' && p.client.trim() ? p.client.trim().slice(0, 64) : 'AI';
  return { dialog: p.dialog as AiDialog, client };
}

/** Hands the pending request to the page that owns one of `dialogs`. */
export function takeAiDialog(dialogs: AiDialog[]): AiDialogRequest | null {
  const p = aiDialogState.pending;
  if (!p || !dialogs.includes(p.dialog)) return null;
  aiDialogState.pending = null;
  return p;
}

const ASKS: Record<AiDialog, { title: string; body: string; confirmLabel: string }> = {
  backup_export: {
    title: 'Lưu bản dự phòng?',
    body: 'nhờ bạn lưu bản dự phòng ra file. Bạn tự đặt mật khẩu, app lưu vào thư mục Downloads; AI không thấy mật khẩu, file hay kết quả.',
    confirmLabel: 'Tiếp tục'
  },
  backup_restore: {
    title: 'Khôi phục từ bản dự phòng?',
    body: 'nhờ bạn khôi phục dữ liệu từ một bản dự phòng (gộp vào dữ liệu đang có). Bạn tự chọn file và nhập mật khẩu; AI không thấy chúng.',
    confirmLabel: 'Chọn file…'
  },
  error_report: {
    title: 'Xuất báo cáo lỗi?',
    body: 'nhờ bạn lưu báo cáo lỗi ra file. Báo cáo chỉ có phiên bản, giờ và mã lỗi; bạn tự chọn nơi lưu và AI không đọc được nó.',
    confirmLabel: 'Chọn nơi lưu…'
  },
  timetable_import: {
    title: 'Nhập thời khóa biểu từ file?',
    body: 'nhờ bạn chọn file lịch (.xlsx, .csv, .ics, .pdf) để nhập thành thời khóa biểu mới. Bạn sẽ rà soát trước khi dùng.',
    confirmLabel: 'Chọn file…'
  }
};

/** Asks the user first, so a window never opens only because an AI said so. */
export function confirmAiDialog(req: AiDialogRequest, onConfirm: () => Promise<void> | void) {
  const ask = ASKS[req.dialog];
  askConfirm({
    title: ask.title,
    body: `🤖 ${req.client} ${ask.body}`,
    confirmLabel: ask.confirmLabel,
    danger: false,
    onConfirm
  });
}
