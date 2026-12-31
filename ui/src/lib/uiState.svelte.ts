import { errorMessage } from './api';

export type ToastAction = { label: string; run: () => void };

export const toastState = $state<{ visible: boolean; message: string; action: ToastAction | null }>({
  visible: false,
  message: '',
  action: null
});

let timer: ReturnType<typeof setTimeout> | undefined;

export function showToast(msg: string, ms = 2600, action: ToastAction | null = null) {
  toastState.message = msg;
  toastState.action = action;
  toastState.visible = true;
  clearTimeout(timer);
  timer = setTimeout(() => {
    toastState.visible = false;
  }, ms);
}

/** Runs a step of the UI and shows its error, if any, as a toast. */
export async function orToast(run: () => Promise<unknown>): Promise<void> {
  try {
    await run();
  } catch (e) {
    showToast(errorMessage(e));
  }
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
  Object.assign(confirmState, { confirmLabel: 'Xóa', danger: true, onCancel: null, ...opts, open: true });
}

export function closeConfirm() {
  confirmState.open = false;
  confirmState.onConfirm = null;
  confirmState.onCancel = null;
}
