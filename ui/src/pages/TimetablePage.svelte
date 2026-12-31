<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { formatDdMmYyyy, weekdayLabel, WEEKDAY_NAMES } from '../lib/format';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import { confirmAiDialog, takeAiDialog } from '../lib/aiDialog.svelte';
  import { fadeOut } from '../lib/motion';
  import { gridHours, placedEvents } from '../lib/week';
  import TimeField from '../components/TimeField.svelte';
  import type {
    AiStatus,
    Category,
    SkippedRow,
    Timetable,
    TimetableEvent
  } from '../lib/types';

  const CAT_COLORS = [1, 2, 3, 4, 5, 6, 7, 8, 9];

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

  let weekStart = $state('');
  let todayStr = $state('');
  let weekEvents = $state<TimetableEvent[]>([]);
  let weekCategories = $state<Category[]>([]);
  let litCategory = $state<string | null>(null);

  const HOUR_PX = 48;
  const placed = $derived(placedEvents(weekEvents));
  const hours = $derived(gridHours(placed));
  const hourLines = $derived(
    Array.from({ length: hours.last - hours.first }, (_, i) => ({
      label: `${String((hours.first + i) % 24).padStart(2, '0')}:00`,
      top: i * HOUR_PX
    }))
  );
  const usedCategories = $derived(weekCategories.filter((c) => weekEvents.some((e) => e.category_id === c.id)));
  const lit = $derived(usedCategories.some((c) => c.id === litCategory) ? litCategory : null);

  let evDialogOpen = $state(false);
  let evEditId = $state<string | null>(null);
  let evCatId = $state('');
  let evWeekday = $state(1);
  let evStart = $state('07:00');
  let evEnd = $state('09:30');
  let evNote = $state('');
  let evError = $state('');

  let catDialogOpen = $state(false);
  let catEdit = $state<Category | null>(null);
  let catEditName = $state('');
  let catEditColor = $state(1);
  let catError = $state('');

  let listModalOpen = $state(false);
  let renameTargetId = $state<string | null>(null);
  let renameText = $state('');

  let importing = $state(false);
  let firstLoad = true;

  let onPhone = $state(false);
  let ai = $state<AiStatus | null>(null);
  let keyReady = $derived(!!ai?.configured && !!ai?.usable_here);
  let agentReady = $derived(!!ai?.agents_here && !!ai?.agent);
  let aiReady = $derived(keyReady || agentReady);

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

  $effect(() => {
    const req = takeAiDialog(['timetable_import']);
    if (!req) return;
    confirmAiDialog(req, () => {
      screen = 'import';
      void pickAndImport();
    });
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

  function openNewEvent(weekday: number) {
    if (!editTimetable) return;
    if (categories.length === 0) {
      showToast('Hãy thêm một đầu việc trước');
      openNewCategory();
      return;
    }
    evEditId = null;
    evCatId = categories[0].id;
    evWeekday = weekday;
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

  function deleteEventDialog() {
    const ev = editEvents.find((e) => e.id === evEditId);
    if (!editTimetable || !ev) return;
    const cat = categories.find((c) => c.id === ev.category_id);
    askConfirm({
      title: 'Xóa sự kiện',
      body: `Xóa sự kiện “${cat?.name ?? 'Sự kiện'}” (${weekdayLabel(ev.weekday)} ${ev.start ?? ''}–${ev.end ?? ''})?`,
      onConfirm: async () => {
        await api.eventDelete(ev.id);
        evDialogOpen = false;
        showToast('Đã xóa sự kiện');
        await loadEditTimetable(editTimetable!.id);
      }
    });
  }

  /** The colour used least, so a new subject is easy to tell apart. */
  function freshColor(): number {
    const uses = CAT_COLORS.map((color) => categories.filter((c) => c.color === color).length);
    return CAT_COLORS[uses.indexOf(Math.min(...uses))];
  }

  function openNewCategory() {
    catEdit = null;
    catEditName = '';
    catEditColor = freshColor();
    catError = '';
    catDialogOpen = true;
  }

  function openEditCategory(cat: Category) {
    catEdit = cat;
    catEditName = cat.name;
    catEditColor = cat.color;
    catError = '';
    catDialogOpen = true;
  }

  async function saveCategoryDialog() {
    try {
      await api.categorySave({
        ...(catEdit ? { id: catEdit.id } : {}),
        name: catEditName,
        color: catEditColor
      });
      if (!catEdit) showToast('Đã thêm đầu việc');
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
      case 'overlap':
        return 'Trùng giờ';
      case 'too_short':
        return 'Dưới 15 phút';
      default:
        return issue;
    }
  }
</script>

{#snippet dayCard(weekday: number | null, name: string)}
  <section class="the the-ngay" data-id="the-ngay-{weekday ?? 'chua-ro'}">
    <div class="the-ngay-dau">
      <h2>{name}</h2>
      {#if weekday !== null}
        <button class="nut-icon" aria-label="Thêm sự kiện vào {name}" data-id="them-ngay-{weekday}" onclick={() => openNewEvent(weekday)}>＋</button>
      {/if}
    </div>
    {#each editEvents.filter((e) => e.weekday === weekday) as ev (ev.id)}
      {@const cat = categories.find((c) => c.id === ev.category_id)}
      {@const extra = ev.source === 'roadmap' ? 'tự xếp' : ev.note}
      <button class="dong-su-kien" class:can-xem={ev.needs_review || ev.issues.length > 0} data-id={ev.id} onclick={() => openEditEvent(ev)}>
        <span class="vach {cat ? `dm-${cat.color}` : ''}"></span>
        <span class="noi-dung">
          <b>{#if ev.source === 'roadmap'}🧭 {/if}{cat?.name ?? 'Chưa chọn đầu việc'}</b>
          <span class="nho">{ev.start ?? '—'}–{ev.end ?? '—'}{extra ? ` · ${extra}` : ''}</span>
          {#if ev.needs_review || ev.issues.length > 0}
            <span class="hang" style="gap:4px">
              {#if ev.needs_review}<span class="chip chip-vang">kiểm tra lại giờ</span>{/if}
              {#each ev.issues as iss}<span class="chip chip-do">{issueLabel(iss)}</span>{/each}
            </span>
          {/if}
        </span>
      </button>
    {:else}
      <p class="nho ngay-trong">Trống</p>
    {/each}
  </section>
{/snippet}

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
          <p class="mo-ta">Bấm vào một việc để sửa hoặc xóa. Bấm ＋ để thêm vào ngày đó.</p>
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
          <ul style="margin:6px 0 0 18px;padding:0;font-size:calc(13px * var(--ti-chu))">
            {#each skippedRows as sr}
              <li>Dòng {sr.row}: {sr.text} ({skipReasonLabel(sr.reason)})</li>
            {/each}
          </ul>
        </div>
      {/if}

      <div class="hang-dau-viec" role="group" aria-label="Đầu việc" data-id="danh-muc-dau-viec" data-feature="thoi-khoa-bieu">
        <b>Đầu việc</b>
        {#each categories as cat (cat.id)}
          <button class="the-dau-viec" title="Sửa “{cat.name}”" data-id={cat.id} onclick={() => openEditCategory(cat)}>
            <span class="cham dm-{cat.color}"></span><span class="ten">{cat.name}</span>
          </button>
        {/each}
        <button class="the-dau-viec them" data-id="nut-them-dau-viec" onclick={openNewCategory}>＋ Đầu việc mới</button>
      </div>

      <div class="cac-ngay" data-id="bang-su-kien" data-feature="thoi-khoa-bieu">
        {#if editEvents.some((e) => e.weekday === null)}
          {@render dayCard(null, 'Chưa rõ thứ')}
        {/if}
        {#each WEEKDAY_NAMES as name, i}
          {@render dayCard(i + 1, name)}
        {/each}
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

      {#if usedCategories.length > 0}
        <div class="loc-dau-viec" role="group" aria-label="Làm nổi bật một đầu việc" data-id="loc-dau-viec">
          {#each usedCategories as cat (cat.id)}
            <button
              aria-pressed={lit === cat.id}
              title={cat.name}
              data-id="loc-{cat.id}"
              onclick={() => (litCategory = lit === cat.id ? null : cat.id)}
            ><span class="cham dm-{cat.color}"></span><span class="ten">{cat.name}</span></button>
          {/each}
        </div>
      {/if}

      <div class="lich" data-id="luoi-lich-tuan" data-feature="thoi-khoa-bieu">
        <div class="lich-cuon">
          <div class="lich-trong">
            <div class="lich-dau">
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

            <div class="lich-than" class:dang-loc={lit !== null} style="height:{(hours.last - hours.first) * HOUR_PX}px">
              <div class="truc-gio">
                {#each hourLines as line, i}
                  <span class:dau={i === 0} style="top:{i === 0 ? 3 : line.top}px">{line.label}</span>
                {/each}
              </div>
              {#each weekDates() as col}
                <div class="cot-ngay" class:hom-nay={col.isToday} data-id="cot-{col.wd}">
                  {#each hourLines.slice(1) as line}
                    <div class="ke" style="top:{line.top}px"></div>
                  {/each}
                  {#each placed.filter((e) => e.weekday === col.wd) as { event: ev, from, to } (ev.id)}
                    {@const cat = weekCategories.find((c) => c.id === ev.category_id)}
                    <div
                      class="khoi-lich dm-{cat?.color ?? 1}"
                      class:lo-trinh={ev.source === 'roadmap'}
                      class:noi={lit !== null && ev.category_id === lit}
                      style="top:{((from - hours.first * 60) * HOUR_PX) / 60}px;height:{Math.max(22, ((to - from) * HOUR_PX) / 60 - 2)}px"
                      data-id={ev.id}
                    >
                      <b>{#if ev.source === 'roadmap'}🧭 {/if}{cat?.name ?? 'Sự kiện'}</b>
                      {ev.start}–{ev.end}{ev.source === 'roadmap' ? ' · tự xếp' : ev.note ? ` · ${ev.note}` : ''}
                    </div>
                  {/each}
                </div>
              {/each}
            </div>
          </div>
        </div>
      </div>
    </div>
  </section>
{/if}

{#if aiPinOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-pin-ai">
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
  <div class="o-bat-len" out:fadeOut data-id="o-su-kien">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-su-kien-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-su-kien-tieu-de">{evEditId ? 'Sửa sự kiện' : 'Thêm sự kiện'}</h2>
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
            <span class="nhan-o">Bắt đầu</span>
            <TimeField id="sk-o-bat-dau" label="Bắt đầu" bind:value={evStart} />
          </div>
          <div class="nhom-o">
            <span class="nhan-o">Kết thúc</span>
            <TimeField id="sk-o-ket-thuc" label="Kết thúc" bind:value={evEnd} />
          </div>
        </div>
        {#if evEnd < evStart}
          <p class="nho" data-id="sk-o-qua-dem">Xong lúc {evEnd} ngày hôm sau.</p>
        {/if}
        <div class="nhom-o">
          <label class="nhan-o" for="sk-o-ghi-chu">Ghi chú (phòng, link…)</label>
          <input id="sk-o-ghi-chu" class="o-dien" data-id="sk-o-ghi-chu" bind:value={evNote} />
        </div>
        {#if evError}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{evError}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        {#if evEditId}
          <button class="nut-phu nut-nguy" style="margin-right:auto" data-id="sk-o-xoa" onclick={deleteEventDialog}>Xóa</button>
        {/if}
        <button class="nut-phu" data-id="sk-o-huy" onclick={() => (evDialogOpen = false)}>Hủy</button>
        <button class="nut" data-id="sk-o-luu" onclick={saveEvent}>Lưu sự kiện</button>
      </div>
    </div>
  </div>
{/if}

{#if catDialogOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-danh-muc">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-danh-muc-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-danh-muc-tieu-de">{catEdit ? 'Sửa đầu việc' : 'Đầu việc mới'}</h2>
        <button class="nut-icon" data-id="o-danh-muc-dong" onclick={() => (catDialogOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="nhom-o">
          <label class="nhan-o" for="dm-o-ten">Tên đầu việc</label>
          <input
            id="dm-o-ten"
            class="o-dien"
            placeholder="Ví dụ: Học Rust"
            data-id="dm-o-ten"
            bind:value={catEditName}
            onkeydown={(e) => e.key === 'Enter' && saveCategoryDialog()}
            {@attach (el) => { if (!catEdit) el.focus(); }}
          />
        </div>
        <div class="nhom-o">
          <span class="nhan-o">Màu</span>
          <div class="mau-chon" data-id="dm-o-mau">
            {#each CAT_COLORS as c}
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
        {#if catEdit}
          <button class="nut-phu nut-nguy" style="margin-right:auto" data-id="dm-o-xoa" onclick={deleteCategoryDialog}>Xóa</button>
        {/if}
        <button class="nut" data-id="dm-o-luu" onclick={saveCategoryDialog}>Lưu</button>
      </div>
    </div>
  </div>
{/if}

{#if listModalOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-cac-lich-da-tao">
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
