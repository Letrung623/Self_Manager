<script lang="ts">
  import choices from '../lib/themeChoices.json';
  import { FONTS, STICKERS } from '../lib/theme.svelte';
  import { AREA_ICONS, ICONS } from '../lib/themeIcons';
  import type { Theme, ThemeArea, ThemeImage, ThemeSlot } from '../lib/types';

  /** Every change goes out as a whole theme; the parent has the core check it. */
  let { theme, images, onChange }: { theme: Theme; images: ThemeImage[]; onChange: (t: Theme) => void } = $props();

  const COLORS: [keyof Theme['colors'], string][] = [
    ['background', 'Nền'],
    ['surface', 'Thẻ'],
    ['primary', 'Màu chính'],
    ['accent', 'Nhấn'],
    ['text', 'Chữ'],
    ['text_muted', 'Chữ phụ'],
    ['danger', 'Cảnh báo'],
    ['success', 'Thành công']
  ];
  const PATTERNS: Record<string, string> = {
    none: 'Không', dots: 'Chấm', grid: 'Kẻ ô', stars: 'Sao', hearts: 'Trái tim', scanlines: 'Sọc màn hình'
  };
  const AREAS: Record<ThemeArea, string> = {
    'actually-output': 'Actually Output', pomodoro: 'Pomodoro', timetable: 'Thời khóa biểu', roadmap: 'Lộ trình',
    goals: 'Mục tiêu', diary: 'Nhật ký', settings: 'Cài đặt', more: 'Thêm (điện thoại)'
  };
  const SLOTS: Record<ThemeSlot, string> = {
    top_left: 'Cạnh tên trang', top_right: 'Góc phải trên', header: 'Thanh trên cùng',
    bottom_right: 'Góc phải dưới', empty_state: 'Chỗ đang trống'
  };

  let area = $state<ThemeArea>('actually-output');

  function edit(change: (t: Theme) => void) {
    const next: Theme = $state.snapshot(theme);
    change(next);
    onChange(next);
  }

  const value = (e: Event) => (e.currentTarget as HTMLInputElement | HTMLSelectElement).value;
  const number = (e: Event) => Number(value(e));
  const checked = (e: Event) => (e.currentTarget as HTMLInputElement).checked;
  const at = (slot: string) => theme.decorations.find((d) => d.slot === slot);

  function decorate(slot: ThemeSlot, what: string) {
    edit((t) => {
      const old = t.decorations.find((d) => d.slot === slot);
      t.decorations = t.decorations.filter((d) => d.slot !== slot);
      if (!what) return;
      const [kind, id] = [what.slice(0, what.indexOf('=')), what.slice(what.indexOf('=') + 1)];
      t.decorations.push({
        slot,
        image: kind === 'image' ? id : null,
        sticker: kind === 'sticker' ? id : null,
        size: old?.size ?? 64,
        opacity: old?.opacity ?? 1
      });
    });
  }

  function resize(slot: ThemeSlot, key: 'size' | 'opacity', n: number) {
    edit((t) => {
      const d = t.decorations.find((x) => x.slot === slot);
      if (d) d[key] = n;
    });
  }
</script>

