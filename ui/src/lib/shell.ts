import type { AppStateInfo } from './types';

export type Shell = 'desktop' | 'mobile';

export const MOBILE_OVERRIDE_KEY = 'sm-mobile';

export function chooseShell(platform: AppStateInfo['platform'], devOverride: boolean): Shell {
  return platform === 'android' || devOverride ? 'mobile' : 'desktop';
}

export function readDevOverride(isDev: boolean): boolean {
  if (!isDev) return false;
  try {
    return localStorage.getItem(MOBILE_OVERRIDE_KEY) === '1';
  } catch {
    return false;
  }
}
