import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { NosvedAPI, PlaybackStatus } from '../types/electron';
import { isTauriRuntime, getTauriAppInfo, getTauriSecurityState, pingRustBackend } from './tauriDiagnostics';
import {
  setTauriVideoBounds,
  setTauriFullscreen,
  toggleTauriFullscreen,
  isTauriFullscreen,
  setTauriTitleBarTheme,
} from './tauriVideoSurface';

export function initTauriBridge(): void {
  if (typeof window === 'undefined' || !isTauriRuntime()) {
    return;
  }

  if (window.nosvedAPI) {
    return;
  }

  const bridge: Partial<NosvedAPI> = {
    getAppInfo: async () => {
      const info = await getTauriAppInfo();
      return (
        info || {
          name: 'Nosved Player Desktop',
          version: '0.1.0',
          isPackaged: false,
          platform: 'win32',
          arch: 'x64',
        }
      );
    },
    getSecurityState: async () => {
      const sec = await getTauriSecurityState();
      return (
        sec || {
          contextIsolated: true,
          nodeIntegrationDisabled: true,
          sandboxEnabled: true,
        }
      );
    },
    ping: async () => {
      const p = await pingRustBackend();
      return {
        status: p?.status ?? 'pong',
        timestamp: p?.timestamp ?? Date.now(),
      };
    },
    setVideoBounds: async (bounds) => {
      await setTauriVideoBounds({
        x: bounds.x,
        y: bounds.y,
        width: bounds.width,
        height: bounds.height,
        visible: bounds.visible ?? true,
      });
      return { success: true };
    },
    setFullscreen: async (fullscreen: boolean) => {
      const res = await setTauriFullscreen(fullscreen);
      return res ?? fullscreen;
    },
    toggleFullscreen: async () => {
      const res = await toggleTauriFullscreen();
      return res ?? false;
    },
    isFullscreen: async () => {
      const res = await isTauriFullscreen();
      return res ?? false;
    },
    setTitleBarTheme: async (themeMode: string, isAmoled?: boolean) => {
      await setTauriTitleBarTheme(themeMode, isAmoled);
      return true;
    },
    onFullscreenChange: (callback: (fullscreen: boolean) => void) => {
      let unlisten: (() => void) | null = null;
      listen<boolean>('window:fullscreen-change', (event) => callback(event.payload))
        .then((fn) => {
          unlisten = fn;
        })
        .catch(console.error);
      return () => {
        unlisten?.();
      };
    },
    onUserActive: (callback: () => void) => {
      let unlisten: (() => void) | null = null;
      listen('window:user-active', () => callback())
        .then((fn) => {
          unlisten = fn;
        })
        .catch(console.error);
      return () => {
        unlisten?.();
      };
    },
    onWindowRestored: (callback: () => void) => {
      let unlisten: (() => void) | null = null;
      listen('window:restored', () => callback())
        .then((fn) => {
          unlisten = fn;
        })
        .catch(console.error);
      return () => {
        unlisten?.();
      };
    },
    onVideoDoubleClicked: (callback: () => void) => {
      let unlisten: (() => void) | null = null;
      listen('window:video-double-clicked', () => callback())
        .then((fn) => {
          unlisten = fn;
        })
        .catch(console.error);
      return () => {
        unlisten?.();
      };
    },
    onPlaybackStatus: (callback: (status: PlaybackStatus) => void) => {
      let unlisten: (() => void) | null = null;
      listen<PlaybackStatus>('player:playback-status-update', (event) => callback(event.payload))
        .then((fn) => {
          unlisten = fn;
        })
        .catch(console.error);
      return () => {
        unlisten?.();
      };
    },
    getPlaybackStatus: async () => {
      return invoke<PlaybackStatus>('player_get_playback_status');
    },
    play: async () => {
      return invoke<PlaybackStatus>('player_play');
    },
    pause: async () => {
      return invoke<PlaybackStatus>('player_pause');
    },
    togglePause: async () => {
      return invoke<PlaybackStatus>('player_toggle_pause');
    },
    seek: async (positionSeconds: number) => {
      return invoke<PlaybackStatus>('player_seek', { positionSeconds });
    },
    setVolume: async (volumePercent: number) => {
      return invoke<PlaybackStatus>('player_set_volume', { volumePercent });
    },
    setMuted: async (muted: boolean) => {
      return invoke<PlaybackStatus>('player_set_muted', { muted });
    },
    toggleMute: async () => {
      return invoke<PlaybackStatus>('player_toggle_mute');
    },
  };

  window.nosvedAPI = bridge as NosvedAPI;
}