{#snippet slider(id: string, label: string, val: number, min: number, max: number, step: number, set: (n: number) => void)}
  <label class="o-chinh">
    <span>{label} <b>{val}</b></span>
    <input type="range" {min} {max} {step} value={val} data-id="cd-gd-{id}" onchange={(e) => set(number(e))} />
  </label>
{/snippet}

{#snippet pick(id: string, label: string, val: string, options: [string, string][], set: (s: string) => void)}
  <label class="o-chinh">
    <span>{label}</span>
    <select class="o-dien" value={val} data-id="cd-gd-{id}" onchange={(e) => set(value(e))}>
      {#each options as [v, text] (v)}<option value={v}>{text}</option>{/each}
    </select>
  </label>
{/snippet}

<div class="bo-chinh" data-id="cd-giao-dien-chinh-tay">
  <h3>Màu</h3>
  <div class="luoi-chinh">
    {#each COLORS as [key, label] (key)}
      <label class="o-chinh mau">
        <input type="color" value={theme.colors[key].toLowerCase()} data-id="cd-gd-mau-{key}" onchange={(e) => edit((t) => (t.colors[key] = value(e)))} />
        <span>{label}</span>
      </label>
    {/each}
  </div>
  <p class="nho">Chữ khó đọc trên nền sẽ tự được chỉnh đậm hoặc nhạt hơn.</p>

  <h3>Nền trang</h3>
  <div class="luoi-chinh">
    {@render pick('nen', 'Kiểu nền', theme.background.kind, [['color', 'Một màu'], ['gradient', 'Chuyển màu'], ...(images.length ? [['image', 'Ảnh của tôi'] as [string, string]] : [])], (s) =>
      edit((t) => {
        t.background.kind = s as Theme['background']['kind'];
        if (s === 'image') t.background.image ??= images[0]?.id ?? null;
      }))}
    {#if theme.background.kind === 'gradient'}
      <label class="o-chinh mau">
        <input type="color" value={theme.background.gradient_to.toLowerCase()} data-id="cd-gd-chuyen-mau" onchange={(e) => edit((t) => (t.background.gradient_to = value(e)))} />
        <span>Chuyển sang màu</span>
      </label>
    {:else if theme.background.kind === 'image'}
      {@render pick('anh-nen', 'Ảnh nền', theme.background.image ?? '', images.map((i) => [i.id, i.name]), (s) => edit((t) => (t.background.image = s)))}
      {@render slider('lop-phu', 'Lớp phủ', theme.background.overlay, 0, 1, 0.05, (n) => edit((t) => (t.background.overlay = n)))}
    {/if}
    {@render pick('hoa-tiet', 'Họa tiết', theme.background.pattern, choices.patterns.map((p) => [p, PATTERNS[p] ?? p]), (s) => edit((t) => (t.background.pattern = s)))}
  </div>

  <h3>Chữ và khung</h3>
  <div class="luoi-chinh">
    {@render pick('font', 'Font', theme.typography.font, Object.entries(FONTS).map(([id, f]) => [id, f.label]), (s) => edit((t) => (t.typography.font = s)))}
    {@render slider('co-chu', 'Cỡ chữ', theme.typography.base_size, 13, 17, 0.5, (n) => edit((t) => (t.typography.base_size = n)))}
    {@render slider('do-dam', 'Độ đậm tiêu đề', theme.typography.heading_weight, 500, 800, 100, (n) => edit((t) => (t.typography.heading_weight = n)))}
    {@render slider('bo-goc', 'Bo góc', theme.shape.radius, 0, 24, 1, (n) => edit((t) => (t.shape.radius = n)))}
    {@render slider('vien', 'Độ dày viền', theme.shape.border_width, 0, 3, 0.5, (n) => edit((t) => (t.shape.border_width = n)))}
    {@render pick('kieu-vien', 'Kiểu viền', theme.shape.border_style, [['solid', 'Liền'], ['dashed', 'Đứt'], ['dotted', 'Chấm']], (s) => edit((t) => (t.shape.border_style = s as Theme['shape']['border_style'])))}
    {@render pick('bong', 'Bóng', theme.shape.shadow, [['none', 'Không'], ['soft', 'Nhẹ'], ['glow', 'Phát sáng']], (s) => edit((t) => (t.shape.shadow = s as Theme['shape']['shadow'])))}
  </div>

  <h3>Biểu tượng</h3>
  <div class="luoi-chinh">
    {@render pick('bo-icon', 'Bộ biểu tượng', theme.icons.set, [['classic', 'Gốc của app'], ['lucide', 'Nét mảnh (Lucide)']], (s) => edit((t) => (t.icons.set = s as Theme['icons']['set'])))}
  </div>
  {#if theme.icons.set === 'lucide'}
    <div class="luoi-chinh">
      {@render pick('icon-cho', 'Đổi biểu tượng của', area, Object.entries(AREAS), (s) => (area = s as ThemeArea))}
    </div>
    <div class="bang-icon" role="group" aria-label="Biểu tượng của {AREAS[area]}">
      {#each choices.icons as name (name)}
        {@const on = (theme.icons.areas[area] ?? AREA_ICONS[area]) === name}
        <button type="button" class:chon={on} aria-pressed={on} aria-label={name} title={name} data-id="cd-gd-icon-{name}" onclick={() => edit((t) => (t.icons.areas[area] = name))}>
          <svg viewBox="0 0 24 24" aria-hidden="true">{@html ICONS[name]}</svg>
        </button>
      {/each}
    </div>
  {/if}

  <h3>Trang trí</h3>
  {#each Object.entries(SLOTS) as [slot, label] (slot)}
    {@const d = at(slot)}
    <div class="luoi-chinh">
      {@render pick(
        `trang-tri-${slot}`,
        label,
        d?.image ? `image=${d.image}` : d?.sticker ? `sticker=${d.sticker}` : '',
        [
          ['', 'Không có'],
          ...images.map((i): [string, string] => [`image=${i.id}`, `Ảnh: ${i.name}`]),
          ...Object.entries(STICKERS).map(([id, emoji]): [string, string] => [`sticker=${id}`, emoji])
        ],
        (s) => decorate(slot as ThemeSlot, s)
      )}
      {#if d}
        {@render slider(`co-${slot}`, 'Cỡ', d.size, 24, 160, 4, (n) => resize(slot as ThemeSlot, 'size', n))}
        {@render slider(`mo-${slot}`, 'Độ rõ', d.opacity, 0.1, 1, 0.1, (n) => resize(slot as ThemeSlot, 'opacity', n))}
      {/if}
    </div>
  {/each}

  <h3>Hiệu ứng</h3>
  <div class="luoi-chinh">
    {@render pick('muc-do', 'Mức độ', theme.effects.level, [['none', 'Tắt'], ['subtle', 'Nhẹ'], ['lively', 'Sống động']], (s) => edit((t) => (t.effects.level = s as Theme['effects']['level'])))}
    <label class="o-tick-hang"><input type="checkbox" class="o-tick" checked={theme.effects.sparkle} data-id="cd-gd-lap-lanh" onchange={(e) => edit((t) => {
      t.effects.sparkle = checked(e);
      if (t.effects.sparkle && t.effects.level === 'none') t.effects.level = 'subtle';
    })} /> Lấp lánh</label>
    <label class="o-tick-hang"><input type="checkbox" class="o-tick" checked={theme.effects.cursor_blink} data-id="cd-gd-con-tro" onchange={(e) => edit((t) => {
      t.effects.cursor_blink = checked(e);
      if (t.effects.cursor_blink && t.effects.level === 'none') t.effects.level = 'subtle';
    })} /> Con trỏ nhấp nháy</label>
  </div>
</div>

<style>
  .bo-chinh {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-top: 12px;
  }
  .bo-chinh h3 {
    margin-top: 6px;
  }
  .luoi-chinh {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 10px;
    align-items: end;
  }
  .o-chinh {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: calc(13px * var(--ti-chu));
    min-width: 0;
  }
  .o-chinh.mau {
    flex-direction: row;
    align-items: center;
    gap: 8px;
  }
  .o-chinh.mau input {
    width: 44px;
    height: 36px;
    padding: 2px;
    border: 1.5px solid var(--vien-dam);
    border-radius: 8px;
    background: var(--be-mat);
    cursor: pointer;
    flex: none;
  }
  .o-chinh input[type='range'] {
    width: 100%;
    accent-color: var(--chinh);
    min-height: 32px;
  }
  .bang-icon {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .bang-icon button {
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
    padding: 0;
    border: 1px solid var(--vien);
    border-radius: calc(10px * var(--ti-bo));
    background: var(--be-mat);
    cursor: pointer;
  }
  .bang-icon button.chon {
    background: var(--chinh);
    border-color: var(--chinh);
    color: var(--tren-chinh);
  }
  .bang-icon svg {
    width: 22px;
    height: 22px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .o-tick-hang {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 40px;
    cursor: pointer;
  }
</style>
