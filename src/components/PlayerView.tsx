import React, { useState, useEffect, useCallback, useRef } from 'react';
import {
  Play,
  Pause,
  FolderOpen,
  Volume2,
  VolumeX,
  AlertCircle,
  RotateCcw,
  Repeat,
  X,
  Maximize2,
  Minimize2,
  Clock,
  SkipBack,
  SkipForward,
  Headphones,
  Subtitles,
  Camera,
  Info,
  MoreHorizontal,
} from 'lucide-react';
import { useContainerWidth } from '../hooks/useResponsiveLayout';
import type { PlaybackStatus, PlaylistItem, PlayerTracksSnapshot } from '../types/electron';
import type { AppSettings } from '../types/settings';
import { formatTime } from '../utils/formatters';
import {
  isEditableTarget,
  matchesShortcut,
  resolveShortcuts,
} from '../utils/shortcuts';
import { M3GappedScrubber } from './M3GappedScrubber';
import { FrameCaptureModal } from './FrameCaptureModal';
import { AudioSubtitleModal, TrackModalTab } from './modals/AudioSubtitleModal';
import { FullscreenFloatingIsland } from './FullscreenFloatingIsland';

export interface ActivePlaylistState {
  playlistId: string;
  playlistName: string;
  items: PlaylistItem[];
  currentIndex: number;
}

export interface ResumePromptState {
  filePath: string;
  position: number;
  duration: number | null;
}

export interface PlayerViewProps {
  videoViewportRef: React.Ref<HTMLDivElement>;
  playbackStatus: PlaybackStatus;
  activePlaylist: ActivePlaylistState | null;
  resumePrompt: ResumePromptState | null;
  isFullscreen: boolean;
  showOverlay: boolean;
  isDesktopBridge: boolean;
  isScrubbing: boolean;
  scrubPosition: number | null;
  isTrackModalOpen?: boolean;
  onTrackModalOpenChange?: (open: boolean) => void;
  modalDock?: 'right' | 'left';
  onToggleModalDock?: () => void;
  onNavigateBack?: () => void;
  onOpenFile: () => void;
  onTogglePlayPause: () => void;
  onToggleMute: () => void;
  onVolumeChange: (e: React.ChangeEvent<HTMLInputElement>) => void;
  onSeekSliderChange: (e: React.ChangeEvent<HTMLInputElement>) => void;
  onSeekMouseDown: () => void;
  onCommitSeek: (targetSeconds?: number) => void;
  onTriggerFullscreenToggle: () => void;
  onPlayNextPlaylistItem: () => void;
  onPlayPrevPlaylistItem: () => void;
  onResumePlayback: () => void;
  onStartFromBeginning: () => void;
  onDismissResumePrompt: () => void;
  onDismissError: () => void;
  onVideoTapOrClick: (e: React.MouseEvent | React.TouchEvent) => void;
  onControlsMouseEnter: () => void;
  onControlsMouseLeave: () => void;
  onControlsFocus: () => void;
  onControlsBlur: () => void;
  onFrameStep?: () => void;
  onFrameBackStep?: () => void;
  onCaptureFrame?: (customDir?: string) => Promise<{ success: boolean; filePath?: string; frameNumber?: number; error?: string }>;
  onSetSpeed?: (speed: number) => void;
  onUserActivity?: () => void;
  settings?: AppSettings;
  onUpdateSetting?: <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => Promise<void> | void;
  onPageContextMenu?: (e: React.MouseEvent) => void;
  onOpenMediaInfo?: () => void;
  isExternalModalOpen?: boolean;
}

const SPEED_STEPS = [0.5, 1.0, 1.25, 1.5, 2.0];



