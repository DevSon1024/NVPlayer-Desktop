import { invoke } from '@tauri-apps/api/core';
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

