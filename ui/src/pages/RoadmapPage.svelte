<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, onEvents } from '../lib/api';
  import Dialog from '../components/Dialog.svelte';
  import TextField from '../lib/TextField.svelte';
  import { formatMinutesText, slotsText, weekdayLabel } from '../lib/format';
  import { askConfirm, orToast, showToast } from '../lib/uiState.svelte';
  import type { Category, Placement, RoadmapItem, Settings, TimeFigures } from '../lib/types';

  let {
    onNavigateSettings
  }: {
    onNavigateSettings?: () => void;
  } = $props();

  const PRIORITIES = [
    { value: 1, label: 'Ít quan trọng', color: 'chu-dm-9' },
    { value: 2, label: 'Quan trọng', color: 'chu-dm-6' },
    { value: 3, label: 'Rất quan trọng', color: 'chu-dm-5' }
  ];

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
    await orToast(async () => {
      const [rm, catRes, s] = await Promise.all([
        api.roadmapList(),
        api.categoryList(),
        api.settingsGet()
      ]);
      items = rm.items;
      figures = rm.figures;
      categories = catRes.categories;
      settings = s;
    });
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
    return onEvents({ data_changed: reload });
  });

  async function saveItem() {
    fError = '';
    try {
      const res = await api.roadmapSave({
        id: editId ?? undefined,
        title: fTitle,
        priority: Number(fPriority),
        session_minutes: Number(fMinutes)
      });
      dialogOpen = false;
      if (!showPlacement(res.placement)) showToast('Đã cập nhật lộ trình');
      await reload();
    } catch (e) {
      fError = errorMessage(e);
    }
  }

  function showPlacement({ placed, missing }: Placement): boolean {
    if (placed.length) {
      const added = `Đã thêm: ${slotsText(placed)}`;
      if (missing > 0) showToast(`${added}. Còn thiếu ${missing} buổi vì lịch đã full`, 4000);
      else showToast(added);
    } else if (missing > 0) showToast('Lịch của bạn đã full');
    return placed.length > 0 || missing > 0;
  }

  const placeAgain = (item: RoadmapItem) =>
    orToast(async () => {
      showPlacement(await api.roadmapPlace(item.id));
      await reload();
    });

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

  const widthOfWeek = (minutes: number) =>
    `width:${(figures.total_min > 0 ? (minutes / figures.total_min) * 100 : 0).toFixed(1)}%`;
  const anyMissing = $derived(items.some((i) => i.missing > 0));
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (dialogOpen = false)} />

{#snippet bars(priority: number)}
  <span class="muc-uu-tien">
    {#each PRIORITIES as { value }}<i class:bat={priority >= value}></i>{/each}
  </span>
{/snippet}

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
          {@const { label, color } = PRIORITIES[item.priority - 1]}
          <div class="the the-lo-trinh" data-id={item.id}>
            <div class="bieu-lon dm-{cat?.color ?? 6}">{item.title.trim().slice(0, 2) || '🧭'}</div>
            <div class="noi">
              <div class="hang-gian">
                <h2>{item.title}</h2>
                <button class="nut-icon" onclick={() => openEdit(item)}>✎</button>
              </div>
              <div class="hang nho">
                {@render bars(item.priority)}
                <b class={color}>{label}</b>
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
          <span class="dm-1" style={widthOfWeek(figures.fixed_min)}></span>
          <span class="dm-6" style={widthOfWeek(figures.roadmap_min)}></span>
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
          {#each PRIORITIES as { value, label }}
            <span class="hang">{@render bars(value)} {label} · {value} buổi/tuần</span>
          {/each}
        </div>
      </aside>
    </div>
  </div>
</section>

{#if dialogOpen}
  <Dialog id="o-them-lo-trinh" title={editId ? 'Sửa việc dài hạn' : 'Thêm việc dài hạn'} closeId="o-them-lo-trinh-dong" onClose={() => (dialogOpen = false)}>
    <TextField id="lt-o-ten" label="Tên việc" placeholder="Ví dụ: Học Docker cho DevOps" bind:value={fTitle} />
    <div class="nhom-o">
      <span class="nhan-o">Mức ưu tiên</span>
      <div class="chon-uu-tien" data-id="lt-o-uu-tien">
        {#each PRIORITIES as { value, label }}
          <label>
            <input type="radio" name="ut" checked={fPriority === value} onchange={() => (fPriority = value)} data-id="lt-ut-{value}" />
            {@render bars(value)}
            <b>{label}</b>
            <span class="nho">{value} buổi/tuần</span>
          </label>
        {/each}
      </div>
    </div>
    <TextField id="lt-o-thoi-luong" label="Thời lượng mỗi buổi (phút)" type="number" min="30" max="240" step="15" bind:value={fMinutes} />
    <p class="nho">App chọn ngẫu nhiên ô trống trong thời khóa biểu. Xếp xong bạn vẫn đổi giờ được ở bước Chỉnh sửa.</p>
    {#if fError}
      <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{fError}</p>
    {/if}
    {#snippet footer()}
      {#if editId}
        <button class="nut-phu nut-nguy" style="margin-right:auto" onclick={deleteItem}>Xóa</button>
      {/if}
      <button class="nut-phu" data-id="lt-o-huy" onclick={() => (dialogOpen = false)}>Hủy</button>
      <button class="nut" data-id="lt-o-xep-lich" onclick={saveItem}>🧭 Xếp lịch</button>
    {/snippet}
  </Dialog>
{/if}
