import { getCurrentWindow } from '@tauri-apps/api/window';

export type FloatingNote = { id: string; onTop: boolean };

export function floatingNote(search: string): FloatingNote | null {
  const params = new URLSearchParams(search);
  const id = params.get('note');
  return id ? { id, onTop: params.get('top') === '1' } : null;
}

export async function setWindowTitle(title: string) {
  await getCurrentWindow().setTitle(title);
}
