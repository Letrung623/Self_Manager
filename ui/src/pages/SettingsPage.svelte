<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import AiSettings from '../components/AiSettings.svelte';
  import LocalAiSettings from '../components/LocalAiSettings.svelte';
  import DevicePairing from '../components/DevicePairing.svelte';
  import ReminderSettings from '../components/ReminderSettings.svelte';
  import BackgroundSyncSettings from '../components/BackgroundSyncSettings.svelte';
  import UpdateSettings from '../components/UpdateSettings.svelte';
  import ThemeStudio from '../components/ThemeStudio.svelte';
  import { formatRecoveryCode, toLocalInputDate } from '../lib/format';
  import { showToast } from '../lib/uiState.svelte';
  import { confirmAiDialog, takeAiDialog } from '../lib/aiDialog.svelte';
  import type { BackupSummary, DiaryStatus, Settings, SyncStatus } from '../lib/types';
  import { fadeOut } from '../lib/motion';

  let {
    onSettingsChanged
  }: {
    onSettingsChanged?: (s: Settings, sync: SyncStatus) => void;
  } = $props();

  let settings = $state<Settings>({
    owner_name: null,
    default_reward_pomodoro: null,
    default_penalty_overdue: null,
    default_penalty_pomodoro: null,
    night_enabled: false,
    prep_minutes: 10,
    work_minutes: 25,
    rest_minutes: 5,
    timer_mode: 'continuous',
    first_launch_done: false,
    remind_events: true,
    remind_events_minutes: 15,
    remind_deadlines: true
  });
  let diaryStatus = $state<DiaryStatus>({
    state: 'none',
    has_recovery_code: false,
    retry_after_s: 0
  });
  let sync = $state<SyncStatus>({
    state: 'unpaired',
    this_device_name: 'Windows',
    devices: [],
    problem: 'none',
    problem_device_id: null
  });

  let ownerName = $state('');
  let rewardPomo = $state('');
  let penaltyOverdue = $state('');
  let penaltyPomo = $state('');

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
    try {
      const [s, ds, sy] = await Promise.all([
        api.settingsGet(),
        api.diaryStatus(),
        api.syncStatus()
      ]);
      settings = s;
      diaryStatus = ds;
      sync = sy;
      ownerName = s.owner_name ?? '';
      rewardPomo = s.default_reward_pomodoro ?? '';
      penaltyOverdue = s.default_penalty_overdue ?? '';
      penaltyPomo = s.default_penalty_pomodoro ?? '';
      onSettingsChanged?.(s, sy);
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  /** Keeps what is being typed: a change from another device must not replace it. */
  async function refreshQuietly() {
    if (document.activeElement?.matches('input:not([type=checkbox])')) {
      diaryStatus = await api.diaryStatus().catch(() => diaryStatus);
    } else {
      await reload();
    }
  }

  onMount(() => {
    reload();
    let unlistenSync: (() => void) | null = null;
    let unlistenData: (() => void) | null = null;
    api
      .onEvent('sync_status_changed', (p) => (sync = (p as { status: SyncStatus }).status))
      .then((u) => (unlistenSync = u));
    api.onEvent('data_changed', () => refreshQuietly()).then((u) => (unlistenData = u));
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        changePinOpen = false;
        recPromptOpen = false;
        recDisplayOpen = false;
        exportOpen = false;
        restoreOpen = false;
      }
    };
    window.addEventListener('keydown', onKey);
    return () => {
      unlistenSync?.();
      unlistenData?.();
      window.removeEventListener('keydown', onKey);
    };
  });

  async function savePatch(patch: Partial<Settings>) {
    const keys = Object.keys(patch) as (keyof Settings)[];
    if (keys.every((k) => patch[k] === settings[k])) return;
    try {
      settings = await api.settingsUpdate(patch);
      onSettingsChanged?.(settings, sync);
      showToast('Đã lưu cài đặt');
    } catch (e) {
      showToast(errorMessage(e));
    }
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
      if (res.warning === 'no_recovery_code') {
        showToast(`Đã lưu vào thư mục Downloads: ${res.file_name} (lưu ý: chưa có mã khôi phục nên nhật ký không mở được trên máy khác)`, 8000);
      } else {
        showToast(`Đã lưu vào thư mục Downloads: ${res.file_name}`, 6000);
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
    if (!dest || typeof dest !== 'string') return;
    try {
      await api.errorsExport(dest);
      showToast('Đã lưu báo cáo lỗi ra file');
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function pickRestoreFile() {
    const src = await api.pickFile([
      { name: 'Self Manager Backup', extensions: ['smbackup'] }
    ]);
    if (!src || typeof src !== 'string') return;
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
            <div class="nhom-o">
              <label class="nhan-o" for="cd-thuong-pomo">Khi xong hết danh sách Pomodoro trong ngày</label>
              <input
                id="cd-thuong-pomo"
                class="o-dien"
                data-id="cd-thuong-pomo"
                placeholder="Để trống nếu không đặt"
                bind:value={rewardPomo}
                onblur={() => savePatch({ default_reward_pomodoro: rewardPomo || null })}
              />
            </div>
            <p class="nho">Phần thưởng này treo trên đầu trang Pomodoro.</p>
          </div>
          <div class="cot-phat" data-id="cd-cot-phat">
            <h3>⚡ Phạt</h3>
            <div class="nhom-o">
              <label class="nhan-o" for="cd-phat-qua-han">Khi có việc Quá hạn ở ô Deadline</label>
              <input
                id="cd-phat-qua-han"
                class="o-dien"
                data-id="cd-phat-qua-han"
                placeholder="Để trống nếu không đặt"
                bind:value={penaltyOverdue}
                onblur={() => savePatch({ default_penalty_overdue: penaltyOverdue || null })}
              />
            </div>
            <div class="nhom-o">
              <label class="nhan-o" for="cd-phat-pomo">Khi hết ngày chưa xong danh sách Pomodoro</label>
              <input
                id="cd-phat-pomo"
                class="o-dien"
                data-id="cd-phat-pomo"
                placeholder="Để trống nếu không đặt"
                bind:value={penaltyPomo}
                onblur={() => savePatch({ default_penalty_pomodoro: penaltyPomo || null })}
              />
            </div>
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
            <p class="nho">Thêm Buổi khuya 21:11–06:00 vào lưới lịch để Lộ trình xếp được ban đêm.</p>
          </div>
          <input
            type="checkbox"
            class="cong-tac"
            data-id="cd-cong-tac-buoi-khuya"
            checked={settings.night_enabled}
            onchange={(e) => savePatch({ night_enabled: (e.currentTarget as HTMLInputElement).checked })}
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
  <div class="o-bat-len" out:fadeOut data-id="o-doi-pin">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-doi-pin-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-doi-pin-tieu-de">Đổi mã PIN</h2>
        <button class="nut-icon" data-id="o-doi-pin-dong" onclick={() => (changePinOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="nhom-o">
          <label class="nhan-o" for="pin-cu">PIN hiện tại</label>
          <input id="pin-cu" type="password" inputmode="numeric" maxlength="6" class="o-dien" data-id="pin-cu" bind:value={oldPin} />
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="pin-moi">PIN mới (6 số)</label>
          <input id="pin-moi" type="password" inputmode="numeric" maxlength="6" class="o-dien" data-id="pin-moi" bind:value={newPin1} />
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="pin-moi-2">Nhập lại PIN mới</label>
          <input id="pin-moi-2" type="password" inputmode="numeric" maxlength="6" class="o-dien" data-id="pin-moi-2" bind:value={newPin2} />
        </div>
        {#if pinErr}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{pinErr}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" data-id="pin-huy" onclick={() => (changePinOpen = false)}>Hủy</button>
        <button class="nut" data-id="pin-luu" onclick={submitChangePin}>Lưu PIN</button>
      </div>
    </div>
  </div>
{/if}

{#if recPromptOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-nhap-pin-tao-ma">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-nhap-pin-tao-ma-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-nhap-pin-tao-ma-tieu-de">Xác nhận mã PIN</h2>
        <button class="nut-icon" onclick={() => (recPromptOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <p class="mo-ta">Nhập mã PIN hiện tại để tạo mã khôi phục mới. Mã cũ sẽ hết hiệu lực.</p>
        <input type="password" inputmode="numeric" maxlength="6" class="o-dien" bind:value={recPromptPin} />
        {#if recPromptErr}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{recPromptErr}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" onclick={() => (recPromptOpen = false)}>Hủy</button>
        <button class="nut" onclick={submitNewRecoveryCode}>Tạo mã</button>
      </div>
    </div>
  </div>
{/if}

{#if recDisplayOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-ma-khoi-phuc">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-ma-khoi-phuc-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-ma-khoi-phuc-tieu-de">Mã khôi phục của bạn</h2>
        <button class="nut-icon" data-id="o-ma-khoi-phuc-dong" onclick={() => (recDisplayOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <p class="mo-ta">Chép mã này ra giấy hoặc lưu nơi an toàn. <b>Đóng lại là không xem được nữa.</b> Tạo mã mới thì mã cũ hết hiệu lực.</p>
        <div class="ma-khoi-phuc" data-id="ma-khoi-phuc-hien">{recCode}</div>
      </div>
      <div class="o-bat-len-cuoi">
        <button
          class="nut-phu"
          data-id="kp-sao-chep"
          onclick={async () => {
            await navigator.clipboard?.writeText(recCode);
            showToast('Đã sao chép mã');
          }}
        >Sao chép</button>
        <button class="nut" data-id="kp-da-chep" onclick={() => (recDisplayOpen = false)}>Tôi đã chép lại</button>
      </div>
    </div>
  </div>
{/if}

{#if exportOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-xuat-sao-luu">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-xuat-sao-luu-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-xuat-sao-luu-tieu-de">Lưu bản dự phòng</h2>
        <button class="nut-icon" onclick={() => (exportOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <p class="mo-ta">Đặt mật khẩu (tối thiểu 8 ký tự) để mã hóa file dự phòng. Hãy nhớ mật khẩu này vì không có cách khôi phục nếu quên. File được lưu vào thư mục Downloads.</p>
        <div class="nhom-o">
          <label class="nhan-o" for="bk-p1">Mật khẩu sao lưu</label>
          <input id="bk-p1" type="password" class="o-dien" bind:value={exportPass1} />
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="bk-p2">Nhập lại mật khẩu</label>
          <input id="bk-p2" type="password" class="o-dien" bind:value={exportPass2} />
        </div>
        {#if exportErr}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{exportErr}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" onclick={() => (exportOpen = false)}>Hủy</button>
        <button class="nut" disabled={exporting} onclick={startExportBackup}>{exporting ? 'Đang lưu…' : 'Lưu'}</button>
      </div>
    </div>
  </div>
{/if}

{#if restoreOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-khoi-phuc-sao-luu">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-khoi-phuc-sao-luu-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-khoi-phuc-sao-luu-tieu-de">Khôi phục từ bản dự phòng</h2>
        <button class="nut-icon" onclick={() => (restoreOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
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
            <div class="nhom-o">
              <label class="nhan-o" for="bk-rec">Mã khôi phục nhật ký của bản dự phòng</label>
              <input id="bk-rec" class="o-dien" placeholder="XXXX-XXXX-XXXX-XXXX" bind:value={restoreRecovery} />
            </div>
          {/if}
        {/if}
        {#if restoreErr}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{restoreErr}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" onclick={() => (restoreOpen = false)}>Hủy</button>
        {#if !restoreSummary}
          <button class="nut" onclick={inspectBackup}>Kiểm tra file</button>
        {:else}
          <button class="nut" onclick={confirmRestoreBackup}>Khôi phục & gộp dữ liệu</button>
        {/if}
      </div>
    </div>
  </div>
{/if}
