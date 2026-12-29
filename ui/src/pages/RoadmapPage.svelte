<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { formatMinutesText, weekdayLabel } from '../lib/format';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { Category, RoadmapItem, Settings, TimeFigures } from '../lib/types';
  import { fadeOut } from '../lib/motion';

  let {
    onNavigateSettings
  }: {
    onNavigateSettings?: () => void;
  } = $props();

  let items = $state<RoadmapItem[]>([]);
  let figures = $state<TimeFigures>({
    total_min: 4865,
    fixed_min: 0,
    roadmap_min: 0,
    free_min: 4865
  });
  let categories = $state<Category[]>([]);
  let settings = $state<Settings | null>(null);

  let dialogOpen = $state(false);
  let editId = $state<string | null>(null);
  let fTitle = $state('');
  let fPriority = $state(2);
  let fMinutes = $state(120);
  let fError = $state('');

  export async function reload() {
    try {
      const [rm, catRes, s] = await Promise.all([
        api.roadmapList(),
        api.categoryList(),
        api.settingsGet()
      ]);
      items = rm.items;
      figures = rm.figures;
      categories = catRes.categories;
      settings = s;
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  export function openNewWithTitle(title = '') {
    editId = null;
    fTitle = title;
    fPriority = 2;
    fMinutes = 120;
    fError = '';
    dialogOpen = true;
  }

  function openEdit(item: RoadmapItem) {
    editId = item.id;
    fTitle = item.title;
    fPriority = item.priority;
    fMinutes = item.session_minutes;
    fError = '';
    dialogOpen = true;
  }

  onMount(() => {
    reload();
    let unlisten: (() => void) | null = null;
    api.onEvent('data_changed', () => reload()).then((u) => (unlisten = u));
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') dialogOpen = false;
    };
    window.addEventListener('keydown', onKey);
    return () => {
      unlisten?.();
      window.removeEventListener('keydown', onKey);
    };
  });

  async function saveItem() {
    fError = '';
    try {
      const res = await api.roadmapSave({
        ...(editId ? { id: editId } : {}),
        title: fTitle,
        priority: Number(fPriority),
        session_minutes: Number(fMinutes)
      });
      dialogOpen = false;
      const p = res.placement;
      if (p.placed.length === 0 && p.missing > 0) {
        showToast('Lịch của bạn đã full');
      } else if (p.placed.length > 0 && p.missing > 0) {
        const slotsStr = p.placed.map((s) => `${weekdayLabel(s.weekday)} ${s.start}–${s.end}`).join(', ');
        showToast(`Đã thêm: ${slotsStr}. Còn thiếu ${p.missing} buổi vì lịch đã full`, 4000);
      } else if (p.placed.length > 0) {
        const slotsStr = p.placed.map((s) => `${weekdayLabel(s.weekday)} ${s.start}–${s.end}`).join(', ');
        showToast(`Đã thêm: ${slotsStr}`);
      } else {
        showToast('Đã cập nhật lộ trình');
      }
      await reload();
    } catch (e) {
      fError = errorMessage(e);
    }
  }

  async function placeAgain(item: RoadmapItem) {
    try {
      const p = await api.roadmapPlace(item.id);
      if (p.placed.length === 0 && p.missing > 0) {
        showToast('Lịch của bạn đã full');
      } else if (p.placed.length > 0 && p.missing > 0) {
        const slotsStr = p.placed.map((s) => `${weekdayLabel(s.weekday)} ${s.start}–${s.end}`).join(', ');
        showToast(`Đã thêm: ${slotsStr}. Còn thiếu ${p.missing} buổi vì lịch đã full`, 4000);
      } else if (p.placed.length > 0) {
        const slotsStr = p.placed.map((s) => `${weekdayLabel(s.weekday)} ${s.start}–${s.end}`).join(', ');
        showToast(`Đã thêm: ${slotsStr}`);
      }
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function deleteItem() {
    if (!editId) return;
    const id = editId;
    const title = fTitle;
    askConfirm({
      title: 'Xóa việc dài hạn',
      body: `Xóa “${title}” và các buổi 🧭 của việc này trên mọi thời khóa biểu?`,
      onConfirm: async () => {
        await api.roadmapDelete(id);
        dialogOpen = false;
        showToast('Đã xóa việc dài hạn');
        await reload();
      }
    });
  }

  function twoLetters(title: string): string {
    const clean = title.trim();
    return clean.slice(0, 2) || '🧭';
  }

  function priorityLabel(p: number): string {
    if (p === 1) return 'Ít quan trọng';
    if (p === 2) return 'Quan trọng';
    return 'Rất quan trọng';
  }

  function priorityColorClass(p: number): string {
    if (p === 1) return 'chu-dm-9';
    if (p === 2) return 'chu-dm-6';
    return 'chu-dm-5';
  }

  const fixedPct = $derived(figures.total_min > 0 ? (figures.fixed_min / figures.total_min) * 100 : 0);
  const roadmapPct = $derived(figures.total_min > 0 ? (figures.roadmap_min / figures.total_min) * 100 : 0);
  const anyMissing = $derived(items.some((i) => i.missing > 0));
</script>

<section data-page data-id="trang-lo-trinh" data-feature="lo-trinh">
  <div class="trang">
    <div class="tieu-de-trang">
      <div>
        <h1>Lộ trình dài hạn</h1>
        <p class="mo-ta">Những việc không có quái vật Deadline. App tự tìm ô trống trong thời khóa biểu để ép tiến độ mỗi tuần.</p>
      </div>
      <button
        class="nut"
        data-id="nut-them-lo-trinh"
        onclick={() => openNewWithTitle('')}
      >+ Thêm việc dài hạn</button>
    </div>

    <div class="lo-trinh-bo-cuc">
      <div class="luoi" data-id="danh-sach-lo-trinh" data-feature="lo-trinh">
        {#each items as item (item.id)}
          {@const cat = categories.find((c) => c.id === item.category_id)}
          <div class="the the-lo-trinh" data-id={item.id}>
            <div class="bieu-lon dm-{cat?.color ?? 6}">{twoLetters(item.title)}</div>
            <div class="noi">
              <div class="hang-gian">
                <h2>{item.title}</h2>
                <button class="nut-icon" onclick={() => openEdit(item)}>✎</button>
              </div>
              <div class="hang nho">
                <span class="muc-uu-tien">
                  {#each [1, 2, 3] as b}<i class:bat={item.priority >= b}></i>{/each}
                </span>
                <b class={priorityColorClass(item.priority)}>{priorityLabel(item.priority)}</b>
                · {item.priority} buổi/tuần · {item.session_minutes} phút/buổi
              </div>
              <div class="cac-buoi-xep">
                {#each item.slots as slot (slot.event_id)}
                  <span class="buoi-xep">🧭 {weekdayLabel(slot.weekday)} · {slot.start}–{slot.end}</span>
                {/each}
                {#if item.missing > 0}
                  <span class="chip chip-do">Thiếu {item.missing} buổi</span>
                  <button class="nut-nho" onclick={() => placeAgain(item)}>Xếp lại</button>
                {/if}
              </div>
            </div>
          </div>
        {/each}
        {#if items.length === 0}
          <div class="the o-rong"><p class="mo-ta">Chưa có việc dài hạn nào. Bấm “+ Thêm việc dài hạn” để bắt đầu.</p></div>
        {/if}
      </div>

      <aside class="the" data-id="quy-gio-trong" data-feature="lo-trinh">
        <h3>Quỹ giờ trong tuần</h3>
        <p class="nho" style="margin:4px 0 12px">
          {settings?.night_enabled ? 'Tính trên buổi Sáng, Chiều, Tối, Khuya.' : 'Tính trên buổi Sáng, Chiều, Tối.'}
        </p>
        <div class="thanh-quy-gio">
          <span class="dm-1" style="width:{fixedPct.toFixed(1)}%"></span>
          <span class="dm-6" style="width:{roadmapPct.toFixed(1)}%"></span>
        </div>
        <div style="display:flex;flex-direction:column;gap:8px;margin-top:14px;font-size:calc(13.5px * var(--ti-chu))">
          <div class="hang-gian"><span class="hang" style="gap:7px"><span class="cham dm-1"></span>Lịch cố định</span><b>{formatMinutesText(figures.fixed_min)}</b></div>
          <div class="hang-gian"><span class="hang" style="gap:7px"><span class="cham dm-6"></span>Lộ trình đã xếp</span><b>{formatMinutesText(figures.roadmap_min)}</b></div>
          <div class="hang-gian"><span class="hang" style="gap:7px"><span class="cham" style="background:var(--be-mat-2);border:1px solid var(--vien-dam)"></span>Còn trống</span><b>{formatMinutesText(figures.free_min)}</b></div>
        </div>
        {#if anyMissing}
          <div class="canh-bao-full" style="margin-top:14px" data-id="vi-du-full">
            ⚠ Lịch của bạn đã full, một số buổi chưa xếp được.
          </div>
        {/if}
        <button
          class="nut-nho"
          style="margin-top:8px"
          data-id="nut-mo-rong-gio"
          onclick={() => onNavigateSettings?.()}
        >Bật Buổi khuya trong Cài đặt →</button>
        <hr style="border:0;border-top:1px solid var(--vien);margin:16px 0">
        <h3 style="margin-bottom:8px">Mức ưu tiên</h3>
        <div class="nho" style="display:flex;flex-direction:column;gap:6px">
          <span class="hang"><span class="muc-uu-tien"><i class="bat"></i><i></i><i></i></span> Ít quan trọng · 1 buổi/tuần</span>
          <span class="hang"><span class="muc-uu-tien"><i class="bat"></i><i class="bat"></i><i></i></span> Quan trọng · 2 buổi/tuần</span>
          <span class="hang"><span class="muc-uu-tien"><i class="bat"></i><i class="bat"></i><i class="bat"></i></span> Rất quan trọng · 3 buổi/tuần</span>
        </div>
      </aside>
    </div>
  </div>
</section>

{#if dialogOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-them-lo-trinh">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-them-lo-trinh-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-them-lo-trinh-tieu-de">{editId ? 'Sửa việc dài hạn' : 'Thêm việc dài hạn'}</h2>
        <button class="nut-icon" data-id="o-them-lo-trinh-dong" onclick={() => (dialogOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="nhom-o">
          <label class="nhan-o" for="lt-o-ten">Tên việc</label>
          <input id="lt-o-ten" class="o-dien" placeholder="Ví dụ: Học Docker cho DevOps" data-id="lt-o-ten" bind:value={fTitle} />
        </div>
        <div class="nhom-o">
          <span class="nhan-o">Mức ưu tiên</span>
          <div class="chon-uu-tien" data-id="lt-o-uu-tien">
            <label>
              <input type="radio" name="ut" checked={fPriority === 1} onchange={() => (fPriority = 1)} data-id="lt-ut-1" />
              <span class="muc-uu-tien"><i class="bat"></i><i></i><i></i></span>
              <b>Ít quan trọng</b>
              <span class="nho">1 buổi/tuần</span>
            </label>
            <label>
              <input type="radio" name="ut" checked={fPriority === 2} onchange={() => (fPriority = 2)} data-id="lt-ut-2" />
              <span class="muc-uu-tien"><i class="bat"></i><i class="bat"></i><i></i></span>
              <b>Quan trọng</b>
              <span class="nho">2 buổi/tuần</span>
            </label>
            <label>
              <input type="radio" name="ut" checked={fPriority === 3} onchange={() => (fPriority = 3)} data-id="lt-ut-3" />
              <span class="muc-uu-tien"><i class="bat"></i><i class="bat"></i><i class="bat"></i></span>
              <b>Rất quan trọng</b>
              <span class="nho">3 buổi/tuần</span>
            </label>
          </div>
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="lt-o-thoi-luong">Thời lượng mỗi buổi (phút)</label>
          <input id="lt-o-thoi-luong" type="number" class="o-dien" min="30" max="240" step="15" data-id="lt-o-thoi-luong" bind:value={fMinutes} />
        </div>
        <p class="nho">App chọn ngẫu nhiên ô trống trong thời khóa biểu. Xếp xong bạn vẫn đổi giờ được ở bước Chỉnh sửa.</p>
        {#if fError}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{fError}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        {#if editId}
          <button class="nut-phu nut-nguy" style="margin-right:auto" onclick={deleteItem}>Xóa</button>
        {/if}
        <button class="nut-phu" data-id="lt-o-huy" onclick={() => (dialogOpen = false)}>Hủy</button>
        <button class="nut" data-id="lt-o-xep-lich" onclick={saveItem}>🧭 Xếp lịch</button>
      </div>
    </div>
  </div>
{/if}
