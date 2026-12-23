import { describe, expect, it } from 'vitest';
import { aiLinkedText, aiToolLabel, aiToolToasts } from '../lib/aiTools';

describe('AI app messages', () => {
  it('words every change and keeps dialog requests out of the toast', () => {
    expect(aiToolLabel('delete_goal')).toBe('đã xóa mục tiêu');
    expect(aiToolLabel('something_new')).toBe('đã dùng something_new');
    expect(aiToolToasts('add_task')).toBe(true);
    expect(aiToolToasts('ask_user_to_save_backup')).toBe(false);
  });

  it('names every connected app in one message', () => {
    expect(aiLinkedText({ linked: ['Cursor'], restart: [] })).toBe('🤖 Đã tự kết nối với Cursor.');
    expect(aiLinkedText({ linked: ['Claude Desktop', 'Gemini CLI', 'Antigravity'], restart: ['Claude Desktop', 'Antigravity'] })).toBe(
      '🤖 Đã tự kết nối với Claude Desktop, Gemini CLI, Antigravity. Hãy tắt hẳn rồi mở lại Claude Desktop, Antigravity để dùng.'
    );
  });
});
