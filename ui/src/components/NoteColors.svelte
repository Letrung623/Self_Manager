<script lang="ts">
  import { NOTE_LOOKS, noteStyle } from '../lib/noteLooks';

  let { value, onpick, onclose }: { value: string | null; onpick: (id: string | null) => void; onclose: () => void } =
    $props();

  const GROUPS: { title: string; options: { id: string | null; name: string }[] }[] = [
    { title: 'Màu', options: [{ id: null, name: 'Mặc định' }, ...NOTE_LOOKS.filter((l) => l.group === 'color')] },
    { title: 'Chủ đề', options: NOTE_LOOKS.filter((l) => l.group === 'theme') }
  ];
</script>

<div class="dau">
  <b id="gc-mau-tieu-de">Màu ghi chú</b>
  <button class="nut-icon" data-id="gc-mau-dong" aria-label="Đóng" onclick={onclose}>✕</button>
</div>
{#each GROUPS as g (g.title)}
  <fieldset>
    <legend class="nho">{g.title}</legend>
    <div class="luoi-mau">
      {#each g.options as o (o.id)}
        <label data-id="gc-mau-{o.id ?? 'mac-dinh'}">
          <input type="radio" name="gc-mau" checked={o.id === value} onchange={() => onpick(o.id)} />
          <span class="mau" style={noteStyle(o.id)} aria-hidden="true">Aa<i>✓</i></span>
          <span class="ten-mau">{o.name}</span>
        </label>
      {/each}
    </div>
  </fieldset>
{/each}

<style>
  .dau {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: 6px;
  }
  fieldset {
    margin: 0;
    padding: 0 6px 8px;
    border: 0;
    min-width: 0;
  }
  legend {
    padding: 0;
    font-weight: 700;
  }
  .luoi-mau {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
    margin-top: 6px;
  }
  label {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    text-align: center;
    cursor: pointer;
  }
  input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .mau {
    position: relative;
    display: grid;
    place-items: center;
    width: 100%;
    height: 48px;
    overflow: hidden;
    background: var(--be-mat);
    border: max(1.5px, var(--day-vien)) solid var(--vien-dam);
    border-radius: calc(var(--bo) / 1.5);
    font-weight: 700;
  }
  i {
    display: none;
    position: absolute;
    top: 3px;
    right: 3px;
    width: 18px;
    height: 18px;
    place-items: center;
    border-radius: 50%;
    background: var(--chinh);
    color: var(--tren-chinh);
    font-size: 12px;
    font-style: normal;
    line-height: 1;
  }
  input:checked + .mau {
    outline: 3px solid var(--chinh);
    outline-offset: 1px;
  }
  input:checked + .mau i {
    display: grid;
  }
  input:checked ~ .ten-mau {
    font-weight: 700;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  input:focus-visible + .mau {
    outline: 3px dashed var(--chu);
    outline-offset: 2px;
  }
  .ten-mau {
    font-size: calc(12px * var(--ti-chu));
    line-height: 1.3;
  }
</style>
