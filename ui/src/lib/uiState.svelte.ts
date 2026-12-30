export type ToastAction = { label: string; run: () => void };

/** Only the phone layout shows the action. */
export const toastState = $state<{ visible: boolean; message: string; action: ToastAction | null }>({
  visible: false,
  message: '',
  action: null
});

let timer: ReturnType<typeof setTimeout> | null = null;

export function showToast(msg: string, ms = 2600, action: ToastAction | null = null) {
  toastState.message = msg;
  toastState.action = action;
  toastState.visible = true;
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => {
    toastState.visible = false;
  }, ms);
}

export function runToastAction() {
  const { action } = toastState;
  toastState.visible = false;
  toastState.action = null;
  action?.run();
}

export const confirmState = $state<{
  open: boolean;
  title: string;
  body: string;
  confirmLabel: string;
  danger: boolean;
  onConfirm: (() => Promise<void> | void) | null;
  onCancel: (() => Promise<void> | void) | null;
}>({
  open: false,
  title: '',
  body: '',
  confirmLabel: 'Xóa',
  danger: true,
  onConfirm: null,
  onCancel: null
});

export function askConfirm(opts: {
  title: string;
  body: string;
  confirmLabel?: string;
  danger?: boolean;
  onConfirm: () => Promise<void> | void;
  onCancel?: () => Promise<void> | void;
}) {
  confirmState.title = opts.title;
  confirmState.body = opts.body;
  confirmState.confirmLabel = opts.confirmLabel ?? 'Xóa';
  confirmState.danger = opts.danger ?? true;
  confirmState.onConfirm = opts.onConfirm;
  confirmState.onCancel = opts.onCancel ?? null;
  confirmState.open = true;
}

export function closeConfirm() {
  confirmState.open = false;
  confirmState.onConfirm = null;
  confirmState.onCancel = null;
}
