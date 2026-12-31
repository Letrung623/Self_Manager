<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  let {
    id,
    label,
    value = $bindable(),
    ...input
  }: HTMLInputAttributes & { id: string; label: string } = $props();
</script>

<div class="nhom-o">
  <label class="nhan-o" for={id}>{label}</label>
  <input {id} class="o-dien" data-id={id} bind:value {...input} />
</div>
