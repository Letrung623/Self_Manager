<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from './lib/api';
  import { chooseShell, readDevOverride, type Shell } from './lib/shell';
  import App from './App.svelte';
  import MobileApp from './mobile/MobileApp.svelte';

  let { isDev = import.meta.env.DEV }: { isDev?: boolean } = $props();

  let shell = $state<Shell | null>(null);

  onMount(async () => {
    const override = readDevOverride(isDev);
    try {
      shell = chooseShell((await api.appState()).platform, override);
    } catch {
      // The desktop shell reports the error itself.
      shell = override ? 'mobile' : 'desktop';
    }
  });
</script>

{#if shell === 'mobile'}
  <MobileApp />
{:else if shell === 'desktop'}
  <App />
{/if}
