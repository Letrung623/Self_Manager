<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, onEvents } from '../lib/api';
  import Dialog from '../components/Dialog.svelte';
  import TextField from '../lib/TextField.svelte';
  import AiSettings from '../components/AiSettings.svelte';
  import LocalAiSettings from '../components/LocalAiSettings.svelte';
  import DevicePairing from '../components/DevicePairing.svelte';
  import ReminderSettings from '../components/ReminderSettings.svelte';
  import BackgroundSyncSettings from '../components/BackgroundSyncSettings.svelte';
  import UpdateSettings from '../components/UpdateSettings.svelte';
  import ThemeStudio from '../components/ThemeStudio.svelte';
  import { formatRecoveryCode, toLocalInputDate } from '../lib/format';
  import { orToast, showToast } from '../lib/uiState.svelte';
  import { confirmAiDialog, takeAiDialog } from '../lib/aiDialog.svelte';
  import { SETTINGS_BEFORE_LOAD, SYNC_BEFORE_LOAD } from '../lib/types';
  import type { BackupSummary, DiaryStatus, Settings, SyncStatus } from '../lib/types';

  let {
    onSettingsChanged
  }: {
    onSettingsChanged?: (s: Settings, sync: SyncStatus) => void;
  } = $props();

  let settings = $state<Settings>(SETTINGS_BEFORE_LOAD);
  let diaryStatus = $state<DiaryStatus>({
    state: 'none',
    has_recovery_code: false,
    retry_after_s: 0
  });
  let sync = $state<SyncStatus>(SYNC_BEFORE_LOAD);

  let ownerName = $state('');
  let defaults = $state({ default_reward_pomodoro: '', default_penalty_overdue: '', default_penalty_pomodoro: '' });

  let changePinOpen = $state(false);
  let oldPin = $state('');
  let newPin1 = $state('');
  let newPin2 = $state('');
  let pinErr = $state('');

  let recPromptOpen = $state(false);
  let recPromptPin = $state('');
  let recPromptErr = $state('');
  let recDisplayOpen = $state(false);
  let recCode = $state('');

  let exportOpen = $state(false);
  let exportPass1 = $state('');
  let exportPass2 = $state('');
  let exportErr = $state('');
  let exporting = $state(false);

  let restoreOpen = $state(false);
  let restoreSource = $state('');
  let restorePass = $state('');
  let restoreSummary = $state<BackupSummary | null>(null);
  let restoreRecovery = $state('');
  let restoreErr = $state('');

  export async function reload() {
    await orToast(async () => {
      const [s, ds, sy] = await Promise.all([
        api.settingsGet(),
        api.diaryStatus(),
        api.syncStatus()
      ]);
      settings = s;
      diaryStatus = ds;
      sync = sy;
      ownerName = s.owner_name ?? '';
      defaults = {
        default_reward_pomodoro: s.default_reward_pomodoro ?? '',
        default_penalty_overdue: s.default_penalty_overdue ?? '',
        default_penalty_pomodoro: s.default_penalty_pomodoro ?? ''
      };
      onSettingsChanged?.(s, sy);
    });
  }

  async function refreshQuietly() {
    if (document.activeElement?.matches('input:not([type=checkbox])')) {
      diaryStatus = await api.diaryStatus().catch(() => diaryStatus);
    } else {
      await reload();
    }
  }

  onMount(() => {
    reload();
    return onEvents({
      sync_status_changed: (p) => (sync = (p as { status: SyncStatus }).status),
      data_changed: refreshQuietly
    });
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') changePinOpen = recPromptOpen = recDisplayOpen = exportOpen = restoreOpen = false;
  }

  async function savePatch(patch: Partial<Settings>) {
    const keys = Object.keys(patch) as (keyof Settings)[];
    if (keys.every((k) => patch[k] === settings[k])) return;
    await orToast(async () => {
      settings = await api.settingsUpdate(patch);
      onSettingsChanged?.(settings, sync);
      showToast('Đã lưu cài đặt');
    });
  }

  async function submitChangePin() {
    pinErr = '';
    if (!/^\d{6}$/.test(oldPin) || !/^\d{6}$/.test(newPin1)) {
      pinErr = 'Mã PIN phải gồm 6 chữ số';
      return;
    }
    if (newPin1 !== newPin2) {
      pinErr = 'Hai lần nhập PIN mới không khớp';
      return;
    }
    try {
      await api.diaryChangePin(oldPin, newPin1);
      changePinOpen = false;
      oldPin = '';
      newPin1 = '';
      newPin2 = '';
      showToast('Đã đổi mã PIN');
    } catch (e) {
      pinErr = errorMessage(e);
    }
  }

  async function submitNewRecoveryCode() {
    recPromptErr = '';
    if (!/^\d{6}$/.test(recPromptPin)) {
      recPromptErr = 'Nhập đủ mã PIN 6 số';
      return;
    }
    try {
      const res = await api.diaryNewRecoveryCode(recPromptPin);
      recPromptOpen = false;
      recPromptPin = '';
      recCode = res.recovery_code;
      recDisplayOpen = true;
      await reload();
    } catch (e) {
      recPromptErr = errorMessage(e);
    }
  }

  function openExportBackup() {
    exportPass1 = '';
    exportPass2 = '';
    exportErr = '';
    exportOpen = true;
  }

  $effect(() => {
    const req = takeAiDialog(['backup_export', 'backup_restore', 'error_report']);
    if (!req) return;
    confirmAiDialog(req, () => {
      if (req.dialog === 'backup_export') openExportBackup();
      else if (req.dialog === 'backup_restore') void pickRestoreFile();
      else void exportErrorReport();
    });
  });

  async function startExportBackup() {
    exportErr = '';
    if (exportPass1.length < 8) {
      exportErr = 'Mật khẩu sao lưu cần ít nhất 8 ký tự';
      return;
    }
    if (exportPass1 !== exportPass2) {
      exportErr = 'Hai lần nhập mật khẩu không khớp';
      return;
    }
    exporting = true;
    try {
      const res = await api.backupExport(exportPass1);
      exportOpen = false;
      exportPass1 = '';
      exportPass2 = '';
      const saved = `Đã lưu vào thư mục Downloads: ${res.file_name}`;
      if (res.warning === 'no_recovery_code') {
        showToast(`${saved} (lưu ý: chưa có mã khôi phục nên nhật ký không mở được trên máy khác)`, 8000);
      } else {
        showToast(saved, 6000);
      }
    } catch (e) {
      exportErr = errorMessage(e);
    } finally {
      exporting = false;
    }
  }

  async function exportErrorReport() {
    const today = toLocalInputDate(Date.now());
    const dest = await api.pickSaveFile(`SelfManager-bao-cao-loi-${today}.txt`, [
      { name: 'Văn bản', extensions: ['txt'] }
    ]);
    if (!dest) return;
    await orToast(async () => {
      await api.errorsExport(dest);
      showToast('Đã lưu báo cáo lỗi ra file');
    });
  }

  async function pickRestoreFile() {
    const src = await api.pickFile([
      { name: 'Self Manager Backup', extensions: ['smbackup'] }
    ]);
    if (!src) return;
    restoreSource = src;
    restorePass = '';
    restoreSummary = null;
    restoreRecovery = '';
    restoreErr = '';
    restoreOpen = true;
  }

  async function inspectBackup() {
    restoreErr = '';
    try {
      restoreSummary = await api.backupInspect(restoreSource, restorePass);
    } catch (e) {
      restoreErr = errorMessage(e);
    }
  }

  async function confirmRestoreBackup() {
    restoreErr = '';
    try {
      await api.backupRestore(
        restoreSource,
        restorePass,
        restoreSummary?.needs_recovery_code ? formatRecoveryCode(restoreRecovery) : undefined
      );
      restoreOpen = false;
      restorePass = '';
      restoreRecovery = '';
      showToast('Đã khôi phục dữ liệu từ bản dự phòng');
      await reload();
    } catch (e) {
      restoreErr = errorMessage(e);
    }
  }

  const hasDiaryPin = $derived(diaryStatus.state !== 'none');
</script>

<svelte:window onkeydown={onKey} />

{#snippet problem(text: string)}
  {#if text}
    <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{text}</p>
  {/if}
{/snippet}

{#snippet defaultField(id: string, label: string, key: keyof typeof defaults)}
  <TextField
    {id}
    {label}
    placeholder="Để trống nếu không đặt"
    bind:value={defaults[key]}
    onblur={() => savePatch({ [key]: defaults[key] || null })}
  />
{/snippet}

<section data-page data-id="trang-cai-dat" data-feature="cai-dat">
  <div class="trang">
    <div class="tieu-de-trang">
      <div>
        <h1>Cài đặt</h1>
        <p class="mo-ta">Mọi thứ lưu trên máy, không cần tài khoản, không có máy chủ.</p>
      </div>
    </div>

    <div class="cai-dat-luoi">
      <section class="the rong" data-id="cd-thuong-phat" data-feature="cai-dat">
        <div class="the-tieu-de">
          <h2>Thưởng – Phạt mặc định</h2>
          <span class="nho">Tự động áp dụng, không cần gắn từng việc</span>
        </div>
        <div class="cot-thuong-phat">
          <div class="cot-thuong" data-id="cd-cot-thuong">
            <h3>🎁 Thưởng</h3>
            {@render defaultField('cd-thuong-pomo', 'Khi xong hết danh sách Pomodoro trong ngày', 'default_reward_pomodoro')}
            <p class="nho">Phần thưởng này treo trên đầu trang Pomodoro.</p>
          </div>
          <div class="cot-phat" data-id="cd-cot-phat">
            <h3>⚡ Phạt</h3>
            {@render defaultField('cd-phat-qua-han', 'Khi có việc Quá hạn ở ô Deadline', 'default_penalty_overdue')}
            {@render defaultField('cd-phat-pomo', 'Khi hết ngày chưa xong danh sách Pomodoro', 'default_penalty_pomodoro')}
          </div>
        </div>
      </section>

      <ThemeStudio />

      <section class="the" data-id="cd-thoi-gian" data-feature="cai-dat">
        <div class="the-tieu-de"><h2>Thời gian làm việc & Tên</h2></div>
        <div class="dong-cai-dat">
          <div class="gian">
            <label class="nhan-o" for="cd-ten-chu">Tên hiển thị</label>
            <input
              id="cd-ten-chu"
              class="o-dien"
              placeholder="Ví dụ: Trung"
              bind:value={ownerName}
              onblur={() => savePatch({ owner_name: ownerName || null })}
            />
          </div>
        </div>
        <div class="dong-cai-dat" data-id="cd-dong-buoi-khuya">
          <div class="gian">
            <b>Mở rộng thời gian làm việc</b>
            <p class="nho">Cho Lộ trình xếp việc vào Buổi khuya 21:11–06:00.</p>
          </div>
          <input
            type="checkbox"
            class="cong-tac"
            data-id="cd-cong-tac-buoi-khuya"
            checked={settings.night_enabled}
            onchange={(e) => savePatch({ night_enabled: e.currentTarget.checked })}
          />
        </div>
        <div class="dong-cai-dat" data-id="cd-dong-cac-buoi">
          <div class="gian nho">Sáng 07:00–11:35 · Chiều 13:00–17:30 · Tối 18:30–21:00</div>
        </div>
      </section>

      <ReminderSettings {settings} save={savePatch} />

      <BackgroundSyncSettings />

      <UpdateSettings />

      <section class="the" data-id="cd-bao-mat" data-feature="cai-dat nhat-ky">
        <div class="the-tieu-de"><h2>Bảo mật Nhật ký</h2></div>
        <div class="dong-cai-dat">
          <div class="gian"><b>Mã PIN</b><p class="nho">6 số, dùng để mở Nhật ký.</p></div>
          <button
            class="nut-phu"
            data-id="cd-doi-pin"
            disabled={!hasDiaryPin}
            onclick={() => {
              oldPin = '';
              newPin1 = '';
              newPin2 = '';
              pinErr = '';
              changePinOpen = true;
            }}
          >Đổi mã PIN</button>
        </div>
        <div class="dong-cai-dat">
          <div class="gian"><b>Mã khôi phục</b><p class="nho">Phòng khi quên PIN. Chỉ hiện một lần, hãy chép lại.</p></div>
          <button
            class="nut-phu"
            data-id="cd-tao-ma-khoi-phuc"
            disabled={!hasDiaryPin}
            onclick={() => {
              recPromptPin = '';
              recPromptErr = '';
              recPromptOpen = true;
            }}
          >Tạo mã</button>
        </div>
        {#if !hasDiaryPin}
          <p class="nho" style="margin-top:8px">Vào mục Nhật ký để thiết lập mã PIN lần đầu.</p>
        {/if}
      </section>

      <section class="the rong" data-id="cd-sao-luu" data-feature="cai-dat">
        <div class="the-tieu-de">
          <h2>Sao lưu</h2>
          <span class="nho">Xuất file dự phòng mã hóa bằng mật khẩu, hoặc khôi phục lại trên máy này</span>
        </div>
        <div class="hang">
          <button
            class="nut"
            data-id="cd-xuat-sao-luu"
            onclick={openExportBackup}
          >Lưu bản dự phòng ra file</button>
          <button class="nut-phu" data-id="cd-khoi-phuc-sao-luu" onclick={pickRestoreFile}>Khôi phục từ file</button>
        </div>
      </section>

      <section class="the rong" data-id="cd-bao-loi" data-feature="cai-dat">
        <div class="the-tieu-de">
          <h2>Báo lỗi</h2>
          <span class="nho">Chỉ gồm phiên bản, hệ điều hành, giờ và mã lỗi · không có nội dung của bạn · file nằm trên máy, app không gửi đi đâu</span>
        </div>
        <div class="hang">
          <button class="nut-phu" data-id="cd-xuat-bao-cao-loi" onclick={exportErrorReport}>Xuất báo cáo lỗi</button>
        </div>
      </section>

      <section class="the rong" data-id="cd-doc-anh-ai" data-feature="cai-dat thoi-khoa-bieu">
        <div class="the-tieu-de">
          <h2>Đọc ảnh bằng AI</h2>
          <span class="nho">Dùng khóa API của bạn để biến ảnh chụp thời khóa biểu thành lịch · cần mạng</span>
        </div>
        <AiSettings />
      </section>

      <LocalAiSettings />

      <section class="the rong" data-id="cd-dong-bo" data-feature="cai-dat">
        <div class="the-tieu-de">
          <h2>Đồng bộ thiết bị</h2>
          <span class="nho">Mã hóa đầu cuối · hai máy chung Wi-Fi và cùng mở app là tự đồng bộ</span>
        </div>
        <DevicePairing {sync} onChanged={reload} />
      </section>
    </div>
  </div>
</section>

{#if changePinOpen}
  <Dialog id="o-doi-pin" title="Đổi mã PIN" closeId="o-doi-pin-dong" onClose={() => (changePinOpen = false)}>
    <TextField id="pin-cu" label="PIN hiện tại" type="password" inputmode="numeric" maxlength={6} bind:value={oldPin} />
    <TextField id="pin-moi" label="PIN mới (6 số)" type="password" inputmode="numeric" maxlength={6} bind:value={newPin1} />
    <TextField id="pin-moi-2" label="Nhập lại PIN mới" type="password" inputmode="numeric" maxlength={6} bind:value={newPin2} />
    {@render problem(pinErr)}
    {#snippet footer()}
      <button class="nut-phu" data-id="pin-huy" onclick={() => (changePinOpen = false)}>Hủy</button>
      <button class="nut" data-id="pin-luu" onclick={submitChangePin}>Lưu PIN</button>
    {/snippet}
  </Dialog>
{/if}

{#if recPromptOpen}
  <Dialog id="o-nhap-pin-tao-ma" title="Xác nhận mã PIN" onClose={() => (recPromptOpen = false)}>
    <p class="mo-ta">Nhập mã PIN hiện tại để tạo mã khôi phục mới. Mã cũ sẽ hết hiệu lực.</p>
    <input type="password" inputmode="numeric" maxlength="6" class="o-dien" bind:value={recPromptPin} />
    {@render problem(recPromptErr)}
    {#snippet footer()}
      <button class="nut-phu" onclick={() => (recPromptOpen = false)}>Hủy</button>
      <button class="nut" onclick={submitNewRecoveryCode}>Tạo mã</button>
    {/snippet}
  </Dialog>
{/if}

{#if recDisplayOpen}
  <Dialog id="o-ma-khoi-phuc" title="Mã khôi phục của bạn" closeId="o-ma-khoi-phuc-dong" onClose={() => (recDisplayOpen = false)}>
    <p class="mo-ta">Chép mã này ra giấy hoặc lưu nơi an toàn. <b>Đóng lại là không xem được nữa.</b> Tạo mã mới thì mã cũ hết hiệu lực.</p>
    <div class="ma-khoi-phuc" data-id="ma-khoi-phuc-hien">{recCode}</div>
    {#snippet footer()}
      <button
        class="nut-phu"
        data-id="kp-sao-chep"
        onclick={async () => {
          await navigator.clipboard?.writeText(recCode);
          showToast('Đã sao chép mã');
        }}
      >Sao chép</button>
      <button class="nut" data-id="kp-da-chep" onclick={() => (recDisplayOpen = false)}>Tôi đã chép lại</button>
    {/snippet}
  </Dialog>
{/if}

{#if exportOpen}
  <Dialog id="o-xuat-sao-luu" title="Lưu bản dự phòng" onClose={() => (exportOpen = false)}>
    <p class="mo-ta">Đặt mật khẩu (tối thiểu 8 ký tự) để mã hóa file dự phòng. Hãy nhớ mật khẩu này vì không có cách khôi phục nếu quên. File được lưu vào thư mục Downloads.</p>
    <TextField id="bk-p1" label="Mật khẩu sao lưu" data-id={undefined} type="password" bind:value={exportPass1} />
    <TextField id="bk-p2" label="Nhập lại mật khẩu" data-id={undefined} type="password" bind:value={exportPass2} />
    {@render problem(exportErr)}
    {#snippet footer()}
      <button class="nut-phu" onclick={() => (exportOpen = false)}>Hủy</button>
      <button class="nut" disabled={exporting} onclick={startExportBackup}>{exporting ? 'Đang lưu…' : 'Lưu'}</button>
    {/snippet}
  </Dialog>
{/if}

{#if restoreOpen}
  <Dialog id="o-khoi-phuc-sao-luu" title="Khôi phục từ bản dự phòng" onClose={() => (restoreOpen = false)}>
    {#if !restoreSummary}
      <p class="mo-ta">Nhập mật khẩu đã dùng khi tạo bản dự phòng:</p>
      <input type="password" class="o-dien" placeholder="Mật khẩu sao lưu" bind:value={restorePass} onkeydown={(e) => { if (e.key === 'Enter') inspectBackup(); }} />
    {:else}
      <div class="the" style="background:var(--be-mat-2)">
        <p><b>Từ máy:</b> {restoreSummary.device_name}</p>
        <p><b>Ngày tạo:</b> {new Date(restoreSummary.created_at).toLocaleString('vi-VN')}</p>
        <p><b>Nội dung:</b> {restoreSummary.tasks} việc · {restoreSummary.timetables} thời khóa biểu · {restoreSummary.goals} mục tiêu · {restoreSummary.diary_pages} trang nhật ký · {restoreSummary.notes} ghi chú</p>
      </div>
      {#if restoreSummary.needs_recovery_code}
        <TextField id="bk-rec" label="Mã khôi phục nhật ký của bản dự phòng" data-id={undefined} placeholder="XXXX-XXXX-XXXX-XXXX" bind:value={restoreRecovery} />
      {/if}
    {/if}
    {@render problem(restoreErr)}
    {#snippet footer()}
      <button class="nut-phu" onclick={() => (restoreOpen = false)}>Hủy</button>
      {#if !restoreSummary}
        <button class="nut" onclick={inspectBackup}>Kiểm tra file</button>
      {:else}
        <button class="nut" onclick={confirmRestoreBackup}>Khôi phục & gộp dữ liệu</button>
      {/if}
    {/snippet}
  </Dialog>
{/if}
