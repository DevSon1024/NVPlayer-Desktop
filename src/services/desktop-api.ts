// Unified desktop API access layer for Nosved Player Desktop
import type { DesktopAPI } from './desktop-types';
import { tauriDesktopAPI } from './tauri-api';

let activeApiInstance: DesktopAPI | null = null;

export function getDesktopAPI(): DesktopAPI {
  if (activeApiInstance) {
    return activeApiInstance;
  }

  activeApiInstance = tauriDesktopAPI;

  if (typeof window !== 'undefined' && !window.nosvedAPI) {
    window.nosvedAPI = activeApiInstance;
  }

  return activeApiInstance;
}

export const desktopAPI: DesktopAPI = getDesktopAPI();
