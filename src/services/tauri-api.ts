// Tauri v2 native API bridge implementation for Nosved Player Desktop
import { invoke } from '@tauri-apps/api/core';
import type {
  DesktopAPI,
  AppInfo,
  SecurityState,
  PingResult,
  PlayerInitResult,
  PlayerStatusResult,
  PlaybackStatus,
  PlayerTracksSnapshot,
  MediaItem,
  Playlist,
  PlaylistDetails,
  ThumbnailStatus,
  SettingsFileResult,
  SubtitleFileResult,
  ImportMediaResult,
  PickPlaylistFilesResult,
  OpenFileDialogResult,
  CaptureFrameResult,
  VideoBounds,
  OverlaySyncState,
  NetworkStreamOptions,
  YtdlpAvailability,
  YtdlpUpdateResult,
  SystemHardwareInfo,
  MediaInfo,
  DefaultPlayerStatus,
  LibraryRootFolder,
  LibrarySnapshot,
  ExplorerDirectoryListing,
  PruneReport,
} from './desktop-types';
import {
  onPlaybackStatus,
  onFullscreenChange,
  onUserActive,
  onWindowRestored,
  onVideoDoubleClicked,
  onThumbnailStatus,
  onMediaMetadataUpdated,
  onF5Pressed,
  onOverlayStateUpdate,
  onOverlayAction,
  onOverlayInteractionChanged,
  onLibraryMetadataUpdated,
  onLibraryFsChanged,
} from './desktop-events';

