<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { api, errorMessage, isAppError } from '../lib/api';
  import { formatDueShort, formatHhMmUtc, formatSyncedAt, syncLogText, syncProblemText } from '../lib/format';
  import { scanQrNative } from '../lib/nativeScan';
  import { readQr } from '../lib/qr';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { PairedDevice, PairResult, SyncLogEntry, SyncStatus } from '../lib/types';
  import { fadeOut } from '../lib/motion';

  let { sync, onChanged }: { sync: SyncStatus; onChanged: () => void } = $props();

  let deviceName = $state(untrack(() => sync.this_device_name));
  let savedName = untrack(() => sync.this_device_name);
  $effect(() => {
    if (sync.this_device_name !== savedName) {
      savedName = sync.this_device_name;
      deviceName = savedName;
    }
  });

  const RENEW_BEFORE_MS = 10_000;
  let offerSvg = $state('');
  let offerError = $state('');
  let bigOpen = $state(false);
  let renewTimer: ReturnType<typeof setTimeout> | undefined;
  let gone = false;

  async function showOffer() {
    offerError = '';
    try {
      const offer = await api.pairOffer();
      if (gone) {
        await api.pairStopOffer();
        return;
      }
      offerSvg = offer.qr_svg;
      clearTimeout(renewTimer);
      renewTimer = setTimeout(
        showOffer,
        Math.max(1000, offer.expires_at - Date.now() - RENEW_BEFORE_MS)
      );
    } catch (e) {
      offerSvg = '';
      offerError = errorMessage(e);
    }
  }

  function hideOffer() {
    clearTimeout(renewTimer);
    if (!offerSvg) return;
    offerSvg = '';
    api.pairStopOffer().catch(() => {});
  }

  let knownIds = new Set(untrack(() => sync.devices.map((d) => d.id)));
  $effect(() => {
    const added = sync.devices.filter((d) => !knownIds.has(d.id));
    knownIds = new Set(sync.devices.map((d) => d.id));
    if (added.length > 0 && untrack(() => offerSvg)) {
      showToast(`Đã ghép đôi với ${added[0].name}`);
      hideOffer();
    }
  });

  let scanOpen = $state(false);
  let scanMessage = $state('');
  let nativeScan = $state(false);
  let connecting = $state(false);
  let video = $state<HTMLVideoElement>();
  let stream: MediaStream | null = null;
  let scanTimer: ReturnType<typeof setTimeout> | undefined;
  const canvas = document.createElement('canvas');

  async function openScan() {
    hideOffer();
    scanMessage = '';
    scanOpen = true;
    await allowNetwork();
    if (!scanOpen || gone) return;
    nativeScan = (await api.appState().catch(() => null))?.platform === 'android';
    if (nativeScan) {
      await scanWithPhone();
      return;
    }
    try {
      const got = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: 'environment', width: { ideal: 1280 } }
      });
      if (!scanOpen || gone) {
        got.getTracks().forEach((t) => t.stop());
        return;
      }
      stream = got;
      if (video) {
        video.srcObject = got;
        await video.play();
      }
      lookForCode();
    } catch {
      scanMessage =
        'Không dùng được camera trên máy này. Hãy bấm “Hiện mã QR” ở đây rồi dùng máy kia quét, hoặc chọn ảnh chụp mã QR.';
    }
  }

  async function scanWithPhone() {
    scanMessage = '';
    try {
      const text = await scanQrNative();
      if (scanOpen && !gone) await accept(text);
    } catch {
      if (scanOpen) scanMessage = 'Chưa quét được mã. Hãy bấm Quét lại, hoặc chọn ảnh chụp mã QR.';
    }
  }

  function lookForCode() {
    scanTimer = setTimeout(async () => {
      if (!scanOpen) return;
      const text = video ? readQr(video, video.videoWidth, video.videoHeight, canvas) : null;
      if (text && !connecting) await accept(text);
      if (scanOpen) lookForCode();
    }, 200);
  }

  function stopCamera() {
    clearTimeout(scanTimer);
    stream?.getTracks().forEach((t) => t.stop());
    stream = null;
  }

  function closeScan() {
    scanOpen = false;
    stopCamera();
  }

  async function readPicture(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    try {
      const bitmap = await createImageBitmap(file);
      const text = readQr(bitmap, bitmap.width, bitmap.height, canvas);
      bitmap.close();
      if (text) await accept(text);
      else scanMessage = 'Không thấy mã QR trong ảnh này.';
    } catch {
      scanMessage = 'Không mở được ảnh này.';
    }
  }

  let pending = $state<PairResult | null>(null);
  let ownPin = $state('');
  let otherPin = $state('');
  let pinError = $state('');

  async function accept(text: string) {
    connecting = true;
    scanMessage = 'Đang kết nối…';
    try {
      const res = await api.pairAccept(text);
      closeScan();
      if (res.state === 'diary_pins_required') {
        ownPin = '';
        otherPin = '';
        pinError = '';
        pending = res;
      } else {
        finish(res.device);
      }
    } catch (e) {
      scanMessage = errorMessage(e);
      // Gives time to read the message before the same code is tried again.
      await new Promise((r) => setTimeout(r, 2500));
    } finally {
      connecting = false;
    }
  }

  function finish(device: PairedDevice) {
    knownIds.add(device.id);
    showToast(`Đã ghép đôi với ${device.name}`);
    onChanged();
  }

  async function resolvePins() {
    if (!pending) return;
    if (!/^\d{6}$/.test(ownPin) || !/^\d{6}$/.test(otherPin)) {
      pinError = 'Mã PIN phải gồm 6 chữ số';
      return;
    }
    connecting = true;
    pinError = '';
    try {
      const device = await api.pairResolveDiary(pending.pairing_id, ownPin, otherPin);
      pending = null;
      finish(device);
    } catch (e) {
      pinError = errorMessage(e);
      if (isAppError(e) && (e.code === 'NOT_FOUND' || e.code === 'NETWORK')) {
        pinError += ' Hãy hủy và quét lại mã mới.';
      }
    } finally {
      connecting = false;
    }
  }

  function cancelPins() {
    if (!pending) return;
    api.pairCancel(pending.pairing_id).catch(() => {});
    pending = null;
  }

  let syncing = $state(false);
  async function syncNow() {
    if (syncing) return;
    syncing = true;
    try {
      await allowNetwork();
      const after = await api.syncNow();
      showToast(
        after.state === 'synced'
          ? 'Đã đồng bộ'
          : after.state === 'syncing'
            ? 'Đã kết nối, đang đồng bộ tiếp'
            : syncProblemText(after.problem) || 'Chưa kết nối được với máy kia'
      );
      onChanged();
    } catch (e) {
      showToast(errorMessage(e));
    } finally {
      syncing = false;
    }
  }

  async function allowNetwork() {
    await api.syncAllowNetwork().catch(() => null);
  }

  let logOpen = $state(false);
  let log = $state<SyncLogEntry[]>([]);
  $effect(() => {
    void sync;
    if (!logOpen) return;
    api
      .syncLog()
      .then((r) => (log = r.entries))
      .catch((e) => showToast(errorMessage(e)));
  });

  function logTime(e: SyncLogEntry): string {
    return `${formatDueShort(e.last_at)}${e.count > 1 ? ` (${e.count} lần từ ${formatHhMmUtc(e.first_at)})` : ''}`;
  }

  async function copyLog() {
    const text = log.map((e) => `${logTime(e)} · ${e.device_name} · ${syncLogText(e)}`).join('\n');
    try {
      await navigator.clipboard.writeText(text);
      showToast('Đã sao chép nhật ký đồng bộ');
    } catch {
      showToast('Không sao chép được');
    }
  }

  async function saveName() {
    const name = deviceName.trim();
    if (!name || name === sync.this_device_name) return;
    try {
      await api.deviceRename(name);
      showToast('Đã đổi tên máy');
      onChanged();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function revoke(device: PairedDevice) {
    askConfirm({
      title: 'Gỡ ghép đôi',
      body: `Ngừng đồng bộ với “${device.name}”? Mỗi máy vẫn giữ nguyên dữ liệu đang có.`,
      confirmLabel: 'Gỡ',
      onConfirm: async () => {
        await api.pairRevoke(device.id);
        showToast('Đã gỡ ghép đôi');
        onChanged();
      }
    });
  }

  function onKey(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    bigOpen = false;
    if (scanOpen) closeScan();
    if (pending) cancelPins();
  }

  onMount(() => () => {
    gone = true;
    hideOffer();
    stopCamera();
    cancelPins();
  });
</script>

<svelte:window onkeydown={onKey} />

<div class="hang" style="align-items:flex-start;gap:22px">
  <div>
    <div class="qr" data-id="cd-ma-qr" class:qr-trong={!offerSvg}>
      {#if offerSvg}
        <button class="phong-to" aria-label="Phóng to mã QR" onclick={() => (bigOpen = true)}>{@html offerSvg}</button>
      {:else}
        <button class="nut-nho" data-id="cd-hien-qr" onclick={() => {
            bigOpen = true;
            allowNetwork().then(showOffer);
          }}>Hiện mã QR</button>
      {/if}
    </div>
    {#if offerSvg}
      <button class="nut-nho" style="margin-top:8px;width:150px" onclick={hideOffer}>Ẩn mã</button>
    {/if}
  </div>
  <div style="flex:1;min-width:240px;display:flex;flex-direction:column;gap:12px">
    <p class="mo-ta">
      Bấm <b>Hiện mã QR</b> trên một máy, rồi ở máy kia vào Cài đặt → <b>Quét mã QR</b> và hướng camera vào mã.
      Windows có thể hỏi quyền mạng: hãy chọn cho phép ở mạng riêng (Private).
    </p>
    {#if offerError}
      <p class="nho loi">{offerError}</p>
    {/if}
    <div><button class="nut" data-id="cd-quet-qr" onclick={openScan}>📷 Quét mã QR</button></div>
    <div class="nhom-o">
      <label class="nhan-o" for="cd-ten-may">Tên máy này</label>
      <div class="hang" style="flex-wrap:nowrap">
        <input
          id="cd-ten-may"
          class="o-dien"
          data-id="cd-ten-may"
          maxlength="60"
          bind:value={deviceName}
          onkeydown={(e) => {
            if (e.key === 'Enter') saveName();
          }}
        />
        <button class="nut-phu" onclick={saveName}>Đổi tên</button>
      </div>
    </div>
    {#if sync.devices.length > 0 && sync.problem !== 'none'}
      <p class="nho loi" data-id="cd-su-co-dong-bo">{syncProblemText(sync.problem)}</p>
    {/if}
    {#each sync.devices as device (device.id)}
      <div class="dong-thiet-bi" data-id="tb-{device.id}">
        <div class="bieu">{device.type === 'phone' ? '📱' : '💻'}</div>
        <div class="gian">
          <b>{device.name}</b>
          <p class="nho">
            <span class="den" class:den-xanh={device.connected} class:den-xam={!device.connected}></span>
            {device.connected ? 'Đang kết nối' : 'Mất kết nối'} · đồng bộ lần cuối {formatSyncedAt(
              device.last_synced_at,
              Date.now()
            )}
          </p>
        </div>
        <button class="nut-nho" onclick={() => revoke(device)}>Gỡ</button>
      </div>
    {/each}
    {#if sync.devices.length > 0}
      <div>
        <button class="nut-phu" data-id="cd-dong-bo-ngay" disabled={syncing} onclick={syncNow}>
          {syncing ? 'Đang đồng bộ…' : 'Đồng bộ ngay'}
        </button>
      </div>
      <details data-id="cd-nhat-ky-dong-bo" bind:open={logOpen}>
        <summary>Nhật ký đồng bộ</summary>
        {#if log.length === 0}
          <p class="nho">Chưa có gì.</p>
        {:else}
          <ul class="nhat-ky-dong-bo">
            {#each log as e (`${e.first_at}-${e.kind}-${e.device_name}-${e.reason}`)}
              <li><b>{logTime(e)}</b> · {e.device_name} · {syncLogText(e)}</li>
            {/each}
          </ul>
          <button class="nut-nho" data-id="cd-chep-nhat-ky" onclick={copyLog}>Sao chép</button>
        {/if}
      </details>
    {/if}
  </div>
</div>

{#if bigOpen && offerSvg}
  <div class="o-bat-len" out:fadeOut data-id="o-ma-qr-lon">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-ma-qr-lon-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-ma-qr-lon-tieu-de">Mã QR của máy này</h2>
        <button class="nut-icon" aria-label="Đóng" onclick={() => (bigOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="qr-lon">{@html offerSvg}</div>
        <p class="mo-ta">Trên máy kia: Cài đặt → <b>Quét mã QR</b>. Mã tự đổi sau vài phút và chỉ dùng được một lần.</p>
      </div>
    </div>
  </div>
{/if}

{#if scanOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-quet-qr">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-quet-qr-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-quet-qr-tieu-de">Quét mã QR</h2>
        <button class="nut-icon" data-id="o-quet-qr-dong" aria-label="Đóng" onclick={closeScan}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        {#if nativeScan}
          <button class="nut" data-id="qr-quet-lai" disabled={connecting} onclick={scanWithPhone}>📷 Quét lại</button>
        {:else}
          <div class="khung-quet" data-id="khung-camera">
            <!-- svelte-ignore a11y_media_has_caption -->
            <video bind:this={video} playsinline muted></video>
            <span>Hướng camera vào mã QR trên máy kia</span>
          </div>
        {/if}
        {#if scanMessage}
          <p class="mo-ta" role="status">{scanMessage}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <label class="nut-phu" style="margin-right:auto">
          Chọn ảnh mã QR
          <input type="file" accept="image/*" hidden onchange={readPicture} />
        </label>
        <button class="nut-phu" data-id="qr-huy" onclick={closeScan}>Hủy</button>
      </div>
    </div>
  </div>
{/if}

{#if pending}
  <div class="o-bat-len" out:fadeOut data-id="o-gop-nhat-ky">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-gop-nhat-ky-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-gop-nhat-ky-tieu-de">Cả hai máy đều có nhật ký</h2>
        <button class="nut-icon" aria-label="Đóng" onclick={cancelPins}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <p class="mo-ta">
          Nhập PIN của cả hai máy để gộp nhật ký. Sau khi gộp, cả hai máy dùng PIN của
          <b>{pending.device.name}</b>. Bấm Hủy thì không máy nào thay đổi.
        </p>
        <div class="nhom-o">
          <label class="nhan-o" for="gd-pin-minh">PIN nhật ký máy này</label>
          <input id="gd-pin-minh" type="password" inputmode="numeric" maxlength="6" class="o-dien" bind:value={ownPin} />
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="gd-pin-kia">PIN nhật ký của {pending.device.name}</label>
          <input id="gd-pin-kia" type="password" inputmode="numeric" maxlength="6" class="o-dien" bind:value={otherPin} />
        </div>
        {#if pinError}
          <p class="nho loi">{pinError}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" onclick={cancelPins}>Hủy</button>
        <button class="nut" disabled={connecting} onclick={resolvePins}>Gộp và ghép đôi</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .qr-trong {
    display: grid;
    place-items: center;
  }
  .phong-to {
    width: 100%;
    height: 100%;
    padding: 0;
    border: 0;
    background: none;
    cursor: zoom-in;
  }
  .qr-lon :global(svg) {
    display: block;
    width: 100%;
    height: auto;
  }
  .loi {
    color: var(--nguy-hiem);
    font-weight: 700;
  }
  summary {
    cursor: pointer;
    font-weight: 700;
  }
  .nhat-ky-dong-bo {
    max-height: 260px;
    margin: 8px 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
    font-size: 13px;
  }
  .nhat-ky-dong-bo li {
    padding: 5px 0;
    border-bottom: 1px solid var(--vien);
  }
  .khung-quet {
    overflow: hidden;
  }
  video {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .khung-quet::before {
    z-index: 1;
  }
  .khung-quet span {
    z-index: 1;
  }
</style>
