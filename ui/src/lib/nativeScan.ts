/** Reads a QR code with the phone camera through the Tauri barcode scanner (Android only). */
export async function scanQrNative(): Promise<string> {
  const scanner = await import('@tauri-apps/plugin-barcode-scanner');
  let permission = await scanner.checkPermissions();
  if (permission !== 'granted') permission = await scanner.requestPermissions();
  if (permission !== 'granted') throw new Error('camera permission denied');
  const scanned = await scanner.scan({ formats: [scanner.Format.QRCode] });
  return scanned.content;
}
