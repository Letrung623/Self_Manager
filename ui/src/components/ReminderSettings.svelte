<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, type BackgroundStatus } from '../lib/api';
  import { showToast } from '../lib/uiState.svelte';
  import type { Settings, SettingsPatch } from '../lib/types';

  let { settings, save }: { settings: Settings; save: (patch: SettingsPatch) => Promise<void> } = $props();

  let background = $state<BackgroundStatus | null>(null);
  let busy = $state(false);

  async function loadBackground() {
    try {
      background = await api.backgroundStatus();
    } catch {
      background = null;
    }
  }

  onMount(() => {
    loadBackground();
    window.addEventListener('focus', loadBackground);
    return () => window.removeEventListener('focus', loadBackground);
  });

  async function openSystemSettings() {
    try {
      await api.systemOpenSettings('notifications');
    } catch (err) {
      showToast(errorMessage(err));
    }
  }

  async function saveSwitch(e: Event, key: 'remind_events' | 'remind_deadlines') {
    const box = e.currentTarget as HTMLInputElement;
    await save({ [key]: box.checked });
    box.checked = settings[key];
  }

  async function saveMinutes(e: Event) {
    const box = e.currentTarget as HTMLInputElement;
    await save({ remind_events_minutes: Math.trunc(Number(box.value)) });
    box.value = String(settings.remind_events_minutes);
  }

  async function toggleBackground(e: Event) {
    const box = e.currentTarget as HTMLInputElement;
    busy = true;
    try {
      background = await api.backgroundSet(box.checked);
    } catch (err) {
      showToast(errorMessage(err));
    } finally {
      busy = false;
      box.checked = background?.enabled ?? false;
    }
  }
</script>

{#snippet switchRow(id: string, label: string, note: string, on: boolean, change: (e: Event) => void, disabled = false)}
  <div class="dong-cai-dat">
    <div class="gian">
      <b>{label}</b>
      <p class="nho">{note}</p>
    </div>
    <input type="checkbox" class="cong-tac" data-id={id} aria-label={label} checked={on} {disabled} onchange={change} />
  </div>
{/snippet}

<section class="the" data-id="cd-nhac-nho" data-feature="cai-dat">
  <div class="the-tieu-de"><h2>Nhắc nhở</h2></div>
  {#if background?.notifications_blocked}
    <div class="dong-cai-dat" role="status" data-id="cd-thong-bao-bi-tat">
      <div class="gian">
        <b>⚠ Thông báo đang bị tắt</b>
        <p class="nho">
          {background.available
            ? 'Windows đang chặn thông báo nên bạn sẽ không thấy lời nhắc nào. Hãy bật lại trong Cài đặt Windows.'
            : 'Điện thoại đang chặn thông báo nên bạn sẽ không thấy lời nhắc nào. Hãy cho phép Self Manager gửi thông báo trong Cài đặt của máy.'}
        </p>
      </div>
      {#if background.available}
        <button class="nut-phu" data-id="cd-mo-cai-dat-thong-bao" onclick={openSystemSettings}>Mở Cài đặt</button>
      {/if}
    </div>
  {/if}
  {@render switchRow(
    'cd-cong-tac-nhac-lich',
    'Nhắc lịch trong thời khoá biểu',
    'Báo trước khi mỗi sự kiện của lịch đang dùng bắt đầu.',
    settings.remind_events,
    (e) => saveSwitch(e, 'remind_events')
  )}
  <div class="dong-cai-dat">
    <label class="gian" for="cd-nhac-truoc-phut"><b>Báo trước (phút)</b></label>
    <input
      id="cd-nhac-truoc-phut"
      type="number"
      inputmode="numeric"
      min="1"
      max="180"
      class="o-dien so-phut"
      data-id="cd-nhac-truoc-phut"
      value={settings.remind_events_minutes}
      disabled={!settings.remind_events}
      onchange={saveMinutes}
    />
  </div>
  {@render switchRow('cd-cong-tac-nhac-han', 'Nhắc hạn chót', 'Trước 1 ngày và 1 giờ.', settings.remind_deadlines, (e) =>
    saveSwitch(e, 'remind_deadlines')
  )}
  {#if background?.available}
    {@render switchRow(
      'cd-cong-tac-chay-ngam',
      'Chạy ngầm và tự mở cùng Windows',
      'Đóng cửa sổ thì app vẫn ở khay để nhắc bạn. Muốn tắt hẳn, bấm chuột phải biểu tượng ở khay rồi chọn “Thoát”.',
      background.enabled,
      toggleBackground,
      busy
    )}
  {/if}
</section>

<style>
  .so-phut { width: 90px; flex: none; }
</style>
