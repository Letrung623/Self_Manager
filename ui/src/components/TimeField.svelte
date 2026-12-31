<script lang="ts">
  // <input type="time"> shows AM/PM when the computer's region does, and a page cannot change that.
  let { value = $bindable(), label, id }: { value: string; label: string; id: string } = $props();

  const two = (n: number) => String(n).padStart(2, '0');
  const HOURS = Array.from({ length: 24 }, (_, h) => two(h));
  const FIVES = Array.from({ length: 12 }, (_, i) => two(i * 5));

  const hour = $derived(value.slice(0, 2));
  const minute = $derived(value.slice(3, 5));
  const minutes = $derived(FIVES.includes(minute) ? FIVES : [...FIVES, minute].sort());
</script>

<div class="o-gio" role="group" aria-label={label} data-id={id}>
  <select class="o-dien" aria-label="Giờ" data-id="{id}-gio" value={hour} onchange={(e) => (value = `${e.currentTarget.value}:${minute}`)}>
    {#each HOURS as h}<option value={h}>{h}</option>{/each}
  </select>
  <b aria-hidden="true">:</b>
  <select class="o-dien" aria-label="Phút" data-id="{id}-phut" value={minute} onchange={(e) => (value = `${hour}:${e.currentTarget.value}`)}>
    {#each minutes as m}<option value={m}>{m}</option>{/each}
  </select>
</div>

<style>
  .o-gio {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  select {
    flex: 1;
    min-width: 0;
    min-height: 44px;
    font-variant-numeric: tabular-nums;
  }
</style>
