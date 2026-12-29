export type ErrorCode =
  | 'VALIDATION'
  | 'NOT_FOUND'
  | 'CONFLICT'
  | 'LOCKED'
  | 'AUTH_FAILED'
  | 'RATE_LIMITED'
  | 'UNSUPPORTED'
  | 'IO'
  | 'NETWORK'
  | 'VERSION';

export interface AppError {
  code: ErrorCode;
  message: string;
  details: {
    reason: string;
    field?: string;
    conflict_ids?: string[];
    retry_after_s?: number;
    count?: number;
  };
}

export type Quadrant = 'inbox' | 'deadline' | 'important' | 'minor' | 'delegated';

export interface Task {
  id: string;
  title: string;
  quadrant: Quadrant;
  due_at: number | null;
  link: string | null;
  note: string | null;
  reward: string | null;
  penalty: string | null;
  delegate_name: string | null;
  auto_pushed_from: 'important' | 'minor' | null;
  overdue: boolean;
  completed_at: number | null;
  completed_from: 'deadline' | 'important' | 'minor' | 'delegated' | null;
  source_goal_id: string | null;
  created_at: number;
}

export interface TaskPatch {
  title?: string;
  due_at?: number | null;
  link?: string | null;
  note?: string | null;
  reward?: string | null;
  penalty?: string | null;
  delegate_name?: string | null;
}

export interface Penalty {
  id: string;
  kind: 'task_default' | 'task_own' | 'pomodoro_default' | 'small_task_own';
  source_id: string | null;
  source_title: string;
  text: string;
  due_at: number | null;
  for_date: string | null;
  state: 'pending' | 'served' | 'voided';
  created_at: number;
}

export interface TaskListResponse {
  inbox: Task[];
  deadline: Task[];
  important: Task[];
  minor: Task[];
  delegated: Task[];
  done: Task[];
  done_count: number;
  done_next: string | null;
  pending_penalties: Penalty[];
}

export interface SmallTask {
  id: string;
  title: string;
  repeats_daily: boolean;
  done: boolean;
  reward: string | null;
  penalty: string | null;
}

export interface SmallTaskPatch {
  title?: string;
  repeats_daily?: boolean;
  reward?: string | null;
  penalty?: string | null;
}

export interface SmallTaskList {
  date: string;
  items: SmallTask[];
  total: number;
  done: number;
  current_id: string | null;
  can_undo: boolean;
  reward_text: string | null;
}

export type TimerPart = 'prep' | 'focus';

export interface Timer {
  status: 'idle' | 'running' | 'paused' | 'waiting';
  phase: 'prep' | 'work' | 'rest' | null;
  mode: 'continuous' | 'stepwise';
  cycle: number;
  phase_total_ms: number;
  remaining_ms: number;
  phase_ends_at: number | null;
  sessions_today: number;
  focus_minutes_today: number;
  alarm_ready: boolean;
}

export interface Timetable {
  id: string;
  name: string;
  created_at: number;
  event_count: number;
  is_active: boolean;
}

export interface Category {
  id: string;
  name: string;
  color: number;
  in_use: boolean;
}

export type EventIssue = 'incomplete' | 'outside_day_part' | 'overlap' | 'too_short';

export interface TimetableEvent {
  id: string;
  timetable_id: string;
  category_id: string | null;
  weekday: number | null;
  start: string | null;
  end: string | null;
  note: string | null;
  source: 'manual' | 'import' | 'roadmap';
  roadmap_item_id: string | null;
  needs_review: boolean;
  issues: EventIssue[];
}

export interface SkippedRow {
  row: number;
  text: string;
  reason: 'unreadable' | 'no_time' | 'duplicate';
}

export interface TimetableImportResponse {
  timetable: Timetable;
  events: TimetableEvent[];
  skipped: SkippedRow[];
}

export interface DayPart {
  key: 'morning' | 'afternoon' | 'evening' | 'night';
  start: string;
  end: string;
  enabled: boolean;
  has_events: boolean;
}

export interface Slot {
  event_id: string;
  weekday: number;
  start: string;
  end: string;
}

export interface Placement {
  roadmap_item_id: string;
  title: string;
  placed: Slot[];
  missing: number;
}

export interface RoadmapItem {
  id: string;
  title: string;
  priority: number;
  session_minutes: number;
  category_id: string;
  slots: Slot[];
  missing: number;
}

export interface TimeFigures {
  total_min: number;
  fixed_min: number;
  roadmap_min: number;
  free_min: number;
}

export interface Goal {
  id: string;
  parent_id: string | null;
  level: 'year' | 'quarter' | 'week';
  title: string;
  achieved: boolean;
  week_total: number;
  week_achieved: number;
  progress_percent: number | null;
}

export interface DiaryStatus {
  state: 'none' | 'locked' | 'unlocked' | 'needs_recovery' | 'needs_unify';
  has_recovery_code: boolean;
  retry_after_s: number;
}

export interface DiaryLine {
  date: string;
  first_line: string;
}

export interface Settings {
  owner_name: string | null;
  default_reward_pomodoro: string | null;
  default_penalty_overdue: string | null;
  default_penalty_pomodoro: string | null;
  night_enabled: boolean;
  prep_minutes: number;
  work_minutes: number;
  rest_minutes: number;
  timer_mode: 'continuous' | 'stepwise';
  first_launch_done: boolean;
  remind_events: boolean;
  remind_events_minutes: number;
  remind_deadlines: boolean;
}

