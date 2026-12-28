import { api } from './api';

const LINK = /!\[[^\]\n]*\]\(images\/([0-9a-f]{32})\.(?:png|jpg|webp|gif)\)/g;
const LONGEST_SIDE = 2048;
const PNG_LIMIT = 1024 * 1024;
const FILE_LIMIT = 1.9 * 1024 * 1024;
const inBase64 = (bytes: number) => (bytes * 4) / 3;
const HOLD_MS = 1000;
const HOLD_SLOP_PX = 10;

const known = new Map<string, string>();

export const imageLink = (name: string) => `![](images/${name})`;

export function imageIdOf(link: string): string | null {
  const [found] = link.matchAll(LINK);
  return found && found[0] === link ? found[1] : null;
}

export async function imageUrl(id: string): Promise<string> {
  const have = known.get(id);
  if (have) return have;
  const { mime, data } = await api.noteImageGet(id);
  const url = `data:${mime};base64,${data}`;
  known.set(id, url);
  return url;
}

export const forgetImages = () => known.clear();

export function imagePicture(id: string): HTMLElement {
  const box = document.createElement('span');
  box.className = 'nd-anh';
  box.dataset.anh = id;
  void fillPicture(box);
  return box;
}

async function fillPicture(box: HTMLElement) {
  try {
    const img = document.createElement('img');
    img.alt = 'Ảnh';
    img.draggable = false;
    img.src = await imageUrl(box.dataset.anh!);
    delete box.dataset.thieu;
    box.replaceChildren(img);
  } catch {
    box.dataset.thieu = '';
    box.textContent = 'Ảnh chưa đồng bộ tới máy này';
  }
}

export function fillMissing(root: ParentNode) {
  root.querySelectorAll<HTMLElement>('[data-anh][data-thieu]').forEach((box) => void fillPicture(box));
}

const base64Of = (url: string) => url.slice(url.indexOf(',') + 1);

function readFile(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(base64Of(reader.result as string));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

function draw(source: CanvasImageSource, width: number, height: number, background?: string): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext('2d')!;
  if (background) {
    context.fillStyle = background;
    context.fillRect(0, 0, width, height);
  }
  context.drawImage(source, 0, 0, width, height);
  return canvas;
}

async function shrink(file: Blob): Promise<string> {
  if (file.type === 'image/gif' && file.size <= FILE_LIMIT) return readFile(file);
  const picture = await createImageBitmap(file);
  try {
    let scale = Math.min(1, LONGEST_SIDE / Math.max(picture.width, picture.height));
    const encode = (type: string, background?: string) => {
      const [width, height] = [picture.width, picture.height].map((n) => Math.max(1, Math.round(n * scale)));
      return base64Of(draw(picture, width, height, background).toDataURL(type, 0.85));
    };
    if (file.type === 'image/png') {
      const png = encode('image/png');
      if (png.length <= inBase64(PNG_LIMIT)) return png;
    }
    for (;;) {
      const jpg = encode('image/jpeg', 'white');
      if (jpg.length <= inBase64(FILE_LIMIT)) return jpg;
      scale *= 0.7;
    }
  } finally {
    picture.close();
  }
}

export async function storeImage(file: Blob): Promise<string> {
  return (await api.noteImageAdd(await shrink(file))).name;
}

async function asPng(id: string): Promise<Blob> {
  const img = new Image();
  img.src = await imageUrl(id);
  await img.decode();
  const canvas = draw(img, img.naturalWidth, img.naturalHeight);
  return new Promise((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('cannot encode the image'))), 'image/png')
  );
}

export const onAndroid = () => /Android/.test(navigator.userAgent);

export async function pastedImage(): Promise<Blob | null> {
  const { data } = await api.noteImagePasted();
  if (!data) return null;
  const type = data.startsWith('R0lG') ? 'image/gif' : data.startsWith('iVBOR') ? 'image/png' : 'image/jpeg';
  return new Blob([Uint8Array.from(atob(data), (c) => c.charCodeAt(0))], { type });
}

export async function copyImage(id: string): Promise<void> {
  if (onAndroid()) await api.noteImageCopy(id);
  else await navigator.clipboard.write([new ClipboardItem({ 'image/png': asPng(id) })]);
}

const escape = (text: string) =>
  text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/\n/g, '<br>');

export function htmlWithImages(text: string): string | null {
  let html = '';
  let at = 0;
  let found = false;
  for (const m of text.matchAll(LINK)) {
    const url = known.get(m[1]);
    if (!url) continue;
    found = true;
    html += `${escape(text.slice(at, m.index))}<img src="${url}">`;
    at = m.index + m[0].length;
  }
  return found ? html + escape(text.slice(at)) : null;
}

export function imageMenu(node: HTMLElement, open: (id: string, x: number, y: number) => void) {
  let hold: { timer: ReturnType<typeof setTimeout>; x: number; y: number } | null = null;
  let touched = false;
  const imageAt = (e: Event) => (e.target as Element).closest<HTMLElement>('[data-anh]:not([data-thieu])')?.dataset.anh;
  const stop = () => {
    if (hold) clearTimeout(hold.timer);
    hold = null;
  };
  const onDown = (e: PointerEvent) => {
    stop();
    touched = e.pointerType === 'touch';
    const id = imageAt(e);
    if (!touched || !id) return;
    const { clientX: x, clientY: y } = e;
    hold = {
      x,
      y,
      timer: setTimeout(() => {
        hold = null;
        open(id, x, y);
      }, HOLD_MS)
    };
  };
  const onMove = (e: PointerEvent) => {
    if (hold && Math.hypot(e.clientX - hold.x, e.clientY - hold.y) > HOLD_SLOP_PX) stop();
  };
  const onMenu = (e: MouseEvent) => {
    const id = imageAt(e);
    if (!id) return;
    e.preventDefault();
    if (!touched) open(id, e.clientX, e.clientY);
  };
  node.addEventListener('pointerdown', onDown);
  node.addEventListener('pointermove', onMove);
  node.addEventListener('pointerup', stop);
  node.addEventListener('pointercancel', stop);
  node.addEventListener('contextmenu', onMenu);
  return {
    destroy() {
      stop();
      node.removeEventListener('pointerdown', onDown);
      node.removeEventListener('pointermove', onMove);
      node.removeEventListener('pointerup', stop);
      node.removeEventListener('pointercancel', stop);
      node.removeEventListener('contextmenu', onMenu);
    }
  };
}
