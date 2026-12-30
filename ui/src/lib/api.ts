import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open, save } from '@tauri-apps/plugin-dialog';
import type {
  AiAgents,
  AiStatus,
  AppError,
  AppStateInfo,
  BackupSummary,
  DataCopy,
  Category,
  DiaryLine,
  DiaryStatus,
  Goal,
  PairedDevice,
  PairOffer,
  PairResult,
  Penalty,
  Placement,
  Quadrant,
  RoadmapItem,
  Settings,
  SettingsPatch,
  SmallTaskList,
  SmallTaskPatch,
  Note,
  NoteItem,
  NoteFolderStatus,
  NoteSaved,
  SyncLogEntry,
  SyncStatus,
  Look,
  Theme,
  ThemeDevice,
  ThemeImage,
  ThemeState,
  Task,
  TaskListResponse,
  TaskPatch,
  TimeFigures,
  Timetable,
  TimetableEvent,
  TimetableImportResponse,
  Timer,
  TimerPart,
  DayPart
} from './types';

export type TransportFn = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;

let customTransport: TransportFn | null = null;

export type UpdateStatus = {
  available: boolean;
  enabled: boolean;
  version: string;
  can_check: boolean;
  ready_version: string | null;
};
export type BackgroundSyncStatus = { available: boolean; enabled: boolean };
export type BackgroundStatus = { available: boolean; enabled: boolean; notifications_blocked: boolean };

export function setApiTransport(fn: TransportFn | null) {
  customTransport = fn;
}

async function call<T>(cmd: string, input?: Record<string, unknown>): Promise<T> {
  if (customTransport) {
    return customTransport<T>(cmd, input);
  }
  const wire = cmd.replace(/\./g, '_');
  try {
    return await invoke<T>(wire, input !== undefined ? { input } : {});
  } catch (err) {
    recordError({
      source: 'command',
      command: snakeCase(cmd),
      ...(isAppError(err) ? { code: err.code, reason: err.details.reason } : {})
    });
    throw err;
  }
}

/** `smallTask.setDone` -> `small_task.set_done`, `TypeError` -> `type_error`. */
function snakeCase(s: string): string {
  return s.replace(/([a-z0-9])([A-Z])/g, '$1_$2').toLowerCase();
}

/** Fire and forget: the error log must never delay or change what the page sees. */
function recordError(input: Record<string, unknown>) {
  invoke('errors_record', { input }).catch(() => {});
}

