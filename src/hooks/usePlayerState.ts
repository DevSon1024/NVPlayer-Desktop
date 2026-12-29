import { useState, useEffect, useRef, useCallback } from 'react';
import type { PlaybackStatus, PlayerInitResult, NetworkStreamOptions } from '../services/desktop-types';
import type { ResumePromptState } from '../components/PlayerView';
import { desktopAPI } from '../services/desktop-api';

export interface OpenMediaOptions {
  startPosition?: number;
  skipPrompt?: boolean;
}

interface UsePlayerStateProps {
  resumePlaybackPrompt: boolean;
  onNavigateToPlayer: () => void;
}

export function usePlayerState({ resumePlaybackPrompt, onNavigateToPlayer }: UsePlayerStateProps) {
  const [playerStatus, setPlayerStatus] = useState<PlayerInitResult | null>(null);

  const [playbackStatus, setPlaybackStatus] = useState<PlaybackStatus>({
    mediaState: 'idle',
    currentFile: null,
    position: null,
    duration: null,
    paused: true,
    volume: 100,
    muted: false,
    videoWidth: null,
    videoHeight: null,
  });

  const [isScrubbing, setIsScrubbing] = useState(false);
  const [scrubPosition, setScrubPosition] = useState<number | null>(null);
  const [isTrackModalOpen, setIsTrackModalOpen] = useState(false);
  const [resumePrompt, setResumePrompt] = useState<ResumePromptState | null>(null);

  const isCommandInFlightRef = useRef(false);
  const playbackStatusRef = useRef(playbackStatus);
  playbackStatusRef.current = playbackStatus;
  const pendingAutoStartRef = useRef<{
    filePath: string;
    position: number;
    play: boolean;
  } | null>(null);

  const handleDismissError = useCallback(() => {
    setPlaybackStatus((prev) => ({ ...prev, error: undefined }));
  }, []);

  // Initialize player and listen to status updates
  useEffect(() => {
    desktopAPI
      .initializePlayer()
      .then((initRes) => {
        setPlayerStatus(initRes);
      })
      .catch(console.error);

    desktopAPI.getPlaybackStatus().then(setPlaybackStatus).catch(console.error);

    const unsub = desktopAPI.onPlaybackStatus((status) => {
      setPlaybackStatus(status);
      const pending = pendingAutoStartRef.current;
      if (
        pending &&
        status.currentFile &&
        status.currentFile.toLowerCase() === pending.filePath.toLowerCase() &&
        status.mediaState !== 'idle' &&
        status.mediaState !== 'loading'
      ) {
        pendingAutoStartRef.current = null;
        if (status.mediaState !== 'error') {
          (async () => {
            try {
              if (pending.position > 0) {
                await desktopAPI.seek(pending.position);
              }
              if (pending.play) {
                await desktopAPI.play();
              }
            } catch (err) {
              console.error('Failed to auto-seek/play media:', err);
            }
          })();
        }
      }
    });

    return () => {
      unsub?.();
    };
  }, []);

  // Open media with resume check
  const openMediaWithResumeCheck = useCallback(
    async (filePath: string, options?: OpenMediaOptions) => {
      try {
        setResumePrompt(null);

        if (options?.skipPrompt) {
          const targetPos = options.startPosition ?? 0;
          const current = playbackStatusRef.current;
          if (
            current.currentFile &&
            current.currentFile.toLowerCase() === filePath.toLowerCase() &&
            current.mediaState !== 'idle' &&
            current.mediaState !== 'loading' &&
            current.mediaState !== 'error'
          ) {
            onNavigateToPlayer();
            if (targetPos >= 0) {
              await desktopAPI.seek(targetPos);
            }
            await desktopAPI.play();
            return;
          }

          pendingAutoStartRef.current = {
            filePath,
            position: targetPos,
            play: true,
          };
          const status = await desktopAPI.loadFile(filePath);
          setPlaybackStatus(status);
          onNavigateToPlayer();
          if (
            status.mediaState !== 'idle' &&
            status.mediaState !== 'loading' &&
            status.mediaState !== 'error'
          ) {
            pendingAutoStartRef.current = null;
            if (targetPos > 0) {
              await desktopAPI.seek(targetPos);
            }
            await desktopAPI.play();
          }
          return;
        }

        const recent = await desktopAPI.getRecent(100);
        const existing = recent.find((item) => item.filePath.toLowerCase() === filePath.toLowerCase());

        const shouldPrompt =
          resumePlaybackPrompt &&
          existing &&
          existing.lastPosition &&
          existing.lastPosition > 5 &&
          (existing.duration === null || existing.lastPosition < existing.duration * 0.95);

        if (!shouldPrompt) {
          pendingAutoStartRef.current = {
            filePath,
            position: 0,
            play: true,
          };
        } else {
          pendingAutoStartRef.current = null;
        }

        const status = await desktopAPI.loadFile(filePath);
        setPlaybackStatus(status);
        onNavigateToPlayer();

        if (shouldPrompt && existing && existing.lastPosition) {
          setResumePrompt({
            filePath,
            position: existing.lastPosition,
            duration: existing.duration ?? null,
          });
        } else if (
          status.mediaState !== 'idle' &&
          status.mediaState !== 'loading' &&
          status.mediaState !== 'error'
        ) {
          pendingAutoStartRef.current = null;
          await desktopAPI.play();
        }
      } catch (err) {
        pendingAutoStartRef.current = null;
        console.error('Failed to open media:', err);
      }
    },
    [resumePlaybackPrompt, onNavigateToPlayer]
  );

  const openNetworkStream = useCallback(
    async (url: string, options?: NetworkStreamOptions) => {
      setResumePrompt(null);
      pendingAutoStartRef.current = {
        filePath: url,
        position: 0,
        play: true,
      };
      const status = await desktopAPI.loadNetworkStream(url, options);
      setPlaybackStatus(status);
      onNavigateToPlayer();
      if (
        status.mediaState !== 'idle' &&
        status.mediaState !== 'loading' &&
        status.mediaState !== 'error'
      ) {
        pendingAutoStartRef.current = null;
        await desktopAPI.play();
      }
      return status;
    },
    [onNavigateToPlayer]
  );

  const handleResumePlayback = useCallback(async () => {
    if (!resumePrompt) return;
    const target = resumePrompt.position;
    setResumePrompt(null);
    try {
      await desktopAPI.seek(target);
      await desktopAPI.play();
    } catch (err) {
      console.error('Failed to resume playback:', err);
    }
  }, [resumePrompt]);

  const handleStartFromBeginning = useCallback(async () => {
    setResumePrompt(null);
    try {
      await desktopAPI.seek(0);
      await desktopAPI.play();
    } catch (err) {
      console.error('Failed to start from beginning:', err);
    }
  }, []);

  const handleOpenFile = useCallback(async () => {
    if (isCommandInFlightRef.current) return;
    isCommandInFlightRef.current = true;
    try {
      const res = await desktopAPI.openFileDialog();
      if (!res.canceled && res.filePath) {
        await openMediaWithResumeCheck(res.filePath);
      }
    } catch (err) {
      console.error('Failed to open file dialog:', err);
      setPlaybackStatus((prev) => ({
        ...prev,
        error: err instanceof Error ? err.message : 'Failed to open file dialog',
      }));
    } finally {
      isCommandInFlightRef.current = false;
    }
  }, [openMediaWithResumeCheck]);

  const handleTogglePlayPause = useCallback(async () => {
    if (isCommandInFlightRef.current) return;
    isCommandInFlightRef.current = true;
    try {
      const res = await desktopAPI.togglePause();
      setPlaybackStatus(res);
    } catch (err) {
      console.error('Failed to toggle play/pause:', err);
      setPlaybackStatus((prev) => ({
        ...prev,
        error: err instanceof Error ? err.message : 'Play/pause command failed',
      }));
    } finally {
      isCommandInFlightRef.current = false;
    }
  }, []);

  const handleSeekSliderChange = useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
    const nextVal = parseFloat(e.target.value);
    setScrubPosition(nextVal);
  }, []);

  const handleSeekMouseDown = useCallback(() => {
    setIsScrubbing(true);
    setScrubPosition(playbackStatus.position ?? 0);
  }, [playbackStatus.position]);

  const commitSeek = useCallback(
    async (directVal?: number) => {
      const targetSec = directVal !== undefined ? directVal : scrubPosition;
      setIsScrubbing(false);
      setScrubPosition(null);

      if (targetSec === null || targetSec === undefined || !Number.isFinite(targetSec)) {
        return;
      }

      try {
        const res = await desktopAPI.seek(targetSec);
        setPlaybackStatus(res);
      } catch (err) {
        console.error('Seek operation failed:', err);
      }
    },
    [scrubPosition]
  );

  const handleVolume = useCallback(async (e: React.ChangeEvent<HTMLInputElement>) => {
    const newVol = parseFloat(e.target.value);
    setPlaybackStatus((prev) => ({ ...prev, volume: newVol, muted: newVol === 0 ? prev.muted : false }));
    try {
      const res = await desktopAPI.setVolume(newVol);
      setPlaybackStatus(res);
    } catch (err) {
      console.error('Failed to set volume:', err);
    }
  }, []);

  const handleToggleMute = useCallback(async () => {
    try {
      const res = await desktopAPI.toggleMute();
      setPlaybackStatus(res);
    } catch (err) {
      console.error('Failed to toggle mute:', err);
    }
  }, []);

  const handleFrameStep = useCallback(async () => {
    try {
      const res = await desktopAPI.frameStep();
      setPlaybackStatus(res);
    } catch (err) {
      console.error('Failed to frame step:', err);
    }
  }, []);

  const handleFrameBackStep = useCallback(async () => {
    try {
      const res = await desktopAPI.frameBackStep();
      setPlaybackStatus(res);
    } catch (err) {
      console.error('Failed to frame back step:', err);
    }
  }, []);

  const handleCaptureFrame = useCallback(async (customDir?: string) => {
    try {
      return await desktopAPI.captureFrame(customDir);
    } catch (err) {
      console.error('Failed to capture frame:', err);
      return { success: false, error: err instanceof Error ? err.message : String(err) };
    }
  }, []);

  const handleSetSpeed = useCallback(async (speed: number) => {
    try {
      const res = await desktopAPI.setSpeed(speed);
      setPlaybackStatus(res);
    } catch (err) {
      console.error('Failed to set speed:', err);
    }
  }, []);

  return {
    playerStatus,
    playbackStatus,
    setPlaybackStatus,
    isScrubbing,
    scrubPosition,
    isTrackModalOpen,
    setIsTrackModalOpen,
    resumePrompt,
    setResumePrompt,
    openMediaWithResumeCheck,
    openNetworkStream,
    handleResumePlayback,
    handleStartFromBeginning,
    handleOpenFile,
    handleTogglePlayPause,
    handleSeekSliderChange,
    handleSeekMouseDown,
    commitSeek,
    handleVolume,
    handleToggleMute,
    handleDismissError,
    handleFrameStep,
    handleFrameBackStep,
    handleCaptureFrame,
    handleSetSpeed,
  };
}