export const tauriDesktopAPI: DesktopAPI = {
  // Application
  getAppInfo: async (): Promise<AppInfo> => {
    return invoke<AppInfo>('app_get_info');
  },

  getSecurityState: async (): Promise<SecurityState> => {
    return invoke<SecurityState>('app_get_security_state');
  },

  getDiagnostics: async (): Promise<unknown> => {
    return invoke<unknown>('app_runtime_diagnostics');
  },

  getSystemHardwareInfo: async (): Promise<SystemHardwareInfo> => {
    return invoke<SystemHardwareInfo>('app_system_hardware_info');
  },

  ping: async (): Promise<PingResult> => {
    return invoke<PingResult>('app_ping');
  },

  takePendingOpenFile: async (): Promise<string | null> => {
    return invoke<string | null>('app_take_pending_open_file');
  },

  // Player
  testNativeMpv: async () => {
    return invoke('app_test_native_mpv');
  },

  initializePlayer: async (): Promise<PlayerInitResult> => {
    return invoke<PlayerInitResult>('player_initialize');
  },

  getPlayerStatus: async (): Promise<PlayerStatusResult> => {
    return invoke<PlayerStatusResult>('player_get_status');
  },

  shutdownPlayer: async (): Promise<PlayerInitResult> => {
    return invoke<PlayerInitResult>('player_shutdown');
  },

  openFileDialog: async (): Promise<OpenFileDialogResult> => {
    const extensions = ['mp4', 'mkv', 'avi', 'webm', 'mov', 'm4v', 'flv', 'wmv', 'ts'];
    const files = await invoke<string[]>('dialog_pick_files', {
      title: 'Open Media File',
      filterName: 'Media Files',
      extensions,
      allowMultiple: false,
    });

    if (!files || files.length === 0 || !files[0]) {
      const currentStatus = await invoke<PlaybackStatus>('player_get_playback_status');
      return { canceled: true, status: currentStatus };
    }

    const filePath = files[0];
    const status = await invoke<PlaybackStatus>('player_load_file', { filePath });
    return { canceled: false, filePath, status };
  },

  loadFile: async (filePath: string): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_load_file', { filePath });
  },

  loadNetworkStream: async (
    url: string,
    options?: NetworkStreamOptions
  ): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_load_network_stream', {
      url,
      title: options?.title ?? null,
      ytdlFormat: options?.ytdlFormat ?? null,
      userAgent: options?.userAgent ?? null,
      referrer: options?.referrer ?? null,
      httpHeaderFields: options?.httpHeaderFields ?? null,
    });
  },

  checkYtdlpAvailable: async (): Promise<YtdlpAvailability> => {
    return invoke<YtdlpAvailability>('player_check_ytdlp_available');
  },

  updateYtdlp: async (): Promise<YtdlpUpdateResult> => {
    return invoke<YtdlpUpdateResult>('player_update_ytdlp');
  },

  play: async (): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_play');
  },

  pause: async (): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_pause');
  },

  togglePause: async (): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_toggle_pause');
  },

  seek: async (positionSeconds: number): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_seek', { positionSeconds });
  },

  setVolume: async (volumePercent: number): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_set_volume', { volumePercent });
  },

  setMuted: async (muted: boolean): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_set_muted', { muted });
  },

  toggleMute: async (): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_toggle_mute');
  },

  setVideoBounds: async (bounds: VideoBounds): Promise<{ success: boolean }> => {
    return invoke<{ success: boolean }>('window_set_video_bounds', { bounds });
  },

  getPlaybackStatus: async (): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_get_playback_status');
  },

  frameStep: async (): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_frame_step');
  },

  frameBackStep: async (): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_frame_back_step');
  },

  captureFrame: async (customDir?: string): Promise<CaptureFrameResult> => {
    return invoke<CaptureFrameResult>('player_capture_frame', { customDir });
  },

  setSpeed: async (speed: number): Promise<PlaybackStatus> => {
    return invoke<PlaybackStatus>('player_set_speed', { speed });
  },

  showItemInFolder: async (filePath: string): Promise<void> => {
    await invoke<boolean>('shell_show_item_in_folder', { filePath });
  },

  // Tracks
  getTracks: async (): Promise<PlayerTracksSnapshot> => {
    return invoke<PlayerTracksSnapshot>('player_get_tracks');
  },

  getMediaInfo: async (): Promise<MediaInfo> => {
    return invoke<MediaInfo>('player_get_media_info');
  },

  setAudioTrack: async (trackId: number | string): Promise<PlayerTracksSnapshot> => {
    return invoke<PlayerTracksSnapshot>('player_set_audio_track', { trackId });
  },

  setSubtitleTrack: async (trackId: number | string): Promise<PlayerTracksSnapshot> => {
    return invoke<PlayerTracksSnapshot>('player_set_subtitle_track', { trackId });
  },

  setSubtitlesVisible: async (visible: boolean): Promise<PlayerTracksSnapshot> => {
    return invoke<PlayerTracksSnapshot>('player_set_subtitles_visible', { visible });
  },

  selectSubtitleFile: async (): Promise<SubtitleFileResult> => {
    const extensions = ['srt', 'vtt', 'ass', 'ssa', 'sub'];
    const files = await invoke<string[]>('dialog_pick_files', {
      title: 'Select Subtitle File',
      filterName: 'Subtitle Files',
      extensions,
      allowMultiple: false,
    });

    if (!files || files.length === 0 || !files[0]) {
      return { canceled: true };
    }

    const filePath = files[0];
    try {
      const tracks = await invoke<PlayerTracksSnapshot>('player_add_subtitle_file', { filePath });
      return { canceled: false, filePath, tracks };
    } catch (err) {
      return {
        canceled: false,
        filePath,
        error: err instanceof Error ? err.message : String(err),
      };
    }
  },

  setSubtitleDelay: async (seconds: number): Promise<number> => {
    return invoke<number>('player_set_subtitle_delay', { delaySeconds: seconds });
  },

  setSubtitleFontSize: async (size: number): Promise<number> => {
    return invoke<number>('player_set_subtitle_font_size', { size });
  },

  setSubtitleColor: async (color: string): Promise<string> => {
    return invoke<string>('player_set_subtitle_color', { color });
  },

  setAudioDelay: async (seconds: number): Promise<number> => {
    return invoke<number>('player_set_audio_delay', { delaySeconds: seconds });
  },

  // Windows & Title Bar
  toggleFullscreen: async (): Promise<boolean> => {
    return invoke<boolean>('window_toggle_fullscreen');
  },

  setFullscreen: async (fullscreen: boolean): Promise<boolean> => {
    return invoke<boolean>('window_set_fullscreen', { fullscreen });
  },

  isFullscreen: async (): Promise<boolean> => {
    return invoke<boolean>('window_is_fullscreen');
  },

  setTitleBarTheme: async (
    themeMode: string,
    isAmoled?: boolean,
    captionColor?: string,
    textColor?: string
  ): Promise<boolean> => {
    return invoke<boolean>('window_set_title_bar_theme', {
      themeMode,
      isAmoled,
      captionColor,
      textColor,
    });
  },

  showVideoContextMenu: async (items): Promise<string | null> => {
    return invoke<string | null>('window_show_video_context_menu', { items });
  },

  minimizeWindow: async (): Promise<void> => {
    await invoke<void>('window_minimize');
  },

  maximizeWindow: async (): Promise<void> => {
    await invoke<void>('window_maximize');
  },

  unmaximizeWindow: async (): Promise<void> => {
    await invoke<void>('window_unmaximize');
  },

  closeWindow: async (): Promise<void> => {
    await invoke<void>('window_close');
  },

  isMaximized: async (): Promise<boolean> => {
    return invoke<boolean>('window_is_maximized');
  },

  getDefaultPlayerStatus: async (): Promise<DefaultPlayerStatus> => {
    return invoke<DefaultPlayerStatus>('window_get_default_player_status');
  },
  registerDefaultPlayer: async (): Promise<DefaultPlayerStatus> => {
    return invoke<DefaultPlayerStatus>('window_register_default_player');
  },
  openDefaultAppsSettings: async (): Promise<DefaultPlayerStatus> => {
    return invoke<DefaultPlayerStatus>('window_open_default_apps_settings');
  },

  // Native Fullscreen Overlay
  setOverlayIgnoreMouse: async (ignore: boolean, forward?: boolean): Promise<boolean> => {
    return invoke<boolean>('overlay_set_ignore_mouse', { ignore, forward });
  },
  notifyOverlayInteraction: async (isInteracting: boolean): Promise<boolean> => {
    return invoke<boolean>('overlay_notify_interaction', { isInteracting });
  },
  syncOverlayState: async (state: OverlaySyncState): Promise<boolean> => {
    return invoke<boolean>('overlay_sync_state', { state });
  },
  sendOverlayAction: async (action: string, data?: unknown): Promise<boolean> => {
    return invoke<boolean>('overlay_send_action', { action, data });
  },
  sendOverlayActivity: async (): Promise<boolean> => {
    return invoke<boolean>('overlay_send_activity');
  },

  // Media Library
  getLibrary: async (): Promise<MediaItem[]> => {
    return invoke<MediaItem[]>('db_library_get_all');
  },

  getRecent: async (limit?: number): Promise<MediaItem[]> => {
    return invoke<MediaItem[]>('db_library_get_recent', { limit: limit ?? 50 });
  },

  importMediaFiles: async (): Promise<ImportMediaResult> => {
    const extensions = ['mp4', 'mkv', 'avi', 'webm', 'mov', 'm4v', 'flv', 'wmv', 'ts'];
    const files = await invoke<string[]>('dialog_pick_files', {
      title: 'Import Media Files',
      filterName: 'Media Files',
      extensions,
      allowMultiple: true,
    });

    if (!files || files.length === 0) {
      return { canceled: true, importedCount: 0 };
    }

    let count = 0;
    for (const f of files) {
      try {
        await invoke('db_library_add_or_update', { filePath: f });
        count++;
      } catch (err) {
        console.error('[TauriAPI] Failed to add media file to library:', f, err);
      }
    }

    return { canceled: false, importedCount: count };
  },

  removeMedia: async (id: string): Promise<boolean> => {
    return invoke<boolean>('db_library_remove', { id });
  },

  updatePlaybackPosition: async (
    filePath: string,
    position: number,
    duration?: number | null
  ): Promise<boolean> => {
    return invoke<boolean>('db_library_update_position', {
      filePath,
      position,
      duration: duration ?? null,
    });
  },

  // Playlists
  createPlaylist: async (name: string): Promise<Playlist | null> => {
    return invoke<Playlist | null>('db_playlist_create', { name });
  },

  renamePlaylist: async (id: string, name: string): Promise<boolean> => {
    const res = await invoke<Playlist | null>('db_playlist_rename', { id, name });
    return res !== null;
  },

  deletePlaylist: async (id: string): Promise<boolean> => {
    return invoke<boolean>('db_playlist_delete', { id });
  },

  getPlaylists: async (): Promise<Playlist[]> => {
    return invoke<Playlist[]>('db_playlist_get_all');
  },

  getPlaylistDetails: async (id: string): Promise<PlaylistDetails | null> => {
    return invoke<PlaylistDetails | null>('db_playlist_get_details', { id });
  },

  addItemsToPlaylist: async (playlistId: string, mediaIds: string[]): Promise<boolean> => {
    const count = await invoke<number>('db_playlist_add_items', { playlistId, mediaIds });
    return count > 0;
  },

  removeItemFromPlaylist: async (playlistId: string, mediaId: string): Promise<boolean> => {
    return invoke<boolean>('db_playlist_remove_item', { playlistId, mediaId });
  },

  reorderPlaylistItems: async (playlistId: string, mediaIds: string[]): Promise<boolean> => {
    return invoke<boolean>('db_playlist_reorder_items', { playlistId, mediaIds });
  },

  pickFilesForPlaylist: async (playlistId: string): Promise<PickPlaylistFilesResult> => {
    const extensions = ['mp4', 'mkv', 'avi', 'webm', 'mov', 'm4v', 'flv', 'wmv', 'ts'];
    const files = await invoke<string[]>('dialog_pick_files', {
      title: 'Add Media to Playlist',
      filterName: 'Media Files',
      extensions,
      allowMultiple: true,
    });

    if (!files || files.length === 0) {
      return { canceled: true, addedCount: 0 };
    }

    const res = await invoke<{ addedCount: number }>('db_playlist_add_files', {
      playlistId,
      filePaths: files,
    });

    return { canceled: false, addedCount: res.addedCount };
  },

  addFilesToPlaylist: async (
    playlistId: string,
    filePaths: string[]
  ): Promise<{ success: boolean; addedCount: number }> => {
    const res = await invoke<{ addedCount: number }>('db_playlist_add_files', {
      playlistId,
      filePaths,
    });
    return { success: true, addedCount: res.addedCount };
  },

  getPathForFile: (file: File): string => {
    return (file as unknown as { path?: string }).path || file.name;
  },

  // Metadata & Thumbnails
  extractMetadata: async (
    mediaId: string,
    force?: boolean,
    priority?: number
  ): Promise<MediaItem | null> => {
    return invoke<MediaItem | null>('metadata_extract_media', {
      mediaId,
      force: force ?? false,
      priority: priority ?? 0,
    });
  },

  refreshAllThumbnails: async (force?: boolean): Promise<boolean> => {
    return invoke<boolean>('metadata_refresh_all', { force: force ?? false });
  },

  cleanupThumbnails: async (): Promise<void> => {
    await invoke<void>('metadata_cleanup_cache');
  },

  clearThumbnailCache: async (): Promise<boolean> => {
    return invoke<boolean>('metadata_clear_cache');
  },

  getThumbnailStatus: async (): Promise<ThumbnailStatus> => {
    return invoke<ThumbnailStatus>('metadata_get_status');
  },

  // Live Folder-Based Library
  selectLibraryFolder: async (title?: string): Promise<LibraryRootFolder[] | null> => {
    return invoke<LibraryRootFolder[] | null>('select_library_folder', {
      title: title ?? null,
    });
  },

  getLibraryRoots: async (): Promise<LibraryRootFolder[]> => {
    return invoke<LibraryRootFolder[]>('get_library_roots');
  },

  addLibraryRoot: async (path: string, label?: string): Promise<LibraryRootFolder[]> => {
    return invoke<LibraryRootFolder[]>('add_library_root', {
      path,
      label: label ?? null,
    });
  },

  removeLibraryRoot: async (path: string): Promise<LibraryRootFolder[]> => {
    return invoke<LibraryRootFolder[]>('remove_library_root', { path });
  },

  scanLibrary: async (): Promise<LibrarySnapshot> => {
    return invoke<LibrarySnapshot>('scan_library');
  },

  listExplorerDirectory: async (
    dirPath?: string | null
  ): Promise<ExplorerDirectoryListing> => {
    return invoke<ExplorerDirectoryListing>('list_explorer_directory', {
      dirPath: dirPath ?? null,
    });
  },

  hydrateVideoMetadata: async (paths: string[]): Promise<number> => {
    return invoke<number>('hydrate_video_metadata', { paths });
  },

  pruneDeletedLibraryData: async (): Promise<PruneReport> => {
    return invoke<PruneReport>('prune_deleted_library_data');
  },

  // Settings
  getSettings: async (): Promise<Record<string, string>> => {
    return invoke<Record<string, string>>('db_settings_get_all');
  },

  getSystemAccentColor: async (): Promise<string | null> => {
    return null;
  },

  setSetting: async (key: string, value: string): Promise<boolean> => {
    return invoke<boolean>('db_settings_set', { key, value });
  },

  setAllSettings: async (settings: Record<string, string>): Promise<boolean> => {
    const count = await invoke<number>('db_settings_set_all', { settings });
    return count >= 0;
  },

  resetSettings: async (): Promise<boolean> => {
    const count = await invoke<number>('db_settings_reset');
    return count >= 0;
  },

  exportSettingsFile: async (settingsJson: string): Promise<SettingsFileResult> => {
    return invoke<SettingsFileResult>('dialog_export_settings_file', { settingsJson });
  },

  importSettingsFile: async (): Promise<SettingsFileResult> => {
    return invoke<SettingsFileResult>('dialog_import_settings_file');
  },

  // Event Subscriptions
  onPlaybackStatus,
  onFullscreenChange,
  onUserActive,
  onWindowRestored,
  onVideoDoubleClicked,
  onThumbnailStatus,
  onMediaMetadataUpdated,
  onF5Pressed,
  onOverlayStateUpdate,
  onOverlayAction,
  onOverlayInteractionChanged,
  onLibraryMetadataUpdated,
  onLibraryFsChanged,
};

