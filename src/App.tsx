import React, { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { ArrowLeft, ArrowRight, Search, Globe, Home, Library, ListMusic, History, Settings } from 'lucide-react';
import { NosvedLogo } from './components/NosvedLogo';
import { useResponsiveLayout } from './hooks/useResponsiveLayout';
import { useNavigationHistory, buildNavLabel, NavEntry } from './hooks/useNavigationHistory';
import { useSwipeNavigation } from './hooks/useSwipeNavigation';
import { SwipeNavigationIndicator } from './components/SwipeNavigationIndicator';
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
import type {
  LiveVideoEntry,
  MediaItem,
  NetworkStreamOptions,
  RecentStreamEntry,
} from './services/desktop-types';
import type { LibraryViewTab } from './types/settings';
import {
  formatShortcutForDisplay,
  isEditableTarget,
  matchesShortcut,
  resolveShortcuts,
} from './utils/shortcuts';

import { useAppSettings } from './hooks/useAppSettings';
import { liveVideoToMediaItem, useMediaLibrary } from './hooks/useMediaLibrary';
import { usePlayerState } from './hooks/usePlayerState';
import { useFullscreen } from './hooks/useFullscreen';
import { usePlaylists } from './hooks/usePlaylists';
import { useContextMenu } from './hooks/useContextMenu';

const MainApp: React.FC = () => {
  const [hasActiveMediaState, setHasActiveMediaState] = useState(false);
  const [isDrawerOpen, setIsDrawerOpen] = useState(false);
  const scrollContainerRef = useRef<HTMLElement | null>(null);
  const { layoutMode, isCompact, isShortViewport } = useResponsiveLayout();

  const [settingsInitialSection, setSettingsInitialSection] = useState<SettingsSection | undefined>(undefined);
  const [libraryFolderFilter, setLibraryFolderFilter] = useState<string | null>(null);
  const [activeLibraryTab, setActiveLibraryTab] = useState<LibraryViewTab | null>(null);

  const {
    currentEntry,
    canGoBack,
    canGoForward,
    backEntry,
    forwardEntry,
    lastTransition,
    navigate,
    replaceCurrent,
    hydrateInitialEntry,
    goBack,
    goForward,
  } = useNavigationHistory({
    scrollContainerRef,
    canEnterPlayer: hasActiveMediaState,
  });

  const activeTab: TabType = currentEntry.view;

  useEffect(() => {
    if (layoutMode !== 'medium' && isDrawerOpen) {
      setIsDrawerOpen(false);
    }
  }, [layoutMode, isDrawerOpen]);

  const handleNavigateTab = useCallback(
    (
      tab: TabType,
      overrides?: {
        libraryTab?: LibraryViewTab;
        libraryFolder?: string | null;
        playlistId?: string | null;
        playlistName?: string | null;
        settingsTab?: SettingsSection;
      }
    ) => {
      const nextLibraryTab =
        tab === 'library'
          ? overrides?.libraryTab ?? activeLibraryTab ?? undefined
          : undefined;
      const nextLibraryFolder =
        tab === 'library'
          ? overrides?.libraryFolder !== undefined
            ? overrides.libraryFolder
            : libraryFolderFilter
          : null;
      const nextSettingsTab =
        tab === 'settings' ? overrides?.settingsTab ?? settingsInitialSection ?? 'appearance' : undefined;
      navigate({
        view: tab,
        libraryTab: nextLibraryTab,
        libraryFolder: nextLibraryFolder,
        playlistId: tab === 'playlists' ? overrides?.playlistId ?? null : null,
        settingsTab: nextSettingsTab,
        label: buildNavLabel(tab, {
          libraryTab: nextLibraryTab,
          libraryFolder: nextLibraryFolder,
          playlistName: overrides?.playlistName,
          settingsTab: nextSettingsTab,
        }),
      });
    },
    [activeLibraryTab, libraryFolderFilter, settingsInitialSection, navigate]
  );

  const {
    nativePoc,
    settings,
    settingsLoaded,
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
    roots,
    liveVideos,
    allFolders,
    isScanning,
    lastScannedAt,
    libraryItems,
    recentItems,
    refreshVersion,
    refreshLibrary,
    handleRefreshAll,
    handleRemoveMedia,
    selectFolder,
    removeRootFolder,
    getExplorerDirectory,
    requestMetadataHydration,
    resetWatchProgress,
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
      handleNavigateTab('player');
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
    setActiveTab: handleNavigateTab,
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
    setActivePlaylist,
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

  // Sync active media availability for Player history navigation
  useEffect(() => {
    setHasActiveMediaState(Boolean(playbackStatus.currentFile && playbackStatus.mediaState !== 'idle'));
  }, [playbackStatus.currentFile, playbackStatus.mediaState]);

  // Auto-redirect to Home if user lands on Player tab without active media
  useEffect(() => {
    if (activeTab === 'player' && (!playbackStatus.currentFile || playbackStatus.mediaState === 'idle')) {
      replaceCurrent({ view: 'home', label: 'Home' });
    }
  }, [activeTab, playbackStatus.currentFile, playbackStatus.mediaState, replaceCurrent]);

  const applyNavEntryContext = useCallback(
    (entry: NavEntry) => {
      if (entry.view === 'library') {
        if (entry.libraryTab) {
          setActiveLibraryTab(entry.libraryTab);
        }
        setLibraryFolderFilter(entry.libraryFolder ?? null);
      }
      if (entry.view === 'playlists') {
        setSelectedPlaylistId(entry.playlistId ?? null);
      }
      if (entry.view === 'settings' && entry.settingsTab) {
        setSettingsInitialSection(entry.settingsTab as SettingsSection);
      }
    },
    [setSelectedPlaylistId]
  );

  const handleGoBack = useCallback(() => {
    const target = goBack();
    if (target) {
      applyNavEntryContext(target);
      return true;
    }
    return false;
  }, [goBack, applyNavEntryContext]);

  const handleGoForward = useCallback(() => {
    const target = goForward();
    if (target) {
      applyNavEntryContext(target);
      return true;
    }
    return false;
  }, [goForward, applyNavEntryContext]);

  // Hydrate initial route from saved lastVisitedRoute once settings load
  const hasHydratedRouteRef = useRef(false);
  useEffect(() => {
    if (!settingsLoaded || hasHydratedRouteRef.current) return;
    hasHydratedRouteRef.current = true;
    if (settings.rememberLastPage && settings.lastVisitedRoute) {
      const saved = settings.lastVisitedRoute;
      if (saved.libraryTab) {
        setActiveLibraryTab(saved.libraryTab);
      }
      if (saved.libraryFolder !== undefined) {
        setLibraryFolderFilter(saved.libraryFolder ?? null);
      }
      if (saved.playlistId !== undefined) {
        setSelectedPlaylistId(saved.playlistId ?? null);
      }
      if (saved.settingsTab) {
        setSettingsInitialSection(saved.settingsTab as SettingsSection);
      }
      hydrateInitialEntry({
        view: saved.view,
        libraryTab: saved.libraryTab,
        libraryFolder: saved.libraryFolder ?? null,
        playlistId: saved.playlistId ?? null,
        settingsTab: saved.settingsTab,
        label: buildNavLabel(saved.view, {
          libraryTab: saved.libraryTab,
          libraryFolder: saved.libraryFolder,
          settingsTab: saved.settingsTab,
        }),
      });
    }
  }, [settingsLoaded, settings.rememberLastPage, settings.lastVisitedRoute, hydrateInitialEntry, setSelectedPlaylistId]);

  // Validate restored libraryFolder / playlistId once data hydrates
  useEffect(() => {
    if (activeTab === 'library' && libraryFolderFilter && libraryItems.length > 0) {
      const normalized = libraryFolderFilter.toLowerCase();
      const exists = libraryItems.some((item) => item.filePath.toLowerCase().startsWith(normalized));
      if (!exists) {
        setLibraryFolderFilter(null);
        replaceCurrent({ view: 'library', libraryFolder: null, label: 'Library' });
      }
    }
  }, [activeTab, libraryFolderFilter, libraryItems, replaceCurrent]);

  useEffect(() => {
    if (activeTab === 'playlists' && selectedPlaylistId && playlists.length > 0) {
      const matched = playlists.find((p) => p.id === selectedPlaylistId);
      if (!matched) {
        setSelectedPlaylistId(null);
        replaceCurrent({ view: 'playlists', playlistId: null, label: 'Playlists' });
      }
    }
  }, [activeTab, selectedPlaylistId, playlists, setSelectedPlaylistId, replaceCurrent]);

  // Persist lastVisitedRoute (never save 'player')
  useEffect(() => {
    if (!settingsLoaded || !hasHydratedRouteRef.current) return;
    if (!settings.rememberLastPage) return;
    if (currentEntry.view === 'player') return;
    const nextRoute = {
      view: currentEntry.view,
      libraryTab: currentEntry.libraryTab,
      libraryFolder: currentEntry.libraryFolder ?? null,
      playlistId: currentEntry.playlistId ?? null,
      settingsTab: currentEntry.settingsTab,
    };
    const prev = settings.lastVisitedRoute;
    const unchanged =
      prev &&
      prev.view === nextRoute.view &&
      (prev.libraryTab ?? undefined) === (nextRoute.libraryTab ?? undefined) &&
      (prev.libraryFolder ?? null) === (nextRoute.libraryFolder ?? null) &&
      (prev.playlistId ?? null) === (nextRoute.playlistId ?? null) &&
      (prev.settingsTab ?? undefined) === (nextRoute.settingsTab ?? undefined);
    if (!unchanged) {
      handleUpdateSetting('lastVisitedRoute', nextRoute);
    }
  }, [settingsLoaded, settings.rememberLastPage, settings.lastVisitedRoute, currentEntry, handleUpdateSetting]);

  const anyBlockingModalOpen =
    isGlobalSearchOpen ||
    isShortcutsModalOpen ||
    isOpenUrlModalOpen ||
    isMediaInfoModalOpen ||
    isTrackModalOpen ||
    isNewPlaylistModalOpen ||
    Boolean(playlistToRename) ||
    Boolean(playlistToDelete) ||
    Boolean(mediaForPlaylistAdd) ||
    isAddFromLibraryOpen;

  const swipeState = useSwipeNavigation({
    enabled:
      !isPlayerFullscreen &&
      !isAppFullscreen &&
      !anyBlockingModalOpen &&
      !isRecordingShortcut &&
      !isScrubbing &&
      !isDrawerOpen,
    canGoBack,
    canGoForward,
    onGoBack: handleGoBack,
    onGoForward: handleGoForward,
  });

  // Mouse Back / Forward side buttons (button 3 & 4)
  useEffect(() => {
    const isBlocked = (target: EventTarget | null) =>
      isRecordingShortcut ||
      anyBlockingModalOpen ||
      isPlayerFullscreen ||
      isAppFullscreen ||
      isEditableTarget(target);

    const handleAuxClick = (e: MouseEvent) => {
      if (e.button === 3 || e.button === 4) {
        e.preventDefault();
      }
    };

    const handleMouseUp = (e: MouseEvent) => {
      if (e.button !== 3 && e.button !== 4) return;
      if (isBlocked(e.target)) return;
      e.preventDefault();
      if (e.button === 3) {
        handleGoBack();
      } else {
        handleGoForward();
      }
    };

    window.addEventListener('auxclick', handleAuxClick);
    window.addEventListener('mouseup', handleMouseUp);
    return () => {
      window.removeEventListener('auxclick', handleAuxClick);
      window.removeEventListener('mouseup', handleMouseUp);
    };
  }, [
    isRecordingShortcut,
    anyBlockingModalOpen,
    isPlayerFullscreen,
    isAppFullscreen,
    handleGoBack,
    handleGoForward,
  ]);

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
      } else if (
        !isPlayerFullscreen &&
        !isAppFullscreen &&
        !anyBlockingModalOpen &&
        (matchesShortcut(e, shortcuts.navigateBack) ||
          e.key === 'BrowserBack' ||
          e.code === 'BrowserBack')
      ) {
        e.preventDefault();
        e.stopPropagation();
        handleGoBack();
      } else if (
        !isPlayerFullscreen &&
        !isAppFullscreen &&
        !anyBlockingModalOpen &&
        (matchesShortcut(e, shortcuts.navigateForward) ||
          e.key === 'BrowserForward' ||
          e.code === 'BrowserForward')
      ) {
        e.preventDefault();
        e.stopPropagation();
        handleGoForward();
      } else if (e.key === 'Backspace' && activeTab === 'player') {
        e.preventDefault();
        if (resumePrompt) {
          setResumePrompt(null);
        } else if (isPlayerFullscreen) {
          handleExitPlayerFullscreen();
        } else if (!handleGoBack()) {
          handleNavigateTab('home');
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

  const effectiveLibraryTab: LibraryViewTab = activeLibraryTab ?? settings.libraryViewTab ?? 'all-videos';

  const handleOpenLiveVideo = useCallback(
    (video: LiveVideoEntry, queue: LiveVideoEntry[]) => {
      if (queue.length > 0) {
        const idx = queue.findIndex((q) => q.path.toLowerCase() === video.path.toLowerCase());
        const startIndex = idx >= 0 ? idx : 0;
        const folderName =
          video.parentDir.split(/[\\/]/).filter(Boolean).pop() || 'Library Queue';
        setActivePlaylist({
          playlistId: `live:${video.parentDir}`,
          playlistName: folderName,
          currentIndex: startIndex,
          items: queue.map((q, i) => ({
            id: `live-item-${i}-${q.path}`,
            playlistId: `live:${video.parentDir}`,
            mediaId: q.path,
            sortOrder: i,
            addedAt: q.modifiedAt,
            media: liveVideoToMediaItem(q),
          })),
        });
      }
      openMediaWithResumeCheck(video.path);
    },
    [setActivePlaylist, openMediaWithResumeCheck]
  );

  const handlePlayAllInFolder = useCallback(
    (folderPath: string) => {
      const targetLower = folderPath.toLowerCase();
      const prefix =
        targetLower.endsWith('\\') || targetLower.endsWith('/')
          ? targetLower
          : `${targetLower}\\`;
      const matching = liveVideos.filter(
        (v) =>
          v.parentDir.toLowerCase() === targetLower ||
          v.path.toLowerCase().startsWith(prefix)
      );
      if (matching.length > 0 && matching[0]) {
        handleOpenLiveVideo(matching[0], matching);
      }
    },
    [liveVideos, handleOpenLiveVideo]
  );

  const handleShowInExplorerView = useCallback(
    (filePath: string) => {
      const idx = Math.max(filePath.lastIndexOf('\\'), filePath.lastIndexOf('/'));
      const parentDir = idx > 0 ? filePath.slice(0, idx) : null;
      setActiveLibraryTab('explorer');
      handleUpdateSetting('libraryViewTab', 'explorer');
      setLibraryFolderFilter(parentDir);
      handleNavigateTab('library', {
        libraryTab: 'explorer',
        libraryFolder: parentDir,
      });
    },
    [handleUpdateSetting, handleNavigateTab]
  );

  const {
    contextMenu,
    closeContextMenu,
    handleMediaContextMenu,
    handleFolderContextMenu,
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
    onSelectFolder: () => {
      selectFolder().catch(console.error);
    },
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
    onShowInExplorerView: handleShowInExplorerView,
    onResetWatchProgress: resetWatchProgress,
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
          canGoBack={canGoBack}
          canGoForward={canGoForward}
          backLabel={backEntry?.label}
          forwardLabel={forwardEntry?.label}
          onGoBack={handleGoBack}
          onGoForward={handleGoForward}
        />
      )}

      {/* Main Viewport Content */}
      <main className={`flex-1 min-w-0 flex flex-col h-full overflow-hidden bg-background main-viewport main-content-pane ${isFullscreenMode ? 'player-fullscreen-mode bg-black border-none' : ''}`}>
        {/* Compact Top Bar (< 640px) */}
        {!isFullscreenMode && activeTab !== 'player' && isCompact && (
          <header className="flex items-center justify-between h-12 min-h-12 px-3.5 border-b border-border bg-surface/90 backdrop-blur-xl shrink-0 z-20">
            <div className="flex items-center gap-2 min-w-0">
              <div className="flex items-center gap-0.5 shrink-0" style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}>
                <button
                  type="button"
                  disabled={!canGoBack}
                  onClick={handleGoBack}
                  aria-label={backEntry ? `Back to ${backEntry.label}` : 'Previous Page'}
                  title={canGoBack ? `Back to ${backEntry?.label || 'Previous Page'}` : 'No previous page'}
                  className="p-1.5 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-elevated border border-transparent hover:border-border transition-colors cursor-pointer bg-transparent disabled:opacity-30 disabled:pointer-events-none"
                >
                  <ArrowLeft size={15} />
                </button>
                <button
                  type="button"
                  disabled={!canGoForward}
                  onClick={handleGoForward}
                  aria-label={forwardEntry ? `Forward to ${forwardEntry.label}` : 'Next Page'}
                  title={canGoForward ? `Forward to ${forwardEntry?.label || 'Next Page'}` : 'No next page'}
                  className="p-1.5 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-elevated border border-transparent hover:border-border transition-colors cursor-pointer bg-transparent disabled:opacity-30 disabled:pointer-events-none"
                >
                  <ArrowRight size={15} />
                </button>
              </div>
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
                onClick={() => {
                  if (!handleGoBack()) {
                    handleNavigateTab('home');
                  }
                }}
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
          ref={scrollContainerRef}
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
          {/* Workspace Views with directional entrance animation & subtle swipe parallax (never on PlayerView) */}
          {activeTab !== 'player' && !isFullscreenMode && (
            <div
              key={`ws-${lastTransition.id}`}
              style={
                swipeState.active
                  ? {
                      transform: `translate3d(${Math.round(swipeState.visualOffset * 0.38)}px, 0, 0)`,
                      transition: 'none',
                      willChange: 'transform',
                    }
                  : swipeState.settling
                  ? {
                      transform: 'translate3d(0, 0, 0)',
                      transition: 'transform 220ms cubic-bezier(0.22, 1, 0.36, 1)',
                    }
                  : undefined
              }
              className={`flex-1 min-h-0 min-w-0 w-full flex flex-col overflow-hidden ${
                lastTransition.direction === 'back'
                  ? 'nav-anim-back'
                  : lastTransition.direction === 'forward'
                  ? 'nav-anim-forward'
                  : lastTransition.direction === 'push'
                  ? 'nav-anim-push'
                  : ''
              }`}
            >
              {/* Tab Content: Home Landing View */}
              {activeTab === 'home' && (
                <HomeView
                  recentItems={recentItems}
                  libraryItems={libraryItems}
                  allFolders={allFolders}
                  playlists={playlists}
                  showThumbnails={settings.showThumbnails}
                  selectedMediaId={selectedMediaItem?.id ?? null}
                  onSelectMedia={setSelectedMediaItem}
                  onOpenMedia={openMediaWithResumeCheck}
                  onOpenFile={handleOpenFile}
                  onSelectFolder={() => {
                    selectFolder().catch(console.error);
                  }}
                  onOpenFolder={(folderPath) => {
                    setActiveLibraryTab('explorer');
                    handleUpdateSetting('libraryViewTab', 'explorer');
                    setLibraryFolderFilter(folderPath);
                    handleNavigateTab('library', {
                      libraryTab: 'explorer',
                      libraryFolder: folderPath,
                    });
                  }}
                  onOpenUrl={() => setIsOpenUrlModalOpen(true)}
                  onNavigateTab={handleNavigateTab}
                  onMediaContextMenu={(e, item) => handleMediaContextMenu(e, item)}
                />
              )}

              {/* Tab Content: Media Library View */}
              {activeTab === 'library' && (
                <LibraryView
                  roots={roots}
                  liveVideos={liveVideos}
                  allFolders={allFolders}
                  isScanning={isScanning}
                  lastScannedAt={lastScannedAt}
                  libraryTab={effectiveLibraryTab}
                  layoutMode={settings.libraryLayoutMode}
                  sortBy={settings.librarySortBy}
                  currentFolder={libraryFolderFilter}
                  showThumbnails={settings.showThumbnails}
                  selectedMediaId={selectedMediaItem?.id ?? null}
                  currentPlayingFile={playbackStatus.currentFile}
                  refreshVersion={refreshVersion}
                  onChangeLibraryTab={(tab) => {
                    setActiveLibraryTab(tab);
                    handleUpdateSetting('libraryViewTab', tab);
                    setLibraryFolderFilter(null);
                    handleNavigateTab('library', { libraryTab: tab, libraryFolder: null });
                  }}
                  onChangeLayoutMode={(mode) => handleUpdateSetting('libraryLayoutMode', mode)}
                  onChangeSortBy={(sort) => handleUpdateSetting('librarySortBy', sort)}
                  onNavigateFolder={(folderPath) => {
                    setLibraryFolderFilter(folderPath);
                    handleNavigateTab('library', {
                      libraryTab: effectiveLibraryTab,
                      libraryFolder: folderPath,
                    });
                  }}
                  onSelectFolder={selectFolder}
                  onRemoveRootFolder={removeRootFolder}
                  onRefreshLibrary={() => refreshLibrary(true)}
                  getExplorerDirectory={getExplorerDirectory}
                  onRequestHydrate={requestMetadataHydration}
                  onSelectMedia={setSelectedMediaItem}
                  onOpenVideo={handleOpenLiveVideo}
                  onOpenFile={handleOpenFile}
                  onOpenUrl={() => setIsOpenUrlModalOpen(true)}
                  onOpenAddToPlaylist={(item) => {
                    setMediaForPlaylistAdd(item);
                    if (playlists.length > 0 && playlists[0]) {
                      setTargetPlaylistIdForAdd(playlists[0].id);
                    }
                  }}
                  onVideoContextMenu={(e, video) =>
                    handleMediaContextMenu(e, liveVideoToMediaItem(video), {
                      hideRemoveFromLibrary: true,
                    })
                  }
                  onFolderContextMenu={(e, folderPath, folderName, isRoot) =>
                    handleFolderContextMenu(e, folderPath, folderName, isRoot, {
                      onOpen: () => {
                        setLibraryFolderFilter(folderPath);
                        handleNavigateTab('library', {
                          libraryTab: effectiveLibraryTab,
                          libraryFolder: folderPath,
                        });
                      },
                      onPlayAll: () => handlePlayAllInFolder(folderPath),
                      onRemoveRoot: isRoot
                        ? () => {
                            removeRootFolder(folderPath).catch(console.error);
                          }
                        : undefined,
                    })
                  }
                />
              )}

              {/* Tab Content: Playlists View */}
              {activeTab === 'playlists' && (
                <PlaylistsView
                  playlists={playlists}
                  selectedPlaylistId={selectedPlaylistId}
                  selectedPlaylistDetails={selectedPlaylistDetails}
                  activePlaylist={activePlaylist}
                  showThumbnails={settings.showThumbnails}
                  selectedMediaId={selectedMediaItem?.id ?? null}
                  onSelectMedia={setSelectedMediaItem}
                  onSelectPlaylist={(id) => {
                    setSelectedPlaylistId(id);
                    const pl = playlists.find((p) => p.id === id);
                    handleNavigateTab('playlists', { playlistId: id, playlistName: pl?.name });
                  }}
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
                      onOpen: () => {
                        setSelectedPlaylistId(pl.id);
                        handleNavigateTab('playlists', { playlistId: pl.id, playlistName: pl.name });
                      },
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
              {activeTab === 'recent' && (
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
              {activeTab === 'settings' && (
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
                  onActiveSectionChange={(section) => {
                    setSettingsInitialSection(section);
                    handleNavigateTab('settings', { settingsTab: section });
                  }}
                  onShortcutRecordingChange={setIsRecordingShortcut}
                  libraryRoots={roots}
                  onSelectLibraryFolder={selectFolder}
                  onRemoveLibraryRoot={removeRootFolder}
                  onRefreshLibrary={() => refreshLibrary(true)}
                  tauriPing={tauriPing}
                  onTestTauriPing={handleTauriPingTest}
                />
              )}
            </div>
          )}

          {/* Tab Content: Now Playing View (never receives CSS transform) */}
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
                if (!handleGoBack()) {
                  handleNavigateTab('home');
                }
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
            allFolders={allFolders}
            recentItems={recentItems}
            playlists={playlists}
            onPlayMedia={(item) => openMediaWithResumeCheck(item.filePath)}
            onOpenFolder={(folderPath) => {
              setActiveLibraryTab('explorer');
              handleUpdateSetting('libraryViewTab', 'explorer');
              setLibraryFolderFilter(folderPath);
              handleNavigateTab('library', { libraryTab: 'explorer', libraryFolder: folderPath });
            }}
            onOpenPlaylist={(playlistId) => {
              setSelectedPlaylistId(playlistId);
              const pl = playlists.find((p) => p.id === playlistId);
              handleNavigateTab('playlists', { playlistId, playlistName: pl?.name });
            }}
          />

          <ShortcutsCheatsheetModal
            isOpen={isShortcutsModalOpen}
            onClose={() => setIsShortcutsModalOpen(false)}
            shortcuts={settings.shortcuts}
            onOpenSettingsShortcuts={() => {
              setSettingsInitialSection('shortcuts');
              handleNavigateTab('settings', { settingsTab: 'shortcuts' });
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
                handleNavigateTab('player');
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
      <SwipeNavigationIndicator
        swipeState={swipeState}
        backLabel={backEntry?.label}
        forwardLabel={forwardEntry?.label}
      />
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
