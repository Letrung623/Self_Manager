<script lang="ts">
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { api, errorMessage, isAppError, onEvents } from '../lib/api';
  import { askDiscard } from '../lib/dismiss';
  import { formatSyncedAt } from '../lib/format';
  import NoteColors from '../components/NoteColors.svelte';
  import {
    createNoteEditor,
    cycleHeading,
    toggleBold,
    toggleCode,
    toggleList,
    toggleTask,
    type NoteEditor
  } from '../lib/noteEditor';
  import { copyImage, forgetImages, imageMenu, onAndroid, pastedImage, storeImage } from '../lib/noteImages';
  import { noteStyle } from '../lib/noteLooks';
  import { fadeOut, rowIn, rowMs, rowOut } from '../lib/motion';
  import { dragsWindow, setWindowTitle, type FloatingNote } from '../lib/noteWindow';
  import { askConfirm, orToast, showToast } from '../lib/uiState.svelte';
  import type { Note, NoteFolderStatus, NoteItem } from '../lib/types';

  let { floating = null }: { floating?: FloatingNote | null } = $props();

  type Current = {
    key: number;
    id: string | null;
    version: string;
    start: string;
    color: string | null;
    wantedColor: string | null;
    storingColor: boolean;
  };

  const SAVE_AFTER_MS = 600;
  const RETRY_AFTER_MS = 5000;
  const UNTITLED = 'Chưa có tên';

  let notes = $state<NoteItem[]>([]);
  let loaded = $state(false);
  let current = $state.raw<Current | null>(null);
  let currentId = $state<string | null>(null);
  let title = $state('');
  let color = $state<string | null>(null);
  let status = $state<'saved' | 'pending' | 'failed'>('saved');

  let editor: NoteEditor | undefined;
  let body = '';
  let can = $state.raw({ undo: false, redo: false });
  let titleBox = $state<HTMLInputElement>();
  let page = $state<HTMLElement>();
  let dirty = false;
  let saving: Promise<boolean> | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let keys = 0;
  let picker = $state<HTMLInputElement>();
  let adding = $state(0);
  let menu = $state<{ id: string; x: number; y: number } | null>(null);
  let settingsAt = $state<{ x: number; y: number; whole: boolean } | null>(null);
  let colorsAt = $state<{ x: number; y: number } | null>(null);
  let returned = $state(false);
  let onTop = $state(false);
  let folder = $state<NoteFolderStatus | null>(null);
  const hasFolder = !onAndroid();

  async function loadList() {
    if (floating) return;
    await orToast(async () => {
      notes = (await api.noteList()).notes;
      loaded = true;
    });
  }

  function edited() {
    dirty = true;
    status = 'pending';
    clearTimeout(timer);
    timer = setTimeout(flush, SAVE_AFTER_MS);
  }

  async function store(target: Current): Promise<boolean> {
    const [name, words] = [title, body];
    dirty = false;
    try {
      if (target.id) {
        const saved = await api.noteSave(target.id, name, words, target.version);
        target.version = saved.note.version;
        if (saved.kept_other_copy) {
          showToast('Ghi chú này vừa được sửa ở máy khác. Bản kia được giữ riêng trong danh sách.', 6000);
        }
      } else if (name.trim() || words.trim()) {
        const note = await api.noteCreate(name, words);
        target.id = note.id;
        target.version = note.version;
        if (current === target) currentId = note.id;
        void storeColor(target);
      }
      if (!dirty) status = 'saved';
      return true;
    } catch (e) {
      dirty = true;
      status = 'failed';
      showToast(errorMessage(e));
      return false;
    }
  }

  function chooseColor(id: string | null) {
    if (!current) return;
    color = current.wantedColor = id;
    void storeColor(current);
  }

  async function storeColor(target: Current) {
    if (target.storingColor) return;
    target.storingColor = true;
    try {
      while (target.id && target.color !== target.wantedColor) {
        const next = target.wantedColor;
        await api.noteSetColor(target.id, next);
        target.color = next;
      }
    } catch (e) {
      showColor(target, target.color);
      showToast(errorMessage(e));
    } finally {
      target.storingColor = false;
    }
  }

  function showColor(target: Current, id: string | null) {
    target.color = target.wantedColor = id;
    if (current === target) color = id;
  }

  export async function flush(): Promise<boolean> {
    clearTimeout(timer);
    while (saving || dirty) {
      if (!saving) {
        if (!current) return true;
        saving = store(current).finally(() => (saving = null));
      }
      if (!(await saving)) {
        clearTimeout(timer);
        timer = setTimeout(flush, RETRY_AFTER_MS);
        return false;
      }
    }
    return true;
  }

  export function discard() {
    clearTimeout(timer);
    dirty = false;
    show(null);
  }

  async function putAway() {
    show(null);
    const id = floating?.id;
    if (id) await orToast(() => api.noteUnpin(id));
  }

  async function leaveThen(next: () => void | Promise<void>) {
    if (await flush()) {
      await next();
      return;
    }
    askDiscard('Ghi chú đang mở chưa lưu được.', () => {
      discard();
      return next();
    });
  }

  function show(note: Pick<Note, 'version' | 'title' | 'body' | 'color'> & { id: string | null } | null) {
    returned = !note && !!current;
    current = note && {
      key: ++keys,
      id: note.id,
      version: note.version,
      start: note.body,
      color: note.color,
      wantedColor: note.color,
      storingColor: false
    };
    color = note?.color ?? null;
    colorsAt = null;
    body = note?.body ?? '';
    currentId = note?.id ?? null;
    title = note?.title ?? '';
    status = 'saved';
  }

  export function open(id: string) {
    if (id === currentId) return;
    return leaveThen(async () => {
      try {
        const note = await api.noteGet(id);
        if (await flush()) show(note);
      } catch (e) {
        showToast(errorMessage(e));
        await loadList();
      }
    });
  }

  export function add() {
    return leaveThen(() => {
      show({ id: null, version: '', title: '', body: '', color: null });
      setTimeout(() => titleBox?.focus());
    });
  }

  export function close() {
    return leaveThen(putAway);
  }

  async function openFloating({ id }: FloatingNote) {
    try {
      show(await api.noteGet(id));
    } catch (e) {
      if (isAppError(e) && e.code === 'NOT_FOUND') await putAway();
      else showToast(errorMessage(e));
    }
  }

  async function toggleOnTop() {
    const id = floating?.id;
    if (!id) return;
    await orToast(async () => {
      await api.noteSetOnTop(id, !onTop);
      onTop = !onTop;
    });
  }

  function openSettings(e: MouseEvent, whole = false) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    settingsAt = { x: box.left, y: box.bottom + 4, whole };
  }

  async function loadFolder() {
    if (floating || !hasFolder) return;
    await orToast(async () => {
      folder = await api.noteFolder();
    });
  }

  async function useFolder(path: string | null) {
    if (!(await flush())) return;
    folder = await api.noteFolderSet(path);
    showToast(path ? 'Ghi chú đã được lưu ra thư mục' : 'Đã thôi lưu ra thư mục');
  }

  async function chooseFolder() {
    settingsAt = null;
    await orToast(async () => {
      const path = await api.pickFolder();
      if (!path || path === folder?.path) return;
      const { files } = await api.noteFolderCheck(path);
      if (!files) {
        await useFolder(path);
        return;
      }
      askConfirm({
        title: 'Thư mục này đã có ghi chú',
        body: `${files} file .md trong ${path} sẽ được đưa vào app và đồng bộ sang máy đã ghép.`,
        confirmLabel: 'Dùng thư mục này',
        danger: false,
        onConfirm: () => useFolder(path)
      });
    });
  }

  function leaveFolder() {
    settingsAt = null;
    askConfirm({
      title: 'Thôi lưu ra thư mục?',
      body: `Ghi chú vẫn còn trong app. Các file trong ${folder?.path} được giữ nguyên, từ giờ không cập nhật nữa.`,
      confirmLabel: 'Thôi lưu',
      danger: false,
      onConfirm: () => useFolder(null)
    });
  }

  function folderProblem(f: NoteFolderStatus): string {
    if (f.problem === 'unavailable') return 'Không mở được thư mục. Ghi chú vẫn được lưu trong app.';
    if (f.problem === 'write_failed') return 'Chưa ghi được vào thư mục. App sẽ tự thử lại.';
    if (f.skipped.length) return `Không đọc được: ${f.skipped.join(', ')}`;
    return '';
  }

  async function pinToHome() {
    settingsAt = null;
    if (!(await flush())) return;
    const id = current?.id;
    if (!id) {
      showToast('Ghi chú này còn trống');
      return;
    }
    await orToast(async () => {
      if (!(await api.notePin(id)).added) showToast('Không thêm được vào màn hình chính của máy này');
    });
  }

  function remove() {
    settingsAt = null;
    askConfirm({
      title: 'Xóa ghi chú?',
      body: `“${title.trim() || UNTITLED}” sẽ bị xóa trên mọi máy đã ghép.`,
      confirmLabel: 'Xóa ghi chú',
      onConfirm: async () => {
        clearTimeout(timer);
        dirty = false;
        await saving;
        dirty = false;
        const id = current?.id;
        if (id) await api.noteDelete(id);
        show(null);
        showToast('Đã xóa ghi chú');
        await loadList();
      }
    });
  }

  async function followOtherDevice() {
    const target = current;
    if (!target?.id) return;
    try {
      const note = await api.noteGet(target.id);
      if (!target.storingColor) showColor(target, note.color);
      if (current !== target || dirty || saving || note.version === target.version) return;
      target.version = note.version;
      title = note.title;
      body = note.body;
      editor?.replace(note.title, note.body);
    } catch (e) {
      if (current !== target || dirty || saving || !isAppError(e) || e.code !== 'NOT_FOUND') return;
      await putAway();
      showToast('Ghi chú này đã được xóa');
    }
  }

  function mountEditor(host: HTMLElement, doc: string) {
    can = { undo: false, redo: false };
    const made = createNoteEditor({
      parent: host,
      title,
      doc,
      onEdit: (text) => {
        body = text;
        edited();
      },
      onTitle: (text) => {
        title = text;
        edited();
      },
      onHistory: (now) => (can = now),
      onImages: addImages,
      onHiddenPaste: () => void addImages()
    });
    editor = made;
    const menuOnImages = imageMenu(host, (id, x, y) => (menu = { id, x, y }));
    return {
      destroy() {
        menuOnImages.destroy();
        menu = null;
        made.view.destroy();
        if (editor === made) editor = undefined;
      }
    };
  }

  async function addImages(files?: Blob[]) {
    const target = editor;
    adding++;
    try {
      const pasted = files ? null : await pastedImage();
      for (const file of files ?? (pasted ? [pasted] : [])) {
        const name = await storeImage(file);
        if (!target || editor !== target) {
          showToast('Ảnh chưa được thêm vì bạn đã mở ghi chú khác');
          return;
        }
        target.insertImage(name);
      }
    } catch (e) {
      showToast(isAppError(e) ? errorMessage(e) : 'Không đọc được ảnh này');
    } finally {
      adding--;
    }
  }

  function onTitleKey(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.isComposing) return;
    e.preventDefault();
    editor?.view.focus();
  }

  function onTitleUndo(e: InputEvent) {
    if (e.inputType !== 'historyUndo' && e.inputType !== 'historyRedo') return;
    e.preventDefault();
    editor?.[e.inputType === 'historyUndo' ? 'undo' : 'redo']();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') closeMenus();
    if (e.defaultPrevented || !editor || !(e.ctrlKey || e.metaKey) || e.altKey) return;
    const at = e.target as HTMLElement;
    if (at !== document.body && !page?.contains(at)) return;
    const key = e.key.toLowerCase();
    const step = key === 'z' ? (e.shiftKey ? 'redo' : 'undo') : key === 'y' && !e.shiftKey ? 'redo' : null;
    if (!step) return;
    e.preventDefault();
    editor[step]();
  }

  function pickImages() {
    const files = [...(picker?.files ?? [])];
    if (picker) picker.value = '';
    if (files.length) void addImages(files);
  }

  async function onMenu(action: (id: string) => Promise<string>) {
    const id = menu?.id;
    menu = null;
    if (!id) return;
    try {
      showToast(await action(id));
    } catch (e) {
      showToast(isAppError(e) ? errorMessage(e) : 'Không copy được ảnh');
    }
  }

  const copy = async (id: string) => {
    await copyImage(id);
    return 'Đã copy ảnh';
  };
  const save = async (id: string) => {
    const saved = await api.noteImageSave(id);
    return `Đã lưu vào ${saved.place}: ${saved.file_name}`;
  };

  /** A page being swiped is translated, which would carry a fixed button along with it. */
  function onPhoneScreen(node: HTMLElement) {
    node.closest('.dt-app')?.append(node);
    return { destroy: () => node.remove() };
  }

  function keepInView(node: HTMLElement, at: { x: number; y: number }) {
    const view = window.visualViewport;
    const width = view?.width ?? window.innerWidth;
    const height = view?.height ?? window.innerHeight;
    node.style.left = `${Math.max(8, Math.min(at.x, width - node.offsetWidth - 8))}px`;
    node.style.top = `${Math.max(8, Math.min(at.y, height - node.offsetHeight - 8))}px`;
    node.style.transformOrigin = `${at.x - node.offsetLeft}px ${at.y - node.offsetTop}px`;
    (node.querySelector<HTMLElement>('input:checked') ?? node.querySelector('button'))?.focus();
  }

  const movesWindow = (box: HTMLInputElement) => (floating ? dragsWindow(box) : undefined);

  const closeMenus = () => (menu = settingsAt = colorsAt = null);

  const TOOLS = [
    { id: 'gc-tieu-de', label: 'Tiêu đề', glyph: 'H', command: cycleHeading },
    { id: 'gc-o-tick', label: 'Ô tick', glyph: '☑', command: toggleTask },
    { id: 'gc-gach-dong', label: 'Danh sách', glyph: '•', command: toggleList },
    { id: 'gc-dam', label: 'Chữ đậm', glyph: 'B', command: toggleBold },
    { id: 'gc-ma', label: 'Khối code', glyph: '</>', command: toggleCode }
  ];

  const STEPS = [
    { id: 'gc-hoan-tac', step: 'undo', label: 'Hoàn tác', keys: 'Ctrl+Z', path: 'M9 14 4 9l5-5M4 9h10a5.5 5.5 0 0 1 0 11h-3' },
    { id: 'gc-lam-lai', step: 'redo', label: 'Làm lại', keys: 'Ctrl+Y', path: 'm15 14 5-5-5-5M20 9H10a5.5 5.5 0 0 0 0 11h3' }
  ] as const;

  const pinLabel = $derived(
    onTop ? 'Bỏ ghim' : 'Ghim trên màn hình: luôn nằm trên cửa sổ khác, tự hiện lại sau khi bật máy'
  );

  const STATUS = { saved: 'Đã lưu', pending: 'Đang lưu…', failed: 'Chưa lưu được' };

  $effect(() => {
    if (floating) setWindowTitle(title.trim() || 'Ghi chú').catch(() => {});
  });

  onMount(() => {
    loadList();
    void loadFolder();
    if (floating) {
      onTop = floating.onTop;
      void openFloating(floating);
    }
    const unlisten = onEvents({
      data_changed: (p) => {
        if (!(p as { areas?: string[] }).areas?.includes('notes')) return;
        loadList();
        followOtherDevice();
        editor?.fillMissing();
      },
      ...(!floating && hasFolder && { note_folder_changed: (p) => (folder = p as NoteFolderStatus) })
    });
    const onHidden = () => void flush();
    const onResize = () => requestAnimationFrame(() => editor?.showCursor());
    window.visualViewport?.addEventListener('resize', onResize);
    window.addEventListener('blur', onHidden);
    document.addEventListener('visibilitychange', onHidden);
    return () => {
      unlisten();
      window.visualViewport?.removeEventListener('resize', onResize);
      window.removeEventListener('blur', onHidden);
      document.removeEventListener('visibilitychange', onHidden);
      void flush();
      forgetImages();
    };
  });