/** Only the script's file name and position: never the message or the full URL. */
export function scriptLocation(url: string, line: number, col: number): string | undefined {
  const file = url.split(/[?#]/)[0].split(/[\\/]/).pop();
  return file ? `${file}:${line}:${col}` : undefined;
}

/** Position of the top stack frame. The stack starts with `Name: message`, which may span lines. */
export function stackLocation(error: unknown): string | undefined {
  if (!(error instanceof Error) || !error.stack) return undefined;
  const header = String(error).split('\n').length;
  for (const line of error.stack.split('\n').slice(header)) {
    const m = line.match(/^\s+at\s.*?([^\s(]+):(\d+):(\d+)\)?\s*$/);
    if (m) return scriptLocation(m[1], Number(m[2]), Number(m[3]));
  }
  return undefined;
}

/** An app error rejection is already recorded by `call`. */
export function recordUiError(error: unknown, location?: string) {
  if (customTransport || isAppError(error)) return;
  recordError({
    source: 'ui',
    ...(error instanceof Error ? { reason: snakeCase(error.name) } : {}),
    ...(location ? { location } : {})
  });
}

export function isAppError(err: unknown): err is AppError {
  return (
    typeof err === 'object' &&
    err !== null &&
    'code' in err &&
    'message' in err &&
    'details' in err
  );
}

export function errorMessage(err: unknown): string {
  if (isAppError(err)) return err.message;
  if (err instanceof Error) return err.message;
  if (typeof err === 'string') return err;
  return 'Đã xảy ra lỗi không xác định';
}

export interface McpActivity {
  client: string;
  tool: string;
  ok: boolean;
}

export const api = {
  appState: () => call<AppStateInfo>('app.state'),
  settingsGet: () => call<Settings>('settings.get'),
  settingsUpdate: (patch: SettingsPatch) => call<Settings>('settings.update', { patch }),
  syncStatus: () => call<SyncStatus>('sync.status'),
  noteList: () => call<{ notes: NoteItem[] }>('note.list'),
  noteGet: (id: string) => call<Note>('note.get', { id }),
  noteCreate: (title: string, body: string) => call<Note>('note.create', { title, body }),
  noteSave: (id: string, title: string, body: string, version: string) =>
    call<NoteSaved>('note.save', { id, title, body, version }),
  noteSetColor: (id: string, color: string | null) => call<Note>('note.setColor', { id, color }),
  noteImageAdd: (data: string) => call<{ name: string }>('note.imageAdd', { data }),
  noteImageGet: (id: string) => call<{ mime: string; data: string }>('note.imageGet', { id }),
  noteImageSave: (id: string) => call<{ file_name: string; place: string }>('note.imageSave', { id }),
  noteImageCopy: (id: string) => call<Record<string, never>>('note.imageCopy', { id }),
  noteImagePasted: () => call<{ data: string | null }>('note.imagePasted'),
  notePin: (id: string) => call<{ added: boolean }>('note.pin', { id }),
  noteUnpin: (id: string) => call<Record<string, never>>('note.unpin', { id }),
  noteSetOnTop: (id: string, on_top: boolean) => call<Record<string, never>>('note.setOnTop', { id, on_top }),
  noteWidgetTarget: () => call<{ target: { id: string | null } | null }>('note.widgetTarget'),
  noteShowKeyboard: () => call<Record<string, never>>('note.showKeyboard'),
  noteFolder: () => call<NoteFolderStatus>('note.folder'),
  noteFolderCheck: (path: string) => call<{ files: number }>('note.folderCheck', { path }),
  noteFolderSet: (path: string | null) => call<NoteFolderStatus>('note.folderSet', { path }),
  noteFolderMissing: (ids: string[], remove: boolean) =>
    call<NoteFolderStatus>('note.folderMissing', { ids, delete: remove }),
  noteDelete: (id: string) => call<Record<string, never>>('note.delete', { id }),
  syncNow: () => call<SyncStatus>('sync.now'),
  syncLog: () => call<{ entries: SyncLogEntry[] }>('sync.log'),
  syncAllowNetwork: () => call<{ allowed: boolean }>('sync.allowNetwork'),
  deviceRename: (name: string) => call<SyncStatus>('device.rename', { name }),
  systemOpenSettings: (kind: 'exact_alarm' | 'notifications' | 'camera' | 'battery') =>
    call<Record<string, never>>('system.openSettings', { kind }),

  taskList: (done_cursor?: string) =>
    call<TaskListResponse>('task.list', done_cursor ? { done_cursor } : {}),
  taskCreate: (title: string) => call<Task>('task.create', { title }),
  taskUpdate: (id: string, patch: TaskPatch) => call<Task>('task.update', { id, patch }),
  taskMove: (id: string, quadrant: Quadrant, due_at?: number, after_id?: string | null) =>
    call<Task>('task.move', {
      id,
      quadrant,
      ...(due_at !== undefined ? { due_at } : {}),
      ...(after_id !== undefined ? { after_id } : {})
    }),
  /** Refuses the push to Deadline. No `after_id`: last in the board; null: first. */
  taskKeepInBoard: (id: string, after_id?: string | null) =>
    call<Task>('task.keepInBoard', { id, ...(after_id !== undefined ? { after_id } : {}) }),
  taskReorder: (id: string, after_id: string | null) => call<Task>('task.reorder', { id, after_id }),
  taskComplete: (id: string) => call<Task>('task.complete', { id }),
  taskRestore: (id: string, quadrant?: Exclude<Quadrant, 'inbox'>, due_at?: number) =>
    call<Task>('task.restore', {
      id,
      ...(quadrant !== undefined ? { quadrant } : {}),
      ...(due_at !== undefined ? { due_at } : {})
    }),
  taskDelete: (id: string) => call<Record<string, never>>('task.delete', { id }),
  taskOpenLink: (id: string) => call<Record<string, never>>('task.openLink', { id }),
  penaltyServe: (id: string) => call<Penalty>('penalty.serve', { id }),

  smallTaskList: () => call<SmallTaskList>('smallTask.list'),
  smallTaskCreate: (title: string) => call<SmallTaskList>('smallTask.create', { title }),
  smallTaskUpdate: (id: string, patch: SmallTaskPatch) =>
    call<SmallTaskList>('smallTask.update', { id, patch }),
  smallTaskSetDone: (id: string, done: boolean) =>
    call<SmallTaskList>('smallTask.setDone', { id, done }),
  smallTaskUndoLastTick: () => call<SmallTaskList>('smallTask.undoLastTick'),
  smallTaskReorder: (id: string, after_id: string | null) =>
    call<SmallTaskList>('smallTask.reorder', { id, after_id }),
  smallTaskDelete: (id: string) => call<SmallTaskList>('smallTask.delete', { id }),

  timerGet: () => call<Timer>('timer.get'),
  timerStart: () => call<Timer>('timer.start'),
  timerSelect: (part: TimerPart) => call<Timer>('timer.select', { part }),
  timerPause: () => call<Timer>('timer.pause'),
  timerResetPhase: () => call<Timer>('timer.resetPhase'),

  timetableImport: (source: string) =>
    call<TimetableImportResponse>('timetable.import', { source }),
  timetableCreate: (name?: string) =>
    call<Timetable>('timetable.create', name ? { name } : {}),
  timetableList: () => call<{ timetables: Timetable[] }>('timetable.list'),
  timetableGet: (id: string) =>
    call<{ timetable: Timetable; events: TimetableEvent[]; can_activate: boolean }>(
      'timetable.get',
      { id }
    ),
  timetableRename: (id: string, name: string) =>
    call<Timetable>('timetable.rename', { id, name }),
  timetableDelete: (id: string) =>
    call<Record<string, never>>('timetable.delete', { id }),
  timetableActivate: (id: string) =>
    call<{ timetable: Timetable; placements: Placement[] }>('timetable.activate', { id }),
  timetableWeek: () =>
    call<{
      timetable: Timetable;
      week_start: string;
      today: string;
      day_parts: DayPart[];
      events: TimetableEvent[];
      categories: Category[];
    }>('timetable.week'),

  eventSave: (ev: {
    id?: string;
    timetable_id: string;
    category_id: string;
    weekday: number;
    start: string;
    end: string;
    note?: string | null;
  }) => call<{ event: TimetableEvent; moved: Placement[] }>('event.save', ev),
  eventDelete: (id: string) => call<Record<string, never>>('event.delete', { id }),

  categoryList: () => call<{ categories: Category[] }>('category.list'),
  categorySave: (cat: { id?: string; name: string; color: number }) =>
    call<Category>('category.save', cat),
  categoryDelete: (id: string) => call<Record<string, never>>('category.delete', { id }),

  roadmapList: () => call<{ items: RoadmapItem[]; figures: TimeFigures }>('roadmap.list'),
  roadmapSave: (item: {
    id?: string;
    title: string;
    priority: number;
    session_minutes: number;
  }) => call<{ item: RoadmapItem; placement: Placement }>('roadmap.save', item),
  roadmapDelete: (id: string) => call<Record<string, never>>('roadmap.delete', { id }),
  roadmapPlace: (id: string) => call<Placement>('roadmap.place', { id }),

  goalTree: () => call<{ goals: Goal[] }>('goal.tree'),
  goalSave: (goal: {
    id?: string;
    level: 'year' | 'quarter' | 'week';
    parent_id: string | null;
    title: string;
  }) => call<Goal>('goal.save', goal),
  goalSetAchieved: (id: string, achieved: boolean) =>
    call<Goal>('goal.setAchieved', { id, achieved }),
  goalDelete: (id: string, confirmed_count: number) =>
    call<{ deleted: number }>('goal.delete', { id, confirmed_count }),
  goalToTask: (id: string) => call<Task>('goal.toTask', { id }),

  diaryStatus: () => call<DiaryStatus>('diary.status'),
  diarySetup: (pin: string) => call<{ recovery_code: string }>('diary.setup', { pin }),
  diaryUnlock: (pin: string) => call<{ today: string }>('diary.unlock', { pin }),
  diaryLock: () => call<Record<string, never>>('diary.lock'),
  diaryChangePin: (current_pin: string, new_pin: string) =>
    call<Record<string, never>>('diary.changePin', { current_pin, new_pin }),
  diaryNewRecoveryCode: (pin: string) =>
    call<{ recovery_code: string }>('diary.newRecoveryCode', { pin }),
  diaryRecover: (code: string, new_pin: string) =>
    call<{ today: string }>('diary.recover', { code, new_pin }),
  diaryErase: (phrase: string, new_pin: string) =>
    call<{ recovery_code: string }>('diary.erase', { phrase, new_pin }),
  diaryList: (cursor?: string) =>
    call<{ lines: DiaryLine[]; next: string | null }>(
      'diary.list',
      cursor ? { cursor } : {}
    ),
  diaryGet: (date: string) =>
    call<{ date: string; text: string; saved_at: number | null }>('diary.get', { date }),
  diarySave: (date: string, text: string) =>
    call<{ saved_at: number }>('diary.save', { date, text }),

  diaryUnify: (own_pin: string, other_pin: string) =>
    call<Record<string, never>>('diary.unify', { own_pin, other_pin }),

  pairOffer: () => call<PairOffer>('pair.offer'),
  pairStopOffer: () => call<Record<string, never>>('pair.stopOffer'),
  pairAccept: (qr: string) => call<PairResult>('pair.accept', { qr }),
  pairResolveDiary: (pairing_id: string, own_pin: string, other_pin: string) =>
    call<PairedDevice>('pair.resolveDiary', { pairing_id, own_pin, other_pin }),
  pairCancel: (pairing_id: string) =>
    call<Record<string, never>>('pair.cancel', { pairing_id }),
  pairRevoke: (device_id: string) =>
    call<Record<string, never>>('pair.revoke', { device_id }),

  updateStatus: () => call<UpdateStatus>('update.status'),
  updateSet: (enabled: boolean) => call<UpdateStatus>('update.set', { enabled }),
  updateCheck: () => call<UpdateStatus>('update.check'),
  updateInstall: () => call<void>('update.install'),

  backgroundSyncStatus: () => call<BackgroundSyncStatus>('backgroundSync.status'),
  backgroundSyncSet: (enabled: boolean) => call<BackgroundSyncStatus>('backgroundSync.set', { enabled }),

  backgroundStatus: () => call<BackgroundStatus>('background.status'),
  backgroundSet: (enabled: boolean) => call<BackgroundStatus>('background.set', { enabled }),

  aiStatus: () => call<AiStatus>('ai.status'),
  aiAgents: () => call<AiAgents>('ai.agents'),
  aiChooseAgent: (id: string | null) => call<AiStatus>('ai.chooseAgent', { id }),
  /** The key goes to the core once; callers clear their copy right after. */
  aiSave: (input: { provider: string; region?: string; model?: string; api_key: string; pin: string }) =>
    call<AiStatus>('ai.save', input),
  aiUpdate: (model: string, region?: string) =>
    call<AiStatus>('ai.update', region ? { model, region } : { model }),
  aiTest: (pin: string) => call<Record<string, never>>('ai.test', { pin }),
  aiForget: () => call<AiStatus>('ai.forget'),
  timetableImportAi: (source: string, pin: string) =>
    call<TimetableImportResponse>('timetable.importAi', { source, pin }),
  timetableImportAgent: (source: string) =>
    call<TimetableImportResponse>('timetable.importAgent', { source }),

  themeGet: (device: ThemeDevice) => call<ThemeState>('theme.get', { device }),
  themePresets: (device: ThemeDevice) => call<{ looks: Look[] }>('theme.presets', { device }),
  themeCheck: (device: ThemeDevice, theme: Theme) => call<Look>('theme.check', { device, theme }),
  themeApply: (devices: ThemeDevice[], theme: Theme) =>
    call<Record<string, never>>('theme.apply', { devices, theme }),
  themeReset: (device: ThemeDevice) => call<ThemeState>('theme.reset', { device }),
  themeRestore: (id: string) => call<Record<string, never>>('theme.restore', { id }),
  /** Without `pin` the AI chosen on this computer answers; with it, the saved API key does. */
  themeDesign: (input: { device: ThemeDevice; wish: string; images: string[]; current?: Theme; pin?: string }) =>
    call<Look>('theme.design', input),
  themeImport: (device: ThemeDevice, file: string) => call<Look>('theme.import', { device, file }),
  themeExport: (device: ThemeDevice, destination: string) =>
    call<Record<string, never>>('theme.export', { device, destination }),
  themeImages: () => call<{ images: ThemeImage[] }>('theme.images'),
  themeImageData: (id: string) => call<{ url: string }>('theme.imageData', { id }),
  themeImageAdd: (name: string, data: string) => call<ThemeImage>('theme.imageAdd', { name, data }),
  themeImageDelete: (id: string) => call<Record<string, never>>('theme.imageDelete', { id }),

  errorsExport: (destination: string) =>
    call<Record<string, never>>('errors.export', { destination }),

  backupExport: (password: string) =>
    call<{ warning: 'none' | 'no_recovery_code'; file_name: string }>('backup.export', { password }),
  backupInspect: (source: string, password: string) =>
    call<BackupSummary>('backup.inspect', { source, password }),
  backupRestore: (source: string, password: string, recovery_code?: string) =>
    call<BackupSummary>('backup.restore', {
      source,
      password,
      ...(recovery_code ? { recovery_code } : {})
    }),

  copiesOffer: () => call<DataCopy | null>('copies.offer'),
  copiesRestore: (name: string) => call<void>('copies.restore', { name }),

  onEvent: (name: string, cb: (payload: unknown) => void): Promise<UnlistenFn> => {
    if (customTransport) {
      return Promise.resolve(() => {});
    }
    return listen(name, (ev) => cb(ev.payload));
  },

  stashDroppedFile: async (file: File): Promise<string> =>
    invoke<string>('stash_dropped_file', new Uint8Array(await file.arrayBuffer()), {
      headers: { 'file-name': encodeURIComponent(file.name) }
    }),

  pickFile: (filters: { name: string; extensions: string[] }[]) =>
    open({ multiple: false, filters }),
  pickFolder: () => open({ directory: true, multiple: false }),
  pickSaveFile: (defaultPath: string, filters: { name: string; extensions: string[] }[]) =>
    save({ defaultPath, filters })
};
