<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { formatDdMmYyyy, weekdayLabel, WEEKDAY_NAMES } from '../lib/format';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type {
    AiStatus,
    Category,
    DayPart,
    SkippedRow,
    Timetable,
    TimetableEvent
  } from '../lib/types';

  type SubScreen = 'import' | 'edit' | 'view';

  let {
    onNavigateSettings
  }: {
    onNavigateSettings?: () => void;
  } = $props();

  let screen = $state<SubScreen>('import');
  let activeTimetable = $state<Timetable | null>(null);
  let editTimetable = $state<Timetable | null>(null);
  let editEvents = $state<TimetableEvent[]>([]);
  let canActivate = $state(false);
  let skippedRows = $state<SkippedRow[]>([]);

  let categories = $state<Category[]>([]);
  let timetables = $state<Timetable[]>([]);

  // Week view state (S-05)
  let weekStart = $state('');
  let todayStr = $state('');
  let weekDayParts = $state<DayPart[]>([]);
  let weekEvents = $state<TimetableEvent[]>([]);
  let weekCategories = $state<Category[]>([]);

  // Category creation on S-04
  let newCatName = $state('');
  let newCatColor = $state(4);

  // Dialog o-su-kien
  let evDialogOpen = $state(false);
  let evEditId = $state<string | null>(null);
  let evCatId = $state('');
  let evWeekday = $state(1);
  let evStart = $state('07:00');
  let evEnd = $state('09:30');
  let evNote = $state('');
  let evError = $state('');

  // Dialog o-danh-muc
  let catDialogOpen = $state(false);
  let catEdit = $state<Category | null>(null);
  let catEditName = $state('');
  let catEditColor = $state(1);
  let catError = $state('');

  // Dialog S-13: Các lịch đã tạo
  let listModalOpen = $state(false);
  let renameTargetId = $state<string | null>(null);
  let renameText = $state('');

  let importing = $state(false);
  let firstLoad = true;

  // File import is desktop only; on a phone the AI reads pictures instead.
  let onPhone = $state(false);
  let ai = $state<AiStatus | null>(null);
  let keyReady = $derived(!!ai?.configured && !!ai?.usable_here);
  // An AI program installed on this laptop, chosen in Settings, needs no PIN and wins over the key.
  let agentReady = $derived(!!ai?.agents_here && !!ai?.agent);
  let aiReady = $derived(keyReady || agentReady);

  // Dialog o-pin-ai: the AI PIN is asked at every picture import.
  let aiPinOpen = $state(false);
  let aiPin = $state('');
  let aiPinErr = $state('');
  let aiSource = '';

  async function loadAiState() {
    try {
      const [info, status] = await Promise.all([api.appState(), api.aiStatus()]);
      onPhone = info.platform === 'android';
      ai = status;
    } catch {
      ai = null;
    }
  }

  export async function reload(forceScreen?: SubScreen) {
    try {
      const [ttRes, catRes] = await Promise.all([
        api.timetableList(),
        api.categoryList()
      ]);
      timetables = ttRes.timetables;
      categories = catRes.categories;
      activeTimetable = timetables.find((t) => t.is_active) ?? null;

      if (forceScreen) screen = forceScreen;
      else if (firstLoad) screen = 'view';
      firstLoad = false;
      if (screen === 'edit' && !timetables.some((t) => t.id === editTimetable?.id)) screen = 'view';
      if (screen === 'view' && !activeTimetable) screen = 'import';

      if (screen === 'edit') await loadEditTimetable(editTimetable!.id);
      else if (screen === 'view') await loadWeekView();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function loadWeekView() {
    const w = await api.timetableWeek();
    activeTimetable = w.timetable;
    weekStart = w.week_start;
    todayStr = w.today;
    weekDayParts = w.day_parts;
    weekEvents = w.events;
    weekCategories = w.categories;
  }

  async function loadEditTimetable(id: string) {
    const res = await api.timetableGet(id);
    editTimetable = res.timetable;
    editEvents = res.events;
    canActivate = res.can_activate;
    const catRes = await api.categoryList();
    categories = catRes.categories;
    const ttRes = await api.timetableList();
    timetables = ttRes.timetables;
    activeTimetable = timetables.find((t) => t.is_active) ?? null;
  }

  onMount(() => {
    reload();
    loadAiState();
    let unlisten: (() => void) | null = null;
    let unlistenDay: (() => void) | null = null;
    api.onEvent('data_changed', () => reload()).then((u) => (unlisten = u));
    api.onEvent('day_changed', () => reload()).then((u) => (unlistenDay = u));
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        evDialogOpen = false;
        catDialogOpen = false;
        listModalOpen = false;
      }
    };
    window.addEventListener('keydown', onKey);
    return () => {
      unlisten?.();
      unlistenDay?.();
      window.removeEventListener('keydown', onKey);
    };
  });

  async function pickAndImport() {
    try {
      const selected = await api.pickFile([
        { name: 'Thời khóa biểu', extensions: ['xlsx', 'csv', 'ics', 'pdf'] }
      ]);
      if (!selected || typeof selected !== 'string') return;
      await runImport(selected);
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function droppedPath(e: DragEvent): Promise<string | null> {
    e.preventDefault();
    const file = e.dataTransfer?.files[0];
    if (!file || importing) return null;
    if (file.size > 20 * 1024 * 1024) {
      showToast('File lớn hơn 20 MB, app không đọc được');
      return null;
    }
    return api.stashDroppedFile(file);
  }

  async function importDropped(e: DragEvent) {
    try {
      const path = await droppedPath(e);
      if (path) await runImport(path);
    } catch (err) {
      showToast(errorMessage(err));
    }
  }

  async function pickImageForAi() {
    if (!aiReady) return;
    try {
      const selected = await api.pickFile([{ name: 'Ảnh chụp TKB', extensions: ['png', 'jpg', 'jpeg'] }]);
      if (!selected || typeof selected !== 'string') return;
      readImage(selected);
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function imageDropped(e: DragEvent) {
    if (!aiReady) {
      e.preventDefault();
      return;
    }
    try {
      const path = await droppedPath(e);
      if (path) readImage(path);
    } catch (err) {
      showToast(errorMessage(err));
    }
  }

  async function readImage(path: string) {
    if (agentReady) {
      const ok = await runImport(path, undefined, true);
      if (!ok) loadAiState();
    } else {
      askAiPin(path);
    }
  }

  function askAiPin(path: string) {
    aiSource = path;
    aiPin = '';
    aiPinErr = '';
    aiPinOpen = true;
  }

  async function submitAiPin() {
    const pin = aiPin;
    aiPin = '';
    if (!/^\d{6}$/.test(pin)) {
      aiPinErr = 'Mã PIN AI gồm 6 chữ số';
      return;
    }
    aiPinOpen = false;
    const ok = await runImport(aiSource, pin);
    if (!ok) loadAiState();
  }

  /** A file is read on this device; a picture by the chosen installed AI, or with the key and its PIN. */
  async function runImport(path: string, aiPinValue?: string, useAgent = false): Promise<boolean> {
    importing = true;
    try {
      const res = useAgent
        ? await api.timetableImportAgent(path)
        : aiPinValue
          ? await api.timetableImportAi(path, aiPinValue)
          : await api.timetableImport(path);
      skippedRows = res.skipped;
      await loadEditTimetable(res.timetable.id);
      screen = 'edit';
      if (res.skipped.length > 0) {
        showToast(`Đã nhập ${res.events.length} buổi, bỏ qua ${res.skipped.length} dòng chưa rõ`);
      } else {
        showToast(`Đã nhập ${res.events.length} buổi, hãy rà soát trước khi xong`);
      }
      return true;
    } catch (e) {
      showToast(errorMessage(e));
      return false;
    } finally {
      importing = false;
    }
  }

  async function startManualTimetable() {
    try {
      const tt = await api.timetableCreate();
      skippedRows = [];
      await loadEditTimetable(tt.id);
      screen = 'edit';
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function finishAndActivate() {
    if (!editTimetable) return;
    try {
      const res = await api.timetableActivate(editTimetable.id);
      const placedCount = res.placements.reduce((s, p) => s + p.placed.length, 0);
      const missingCount = res.placements.reduce((s, p) => s + p.missing, 0);
      if (missingCount > 0) {
        showToast(`Đã kích hoạt lịch · Lộ trình xếp ${placedCount} buổi, thiếu ${missingCount} buổi`);
      } else {
        showToast('Đã lưu và áp dụng thời khóa biểu');
      }
      await loadWeekView();
      screen = 'view';
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function openNewEvent() {
    if (!editTimetable) return;
    if (categories.length === 0) {
      showToast('Hãy thêm ít nhất một đầu việc ở cột bên phải trước');
      return;
    }
    evEditId = null;
    evCatId = categories[0].id;
    evWeekday = 1;
    evStart = '07:00';
    evEnd = '09:30';
    evNote = '';
    evError = '';
    evDialogOpen = true;
  }

  function openEditEvent(ev: TimetableEvent) {
    evEditId = ev.id;
    evCatId = ev.category_id ?? categories[0]?.id ?? '';
    evWeekday = ev.weekday ?? 1;
    evStart = ev.start ?? '07:00';
    evEnd = ev.end ?? '09:30';
    evNote = ev.note ?? '';
    evError = '';
    evDialogOpen = true;
  }

  async function saveEvent() {
    if (!editTimetable) return;
    if (!evCatId) {
      evError = 'Hãy chọn đầu việc';
      return;
    }
    try {
      const res = await api.eventSave({
        ...(evEditId ? { id: evEditId } : {}),
        timetable_id: editTimetable.id,
        category_id: evCatId,
        weekday: Number(evWeekday),
        start: evStart,
        end: evEnd,
        note: evNote || null
      });
      evDialogOpen = false;
      if (res.moved.length > 0) {
        const msg = res.moved
          .map((m) =>
            m.placed.length > 0
              ? `${m.title} → ${m.placed.map((s) => `${weekdayLabel(s.weekday)} ${s.start}–${s.end}`).join(', ')}`
              : `${m.title} thiếu ${m.missing} buổi`
          )
          .join('; ');
        showToast(`Đã dời lịch Lộ trình: ${msg}`, 4000);
      }
      await loadEditTimetable(editTimetable.id);
    } catch (e) {
      evError = errorMessage(e);
    }
  }

  function confirmDeleteEvent(ev: TimetableEvent) {
    if (!editTimetable) return;
    const cat = categories.find((c) => c.id === ev.category_id);
    askConfirm({
      title: 'Xóa sự kiện',
      body: `Xóa sự kiện “${cat?.name ?? 'Sự kiện'}” (${weekdayLabel(ev.weekday)} ${ev.start ?? ''}–${ev.end ?? ''})?`,
      onConfirm: async () => {
        await api.eventDelete(ev.id);
        showToast('Đã xóa sự kiện');
        await loadEditTimetable(editTimetable!.id);
      }
    });
  }

  async function addCategory() {
    const trimmed = newCatName.trim();
    if (!trimmed) return;
    try {
      await api.categorySave({ name: trimmed, color: newCatColor });
      newCatName = '';
      if (editTimetable) await loadEditTimetable(editTimetable.id);
      else categories = (await api.categoryList()).categories;
      showToast('Đã thêm đầu việc');
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function openEditCategory(cat: Category) {
    catEdit = cat;
    catEditName = cat.name;
    catEditColor = cat.color;
    catError = '';
    catDialogOpen = true;
  }

  async function saveCategoryDialog() {
    if (!catEdit) return;
    try {
      await api.categorySave({
        id: catEdit.id,
        name: catEditName,
        color: catEditColor
      });
      catDialogOpen = false;
      if (editTimetable) await loadEditTimetable(editTimetable.id);
      else categories = (await api.categoryList()).categories;
    } catch (e) {
      catError = errorMessage(e);
    }
  }

  function deleteCategoryDialog() {
    if (!catEdit) return;
    const target = catEdit;
    askConfirm({
      title: 'Xóa đầu việc',
      body: `Xóa đầu việc “${target.name}”?`,
      onConfirm: async () => {
        try {
          await api.categoryDelete(target.id);
          catDialogOpen = false;
          if (editTimetable) await loadEditTimetable(editTimetable.id);
          else categories = (await api.categoryList()).categories;
          showToast('Đã xóa đầu việc');
        } catch (e) {
          catError = errorMessage(e);
          throw e;
        }
      }
    });
  }

  async function openSavedTimetables() {
    timetables = (await api.timetableList()).timetables;
    renameTargetId = null;
    listModalOpen = true;
  }

  async function reopenTimetable(tt: Timetable) {
    try {
      await api.timetableActivate(tt.id);
      listModalOpen = false;
      await loadEditTimetable(tt.id);
      screen = 'edit';
    } catch {
      // Even if it has issues, open in S-04 for editing
      listModalOpen = false;
      await loadEditTimetable(tt.id);
      screen = 'edit';
    }
  }

  async function commitRename(tt: Timetable) {
    if (!renameText.trim()) return;
    try {
      await api.timetableRename(tt.id, renameText.trim());
      renameTargetId = null;
      timetables = (await api.timetableList()).timetables;
      if (editTimetable?.id === tt.id) {
        await loadEditTimetable(tt.id);
      }
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function deleteSavedTimetable(tt: Timetable) {
    askConfirm({
      title: 'Xóa thời khóa biểu',
      body: `Bạn chắc chắn muốn xóa “${tt.name}”?`,
      onConfirm: async () => {
        await api.timetableDelete(tt.id);
        timetables = (await api.timetableList()).timetables;
        showToast('Đã xóa thời khóa biểu');
      }
    });
  }

  function parseMin(hhmm: string): number {
    const [h, m] = hhmm.split(':').map(Number);
    const total = h * 60 + m;
    return total < 7 * 60 ? total + 1440 : total;
  }

  function dayPartLabel(key: DayPart['key']): string {
    switch (key) {
      case 'morning':
        return 'Sáng';
      case 'afternoon':
        return 'Chiều';
      case 'evening':
        return 'Tối';
      case 'night':
        return 'Khuya';
    }
  }

  function dayPartClass(key: DayPart['key']): string {
    switch (key) {
      case 'morning':
        return 'buoi-sang';
      case 'afternoon':
        return 'buoi-chieu';
      case 'evening':
        return 'buoi-toi';
      case 'night':
        return 'buoi-khuya';
    }
  }

  function pxPerMin(key: DayPart['key']): number {
    return key === 'night' ? 0.72 : 1.15;
  }

  function hourTicks(dp: DayPart): { label: string; top: number; isFirst: boolean }[] {
    const ps = parseMin(dp.start);
    const pe = parseMin(dp.end);
    const scale = pxPerMin(dp.key);
    const ticks: { label: string; top: number; isFirst: boolean }[] = [
      { label: dp.start, top: 3, isFirst: true }
    ];
    let h = Math.floor(ps / 60) + 1;
    while (h * 60 < pe) {
      const m = h * 60;
      const dispH = ((h % 24) + 24) % 24;
      ticks.push({
        label: `${String(dispH).padStart(2, '0')}:00`,
        top: Math.round((m - ps) * scale),
        isFirst: false
      });
      h += 1;
    }
    return ticks;
  }

  function eventsInPartAndDay(dp: DayPart, wd: number): TimetableEvent[] {
    const ps = parseMin(dp.start);
    const pe = parseMin(dp.end);
    return weekEvents.filter((ev) => {
      if (ev.weekday !== wd || !ev.start || !ev.end) return false;
      const es = parseMin(ev.start);
      const ee = parseMin(ev.end);
      return es >= ps && ee <= pe;
    });
  }

  function weekDates(): { wd: number; label: string; dateStr: string; isToday: boolean }[] {
    if (!weekStart) {
      return WEEKDAY_NAMES.map((name, idx) => ({
        wd: idx + 1,
        label: name,
        dateStr: '',
        isToday: false
      }));
    }
    const [y, m, d] = weekStart.split('-').map(Number);
    const base = new Date(y, m - 1, d);
    return WEEKDAY_NAMES.map((name, idx) => {
      const cur = new Date(base);
      cur.setDate(base.getDate() + idx);
      const iso = `${cur.getFullYear()}-${String(cur.getMonth() + 1).padStart(2, '0')}-${String(cur.getDate()).padStart(2, '0')}`;
      const ddmm = `${String(cur.getDate()).padStart(2, '0')}/${String(cur.getMonth() + 1).padStart(2, '0')}`;
      return {
        wd: idx + 1,
        label: `${name} · ${ddmm}`,
        dateStr: iso,
        isToday: iso === todayStr
      };
    });
  }

  function skipReasonLabel(reason: SkippedRow['reason']): string {
    switch (reason) {
      case 'no_time':
        return 'không có thứ hoặc tiết';
      case 'duplicate':
        return 'trùng dòng khác';
      default:
        return 'không đọc được';
    }
  }

  function issueLabel(issue: string): string {
    switch (issue) {
      case 'incomplete':
        return 'Thiếu thông tin';
      case 'outside_day_part':
        return 'Ngoài khung buổi';
      case 'overlap':
        return 'Trùng giờ';
      case 'too_short':
        return 'Dưới 15 phút';
      default:
        return issue;
    }
  }
</script>

{#if screen === 'import'}
  <section data-page data-id="trang-tkb-nhap" data-menu="trang-tkb-xem" data-feature="thoi-khoa-bieu">
    <div class="trang">
      <div class="buoc" data-id="buoc-tkb-1" data-feature="thoi-khoa-bieu">
        <span class="dang"><b>1</b>Nhập dữ liệu</span><i></i>
        <span><b>2</b>Rà soát & chỉnh sửa</span><i></i>
        <span><b>3</b>Xem lịch</span>
      </div>
      <div class="tieu-de-trang">
        <div>
          <h1>Nhập thời khóa biểu</h1>
          <p class="mo-ta">Đưa lịch học vào bằng file, bằng ảnh chụp, hoặc tự gõ tay.</p>
        </div>
        {#if timetables.length > 0}
          <div class="hang">
            <button class="nut-phu" onclick={openSavedTimetables}>Các lịch đã tạo ({timetables.length})</button>
            {#if activeTimetable}
              <button class="nut-phu" onclick={() => reload('view')}>← Về lịch đang dùng</button>
            {/if}
          </div>
        {/if}
      </div>

      <div class="lua-chon-nhap" data-id="lua-chon-nhap" data-feature="thoi-khoa-bieu">
        {#if !onPhone}
          <div class="the" data-id="nhap-file" data-feature="thoi-khoa-bieu">
            <div class="bieu-lon">📄</div>
            <h2>Tải file lịch</h2>
            <p class="mo-ta">File Excel, CSV, lịch .ics hoặc bản in PDF từ trang đào tạo. Đọc ngay trên máy, không cần mạng.</p>
            <div class="vung-tha-file" role="group" aria-label="Thả file lịch vào đây" ondragover={(e) => e.preventDefault()} ondrop={importDropped}>Kéo file vào đây<br><span class="nho">.xlsx · .csv · .ics · .pdf</span></div>
            <button
              class="nut"
              data-id="nut-chon-file"
              disabled={importing}
              onclick={pickAndImport}
            >{importing ? 'Đang đọc...' : 'Chọn file'}</button>
          </div>
        {/if}

        <div class="the" data-id="nhap-anh" data-feature="thoi-khoa-bieu">
          <div class="bieu-lon">📷</div>
          <h2>Nhập từ ảnh (AI)</h2>
          <p class="mo-ta">Chụp màn hình thời khóa biểu, AI bạn chọn sẽ đọc thành lịch để bạn rà soát. Cần mạng.</p>
          {#if agentReady}
            <p class="nho" data-id="nhap-anh-ai-may">Đọc bằng {ai?.agent_name} trên máy này</p>
          {/if}
          {#if aiReady}
            <div class="vung-tha-file" role="group" aria-label="Thả ảnh vào đây" ondragover={(e) => e.preventDefault()} ondrop={imageDropped}>Kéo ảnh vào đây<br><span class="nho">.png · .jpg</span></div>
          {:else}
            <p class="nho" data-id="nhap-anh-ly-do">
              {#if ai?.configured}
                Máy này chưa nhận được khóa API từ máy đã ghép. Hãy đồng bộ, hoặc nhập lại khóa trong Cài đặt.
              {:else}
                Cần nhập khóa API trong Cài đặt → Đọc ảnh bằng AI{ai?.agents_here ? ', hoặc chọn AI có sẵn trên máy' : ''}.
              {/if}
            </p>
            <div style="flex:1"></div>
          {/if}
          {#if aiReady}
            <button
              class="nut"
              data-id="nut-chon-anh"
              disabled={importing}
              onclick={pickImageForAi}
            >{importing ? 'AI đang đọc...' : 'Chọn ảnh'}</button>
          {:else}
            <button class="nut-phu" data-id="nut-cai-dat-ai" onclick={() => onNavigateSettings?.()}>Mở Cài đặt</button>
          {/if}
        </div>

        <div class="the" data-id="nhap-tay" data-feature="thoi-khoa-bieu">
          <div class="bieu-lon">⌨</div>
          <h2>Tự nhập tay</h2>
          <p class="mo-ta">Bỏ qua bước đọc file, vào thẳng màn hình chỉnh sửa để gõ từng buổi.</p>
          <div style="flex:1"></div>
          <button
            class="nut-phu"
            data-id="nut-tu-nhap-tay"
            onclick={startManualTimetable}
          >Tự nhập tay →</button>
        </div>
      </div>
    </div>
  </section>
{:else if screen === 'edit'}
  <section data-page data-id="trang-tkb-sua" data-menu="trang-tkb-xem" data-feature="thoi-khoa-bieu">
    <div class="trang">
      <div class="buoc" data-id="buoc-tkb-2" data-feature="thoi-khoa-bieu">
        <span class="xong"><b>✓</b>Nhập dữ liệu</span><i></i>
        <span class="dang"><b>2</b>Rà soát & chỉnh sửa</span><i></i>
        <span><b>3</b>Xem lịch</span>
      </div>

      <div class="tieu-de-trang">
        <div>
          <h1>Rà soát & chỉnh sửa · {editTimetable?.name ?? ''}</h1>
          <p class="mo-ta">Kiểm tra lại chỗ app đọc sai, thêm hoặc sửa sự kiện. Giờ ghi dạng 24h.</p>
        </div>
        <div class="hang">
          <button class="nut-phu" data-id="nut-nhap-lai-lich" onclick={openSavedTimetables}>⟲ Nhập lại lịch</button>
          <button
            class="nut"
            data-id="nut-xong-xem-lich"
            disabled={!canActivate}
            onclick={finishAndActivate}
          >Xong → Xem lịch</button>
        </div>
      </div>

      {#if skippedRows.length > 0}
        <div class="the" style="background:var(--vang-nhat)">
          <b>Một số dòng trong file chưa xếp được tự động ({skippedRows.length}):</b>
          <ul style="margin:6px 0 0 18px;padding:0;font-size:13px">
            {#each skippedRows as sr}
              <li>Dòng {sr.row}: {sr.text} ({skipReasonLabel(sr.reason)})</li>
            {/each}
          </ul>
        </div>
      {/if}

      <div class="sua-bo-cuc">
        <section class="the" data-id="bang-su-kien" data-feature="thoi-khoa-bieu">
          <div class="the-tieu-de">
            <h2>Sự kiện trong tuần <span class="chip">{editEvents.length}</span></h2>
            <button class="nut" data-id="nut-them-su-kien" onclick={openNewEvent}>+ Thêm sự kiện</button>
          </div>
          <div class="bang-cuon">
            <table class="bang">
              <thead>
                <tr><th>Thứ</th><th>Bắt đầu</th><th>Kết thúc</th><th>Đầu việc</th><th>Ghi chú</th><th></th></tr>
              </thead>
              <tbody>
                {#each editEvents as ev (ev.id)}
                  {@const cat = categories.find((c) => c.id === ev.category_id)}
                  <tr
                    data-id={ev.id}
                    style={ev.needs_review || ev.issues.length > 0 ? 'background:var(--vang-nhat)' : ''}
                  >
                    <td><b>{weekdayLabel(ev.weekday)}</b></td>
                    <td>{ev.start ?? '—'}</td>
                    <td>{ev.end ?? '—'}</td>
                    <td>
                      <span class="hang" style="gap:8px">
                        <span class="cham dm-{cat?.color ?? 1}"></span>
                        {#if ev.source === 'roadmap'}🧭 {/if}{cat?.name ?? 'Chưa chọn'}
                      </span>
                      {#if ev.needs_review}
                        <span class="chip chip-vang" style="margin-top:4px">kiểm tra lại giờ</span>
                      {/if}
                      {#each ev.issues as iss}
                        <span class="chip chip-do" style="margin-top:4px;margin-left:4px">{issueLabel(iss)}</span>
                      {/each}
                    </td>
                    <td class="nho">{ev.source === 'roadmap' ? 'tự xếp từ Lộ trình' : (ev.note ?? '')}</td>
                    <td style="text-align:right;white-space:nowrap">
                      <button class="nut-icon" onclick={() => openEditEvent(ev)}>✎</button>
                      <button class="nut-icon" onclick={() => confirmDeleteEvent(ev)}>🗑</button>
                    </td>
                  </tr>
                {/each}
                {#if editEvents.length === 0}
                  <tr><td colspan="6" class="nho">Chưa có sự kiện nào. Bấm “+ Thêm sự kiện” để thêm.</td></tr>
                {/if}
              </tbody>
            </table>
          </div>
        </section>

        <aside class="the" data-id="danh-muc-dau-viec" data-feature="thoi-khoa-bieu">
          <div class="the-tieu-de"><h2>Danh mục đầu việc</h2></div>
          <div class="nhom-o" style="gap:8px;margin-bottom:12px">
            <input
              class="o-dien"
              placeholder="Tên đầu việc mới, ví dụ: Học Rust"
              data-id="o-ten-dau-viec"
              bind:value={newCatName}
              onkeydown={(e) => { if (e.key === 'Enter') addCategory(); }}
            />
            <div class="mau-chon" data-id="dv-moi-mau">
              {#each [1, 2, 3, 4, 5, 6, 7, 8, 9] as c}
                <button
                  class="dm-{c}"
                  class:dang-chon={newCatColor === c}
                  onclick={() => (newCatColor = c)}
                  aria-label="Màu {c}"
                ></button>
              {/each}
            </div>
            <button class="nut-phu" data-id="nut-them-dau-viec" onclick={addCategory}>+ Thêm đầu việc</button>
          </div>

          {#each categories as cat (cat.id)}
            <div class="dong-danh-muc" data-id={cat.id}>
              <span class="cham dm-{cat.color}" style="width:16px;height:16px;border-radius:5px"></span>
              <span class="ten">{cat.name}</span>
              <button class="nut-icon" onclick={() => openEditCategory(cat)}>✎</button>
            </div>
          {/each}
        </aside>
      </div>
    </div>
  </section>
{:else}
  <section data-page data-id="trang-tkb-xem" data-feature="thoi-khoa-bieu">
    <div class="trang">
      <div class="tieu-de-trang">
        <div>
          <h1>Thời khóa biểu tuần</h1>
          <p class="mo-ta">Lịch lặp lại mỗi tuần. Muốn đổi gì thì bấm Chỉnh sửa.</p>
        </div>
        <button
          class="nut-phu"
          data-id="nut-chinh-sua-tkb"
          onclick={async () => {
            if (activeTimetable) {
              await loadEditTimetable(activeTimetable.id);
              screen = 'edit';
            } else {
              screen = 'import';
            }
          }}
        >✎ Chỉnh sửa thời khóa biểu</button>
      </div>

      <div class="chu-giai" data-id="chu-giai-lich">
        {#each weekDayParts as dp (dp.key)}
          <span>
            <span class="cham" style="background:var(--buoi-{dp.key === 'morning' ? 'sang' : dp.key === 'afternoon' ? 'chieu' : dp.key === 'evening' ? 'toi' : 'khuya'});border:1px solid var(--vien-dam)"></span>
            {dayPartLabel(dp.key)} {dp.start}–{dp.end}{!dp.has_events ? ' (trống)' : ''}
          </span>
        {/each}
        <span>🧭 viền đứt = app tự xếp từ Lộ trình</span>
      </div>

      <div class="lich" data-id="luoi-lich-tuan" data-feature="thoi-khoa-bieu">
        <div class="lich-cuon">
          <div class="lich-trong">
            <div class="lich-dau">
              <div>Buổi</div>
              <div>Giờ</div>
              {#each weekDates() as col}
                <div class:hom-nay={col.isToday}>
                  {#if col.isToday}
                    <span>{col.label}</span>
                  {:else}
                    {col.label}
                  {/if}
                </div>
              {/each}
            </div>

            {#each weekDayParts as dp (dp.key)}
              {@const scale = pxPerMin(dp.key)}
              {@const ps = parseMin(dp.start)}
              {@const pe = parseMin(dp.end)}
              {@const heightPx = Math.round((pe - ps) * scale)}
              {@const ticks = hourTicks(dp)}
              <div
                class="lich-buoi {dayPartClass(dp.key)}"
                class:buoi-thu-gon={!dp.has_events}
                data-id="buoi-{dp.key}"
              >
                <div class="ten-buoi">
                  {dayPartLabel(dp.key)}<small>{dp.start}–{dp.end}</small>
                </div>
                {#if dp.has_events}
                  <div class="truc-gio" style="height:{heightPx}px">
                    {#each ticks as t}
                      <span class:dau={t.isFirst} style="top:{t.top}px">{t.label}</span>
                    {/each}
                  </div>
                  {#each weekDates() as col}
                    <div class="cot-ngay" class:hom-nay={col.isToday} style="height:{heightPx}px">
                      {#each ticks.filter((t) => !t.isFirst) as t}
                        <div class="ke" style="top:{t.top}px"></div>
                      {/each}
                      {#each eventsInPartAndDay(dp, col.wd) as ev (ev.id)}
                        {@const cat = weekCategories.find((c) => c.id === ev.category_id)}
                        {@const es = parseMin(ev.start!)}
                        {@const ee = parseMin(ev.end!)}
                        {@const topPx = Math.round((es - ps) * scale)}
                        {@const blockH = Math.max(22, Math.round((ee - es) * scale) - 2)}
                        <div
                          class="khoi-lich dm-{cat?.color ?? 1}"
                          class:lo-trinh={ev.source === 'roadmap'}
                          style="top:{topPx}px;height:{blockH}px"
                          data-id={ev.id}
                        >
                          <b>{#if ev.source === 'roadmap'}🧭 {/if}{cat?.name ?? 'Sự kiện'}</b>
                          {ev.start}–{ev.end}{ev.source === 'roadmap' ? ' · tự xếp' : ev.note ? ` · ${ev.note}` : ''}
                        </div>
                      {/each}
                    </div>
                  {/each}
                {:else}
                  <div class="truc-gio"></div>
                  {#each weekDates() as col}
                    <div class="cot-ngay" class:hom-nay={col.isToday}></div>
                  {/each}
                {/if}
              </div>
            {/each}
          </div>
        </div>
      </div>
    </div>
  </section>
{/if}

{#if aiPinOpen}
  <div class="o-bat-len" data-id="o-pin-ai">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-pin-ai-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-pin-ai-tieu-de">Nhập mã PIN AI</h2>
        <button class="nut-icon" aria-label="Đóng" onclick={() => { aiPin = ''; aiPinOpen = false; }}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <p class="mo-ta">Ảnh sẽ được thu nhỏ, bỏ thông tin vị trí/máy chụp, rồi gửi tới AI đã chọn. Chỉ ảnh này được gửi.</p>
        <input type="password" inputmode="numeric" maxlength="6" class="o-dien" data-id="o-pin-ai-o" aria-label="Mã PIN AI" bind:value={aiPin} onkeydown={(e) => e.key === 'Enter' && submitAiPin()} />
        {#if aiPinErr}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{aiPinErr}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" onclick={() => { aiPin = ''; aiPinOpen = false; }}>Hủy</button>
        <button class="nut" data-id="o-pin-ai-gui" onclick={submitAiPin}>Đọc ảnh</button>
      </div>
    </div>
  </div>
{/if}

{#if evDialogOpen}
  <div class="o-bat-len" data-id="o-su-kien">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-su-kien-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-su-kien-tieu-de">Sự kiện</h2>
        <button class="nut-icon" data-id="o-su-kien-dong" onclick={() => (evDialogOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="nhom-o">
          <label class="nhan-o" for="sk-o-dau-viec">Đầu việc</label>
          <select id="sk-o-dau-viec" class="o-dien" data-id="sk-o-dau-viec" bind:value={evCatId}>
            {#each categories as cat (cat.id)}
              <option value={cat.id}>{cat.name}</option>
            {/each}
          </select>
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="sk-o-thu">Thứ</label>
          <select id="sk-o-thu" class="o-dien" data-id="sk-o-thu" bind:value={evWeekday}>
            {#each WEEKDAY_NAMES as wname, idx}
              <option value={idx + 1}>{wname}</option>
            {/each}
          </select>
        </div>
        <div class="luoi luoi-2">
          <div class="nhom-o">
            <label class="nhan-o" for="sk-o-bat-dau">Bắt đầu (24h)</label>
            <input id="sk-o-bat-dau" type="time" class="o-dien" data-id="sk-o-bat-dau" bind:value={evStart} />
          </div>
          <div class="nhom-o">
            <label class="nhan-o" for="sk-o-ket-thuc">Kết thúc (24h)</label>
            <input id="sk-o-ket-thuc" type="time" class="o-dien" data-id="sk-o-ket-thuc" bind:value={evEnd} />
          </div>
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="sk-o-ghi-chu">Ghi chú (phòng, link…)</label>
          <input id="sk-o-ghi-chu" class="o-dien" data-id="sk-o-ghi-chu" bind:value={evNote} />
        </div>
        {#if evError}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{evError}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" data-id="sk-o-huy" onclick={() => (evDialogOpen = false)}>Hủy</button>
        <button class="nut" data-id="sk-o-luu" onclick={saveEvent}>Lưu sự kiện</button>
      </div>
    </div>
  </div>
{/if}

{#if catDialogOpen && catEdit}
  <div class="o-bat-len" data-id="o-danh-muc">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-danh-muc-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-danh-muc-tieu-de">Sửa đầu việc</h2>
        <button class="nut-icon" data-id="o-danh-muc-dong" onclick={() => (catDialogOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="nhom-o">
          <label class="nhan-o" for="dm-o-ten">Tên đầu việc</label>
          <input id="dm-o-ten" class="o-dien" data-id="dm-o-ten" bind:value={catEditName} />
        </div>
        <div class="nhom-o">
          <span class="nhan-o">Màu</span>
          <div class="mau-chon" data-id="dm-o-mau">
            {#each [1, 2, 3, 4, 5, 6, 7, 8, 9] as c}
              <button
                class="dm-{c}"
                class:dang-chon={catEditColor === c}
                onclick={() => (catEditColor = c)}
                aria-label="Màu {c}"
              ></button>
            {/each}
          </div>
        </div>
        {#if catError}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{catError}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu nut-nguy" style="margin-right:auto" data-id="dm-o-xoa" onclick={deleteCategoryDialog}>Xóa</button>
        <button class="nut" data-id="dm-o-luu" onclick={saveCategoryDialog}>Lưu</button>
      </div>
    </div>
  </div>
{/if}

{#if listModalOpen}
  <div class="o-bat-len" data-id="o-cac-lich-da-tao">
    <div class="o-bat-len-than" style="width:min(620px,100%)" role="dialog" aria-modal="true" aria-labelledby="o-cac-lich-da-tao-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-cac-lich-da-tao-tieu-de">Các lịch đã tạo</h2>
        <button class="nut-icon" onclick={() => (listModalOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="hang-gian">
          <p class="mo-ta">Các thời khóa biểu cũ được giữ nguyên để mở lại bất cứ lúc nào.</p>
          <button
            class="nut"
            onclick={() => {
              listModalOpen = false;
              screen = 'import';
            }}
          >+ Tạo lịch mới</button>
        </div>
        {#each timetables as tt (tt.id)}
          <div class="dong-cai-dat" style="flex-wrap:wrap">
            <div class="gian" style="min-width:200px">
              {#if renameTargetId === tt.id}
                <div class="hang" style="flex-wrap:nowrap">
                  <input class="o-dien" bind:value={renameText} onkeydown={(e) => { if (e.key === 'Enter') commitRename(tt); }} />
                  <button class="nut-nho" onclick={() => commitRename(tt)}>Lưu</button>
                </div>
              {:else}
                <b>{tt.name}</b>
                {#if tt.is_active}<span class="chip chip-xanh" style="margin-left:6px">Đang dùng</span>{/if}
                <p class="nho">{new Date(tt.created_at).toLocaleString('vi-VN')} · {tt.event_count} sự kiện</p>
              {/if}
            </div>
            <div class="hang">
              <button class="nut-nho" onclick={() => reopenTimetable(tt)}>Mở lại</button>
              <button
                class="nut-nho"
                onclick={() => {
                  renameTargetId = tt.id;
                  renameText = tt.name;
                }}
              >Đổi tên</button>
              <button
                class="nut-nho nut-nguy"
                disabled={tt.is_active}
                onclick={() => deleteSavedTimetable(tt)}
              >Xóa</button>
            </div>
          </div>
        {/each}
        {#if timetables.length === 0}
          <p class="nho">Chưa có thời khóa biểu nào được lưu.</p>
        {/if}
      </div>
    </div>
  </div>
{/if}
