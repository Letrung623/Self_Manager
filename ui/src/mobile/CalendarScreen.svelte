<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, isAppError } from '../lib/api';
  import { weekdayLabel, WEEKDAY_NAMES } from '../lib/format';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { Category, TimetableEvent } from '../lib/types';
  import { placedEvents } from '../lib/week';
  import TimeField from '../components/TimeField.svelte';
  import TimetablePage from '../pages/TimetablePage.svelte';
  import BottomSheet from './BottomSheet.svelte';

  let { onNavigateSettings }: { onNavigateSettings: () => void } = $props();

  type Week = Awaited<ReturnType<typeof api.timetableWeek>>;
  type Mode = 'xem' | 'sua' | 'quan-ly';
  type Sheet = { kind: 'event'; event: TimetableEvent | null };

  const SHORT_DAYS = ['T2', 'T3', 'T4', 'T5', 'T6', 'T7', 'CN'];
  const COLOR_COUNT = 9;
  const PARTS = [
    { key: 'morning', label: 'Sáng', tint: 'var(--buoi-sang)', until: 12 * 60 },
    { key: 'afternoon', label: 'Chiều', tint: 'var(--buoi-chieu)', until: 18 * 60 },
    { key: 'evening', label: 'Tối', tint: 'var(--buoi-toi)', until: 24 * 60 }
  ];

  let mode = $state<Mode>('xem');
  let week = $state<Week | null>(null);
  let loaded = $state(false);
  let day = $state(1);
  let sheet = $state<Sheet | null>(null);
  let categories = $state<Category[]>([]);

  let evCat = $state('');
  let evWeekday = $state(1);
  let evStart = $state('07:00');
  let evEnd = $state('09:00');
  let evNote = $state('');
  let evError = $state('');
  let newCatName = $state('');

  const evForm = () => JSON.stringify([evCat, evWeekday, evStart, evEnd, evNote]);
  let evOpened = '';

  const days = $derived.by(() => {
    if (!week) return [];
    const [y, m, d] = week.week_start.split('-').map(Number);
    return SHORT_DAYS.map((label, i) => {
      const cur = new Date(y, m - 1, d + i);
      const iso = `${cur.getFullYear()}-${String(cur.getMonth() + 1).padStart(2, '0')}-${String(cur.getDate()).padStart(2, '0')}`;
      return { wd: i + 1, label, date: cur.getDate(), isToday: iso === week!.today };
    });
  });

  const placed = $derived(placedEvents(week?.events ?? []));
  const sortedEvents = $derived(placed.map((p) => p.event));

  async function load() {
    try {
      week = await api.timetableWeek();
      if (!loaded) day = days.find((d) => d.isToday)?.wd ?? 1;
    } catch (e) {
      week = null;
      if (!(isAppError(e) && e.details.reason === 'no_active_timetable')) showToast(errorMessage(e));
    } finally {
      loaded = true;
    }
  }

  onMount(() => {
    load();
    let unlistenData: (() => void) | null = null;
    let unlistenDay: (() => void) | null = null;
    api.onEvent('data_changed', () => load()).then((u) => (unlistenData = u));
    api.onEvent('day_changed', () => load()).then((u) => (unlistenDay = u));
    return () => {
      unlistenData?.();
      unlistenDay?.();
    };
  });

  const partStart = (part: number) => (part === 0 ? 0 : PARTS[part - 1].until);

  /** An event is listed once, in the part of the day it starts in. */
  function eventsIn(part: number, wd: number): TimetableEvent[] {
    const since = partStart(part);
    return placed
      .filter((e) => e.weekday === wd && e.from >= since && e.from < PARTS[part].until)
      .map((e) => e.event);
  }

  function stillGoing(part: number, wd: number): TimetableEvent | undefined {
    const since = partStart(part);
    return placed.find((e) => e.weekday === wd && e.from < since && e.to > since)?.event;
  }

  function category(ev: TimetableEvent): Category | undefined {
    return week?.categories.find((c) => c.id === ev.category_id);
  }

  function subtitle(ev: TimetableEvent): string {
    const extra = ev.source === 'roadmap' ? 'tự xếp' : ev.note;
    return `${ev.start}–${ev.end}${extra ? ` · ${extra}` : ''}`;
  }

  async function openEvent(event: TimetableEvent | null) {
    try {
      categories = (await api.categoryList()).categories;
    } catch (e) {
      showToast(errorMessage(e));
      return;
    }
    evCat = event?.category_id ?? categories[0]?.id ?? '';
    evWeekday = event?.weekday ?? day;
    evStart = event?.start ?? '07:00';
    evEnd = event?.end ?? '09:00';
    evNote = event?.note ?? '';
    evError = '';
    newCatName = '';
    evOpened = evForm();
    sheet = { kind: 'event', event };
  }

  async function addCategory() {
    const name = newCatName.trim();
    if (!name) return;
    newCatName = '';
    try {
      const cat = await api.categorySave({ name, color: (categories.length % COLOR_COUNT) + 1 });
      categories = (await api.categoryList()).categories;
      evCat = cat.id;
    } catch (e) {
      newCatName ||= name;
      evError = errorMessage(e);
    }
  }

  async function saveEvent(event: TimetableEvent | null) {
    if (!week) return;
    if (!evCat) {
      evError = 'Hãy chọn hoặc thêm một đầu việc';
      return;
    }
    try {
      const res = await api.eventSave({
        ...(event ? { id: event.id } : {}),
        timetable_id: week.timetable.id,
        category_id: evCat,
        weekday: evWeekday,
        start: evStart,
        end: evEnd,
        note: evNote.trim() || null
      });
      sheet = null;
      day = evWeekday;
      if (res.moved.length > 0) {
        const msg = res.moved
          .map((m) =>
            m.placed.length > 0
              ? `${m.title} → ${m.placed.map((s) => `${weekdayLabel(s.weekday)} ${s.start}–${s.end}`).join(', ')}`
              : `${m.title} thiếu ${m.missing} buổi`
          )
          .join('; ');
        showToast(`Đã dời lịch Lộ trình: ${msg}`, 4000);
      } else {
        showToast('Đã lưu sự kiện');
      }
      await load();
    } catch (e) {
      evError = errorMessage(e);
    }
  }

  function deleteEvent(event: TimetableEvent) {
    const name = categories.find((c) => c.id === event.category_id)?.name ?? 'Sự kiện';
    askConfirm({
      title: 'Xóa sự kiện',
      body: `Xóa sự kiện “${name}” (${weekdayLabel(event.weekday)} ${event.start ?? ''}–${event.end ?? ''})?`,
      onConfirm: async () => {
        await api.eventDelete(event.id);
        sheet = null;
        showToast('Đã xóa sự kiện');
        await load();
      }
    });
  }