export const PlayerView: React.FC<PlayerViewProps> = ({
  videoViewportRef,
  playbackStatus,
  activePlaylist,
  resumePrompt,
  isFullscreen,
  showOverlay,
  isDesktopBridge,
  isScrubbing,
  scrubPosition,
  isTrackModalOpen: externalModalOpen,
  onTrackModalOpenChange,
  modalDock: externalModalDock,
  onToggleModalDock,
  onNavigateBack,
  onOpenFile,
  onTogglePlayPause,
  onToggleMute,
  onVolumeChange,
  onCommitSeek,
  onTriggerFullscreenToggle,
  onPlayNextPlaylistItem,
  onPlayPrevPlaylistItem,
  onResumePlayback,
  onStartFromBeginning,
  onDismissResumePrompt,
  onDismissError,
  onVideoTapOrClick,
  onControlsMouseEnter,
  onControlsMouseLeave,
  onControlsFocus,
  onControlsBlur,
  onFrameStep,
  onFrameBackStep,
  onCaptureFrame,
  onSetSpeed,
  onUserActivity,
  settings,
  onUpdateSetting,
  onPageContextMenu,
  onOpenMediaInfo,
  isExternalModalOpen = false,
}) => {
  const [tracks, setTracks] = useState<PlayerTracksSnapshot | null>(null);
  const [internalModalOpen, setInternalModalOpen] = useState(false);
  const isTrackModalOpen = externalModalOpen !== undefined ? externalModalOpen : internalModalOpen;

  const setModalOpen = useCallback(
    (open: boolean) => {
      if (onTrackModalOpenChange) {
        onTrackModalOpenChange(open);
      } else {
        setInternalModalOpen(open);
      }
    },
    [onTrackModalOpenChange]
  );

  const [activeTab, setActiveTab] = useState<TrackModalTab>('audio');
  const [internalModalDock, setInternalModalDock] = useState<'right' | 'left'>('right');
  const modalDock = externalModalDock !== undefined ? externalModalDock : internalModalDock;

  const handleToggleDock = useCallback(() => {
    if (onToggleModalDock) {
      onToggleModalDock();
    } else {
      setInternalModalDock((prev) => (prev === 'right' ? 'left' : 'right'));
    }
  }, [onToggleModalDock]);

  const [audioDelay, setAudioDelay] = useState(0);
  const [subtitleDelay, setSubtitleDelay] = useState(0);
  const [isIslandMoreOpen, setIsIslandMoreOpen] = useState(false);
  const [isCompactMoreOpen, setIsCompactMoreOpen] = useState(false);
  const playerRootRef = useRef<HTMLDivElement>(null);
  const playerContainerWidth = useContainerWidth(playerRootRef);
  const isCompactPlayer = playerContainerWidth > 0 && playerContainerWidth < 520;
  const isMediumPlayer = playerContainerWidth >= 520 && playerContainerWidth < 840;

  useEffect(() => {
    if (!showOverlay) {
      setIsIslandMoreOpen(false);
    }
  }, [showOverlay]);

  // Immediate native bounds synchronization whenever modal dock or open state changes
  useEffect(() => {
    const syncBounds = () => {
      if (!window.nosvedAPI?.setVideoBounds) return;
      const el = document.getElementById('nosved-video-viewport');
      if (el) {
        const rect = el.getBoundingClientRect();
        const dpr = window.devicePixelRatio || 1;
        window.nosvedAPI
          .setVideoBounds({
            x: Math.round(rect.left * dpr),
            y: Math.round(rect.top * dpr),
            width: Math.max(0, Math.round(rect.width * dpr)),
            height: Math.max(0, Math.round(rect.height * dpr)),
            visible: true,
          })
          .catch(console.error);
      }
    };

    syncBounds();
    const raf1 = requestAnimationFrame(() => {
      syncBounds();
      const raf2 = requestAnimationFrame(() => {
        syncBounds();
      });
  return () => cancelAnimationFrame(raf2);
    });
  return () => cancelAnimationFrame(raf1);
  }, [modalDock, isTrackModalOpen, isFullscreen]);

  // Sync subtitle settings to native libmpv whenever settings or file changes
  useEffect(() => {
    if (settings?.subtitleFontSize && window.nosvedAPI?.setSubtitleFontSize) {
      window.nosvedAPI.setSubtitleFontSize(settings.subtitleFontSize).catch(console.error);
    }
    if (settings?.subtitleColor && window.nosvedAPI?.setSubtitleColor) {
      window.nosvedAPI.setSubtitleColor(settings.subtitleColor).catch(console.error);
    }
  }, [settings?.subtitleFontSize, settings?.subtitleColor, playbackStatus.currentFile]);

  // On-Screen Display (OSD) HUD State & Trigger
  interface OsdState {
    type: 'volume' | 'seek' | 'play' | 'pause' | 'mute' | 'double_tap_left' | 'double_tap_right' | 'generic';
    value?: string | number;
    subValue?: string;
  }
  const [osd, setOsd] = useState<OsdState | null>(null);
  const osdTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const triggerOsd = useCallback((state: OsdState, durationMs = 1000) => {
    if (osdTimerRef.current) clearTimeout(osdTimerRef.current);
    setOsd(state);
    osdTimerRef.current = setTimeout(() => {
      setOsd(null);
    }, durationMs);
  }, []);

  // Loop playback state
  const [isLooping, setIsLooping] = useState(false);
  const handleToggleLoop = useCallback(() => {
    setIsLooping((prev) => {
      const next = !prev;
      triggerOsd({
        type: 'generic',
        value: next ? 'Loop: On' : 'Loop: Off',
      });
      return next;
    });
  }, [triggerOsd]);

  useEffect(() => {
    if (isLooping && playbackStatus.mediaState === 'ended') {
      onCommitSeek(0);
      if (playbackStatus.paused) {
        onTogglePlayPause();
      }
    }
  }, [isLooping, playbackStatus.mediaState, playbackStatus.paused, onCommitSeek, onTogglePlayPause]);

  // Frame Capture Modal State
  const [isFrameCaptureOpen, setIsFrameCaptureOpen] = useState(false);

  const handleToggleFrameCapture = useCallback(() => {
    setIsFrameCaptureOpen((prev) => {
      const next = !prev;
      if (next && !playbackStatus.paused) {
        onTogglePlayPause();
      }
      return next;
    });
  }, [playbackStatus.paused, onTogglePlayPause]);

  const handleCycleSpeed = useCallback(() => {
    const currentSpeed = playbackStatus.speed ?? 1.0;
    const currentIndex = SPEED_STEPS.findIndex((s) => Math.abs(s - currentSpeed) < 0.05);
    const nextSpeed =
      (currentIndex >= 0 && currentIndex < SPEED_STEPS.length - 1
        ? SPEED_STEPS[currentIndex + 1]
        : SPEED_STEPS[0]) ?? 1.0;
    if (onSetSpeed) {
      onSetSpeed(nextSpeed);
    } else if (window.nosvedAPI?.setSpeed) {
      window.nosvedAPI.setSpeed(nextSpeed);
    }
  }, [playbackStatus.speed, onSetSpeed]);

  // Viewport Mouse Wheel Gesture: Vertical -> Volume, Horizontal / Shift+Wheel -> Seek
  const handleViewportWheel = useCallback(
    (e: React.WheelEvent) => {
      e.preventDefault();
      e.stopPropagation();

      if (!playbackStatus.currentFile) return;

      if (Math.abs(e.deltaX) > Math.abs(e.deltaY) || e.shiftKey) {
        const delta = e.shiftKey ? e.deltaY : e.deltaX;
        const step = delta > 0 ? 5 : -5;
        const currentPos = playbackStatus.position ?? 0;
        const maxPos = playbackStatus.duration ?? currentPos + 10;
        const targetPos = Math.max(0, Math.min(maxPos, currentPos + step));
        onCommitSeek(targetPos);
        triggerOsd({
          type: 'seek',
          value: step > 0 ? '+5s' : '-5s',
          subValue: formatTime(targetPos),
        });
      } else {
        const step = e.deltaY < 0 ? 5 : -5;
        const newVol = Math.max(0, Math.min(100, Math.round(playbackStatus.volume + step)));
        if (window.nosvedAPI?.setVolume) {
          window.nosvedAPI.setVolume(newVol).catch(console.error);
        }
        triggerOsd({
          type: 'volume',
          value: newVol,
        });
      }
    },
    [playbackStatus.currentFile, playbackStatus.position, playbackStatus.duration, playbackStatus.volume, onCommitSeek, triggerOsd]
  );

  // Viewport Pointer Drag Gesture (Swipe to seek horizontally, drag vertically for volume)
  const clickTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const dragStartRef = useRef<{ x: number; y: number; initialPos: number; initialVol: number } | null>(null);
  const [isPointerDragging, setIsPointerDragging] = useState(false);

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    dragStartRef.current = {
      x: e.clientX,
      y: e.clientY,
      initialPos: playbackStatus.position ?? 0,
      initialVol: playbackStatus.volume,
    };
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    onUserActivity?.();
    if (!dragStartRef.current) return;
    const deltaX = e.clientX - dragStartRef.current.x;
    const deltaY = dragStartRef.current.y - e.clientY;

    if (!isPointerDragging && (Math.abs(deltaX) > 18 || Math.abs(deltaY) > 18)) {
      setIsPointerDragging(true);
      if (clickTimerRef.current) {
        clearTimeout(clickTimerRef.current);
        clickTimerRef.current = null;
      }
    }

    if (isPointerDragging) {
      if (Math.abs(deltaX) > Math.abs(deltaY)) {
        const rect = e.currentTarget.getBoundingClientRect();
        const duration = playbackStatus.duration || 100;
        const seekOffset = (deltaX / rect.width) * Math.min(120, duration * 0.25);
        const targetPos = Math.max(0, Math.min(duration, dragStartRef.current.initialPos + seekOffset));
        triggerOsd(
          {
            type: 'seek',
            value: `${seekOffset > 0 ? '+' : ''}${Math.round(seekOffset)}s`,
            subValue: formatTime(targetPos),
          },
          500
        );
      } else {
        const volOffset = Math.round((deltaY / 180) * 100);
        const newVol = Math.max(0, Math.min(100, dragStartRef.current.initialVol + volOffset));
        if (window.nosvedAPI?.setVolume) {
          window.nosvedAPI.setVolume(newVol).catch(console.error);
        }
        triggerOsd(
          {
            type: 'volume',
            value: newVol,
          },
          500
        );
      }
    }
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (dragStartRef.current && isPointerDragging) {
      const deltaX = e.clientX - dragStartRef.current.x;
      const deltaY = dragStartRef.current.y - e.clientY;
      if (Math.abs(deltaX) > Math.abs(deltaY)) {
        const rect = e.currentTarget.getBoundingClientRect();
        const duration = playbackStatus.duration || 100;
        const seekOffset = (deltaX / rect.width) * Math.min(120, duration * 0.25);
        const targetPos = Math.max(0, Math.min(duration, dragStartRef.current.initialPos + seekOffset));
        onCommitSeek(targetPos);
      }
    }
    dragStartRef.current = null;
    setTimeout(() => setIsPointerDragging(false), 60);
  };

  // Viewport Click & Double-Tap Zones
  const handleViewportClick = (e: React.MouseEvent<HTMLDivElement>) => {
    if (isPointerDragging) return;

    onVideoTapOrClick(e);

    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = (e.clientX - rect.left) / rect.width;

    if (clickTimerRef.current) {
      clearTimeout(clickTimerRef.current);
      clickTimerRef.current = null;

      if (ratio < 0.35) {
        const currentPos = playbackStatus.position ?? 0;
        const targetPos = Math.max(0, currentPos - 10);
        onCommitSeek(targetPos);
        triggerOsd({ type: 'double_tap_left', value: '10s' });
      } else if (ratio > 0.65) {
        const currentPos = playbackStatus.position ?? 0;
        const maxPos = playbackStatus.duration ?? currentPos + 10;
        const targetPos = Math.min(maxPos, currentPos + 10);
        onCommitSeek(targetPos);
        triggerOsd({ type: 'double_tap_right', value: '10s' });
      } else {
        onTriggerFullscreenToggle();
      }
    } else {
      // Double-click detection window without triggering single-click pause
      clickTimerRef.current = setTimeout(() => {
        clickTimerRef.current = null;
      }, 250);
    }
  };

  // Fetch tracks snapshot from libmpv
  const fetchTracks = useCallback(async () => {
    if (window.nosvedAPI?.getTracks) {
      try {
        const snapshot = await window.nosvedAPI.getTracks();
        setTracks(snapshot);
      } catch (err) {
        console.error('Failed to get tracks snapshot:', err);
      }
    }
  }, []);

  // Keyboard navigation & playback shortcuts
  useEffect(() => {
    const shortcuts = resolveShortcuts(settings?.shortcuts);

    const handleKeyDown = (e: KeyboardEvent) => {
      if (isExternalModalOpen) {
        return;
      }
      if (isEditableTarget(e.target)) {
        return;
      }

      if (matchesShortcut(e, shortcuts.frameCapture)) {
        e.preventDefault();
        e.stopPropagation();
        handleToggleFrameCapture();
        return;
      }

      if (matchesShortcut(e, shortcuts.playerFullscreen)) {
        e.preventDefault();
        e.stopPropagation();
        onTriggerFullscreenToggle();
        return;
      }

      if (e.code === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        if (resumePrompt) {
          onDismissResumePrompt();
          return;
        }
        if (playbackStatus.error) {
          onDismissError();
          return;
        }
        if (isTrackModalOpen) {
          setModalOpen(false);
          return;
        }
        if (isFullscreen) {
          onTriggerFullscreenToggle();
          return;
        }
        if (onNavigateBack) {
          onNavigateBack();
        }
        return;
      }

      if (
        matchesShortcut(e, shortcuts.playPause) ||
        matchesShortcut(e, shortcuts.playPauseAlt)
      ) {
        e.preventDefault();
        e.stopPropagation();
        onTogglePlayPause();
        triggerOsd({
          type: playbackStatus.paused ? 'play' : 'pause',
        });
        return;
      }

      if (
        matchesShortcut(e, shortcuts.navigateBack) ||
        matchesShortcut(e, shortcuts.navigateForward) ||
        e.key === 'BrowserBack' ||
        e.key === 'BrowserForward'
      ) {
        return;
      }

      if (matchesShortcut(e, shortcuts.seekBackwardLong)) {
        e.preventDefault();
        e.stopPropagation();
        if (playbackStatus.position !== null) {
          const newPos = Math.max(0, playbackStatus.position - 10);
          onCommitSeek(newPos);
          triggerOsd({ type: 'double_tap_left', value: '10s' });
        }
        return;
      }

      if (matchesShortcut(e, shortcuts.seekForwardLong)) {
        e.preventDefault();
        e.stopPropagation();
        if (playbackStatus.position !== null) {
          const max = playbackStatus.duration ?? playbackStatus.position + 10;
          const newPos = Math.min(max, playbackStatus.position + 10);
          onCommitSeek(newPos);
          triggerOsd({ type: 'double_tap_right', value: '10s' });
        }
        return;
      }

      if (!e.altKey && !e.ctrlKey && !e.metaKey && matchesShortcut(e, shortcuts.seekBackward)) {
        e.preventDefault();
        e.stopPropagation();
        if (playbackStatus.position !== null) {
          const newPos = Math.max(0, playbackStatus.position - 5);
          onCommitSeek(newPos);
          triggerOsd({ type: 'seek', value: '-5s', subValue: formatTime(newPos) });
        }
        return;
      }

      if (!e.altKey && !e.ctrlKey && !e.metaKey && matchesShortcut(e, shortcuts.seekForward)) {
        e.preventDefault();
        e.stopPropagation();
        if (playbackStatus.position !== null) {
          const max = playbackStatus.duration ?? playbackStatus.position + 5;
          const newPos = Math.min(max, playbackStatus.position + 5);
          onCommitSeek(newPos);
          triggerOsd({ type: 'seek', value: '+5s', subValue: formatTime(newPos) });
        }
        return;
      }

      if (matchesShortcut(e, shortcuts.volumeUp)) {
        e.preventDefault();
        e.stopPropagation();
        const newVol = Math.min(100, Math.round(playbackStatus.volume + 5));
        if (window.nosvedAPI?.setVolume) {
          window.nosvedAPI.setVolume(newVol).catch(console.error);
        }
        triggerOsd({ type: 'volume', value: newVol });
        return;
      }

      if (matchesShortcut(e, shortcuts.volumeDown)) {
        e.preventDefault();
        e.stopPropagation();
        const newVol = Math.max(0, Math.round(playbackStatus.volume - 5));
        if (window.nosvedAPI?.setVolume) {
          window.nosvedAPI.setVolume(newVol).catch(console.error);
        }
        triggerOsd({ type: 'volume', value: newVol });
        return;
      }

      if (matchesShortcut(e, shortcuts.mute)) {
        e.preventDefault();
        e.stopPropagation();
        onToggleMute();
        triggerOsd({
          type: 'mute',
          value: playbackStatus.muted ? 'Unmuted' : 'Muted',
        });
        return;
      }

      if (matchesShortcut(e, shortcuts.audioTracks)) {
        e.preventDefault();
        e.stopPropagation();
        if (isTrackModalOpen && activeTab === 'audio') {
          setModalOpen(false);
        } else {
          fetchTracks();
          setActiveTab('audio');
          setModalOpen(true);
        }
        return;
      }

      if (matchesShortcut(e, shortcuts.subtitleTracks)) {
        e.preventDefault();
        e.stopPropagation();
        if (isTrackModalOpen && activeTab === 'subtitles') {
          setModalOpen(false);
        } else {
          fetchTracks();
          setActiveTab('subtitles');
          setModalOpen(true);
        }
        return;
      }

      if (matchesShortcut(e, shortcuts.openFile)) {
        e.preventDefault();
        e.stopPropagation();
        onOpenFile();
        return;
      }

      if (matchesShortcut(e, shortcuts.nextTrack) && activePlaylist) {
        e.preventDefault();
        e.stopPropagation();
        onPlayNextPlaylistItem();
        return;
      }

      if (matchesShortcut(e, shortcuts.prevTrack) && activePlaylist) {
        e.preventDefault();
        e.stopPropagation();
        onPlayPrevPlaylistItem();
        return;
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [
    settings?.shortcuts,
    isFrameCaptureOpen,
    handleToggleFrameCapture,
    playbackStatus.paused,
    playbackStatus.position,
    playbackStatus.duration,
    playbackStatus.volume,
    playbackStatus.muted,
    playbackStatus.error,
    playbackStatus.fps,
    isFullscreen,
    isTrackModalOpen,
    isExternalModalOpen,
    activeTab,
    activePlaylist,
    onOpenFile,
    onPlayNextPlaylistItem,
    onPlayPrevPlaylistItem,
    onCommitSeek,
    onDismissError,
    onNavigateBack,
    onTogglePlayPause,
    onToggleMute,
    onTriggerFullscreenToggle,
    triggerOsd,
    resumePrompt,
    onDismissResumePrompt,
    fetchTracks,
    setModalOpen,
  ]);

  const handleSelectAudioTrack = async (trackId: number) => {
    if (window.nosvedAPI?.setAudioTrack) {
      try {
        const updated = await window.nosvedAPI.setAudioTrack(trackId);
        setTracks(updated);
      } catch (err) {
        console.error('Failed to set audio track:', err);
      }
    }
  };

  const handleSelectSubtitleTrack = async (trackId: number | 'no') => {
    if (window.nosvedAPI?.setSubtitleTrack) {
      try {
        const updated = await window.nosvedAPI.setSubtitleTrack(trackId);
        if (trackId !== 'no' && window.nosvedAPI.setSubtitlesVisible) {
          await window.nosvedAPI.setSubtitlesVisible(true);
        }
        setTracks(updated);
      } catch (err) {
        console.error('Failed to set subtitle track:', err);
      }
    }
  };

  const handleToggleSubtitlesVisible = async (visible: boolean) => {
    if (window.nosvedAPI?.setSubtitlesVisible) {
      try {
        const updated = await window.nosvedAPI.setSubtitlesVisible(visible);
        setTracks(updated);
      } catch (err) {
        console.error('Failed to toggle subtitle visibility:', err);
      }
    }
  };

  const handleLoadExternalSubtitle = async () => {
    if (window.nosvedAPI?.selectSubtitleFile) {
      try {
        const res = await window.nosvedAPI.selectSubtitleFile();
        if (res.tracks) {
          setTracks(res.tracks);
        }
      } catch (err) {
        console.error('Failed to load external subtitle:', err);
      }
    }
  };

  const handleAudioDelayChange = async (deltaSeconds: number) => {
    const next = Math.round((audioDelay + deltaSeconds) * 10) / 10;
    setAudioDelay(next);
    if (window.nosvedAPI?.setAudioDelay) {
      await window.nosvedAPI.setAudioDelay(next).catch(console.error);
    }
  };

  const handleSubtitleDelayChange = async (deltaSeconds: number) => {
    const next = Math.round((subtitleDelay + deltaSeconds) * 10) / 10;
    setSubtitleDelay(next);
    if (window.nosvedAPI?.setSubtitleDelay) {
      await window.nosvedAPI.setSubtitleDelay(next).catch(console.error);
    }
  };

  const selectedAudioTrack = tracks?.audioTracks.find(
    (tr) => String(tr.id) === String(tracks?.selectedAudioId) || (tr.selected && tracks?.selectedAudioId !== 'no')
  );

  const selectedSubTrack = tracks?.subtitlesVisible
    ? tracks?.subtitleTracks.find(
        (tr) => String(tr.id) === String(tracks?.selectedSubtitleId) || (tr.selected && tracks?.selectedSubtitleId !== 'no')
      )
    : null;

  const currentDuration = playbackStatus.duration ?? 0;
  const currentPos = isScrubbing && scrubPosition !== null ? scrubPosition : (playbackStatus.position ?? 0);
  const remainingSec = Math.max(0, currentDuration - currentPos);
  const currentSpeed = playbackStatus.speed ?? 1.0;

  const threeFingerTouchRef = useRef<{
    active: boolean;
    startY: number;
    startVol: number;
    moved: boolean;
    lastSentAt: number;
  }>({ active: false, startY: 0, startVol: 100, moved: false, lastSentAt: 0 });

  const handleThreeFingerTouchStart = useCallback(
    (e: React.TouchEvent<HTMLDivElement>) => {
      if (e.touches.length === 3) {
        const t0 = e.touches.item(0);
        const t1 = e.touches.item(1);
        const t2 = e.touches.item(2);
        if (!t0 || !t1 || !t2) return;
        const avgY = (t0.clientY + t1.clientY + t2.clientY) / 3;
        threeFingerTouchRef.current = {
          active: true,
          startY: avgY,
          startVol: playbackStatus.volume ?? 100,
          moved: false,
          lastSentAt: 0,
        };
        onUserActivity?.();
      }
    },
    [playbackStatus.volume, onUserActivity]
  );

  const handleThreeFingerTouchMove = useCallback(
    (e: React.TouchEvent<HTMLDivElement>) => {
      if (!threeFingerTouchRef.current.active || e.touches.length !== 3) return;
      const t0 = e.touches.item(0);
      const t1 = e.touches.item(1);
      const t2 = e.touches.item(2);
      if (!t0 || !t1 || !t2) return;
      const avgY = (t0.clientY + t1.clientY + t2.clientY) / 3;
      const deltaY = threeFingerTouchRef.current.startY - avgY;
      if (Math.abs(deltaY) > 12) {
        threeFingerTouchRef.current.moved = true;
        const now = Date.now();
        if (now - threeFingerTouchRef.current.lastSentAt > 40) {
          threeFingerTouchRef.current.lastSentAt = now;
          const nextVol = Math.max(
            0,
            Math.min(100, Math.round(threeFingerTouchRef.current.startVol + deltaY * 0.4))
          );
          window.nosvedAPI?.setVolume(nextVol).catch(console.error);
        }
      }
    },
    []
  );

  const handleThreeFingerTouchEnd = useCallback(
    (e: React.TouchEvent<HTMLDivElement>) => {
      if (threeFingerTouchRef.current.active && e.touches.length < 3) {
        const wasTap = !threeFingerTouchRef.current.moved;
        threeFingerTouchRef.current.active = false;
        if (wasTap && playbackStatus.currentFile && playbackStatus.mediaState !== 'idle') {
          onTogglePlayPause();
        }
      }
    },
    [playbackStatus.currentFile, playbackStatus.mediaState, onTogglePlayPause]
  );

  const handleVideoSurfaceContextMenu = useCallback(
    async (e: React.MouseEvent<HTMLDivElement>) => {
      e.preventDefault();
      e.stopPropagation();

      if (
        !isDesktopBridge ||
        !playbackStatus.currentFile ||
        playbackStatus.mediaState === 'idle' ||
        resumePrompt ||
        !window.nosvedAPI?.showVideoContextMenu
      ) {
        onPageContextMenu?.(e);
        return;
      }

      const step = settings?.seekStepSeconds || 10;
      const selected = await window.nosvedAPI
        .showVideoContextMenu([
          {
            id: 'play-pause',
            label: playbackStatus.paused ? 'Play\tSpace' : 'Pause\tSpace',
          },
          {
            id: 'seek-back',
            label: `Rewind ${step}s\tLeft`,
            disabled: playbackStatus.position === null,
          },
          {
            id: 'seek-fwd',
            label: `Forward ${step}s\tRight`,
            disabled: playbackStatus.position === null,
          },
          { id: 'sep-1', label: '', separator: true },
          {
            id: 'mute',
            label: playbackStatus.muted ? 'Unmute\tM' : 'Mute\tM',
            checked: playbackStatus.muted,
          },
          {
            id: 'speed-cycle',
            label: `Playback Speed (${currentSpeed.toFixed(2).replace(/\.00$/, '.0')}x)`,
          },
          {
            id: 'tracks',
            label: 'Audio & Subtitles...',
          },
          {
            id: 'capture',
            label: 'Capture Frame...',
          },
          {
            id: 'media-info',
            label: 'Media Info / Properties...\tCtrl+I',
          },
          { id: 'sep-2', label: '', separator: true },
          {
            id: 'fullscreen',
            label: isFullscreen ? 'Exit Fullscreen\tF / Esc' : 'Fullscreen\tF',
            checked: isFullscreen,
          },
          {
            id: 'open-file',
            label: 'Open Video File...',
          },
          {
            id: 'back',
            label: isFullscreen ? 'Exit Player' : 'Back to Previous Page\tBackspace',
          },
        ])
        .catch(() => null);

      if (!selected) return;

      if (selected === 'play-pause') {
        onTogglePlayPause();
      } else if (selected === 'seek-back' && playbackStatus.position !== null) {
        onCommitSeek(Math.max(0, playbackStatus.position - step));
      } else if (selected === 'seek-fwd' && playbackStatus.position !== null) {
        const max = playbackStatus.duration ?? playbackStatus.position + step;
        onCommitSeek(Math.min(max, playbackStatus.position + step));
      } else if (selected === 'mute') {
        onToggleMute();
      } else if (selected === 'speed-cycle') {
        handleCycleSpeed();
      } else if (selected === 'tracks') {
        if (isFullscreen) {
          onTriggerFullscreenToggle();
        }
        fetchTracks();
        setModalOpen(true);
      } else if (selected === 'capture') {
        if (isFullscreen) {
          onTriggerFullscreenToggle();
        }
        setIsFrameCaptureOpen(true);
      } else if (selected === 'media-info') {
        onOpenMediaInfo?.();
      } else if (selected === 'fullscreen') {
        onTriggerFullscreenToggle();
      } else if (selected === 'open-file') {
        onOpenFile();
      } else if (selected === 'back') {
        onNavigateBack?.();
      }
    },
    [
      isDesktopBridge,
      playbackStatus.currentFile,
      playbackStatus.mediaState,
      playbackStatus.paused,
      playbackStatus.position,
      playbackStatus.duration,
      playbackStatus.muted,
      resumePrompt,
      settings?.seekStepSeconds,
      currentSpeed,
      isFullscreen,
      onPageContextMenu,
      onTogglePlayPause,
      onCommitSeek,
      onToggleMute,
      handleCycleSpeed,
      onTriggerFullscreenToggle,
      fetchTracks,
      setModalOpen,
      onOpenMediaInfo,
      onOpenFile,
      onNavigateBack,
    ]
  );

  return (
    <div
      ref={playerRootRef}
      className={
        isFullscreen
          ? `player-fullscreen-active fixed inset-0 z-50 h-screen w-screen p-0 m-0 border-none bg-black overflow-hidden select-none flex flex-col ${
              !showOverlay && !isFrameCaptureOpen && !isTrackModalOpen ? 'cursor-none' : 'cursor-default'
            }`
          : 'w-full flex-1 min-h-0 h-full flex flex-col p-2 gap-2 overflow-hidden select-none bg-background'
      }
      onMouseMove={onUserActivity}
    >

      {!isDesktopBridge && !isFullscreen && (
        <div className="p-3 bg-amber-500/10 border border-amber-500/30 rounded-xl text-amber-500 text-xs flex items-center gap-2 shrink-0" role="alert">
          <AlertCircle size={16} />
          <span>
            <strong>Browser Preview Mode:</strong> Native Electron desktop bridge is not available. Playback controls require the desktop window.
          </span>
        </div>
      )}

      {/* Floating Resume Playback Banner */}
      {resumePrompt && (
        <div
          className={
            isFullscreen
              ? 'fixed top-16 left-1/2 -translate-x-1/2 max-w-xl w-[92%] bg-surface-elevated/95 backdrop-blur-xl border border-border px-5 py-3 rounded-2xl z-50 flex items-center justify-between gap-4 text-foreground shadow-2xl animate-fadeIn'
              : 'w-full max-w-2xl mx-auto bg-surface-elevated/95 backdrop-blur-xl border border-border px-5 py-3 rounded-2xl z-30 flex items-center justify-between gap-4 text-foreground shadow-xl shrink-0 animate-fadeIn'
          }
          role="dialog"
          aria-modal="true"
          onClick={(e) => e.stopPropagation()}
          onDoubleClick={(e) => e.stopPropagation()}
        >
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-8 h-8 rounded-full bg-primary-container flex items-center justify-center text-on-primary-container shrink-0">
              <Clock size={16} />
            </div>
            <div className="truncate">
              <h3 className="text-xs font-semibold text-foreground">Resume Playback</h3>
              <p className="text-[11px] text-muted-foreground truncate">
                Continue from <strong className="text-foreground">{formatTime(resumePrompt.position)}</strong>
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-primary text-primary-foreground font-semibold text-xs shadow hover:scale-[1.02] active:scale-[0.98] transition cursor-pointer border-none"
              onClick={onResumePlayback}
              autoFocus
            >
              <Play size={12} />
              <span>Resume</span>
            </button>
            <button
              type="button"
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl bg-surface-muted hover:bg-surface-elevated text-foreground font-medium text-xs border border-border transition cursor-pointer"
              onClick={onStartFromBeginning}
            >
              <RotateCcw size={12} />
              <span>Restart</span>
            </button>
            <button
              type="button"
              className="p-1 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-muted transition cursor-pointer border-none bg-transparent"
              onClick={onDismissResumePrompt}
              title="Dismiss (Esc)"
              aria-label="Dismiss resume prompt"
            >
              <X size={14} />
            </button>
          </div>
        </div>
      )}

      {/* Player Middle Row: Dynamic Flex Layout to eliminate Win32 HWND airspace occlusion */}
      <div
        className={
          isFullscreen
            ? 'relative w-full flex-1 min-h-0 flex flex-row overflow-hidden'
            : 'w-full flex-1 min-h-0 flex flex-row gap-2 overflow-hidden relative'
        }
      >
        {/* Docked Left Modal */}
        {isTrackModalOpen && modalDock === 'left' && (
          <AudioSubtitleModal
            isOpen={Boolean(isTrackModalOpen)}
            onClose={() => setModalOpen(false)}
            activeTab={activeTab}
            onTabChange={setActiveTab}
            tracks={tracks}
            audioDelay={audioDelay}
            subtitleDelay={subtitleDelay}
            onSelectAudioTrack={handleSelectAudioTrack}
            onSelectSubtitleTrack={handleSelectSubtitleTrack}
            onToggleSubtitlesVisible={handleToggleSubtitlesVisible}
            onLoadExternalSubtitle={handleLoadExternalSubtitle}
            onAudioDelayChange={handleAudioDelayChange}
            onSubtitleDelayChange={handleSubtitleDelayChange}
            onResetAudioDelay={async () => {
              setAudioDelay(0);
              if (window.nosvedAPI?.setAudioDelay) {
                await window.nosvedAPI.setAudioDelay(0).catch(console.error);
              }
            }}
            onResetSubtitleDelay={async () => {
              setSubtitleDelay(0);
              if (window.nosvedAPI?.setSubtitleDelay) {
                await window.nosvedAPI.setSubtitleDelay(0).catch(console.error);
              }
            }}
            settings={settings}
            onUpdateSetting={onUpdateSetting}
            dockPosition="left"
            onToggleDock={handleToggleDock}
            isFullscreen={isFullscreen}
          />
        )}

        {/* Native Player Video Screen Container */}
        <div
          className={
            isFullscreen
              ? `player-container fullscreen-player-container flex-1 min-h-0 h-full relative bg-black overflow-hidden select-none ${
                  showOverlay ? 'cursor-default' : 'cursor-none'
                }`
              : 'player-container flex-1 min-h-0 h-full relative select-none bg-black rounded-xl border border-border/60 overflow-hidden shadow-xl cursor-default'
          }
        onClick={handleViewportClick}
        onWheel={handleViewportWheel}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onTouchStart={handleThreeFingerTouchStart}
        onTouchMove={handleThreeFingerTouchMove}
        onTouchEnd={handleThreeFingerTouchEnd}
        onContextMenu={handleVideoSurfaceContextMenu}
        onMouseMove={onUserActivity}
      >
        <div
          id="nosved-video-viewport"
          className="player-video-viewport absolute inset-0 w-full h-full flex items-center justify-center bg-black overflow-hidden z-10"
          ref={videoViewportRef}
        >
          {playbackStatus.currentFile && (
            <>
              {playbackStatus.mediaState === 'loading' && (
                <div className="absolute inset-0 bg-background/90 flex flex-col items-center justify-center gap-3 text-primary text-xs font-semibold z-20">
                  <div className="w-8 h-8 rounded-full border-2 border-primary/20 border-t-primary animate-spin" />
                  <span>Loading Media Stream...</span>
                </div>
              )}
              {playbackStatus.error && (
                <div
                  className="absolute top-4 left-4 right-4 bg-destructive/90 text-destructive-foreground backdrop-blur-md px-4 py-3 rounded-xl border border-destructive shadow-lg flex items-center justify-between gap-3 text-xs z-30"
                  role="alert"
                  onClick={(e) => e.stopPropagation()}
                >
                  <div className="flex items-center gap-2">
                    <AlertCircle size={16} />
                    <span>{playbackStatus.error}</span>
                  </div>
                  <button
                    type="button"
                    className="p-1 rounded text-destructive-foreground/80 hover:text-destructive-foreground hover:bg-destructive-foreground/15 transition cursor-pointer border-none bg-transparent"
                    onClick={onDismissError}
                    title="Dismiss error (Esc)"
                    aria-label="Dismiss error"
                  >
                    <X size={14} />
                  </button>
                </div>
              )}
            </>
          )}
        </div>

        {/* On-Screen Display (OSD) HUD */}
        {osd && (
          <div className="absolute inset-0 pointer-events-none flex items-center justify-center z-40 animate-fadeIn">
            {osd.type === 'volume' && (
              <div className="flex flex-col items-center gap-2.5 px-6 py-4 rounded-2xl bg-surface-elevated/90 backdrop-blur-md border border-border text-foreground shadow-2xl min-w-[180px]">
                {Number(osd.value) === 0 ? (
                  <VolumeX size={36} className="text-destructive" />
                ) : (
                  <Volume2 size={36} className="text-primary" />
                )}
                <span className="text-sm font-semibold tracking-wide">Volume {osd.value}%</span>
                <div className="w-full h-1.5 rounded-full bg-surface-muted overflow-hidden">
                  <div
                    className="h-full bg-primary rounded-full transition-all duration-150"
                    style={{ width: `${osd.value}%` }}
                  />
                </div>
              </div>
            )}

            {osd.type === 'seek' && (
              <div className="flex flex-col items-center gap-2 px-6 py-4 rounded-2xl bg-surface-elevated/90 backdrop-blur-md border border-border text-foreground shadow-2xl">
                <span className="text-primary font-bold text-lg font-mono">{osd.value}</span>
                {osd.subValue && <span className="text-xs font-mono text-muted-foreground">{osd.subValue}</span>}
              </div>
            )}

            {(osd.type === 'play' || osd.type === 'pause') && (
              <div className="w-16 h-16 rounded-full bg-surface-elevated/90 backdrop-blur-md border border-border text-primary shadow-2xl flex items-center justify-center">
                {osd.type === 'play' ? (
                  <Play size={32} className="ml-1" />
                ) : (
                  <Pause size={32} />
                )}
              </div>
            )}

            {osd.type === 'mute' && (
              <div className="flex flex-col items-center gap-2 px-6 py-4 rounded-2xl bg-surface-elevated/90 backdrop-blur-md border border-border text-foreground shadow-2xl">
                <VolumeX size={36} className="text-destructive" />
                <span className="text-xs font-semibold uppercase tracking-wider">{osd.value}</span>
              </div>
            )}

            {osd.type === 'generic' && (
              <div className="flex items-center gap-2.5 px-6 py-3 rounded-2xl bg-surface-elevated/90 backdrop-blur-md border border-border text-foreground shadow-2xl">
                <Repeat size={20} className="text-primary" />
                <span className="text-sm font-semibold">{osd.value}</span>
              </div>
            )}
          </div>
        )}

        {/* Double-Tap Gesture Ripples */}
        {osd?.type === 'double_tap_left' && (
          <div className="absolute top-0 bottom-0 left-0 w-1/3 flex items-center justify-center pointer-events-none z-30">
            <div className="flex flex-col items-center gap-1.5 px-5 py-3.5 rounded-2xl bg-surface-elevated/80 backdrop-blur-md border border-border text-foreground shadow-xl">
              <RotateCcw size={28} className="text-primary" />
              <span className="text-xs font-mono font-bold">-10s</span>
            </div>
          </div>
        )}

        {osd?.type === 'double_tap_right' && (
          <div className="absolute top-0 bottom-0 right-0 w-1/3 flex items-center justify-center pointer-events-none z-30">
            <div className="flex flex-col items-center gap-1.5 px-5 py-3.5 rounded-2xl bg-surface-elevated/80 backdrop-blur-md border border-border text-foreground shadow-xl">
              <RotateCcw size={28} className="text-primary -scale-x-100" />
              <span className="text-xs font-mono font-bold">+10s</span>
            </div>
          </div>
        )}
      </div>

        {/* Docked Right Modal */}
        {isTrackModalOpen && modalDock === 'right' && (
          <AudioSubtitleModal
            isOpen={Boolean(isTrackModalOpen)}
            onClose={() => setModalOpen(false)}
            activeTab={activeTab}
            onTabChange={setActiveTab}
            tracks={tracks}
            audioDelay={audioDelay}
            subtitleDelay={subtitleDelay}
            onSelectAudioTrack={handleSelectAudioTrack}
            onSelectSubtitleTrack={handleSelectSubtitleTrack}
            onToggleSubtitlesVisible={handleToggleSubtitlesVisible}
            onLoadExternalSubtitle={handleLoadExternalSubtitle}
            onAudioDelayChange={handleAudioDelayChange}
            onSubtitleDelayChange={handleSubtitleDelayChange}
            onResetAudioDelay={async () => {
              setAudioDelay(0);
              if (window.nosvedAPI?.setAudioDelay) {
                await window.nosvedAPI.setAudioDelay(0).catch(console.error);
              }
            }}
            onResetSubtitleDelay={async () => {
              setSubtitleDelay(0);
              if (window.nosvedAPI?.setSubtitleDelay) {
                await window.nosvedAPI.setSubtitleDelay(0).catch(console.error);
              }
            }}
            settings={settings}
            onUpdateSetting={onUpdateSetting}
            dockPosition="right"
            onToggleDock={handleToggleDock}
            isFullscreen={isFullscreen}
          />
        )}
      </div>

      {/* Frame Capture Modal / Overlay: completely separate component, only enabled when we want to */}
      <FrameCaptureModal
        isOpen={isFrameCaptureOpen}
        onClose={() => setIsFrameCaptureOpen(false)}
        playbackStatus={playbackStatus}
        onFrameStep={onFrameStep}
        onFrameBackStep={onFrameBackStep}
        onCaptureFrame={onCaptureFrame}
        onCommitSeek={onCommitSeek}
        isFullscreen={isFullscreen}
      />

      {/* Fullscreen Floating Island when in fullscreen: on Electron Desktop with native libmpv HWND,
          the dedicated NativeOverlayWindow renders the island above the video HWND.
          The in-DOM island is only rendered as a fallback when running in a standard browser. */}
      {!isFrameCaptureOpen && isFullscreen && !window.nosvedAPI && (
        <FullscreenFloatingIsland
          playbackStatus={playbackStatus}
          activePlaylist={activePlaylist}
          currentPos={currentPos}
          currentDuration={currentDuration}
          currentSpeed={currentSpeed}
          showOverlay={showOverlay}
          selectedAudioTrack={selectedAudioTrack}
          selectedSubTrack={selectedSubTrack}
          onTogglePlayPause={onTogglePlayPause}
          onCommitSeek={onCommitSeek}
          onPlayNextPlaylistItem={onPlayNextPlaylistItem}
          onPlayPrevPlaylistItem={onPlayPrevPlaylistItem}
          onCycleSpeed={handleCycleSpeed}
          onOpenTracksModal={(tab) => {
            fetchTracks();
            setActiveTab(tab);
            setModalOpen(true);
          }}
          onTriggerFullscreenToggle={onTriggerFullscreenToggle}
          onToggleLoop={handleToggleLoop}
          isLooping={isLooping}
          onVolumeChange={onVolumeChange}
          onToggleMute={onToggleMute}
          onOpenFile={onOpenFile}
          onCaptureFrame={handleToggleFrameCapture}
          onControlsMouseEnter={onControlsMouseEnter}
          onControlsMouseLeave={onControlsMouseLeave}
          onControlsFocus={onControlsFocus}
          onControlsBlur={onControlsBlur}
          isMoreMenuOpen={isIslandMoreOpen}
          onToggleMoreMenu={() => setIsIslandMoreOpen((prev) => !prev)}
        />
      )}

      {/* Standard 2-Tier Bottom Control Deck when in windowed mode (hidden while Frame Capture is open) */}
      {!isFrameCaptureOpen && !isFullscreen && (
        <div
          className={`w-full bg-surface/90 backdrop-blur-xl border border-border rounded-2xl ${
            isCompactPlayer ? 'p-3' : 'p-4'
          } shadow-xl shrink-0 z-30 transition-all text-foreground`}
          onClick={(e) => e.stopPropagation()}
          onDoubleClick={(e) => e.stopPropagation()}
          onTouchEnd={(e) => e.stopPropagation()}
          onMouseEnter={onControlsMouseEnter}
          onMouseLeave={onControlsMouseLeave}
          onFocus={onControlsFocus}
          onBlur={onControlsBlur}
        >
          {isCompactPlayer ? (
            /* COMPACT TIER (< 520px): Full-width scrubber + essential row + inline expandable secondary strip */
            <div className="flex flex-col gap-2.5 w-full">
              <div className="flex items-center gap-2.5 w-full">
                <span className="font-mono text-[11px] text-foreground shrink-0">
                  {formatTime(currentPos)}
                </span>
                <div className="flex-1 min-w-0">
                  <M3GappedScrubber
                    currentPosition={currentPos}
                    duration={currentDuration}
                    isThick={false}
                    onSeek={(targetSec) => onCommitSeek(targetSec)}
                    disabled={!playbackStatus.currentFile || !Number.isFinite(currentDuration) || currentDuration <= 0}
                  />
                </div>
                {Number.isFinite(currentDuration) && currentDuration > 0 ? (
                  <span className="font-mono text-[11px] text-muted-foreground shrink-0">
                    {formatTime(currentDuration)}
                  </span>
                ) : (
                  <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-full bg-red-500/20 text-red-400 border border-red-500/30 font-mono text-[10px] font-bold shrink-0">
                    <span className="w-1.5 h-1.5 rounded-full bg-red-500 animate-pulse" />
                    LIVE
                  </span>
                )}
              </div>

              <div className="flex items-center justify-between gap-2 w-full">
                <button
                  type="button"
                  onClick={onToggleMute}
                  className="p-2 rounded-full bg-surface-muted hover:bg-surface-elevated text-foreground border border-border transition cursor-pointer"
                  title={playbackStatus.muted || playbackStatus.volume === 0 ? 'Unmute (M)' : 'Mute (M)'}
                  aria-label="Toggle Mute"
                >
                  {playbackStatus.muted || playbackStatus.volume === 0 ? <VolumeX size={16} /> : <Volume2 size={16} />}
                </button>

                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      activePlaylist && activePlaylist.currentIndex > 0
                        ? onPlayPrevPlaylistItem()
                        : onCommitSeek(Math.max(0, (playbackStatus.position ?? 0) - 10))
                    }
                    className="p-2 rounded-full bg-surface-muted hover:bg-surface-elevated text-foreground border border-border transition cursor-pointer"
                    title={activePlaylist ? 'Previous Video (P)' : 'Rewind 10s (J)'}
                  >
                    <SkipBack size={16} />
                  </button>

                  <button
                    type="button"
                    onClick={onTogglePlayPause}
                    disabled={!playbackStatus.currentFile || playbackStatus.mediaState === 'loading'}
                    className={`w-10 h-10 bg-primary hover:brightness-105 active:scale-90 text-primary-foreground flex items-center justify-center transition-all duration-200 shadow-md cursor-pointer border-none ${
                      playbackStatus.paused ? 'rounded-full' : 'rounded-2xl'
                    }`}
                    title={playbackStatus.paused ? 'Play (Space)' : 'Pause (Space)'}
                  >
                    {playbackStatus.mediaState === 'ended' ? (
                      <RotateCcw size={17} />
                    ) : playbackStatus.paused ? (
                      <Play size={17} className="ml-0.5" />
                    ) : (
                      <Pause size={17} />
                    )}
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      if (activePlaylist && activePlaylist.currentIndex < activePlaylist.items.length - 1) {
                        onPlayNextPlaylistItem();
                      } else {
                        const max = currentDuration || (playbackStatus.position ?? 0) + 10;
                        onCommitSeek(Math.min(max, (playbackStatus.position ?? 0) + 10));
                      }
                    }}
                    className="p-2 rounded-full bg-surface-muted hover:bg-surface-elevated text-foreground border border-border transition cursor-pointer"
                    title={activePlaylist ? 'Next Video (N)' : 'Forward 10s (L)'}
                  >
                    <SkipForward size={16} />
                  </button>
                </div>

                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => setIsCompactMoreOpen((prev) => !prev)}
                    className={`p-2 rounded-full border transition cursor-pointer ${
                      isCompactMoreOpen
                        ? 'bg-primary-container text-primary border-primary/40'
                        : 'bg-surface-muted hover:bg-surface-elevated text-foreground border-border'
                    }`}
                    title="More Controls"
                    aria-expanded={isCompactMoreOpen}
                    aria-label="More Controls"
                  >
                    <MoreHorizontal size={16} />
                  </button>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onTriggerFullscreenToggle();
                    }}
                    className="p-2 rounded-full bg-surface-muted hover:bg-surface-elevated text-foreground border border-border transition cursor-pointer"
                    title="Enter Fullscreen (F)"
                    aria-label="Fullscreen"
                  >
                    <Maximize2 size={16} />
                  </button>
                </div>
              </div>

              {/* Inline Expandable Secondary Strip (unoccluded by Win32 video HWND) */}
              {isCompactMoreOpen && (
                <div className="pt-2 border-t border-border/60 flex flex-col gap-2">
                  <div className="flex items-center gap-2">
                    <Volume2 size={14} className="text-muted-foreground shrink-0" />
                    <input
                      type="range"
                      min={0}
                      max={100}
                      step={1}
                      value={playbackStatus.muted ? 0 : playbackStatus.volume}
                      onChange={onVolumeChange}
                      className="flex-1 h-1.5 rounded-lg appearance-none bg-surface-muted accent-primary cursor-pointer"
                    />
                    <span className="font-mono text-[11px] text-muted-foreground w-8 text-right">
                      {playbackStatus.muted ? '0%' : `${Math.round(playbackStatus.volume)}%`}
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-1.5 flex-wrap">
                    <button
                      type="button"
                      onClick={handleCycleSpeed}
                      className="px-2.5 py-1 rounded-lg bg-surface-muted hover:bg-surface-elevated border border-border text-[11px] font-mono font-semibold cursor-pointer"
                    >
                      {currentSpeed.toFixed(currentSpeed % 1 === 0 ? 1 : 2)}x
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        fetchTracks();
                        setActiveTab('audio');
                        setModalOpen(true);
                      }}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-surface-muted hover:bg-surface-elevated border border-border text-[11px] font-semibold cursor-pointer"
                    >
                      <Headphones size={12} />
                      <span>Audio</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        fetchTracks();
                        setActiveTab('subtitles');
                        setModalOpen(true);
                      }}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-surface-muted hover:bg-surface-elevated border border-border text-[11px] font-semibold cursor-pointer"
                    >
                      <Subtitles size={12} />
                      <span>Subs</span>
                    </button>
                    <button
                      type="button"
                      onClick={handleToggleFrameCapture}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-surface-muted hover:bg-surface-elevated border border-border text-[11px] font-semibold cursor-pointer"
                    >
                      <Camera size={12} />
                      <span>Capture</span>
                    </button>
                    {onOpenMediaInfo && (
                      <button
                        type="button"
                        onClick={onOpenMediaInfo}
                        className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-surface-muted hover:bg-surface-elevated border border-border text-[11px] font-semibold cursor-pointer"
                      >
                        <Info size={12} />
                        <span>Info</span>
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={onOpenFile}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-surface-muted hover:bg-surface-elevated border border-border text-[11px] font-semibold cursor-pointer"
                    >
                      <FolderOpen size={12} />
                      <span>Open</span>
                    </button>
                  </div>
                </div>
              )}
            </div>
          ) : (
          /* MEDIUM (520-839px) & WIDE (>= 840px) TIERS */
          <div className="flex flex-col gap-3 w-full">
            {/* Tier 1: Balanced Timestamps + M3 Expressive Gapped Scrubber */}
            <div className="flex items-center gap-3 w-full">
              {/* Left Timestamp Pill */}
              {Number.isFinite(currentDuration) && currentDuration > 0 ? (
                <span className="font-mono text-xs text-foreground bg-surface-muted px-3 py-1 rounded-full border border-border shrink-0">
                  {formatTime(currentPos)} / {formatTime(currentDuration)}
                </span>
              ) : (
                <span className="inline-flex items-center gap-1.5 font-mono text-xs text-foreground bg-surface-muted px-3 py-1 rounded-full border border-border shrink-0">
                  <span className="inline-flex items-center gap-1 text-[10px] font-bold text-red-400">
                    <span className="w-1.5 h-1.5 rounded-full bg-red-500 animate-pulse" />
                    LIVE
                  </span>
                  <span className="opacity-40">|</span>
                  <span>{formatTime(currentPos)}</span>
                </span>
              )}

              {/* M3 Expressive Gapped Scrubber */}
              <div className="flex-1 min-w-[120px]">
                <M3GappedScrubber
                  currentPosition={currentPos}
                  duration={currentDuration}
                  isThick={false}
                  onSeek={(targetSec) => {
                    onCommitSeek(targetSec);
                  }}
                  disabled={!playbackStatus.currentFile || !Number.isFinite(currentDuration) || currentDuration <= 0}
                />
              </div>

              {/* Right Timestamp & Speed Pill Group */}
              <div className="flex items-center gap-2 shrink-0">
                {!isMediumPlayer && (
                  <span className="font-mono text-xs text-foreground bg-surface-muted px-3 py-1 rounded-full border border-border">
                    {Number.isFinite(currentDuration) && currentDuration > 0
                      ? `-${formatTime(remainingSec)}`
                      : 'STREAM'}
                  </span>
                )}
                <button
                  type="button"
                  onClick={handleCycleSpeed}
                  className="font-mono text-xs text-foreground bg-surface-muted hover:bg-surface-elevated px-2.5 py-1 rounded-full border border-border transition cursor-pointer"
                  title="Click to cycle speed (0.5x, 1.0x, 1.25x, 1.5x, 2.0x)"
                >
                  {currentSpeed.toFixed(currentSpeed % 1 === 0 ? 1 : 2)}x
                </button>
              </div>
            </div>

            {/* Tier 2: 3-Zone Expressive Capsule Controls */}
            <div className="flex items-center justify-between gap-2.5 w-full">
              {/* Left Zone: Utility Capsule */}
              <div className="bg-surface-elevated border border-border rounded-full p-1 px-1.5 flex items-center gap-1 shrink-0 shadow-sm">
                <button
                  type="button"
                  onClick={onOpenFile}
                  className="p-2 rounded-full hover:bg-surface-muted text-foreground transition cursor-pointer"
                  title="Open Video File (O)"
                >
                  <FolderOpen size={16} />
                </button>

                <button
                  type="button"
                  onClick={handleToggleFrameCapture}
                  className={`${
                    isMediumPlayer ? 'p-2' : 'px-3 py-1.5 gap-1.5'
                  } rounded-full hover:bg-surface-muted text-foreground hover:text-primary flex items-center text-xs font-semibold cursor-pointer transition`}
                  title="Frame Capture & Surfer Mode (Ctrl+Shift+F)"
                >
                  <Camera size={15} className="text-primary" />
                  {!isMediumPlayer && <span>Frame Capture</span>}
                  {!isMediumPlayer && (
                    <kbd className="text-[10px] font-mono bg-surface-muted px-1.5 py-0.5 rounded text-muted-foreground border border-border">
                      Ctrl+Shift+F
                    </kbd>
                  )}
                </button>

                {activePlaylist && (
                  <div className="flex items-center gap-1 pl-1.5 border-l border-border">
                    <button
                      type="button"
                      className="p-1.5 rounded-full hover:bg-surface-muted text-foreground disabled:opacity-30 disabled:cursor-not-allowed cursor-pointer"
                      onClick={onPlayPrevPlaylistItem}
                      disabled={activePlaylist.currentIndex <= 0}
                      title="Previous in Playlist (P)"
                    >
                      <SkipBack size={14} />
                    </button>
                    <span className="font-mono text-xs text-foreground px-1">
                      {activePlaylist.currentIndex + 1}/{activePlaylist.items.length}
                    </span>
                    <button
                      type="button"
                      className="p-1.5 rounded-full hover:bg-surface-muted text-foreground disabled:opacity-30 disabled:cursor-not-allowed cursor-pointer"
                      onClick={onPlayNextPlaylistItem}
                      disabled={activePlaylist.currentIndex >= activePlaylist.items.length - 1}
                      title="Next in Playlist (N)"
                    >
                      <SkipForward size={14} />
                    </button>
                  </div>
                )}
              </div>

              {/* Center Zone: Transport Dock */}
              <div className={`bg-surface-elevated border border-border rounded-full ${isMediumPlayer ? 'px-2.5 gap-1.5' : 'px-4 gap-3'} py-1.5 flex items-center shadow-lg shrink-0`}>
                {!isMediumPlayer && (
                  <button
                    type="button"
                    onClick={() => onCommitSeek(Math.max(0, (playbackStatus.position ?? 0) - 30))}
                    className="p-2 rounded-full hover:bg-surface-muted text-foreground transition cursor-pointer"
                    title="Rewind 30s"
                  >
                    <SkipBack size={16} />
                  </button>
                )}

                <button
                  type="button"
                  onClick={() => onCommitSeek(Math.max(0, (playbackStatus.position ?? 0) - 10))}
                  className="px-2.5 py-1.5 rounded-full bg-surface-muted hover:bg-surface text-foreground text-xs font-mono font-semibold transition cursor-pointer flex items-center gap-1"
                  title="Rewind 10s (J)"
                >
                  <RotateCcw size={13} />
                  <span>10s</span>
                </button>

                {/* Hero Morphing Play/Pause Button */}
                <button
                  type="button"
                  onClick={onTogglePlayPause}
                  disabled={!playbackStatus.currentFile || playbackStatus.mediaState === 'loading'}
                  className={`w-11 h-11 bg-primary hover:brightness-105 active:scale-90 text-primary-foreground flex items-center justify-center transition-all duration-200 shadow-md cursor-pointer border-none ${
                    playbackStatus.paused ? 'rounded-full' : 'rounded-2xl'
                  }`}
                  title={playbackStatus.paused ? 'Play (Space)' : 'Pause (Space)'}
                >
                  {playbackStatus.mediaState === 'ended' ? (
                    <RotateCcw size={18} />
                  ) : playbackStatus.paused ? (
                    <Play size={18} className="ml-0.5" />
                  ) : (
                    <Pause size={18} />
                  )}
                </button>

                <button
                  type="button"
                  onClick={() => {
                    const max = currentDuration || (playbackStatus.position ?? 0) + 10;
                    onCommitSeek(Math.min(max, (playbackStatus.position ?? 0) + 10));
                  }}
                  className="px-2.5 py-1.5 rounded-full bg-surface-muted hover:bg-surface text-foreground text-xs font-mono font-semibold transition cursor-pointer flex items-center gap-1"
                  title="Forward 10s (L)"
                >
                  <RotateCcw size={13} className="-scale-x-100" />
                  <span>10s</span>
                </button>

                {!isMediumPlayer && (
                  <button
                    type="button"
                    onClick={() => {
                      const max = currentDuration || (playbackStatus.position ?? 0) + 30;
                      onCommitSeek(Math.min(max, (playbackStatus.position ?? 0) + 30));
                    }}
                    className="p-2 rounded-full hover:bg-surface-muted text-foreground transition cursor-pointer"
                    title="Forward 30s"
                  >
                    <SkipForward size={16} />
                  </button>
                )}
              </div>

              {/* Right Zone: Audio, Subtitles, Volume, Fullscreen Capsule */}
              <div className={`bg-surface-elevated border border-border rounded-full ${isMediumPlayer ? 'px-2.5 gap-1.5' : 'px-3.5 gap-3'} py-1.5 flex items-center shrink-0 shadow-sm`}>
                {/* Volume Slider */}
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={onToggleMute}
                    className="p-1 rounded-full hover:bg-surface-muted text-foreground transition cursor-pointer"
                    title={playbackStatus.muted || playbackStatus.volume === 0 ? 'Unmute (M)' : 'Mute (M)'}
                  >
                    {playbackStatus.muted || playbackStatus.volume === 0 ? <VolumeX size={15} /> : <Volume2 size={15} />}
                  </button>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    step={1}
                    value={playbackStatus.muted ? 0 : playbackStatus.volume}
                    onChange={onVolumeChange}
                    className={`${isMediumPlayer ? 'w-12' : 'w-16'} h-1.5 rounded-lg appearance-none bg-surface-muted accent-primary cursor-pointer`}
                    title={`Volume: ${playbackStatus.muted ? 0 : Math.round(playbackStatus.volume)}%`}
                  />
                  {!isMediumPlayer && (
                    <span className="font-mono text-[11px] text-foreground w-7 text-right select-none">
                      {playbackStatus.muted ? '0%' : `${Math.round(playbackStatus.volume)}%`}
                    </span>
                  )}
                </div>

                {/* Audio Selector */}
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    fetchTracks();
                    setActiveTab('audio');
                    setModalOpen(true);
                  }}
                  className={`px-2 py-1 rounded-full text-xs font-semibold flex items-center gap-1 transition cursor-pointer border ${
                    tracks && tracks.audioTracks.length > 1
                      ? 'bg-primary-container text-on-primary-container border-primary/30'
                      : 'bg-surface-muted hover:bg-surface text-foreground border-border'
                  }`}
                  title="Audio Tracks (A)"
                >
                  <Headphones size={13} />
                  {!isMediumPlayer && (
                    <span className="uppercase text-[10px] font-mono">
                      {selectedAudioTrack?.lang || 'AUD'}
                    </span>
                  )}
                </button>

                {/* Subtitle Selector */}
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    fetchTracks();
                    setActiveTab('subtitles');
                    setModalOpen(true);
                  }}
                  className={`px-2 py-1 rounded-full text-xs font-semibold flex items-center gap-1 transition cursor-pointer border ${
                    selectedSubTrack
                      ? 'bg-primary-container text-on-primary-container border-primary/30'
                      : 'bg-surface-muted hover:bg-surface text-foreground border-border'
                  }`}
                  title="Subtitle Tracks (S)"
                >
                  <Subtitles size={13} />
                  {!isMediumPlayer && (
                    <span className="uppercase text-[10px] font-mono">
                      {selectedSubTrack?.lang || 'SUB'}
                    </span>
                  )}
                </button>

                {onOpenMediaInfo && (
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onOpenMediaInfo();
                    }}
                    className="p-1.5 rounded-full text-xs font-semibold flex items-center justify-center transition cursor-pointer border bg-surface-muted hover:bg-surface text-foreground border-border"
                    title="Media Info / Properties (Ctrl+I)"
                    aria-label="Media Info"
                  >
                    <Info size={14} />
                  </button>
                )}

                {/* Fullscreen Toggle */}
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onTriggerFullscreenToggle();
                  }}
                  className="p-1.5 rounded-full hover:bg-surface-muted text-foreground transition cursor-pointer"
                  title={isFullscreen ? 'Exit Fullscreen (F or Esc)' : 'Enter Fullscreen (F)'}
                >
                  {isFullscreen ? <Minimize2 size={15} /> : <Maximize2 size={15} />}
                </button>
              </div>
            </div>
          </div>
          )}
        </div>
      )}
    </div>
  );
};

export default PlayerView;