</script>

<svelte:window onkeydown={onKey} />

{#snippet settingsButton(id: string, label: string, onclick: (e: MouseEvent) => void)}
  <button class="nut-icon" data-id={id} title={label} aria-label={label} aria-haspopup="menu" {onclick}
  ><svg class="dac" viewBox="0 0 24 24" aria-hidden="true"><path d="M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58c.18-.14.23-.41.12-.61l-1.92-3.32c-.12-.22-.37-.29-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54c-.04-.24-.24-.41-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58c-.18.14-.23.41-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z" /></svg></button>
{/snippet}

{#snippet titleInput()}
  <input
    class="ten"
    placeholder="Tên ghi chú"
    aria-label="Tên ghi chú"
    data-id="gc-ten"
    maxlength="200"
    use:movesWindow
    bind:this={titleBox}
    value={title}
    oninput={(e) => editor?.typeTitle(e.currentTarget.value)}
    onbeforeinput={onTitleUndo}
    onkeydown={onTitleKey}
  />
{/snippet}

<section data-page data-id="trang-ghi-chu" data-feature="ghi-chu" bind:this={page}>
  <div class="trang" class:dang-mo={current} class:vua-ve={returned} class:noi={floating} style={floating ? noteStyle(color) : ''}>
    {#if floating}
      <div class="thanh-noi" data-tauri-drag-region data-id="gc-thanh-noi">
        {#if current}
          {@render titleInput()}
        {/if}
        <span class="nho" class:loi={status === 'failed'} role="status" data-id="gc-trang-thai" data-tauri-drag-region>{adding ? 'Đang thêm ảnh…' : status === 'failed' ? STATUS.failed : ''}</span>
        <button
          class="nut-icon"
          class:dang-ghim={onTop}
          data-id="gc-ghim"
          title={pinLabel}
          aria-label="Ghim trên màn hình"
          aria-pressed={onTop}
          onclick={toggleOnTop}
        ><svg class="dac" viewBox="0 0 24 24" aria-hidden="true"><path d="M16 9V4h1c.55 0 1-.45 1-1s-.45-1-1-1H7c-.55 0-1 .45-1 1s.45 1 1 1h1v5c0 1.66-1.34 3-3 3v2h5.97v7l1 1 1-1v-7H19v-2c-1.66 0-3-1.34-3-3z" /></svg></button>
        <button class="nut-icon" data-id="gc-dong" title="Đóng" aria-label="Đóng" onclick={close}>✕</button>
      </div>
    {:else}
    <div class="tieu-de-trang">
      <div>
        <h1>Ghi chú</h1>
        <p class="mo-ta">Tự lưu, tự đồng bộ sang máy đã ghép.</p>
        {#if folder?.path}
          <p class="mo-ta thu-muc" data-id="gc-thu-muc">Thư mục: {folder.path}</p>
          {#if folderProblem(folder)}
            <p class="loi" role="status" data-id="gc-loi-thu-muc">{folderProblem(folder)}</p>
          {/if}
        {/if}
      </div>
      <div class="hang">
        <button class="nut them-moi" class:an={current} use:onPhoneScreen data-id="nut-them-ghi-chu" aria-label="Ghi chú mới" onclick={add}>＋<span class="chu-them">&nbsp;Ghi chú mới</span></button>
        {#if hasFolder}
          {@render settingsButton('gc-cai-dat-chung', 'Tùy chọn ghi chú', (e) => openSettings(e, true))}
        {/if}
      </div>
    </div>
    {/if}

    <div class="khung">
      {#if !floating}
      <div class="danh-sach" data-id="ds-ghi-chu">
        {#each notes as n (n.id)}
          <button
            class="muc"
            class:chon={n.id === currentId}
            style={noteStyle(n.id === currentId ? color : n.color)}
            aria-current={n.id === currentId ? 'true' : undefined}
            data-id="gc-{n.id}"
            animate:flip={{ duration: rowMs(notes.length) }}
            in:rowIn={notes.length}
            out:rowOut={notes.length}
            onclick={() => open(n.id)}
          >
            <b class:chua-ten={!n.title}>{n.title || UNTITLED}</b>
            <span class="trich">{n.snippet}</span>
            <span class="nho">{formatSyncedAt(n.updated_at, Date.now())}</span>
          </button>
        {:else}
          {#if loaded}
            <p class="o-rong rong">Chưa có ghi chú nào. Bấm ＋ để viết ghi chú đầu tiên.</p>
          {/if}
        {/each}
      </div>
      {/if}

      {#if current}
        <div class="soan the" data-id="soan-ghi-chu" data-own-swipe style={floating ? '' : noteStyle(color)}>
          {#if !floating}
          <div class="dau-soan">
            <button class="nut-phu ve-ds" data-id="gc-ve" onclick={close}>← Ghi chú</button>
            <span class="nho" class:loi={status === 'failed'} role="status" data-id="gc-trang-thai">{adding ? 'Đang thêm ảnh…' : STATUS[status]}</span>
            {@render settingsButton('gc-cai-dat', 'Tùy chọn', openSettings)}
          </div>
          {@render titleInput()}
          <div class="thanh-cong-cu" role="toolbar" aria-label="Định dạng">
            {#each STEPS as s (s.id)}
              <button
                class="nut-icon"
                data-id={s.id}
                title="{s.label} ({s.keys})"
                aria-label={s.label}
                aria-disabled={!can[s.step]}
                onmousedown={(e) => e.preventDefault()}
                onclick={() => editor?.[s.step]()}
              ><svg viewBox="0 0 24 24" aria-hidden="true"><path d={s.path} /></svg></button>
            {/each}
            {#each TOOLS as t (t.id)}
              <button
                class="nut-icon"
                data-id={t.id}
                title={t.label}
                aria-label={t.label}
                onmousedown={(e) => e.preventDefault()}
                onclick={() => editor?.run(t.command)}
              >{t.glyph}</button>
            {/each}
            <button
              class="nut-icon"
              data-id="gc-anh"
              title="Thêm ảnh"
              aria-label="Thêm ảnh"
              onmousedown={(e) => e.preventDefault()}
              onclick={() => picker?.click()}
            ><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 5h14v14H5zM5 16l4-4 3 3 3-4 4 5M9 9h.01" /></svg></button>
            <input
              type="file"
              accept="image/*"
              multiple
              hidden
              data-id="gc-chon-anh"
              bind:this={picker}
              onchange={pickImages}
            />
          </div>
          {/if}
          {#key current.key}
            <div class="than" use:mountEditor={current.start}></div>
          {/key}
        </div>
      {:else if !floating}
        <p class="chua-chon mo-ta">Chọn một ghi chú để xem và sửa.</p>
      {/if}
    </div>
  </div>
</section>

{#if settingsAt}
  <div
    class="nen-menu"
    out:fadeOut
    role="presentation"
    onpointerdown={(e) => e.target === e.currentTarget && closeMenus()}
  >
    <div class="menu-anh" role="menu" aria-label="Tùy chọn" data-id="gc-menu-cai-dat" use:keepInView={settingsAt}>
      {#if current && !settingsAt.whole}
        <button role="menuitem" data-id="gc-them-man-hinh" onclick={pinToHome}>Thêm trang này vào màn hình chính</button>
        <button
          role="menuitem"
          data-id="gc-mau"
          aria-haspopup="dialog"
          onclick={() => ((colorsAt = settingsAt), (settingsAt = null))}
        >Màu ghi chú</button>
      {/if}
      {#if hasFolder}
        <button role="menuitem" data-id="gc-chon-thu-muc" onclick={chooseFolder}>{folder?.path ? 'Đổi thư mục lưu…' : 'Chọn thư mục lưu…'}</button>
        {#if folder?.path}
          <button role="menuitem" data-id="gc-bo-thu-muc" onclick={leaveFolder}>Thôi lưu ra thư mục</button>
        {/if}
      {/if}
      {#if current && !settingsAt.whole}
        <button role="menuitem" class="xoa" data-id="gc-xoa" onclick={remove}>Xóa ghi chú</button>
      {/if}
    </div>
  </div>
{/if}

{#if colorsAt && current}
  <div
    class="nen-menu"
    out:fadeOut
    role="presentation"
    onpointerdown={(e) => e.target === e.currentTarget && closeMenus()}
  >
    <div class="menu-anh bang-mau" role="dialog" aria-labelledby="gc-mau-tieu-de" data-id="gc-bang-mau" use:keepInView={colorsAt}>
      <NoteColors value={color} onpick={chooseColor} onclose={() => (colorsAt = null)} />
    </div>
  </div>
{/if}

{#if menu}
  <div
    class="nen-menu"
    out:fadeOut
    role="presentation"
    onpointerdown={(e) => e.target === e.currentTarget && closeMenus()}
    oncontextmenu={(e) => e.preventDefault()}
  >
    <div class="menu-anh" role="menu" aria-label="Ảnh" data-id="gc-menu-anh" use:keepInView={menu}>
      <button role="menuitem" data-id="gc-anh-copy" onclick={() => onMenu(copy)}>Copy ảnh</button>
      <button role="menuitem" data-id="gc-anh-luu" onclick={() => onMenu(save)}>Lưu ảnh</button>
    </div>
  </div>
{/if}

<style>
  .khung {
    display: grid;
    grid-template-columns: minmax(200px, 280px) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .danh-sach {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .muc {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 12px 14px;
    text-align: left;
    cursor: pointer;
    background: var(--be-mat);
    border: var(--day-vien) var(--kieu-vien) var(--vien);
    border-radius: var(--bo);
  }
  @media (prefers-reduced-motion: no-preference) {
    .muc {
      transition: background-color var(--nhanh), border-color var(--nhanh), scale var(--nhanh) var(--em);
    }
    .muc:active {
      scale: 0.98;
    }
    .menu-anh {
      animation: bung-ra var(--vua) var(--em);
    }
    .menu-anh button {
      transition: background-color var(--nhanh);
    }
    :global(.dt-app) .soan {
      animation: tu-phai var(--vua) var(--em);
    }
    :global(.dt-app) .vua-ve .danh-sach {
      animation: tu-trai var(--vua) var(--em);
    }
  }
  @keyframes bung-ra {
    from {
      opacity: 0;
      scale: 0.92;
    }
  }
  @keyframes tu-phai {
    from {
      opacity: 0;
      translate: 25% 0;
    }
  }
  @keyframes tu-trai {
    from {
      opacity: 0;
      translate: -15% 0;
    }
  }
  .muc:hover {
    border-color: var(--chinh);
  }
  .muc.chon {
    background: var(--chinh-nhat);
    border-color: var(--chinh);
    box-shadow: inset 0 0 0 2px var(--chinh);
  }
  .muc b,
  .trich {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chua-ten {
    color: var(--chu-phu);
    font-style: italic;
  }
  .trich {
    color: var(--chu-phu);
    font-size: calc(13px * var(--ti-chu));
  }
  .soan {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 60vh;
  }
  .dau-soan {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .dau-soan .nho {
    margin-right: auto;
  }
  .loi {
    color: var(--nguy-hiem);
    font-weight: 700;
  }
  .thu-muc {
    overflow-wrap: anywhere;
  }
  .ve-ds {
    display: none;
  }
  .ten {
    width: 100%;
    padding: 4px 0;
    border: 0;
    outline: none;
    background: none;
    font-size: calc(24px * var(--ti-chu));
    font-weight: var(--dam-1);
  }
  .ten::placeholder {
    color: var(--chu-phu);
    opacity: 1;
  }
  .thanh-cong-cu {
    position: sticky;
    top: 66px;
    z-index: 2;
    display: flex;
    gap: 4px;
    padding: 4px 0;
    background: var(--be-mat);
    border-bottom: var(--day-vien) var(--kieu-vien) var(--vien);
  }
  .thanh-cong-cu button {
    font-weight: 800;
  }
  .thanh-cong-cu button[aria-disabled='true'] {
    opacity: 0.35;
    cursor: default;
  }
  .thanh-cong-cu svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  svg.dac {
    width: 20px;
    height: 20px;
    fill: currentColor;
  }
  .noi {
    height: 100vh;
    box-sizing: border-box;
    padding: 0;
    gap: 0;
    background: var(--be-mat);
    border: 1px solid var(--vien-dam);
  }
  .thanh-noi {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px 4px 4px 14px;
    background: var(--chinh-nhat);
    cursor: default;
    user-select: none;
  }
  .thanh-noi .nho {
    flex: none;
    margin-left: auto;
  }
  .dang-ghim {
    background: var(--chinh);
    color: var(--tren-chinh);
  }
  .noi .khung {
    display: flex;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    background: inherit;
    scrollbar-color: var(--vien-dam) transparent;
  }
  .noi .soan {
    flex: 1;
    min-width: 0;
    min-height: 100%;
    box-sizing: border-box;
    align-self: flex-start;
    gap: 4px;
    padding: 8px 14px;
    border: 0;
    border-radius: 0;
    box-shadow: none;
    background: none;
  }
  .noi .ten {
    flex: 1;
    min-width: 0;
    font-size: calc(16px * var(--ti-chu));
    text-overflow: ellipsis;
  }
  .noi .ten:not(:focus) {
    cursor: default;
  }
  .than {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .chua-chon {
    padding: 40px 0;
    text-align: center;
  }

  @media (max-width: 860px) {
    .khung {
      grid-template-columns: minmax(0, 1fr);
    }
    .chua-chon,
    .dang-mo .tieu-de-trang,
    .dang-mo .danh-sach {
      display: none;
    }
    .ve-ds {
      display: inline-flex;
    }
  }
  :global(.dt-app) .thanh-cong-cu {
    top: -16px;
  }
  :global(.dt-app) .thanh-cong-cu button {
    flex: 1;
    min-width: 0;
    padding: 0;
  }
  :global(.dt-app) .danh-sach {
    padding-bottom: 72px;
  }
  :global(.dt-app) .them-moi {
    position: fixed;
    right: max(18px, env(safe-area-inset-right));
    bottom: calc(100px + env(safe-area-inset-bottom));
    z-index: 5;
    width: 56px;
    height: 56px;
    padding: 0;
    border-radius: 50%;
    font-size: calc(26px * var(--ti-chu));
    line-height: 1;
  }
  :global(.dt-app) .them-moi.an,
  :global(.dt-app) .chu-them {
    display: none;
  }

  .than :global(.cm-editor) {
    flex: 1;
    outline: none;
  }
  .than :global(.cm-editor .cm-scroller) {
    flex: 1;
    align-items: stretch !important;
    font-family: inherit;
    line-height: 1.6;
  }
  .than :global(.cm-content) {
    padding: 4px 0 40px;
    caret-color: var(--chu);
  }
  .than :global(.cm-line) {
    padding: 0;
  }
  .than :global(.cm-placeholder) {
    color: var(--chu-phu);
  }
  .than :global(.nd-h1) {
    font-size: 1.6em;
    font-weight: var(--dam-1);
    line-height: 1.4;
  }
  .than :global(.nd-h2) {
    font-size: 1.35em;
    font-weight: var(--dam-1);
    line-height: 1.4;
  }
  .than :global(.nd-h3),
  .than :global(.nd-h4),
  .than :global(.nd-h5),
  .than :global(.nd-h6) {
    font-size: 1.15em;
    font-weight: var(--dam-2);
  }
  .than :global(.nd-dam) {
    font-weight: 800;
  }
  .than :global(.nd-nghieng) {
    font-style: italic;
  }
  .than :global(.nd-gach),
  .than :global(.nd-xong) {
    text-decoration: line-through;
  }
  .than :global(.nd-xong) {
    color: var(--chu-phu);
  }
  .than :global(.nd-ma),
  .than :global(.nd-khoi-ma) {
    font-family: 'JetBrains Mono Variable', Consolas, monospace;
    font-size: 0.92em;
    background: var(--be-mat-2);
  }
  .than :global(.nd-khoi-ma) {
    padding: 0 12px;
  }
  .than :global(.nd-ma-dau) {
    padding-top: 6px;
    border-radius: calc(var(--bo) / 2) calc(var(--bo) / 2) 0 0;
  }
  .than :global(.nd-ma-cuoi) {
    padding-bottom: 6px;
    border-radius: 0 0 calc(var(--bo) / 2) calc(var(--bo) / 2);
  }
  .than :global(.nd-gap) {
    width: 32px;
    min-height: 32px;
    margin: 0 2px 0 -6px;
    padding: 0;
    border: 0;
    border-radius: calc(var(--bo) / 2);
    background: none;
    color: var(--chu-phu);
    font-size: calc(18px * var(--ti-chu));
    line-height: 1;
    vertical-align: middle;
    cursor: pointer;
  }
  .than :global(.nd-gap span) {
    display: inline-block;
  }
  .than :global(.nd-gap[aria-expanded='false'] span) {
    rotate: -90deg;
  }
  @media (prefers-reduced-motion: no-preference) {
    .than :global(.nd-gap span) {
      transition: rotate var(--vua) var(--em);
    }
  }
  .than :global(.nd-gap:hover) {
    background: var(--be-mat-2);
  }
  .than :global(.nd-con) {
    margin-left: 6px;
    padding: 0 8px;
    border-radius: 99px;
    background: var(--be-mat-2);
    color: var(--chu-phu);
    cursor: pointer;
  }
  .than :global(.nd-link) {
    color: var(--chinh-dam);
    text-decoration: underline;
  }
  .than :global(.nd-trich) {
    padding-left: 12px;
    border-left: 3px solid var(--chinh);
    color: var(--chu-phu);
  }
  .than :global(.nd-ke) {
    background: linear-gradient(var(--vien-dam), var(--vien-dam)) center / 100% 2px no-repeat;
  }
  .nen-menu {
    position: fixed;
    inset: 0;
    z-index: 60;
  }
  .menu-anh {
    position: absolute;
    display: flex;
    flex-direction: column;
    min-width: 150px;
    padding: 6px;
    background: var(--be-mat);
    border: var(--day-vien) var(--kieu-vien) var(--vien);
    border-radius: var(--bo);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.18);
  }
  .bang-mau {
    width: min(340px, calc(100vw - 16px));
    max-height: calc(100vh - 16px);
    overflow-y: auto;
  }
  .menu-anh > button {
    min-height: 42px;
    padding: 8px 14px;
    border: 0;
    border-radius: calc(var(--bo) / 2);
    background: none;
    text-align: left;
    cursor: pointer;
  }
  .menu-anh .xoa {
    color: var(--nguy-hiem);
  }
  .menu-anh > button:hover,
  .menu-anh > button:focus-visible {
    background: var(--chinh-nhat);
  }
  .than :global(.nd-anh) {
    display: inline-block;
    max-width: 100%;
    vertical-align: top;
    user-select: none;
    -webkit-user-select: none;
    -webkit-touch-callout: none;
  }
  .than :global(.nd-anh img) {
    display: block;
    max-width: 100%;
    max-height: 70vh;
    border-radius: calc(var(--bo) / 2);
  }
  .than :global(.nd-anh[data-thieu]) {
    padding: 10px 14px;
    background: var(--be-mat-2);
    color: var(--chu-phu);
  }
  .than :global(.nd-o) {
    display: inline-grid;
    vertical-align: -0.25em;
    margin-right: 4px;
  }
  .than :global(.nd-cham) {
    display: inline-block;
    min-width: 0.8em;
    color: var(--chinh);
    font-weight: 800;
  }
</style>
