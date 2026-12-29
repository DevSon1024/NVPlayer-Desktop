import React, { useCallback, useState } from 'react';
import {
  Play,
  RotateCcw,
  ListMusic,
  FolderOpen,
  RefreshCw,
  Trash2,
  Edit2,
  Plus,
  Volume2,
  VolumeX,
  Maximize2,
  Home,
  Library,
  History,
  Settings,
  Sun,
  Moon,
  SkipBack,
  SkipForward,
  FolderPlus,
  Info,
  FolderTree,
} from 'lucide-react';
import type { ContextMenuItem, ContextMenuState } from '../components/ContextMenu';
import type { MediaItem, Playlist, PlaybackStatus } from '../types/electron';
import type { TabType } from '../components/Navbar';
import type { OpenMediaOptions } from './usePlayerState';
import type { ActivePlaylistState } from '../components/PlayerView';
import { formatTime } from '../utils/formatters';
import { desktopAPI } from '../services/desktop-api';

interface UseContextMenuProps {
  activeTab: TabType;
  playbackStatus: PlaybackStatus;
  activePlaylist: ActivePlaylistState | null;
  themeMode: 'light' | 'dark' | 'system';
  onNavigateTab: (tab: TabType) => void;
  onOpenMedia: (filePath: string, options?: OpenMediaOptions) => void;
  onOpenFile: () => void;
  onSelectFolder?: () => void;
  onRefreshAll: () => void;
  onOpenNewPlaylistModal: () => void;
  onOpenAddToPlaylist: (item: MediaItem) => void;
  onRemoveMedia: (id: string, e: React.MouseEvent) => void;
  onTogglePlayPause: () => void;
  onToggleMute: () => void;
  onPlayNextPlaylistItem: () => void;
  onPlayPrevPlaylistItem: () => void;
  onToggleAppFullscreen: () => void;
  onToggleThemeMode: () => void;
  onOpenMediaInfo?: (item: MediaItem) => void;
  onShowInExplorerView?: (filePath: string) => void;
  onResetWatchProgress?: (filePath: string) => void;
}

