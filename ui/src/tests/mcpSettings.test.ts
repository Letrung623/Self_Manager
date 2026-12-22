import { cleanup, fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import McpSettings from '../components/McpSettings.svelte';
import { setApiTransport, type McpStatus } from '../lib/api';
import { aiToolLabel, aiToolToasts } from '../lib/aiTools';
import { closeConfirm, confirmState } from '../lib/uiState.svelte';
import { fakeCore } from './fakeCore';

const byId = (id: string) => document.querySelector<HTMLElement>(`[data-id="${id}"]`);

afterEach(() => {
  cleanup();
  closeConfirm();
  setApiTransport(null);
});

const status = (over: Partial<McpStatus> = {}): McpStatus => ({
  available: true,
  enabled: true,
  running: true,
  apps: [
    { app: 'claude_desktop', label: 'Claude Desktop', installed: false, connected: false, config_file: 'C:/Users/x/AppData/Roaming/Claude/claude_desktop_config.json' },
    { app: 'claude_code', label: 'Claude Code', installed: true, connected: false, config_file: 'C:/Users/x/.claude.json' },
    { app: 'cursor', label: 'Cursor', installed: true, connected: true, config_file: 'C:/Users/x/.cursor/mcp.json' }
  ],
  activity: [{ at: Date.now(), client: 'Claude Desktop', tool: 'add_task', ok: true }],
  ...over
});

describe('MCP settings', () => {
  it('shows nothing where MCP does not exist', async () => {
    fakeCore({ 'mcp.status': () => ({ available: false }) });
    render(McpSettings);
    await new Promise((r) => setTimeout(r, 10));
    expect(byId('cd-mcp')).toBeNull();
  });

  it('shows the switch, the apps and recent activity', async () => {
    fakeCore({ 'mcp.status': () => status() });
    render(McpSettings);
    await waitFor(() => expect(byId('cd-mcp')).toBeTruthy());
    expect((byId('cd-cong-tac-mcp') as HTMLInputElement).checked).toBe(true);
    expect(byId('cd-mcp-app-cursor')!.textContent).toContain('Đã kết nối');
    expect(byId('cd-mcp-app-claude_desktop')!.textContent).toContain('Chưa thấy trên máy');
    expect((byId('cd-mcp-ket-noi-claude_desktop') as HTMLButtonElement).disabled).toBe(true);
    expect(byId('cd-mcp-ket-noi-cursor')!.textContent).toBe('Ngắt kết nối');
    expect(byId('cd-mcp-hoat-dong')!.textContent).toContain('Claude Desktop đã thêm một việc');
  });

  it('turns MCP off', async () => {
    const core = fakeCore({ 'mcp.status': () => status(), 'mcp.setEnabled': () => status({ enabled: false, running: false }) });
    render(McpSettings);
    await waitFor(() => expect(byId('cd-cong-tac-mcp')).toBeTruthy());
    await fireEvent.click(byId('cd-cong-tac-mcp')!);
    await waitFor(() => expect(core.inputsOf('mcp.setEnabled')).toEqual([{ enabled: false }]));
    await waitFor(() => expect((byId('cd-mcp-khoa-moi') as HTMLButtonElement).disabled).toBe(true));
  });

  it('connects only after the user agrees, naming the file', async () => {
    const core = fakeCore({
      'mcp.status': () => status(),
      'mcp.connect': () => ({ changed: { app: 'claude_code', backup: 'C:/Users/x/.claude.json.self-manager-backup', restart: false }, status: status() })
    });
    render(McpSettings);
    await waitFor(() => expect(byId('cd-mcp-ket-noi-claude_code')).toBeTruthy());
    await fireEvent.click(byId('cd-mcp-ket-noi-claude_code')!);
    expect(core.inputsOf('mcp.connect')).toEqual([]);
    expect(confirmState.body).toContain('C:/Users/x/.claude.json');
    expect(confirmState.body).toContain('sao lưu');
    await confirmState.onConfirm!();
    expect(core.inputsOf('mcp.connect')).toEqual([{ app: 'claude_code', connect: true }]);
  });

  it('asks before a new key', async () => {
    const core = fakeCore({ 'mcp.status': () => status(), 'mcp.newKey': () => status() });
    render(McpSettings);
    await waitFor(() => expect(byId('cd-mcp-khoa-moi')).toBeTruthy());
    await fireEvent.click(byId('cd-mcp-khoa-moi')!);
    expect(core.inputsOf('mcp.newKey')).toEqual([]);
    await confirmState.onConfirm!();
    expect(core.inputsOf('mcp.newKey')).toEqual([{}]);
  });

  it('words every change and keeps dialog requests out of the toast', () => {
    expect(aiToolLabel('delete_goal')).toBe('đã xóa mục tiêu');
    expect(aiToolLabel('something_new')).toBe('đã dùng something_new');
    expect(aiToolToasts('add_task')).toBe(true);
    expect(aiToolToasts('ask_user_to_save_backup')).toBe(false);
  });
});
