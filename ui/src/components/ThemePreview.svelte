<script lang="ts">
  import { loadPictures, lookVars, styleText } from '../lib/theme.svelte';
  import type { Look, ThemeArea, ThemeDevice } from '../lib/types';
  import AreaIcon from './AreaIcon.svelte';
  import ThemeBackdrop from './ThemeBackdrop.svelte';

  let { look, device }: { look: Look; device: ThemeDevice } = $props();

  $effect(() => loadPictures(look));

  const MENU: { area: ThemeArea; label: string; glyph: string }[] = [
    { area: 'actually-output', label: 'Actually Output', glyph: '◩' },
    { area: 'pomodoro', label: 'Pomodoro', glyph: '⏱' },
    { area: 'timetable', label: 'Lịch', glyph: '▦' },
    { area: 'diary', label: 'Nhật ký', glyph: '✎' }
  ];
</script>

<!-- The app's own classes with the look's variables on this box: what shows here is what applying gives. -->
<div
  class="xem-truoc {device}"
  data-id="cd-giao-dien-xem-truoc"
  role="img"
  aria-label="Xem trước giao diện {look.theme.meta.name}"
  style={styleText(lookVars(look))}
>
  <ThemeBackdrop {look} inside />
  <div class="menu" inert>
    {#each MENU as m, i (m.area)}
      <span class="muc-menu" class:dang-chon={i === 0}>
        <span class="bieu-tuong"><AreaIcon area={m.area} glyph={m.glyph} {look} /></span>
        <span class="nhan-muc">{m.label}</span>
      </span>
    {/each}
  </div>
  <div class="noi" inert>
    <div class="tieu-de-trang"><div><h1>Actually Output</h1><p class="mo-ta">Chỉ ghi việc có đầu ra.</p></div></div>
    <div class="the">
      <h3>Viết xong báo cáo tuần</h3>
      <p class="nho">Chữ phụ trông như thế này.</p>
      <div class="hang" style="margin-top:10px">
        <span class="nut">Hoàn thành</span>
        <span class="nut-phu">Để sau</span>
        <span class="chip chip-xanh">Đang làm</span>
      </div>
    </div>
    <div class="o-ma-tran mt-deadline"><b>Deadline</b><p class="goi-y-tha">Ô này đang trống</p></div>
  </div>
</div>

<style>
  .xem-truoc {
    position: relative;
    isolation: isolate;
    overflow: hidden;
    display: grid;
    border: 1.5px solid var(--vien-dam);
    border-radius: 16px;
    color: var(--chu);
    font-family: var(--font);
    font-size: calc(15px * var(--ti-chu));
    background: var(--nen);
  }
  .laptop {
    grid-template-columns: minmax(120px, 190px) 1fr;
  }
  .phone {
    width: min(320px, 100%);
    margin: 0 auto;
    grid-template-rows: 1fr auto;
    border-radius: 26px;
  }
  .menu {
    position: relative;
    padding: 14px 8px;
    background: var(--be-mat);
    border-right: var(--day-vien) var(--kieu-vien) var(--vien);
  }
  .phone .menu {
    order: 2;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    padding: 6px;
    border-right: 0;
    border-top: var(--day-vien) var(--kieu-vien) var(--vien);
  }
  .phone .menu .muc-menu {
    justify-content: center;
    padding: 10px 4px;
  }
  .phone .nhan-muc {
    display: none;
  }
  .noi {
    position: relative;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }
  .noi h1 {
    font-size: calc(21px * var(--ti-chu));
  }
  .noi .o-ma-tran {
    min-height: 0;
  }
  .noi .goi-y-tha {
    display: block;
  }
</style>