</script>

{#if mode === 'quan-ly'}
  <section class="trang-dt nhung" data-id="trang-lich-quan-ly" data-feature="thoi-khoa-bieu">
    <button
      class="nut-phu ve"
      data-id="nut-ve-lich"
      onclick={() => {
        mode = 'xem';
        load();
      }}
    >← Lịch</button>
    <TimetablePage {onNavigateSettings} />
  </section>
{:else}
  <section class="trang-dt" data-page data-id="trang-lich" data-feature="thoi-khoa-bieu">
    <div class="tieu-de"><h1>Thời khóa biểu</h1><p>Lịch lặp lại mỗi tuần.</p></div>

    {#if loaded && !week}
      <div class="rong trong-lich" data-id="lich-trong">
        <p>Chưa có thời khóa biểu đang dùng.</p>
        <p>Nhập từ file, ảnh chụp (đọc bằng AI) hoặc tự gõ tay.</p>
      </div>
      <button class="nut" data-id="nut-nhap-tkb" onclick={() => (mode = 'quan-ly')}>📥 Nhập thời khóa biểu</button>
    {:else if week}
      <div class="chuyen-che-do" role="tablist">
        <button role="tab" aria-selected={mode === 'xem'} class:chon={mode === 'xem'} data-id="che-do-xem" onclick={() => (mode = 'xem')}>Xem lịch</button>
        <button role="tab" aria-selected={mode === 'sua'} class:chon={mode === 'sua'} data-id="che-do-sua" onclick={() => (mode = 'sua')}>Rà soát &amp; sửa</button>
      </div>

      {#if mode === 'xem'}
        <div class="dai-ngay" data-id="dai-ngay">
          {#each days as d (d.wd)}
            <button
              class:chon={d.wd === day}
              class:nay={d.isToday}
              aria-pressed={d.wd === day}
              aria-label={WEEKDAY_NAMES[d.wd - 1]}
              data-id="ngay-{d.wd}"
              onclick={() => (day = d.wd)}
            >{d.label}<b>{d.date}</b></button>
          {/each}
        </div>
        <div class="ds-buoi" data-id="ds-buoi">
          {#each PARTS as part, i (part.key)}
            {@const list = eventsIn(i, day)}
            <div class="buoi" data-id="buoi-{part.key}">
              <span>{part.label}</span>
              <div class="o-buoi" style="--bg:{part.tint}">
                {#each list as ev (ev.id)}
                  {@const cat = category(ev)}
                  <button
                    class="su-kien"
                    class:tu-xep={ev.source === 'roadmap'}
                    style="--m:var(--dm-{cat?.color ?? 1})"
                    data-id="su-kien-{ev.id}"
                    onclick={() => openEvent(ev)}
                  >
                    <b>{ev.source === 'roadmap' ? '🧭 ' : ''}{cat?.name ?? 'Sự kiện'}</b>
                    <span>{subtitle(ev)}</span>
                  </button>
                {:else}
                  {@const running = stillGoing(i, day)}
                  <div class="trong-buoi">{running ? `${category(running)?.name ?? 'Sự kiện'} đến ${running.end}` : 'Trống'}</div>
                {/each}
              </div>
            </div>
          {/each}
        </div>
        <p class="goi-y">Ô viền đứt là app tự xếp từ Lộ trình.</p>
      {:else}
        <button class="nut" data-id="nut-them-su-kien" onclick={() => openEvent(null)}>＋ Thêm sự kiện</button>
        <div class="ds-sua" data-id="ds-su-kien">
          {#each sortedEvents as ev, i (ev.id)}
            {@const cat = category(ev)}
            {#if i === 0 || sortedEvents[i - 1].weekday !== ev.weekday}
              <div class="nhom-thu">{weekdayLabel(ev.weekday)}</div>
            {/if}
            <button class="sk-sua" style="--m:var(--dm-{cat?.color ?? 1})" data-id="sua-su-kien-{ev.id}" onclick={() => openEvent(ev)}>
              <span class="cham"></span>
              <span class="g">
                <b>{ev.source === 'roadmap' ? '🧭 ' : ''}{cat?.name ?? 'Sự kiện'}</b>
                <span>{subtitle(ev)}</span>
              </span>
              <span class="mui">›</span>
            </button>
          {:else}
            <div class="rong">Lịch chưa có sự kiện nào.</div>
          {/each}
        </div>
      {/if}

      <button class="nut-phu" data-id="nut-quan-ly-tkb" onclick={() => (mode = 'quan-ly')}>📥 Nhập lịch mới / các lịch đã tạo</button>
    {/if}
  </section>
{/if}

{#if sheet}
  {@const event = sheet.event}
  <BottomSheet id="sheet-su-kien" title={event ? 'Sửa sự kiện' : 'Thêm sự kiện'} onClose={() => (sheet = null)} dirty={() => evForm() !== evOpened}>
    {#if event?.source === 'roadmap'}
      <p class="goi-y">🧭 Buổi này do app tự xếp từ Lộ trình.</p>
    {/if}
    <div>
      <span class="nhan-o">Đầu việc</span>
      <div class="chon-dm">
        {#each categories as cat (cat.id)}
          <button
            class:chon={cat.id === evCat}
            aria-pressed={cat.id === evCat}
            data-id="k-dm-{cat.id}"
            onclick={() => (evCat = cat.id)}
          ><i style="background:var(--dm-{cat.color})"></i>{cat.name}</button>
        {/each}
      </div>
      <div class="dm-moi">
        <input class="o" placeholder="Đầu việc mới, ví dụ: Mạng máy tính" aria-label="Tên đầu việc mới" data-id="k-dm-moi" bind:value={newCatName} />
        <button class="nut-phu" data-id="k-them-dm" onclick={addCategory}>＋</button>
      </div>
    </div>
    <div>
      <span class="nhan-o">Thứ</span>
      <div class="dai-ngay">
        {#each SHORT_DAYS as label, i}
          <button
            class:chon={evWeekday === i + 1}
            aria-pressed={evWeekday === i + 1}
            data-id="k-thu-{i + 1}"
            onclick={() => (evWeekday = i + 1)}
          >{label}</button>
        {/each}
      </div>
    </div>
    <div class="hai">
      <div>
        <span class="nhan-o">Bắt đầu</span>
        <TimeField id="k-bd" label="Bắt đầu" bind:value={evStart} />
      </div>
      <div>
        <span class="nhan-o">Kết thúc</span>
        <TimeField id="k-kt" label="Kết thúc" bind:value={evEnd} />
      </div>
    </div>
    {#if evEnd < evStart}<p class="goi-y" data-id="k-qua-dem">Xong lúc {evEnd} ngày hôm sau.</p>{/if}
    <div>
      <label class="nhan-o" for="k-gc">Ghi chú</label>
      <input class="o" id="k-gc" placeholder="Phòng, link…" data-id="k-gc" bind:value={evNote} />
    </div>
    {#if evError}<p class="loi" role="alert" data-id="k-loi">{evError}</p>{/if}
    <div class="hai">
      {#if event}
        <button class="nut-phu nut-do" data-id="k-xoa" onclick={() => deleteEvent(event)}>Xóa</button>
      {:else}
        <button class="nut-phu" data-id="k-huy" onclick={() => (sheet = null)}>Hủy</button>
      {/if}
      <button class="nut" data-id="k-luu" onclick={() => saveEvent(event)}>Lưu</button>
    </div>
  </BottomSheet>
{/if}

<style>
  .trang-dt {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .ve {
    align-self: flex-start;
  }
  .trong-lich {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .chuyen-che-do {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    background: var(--mat2);
    border: var(--day-vien) var(--kieu-vien) var(--vien);
    border-radius: calc(12px * var(--ti-bo));
    padding: 4px;
  }
  .chuyen-che-do button {
    border: 0;
    background: none;
    border-radius: calc(9px * var(--ti-bo));
    min-height: 44px;
    font-weight: 700;
    color: var(--phu);
    cursor: pointer;
  }
  .chuyen-che-do button.chon {
    background: var(--mat);
    color: var(--chu);
    box-shadow: 0 2px 6px -3px rgba(0, 0, 0, 0.25);
  }
  .ds-buoi {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .buoi {
    display: grid;
    grid-template-columns: 58px 1fr;
    gap: 10px;
  }
  .buoi > span {
    font-size: calc(12px * var(--ti-chu));
    font-weight: 700;
    color: var(--phu);
    padding-top: 12px;
    line-height: 1.25;
  }
  .o-buoi {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    border-radius: calc(14px * var(--ti-bo));
    background: var(--bg);
  }
  .su-kien {
    border: 0;
    text-align: left;
    border-radius: calc(12px * var(--ti-bo));
    padding: 10px 12px;
    color: #fff;
    background: var(--m);
    cursor: pointer;
    min-height: 44px;
  }
  .su-kien b {
    display: block;
    font-size: calc(14.5px * var(--ti-chu));
    line-height: 1.3;
  }
  .su-kien span {
    font-size: calc(12px * var(--ti-chu));
    opacity: 0.92;
  }
  .su-kien.tu-xep {
    background: var(--mat);
    color: var(--chu);
    border: 2px dashed var(--m);
  }
  .trong-buoi {
    font-size: calc(12.5px * var(--ti-chu));
    color: var(--phu);
    padding: 8px 4px;
  }
  .ds-sua {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .sk-sua {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    background: var(--mat);
    border: var(--day-vien) var(--kieu-vien) var(--vien);
    border-radius: calc(14px * var(--ti-bo));
    cursor: pointer;
    width: 100%;
    text-align: left;
  }
  .sk-sua .cham {
    width: 10px;
    height: 40px;
    border-radius: calc(6px * var(--ti-bo));
    background: var(--m);
    flex: none;
  }
  .sk-sua .g {
    flex: 1;
  }
  .sk-sua b {
    display: block;
    font-size: calc(14.5px * var(--ti-chu));
  }
  .sk-sua .g span {
    font-size: calc(12.5px * var(--ti-chu));
    color: var(--phu);
  }
  .sk-sua .mui {
    color: var(--nhat);
    font-size: calc(20px * var(--ti-chu));
  }
  .nhom-thu {
    font-size: calc(12.5px * var(--ti-chu));
    font-weight: 800;
    color: var(--phu);
    margin: 6px 2px -2px;
  }
  .chon-dm {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chon-dm button {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    border: var(--day-vien) var(--kieu-vien) var(--vien);
    background: var(--mat);
    border-radius: 99px;
    padding: 6px 12px;
    min-height: 44px;
    font-weight: 600;
    font-size: calc(13.5px * var(--ti-chu));
    cursor: pointer;
  }
  .chon-dm button.chon {
    background: var(--chinh-nhat);
    border-color: var(--chinh);
  }
  .chon-dm i {
    width: 12px;
    height: 12px;
    border-radius: calc(4px * var(--ti-bo));
  }
  .dm-moi {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }
  .dm-moi .nut-phu {
    flex: none;
    width: 46px;
    padding: 0;
    font-size: calc(20px * var(--ti-chu));
  }
</style>