export interface SettingsPatch {
  owner_name?: string | null;
  default_reward_pomodoro?: string | null;
  default_penalty_overdue?: string | null;
  default_penalty_pomodoro?: string | null;
  night_enabled?: boolean;
  prep_minutes?: number;
  work_minutes?: number;
  rest_minutes?: number;
  timer_mode?: 'continuous' | 'stepwise';
  first_launch_done?: boolean;
  remind_events?: boolean;
  remind_events_minutes?: number;
  remind_deadlines?: boolean;
}

export interface SyncStatus {
  state: 'unpaired' | 'synced' | 'syncing' | 'disconnected';
  this_device_name: string;
  devices: {
    id: string;
    name: string;
    type: 'phone' | 'computer';
    connected: boolean;
    last_synced_at: number | null;
  }[];
  problem: 'none' | 'no_network' | 'peer_unreachable' | 'version_mismatch' | 'clock_skew' | 'permission_needed' | 'not_paired' | 'bad_data';
  problem_device_id: string | null;
}

export interface NoteItem {
  id: string;
  title: string;
  snippet: string;
  updated_at: number;
  color: string | null;
}

export interface Note {
  id: string;
  title: string;
  body: string;
  version: string;
  updated_at: number;
  color: string | null;
}

export interface NoteFolderStatus {
  path: string | null;
  problem: 'unavailable' | 'write_failed' | null;
  skipped: string[];
  missing: { id: string; title: string }[];
}

export interface NoteSaved {
  note: Note;
  kept_other_copy: boolean;
}

export interface SyncLogEntry {
  first_at: number;
  last_at: number;
  count: number;
  device_name: string;
  kind: 'connected' | 'received' | 'disconnected' | 'problem';
  reason: string | null;
}

export type PairedDevice = SyncStatus['devices'][number];

export interface PairOffer {
  qr_svg: string;
  expires_at: number;
}

export interface PairResult {
  pairing_id: string;
  state: 'paired' | 'diary_pins_required';
  device: PairedDevice;
}

export interface BackupSummary {
  created_at: number;
  device_name: string;
  tasks: number;
  timetables: number;
  goals: number;
  notes: number;
  diary_pages: number;
  needs_recovery_code: boolean;
}

export interface AppStateInfo {
  today: string;
  weekday: number;
  iso_week: number;
  platform: 'windows' | 'android';
}

export type AiProvider = 'claude' | 'openai' | 'gemini' | 'deepseek' | 'glm' | 'qwen' | 'groq';

export interface AiRegion {
  id: string;
  label: string;
}

export interface AiProviderInfo {
  id: AiProvider;
  label: string;
  default_model: string;
  regions: AiRegion[];
}

export interface AiStatus {
  configured: boolean;
  provider: AiProvider | null;
  region: string | null;
  model: string | null;
  key_hint: string | null;
  usable_here: boolean;
  retry_after_s: number;
  tries_left: number;
  providers: AiProviderInfo[];
  agents_here: boolean;
  agent: string | null;
  agent_name: string | null;
}

export interface AiAgent {
  id: string;
  name: string;
  installed: boolean;
  usable: boolean;
  note: string | null;
}

export interface AiAgents {
  supported_here: boolean;
  agents: AiAgent[];
  chosen: string | null;
}

export type ThemeDevice = 'laptop' | 'phone';
export type ThemeSlot = 'top_left' | 'top_right' | 'header' | 'bottom_right' | 'empty_state';
export type ThemeArea =
  | 'actually-output'
  | 'pomodoro'
  | 'timetable'
  | 'roadmap'
  | 'goals'
  | 'diary'
  | 'notes'
  | 'settings'
  | 'more';

export interface ThemeDecoration {
  slot: ThemeSlot;
  image: string | null;
  sticker: string | null;
  size: number;
  opacity: number;
}

export interface Theme {
  meta: { name: string; device: ThemeDevice; schema: number };
  colors: {
    background: string;
    surface: string;
    primary: string;
    accent: string;
    text: string;
    text_muted: string;
    danger: string;
    success: string;
  };
  background: {
    kind: 'color' | 'gradient' | 'image';
    gradient_to: string;
    image: string | null;
    overlay: number;
    pattern: string;
  };
  typography: { font: string; base_size: number; heading_weight: number };
  shape: {
    radius: number;
    border_width: number;
    border_style: 'solid' | 'dashed' | 'dotted';
    shadow: 'none' | 'soft' | 'glow';
  };
  icons: { set: 'classic' | 'lucide'; areas: Partial<Record<ThemeArea, string>> };
  decorations: ThemeDecoration[];
  effects: { sparkle: boolean; cursor_blink: boolean; level: 'none' | 'subtle' | 'lively' };
}

export interface Look {
  theme: Theme;
  tokens: Record<string, string>;
}

export interface ThemeState {
  look: Look | null;
  versions: { id: string; created_at: number; name: string }[];
}

export interface ThemeImage {
  id: string;
  name: string;
  width: number;
  height: number;
}

export interface DataCopy {
  name: string;
  saved_at: number;
  tasks: number;
  events: number;
  diary_pages: number;
  notes?: number;
}
