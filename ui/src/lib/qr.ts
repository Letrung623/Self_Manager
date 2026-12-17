import jsQR from 'jsqr';

const MAX_SIDE = 1600;

/** Text of the QR code in a camera frame or picture, or null when there is none. */
export function readQr(
  source: CanvasImageSource,
  width: number,
  height: number,
  canvas: HTMLCanvasElement
): string | null {
  if (!width || !height) return null;
  const scale = Math.min(1, MAX_SIDE / Math.max(width, height));
  canvas.width = Math.round(width * scale);
  canvas.height = Math.round(height * scale);
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) return null;
  ctx.drawImage(source, 0, 0, canvas.width, canvas.height);
  const img = ctx.getImageData(0, 0, canvas.width, canvas.height);
  return jsQR(img.data, img.width, img.height)?.data ?? null;
}