export function useContextMenu({
  activeTab,
  playbackStatus,
  activePlaylist,
  themeMode,
  onNavigateTab,
  onOpenMedia,
  onOpenFile,
  onSelectFolder,
  onRefreshAll,
  onOpenNewPlaylistModal,
  onOpenAddToPlaylist,
  onRemoveMedia,
  onTogglePlayPause,
  onToggleMute,
  onPlayNextPlaylistItem,
  onPlayPrevPlaylistItem,
  onToggleAppFullscreen,
  onToggleThemeMode,
  onOpenMediaInfo,
  onShowInExplorerView,
  onResetWatchProgress,
}: UseContextMenuProps) {
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);

  const closeContextMenu = useCallback(() => {
    setContextMenu(null);
  }, []);

  const openMenu = useCallback((x: number, y: number, items: ContextMenuItem[]) => {
    setContextMenu({ x, y, items });
  }, []);

  const handleMediaContextMenu = useCallback(
    (
      e: React.MouseEvent,
      item: MediaItem,
      extra?: {
        playlistRemove?: () => void;
        hideRemoveFromLibrary?: boolean;
      }
    ) => {
      e.preventDefault();
      e.stopPropagation();

      const hasResume = Boolean(item.lastPosition && item.lastPosition > 5);
      const items: ContextMenuItem[] = [
        {
          id: 'play',
          label: hasResume ? `Resume at ${formatTime(item.lastPosition!)}` : 'Play Video',
          icon: <Play size={14} />,
          disabled: Boolean(item.isMissing),
          onClick: () =>
            onOpenMedia(item.filePath, {
              startPosition: hasResume ? item.lastPosition! : 0,
              skipPrompt: true,
            }),
        },
      ];

      if (hasResume) {
        items.push({
          id: 'play-start',
          label: 'Play From Start',
          icon: <RotateCcw size={14} />,
          disabled: Boolean(item.isMissing),
          onClick: () => onOpenMedia(item.filePath, { startPosition: 0, skipPrompt: true }),
        });
      }

      items.push(
        { id: 'sep-1', separator: true },
        {
          id: 'add-playlist',
          label: 'Add to Playlist...',
          icon: <ListMusic size={14} />,
          onClick: () => onOpenAddToPlaylist(item),
        },
        ...(onShowInExplorerView
          ? [
              {
                id: 'show-explorer-view',
                label: 'Open Containing Folder',
                icon: <FolderTree size={14} />,
                onClick: () => onShowInExplorerView(item.filePath),
              },
            ]
          : []),
        {
          id: 'show-folder',
          label: 'Reveal in Windows Explorer',
          icon: <FolderOpen size={14} />,
          onClick: () => {
            desktopAPI.showItemInFolder(item.filePath).catch(console.error);
          },
        },
        ...(item.lastPosition && item.lastPosition > 0 && onResetWatchProgress
          ? [
              {
                id: 'reset-progress',
                label: 'Reset Watch Progress',
                icon: <RotateCcw size={14} />,
                onClick: () => onResetWatchProgress(item.filePath),
              },
            ]
          : []),
        {
          id: 'regen-thumb',
          label: 'Regenerate Thumbnail',
          icon: <RefreshCw size={14} />,
          disabled: Boolean(item.isMissing),
          onClick: () => {
            desktopAPI.extractMetadata(item.id, true, 1).catch(console.error);
          },
        },
        {
          id: 'media-info',
          label: 'Properties',
          icon: <Info size={14} />,
          shortcut: 'Alt+Enter',
          onClick: () => {
            onOpenMediaInfo?.(item);
          },
        }
      );

      if (extra?.playlistRemove) {
        items.push(
          { id: 'sep-2', separator: true },
          {
            id: 'remove-playlist',
            label: 'Remove from Playlist',
            icon: <Trash2 size={14} />,
            danger: true,
            onClick: extra.playlistRemove,
          }
        );
      } else if (!extra?.hideRemoveFromLibrary) {
        items.push(
          { id: 'sep-2', separator: true },
          {
            id: 'remove-library',
            label: 'Remove from Library',
            icon: <Trash2 size={14} />,
            danger: true,
            onClick: () => onRemoveMedia(item.id, e),
          }
        );
      }

      openMenu(e.clientX, e.clientY, items);
    },
    [
      onOpenMedia,
      onOpenAddToPlaylist,
      onRemoveMedia,
      onOpenMediaInfo,
      onShowInExplorerView,
      onResetWatchProgress,
      openMenu,
    ]
  );

  const handleFolderContextMenu = useCallback(
    (
      e: React.MouseEvent,
      folderPath: string,
      _folderName: string,
      isRoot: boolean,
      callbacks: {
        onOpen: () => void;
        onPlayAll: () => void;
        onRemoveRoot?: () => void;
      }
    ) => {
      e.preventDefault();
      e.stopPropagation();

      const items: ContextMenuItem[] = [
        {
          id: 'open-folder',
          label: 'Open Folder',
          icon: <FolderOpen size={14} />,
          onClick: callbacks.onOpen,
        },
        {
          id: 'play-all-folder',
          label: 'Play All Videos in Folder',
          icon: <Play size={14} />,
          onClick: callbacks.onPlayAll,
        },
        { id: 'sep-1', separator: true },
        {
          id: 'reveal-win-explorer',
          label: 'Reveal in Windows Explorer',
          icon: <FolderOpen size={14} />,
          onClick: () => {
            desktopAPI.showItemInFolder(folderPath).catch(console.error);
          },
        },
      ];

      if (isRoot && callbacks.onRemoveRoot) {
        items.push(
          { id: 'sep-2', separator: true },
          {
            id: 'remove-root',
            label: 'Remove Root Folder',
            icon: <Trash2 size={14} />,
            danger: true,
            onClick: callbacks.onRemoveRoot,
          }
        );
      }

      openMenu(e.clientX, e.clientY, items);
    },
    [openMenu]
  );

  const handlePlaylistContextMenu = useCallback(
    (
      e: React.MouseEvent,
      _playlist: Playlist,
      callbacks: {
        onOpen: () => void;
        onRename: () => void;
        onDelete: () => void;
      }
    ) => {
      e.preventDefault();
      e.stopPropagation();

      openMenu(e.clientX, e.clientY, [
        {
          id: 'open-playlist',
          label: 'Open Playlist',
          icon: <ListMusic size={14} />,
          onClick: callbacks.onOpen,
        },
        {
          id: 'rename-playlist',
          label: 'Rename Playlist',
          icon: <Edit2 size={14} />,
          onClick: callbacks.onRename,
        },
        { id: 'sep-1', separator: true },
        {
          id: 'delete-playlist',
          label: 'Delete Playlist',
          icon: <Trash2 size={14} />,
          danger: true,
          onClick: callbacks.onDelete,
        },
      ]);
    },
    [openMenu]
  );

  const handleFloatingIslandContextMenu = useCallback(
    (e: React.MouseEvent) => {
      e.preventDefault();
      e.stopPropagation();

      const items: ContextMenuItem[] = [
        {
          id: 'toggle-play',
          label: playbackStatus.paused ? 'Play' : 'Pause',
          icon: <Play size={14} />,
          shortcut: 'Space',
          onClick: onTogglePlayPause,
        },
        {
          id: 'toggle-mute',
          label: playbackStatus.muted ? 'Unmute' : 'Mute',
          icon: playbackStatus.muted ? <Volume2 size={14} /> : <VolumeX size={14} />,
          shortcut: 'M',
          onClick: onToggleMute,
        },
      ];

      if (activePlaylist) {
        items.push(
          { id: 'sep-1', separator: true },
          {
            id: 'prev-track',
            label: 'Previous Video',
            icon: <SkipBack size={14} />,
            disabled: activePlaylist.currentIndex <= 0,
            onClick: onPlayPrevPlaylistItem,
          },
          {
            id: 'next-track',
            label: 'Next Video',
            icon: <SkipForward size={14} />,
            disabled: activePlaylist.currentIndex >= activePlaylist.items.length - 1,
            onClick: onPlayNextPlaylistItem,
          }
        );
      }

      items.push(
        { id: 'sep-2', separator: true },
        {
          id: 'expand-player',
          label: 'Expand to Player',
          icon: <Maximize2 size={14} />,
          onClick: () => onNavigateTab('player'),
        }
      );

      openMenu(e.clientX, e.clientY, items);
    },
    [
      playbackStatus.paused,
      playbackStatus.muted,
      activePlaylist,
      onTogglePlayPause,
      onToggleMute,
      onPlayPrevPlaylistItem,
      onPlayNextPlaylistItem,
      onNavigateTab,
      openMenu,
    ]
  );

  const handlePageContextMenu = useCallback(
    (e: React.MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target instanceof HTMLInputElement ||
          target instanceof HTMLTextAreaElement ||
          target.isContentEditable)
      ) {
        return;
      }

      e.preventDefault();
      if (e.defaultPrevented && e.currentTarget !== e.target && contextMenu) {
        // Inner element already handled context menu
      }

      const items: ContextMenuItem[] = [
        {
          id: 'open-video',
          label: 'Open Video File...',
          icon: <FolderOpen size={14} />,
          onClick: onOpenFile,
        },
      ];

      if ((activeTab === 'library' || activeTab === 'home') && onSelectFolder) {
        items.push({
          id: 'select-folder',
          label: 'Select Library Folder...',
          icon: <FolderPlus size={14} />,
          onClick: onSelectFolder,
        });
      }

      if (activeTab === 'playlists') {
        items.push({
          id: 'new-playlist',
          label: 'New Playlist...',
          icon: <Plus size={14} />,
          onClick: onOpenNewPlaylistModal,
        });
      }

      items.push({
        id: 'refresh-library',
        label: 'Refresh Library',
        icon: <RefreshCw size={14} />,
        onClick: onRefreshAll,
      });

      items.push({ id: 'sep-nav', separator: true });

      if (playbackStatus.currentFile && playbackStatus.mediaState !== 'idle' && activeTab !== 'player') {
        items.push({
          id: 'nav-player',
          label: 'Back to Now Playing',
          icon: <Play size={14} />,
          onClick: () => onNavigateTab('player'),
        });
      }

      if (activeTab !== 'home') {
        items.push({
          id: 'nav-home',
          label: 'Go to Home',
          icon: <Home size={14} />,
          onClick: () => onNavigateTab('home'),
        });
      }
      if (activeTab !== 'library') {
        items.push({
          id: 'nav-library',
          label: 'Go to Library',
          icon: <Library size={14} />,
          onClick: () => onNavigateTab('library'),
        });
      }
      if (activeTab !== 'playlists') {
        items.push({
          id: 'nav-playlists',
          label: 'Go to Playlists',
          icon: <ListMusic size={14} />,
          onClick: () => onNavigateTab('playlists'),
        });
      }
      if (activeTab !== 'recent') {
        items.push({
          id: 'nav-recent',
          label: 'Go to Recent',
          icon: <History size={14} />,
          onClick: () => onNavigateTab('recent'),
        });
      }
      if (activeTab !== 'settings') {
        items.push({
          id: 'nav-settings',
          label: 'Open Settings',
          icon: <Settings size={14} />,
          onClick: () => onNavigateTab('settings'),
        });
      }

      items.push(
        { id: 'sep-sys', separator: true },
        {
          id: 'toggle-theme',
          label: themeMode === 'light' ? 'Switch to Dark Mode' : 'Switch to Light Mode',
          icon: themeMode === 'light' ? <Moon size={14} /> : <Sun size={14} />,
          onClick: onToggleThemeMode,
        },
        {
          id: 'toggle-fs',
          label: 'Toggle App Fullscreen',
          icon: <Maximize2 size={14} />,
          shortcut: 'F11',
          onClick: onToggleAppFullscreen,
        }
      );

      openMenu(e.clientX, e.clientY, items);
    },
    [
      activeTab,
      playbackStatus.currentFile,
      playbackStatus.mediaState,
      themeMode,
      contextMenu,
      onOpenFile,
      onSelectFolder,
      onOpenNewPlaylistModal,
      onRefreshAll,
      onNavigateTab,
      onToggleThemeMode,
      onToggleAppFullscreen,
      openMenu,
    ]
  );

  return {
    contextMenu,
    closeContextMenu,
    openMenu,
    handleMediaContextMenu,
    handleFolderContextMenu,
    handlePlaylistContextMenu,
    handleFloatingIslandContextMenu,
    handlePageContextMenu,
  };
}
