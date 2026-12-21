<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from './lib/api';
  import { chooseShell, readDevOverride, type Shell } from './lib/shell';
  import type { AppStateInfo } from './lib/types';
  import App from './App.svelte';
  import MobileApp from './mobile/MobileApp.svelte';

  let { isDev = import.meta.env.DEV }: { isDev?: boolean } = $props();

  let shell = $state<Shell | null>(null);

  // On a cold start of a release build on Android the first call can arrive
  // before the core is ready, so a failure is retried before giving up.
  async function platform(): Promise<AppStateInfo['platform']> {
    for (let attempt = 1; ; attempt++) {
      try {
        return (await api.appState()).platform;
      } catch (e) {
        if (attempt === 20) throw e;
        await new Promise((r) => setTimeout(r, 100));
      }
    }
  }

  onMount(async () => {
    const override = readDevOverride(isDev);
    try {
      shell = chooseShell(await platform(), override);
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
