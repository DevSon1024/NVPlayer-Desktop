import React, { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Eye, EyeOff, Maximize2, Minimize2, PanelRight, Pause, Play } from 'lucide-react';
import {
  getTauriVideoSurfaceStatus,
  setTauriVideoBounds,
  TauriVideoSurfaceInfo,
  toggleTauriFullscreen,
} from '../utils/tauriVideoSurface';

interface TauriVideoSurfacePocProps {
  initialVideoPath: string;
}

interface TauriPlaybackStatus {
  mediaState: string;
  paused: boolean;
  position: number | null;
  duration: number | null;
  width: number | null;
  height: number | null;
}

export const TauriVideoSurfacePoc: React.FC<TauriVideoSurfacePocProps> = ({
  initialVideoPath,
}) => {
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const [surfaceInfo, setSurfaceInfo] = useState<TauriVideoSurfaceInfo | null>(null);
  const [playback, setPlayback] = useState<TauriPlaybackStatus | null>(null);
  const [surfaceEnabled, setSurfaceEnabled] = useState(true);
  const [showSidebar, setShowSidebar] = useState(false);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [clickCount, setClickCount] = useState(0);
  const [dpr, setDpr] = useState(() => window.devicePixelRatio || 1);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [videoPathInput, setVideoPathInput] = useState(initialVideoPath);

  const formatError = (err: unknown): string => {
    if (err && typeof err === 'object' && 'message' in err) {
      return String((err as { message: unknown }).message);
    }
    return String(err);
  };

  const syncBounds = useCallback(async () => {
    const el = viewportRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const scale = window.devicePixelRatio || 1;
    setDpr(scale);

    const bounds = {
      x: Math.round(rect.left * scale),
      y: Math.round(rect.top * scale),
      width: Math.max(0, Math.round(rect.width * scale)),
      height: Math.max(0, Math.round(rect.height * scale)),
      visible: surfaceEnabled && rect.width > 1 && rect.height > 1,
    };

      try {
        await setTauriVideoBounds(bounds);
        const status = await getTauriVideoSurfaceStatus();
        setSurfaceInfo(status);
      } catch (err) {
        setErrorMsg(formatError(err));
      }
  }, [surfaceEnabled]);

  useEffect(() => {
    let active = true;
    const init = async () => {
      try {
        try {
          await invoke('player_initialize');
        } catch (initErr) {
          const code =
            initErr && typeof initErr === 'object' && 'code' in initErr
              ? String((initErr as { code: unknown }).code)
              : '';
          if (code !== 'AlreadyInitialized') {
            throw initErr;
          }
        }
        await syncBounds();
        if (initialVideoPath.trim()) {
          await invoke('player_load_file', { filePath: initialVideoPath.trim() });
        }
      } catch (err) {
        if (active) setErrorMsg(formatError(err));
      }
    };
    void init();

    const unlistenPlaybackPromise = listen<TauriPlaybackStatus>(
      'player:playback-status-update',
      (event) => {
        if (active) setPlayback(event.payload);
      },
    );
    const unlistenFsPromise = listen<boolean>('window:fullscreen-change', (event) => {
      if (active) setIsFullscreen(Boolean(event.payload));
    });
    const unlistenDpiPromise = listen<number>('window:scale-factor-changed', () => {
      if (active) {
        requestAnimationFrame(() => {
          void syncBounds();
        });
      }
    });

    return () => {
      active = false;
      void setTauriVideoBounds({ x: 0, y: 0, width: 0, height: 0, visible: false });
      void unlistenPlaybackPromise.then((fn) => fn());
      void unlistenFsPromise.then((fn) => fn());
      void unlistenDpiPromise.then((fn) => fn());
    };
  }, [initialVideoPath, syncBounds]);

  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    let rafId = 0;
    const schedule = () => {
      cancelAnimationFrame(rafId);
      rafId = requestAnimationFrame(() => {
        void syncBounds();
      });
    };

    const observer = new ResizeObserver(schedule);
    observer.observe(el);
    window.addEventListener('resize', schedule);
    void syncBounds();

    return () => {
      cancelAnimationFrame(rafId);
      observer.disconnect();
      window.removeEventListener('resize', schedule);
    };
  }, [syncBounds, showSidebar, isFullscreen]);

  const handleTogglePlay = async () => {
    try {
      const updated = await invoke<TauriPlaybackStatus>('player_toggle_pause');
      setPlayback(updated);
    } catch (err) {
      setErrorMsg(formatError(err));
    }
  };

  const handleToggleFullscreen = async () => {
    try {
      const next = await toggleTauriFullscreen();
      if (next !== null) setIsFullscreen(next);
    } catch (err) {
      setErrorMsg(formatError(err));
    }
  };

  const handleLoadInput = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!videoPathInput.trim()) return;
    try {
      setErrorMsg(null);
      await invoke('player_load_file', { filePath: videoPathInput.trim() });
    } catch (err) {
      setErrorMsg(formatError(err));
    }
  };

  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100vw',
        height: '100vh',
        background: '#111318',
        color: '#E6E1E5',
        fontFamily: 'system-ui, -apple-system, sans-serif',
        overflow: 'hidden',
      }}
    >
      {/* Top React Header Bar */}
      <header
        data-testid="poc-header"
        style={{
          height: 52,
          padding: '0 16px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          background: '#1E2536',
          borderBottom: '1px solid #3B4766',
          flexShrink: 0,
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
          <strong style={{ fontSize: 14, color: '#9ECAFF' }}>
            Nosved Phase 04 Win32 Video Surface PoC
          </strong>
          <span
            data-testid="poc-surface-badge"
            style={{
              fontSize: 12,
              padding: '3px 8px',
              borderRadius: 999,
              background: surfaceInfo?.visible ? '#166534' : '#7F1D1D',
              color: '#FFFFFF',
            }}
          >
            {surfaceInfo
              ? `HWND valid=${surfaceInfo.valid} vis=${surfaceInfo.visible} ${surfaceInfo.width}x${surfaceInfo.height} @(${surfaceInfo.x},${surfaceInfo.y}) DPR=${dpr}`
              : 'Initializing surface...'}
          </span>
        </div>

        <form onSubmit={handleLoadInput} style={{ display: 'flex', gap: 6 }}>
          <input
            type="text"
            value={videoPathInput}
            onChange={(e) => setVideoPathInput(e.target.value)}
            placeholder="Video path..."
            style={{
              width: 240,
              padding: '4px 8px',
              fontSize: 12,
              borderRadius: 6,
              border: '1px solid #495676',
              background: '#0F1420',
              color: '#FFFFFF',
            }}
          />
          <button
            type="submit"
            style={{
              padding: '4px 10px',
              fontSize: 12,
              borderRadius: 6,
              border: 'none',
              background: '#3B82F6',
              color: '#FFFFFF',
              cursor: 'pointer',
            }}
          >
            Load
          </button>
        </form>
      </header>

      {/* Main Content Row */}
      <div style={{ display: 'flex', flex: 1, minHeight: 0, overflow: 'hidden' }}>
        <div
          id="nosved-poc-video-viewport"
          ref={viewportRef}
          style={{
            flex: 1,
            minWidth: 0,
            minHeight: 0,
            background: '#18141F',
          }}
        />

        {showSidebar && (
          <aside
            data-testid="poc-sidebar"
            style={{
              width: 260,
              background: '#221E2E',
              borderLeft: '1px solid #4A3E63',
              padding: 16,
              flexShrink: 0,
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
            }}
          >
            <strong style={{ color: '#D0BCFF', fontSize: 14 }}>Docked Side Panel</strong>
            <div style={{ fontSize: 12, lineHeight: 1.5 }}>
              <div>State: {playback?.mediaState ?? 'idle'}</div>
              <div>Paused: {String(playback?.paused ?? false)}</div>
              <div>
                Pos: {playback?.position?.toFixed(2) ?? '0.00'}s /{' '}
                {playback?.duration?.toFixed(2) ?? '0.00'}s
              </div>
              <div>
                Video: {playback?.width ?? 0}x{playback?.height ?? 0}
              </div>
            </div>
          </aside>
        )}
      </div>

      {/* Bottom Interactive Control Bar */}
      <footer
        data-testid="poc-controls"
        style={{
          height: 64,
          padding: '0 16px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          background: '#1B2230',
          borderTop: '1px solid #3B4766',
          flexShrink: 0,
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <button
            type="button"
            onClick={handleTogglePlay}
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: 6,
              padding: '8px 14px',
              borderRadius: 10,
              border: 'none',
              background: '#2563EB',
              color: '#FFFFFF',
              fontWeight: 600,
              cursor: 'pointer',
            }}
          >
            {playback?.paused ? <Play size={16} /> : <Pause size={16} />}
            {playback?.paused ? 'Play' : 'Pause'}
          </button>

          <button
            type="button"
            onClick={() => setSurfaceEnabled((v) => !v)}
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: 6,
              padding: '8px 12px',
              borderRadius: 10,
              border: '1px solid #4B5563',
              background: '#2D3748',
              color: '#FFFFFF',
              cursor: 'pointer',
            }}
          >
            {surfaceEnabled ? <Eye size={16} /> : <EyeOff size={16} />}
            {surfaceEnabled ? 'Hide Video' : 'Show Video'}
          </button>

          <button
            type="button"
            onClick={() => setShowSidebar((v) => !v)}
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: 6,
              padding: '8px 12px',
              borderRadius: 10,
              border: '1px solid #4B5563',
              background: '#2D3748',
              color: '#FFFFFF',
              cursor: 'pointer',
            }}
          >
            <PanelRight size={16} />
            Sidebar
          </button>

          <button
            type="button"
            onClick={handleToggleFullscreen}
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: 6,
              padding: '8px 12px',
              borderRadius: 10,
              border: '1px solid #4B5563',
              background: '#0D9488',
              color: '#FFFFFF',
              fontWeight: 600,
              cursor: 'pointer',
            }}
          >
            {isFullscreen ? <Minimize2 size={16} /> : <Maximize2 size={16} />}
            {isFullscreen ? 'Exit Fullscreen' : 'Fullscreen'}
          </button>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
          {errorMsg && (
            <span style={{ color: '#FCA5A5', fontSize: 12 }}>{errorMsg}</span>
          )}
          <button
            type="button"
            onClick={() => setClickCount((c) => c + 1)}
            style={{
              padding: '8px 14px',
              borderRadius: 10,
              border: 'none',
              background: '#7C3AED',
              color: '#FFFFFF',
              fontWeight: 600,
              cursor: 'pointer',
            }}
          >
            Interactive Test Clicks: {clickCount}
          </button>
        </div>
      </footer>
    </div>
  );
};

