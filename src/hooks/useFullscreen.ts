import { useState, useRef, useCallback, useEffect } from 'react';
import type { PlaybackStatus } from '../services/desktop-types';
import type { ResumePromptState } from '../components/PlayerView';
import { desktopAPI } from '../services/desktop-api';

interface UseFullscreenProps {
  activeTab: string;
  setActiveTab: (tab: any) => void;
  playbackStatus: PlaybackStatus;
  isScrubbing: boolean;
  isTrackModalOpen: boolean;
  isExternalModalOpen?: boolean;
  modalDock?: 'right' | 'left';
  resumePrompt: ResumePromptState | null;
  hideControlsTimeoutMs?: number;
}

export function useFullscreen({
  activeTab,
  setActiveTab,
  playbackStatus,
  isScrubbing,
  isTrackModalOpen,
  isExternalModalOpen = false,
  modalDock,
  resumePrompt,
  hideControlsTimeoutMs = 3000,
}: UseFullscreenProps) {
  const [isAppFullscreen, setIsAppFullscreen] = useState(false);
  const [isPlayerFullscreen, setIsPlayerFullscreen] = useState(false);
  const [showOverlay, setShowOverlay] = useState(true);

  const inactivityTimerRef = useRef<NodeJS.Timeout | null>(null);
  const isInteractingWithControlsRef = useRef(false);
  const isControlsFocusedRef = useRef(false);
  const isScrubbingRef = useRef(isScrubbing);
  const playbackStatusRef = useRef(playbackStatus);
  const isPlayerFullscreenRef = useRef(isPlayerFullscreen);
  const isAppFullscreenRef = useRef(isAppFullscreen);
  const activeTabRef = useRef(activeTab);
  const hideControlsTimeoutMsRef = useRef(hideControlsTimeoutMs);

  useEffect(() => {
    hideControlsTimeoutMsRef.current = hideControlsTimeoutMs;
  }, [hideControlsTimeoutMs]);

  useEffect(() => {
    isScrubbingRef.current = isScrubbing;
  }, [isScrubbing]);

  useEffect(() => {
    playbackStatusRef.current = playbackStatus;
  }, [playbackStatus]);

  useEffect(() => {
    isPlayerFullscreenRef.current = isPlayerFullscreen;
  }, [isPlayerFullscreen]);

  useEffect(() => {
    isAppFullscreenRef.current = isAppFullscreen;
  }, [isAppFullscreen]);

  useEffect(() => {
    activeTabRef.current = activeTab;
  }, [activeTab]);

  const [videoViewportEl, setVideoViewportEl] = useState<HTMLDivElement | null>(null);
  const videoViewportRef = useCallback((node: HTMLDivElement | null) => {
    setVideoViewportEl(node);
  }, []);

  // Synchronize video viewport dimensions with the native child window
  const updateVideoBounds = useCallback(() => {
    const shouldBeVisible = Boolean(
      playbackStatus.currentFile &&
      playbackStatus.mediaState !== 'idle' &&
      playbackStatus.mediaState !== 'error' &&
      (activeTab === 'player' || isPlayerFullscreen) &&
      (!isPlayerFullscreen || !resumePrompt) &&
      !isExternalModalOpen
    );

    if (!shouldBeVisible || !videoViewportEl) {
      desktopAPI
        .setVideoBounds({
          x: 0,
          y: 0,
          width: 0,
          height: 0,
          visible: false,
        })
        .catch(console.error);
      return;
    }

    const rect = videoViewportEl.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const width = Math.round(rect.width * dpr);
    const height = Math.round(rect.height * dpr);

    if (width < 1 || height < 1) {
      desktopAPI
        .setVideoBounds({
          x: 0,
          y: 0,
          width: 0,
          height: 0,
          visible: false,
        })
        .catch(console.error);
      return;
    }

    desktopAPI
      .setVideoBounds({
        x: Math.round(rect.left * dpr),
        y: Math.round(rect.top * dpr),
        width,
        height,
        visible: true,
      })
      .catch(console.error);
  }, [
    playbackStatus.currentFile,
    playbackStatus.mediaState,
    activeTab,
    isPlayerFullscreen,
    videoViewportEl,
    isTrackModalOpen,
    isExternalModalOpen,
    modalDock,
    resumePrompt,
  ]);

  useEffect(() => {
    updateVideoBounds();
    const raf1 = requestAnimationFrame(() => {
      updateVideoBounds();
      const raf2 = requestAnimationFrame(() => {
        updateVideoBounds();
      });
      return () => cancelAnimationFrame(raf2);
    });
    return () => cancelAnimationFrame(raf1);
  }, [updateVideoBounds, isPlayerFullscreen, isAppFullscreen, showOverlay, activeTab, resumePrompt, isTrackModalOpen, isExternalModalOpen, modalDock]);

  useEffect(() => {
    if (!videoViewportEl) {
      updateVideoBounds();
      return;
    }

    let resizeRafId: number | null = null;
    const scheduleBoundsUpdate = () => {
      if (resizeRafId !== null) return;
      resizeRafId = requestAnimationFrame(() => {
        resizeRafId = null;
        updateVideoBounds();
      });
    };

    const ro = new ResizeObserver(scheduleBoundsUpdate);
    ro.observe(videoViewportEl);

    window.addEventListener('resize', scheduleBoundsUpdate, { passive: true });

    const mediaQuery = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
    mediaQuery.addEventListener?.('change', scheduleBoundsUpdate);

    updateVideoBounds();

    return () => {
      ro.disconnect();
      window.removeEventListener('resize', scheduleBoundsUpdate);
      mediaQuery.removeEventListener?.('change', scheduleBoundsUpdate);
      if (resizeRafId !== null) {
        cancelAnimationFrame(resizeRafId);
      }
    };
  }, [videoViewportEl, updateVideoBounds]);

  const isTrackModalOpenRef = useRef(isTrackModalOpen);
  useEffect(() => {
    isTrackModalOpenRef.current = isTrackModalOpen;
  }, [isTrackModalOpen]);

  const isAnyFullscreen = isPlayerFullscreen;
  const isAnyFullscreenRef = useRef(isAnyFullscreen);
  useEffect(() => {
    isAnyFullscreenRef.current = isAnyFullscreen;
  }, [isAnyFullscreen]);

  // Fullscreen auto-hide timer management on inactivity during active playback
  const resetInactivityTimer = useCallback(() => {
    if (inactivityTimerRef.current) {
      clearTimeout(inactivityTimerRef.current);
      inactivityTimerRef.current = null;
    }

    setShowOverlay(true);

    if (isAnyFullscreenRef.current) {
      const status = playbackStatusRef.current;
      // Keep controls visible when paused, ended, or when track/subtitle modal is open
      if (status.paused || status.mediaState === 'paused' || status.mediaState === 'ended' || isTrackModalOpenRef.current) {
        return;
      }
      const timeout = hideControlsTimeoutMsRef.current || 3000;
      inactivityTimerRef.current = setTimeout(() => {
        if (!isScrubbingRef.current && !isInteractingWithControlsRef.current && !isTrackModalOpenRef.current) {
          setShowOverlay(false);
        }
      }, timeout);
    }
  }, []);

  // Listen for mouse movements, pointer actions, clicks, and touches to awaken controls in fullscreen
  useEffect(() => {
    const handleActivity = () => {
      if (isAnyFullscreenRef.current) {
        resetInactivityTimer();
      }
    };
    window.addEventListener('mousemove', handleActivity, { passive: true });
    window.addEventListener('pointermove', handleActivity, { passive: true });
    window.addEventListener('mousedown', handleActivity, { passive: true });
    window.addEventListener('touchstart', handleActivity, { passive: true });
    return () => {
      window.removeEventListener('mousemove', handleActivity);
      window.removeEventListener('pointermove', handleActivity);
      window.removeEventListener('mousedown', handleActivity);
      window.removeEventListener('touchstart', handleActivity);
    };
  }, [resetInactivityTimer]);

  useEffect(() => {
    if (isAnyFullscreen) {
      resetInactivityTimer();
    } else {
      if (inactivityTimerRef.current) {
        clearTimeout(inactivityTimerRef.current);
        inactivityTimerRef.current = null;
      }
      isInteractingWithControlsRef.current = false;
      isControlsFocusedRef.current = false;
      setShowOverlay(true);
    }
    return () => {
      if (inactivityTimerRef.current) {
        clearTimeout(inactivityTimerRef.current);
        inactivityTimerRef.current = null;
      }
    };
  }, [isAnyFullscreen, playbackStatus.paused, playbackStatus.mediaState, isTrackModalOpen, resetInactivityTimer]);

  // Player Fullscreen Cinema Mode Toggling
  const handleTogglePlayerFullscreen = useCallback(async () => {
    const next = !isPlayerFullscreenRef.current;
    setIsPlayerFullscreen(next);
    if (next) {
      setActiveTab('player');
      resetInactivityTimer();
      await desktopAPI.setFullscreen(true).catch(console.error);
    } else {
      if (inactivityTimerRef.current) {
        clearTimeout(inactivityTimerRef.current);
        inactivityTimerRef.current = null;
      }
      setShowOverlay(true);
      await desktopAPI.setFullscreen(false).catch(console.error);
    }
  }, [setActiveTab, resetInactivityTimer]);

  const handleExitPlayerFullscreen = useCallback(async () => {
    setIsPlayerFullscreen(false);
    if (inactivityTimerRef.current) {
      clearTimeout(inactivityTimerRef.current);
      inactivityTimerRef.current = null;
    }
    setShowOverlay(true);
    await desktopAPI.setFullscreen(false).catch(console.error);
  }, []);

  const lastFullscreenToggleTimeRef = useRef(0);
  const triggerPlayerFullscreenToggle = useCallback(() => {
    const now = Date.now();
    if (now - lastFullscreenToggleTimeRef.current < 400) {
      return;
    }
    lastFullscreenToggleTimeRef.current = now;
    handleTogglePlayerFullscreen();
  }, [handleTogglePlayerFullscreen]);

  // Whole App Window Fullscreen Toggling (F11)
  const handleToggleAppFullscreen = useCallback(async () => {
    try {
      const next = await desktopAPI.toggleFullscreen();
      setIsAppFullscreen(next);
    } catch (err) {
      console.error('Failed to toggle app window fullscreen:', err);
    }
  }, []);

  const lastTapTimeRef = useRef(0);
  const handleVideoTapOrClick = useCallback(
    (e: React.MouseEvent | React.TouchEvent) => {
      resetInactivityTimer();
      const now = Date.now();
      if (now - lastTapTimeRef.current < 350) {
        e.preventDefault();
        triggerPlayerFullscreenToggle();
        lastTapTimeRef.current = 0;
      } else {
        lastTapTimeRef.current = now;
      }
    },
    [resetInactivityTimer, triggerPlayerFullscreenToggle]
  );

  // Control interaction event handlers
  const handleControlsMouseEnter = useCallback(() => {
    isInteractingWithControlsRef.current = true;
    resetInactivityTimer();
  }, [resetInactivityTimer]);

  const handleControlsMouseLeave = useCallback(() => {
    isInteractingWithControlsRef.current = false;
    resetInactivityTimer();
  }, [resetInactivityTimer]);

  const handleControlsFocus = useCallback(() => {
    isControlsFocusedRef.current = true;
    resetInactivityTimer();
  }, [resetInactivityTimer]);

  const handleControlsBlur = useCallback(() => {
    isControlsFocusedRef.current = false;
    resetInactivityTimer();
  }, [resetInactivityTimer]);

  // Shell IPC / Tauri Listeners for fullscreen and activity
  useEffect(() => {
    const cleanups: Array<() => void> = [];

    cleanups.push(
      desktopAPI.onFullscreenChange((fs) => {
        setIsAppFullscreen(fs);
        if (!fs) {
          setIsPlayerFullscreen(false);
        }
        resetInactivityTimer();
      })
    );

    cleanups.push(
      desktopAPI.onUserActive(() => {
        resetInactivityTimer();
      })
    );

    cleanups.push(
      desktopAPI.onOverlayInteractionChanged((isInteracting) => {
        isInteractingWithControlsRef.current = isInteracting;
        resetInactivityTimer();
      })
    );

    cleanups.push(
      desktopAPI.onWindowRestored(() => {
        updateVideoBounds();
      })
    );

    cleanups.push(
      desktopAPI.onVideoDoubleClicked(() => {
        triggerPlayerFullscreenToggle();
      })
    );

    return () => {
      cleanups.forEach((c) => c());
    };
  }, [resetInactivityTimer, updateVideoBounds, triggerPlayerFullscreenToggle]);

  return {
    isAppFullscreen,
    isPlayerFullscreen,
    setIsPlayerFullscreen,
    showOverlay,
    setShowOverlay,
    videoViewportRef,
    updateVideoBounds,
    resetInactivityTimer,
    triggerPlayerFullscreenToggle,
    handleTogglePlayerFullscreen,
    handleExitPlayerFullscreen,
    handleToggleAppFullscreen,
    handleVideoTapOrClick,
    handleControlsMouseEnter,
    handleControlsMouseLeave,
    handleControlsFocus,
    handleControlsBlur,
  };
}
