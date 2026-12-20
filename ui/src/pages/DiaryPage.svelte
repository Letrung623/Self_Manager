<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, isAppError } from '../lib/api';
  import { formatDdMmYyyy, formatHhMmUtc, formatRecoveryCode, HEADER_WEEKDAYS } from '../lib/format';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { DiaryLine, DiaryStatus } from '../lib/types';

  type SubScreen = 'setup' | 'lock' | 'today' | 'old_view' | 'old_edit';

  /** autoSubmit: unlock as soon as the sixth digit is typed (phone keypad). */
  let { autoSubmit = false }: { autoSubmit?: boolean } = $props();

  let status = $state<DiaryStatus>({
    state: 'none',
    has_recovery_code: false,
    retry_after_s: 0
  });
  let subScreen = $state<SubScreen>('lock');
  let todayDate = $state('');

  // Setup S-14
  let setupStep = $state<'pin1' | 'pin2' | 'recovery'>('pin1');
  let setupPin1 = $state('');
  let setupPin2 = $state('');
  let setupRecoveryCode = $state('');
  let setupError = $state('');

  // Lock S-08
  let pinInput = $state('');
  let lockError = $state('');
  let retryLeft = $state(0);
  let unifyOwn = $state('');
  let unifyOther = $state('');

  // Recovery / Erase dialog o-dung-ma-khoi-phuc
  let recoverOpen = $state(false);
  let recoverMode = $state<'code' | 'erase'>('code');
  let recoverCode = $state('');
  let recoverPhrase = $state('');
  let recoverNewPin1 = $state('');
  let recoverNewPin2 = $state('');
  let recoverError = $state('');
  let eraseRecoveryShown = $state('');

  // Today S-09
  let openedDate = $state('');
  let todayText = $state('');
  let savedAtMs = $state<number | null>(null);
  let dirty = $state(false);
  let saving = $state(false);
  let reviewLines = $state<DiaryLine[]>([]);
  let reviewNext = $state<string | null>(null);
  let reviewMobileOpen = $state(false);
  let autosaveTimer: ReturnType<typeof setTimeout> | null = null;

  // Old page S-10 / S-11
  let oldDate = $state('');
  let oldText = $state('');
  let oldEditText = $state('');

  function weekdayForIso(dateStr: string): string {
    if (!dateStr) return '';
    const [y, m, d] = dateStr.split('-').map(Number);
    const dt = new Date(y, m - 1, d);
    const wd = (dt.getDay() + 6) % 7; // Mon=0..Sun=6
    return HEADER_WEEKDAYS[wd] ?? '';
  }

  export async function reload() {
    try {
      const [st, appSt] = await Promise.all([api.diaryStatus(), api.appState()]);
      status = st;
      todayDate = appSt.today;
      retryLeft = st.retry_after_s;

      if (st.state === 'none') {
        if (subScreen !== 'setup' || setupStep !== 'recovery') {
          setupStep = 'pin1';
          setupPin1 = '';
          setupPin2 = '';
          setupError = '';
        }
        subScreen = 'setup';
      } else if (st.state === 'unlocked') {
        if (subScreen === 'lock' || subScreen === 'setup') {
          await openTodayPage(appSt.today);
        } else {
          await loadReviewList();
        }
      } else {
        subScreen = 'lock';
      }
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function openTodayPage(targetDate: string) {
    openedDate = targetDate;
    const [page, listRes] = await Promise.all([
      api.diaryGet(targetDate),
      api.diaryList()
    ]);
    todayText = page.text;
    savedAtMs = page.saved_at;
    dirty = false;
    reviewLines = listRes.lines;
    reviewNext = listRes.next;
    subScreen = 'today';
  }

  async function loadReviewList() {
    const res = await api.diaryList();
    reviewLines = res.lines;
    reviewNext = res.next;
  }

  async function loadMoreReview() {
    if (!reviewNext) return;
    try {
      const res = await api.diaryList(reviewNext);
      reviewLines = [...reviewLines, ...res.lines];
      reviewNext = res.next;
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  export function hasUnsavedEdit(): boolean {
    return subScreen === 'old_edit' && oldEditText !== oldText;
  }

  export function discardEdit() {
    oldEditText = oldText;
    subScreen = 'old_view';
  }

  function clearTexts() {
    todayText = '';
    oldText = '';
    oldEditText = '';
    pinInput = '';
    reviewLines = [];
    reviewNext = null;
    dirty = false;
  }

  /** Another device may have written to the open page. */
  async function onDataChanged() {
    const before = status.state;
    if (before !== 'unlocked') {
      const st = await api.diaryStatus().catch(() => null);
      if (st && st.state !== before && setupStep !== 'recovery') await reload();
      return;
    }
    if (subScreen !== 'today' || dirty || saving) return;
    try {
      const page = await api.diaryGet(openedDate);
      if (!dirty && !saving && subScreen === 'today' && page.text !== todayText) {
        todayText = page.text;
        savedAtMs = page.saved_at;
      }
      await loadReviewList();
    } catch {
      // Locked meanwhile: the diary_locked event shows the lock screen.
    }
  }

  async function submitUnify() {
    lockError = '';
    try {
      await api.diaryUnify(unifyOwn, unifyOther);
      unifyOwn = '';
      unifyOther = '';
      showToast('Đã gộp hai nhật ký thành một', 4000);
      await reload();
    } catch (e) {
      if (isAppError(e) && e.details.retry_after_s !== undefined) {
        retryLeft = e.details.retry_after_s;
      }
      lockError = errorMessage(e);
    }
  }

  export async function flushAndLock() {
    if (autosaveTimer) {
      clearTimeout(autosaveTimer);
      autosaveTimer = null;
    }
    if (status.state === 'unlocked' && dirty && openedDate) {
      try {
        await api.diarySave(openedDate, todayText);
      } catch {
        // Ignore if already locked
      }
    }
    if (status.state === 'unlocked' && hasUnsavedEdit()) {
      await api.diarySave(oldDate, oldEditText).catch(() => {});
    }
    if (status.state === 'unlocked') {
      await api.diaryLock().catch(() => {});
      clearTexts();
      await reload();
    }
  }

  onMount(() => {
    reload();
    const countdown = setInterval(() => {
      if (retryLeft > 0) retryLeft -= 1;
    }, 1000);
    const dayPoll = setInterval(async () => {
      try {
        const appSt = await api.appState();
        todayDate = appSt.today;
      } catch {
        // ignore
      }
    }, 15000);

    let unlistenLocked: (() => void) | null = null;
    api
      .onEvent('diary_locked', () => {
        if (autosaveTimer) clearTimeout(autosaveTimer);
        clearTexts();
        reload();
      })
      .then((u) => (unlistenLocked = u));
    let unlistenData: (() => void) | null = null;
    api.onEvent('data_changed', () => onDataChanged()).then((u) => (unlistenData = u));

    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        recoverOpen = false;
        return;
      }
      if (recoverOpen) return;
      if (subScreen === 'lock' && status.state !== 'locked') return;
      if (subScreen === 'lock') {
        if (/^\d$/.test(e.key)) {
          pressDigit(e.key);
        } else if (e.key === 'Backspace') {
          backspaceDigit();
        } else if (e.key === 'Enter' && pinInput.length === 6) {
          unlockWithPin();
        }
      } else if (subScreen === 'setup' && setupStep !== 'recovery') {
        if (/^\d$/.test(e.key)) {
          pressSetupDigit(e.key);
        } else if (e.key === 'Backspace') {
          backspaceSetupDigit();
        }
      }
    };
    window.addEventListener('keydown', onKey);
    return () => {
      clearInterval(countdown);
      clearInterval(dayPoll);
      unlistenLocked?.();
      unlistenData?.();
      window.removeEventListener('keydown', onKey);
      if (autosaveTimer) clearTimeout(autosaveTimer);
    };
  });

  function pressDigit(d: string) {
    if (pinInput.length >= 6) return;
    lockError = '';
    pinInput += d;
    if (autoSubmit && pinInput.length === 6 && retryLeft === 0) unlockWithPin();
  }

  function backspaceDigit() {
    pinInput = pinInput.slice(0, -1);
  }

  async function unlockWithPin() {
    if (pinInput.length !== 6) return;
    lockError = '';
    try {
      const res = await api.diaryUnlock(pinInput);
      pinInput = '';
      status = { ...status, state: 'unlocked', retry_after_s: 0 };
      await openTodayPage(res.today);
    } catch (e) {
      pinInput = '';
      if (isAppError(e) && e.details.retry_after_s !== undefined) {
        retryLeft = e.details.retry_after_s;
      }
      lockError = errorMessage(e);
    }
  }

  function pressSetupDigit(d: string) {
    setupError = '';
    if (setupStep === 'pin1') {
      if (setupPin1.length < 6) setupPin1 += d;
      if (setupPin1.length === 6) {
        setupStep = 'pin2';
      }
    } else if (setupStep === 'pin2') {
      if (setupPin2.length < 6) setupPin2 += d;
    }
  }

  function backspaceSetupDigit() {
    if (setupStep === 'pin1') setupPin1 = setupPin1.slice(0, -1);
    else if (setupStep === 'pin2') {
      if (setupPin2.length > 0) setupPin2 = setupPin2.slice(0, -1);
      else setupStep = 'pin1';
    }
  }

  async function submitSetup() {
    if (setupPin1.length !== 6 || setupPin2.length !== 6) return;
    if (setupPin1 !== setupPin2) {
      setupError = 'Hai lần nhập PIN không khớp, hãy thử lại';
      setupStep = 'pin1';
      setupPin1 = '';
      setupPin2 = '';
      return;
    }
    try {
      const res = await api.diarySetup(setupPin1);
      setupRecoveryCode = res.recovery_code;
      setupPin1 = '';
      setupPin2 = '';
      setupStep = 'recovery';
    } catch (e) {
      setupError = errorMessage(e);
    }
  }

  async function finishSetupRecovery() {
    setupRecoveryCode = '';
    await reload();
  }

  function onTodayInput() {
    dirty = true;
    if (autosaveTimer) clearTimeout(autosaveTimer);
    autosaveTimer = setTimeout(() => {
      saveToday();
    }, 1000);
  }

  async function saveToday() {
    if (!openedDate) return;
    saving = true;
    try {
      const sent = todayText;
      const res = await api.diarySave(openedDate, sent);
      savedAtMs = res.saved_at;
      dirty = todayText !== sent;
      await loadReviewList();
    } catch (e) {
      showToast(errorMessage(e));
    } finally {
      saving = false;
    }
  }

  async function openOldPage(dateStr: string) {
    if (subScreen === 'today' && dirty) {
      await saveToday();
    }
    try {
      const page = await api.diaryGet(dateStr);
      oldDate = page.date;
      oldText = page.text;
      oldEditText = page.text;
      reviewMobileOpen = false;
      subScreen = 'old_view';
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function saveOldEdit() {
    try {
      await api.diarySave(oldDate, oldEditText);
      oldText = oldEditText;
      subScreen = 'old_view';
      await loadReviewList();
      showToast('Đã lưu trang nhật ký');
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  /** Runs `then` at once, or after the owner agrees to drop an unsaved edit. */
  function afterDiscard(then: () => Promise<void> | void) {
    if (!hasUnsavedEdit()) {
      discardEdit();
      then();
      return;
    }
    askConfirm({
      title: 'Bỏ thay đổi?',
      body: 'Nội dung vừa sửa chưa lưu sẽ bị hủy.',
      confirmLabel: 'Bỏ thay đổi',
      onConfirm: () => {
        discardEdit();
        return then();
      }
    });
  }

  const cancelOldEdit = () => afterDiscard(() => {});
  const backFromEdit = () => afterDiscard(() => openTodayPage(openedDate || todayDate));

  function openRecover(mode: 'code' | 'erase') {
    recoverMode = mode;
    recoverCode = '';
    recoverPhrase = '';
    recoverNewPin1 = '';
    recoverNewPin2 = '';
    recoverError = '';
    eraseRecoveryShown = '';
    recoverOpen = true;
  }

  async function submitRecover() {
    recoverError = '';
    if (recoverNewPin1.length !== 6 || recoverNewPin1 !== recoverNewPin2) {
      recoverError = 'Mã PIN mới phải gồm 6 chữ số và khớp nhau';
      return;
    }
    try {
      if (recoverMode === 'code') {
        const res = await api.diaryRecover(formatRecoveryCode(recoverCode), recoverNewPin1);
        recoverOpen = false;
        recoverCode = '';
        recoverNewPin1 = '';
        recoverNewPin2 = '';
        status = { ...status, state: 'unlocked', retry_after_s: 0 };
        await openTodayPage(res.today);
        showToast('Đã mở khóa và đặt mã PIN mới');
      } else {
        const res = await api.diaryErase(recoverPhrase, recoverNewPin1);
        eraseRecoveryShown = res.recovery_code;
        recoverPhrase = '';
        recoverNewPin1 = '';
        recoverNewPin2 = '';
      }
    } catch (e) {
      recoverError = errorMessage(e);
    }
  }

  const pastLines = $derived(reviewLines.filter((l) => l.date !== openedDate));
</script>

{#if subScreen === 'setup'}
  <section data-page data-id="trang-nhat-ky-thiet-lap" data-menu="trang-nhat-ky-khoa" data-feature="nhat-ky">
    <div class="trang">
      <div class="man-khoa">
        <div class="hop-khoa" data-id="man-thiet-lap-pin">
          <div class="o-khoa">🔐</div>
          {#if setupStep === 'recovery'}
            <div>
              <h1 style="font-size:22px">Mã khôi phục của bạn</h1>
              <p class="mo-ta">Chép mã này ra giấy hoặc nơi an toàn. Chỉ hiện một lần, phòng khi quên PIN.</p>
            </div>
            <div class="ma-khoi-phuc" style="width:100%">{setupRecoveryCode}</div>
            <button class="nut nut-vang" style="width:100%" onclick={finishSetupRecovery}>Tôi đã chép lại</button>
          {:else}
            <div>
              <h1 style="font-size:22px">Đặt mã PIN Nhật ký</h1>
              <p class="mo-ta">
                {setupStep === 'pin1' ? 'Tạo mã PIN 6 số để khóa nhật ký.' : 'Nhập lại 6 số vừa chọn để xác nhận.'}
              </p>
            </div>
            {@const curPin = setupStep === 'pin1' ? setupPin1 : setupPin2}
            <div class="cham-pin">
              {#each [0, 1, 2, 3, 4, 5] as i}
                <span class:co={i < curPin.length}></span>
              {/each}
            </div>
            <div class="ban-phim">
              {#each ['1','2','3','4','5','6','7','8','9'] as d}
                <button onclick={() => pressSetupDigit(d)}>{d}</button>
              {/each}
              <span></span>
              <button onclick={() => pressSetupDigit('0')}>0</button>
              <button onclick={backspaceSetupDigit}>⌫</button>
            </div>
            {#if setupError}
              <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{setupError}</p>
            {/if}
            {#if setupStep === 'pin2'}
              <button
                class="nut nut-vang"
                style="width:100%"
                disabled={setupPin2.length !== 6}
                onclick={submitSetup}
              >Xác nhận tạo PIN</button>
            {/if}
          {/if}
        </div>
      </div>
    </div>
  </section>
{:else if subScreen === 'lock'}
  <section data-page data-id="trang-nhat-ky-khoa" data-menu="trang-nhat-ky-khoa" data-feature="nhat-ky">
    <div class="trang">
      <div class="man-khoa">
        <div class="hop-khoa" data-id="man-khoa-pin" data-feature="nhat-ky">
          <div class="o-khoa">🔒</div>
          {#if status.state === 'needs_recovery'}
            <div>
              <h1 style="font-size:22px">Cần mã khôi phục</h1>
              <p class="mo-ta">Nhật ký này đến từ bản dự phòng hoặc máy khác nên PIN cũ chưa dùng được ở đây. Nhập mã khôi phục một lần để đặt PIN mới.</p>
            </div>
            <button class="nut nut-vang" style="width:100%" data-id="nut-nhap-ma-khoi-phuc" onclick={() => openRecover('code')}>Nhập mã khôi phục</button>
          {:else if status.state === 'needs_unify'}
            <div>
              <h1 style="font-size:22px">Gộp hai nhật ký</h1>
              <p class="mo-ta">Hai máy đã tạo nhật ký riêng trước khi đồng bộ. Nhập PIN của cả hai để gộp thành một; từ đó dùng PIN của nhật ký tạo trước.</p>
            </div>
            <div class="nhom-o" style="width:100%;text-align:left">
              <label class="nhan-o" for="gop-pin-may-nay">PIN của máy này</label>
              <input id="gop-pin-may-nay" type="password" inputmode="numeric" maxlength="6" class="o-dien" bind:value={unifyOwn} />
            </div>
            <div class="nhom-o" style="width:100%;text-align:left">
              <label class="nhan-o" for="gop-pin-may-kia">PIN của máy kia</label>
              <input id="gop-pin-may-kia" type="password" inputmode="numeric" maxlength="6" class="o-dien" bind:value={unifyOther} />
            </div>
            {#if lockError}
              <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{lockError}</p>
            {/if}
            <button
              class="nut nut-vang"
              style="width:100%"
              data-id="nut-gop-nhat-ky"
              disabled={unifyOwn.length !== 6 || unifyOther.length !== 6 || retryLeft > 0}
              onclick={submitUnify}
            >{retryLeft > 0 ? `Đợi ${retryLeft} giây` : 'Gộp nhật ký'}</button>
          {:else}
          <div>
            <h1 style="font-size:22px">Nhật ký đang khóa</h1>
            <p class="mo-ta">Nhập mã PIN 6 số để mở.</p>
          </div>
          <div class="cham-pin" data-id="cham-pin" data-feature="nhat-ky">
            {#each [0, 1, 2, 3, 4, 5] as i}
              <span class:co={i < pinInput.length}></span>
            {/each}
          </div>
          <div class="ban-phim" data-id="ban-phim-pin" data-feature="nhat-ky">
            {#each ['1','2','3','4','5','6','7','8','9'] as d}
              <button data-id="phim-{d}" onclick={() => pressDigit(d)}>{d}</button>
            {/each}
            <span></span>
            <button data-id="phim-0" onclick={() => pressDigit('0')}>0</button>
            <button data-id="phim-xoa" onclick={backspaceDigit}>⌫</button>
          </div>
          {#if lockError}
            <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{lockError}</p>
          {/if}
          {#if retryLeft > 0}
            <p class="nho" style="color:var(--nguy-hiem);font-weight:700">Vui lòng đợi {retryLeft} giây trước khi thử lại.</p>
          {/if}
          <button
            class="nut nut-vang"
            style="width:100%"
            data-id="nut-mo-khoa"
            disabled={pinInput.length !== 6 || retryLeft > 0}
            onclick={unlockWithPin}
          >Mở khóa</button>
          <button
            class="nut-nho"
            data-id="nut-quen-pin"
            onclick={() => openRecover('code')}
          >Quên PIN? Dùng mã khôi phục</button>
          {/if}
        </div>
      </div>
    </div>
  </section>
{:else if subScreen === 'today'}
  <section data-page data-id="trang-nhat-ky" data-menu="trang-nhat-ky-khoa" data-feature="nhat-ky">
    <div class="trang">
      <div class="tieu-de-trang">
        <div>
          <h1>Nhật ký</h1>
          <p class="mo-ta">Mã hóa và chỉ lưu trên các máy của bạn.</p>
        </div>
        <div class="hang">
          {#if todayDate && openedDate && todayDate !== openedDate}
            <button class="nut-nho" onclick={() => openTodayPage(todayDate)}>Mở trang ngày mới ({formatDdMmYyyy(todayDate)})</button>
          {/if}
          <button
            class="nut-phu nut-xem-lai-dt"
            data-id="nut-xem-lai-nay"
            onclick={() => (reviewMobileOpen = !reviewMobileOpen)}
          >📚 Xem lại</button>
          <button
            class="nut-phu"
            data-id="nut-khoa-lai"
            onclick={flushAndLock}
          >🔒 Khóa lại</button>
        </div>
      </div>

      <div class="nk-bo-cuc">
        <div class="trang-vo" data-id="trang-vo-hom-nay" data-feature="nhat-ky">
          <div class="trang-vo-ngay">
            <span class="so">{formatDdMmYyyy(openedDate)}</span>
            <span class="thu">{weekdayForIso(openedDate)}</span>
            <span class="chip chip-xanh" style="margin-left:auto">
              {#if saving}
                ✎ Đang lưu...
              {:else if savedAtMs}
                ✎ Đang viết · đã lưu {formatHhMmUtc(savedAtMs)}
              {:else}
                ✎ Đang viết
              {/if}
            </span>
          </div>
          <textarea
            class="giay-ke"
            data-id="o-viet-nhat-ky"
            placeholder="Hôm nay thế nào?"
            spellcheck="false"
            autocomplete="off"
            bind:value={todayText}
            oninput={onTodayInput}
          ></textarea>
        </div>

        <aside class="the xem-lai-cot" data-id="xem-lai-nay" hidden={!reviewMobileOpen} style="padding:12px">
          <h3 style="padding:4px 12px 8px">Xem lại</h3>
          {#each pastLines as line (line.date)}
            <button class="dong-xem-lai" onclick={() => openOldPage(line.date)}>
              <b>{formatDdMmYyyy(line.date)} · {weekdayForIso(line.date)}</b>
              <span>{line.first_line || '(Trống)'}</span>
            </button>
          {/each}
          {#if pastLines.length === 0}
            <p class="nho" style="padding:8px 12px">Chưa có trang nhật ký nào trước đây.</p>
          {/if}
          {#if reviewNext}
            <button class="nut-nho" style="margin:8px 12px" onclick={loadMoreReview}>Xem thêm</button>
          {/if}
        </aside>
      </div>
    </div>
  </section>
{:else if subScreen === 'old_view'}
  <section data-page data-id="trang-nhat-ky-cu" data-menu="trang-nhat-ky-khoa" data-feature="nhat-ky">
    <div class="trang">
      <div class="tieu-de-trang">
        <div>
          <button
            class="nut-nho"
            data-id="trang-nhat-ky-cu-ve-hom-nay"
            onclick={() => openTodayPage(openedDate || todayDate)}
          >← Về hôm nay</button>
        </div>
        <div class="hang">
          <button
            class="nut-phu nut-xem-lai-dt"
            data-id="nut-xem-lai-cu"
            onclick={() => (reviewMobileOpen = !reviewMobileOpen)}
          >📚 Xem lại</button>
          <button
            class="nut-phu"
            data-id="nut-chinh-sua-ngay-cu"
            onclick={() => {
              oldEditText = oldText;
              subScreen = 'old_edit';
            }}
          >✎ Chỉnh sửa</button>
        </div>
      </div>

      <div class="nk-bo-cuc">
        <div class="trang-vo" data-id="trang-nhat-ky-cu-vo">
          <div class="trang-vo-ngay">
            <span class="so">{formatDdMmYyyy(oldDate)}</span>
            <span class="thu">{weekdayForIso(oldDate)}</span>
            <span class="nhan-chi-xem" style="margin-left:auto">👁 Chỉ xem</span>
          </div>
          <div class="giay-ke chi-xem" data-id="noi-dung-ngay-cu" style="white-space:pre-wrap">{oldText}</div>
        </div>

        <aside class="the xem-lai-cot" data-id="xem-lai-cu" hidden={!reviewMobileOpen} style="padding:12px">
          <h3 style="padding:4px 12px 8px">Xem lại</h3>
          {#each pastLines as line (line.date)}
            <button
              class="dong-xem-lai"
              class:dang-chon={line.date === oldDate}
              onclick={() => openOldPage(line.date)}
            >
              <b>{formatDdMmYyyy(line.date)} · {weekdayForIso(line.date)}</b>
              <span>{line.first_line || '(Trống)'}</span>
            </button>
          {/each}
          {#if reviewNext}
            <button class="nut-nho" style="margin:8px 12px" onclick={loadMoreReview}>Xem thêm</button>
          {/if}
        </aside>
      </div>
    </div>
  </section>
{:else}
  <section data-page data-id="trang-nhat-ky-cu-sua" data-menu="trang-nhat-ky-khoa" data-feature="nhat-ky">
    <div class="trang">
      <div class="tieu-de-trang">
        <div>
          <button
            class="nut-nho"
            data-id="trang-nhat-ky-cu-sua-ve-hom-nay"
            onclick={backFromEdit}
          >← Về hôm nay</button>
        </div>
        <div class="hang">
          <button class="nut-phu" data-id="nut-huy-sua-cu" onclick={cancelOldEdit}>Hủy</button>
          <button class="nut" data-id="nut-luu-sua-cu" onclick={saveOldEdit}>Lưu</button>
        </div>
      </div>
      <div class="nk-bo-cuc">
        <div class="trang-vo" data-id="trang-nhat-ky-cu-sua-vo">
          <div class="trang-vo-ngay">
            <span class="so">{formatDdMmYyyy(oldDate)}</span>
            <span class="thu">{weekdayForIso(oldDate)}</span>
            <span class="chip chip-xanh" style="margin-left:auto">✎ Đang sửa</span>
          </div>
          <textarea
            class="giay-ke"
            data-id="o-sua-ngay-cu"
            spellcheck="false"
            autocomplete="off"
            bind:value={oldEditText}
          ></textarea>
        </div>
      </div>
    </div>
  </section>
{/if}

{#if recoverOpen}
  <div class="o-bat-len" data-id="o-dung-ma-khoi-phuc">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-dung-ma-khoi-phuc-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-dung-ma-khoi-phuc-tieu-de">{eraseRecoveryShown ? 'Đã tạo lại Nhật ký' : recoverMode === 'code' ? 'Mở bằng mã khôi phục' : 'Xóa nhật ký và đặt PIN mới'}</h2>
        <button class="nut-icon" data-id="o-dung-ma-khoi-phuc-dong" onclick={() => (recoverOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        {#if eraseRecoveryShown}
          <p class="mo-ta">Nhật ký cũ đã được xóa trắng. Hãy chép lại mã khôi phục mới bên dưới:</p>
          <div class="ma-khoi-phuc">{eraseRecoveryShown}</div>
        {:else if recoverMode === 'code'}
          <p class="mo-ta">Nhập mã khôi phục bạn đã chép lại khi tạo trong Cài đặt.</p>
          <input
            class="o-dien"
            placeholder="XXXX-XXXX-XXXX-XXXX"
            style="font-family:ui-monospace,monospace;letter-spacing:.08em"
            data-id="o-nhap-ma-khoi-phuc"
            bind:value={recoverCode}
          />
          <div class="luoi luoi-2">
            <div class="nhom-o">
              <label class="nhan-o" for="kp-pin1">PIN mới (6 số)</label>
              <input id="kp-pin1" type="password" inputmode="numeric" maxlength="6" class="o-dien" bind:value={recoverNewPin1} />
            </div>
            <div class="nhom-o">
              <label class="nhan-o" for="kp-pin2">Nhập lại PIN mới</label>
              <input id="kp-pin2" type="password" inputmode="numeric" maxlength="6" class="o-dien" bind:value={recoverNewPin2} />
            </div>
          </div>
          <button
            class="nut-nho nut-nguy"
            style="align-self:flex-start"
            onclick={() => {
              recoverMode = 'erase';
              recoverError = '';
            }}
          >Mất cả PIN lẫn mã khôi phục? Xóa nhật ký và đặt PIN mới</button>
        {:else}
          <p class="mo-ta">Thao tác này sẽ xóa toàn bộ các trang nhật ký hiện có và không thể hoàn tác. Gõ chính xác <b>XOA NHAT KY</b> để xác nhận.</p>
          <input class="o-dien" placeholder="XOA NHAT KY" bind:value={recoverPhrase} />
          <div class="luoi luoi-2">
            <div class="nhom-o">
              <label class="nhan-o" for="er-pin1">PIN mới (6 số)</label>
              <input id="er-pin1" type="password" inputmode="numeric" maxlength="6" class="o-dien" bind:value={recoverNewPin1} />
            </div>
            <div class="nhom-o">
              <label class="nhan-o" for="er-pin2">Nhập lại PIN mới</label>
              <input id="er-pin2" type="password" inputmode="numeric" maxlength="6" class="o-dien" bind:value={recoverNewPin2} />
            </div>
          </div>
        {/if}
        {#if recoverError}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{recoverError}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        {#if eraseRecoveryShown}
          <button
            class="nut"
            onclick={() => {
              recoverOpen = false;
              eraseRecoveryShown = '';
              reload();
            }}
          >Tôi đã chép lại</button>
        {:else}
          <button class="nut-phu" data-id="kp-huy" onclick={() => (recoverOpen = false)}>Hủy</button>
          <button class="nut" data-id="kp-mo" onclick={submitRecover}>
            {recoverMode === 'code' ? 'Mở khóa & đặt PIN mới' : 'Xóa nhật ký & đặt PIN mới'}
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}
