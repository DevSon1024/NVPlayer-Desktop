import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';
import { isTauriRuntime } from './tauriDiagnostics';

export interface TauriVideoBounds {
  x: number;
  y: number;
  width: number;
  height: number;
  visible: boolean;
}

export interface TauriVideoSurfaceInfo {
  attached: boolean;
  valid: boolean;
  visible: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
}

export async function setTauriVideoBounds(bounds: TauriVideoBounds): Promise<TauriVideoBounds | null> {
  if (!isTauriRuntime()) return null;
  return invoke<TauriVideoBounds>('window_set_video_bounds', { bounds });
}

export async function getTauriVideoSurfaceStatus(): Promise<TauriVideoSurfaceInfo | null> {
  if (!isTauriRuntime()) return null;
  return invoke<TauriVideoSurfaceInfo>('window_get_video_surface_status');
}

export async function setTauriFullscreen(fullscreen: boolean): Promise<boolean | null> {
  if (!isTauriRuntime()) return null;
  return invoke<boolean>('window_set_fullscreen', { fullscreen });
}

export async function toggleTauriFullscreen(): Promise<boolean | null> {
  if (!isTauriRuntime()) return null;
  return invoke<boolean>('window_toggle_fullscreen');
}

export async function isTauriFullscreen(): Promise<boolean | null> {
  if (!isTauriRuntime()) return null;
  return invoke<boolean>('window_is_fullscreen');
}

export async function setTauriTitleBarTheme(themeMode: string, isAmoled?: boolean): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string>('window_set_title_bar_theme', { themeMode, isAmoled });
}

export async function minimizeTauriWindow(): Promise<boolean | null> {
  if (!isTauriRuntime()) return null;
  return invoke<boolean>('window_minimize');
}

export async function maximizeTauriWindow(): Promise<boolean | null> {
  if (!isTauriRuntime()) return null;
  return invoke<boolean>('window_maximize');
}

export async function unmaximizeTauriWindow(): Promise<boolean | null> {
  if (!isTauriRuntime()) return null;
  return invoke<boolean>('window_unmaximize');
}

export async function closeTauriWindow(): Promise<boolean | null> {
  if (!isTauriRuntime()) return null;
  return invoke<boolean>('window_close');
}

export async function isTauriWindowMaximized(): Promise<boolean | null> {
  if (!isTauriRuntime()) return null;
  return invoke<boolean>('window_is_maximized');
}

export async function isTauriWindowMinimized(): Promise<boolean | null> {
  if (!isTauriRuntime()) return null;
  return invoke<boolean>('window_is_minimized');
}

export async function getTauriSystemTheme(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string>('window_get_system_theme');
}

export function onTauriFullscreenChange(callback: (fullscreen: boolean) => void): () => void {
  let unlisten: UnlistenFn | null = null;
  if (isTauriRuntime()) {
    listen<boolean>('window:fullscreen-change', (e) => callback(e.payload))
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.error);
  }
  return () => {
    unlisten?.();
  };
}

export function onTauriUserActive(callback: () => void): () => void {
  let unlisten: UnlistenFn | null = null;
  if (isTauriRuntime()) {
    listen('window:user-active', () => callback())
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.error);
  }
  return () => {
    unlisten?.();
  };
}

export function onTauriWindowRestored(callback: () => void): () => void {
  let unlisten: UnlistenFn | null = null;
  if (isTauriRuntime()) {
    listen('window:restored', () => callback())
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.error);
  }
  return () => {
    unlisten?.();
  };
}

export function onTauriFocusChange(callback: (focused: boolean) => void): () => void {
  let unlisten: UnlistenFn | null = null;
  if (isTauriRuntime()) {
    listen<boolean>('window:focus-change', (e) => callback(e.payload))
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.error);
  }
  return () => {
    unlisten?.();
  };
}
