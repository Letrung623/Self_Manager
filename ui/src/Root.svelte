<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from './lib/api';
  import { chooseShell, readDevOverride, type Shell } from './lib/shell';
  import { isResetShortcut, loadTheme, paint, resetTheme, themeState } from './lib/theme.svelte';
  import { floatingNote } from './lib/noteWindow';
  import { showToast } from './lib/uiState.svelte';
  import type { AppStateInfo } from './lib/types';
  import ThemeBackdrop from './components/ThemeBackdrop.svelte';
  import App from './App.svelte';
  import NoteWindow from './NoteWindow.svelte';
  import MobileApp from './mobile/MobileApp.svelte';

  let { isDev = import.meta.env.DEV }: { isDev?: boolean } = $props();

  let shell = $state<Shell | null>(null);
  const floating = floatingNote(window.location.search);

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

  $effect(() => paint(themeState.look));

  async function onKey(e: KeyboardEvent) {
    if (!isResetShortcut(e)) return;
    e.preventDefault();
    try {
      await resetTheme();
      showToast('Đã khôi phục giao diện mặc định');
    } catch (err) {
      showToast(errorMessage(err));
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
    themeState.device = shell === 'mobile' ? 'phone' : 'laptop';
    await loadTheme();
    // A theme can also arrive from the other device.
    void api.onEvent('data_changed', () => void loadTheme());
  });
</script>

<svelte:window onkeydown={onKey} />

{#if themeState.look && !floating}
  <ThemeBackdrop look={themeState.look} />
{/if}

{#if shell && floating}
  <NoteWindow note={floating} />
{:else if shell === 'mobile'}
  <MobileApp />
{:else if shell === 'desktop'}
  <App />
{/if}
