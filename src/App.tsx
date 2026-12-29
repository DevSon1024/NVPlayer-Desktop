import React, { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { ArrowLeft, Search, Globe, Home, Library, ListMusic, History, Settings } from 'lucide-react';
import { NosvedLogo } from './components/NosvedLogo';
import { useResponsiveLayout } from './hooks/useResponsiveLayout';
import { desktopAPI } from './services/desktop-api';
import { TauriVideoSurfacePoc } from './components/TauriVideoSurfacePoc';
import { isTauriRuntime } from './utils/tauriDiagnostics';
import { Navbar, TabType } from './components/Navbar';
import { ContextMenu } from './components/ContextMenu';
import { PlayerView } from './components/PlayerView';
import { HomeView } from './components/HomeView';
import { FloatingIsland } from './components/FloatingIsland';
import { LibraryView } from './components/LibraryView';
import { PlaylistsView } from './components/PlaylistsView';
import { RecentView } from './components/RecentView';
import { SettingsView, SettingsSection } from './components/SettingsView';
import {
  NewPlaylistModal,
  RenamePlaylistModal,
  DeletePlaylistModal,
  AddToPlaylistModal,
  AddFromLibraryModal,
} from './components/modals/PlaylistModals';
import { OpenUrlModal, detectStreamProtocol } from './components/modals/OpenUrlModal';
import { MediaInfoModal } from './components/modals/MediaInfoModal';
import { GlobalSearchOverlay } from './components/modals/GlobalSearchOverlay';
import { ShortcutsCheatsheetModal } from './components/modals/ShortcutsCheatsheetModal';
import type { MediaItem, NetworkStreamOptions, RecentStreamEntry } from './services/desktop-types';
import {
  formatShortcutForDisplay,
  isEditableTarget,
  matchesShortcut,
  resolveShortcuts,
} from './utils/shortcuts';

import { useAppSettings } from './hooks/useAppSettings';
import { useMediaLibrary } from './hooks/useMediaLibrary';
import { usePlayerState } from './hooks/usePlayerState';
import { useFullscreen } from './hooks/useFullscreen';
import { usePlaylists } from './hooks/usePlaylists';
import { useContextMenu } from './hooks/useContextMenu';

const MainApp: React.FC = () => {
  const [activeTab, setActiveTab] = useState<TabType>('home');
  const [previousTab, setPreviousTab] = useState<TabType>('home');
  const [isDrawerOpen, setIsDrawerOpen] = useState(false);
  const { layoutMode, isCompact, isShortViewport } = useResponsiveLayout();

  useEffect(() => {
    if (layoutMode !== 'medium' && isDrawerOpen) {
      setIsDrawerOpen(false);
    }
  }, [layoutMode, isDrawerOpen]);

  const handleNavigateTab = (tab: TabType) => {
    if (activeTab !== 'player') {
      setPreviousTab(activeTab);
    }
    setActiveTab(tab);
  };

  const {
    nativePoc,
    settings,
    systemAccentColor,
    isIsolated,
    tauriDiagnostics,
    tauriPing,
    handleTauriPingTest,
    handleUpdateSetting,
    handleUpdateSettingsBatch,
    handleResetSettings,
    handleClearThumbnailCache,
    handleExportSettings,
    handleImportSettings,
  } = useAppSettings();

  const {
    libraryItems,
    recentItems,
    handleRefreshAll,
    handleImportFiles,
    handleRemoveMedia,
  } = useMediaLibrary(activeTab);

  const {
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
  } = usePlayerState({
    resumePlaybackPrompt: settings.resumePlaybackPrompt,
    onNavigateToPlayer: () => {
      setPreviousTab((prev) => (prev === 'player' ? 'home' : prev));
      setActiveTab('player');
    },
  });

  useEffect(() => {
    desktopAPI
      .takePendingOpenFile?.()
      .then((filePath) => {
        if (filePath) {
          openMediaWithResumeCheck(filePath);
        }
      })
      .catch(() => {});
  }, [openMediaWithResumeCheck]);

  const [modalDock, setModalDock] = useState<'right' | 'left'>('right');
  const [isOpenUrlModalOpen, setIsOpenUrlModalOpen] = useState(false);
  const [isMediaInfoModalOpen, setIsMediaInfoModalOpen] = useState(false);
  const [isGlobalSearchOpen, setIsGlobalSearchOpen] = useState(false);
  const [isShortcutsModalOpen, setIsShortcutsModalOpen] = useState(false);
  const [isRecordingShortcut, setIsRecordingShortcut] = useState(false);
  const [settingsInitialSection, setSettingsInitialSection] = useState<SettingsSection | undefined>(undefined);
  const [libraryFolderFilter, setLibraryFolderFilter] = useState<string | null>(null);
  const [selectedMediaItem, setSelectedMediaItem] = useState<MediaItem | null>(null);
  const [mediaInfoTarget, setMediaInfoTarget] = useState<MediaItem | null>(null);

  useEffect(() => {
    setSelectedMediaItem(null);
  }, [activeTab]);
  const [recentStreams, setRecentStreams] = useState<RecentStreamEntry[]>(() => {
    try {
      const saved = localStorage.getItem('nosved_recent_streams');
      return saved ? (JSON.parse(saved) as RecentStreamEntry[]) : [];
    } catch {
      return [];
    }
  });

  useEffect(() => {
    desktopAPI
      .getSettings()
      .then((raw) => {
        if (raw?.recentStreams) {
          const parsed = JSON.parse(raw.recentStreams) as RecentStreamEntry[];
          if (Array.isArray(parsed)) {
            setRecentStreams(parsed.slice(0, 15));
          }
        }
      })
      .catch(() => {});
  }, []);

  const persistRecentStreams = useCallback((next: RecentStreamEntry[]) => {
    const trimmed = next.slice(0, 15);
    setRecentStreams(trimmed);
    try {
      localStorage.setItem('nosved_recent_streams', JSON.stringify(trimmed));
    } catch {}
    desktopAPI.setSetting('recentStreams', JSON.stringify(trimmed)).catch(() => {});
  }, []);

  const handlePlayNetworkStream = useCallback(
    async (url: string, options?: NetworkStreamOptions) => {
      await openNetworkStream(url, options);
      const proto = detectStreamProtocol(url);
      const entry: RecentStreamEntry = {
        url,
        title: options?.title || undefined,
        protocol: proto.badge,
        lastPlayed: Date.now(),
      };
      persistRecentStreams([entry, ...recentStreams.filter((r) => r.url !== url)]);
    },
    [openNetworkStream, persistRecentStreams, recentStreams]
  );

  const {
    isAppFullscreen,
    isPlayerFullscreen,
    setIsPlayerFullscreen,
    showOverlay,
    videoViewportRef,
    resetInactivityTimer,
    triggerPlayerFullscreenToggle,
    handleExitPlayerFullscreen,
    handleToggleAppFullscreen,
    handleVideoTapOrClick,
    handleControlsMouseEnter,
    handleControlsMouseLeave,
    handleControlsFocus,
    handleControlsBlur,
  } = useFullscreen({
    activeTab,
    setActiveTab,
    playbackStatus,
    isScrubbing,
    isTrackModalOpen,
    isExternalModalOpen:
      isOpenUrlModalOpen || isMediaInfoModalOpen || isGlobalSearchOpen || isShortcutsModalOpen,
    modalDock,
    resumePrompt,
    hideControlsTimeoutMs: settings.hideControlsTimeoutMs,
  });

  const {
    playlists,
    selectedPlaylistId,
    setSelectedPlaylistId,
    selectedPlaylistDetails,
    activePlaylist,
    isNewPlaylistModalOpen,
    setIsNewPlaylistModalOpen,
    newPlaylistName,
    setNewPlaylistName,
    playlistToRename,
    setPlaylistToRename,
    renamePlaylistName,
    setRenamePlaylistName,
    playlistToDelete,
    setPlaylistToDelete,
    mediaForPlaylistAdd,
    setMediaForPlaylistAdd,
    targetPlaylistIdForAdd,
    setTargetPlaylistIdForAdd,
    isAddFromLibraryOpen,
    setIsAddFromLibraryOpen,
    selectedLibraryIds,
    setSelectedLibraryIds,
    handleCreatePlaylist,
    handleRenamePlaylist,
    handleDeletePlaylist,
    handleAddMediaToPlaylist,
    handleAddFromLibrary,
    handlePickFilesForPlaylist,
    handleAddFilesToPlaylist,
    handleRemovePlaylistItem,
    handleReorderItem,
    handlePlayPlaylistItem,
    handlePlayNextPlaylistItem,
    handlePlayPrevPlaylistItem,
  } = usePlaylists({
    activeTab,
    playbackStatus,
    onPlayFile: async (filePath) => {
      await openMediaWithResumeCheck(filePath);
    },
  });

  const lastHardwareKeyRef = useRef<{ action: string; time: number }>({ action: '', time: 0 });

  const handleHardwareMediaAction = useCallback(
    (action: string) => {
      const now = Date.now();
      if (
        lastHardwareKeyRef.current.action === action &&
        now - lastHardwareKeyRef.current.time < 120
      ) {
        return;
      }
      lastHardwareKeyRef.current = { action, time: now };

      if (!playbackStatus.currentFile || playbackStatus.mediaState === 'idle') {
        return;
      }

      if (action === 'play-pause') {
        handleTogglePlayPause();
      } else if (action === 'play') {
        desktopAPI.play().then(setPlaybackStatus).catch(console.error);
      } else if (action === 'pause') {
        desktopAPI.pause().then(setPlaybackStatus).catch(console.error);
      } else if (action === 'next') {
        if (activePlaylist) {
          handlePlayNextPlaylistItem();
        } else if (playbackStatus.position !== null) {
          const step = settings.seekStepSeconds || 10;
          const max = playbackStatus.duration ?? playbackStatus.position + step;
          desktopAPI.seek(Math.min(max, playbackStatus.position + step)).then(setPlaybackStatus).catch(console.error);
        }
      } else if (action === 'previous') {
        if (activePlaylist) {
          handlePlayPrevPlaylistItem();
        } else if (playbackStatus.position !== null) {
          const step = settings.seekStepSeconds || 10;
          desktopAPI.seek(Math.max(0, playbackStatus.position - step)).then(setPlaybackStatus).catch(console.error);
        }
      } else if (action === 'stop') {
        desktopAPI.pause().then(setPlaybackStatus).catch(console.error);
        desktopAPI.seek(0).then(setPlaybackStatus).catch(console.error);
      }
    },
    [
      playbackStatus.currentFile,
      playbackStatus.mediaState,
      playbackStatus.position,
      playbackStatus.duration,
      activePlaylist,
      settings.seekStepSeconds,
      handleTogglePlayPause,
      handlePlayNextPlaylistItem,
      handlePlayPrevPlaylistItem,
      setPlaybackStatus,
    ]
  );

  // Foreground Win32 Hardware Media Key & Precision Touchpad Gesture Listener
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlistenFn: (() => void) | null = null;
    let disposed = false;

    listen<string>('media:hardware-key', (event) => {
      handleHardwareMediaAction(event.payload);
    })
      .then((unlisten) => {
        if (disposed) {
          unlisten();
        } else {
          unlistenFn = unlisten;
        }
      })
      .catch(console.error);

    return () => {
      disposed = true;
      unlistenFn?.();
    };
  }, [handleHardwareMediaAction]);

  // Browser / WebView2 MediaSession integration for Windows SMTC & media keys
  useEffect(() => {
    if (typeof navigator === 'undefined' || !('mediaSession' in navigator)) return;
    const ms = navigator.mediaSession;
    if (!playbackStatus.currentFile || playbackStatus.mediaState === 'idle') {
      ms.playbackState = 'none';
      return;
    }

    const fileName =
      playbackStatus.currentFile.split(/[/\\]/).pop() || playbackStatus.currentFile;
    if (typeof MediaMetadata !== 'undefined') {
      ms.metadata = new MediaMetadata({
        title: fileName.replace(/\.[^/.]+$/, '').replace(/[._]/g, ' '),
        artist: 'Nosved Player Desktop',
      });
    }
    ms.playbackState = playbackStatus.paused ? 'paused' : 'playing';

    const handlers: Array<[MediaSessionAction, MediaSessionActionHandler]> = [
      ['play', () => handleHardwareMediaAction('play')],
      ['pause', () => handleHardwareMediaAction('pause')],
      ['nexttrack', () => handleHardwareMediaAction('next')],
      ['previoustrack', () => handleHardwareMediaAction('previous')],
      ['stop', () => handleHardwareMediaAction('stop')],
      [
        'seekbackward',
        () => {
          if (playbackStatus.position !== null) {
            const step = settings.seekStepSeconds || 10;
            desktopAPI.seek(Math.max(0, playbackStatus.position - step)).then(setPlaybackStatus).catch(console.error);
          }
        },
      ],
      [
        'seekforward',
        () => {
          if (playbackStatus.position !== null) {
            const step = settings.seekStepSeconds || 10;
            const max = playbackStatus.duration ?? playbackStatus.position + step;
            desktopAPI.seek(Math.min(max, playbackStatus.position + step)).then(setPlaybackStatus).catch(console.error);
          }
        },
      ],
    ];

    for (const [act, fn] of handlers) {
      try {
        ms.setActionHandler(act, fn);
      } catch {
        // Ignore unsupported MediaSession actions
      }
    }
  }, [
    playbackStatus.currentFile,
    playbackStatus.mediaState,
    playbackStatus.paused,
    playbackStatus.position,
    playbackStatus.duration,
    settings.seekStepSeconds,
    handleHardwareMediaAction,
    setPlaybackStatus,
  ]);

  // Auto-redirect to Home if user lands on Player tab without active media
  useEffect(() => {
    if (activeTab === 'player' && (!playbackStatus.currentFile || playbackStatus.mediaState === 'idle')) {
      setActiveTab('home');
    }
  }, [activeTab, playbackStatus.currentFile, playbackStatus.mediaState]);

  // Global Keyboard Navigation
  useEffect(() => {
    const shortcuts = resolveShortcuts(settings.shortcuts);

    const handleKeyDown = (e: KeyboardEvent) => {
      if (isRecordingShortcut) {
        return;
      }

      if (matchesShortcut(e, shortcuts.globalSearch)) {
        e.preventDefault();
        e.stopPropagation();
        if (isPlayerFullscreen) {
          handleExitPlayerFullscreen();
        }
        setIsGlobalSearchOpen(true);
        return;
      }

      if (isGlobalSearchOpen || isShortcutsModalOpen) {
        return;
      }

      if (isEditableTarget(e.target)) {
        return;
      }

      resetInactivityTimer();

      if (e.key === 'F5') {
        e.preventDefault();
        return;
      }

      if (e.key === 'MediaPlayPause' || e.code === 'MediaPlayPause') {
        e.preventDefault();
        handleHardwareMediaAction('play-pause');
        return;
      } else if (e.key === 'MediaPlay') {
        e.preventDefault();
        handleHardwareMediaAction('play');
        return;
      } else if (e.key === 'MediaPause') {
        e.preventDefault();
        handleHardwareMediaAction('pause');
        return;
      } else if (e.key === 'MediaTrackNext' || e.code === 'MediaTrackNext') {
        e.preventDefault();
        handleHardwareMediaAction('next');
        return;
      } else if (e.key === 'MediaTrackPrevious' || e.code === 'MediaTrackPrevious') {
        e.preventDefault();
        handleHardwareMediaAction('previous');
        return;
      } else if (e.key === 'MediaStop' || e.code === 'MediaStop') {
        e.preventDefault();
        handleHardwareMediaAction('stop');
        return;
      }

      if (
        matchesShortcut(e, shortcuts.shortcutsCheatsheet) ||
        matchesShortcut(e, 'Ctrl+/')
      ) {
        e.preventDefault();
        e.stopPropagation();
        if (isPlayerFullscreen) {
          handleExitPlayerFullscreen();
        }
        setIsShortcutsModalOpen(true);
        return;
      }

      if (matchesShortcut(e, shortcuts.openUrl)) {
        e.preventDefault();
        setIsOpenUrlModalOpen(true);
        return;
      }

      if (matchesShortcut(e, shortcuts.mediaInfoAlt)) {
        if (activeTab !== 'player' && selectedMediaItem) {
          e.preventDefault();
          e.stopPropagation();
          setMediaInfoTarget(selectedMediaItem);
          setIsMediaInfoModalOpen(true);
          return;
        }
        if (activeTab === 'player' || Boolean(playbackStatus.currentFile && playbackStatus.mediaState !== 'idle')) {
          e.preventDefault();
          e.stopPropagation();
          if (isPlayerFullscreen) {
            handleExitPlayerFullscreen();
          }
          setMediaInfoTarget(null);
          setIsMediaInfoModalOpen(true);
          return;
        }
      }

      if (matchesShortcut(e, shortcuts.mediaInfo)) {
        if (activeTab === 'player' || Boolean(playbackStatus.currentFile && playbackStatus.mediaState !== 'idle')) {
          e.preventDefault();
          if (isPlayerFullscreen) {
            handleExitPlayerFullscreen();
          }
          setMediaInfoTarget(null);
          setIsMediaInfoModalOpen(true);
          return;
        }
      }

      if (matchesShortcut(e, shortcuts.appFullscreen)) {
        e.preventDefault();
        if (activeTab === 'player' || isPlayerFullscreen) {
          triggerPlayerFullscreenToggle();
        } else {
          handleToggleAppFullscreen();
        }
      } else if (matchesShortcut(e, shortcuts.toggleSidebar)) {
        if (!isPlayerFullscreen && activeTab !== 'player') {
          e.preventDefault();
          e.stopPropagation();
          handleUpdateSetting('sidebarCollapsed', !settings.sidebarCollapsed);
        }
      } else if (matchesShortcut(e, shortcuts.playerFullscreen)) {
        if (activeTab !== 'player' && !isPlayerFullscreen && Boolean(playbackStatus.currentFile && playbackStatus.mediaState !== 'idle')) {
          e.preventDefault();
          triggerPlayerFullscreenToggle();
        }
      } else if (matchesShortcut(e, shortcuts.navigateBack)) {
        if (activeTab === 'player') {
          e.preventDefault();
          if (resumePrompt) {
            setResumePrompt(null);
          } else if (isPlayerFullscreen) {
            handleExitPlayerFullscreen();
          } else {
            setActiveTab(previousTab || 'home');
          }
        }
      } else if (e.key === 'Escape') {
        if (isDrawerOpen) {
          e.preventDefault();
          setIsDrawerOpen(false);
        } else if (resumePrompt) {
          e.preventDefault();
          setResumePrompt(null);
        } else if (isTrackModalOpen) {
          e.preventDefault();
          setIsTrackModalOpen(false);
        } else if (isPlayerFullscreen) {
          e.preventDefault();
          handleExitPlayerFullscreen();
        } else if (isAppFullscreen) {
          e.preventDefault();
          window.nosvedAPI?.setFullscreen?.(false);
        } else if (selectedMediaItem && activeTab !== 'player') {
          e.preventDefault();
          setSelectedMediaItem(null);
        }
      } else if (
        matchesShortcut(e, shortcuts.playPause) ||
        matchesShortcut(e, shortcuts.playPauseAlt)
      ) {
        if (activeTab !== 'player' && !isPlayerFullscreen && playbackStatus.currentFile) {
          e.preventDefault();
          handleTogglePlayPause();
        }
      } else if (matchesShortcut(e, shortcuts.seekBackwardLong)) {
        if (activeTab !== 'player' && !isPlayerFullscreen && playbackStatus.currentFile && playbackStatus.position !== null) {
          e.preventDefault();
          const step = settings.seekStepSeconds || 10;
          const newPos = Math.max(0, playbackStatus.position - step);
          window.nosvedAPI?.seek(newPos).then(setPlaybackStatus).catch(console.error);
        }
      } else if (matchesShortcut(e, shortcuts.seekForwardLong)) {
        if (activeTab !== 'player' && !isPlayerFullscreen && playbackStatus.currentFile && playbackStatus.position !== null) {
          e.preventDefault();
          const step = settings.seekStepSeconds || 10;
          const max = playbackStatus.duration ?? playbackStatus.position + step;
          const newPos = Math.min(max, playbackStatus.position + step);
          window.nosvedAPI?.seek(newPos).then(setPlaybackStatus).catch(console.error);
        }
      } else if (matchesShortcut(e, shortcuts.seekBackward)) {
        const inMediaNav = e.target instanceof Element && Boolean(e.target.closest('[data-media-nav-item]'));
        if (!inMediaNav && activeTab !== 'player' && !isPlayerFullscreen && playbackStatus.currentFile && playbackStatus.position !== null) {
          e.preventDefault();
          const step = settings.seekStepSeconds || 10;
          const newPos = Math.max(0, playbackStatus.position - step);
          window.nosvedAPI?.seek(newPos).then(setPlaybackStatus).catch(console.error);
        }
      } else if (matchesShortcut(e, shortcuts.seekForward)) {
        const inMediaNav = e.target instanceof Element && Boolean(e.target.closest('[data-media-nav-item]'));
        if (!inMediaNav && activeTab !== 'player' && !isPlayerFullscreen && playbackStatus.currentFile && playbackStatus.position !== null) {
          e.preventDefault();
          const step = settings.seekStepSeconds || 10;
          const max = playbackStatus.duration ?? playbackStatus.position + step;
          const newPos = Math.min(max, playbackStatus.position + step);
          window.nosvedAPI?.seek(newPos).then(setPlaybackStatus).catch(console.error);
        }
      } else if (matchesShortcut(e, shortcuts.volumeUp)) {
        const inMediaNav = e.target instanceof Element && Boolean(e.target.closest('[data-media-nav-item]'));
        if (!inMediaNav && activeTab !== 'player' && !isPlayerFullscreen) {
          e.preventDefault();
          const newVol = Math.min(100, Math.round(playbackStatus.volume + 5));
          window.nosvedAPI?.setVolume(newVol).then(setPlaybackStatus).catch(console.error);
        }
      } else if (matchesShortcut(e, shortcuts.volumeDown)) {
        const inMediaNav = e.target instanceof Element && Boolean(e.target.closest('[data-media-nav-item]'));
        if (!inMediaNav && activeTab !== 'player' && !isPlayerFullscreen) {
          e.preventDefault();
          const newVol = Math.max(0, Math.round(playbackStatus.volume - 5));
          window.nosvedAPI?.setVolume(newVol).then(setPlaybackStatus).catch(console.error);
        }
      } else if (matchesShortcut(e, shortcuts.mute)) {
        if (activeTab !== 'player' && !isPlayerFullscreen) {
          e.preventDefault();
          handleToggleMute();
        }
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [
    activeTab,
    playbackStatus,
    isAppFullscreen,
    isPlayerFullscreen,
    resumePrompt,
    setResumePrompt,
    setIsPlayerFullscreen,
    handleToggleAppFullscreen,
    triggerPlayerFullscreenToggle,
    handleExitPlayerFullscreen,
    handleTogglePlayPause,
    handleToggleMute,
    setPlaybackStatus,
    resetInactivityTimer,
    settings.seekStepSeconds,
    settings.shortcuts,
    settings.sidebarCollapsed,
    handleUpdateSetting,
    handleRefreshAll,
    selectedMediaItem,
    isGlobalSearchOpen,
    isShortcutsModalOpen,
    isRecordingShortcut,
    isDrawerOpen,
  ]);

  const isDesktopBridge = typeof window !== 'undefined' && typeof window.nosvedAPI !== 'undefined';
  const isFullscreenMode = isPlayerFullscreen;

  // Handle actions dispatched from the native fullscreen overlay window
  useEffect(() => {
    if (!window.nosvedAPI?.onOverlayAction) return;
    const cleanup = window.nosvedAPI.onOverlayAction((action) => {
      if (action === 'next-playlist-item') {
        handlePlayNextPlaylistItem();
      } else if (action === 'prev-playlist-item') {
        handlePlayPrevPlaylistItem();
      } else if (action === 'open-file') {
        handleOpenFile();
      } else if (action === 'open-tracks-modal') {
        if (isFullscreenMode) {
          handleExitPlayerFullscreen();
        }
        setIsTrackModalOpen(true);
      }
    });
    return cleanup;
  }, [
    handlePlayNextPlaylistItem,
    handlePlayPrevPlaylistItem,
    handleOpenFile,
    isFullscreenMode,
    handleExitPlayerFullscreen,
  ]);

  // Synchronize active playlist details and player fullscreen visibility to the native overlay window
  useEffect(() => {
    if (window.nosvedAPI?.syncOverlayState) {
      window.nosvedAPI
        .syncOverlayState({
          showOverlay,
          isPlayerFullscreen: isFullscreenMode,
          activePlaylist: activePlaylist
            ? {
                playlistId: activePlaylist.playlistId,
                playlistName: activePlaylist.playlistName,
                itemCount: activePlaylist.items.length,
                currentIndex: activePlaylist.currentIndex,
              }
            : null,
        })
        .catch(console.error);
    }
  }, [showOverlay, isFullscreenMode, activePlaylist]);

  const currentPlayingItem =
    recentItems.find((it) => it.filePath === playbackStatus.currentFile) ||
    libraryItems.find((it) => it.filePath === playbackStatus.currentFile) ||
    (activePlaylist && activePlaylist.items[activePlaylist.currentIndex]?.media?.filePath === playbackStatus.currentFile
      ? activePlaylist.items[activePlaylist.currentIndex]?.media
      : undefined);
  const currentThumbnailKey = currentPlayingItem?.thumbnailKey;

  const {
    contextMenu,
    closeContextMenu,
    handleMediaContextMenu,
    handlePlaylistContextMenu,
    handleFloatingIslandContextMenu,
    handlePageContextMenu,
  } = useContextMenu({
    activeTab,
    playbackStatus,
    activePlaylist,
    themeMode: settings.themeMode,
    onNavigateTab: handleNavigateTab,
    onOpenMedia: openMediaWithResumeCheck,
    onOpenFile: handleOpenFile,
    onImportFiles: handleImportFiles,
    onRefreshAll: handleRefreshAll,
    onOpenNewPlaylistModal: () => {
      setNewPlaylistName('');
      setIsNewPlaylistModalOpen(true);
    },
    onOpenAddToPlaylist: (item) => {
      setMediaForPlaylistAdd(item);
      if (playlists.length > 0 && playlists[0]) {
        setTargetPlaylistIdForAdd(playlists[0].id);
      }
    },
    onRemoveMedia: handleRemoveMedia,
    onTogglePlayPause: handleTogglePlayPause,
    onToggleMute: handleToggleMute,
    onPlayNextPlaylistItem: handlePlayNextPlaylistItem,
    onPlayPrevPlaylistItem: handlePlayPrevPlaylistItem,
    onToggleAppFullscreen: handleToggleAppFullscreen,
    onToggleThemeMode: () => {
      handleUpdateSetting('themeMode', settings.themeMode === 'light' ? 'dark' : 'light');
    },
    onOpenMediaInfo: (item) => {
      setMediaInfoTarget(item);
      setIsMediaInfoModalOpen(true);
    },
  });

  return (
    <div
      className={`flex h-full w-full bg-background select-none app-layout ${isFullscreenMode ? 'player-fullscreen-active bg-black border-none' : ''}`}
      onMouseMove={resetInactivityTimer}
      onContextMenu={handlePageContextMenu}
    >
      {/* Navigation Rail / Sidebar: Hidden in Now Playing view, Compact mode, and Player Fullscreen */}
      {!isFullscreenMode && activeTab !== 'player' && (
        <Navbar
          activeTab={activeTab}
          onSelectTab={handleNavigateTab}
          onOpenUrlModal={() => setIsOpenUrlModalOpen(true)}
          onOpenGlobalSearch={() => setIsGlobalSearchOpen(true)}
          isIsolated={isIsolated}
          isElectron={isDesktopBridge}
          layoutMode={layoutMode}
          isDrawerOpen={isDrawerOpen}
          onDrawerOpenChange={setIsDrawerOpen}
          sidebarWidth={settings.sidebarWidth}
          sidebarCollapsed={settings.sidebarCollapsed}
          toggleShortcutDisplay={formatShortcutForDisplay(
            resolveShortcuts(settings.shortcuts).toggleSidebar
          )}
          onToggleCollapse={() =>
            handleUpdateSetting('sidebarCollapsed', !settings.sidebarCollapsed)
          }
          onCommitSidebarLayout={(patch) => handleUpdateSettingsBatch(patch)}
        />
      )}

      {/* Main Viewport Content */}
      <main className={`flex-1 min-w-0 flex flex-col h-full overflow-hidden bg-background main-viewport main-content-pane ${isFullscreenMode ? 'player-fullscreen-mode bg-black border-none' : ''}`}>
        {/* Compact Top Bar (< 640px) */}
        {!isFullscreenMode && activeTab !== 'player' && isCompact && (
          <header className="flex items-center justify-between h-12 min-h-12 px-3.5 border-b border-border bg-surface/90 backdrop-blur-xl shrink-0 z-20">
            <div className="flex items-center gap-2.5 min-w-0">
              <NosvedLogo size={28} title="Nosved Player" />
              <span className="text-sm font-bold tracking-tight text-foreground truncate">
                Nosved Player
              </span>
            </div>
            <div className="flex items-center gap-1.5 shrink-0">
              <button
                type="button"
                onClick={() => setIsGlobalSearchOpen(true)}
                className="p-2 rounded-xl bg-surface-muted/80 hover:bg-surface-elevated text-foreground border border-border cursor-pointer"
                title="Global Search (Ctrl+F)"
                aria-label="Global Search"
              >
                <Search size={16} />
              </button>
              <button
                type="button"
                onClick={() => setIsOpenUrlModalOpen(true)}
                className="p-2 rounded-xl bg-surface-muted/80 hover:bg-surface-elevated text-foreground border border-border cursor-pointer"
                title="Open URL (Ctrl+U)"
                aria-label="Open URL"
              >
                <Globe size={16} />
              </button>
            </div>
          </header>
        )}
        {/* Viewport Top Header: Only shown on Now Playing screen; hidden on all dashboard workspaces */}
        {!isFullscreenMode && activeTab === 'player' && (
          <header
            className={`flex items-center justify-between gap-2 border-b border-border bg-surface/85 backdrop-blur-xl sticky top-0 z-10 viewport-header ${
              isShortViewport ? 'h-10 min-h-10 px-3' : 'h-12 min-h-12 px-4 max-sm:px-3'
            } transition-all text-foreground`}
          >
            <div className="flex items-center gap-2.5 min-w-0 flex-1">
              <button
                type="button"
                onClick={() => setActiveTab(previousTab || 'home')}
                className="flex items-center gap-1.5 px-3 max-sm:px-2 py-1.5 rounded-full bg-surface-muted hover:bg-surface-elevated text-foreground border border-border text-xs font-semibold transition-colors cursor-pointer shrink-0"
                title="Back to previous screen (Backspace)"
              >
                <ArrowLeft size={15} />
                <span className="max-[480px]:hidden">Back</span>
              </button>
              {playbackStatus.currentFile && (
                <span className="text-sm max-sm:text-xs font-semibold text-foreground truncate min-w-0">
                  {(playbackStatus.currentFile.split(/[/\\]/).pop() || playbackStatus.currentFile)
                    .replace(/\.[^/.]+$/, '')
                    .replace(/[._]/g, ' ')}
                </span>
              )}
            </div>

            {/* Technical Metadata Capsule Row */}
            <div className="flex items-center gap-1.5 shrink-0">
              {playbackStatus.videoWidth && playbackStatus.videoHeight && (
                <span className="bg-surface-muted text-primary border border-primary/30 rounded-full px-2.5 py-0.5 text-xs font-mono font-medium max-[440px]:hidden">
                  {playbackStatus.videoWidth}x{playbackStatus.videoHeight}
                </span>
              )}
              {playbackStatus.fps && playbackStatus.fps > 0 && (
                <span className="bg-surface-muted text-primary border border-primary/30 rounded-full px-2.5 py-0.5 text-xs font-mono font-medium max-[560px]:hidden">
                  {Math.round(playbackStatus.fps)} FPS
                </span>
              )}
              <span className="bg-primary/15 text-primary border border-primary/30 rounded-full px-2.5 py-0.5 text-xs font-bold max-[560px]:hidden">
                {playbackStatus.hwdec && playbackStatus.hwdec !== 'no' ? playbackStatus.hwdec.toUpperCase() : 'HW'}
              </span>
            </div>
          </header>
        )}

        <section
          className={`viewport-body flex-1 min-h-0 min-w-0 w-full flex flex-col overflow-hidden relative ${
            isFullscreenMode
              ? 'p-0 m-0 max-w-none bg-black border-none'
              : isCompact && activeTab !== 'player'
              ? settings.showHoverIsland &&
                Boolean(playbackStatus.currentFile && playbackStatus.mediaState !== 'idle')
                ? 'pb-[128px]'
                : 'pb-[64px]'
              : ''
          }`}
        >
          {/* Tab Content: Home Landing View */}
          {activeTab === 'home' && !isFullscreenMode && (
            <HomeView
              recentItems={recentItems}
              libraryItems={libraryItems}
              playlists={playlists}
              showThumbnails={settings.showThumbnails}
              selectedMediaId={selectedMediaItem?.id ?? null}
              onSelectMedia={setSelectedMediaItem}
              onOpenMedia={openMediaWithResumeCheck}
              onOpenFile={handleOpenFile}
              onOpenUrl={() => setIsOpenUrlModalOpen(true)}
              onNavigateTab={handleNavigateTab}
              onMediaContextMenu={(e, item) => handleMediaContextMenu(e, item)}
            />
          )}

          {/* Tab Content: Now Playing View */}
          {((activeTab === 'player' && Boolean(playbackStatus.currentFile && playbackStatus.mediaState !== 'idle')) || isFullscreenMode) && (
            <PlayerView
              videoViewportRef={videoViewportRef}
              playbackStatus={playbackStatus}
              activePlaylist={activePlaylist}
              resumePrompt={resumePrompt}
              isFullscreen={isFullscreenMode}
              showOverlay={showOverlay}
              onUserActivity={resetInactivityTimer}
              isDesktopBridge={isDesktopBridge}
              isScrubbing={isScrubbing}
              scrubPosition={scrubPosition}
              isTrackModalOpen={isTrackModalOpen}
              onTrackModalOpenChange={setIsTrackModalOpen}
              modalDock={modalDock}
              onToggleModalDock={() => setModalDock((prev) => (prev === 'right' ? 'left' : 'right'))}
              onNavigateBack={() => {
                if (isFullscreenMode) {
                  handleExitPlayerFullscreen();
                }
                setActiveTab(previousTab || 'home');
              }}
              onOpenFile={handleOpenFile}
              onTogglePlayPause={handleTogglePlayPause}
              onToggleMute={handleToggleMute}
              onVolumeChange={handleVolume}
              onSeekSliderChange={handleSeekSliderChange}
              onSeekMouseDown={handleSeekMouseDown}
              onCommitSeek={commitSeek}
              onTriggerFullscreenToggle={triggerPlayerFullscreenToggle}
              onPlayNextPlaylistItem={handlePlayNextPlaylistItem}
              onPlayPrevPlaylistItem={handlePlayPrevPlaylistItem}
              onResumePlayback={handleResumePlayback}
              onStartFromBeginning={handleStartFromBeginning}
              onDismissResumePrompt={() => setResumePrompt(null)}
              onDismissError={handleDismissError}
              onVideoTapOrClick={handleVideoTapOrClick}
              onControlsMouseEnter={handleControlsMouseEnter}
              onControlsMouseLeave={handleControlsMouseLeave}
              onControlsFocus={handleControlsFocus}
              onControlsBlur={handleControlsBlur}
              onFrameStep={handleFrameStep}
              onFrameBackStep={handleFrameBackStep}
              onCaptureFrame={handleCaptureFrame}
              onSetSpeed={handleSetSpeed}
              settings={settings}
              onUpdateSetting={handleUpdateSetting}
              onPageContextMenu={handlePageContextMenu}
              onOpenMediaInfo={() => {
                if (isFullscreenMode) {
                  handleExitPlayerFullscreen();
                }
                setMediaInfoTarget(null);
                setIsMediaInfoModalOpen(true);
              }}
              isExternalModalOpen={
                isOpenUrlModalOpen ||
                isMediaInfoModalOpen ||
                isGlobalSearchOpen ||
                isShortcutsModalOpen
              }
            />
          )}

          {/* Tab Content: Media Library View */}
          {activeTab === 'library' && !isFullscreenMode && (
            <LibraryView
              libraryItems={libraryItems}
              showThumbnails={settings.showThumbnails}
              selectedMediaId={selectedMediaItem?.id ?? null}
              folderFilter={libraryFolderFilter}
              onClearFolderFilter={() => setLibraryFolderFilter(null)}
              onSelectMedia={setSelectedMediaItem}
              onImportFiles={handleImportFiles}
              onOpenMedia={openMediaWithResumeCheck}
              onRemoveMedia={handleRemoveMedia}
              onOpenAddToPlaylist={(item) => {
                setMediaForPlaylistAdd(item);
                if (playlists.length > 0 && playlists[0]) {
                  setTargetPlaylistIdForAdd(playlists[0].id);
                }
              }}
              onMediaContextMenu={(e, item) => handleMediaContextMenu(e, item)}
            />
          )}

          {/* Tab Content: Playlists View */}
          {activeTab === 'playlists' && !isFullscreenMode && (
            <PlaylistsView
              playlists={playlists}
              selectedPlaylistId={selectedPlaylistId}
              selectedPlaylistDetails={selectedPlaylistDetails}
              activePlaylist={activePlaylist}
              showThumbnails={settings.showThumbnails}
              selectedMediaId={selectedMediaItem?.id ?? null}
              onSelectMedia={setSelectedMediaItem}
              onSelectPlaylist={setSelectedPlaylistId}
              onOpenNewPlaylistModal={() => {
                setNewPlaylistName('');
                setIsNewPlaylistModalOpen(true);
              }}
              onOpenRenamePlaylistModal={(pl) => {
                setPlaylistToRename(pl);
                setRenamePlaylistName(pl.name);
              }}
              onOpenDeletePlaylistModal={setPlaylistToDelete}
              onOpenAddFromLibraryModal={() => {
                setSelectedLibraryIds([]);
                setIsAddFromLibraryOpen(true);
              }}
              onPickFiles={handlePickFilesForPlaylist}
              onAddFiles={handleAddFilesToPlaylist}
              onPlayPlaylistItem={handlePlayPlaylistItem}
              onReorderItem={handleReorderItem}
              onRemovePlaylistItem={handleRemovePlaylistItem}
              onPlaylistContextMenu={(e, pl) =>
                handlePlaylistContextMenu(e, pl, {
                  onOpen: () => setSelectedPlaylistId(pl.id),
                  onRename: () => {
                    setPlaylistToRename(pl);
                    setRenamePlaylistName(pl.name);
                  },
                  onDelete: () => setPlaylistToDelete(pl),
                })
              }
              onMediaContextMenu={(e, item, playlistRemove) =>
                handleMediaContextMenu(e, item, { playlistRemove })
              }
            />
          )}

          {/* Tab Content: Recent Playback View */}
          {activeTab === 'recent' && !isFullscreenMode && (
            <RecentView
              recentItems={recentItems}
              showThumbnails={settings.showThumbnails}
              selectedMediaId={selectedMediaItem?.id ?? null}
              onSelectMedia={setSelectedMediaItem}
              onOpenMedia={openMediaWithResumeCheck}
              onOpenFile={handleOpenFile}
              onMediaContextMenu={(e, item) => handleMediaContextMenu(e, item)}
            />
          )}

          {/* Tab Content: System Settings / Diagnostics View */}
          {activeTab === 'settings' && !isFullscreenMode && (
            <SettingsView
              settings={settings}
              onUpdateSetting={handleUpdateSetting}
              onUpdateSettingsBatch={handleUpdateSettingsBatch}
              onResetSettings={handleResetSettings}
              onExportSettings={handleExportSettings}
              onImportSettings={handleImportSettings}
              playbackStatus={playbackStatus}
              nativePoc={nativePoc}
              playerStatus={playerStatus}
              isFullscreen={isAppFullscreen || isPlayerFullscreen}
              systemAccentColor={systemAccentColor}
              onClearThumbnailCache={handleClearThumbnailCache}
              tauriDiagnostics={tauriDiagnostics}
              initialSection={settingsInitialSection}
              onShortcutRecordingChange={setIsRecordingShortcut}
              tauriPing={tauriPing}
              onTestTauriPing={handleTauriPingTest}
            />
          )}

          {/* Modals */}
          <NewPlaylistModal
            isOpen={isNewPlaylistModalOpen}
            playlistName={newPlaylistName}
            onChangeName={setNewPlaylistName}
            onClose={() => setIsNewPlaylistModalOpen(false)}
            onSubmit={handleCreatePlaylist}
          />

          <RenamePlaylistModal
            playlist={playlistToRename}
            playlistName={renamePlaylistName}
            onChangeName={setRenamePlaylistName}
            onClose={() => setPlaylistToRename(null)}
            onSubmit={handleRenamePlaylist}
          />

          <DeletePlaylistModal
            playlist={playlistToDelete}
            onClose={() => setPlaylistToDelete(null)}
            onConfirm={handleDeletePlaylist}
          />

          <AddToPlaylistModal
            media={mediaForPlaylistAdd}
            playlists={playlists}
            targetPlaylistId={targetPlaylistIdForAdd}
            onChangeTargetPlaylist={setTargetPlaylistIdForAdd}
            onClose={() => setMediaForPlaylistAdd(null)}
            onAdd={handleAddMediaToPlaylist}
          />

          <AddFromLibraryModal
            isOpen={isAddFromLibraryOpen && selectedPlaylistDetails !== null}
            playlistName={selectedPlaylistDetails?.playlist.name ?? ''}
            libraryItems={libraryItems}
            existingMediaIds={selectedPlaylistDetails?.items.map((pi) => pi.mediaId) ?? []}
            selectedLibraryIds={selectedLibraryIds}
            onToggleSelect={(id) => {
              setSelectedLibraryIds((prev) =>
                prev.includes(id) ? prev.filter((item) => item !== id) : [...prev, id]
              );
            }}
            onClose={() => setIsAddFromLibraryOpen(false)}
            onSubmit={handleAddFromLibrary}
          />

          <OpenUrlModal
            isOpen={isOpenUrlModalOpen}
            onClose={() => setIsOpenUrlModalOpen(false)}
            onPlayStream={handlePlayNetworkStream}
            recentStreams={recentStreams}
            onRemoveRecentStream={(targetUrl) =>
              persistRecentStreams(recentStreams.filter((r) => r.url !== targetUrl))
            }
            onClearRecentStreams={() => persistRecentStreams([])}
          />

          <MediaInfoModal
            isOpen={isMediaInfoModalOpen}
            onClose={() => {
              setIsMediaInfoModalOpen(false);
              setMediaInfoTarget(null);
            }}
            mediaItem={mediaInfoTarget}
            currentPlayingPath={playbackStatus.currentFile}
          />

          <GlobalSearchOverlay
            isOpen={isGlobalSearchOpen}
            onClose={() => setIsGlobalSearchOpen(false)}
            libraryItems={libraryItems}
            recentItems={recentItems}
            playlists={playlists}
            onPlayMedia={(item) => openMediaWithResumeCheck(item.filePath)}
            onOpenFolder={(folderPath) => {
              setLibraryFolderFilter(folderPath);
              handleNavigateTab('library');
            }}
            onOpenPlaylist={(playlistId) => {
              setSelectedPlaylistId(playlistId);
              handleNavigateTab('playlists');
            }}
          />

          <ShortcutsCheatsheetModal
            isOpen={isShortcutsModalOpen}
            onClose={() => setIsShortcutsModalOpen(false)}
            shortcuts={settings.shortcuts}
            onOpenSettingsShortcuts={() => {
              setSettingsInitialSection('shortcuts');
              handleNavigateTab('settings');
            }}
          />
        </section>

        {/* Hovering Playback Island (Bottom Mini Player Pill) */}
        {settings.showHoverIsland &&
          activeTab !== 'player' &&
          !isPlayerFullscreen &&
          Boolean(playbackStatus.currentFile && playbackStatus.mediaState !== 'idle') && (
            <FloatingIsland
              playbackStatus={playbackStatus}
              activePlaylist={activePlaylist}
              thumbnailKey={currentThumbnailKey}
              showThumbnails={settings.showThumbnails}
              isCompact={isCompact}
              onNavigateToPlayer={() => {
                setPreviousTab(activeTab);
                setActiveTab('player');
              }}
              onTogglePlayPause={handleTogglePlayPause}
              onToggleMute={handleToggleMute}
              onPlayNext={activePlaylist ? handlePlayNextPlaylistItem : undefined}
              onPlayPrev={activePlaylist ? handlePlayPrevPlaylistItem : undefined}
              onContextMenu={handleFloatingIslandContextMenu}
            />
          )}

        {/* Material 3 Bottom Navigation Bar (Compact Mode < 640px) */}
        {!isFullscreenMode && activeTab !== 'player' && isCompact && (
          <nav
            aria-label="Primary navigation"
            className="fixed bottom-0 left-0 right-0 h-[64px] bg-surface/95 backdrop-blur-xl border-t border-border z-50 flex items-center justify-around px-1 select-none"
          >
            {(
              [
                { id: 'home', label: 'Home', icon: Home },
                { id: 'library', label: 'Library', icon: Library },
                { id: 'playlists', label: 'Playlists', icon: ListMusic },
                { id: 'recent', label: 'Recent', icon: History },
                { id: 'settings', label: 'Settings', icon: Settings },
              ] as const
            ).map(({ id, label, icon: Icon }) => {
              const active = activeTab === id;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => handleNavigateTab(id)}
                  aria-label={label}
                  className="flex flex-col items-center justify-center gap-0.5 flex-1 h-full bg-transparent border-none cursor-pointer outline-none"
                >
                  <span
                    className={`px-3.5 py-1 rounded-full transition-colors ${
                      active
                        ? 'bg-primary-container text-primary'
                        : 'text-muted-foreground hover:text-foreground'
                    }`}
                  >
                    <Icon size={18} strokeWidth={active ? 2.4 : 1.75} />
                  </span>
                  <span
                    className={`text-[10px] leading-tight ${
                      active ? 'font-bold text-primary' : 'font-medium text-muted-foreground'
                    }`}
                  >
                    {label}
                  </span>
                </button>
              );
            })}
          </nav>
        )}
      </main>
      <ContextMenu menu={contextMenu} onClose={closeContextMenu} />
    </div>
  );
};

export const App: React.FC = () => {
  const [pocVideoPath, setPocVideoPath] = useState<string | null>(() => {
    if (!isTauriRuntime()) return null;
    const params = new URLSearchParams(window.location.search);
    const explicit = params.get('pocVideo');
    if (explicit !== null) return explicit;
    return params.get('poc') === 'video' ? '' : null;
  });

  useEffect(() => {
    if (!isTauriRuntime() || pocVideoPath !== null) return;
    let active = true;
    invoke<string | null>('app_get_poc_video')
      .then((val) => {
        if (active && typeof val === 'string' && val.trim().length > 0) {
          setPocVideoPath(val.trim());
        }
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [pocVideoPath]);

  if (isTauriRuntime() && pocVideoPath !== null) {
    return <TauriVideoSurfacePoc initialVideoPath={pocVideoPath} />;
  }

  return <MainApp />;
};

export default App;
