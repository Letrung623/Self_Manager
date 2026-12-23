<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import type { DiaryStatus } from '../lib/types';
  import AreaIcon from '../components/AreaIcon.svelte';
  import { MORE_PAGES, type MorePage } from './route';

  let { onOpen }: { onOpen: (page: MorePage) => void } = $props();

  let lines = $state<Record<MorePage, string>>({
    'muc-tieu': 'Năm → 3 tháng → tuần',
    'lo-trinh': 'Tự xếp vào ô trống trong lịch',
    'nhat-ky': 'Khóa bằng mã PIN 6 số',
    'cai-dat': 'Thưởng phạt, buổi khuya, PIN, đồng bộ, AI, sao lưu'
  });

  const DIARY_LINE: Record<DiaryStatus['state'], string> = {
    none: 'Chưa tạo mã PIN',
    locked: 'Đang khóa',
    unlocked: 'Đang mở',
    needs_recovery: 'Cần mã khôi phục',
    needs_unify: 'Cần gộp nhật ký hai máy'
  };

  onMount(async () => {
    const [goals, roadmap, diary] = await Promise.allSettled([
      api.goalTree(),
      api.roadmapList(),
      api.diaryStatus()
    ]);
    if (goals.status === 'fulfilled') {
      const all = goals.value.goals;
      const years = all.filter((g) => g.level === 'year').length;
      const weeks = all.filter((g) => g.level === 'week').length;
      lines['muc-tieu'] = `${years} mục tiêu năm · ${weeks} mục tiêu tuần`;
    }
    if (roadmap.status === 'fulfilled') {
      const items = roadmap.value.items;
      const placed = items.reduce((n, it) => n + it.slots.length, 0);
      lines['lo-trinh'] = `${items.length} việc · ${placed} buổi đã xếp tuần này`;
    }
    if (diary.status === 'fulfilled') lines['nhat-ky'] = DIARY_LINE[diary.value.state];
  });
</script>

<section class="trang-dt" data-page data-id="trang-them" data-feature="chung">
  <div class="tieu-de"><h1>Thêm</h1><p>Những trang mở ít hơn.</p></div>
  <div class="luoi-them">
    {#each MORE_PAGES as p (p.page)}
      <button class="o-them" data-id="di-{p.page}" onclick={() => onOpen(p.page)}>
        <span class="ic" style="background:{p.tint}"><AreaIcon area={p.area} glyph={p.icon} /></span>
        <span class="chu"><b>{p.label}</b><span>{lines[p.page]}</span></span>
      </button>
    {/each}
  </div>
</section>

<style>
  .trang-dt {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .luoi-them {
    display: grid;
    gap: 10px;
  }
  .o-them {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    text-align: left;
    background: var(--mat);
    border: var(--day-vien) var(--kieu-vien) var(--vien);
    border-radius: calc(16px * var(--ti-bo));
    padding: 14px;
    cursor: pointer;
  }
  .o-them::after {
    content: '›';
    margin-left: auto;
    font-size: calc(24px * var(--ti-chu));
    color: var(--nhat);
  }
  .ic {
    width: 46px;
    height: 46px;
    border-radius: calc(14px * var(--ti-bo));
    display: grid;
    place-items: center;
    font-size: calc(21px * var(--ti-chu));
    flex: none;
  }
  .chu b {
    display: block;
    font-size: calc(15px * var(--ti-chu));
  }
  .chu span {
    font-size: calc(12.5px * var(--ti-chu));
    color: var(--phu);
  }
</style>
