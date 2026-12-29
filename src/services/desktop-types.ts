// Strict types for Nosved Player Desktop API layer (independent of Electron runtime)

export interface PlaybackStatus {
  mediaState: 'idle' | 'loading' | 'playing' | 'paused' | 'ended' | 'error' | string;
  currentFile: string | null;
  position: number | null;
  duration: number | null;
  paused: boolean;
  volume: number;
  muted: boolean;
  videoWidth?: number | null;
  videoHeight?: number | null;
  fps?: number | null;
  hwdec?: string | null;
  speed?: number;
  error?: string;
}

export interface MediaTrackInfo {
  id: number;
  type: 'video' | 'audio' | 'sub';
  title?: string;
  lang?: string;
  codec?: string;
  selected: boolean;
  isDefault?: boolean;
}

export interface PlayerTracksSnapshot {
  audioTracks: MediaTrackInfo[];
  subtitleTracks: MediaTrackInfo[];
  selectedAudioId: number | string | null;
  selectedSubtitleId: number | string | null;
  subtitlesVisible: boolean;
}

export interface MediaTrackDetail {
  id: number;
  type: string;
  title: string | null;
  lang: string | null;
  codec: string | null;
  selected: boolean;
  isDefault: boolean;
  forced: boolean;
  external: boolean;
  demuxW: number | null;
  demuxH: number | null;
  demuxFps: number | null;
  demuxChannels: string | null;
  demuxSamplerate: number | null;
}

export interface MediaInfoGeneral {
  filename: string | null;
  path: string | null;
  fileFormat: string | null;
  fileSize: number | null;
  duration: number | null;
  isNetworkStream: boolean;
  demuxerCacheDuration: number | null;
}

export interface MediaInfoVideo {
  codec: string | null;
  codecName: string | null;
  width: number | null;
  height: number | null;
  displayWidth: number | null;
  displayHeight: number | null;
  aspect: number | null;
  containerFps: number | null;
  estimatedFps: number | null;
  bitrate: number | null;
  hwdecCurrent: string | null;
  droppedFrames: number | null;
  decoderDroppedFrames: number | null;
}

export interface MediaInfoColor {
  pixelFormat: string | null;
  hwPixelFormat: string | null;
  primaries: string | null;
  gamma: string | null;
  colormatrix: string | null;
  colorlevels: string | null;
  sigPeak: number | null;
  light: string | null;
  hdrFormat: string | null;
}

export interface MediaInfoAudio {
  codec: string | null;
  codecName: string | null;
  bitrate: number | null;
  sampleRate: number | null;
  channels: string | null;
  channelCount: number | null;
  sampleFormat: string | null;
}

export interface MediaInfo {
  loaded: boolean;
  general: MediaInfoGeneral;
  video: MediaInfoVideo;
  color: MediaInfoColor;
  audio: MediaInfoAudio;
  tracks: MediaTrackDetail[];
}

export interface MediaItem {
  id: string;
  filePath: string;
  fileName: string;
  duration: number | null;
  fileSize: number | null;
  lastModified: number | null;
  firstAdded: number;
  lastOpened: number;
  lastPosition: number | null;
  videoWidth?: number | null;
  videoHeight?: number | null;
  isMissing?: boolean;
  videoCodec?: string | null;
  audioCodec?: string | null;
  fps?: number | null;
  thumbnailKey?: string | null;
}

export interface NetworkStreamOptions {
  title?: string;
  ytdlFormat?: string;
  userAgent?: string;
  referrer?: string;
  httpHeaderFields?: string[];
}

export interface YtdlpAvailability {
  available: boolean;
  binary: string | null;
  version: string | null;
}

export interface YtdlpUpdateResult {
  success: boolean;
  binary: string | null;
  previousVersion: string | null;
  currentVersion: string | null;
  updated: boolean;
  message: string;
}

export interface SystemHardwareInfo {
  osName: string;
  osVersion: string;
  osBuild: string;
  osArch: string;
  cpuName: string;
  cpuCores: number;
  totalMemoryMb: number;
  gpuAdapters: string[];
  webviewVersion: string | null;
  appName: string;
  appVersion: string;
  tauriVersion: string;
  identifier: string;
  buildMode: string;
}

export interface RecentStreamEntry {
  url: string;
  title?: string;
  protocol: string;
  lastPlayed: number;
}

export interface Playlist {
  id: string;
  name: string;
  createdAt: number;
  updatedAt: number;
  itemCount?: number;
}

export interface PlaylistItem {
  id: string;
  playlistId: string;
  mediaId: string;
  sortOrder: number;
  addedAt: number;
  media?: MediaItem;
}

export interface PlaylistDetails {
  playlist: Playlist;
  items: PlaylistItem[];
}

export interface OverlaySyncState {
  showOverlay: boolean;
  isPlayerFullscreen?: boolean;
  activePlaylist?: {
    playlistId: string;
    playlistName: string;
    itemCount: number;
    currentIndex: number;
  } | null;
  isLooping?: boolean;
  selectedAudioTrack?: { id: number | string; lang?: string; title?: string } | null;
  selectedSubTrack?: { id: number | string; lang?: string; title?: string } | null;
}

export interface AppInfo {
  name: string;
  version: string;
  isPackaged: boolean;
  platform: string;
  arch: string;
}

export interface SecurityState {
  contextIsolated: boolean;
  nodeIntegrationDisabled: boolean;
  sandboxEnabled: boolean;
}

export interface PingResult {
  status: string;
  timestamp: number;
}

export interface ApiVersion {
  raw: number;
  major: number;
  minor: number;
  formatted: string;
}

export interface PlayerInitResult {
  state: string;
  apiVersion?: ApiVersion;
  error?: string;
}

export interface PlayerStatusResult {
  state: string;
  apiVersion?: ApiVersion;
  error?: string;
}

export interface CaptureFrameResult {
  success: boolean;
  filePath?: string;
  frameNumber?: number;
  error?: string;
}

export interface OpenFileDialogResult {
  canceled: boolean;
  filePath?: string;
  status: PlaybackStatus;
}

export interface SubtitleFileResult {
  canceled: boolean;
  filePath?: string;
  tracks?: PlayerTracksSnapshot;
  error?: string;
}

export interface ImportMediaResult {
  canceled: boolean;
  importedCount: number;
}

export interface PickPlaylistFilesResult {
  canceled: boolean;
  addedCount: number;
}

export interface ThumbnailStatus {
  isGenerating: boolean;
  pendingCount: number;
}

export interface SettingsFileResult {
  canceled: boolean;
  filePath?: string;
  data?: string;
  error?: string;
}

export interface VideoBounds {
  x: number;
  y: number;
  width: number;
  height: number;
  visible?: boolean;
}

export interface DefaultPlayerStatus {
  registered: boolean;
  isDefault: boolean;
  defaultExtensions: string[];
  totalExtensions: number;
  executablePath?: string | null;
}

export interface LiveVideoEntry {
  path: string;
  name: string;
  extension: string;
  parentDir: string;
  rootDir: string;
  relativeDir: string;
  fileSize: number;
  modifiedAt: number;
  metadataReady: boolean;
  duration: number | null;
  width: number | null;
  height: number | null;
  videoCodec: string | null;
  audioCodec: string | null;
  fps: number | null;
  thumbnailKey: string | null;
  thumbnailPath: string | null;
  position: number | null;
  lastPlayedAt: number | null;
  isWatched: boolean;
}

export interface LibraryRootFolder {
  id: string;
  path: string;
  label: string;
  addedAt: number;
  enabled: boolean;
  existsOnDisk: boolean;
  videoCount: number;
  totalSize: number;
}

export interface FolderPreviewVideo {
  path: string;
  thumbnailKey: string | null;
  thumbnailPath: string | null;
}

export interface AllFolderEntry {
  path: string;
  name: string;
  parentPath: string;
  rootPath: string;
  relativePath: string;
  videoCount: number;
  totalSize: number;
  totalDuration: number;
  latestModifiedAt: number;
  previewVideos: FolderPreviewVideo[];
}

export interface ExplorerSubfolderEntry {
  path: string;
  name: string;
  rootPath: string;
  videoCount: number;
  subfolderCount: number;
  totalSize: number;
  latestModifiedAt: number;
  previewThumbnailKey: string | null;
  previewThumbnailPath: string | null;
}

export interface ExplorerBreadcrumb {
  label: string;
  path: string | null;
}

export interface ExplorerDirectoryListing {
  currentPath: string | null;
  breadcrumbs: ExplorerBreadcrumb[];
  subfolders: ExplorerSubfolderEntry[];
  directVideos: LiveVideoEntry[];
}

export interface LibrarySnapshot {
  roots: LibraryRootFolder[];
  videos: LiveVideoEntry[];
  allFolders: AllFolderEntry[];
  scannedAt: number;
}

export interface PruneReport {
  prunedCache: number;
  prunedThumbnails: number;
  prunedHistory: number;
}

export interface LibraryMetadataUpdatedEvent {
  path: string;
  duration: number | null;
  width: number | null;
  height: number | null;
  videoCodec: string | null;
  audioCodec: string | null;
  fps: number | null;
  thumbnailKey: string | null;
  thumbnailPath: string | null;
}

export interface LibraryFsChangedEvent {
  rootPath: string;
  prunedCache: number;
  prunedThumbnails: number;
  timestamp: number;
}

export interface DesktopAPI {
  // Application
  getAppInfo: () => Promise<AppInfo>;
  getSecurityState: () => Promise<SecurityState>;
  getDiagnostics: () => Promise<unknown>;
  getSystemHardwareInfo: () => Promise<SystemHardwareInfo>;
  ping: () => Promise<PingResult>;
  takePendingOpenFile?: () => Promise<string | null>;

  // Player
  testNativeMpv?: () => Promise<{
    success: boolean;
    stage: string;
    apiVersion?: ApiVersion;
    error?: string;
    errorCode?: number;
  }>;
  initializePlayer: () => Promise<PlayerInitResult>;
  getPlayerStatus: () => Promise<PlayerStatusResult>;
  shutdownPlayer: () => Promise<PlayerInitResult>;
  openFileDialog: () => Promise<OpenFileDialogResult>;
  loadFile: (filePath: string) => Promise<PlaybackStatus>;
  loadNetworkStream: (url: string, options?: NetworkStreamOptions) => Promise<PlaybackStatus>;
  checkYtdlpAvailable: () => Promise<YtdlpAvailability>;
  updateYtdlp: () => Promise<YtdlpUpdateResult>;
  play: () => Promise<PlaybackStatus>;
  pause: () => Promise<PlaybackStatus>;
  togglePause: () => Promise<PlaybackStatus>;
  seek: (positionSeconds: number) => Promise<PlaybackStatus>;
  setVolume: (volumePercent: number) => Promise<PlaybackStatus>;
  setMuted: (muted: boolean) => Promise<PlaybackStatus>;
  toggleMute: () => Promise<PlaybackStatus>;
  setVideoBounds: (bounds: VideoBounds) => Promise<{ success: boolean }>;
  getPlaybackStatus: () => Promise<PlaybackStatus>;
  frameStep: () => Promise<PlaybackStatus>;
  frameBackStep: () => Promise<PlaybackStatus>;
  captureFrame: (customDir?: string) => Promise<CaptureFrameResult>;
  setSpeed: (speed: number) => Promise<PlaybackStatus>;
  showItemInFolder: (filePath: string) => Promise<void>;

  // Tracks & Media Info
  getTracks: () => Promise<PlayerTracksSnapshot>;
  getMediaInfo: () => Promise<MediaInfo>;
  setAudioTrack: (trackId: number | string) => Promise<PlayerTracksSnapshot>;
  setSubtitleTrack: (trackId: number | string) => Promise<PlayerTracksSnapshot>;
  setSubtitlesVisible: (visible: boolean) => Promise<PlayerTracksSnapshot>;
  selectSubtitleFile: () => Promise<SubtitleFileResult>;
  setSubtitleDelay: (seconds: number) => Promise<number>;
  setSubtitleFontSize: (size: number) => Promise<number>;
  setSubtitleColor: (color: string) => Promise<string>;
  setAudioDelay: (seconds: number) => Promise<number>;

  // Windows & Title Bar
  toggleFullscreen: () => Promise<boolean>;
  setFullscreen: (fullscreen: boolean) => Promise<boolean>;
  isFullscreen: () => Promise<boolean>;
  setTitleBarTheme: (
    themeMode: string,
    isAmoled?: boolean,
    captionColor?: string,
    textColor?: string
  ) => Promise<boolean>;
  getDefaultPlayerStatus?: () => Promise<DefaultPlayerStatus>;
  registerDefaultPlayer?: () => Promise<DefaultPlayerStatus>;
  openDefaultAppsSettings?: () => Promise<DefaultPlayerStatus>;

  showVideoContextMenu?: (
    items: Array<{
      id: string;
      label: string;
      separator?: boolean;
      disabled?: boolean;
      checked?: boolean;
    }>
  ) => Promise<string | null>;

  // Window Controls
  minimizeWindow?: () => Promise<void>;
  maximizeWindow?: () => Promise<void>;
  unmaximizeWindow?: () => Promise<void>;
  closeWindow?: () => Promise<void>;
  isMaximized?: () => Promise<boolean>;

  // Native Fullscreen Overlay
  setOverlayIgnoreMouse: (ignore: boolean, forward?: boolean) => Promise<boolean>;
  notifyOverlayInteraction: (isInteracting: boolean) => Promise<boolean>;
  syncOverlayState: (state: OverlaySyncState) => Promise<boolean>;
  sendOverlayAction: (action: string, data?: unknown) => Promise<boolean>;
  sendOverlayActivity: () => Promise<boolean>;

  // Media Library
  getLibrary: () => Promise<MediaItem[]>;
  getRecent: (limit?: number) => Promise<MediaItem[]>;
  importMediaFiles: () => Promise<ImportMediaResult>;
  removeMedia: (id: string) => Promise<boolean>;
  updatePlaybackPosition: (filePath: string, position: number, duration?: number | null) => Promise<boolean>;

  // Live Folder-Based Library
  selectLibraryFolder?: (title?: string) => Promise<LibraryRootFolder[] | null>;
  getLibraryRoots?: () => Promise<LibraryRootFolder[]>;
  addLibraryRoot?: (path: string, label?: string) => Promise<LibraryRootFolder[]>;
  removeLibraryRoot?: (path: string) => Promise<LibraryRootFolder[]>;
  scanLibrary?: () => Promise<LibrarySnapshot>;
  listExplorerDirectory?: (dirPath?: string | null) => Promise<ExplorerDirectoryListing>;
  hydrateVideoMetadata?: (paths: string[]) => Promise<number>;
  pruneDeletedLibraryData?: () => Promise<PruneReport>;

  // Playlists
  createPlaylist: (name: string) => Promise<Playlist | null>;
  renamePlaylist: (id: string, name: string) => Promise<boolean>;
  deletePlaylist: (id: string) => Promise<boolean>;
  getPlaylists: () => Promise<Playlist[]>;
  getPlaylistDetails: (id: string) => Promise<PlaylistDetails | null>;
  addItemsToPlaylist: (playlistId: string, mediaIds: string[]) => Promise<boolean>;
  removeItemFromPlaylist: (playlistId: string, mediaId: string) => Promise<boolean>;
  reorderPlaylistItems: (playlistId: string, mediaIds: string[]) => Promise<boolean>;
  pickFilesForPlaylist: (playlistId: string) => Promise<PickPlaylistFilesResult>;
  addFilesToPlaylist: (playlistId: string, filePaths: string[]) => Promise<{ success: boolean; addedCount: number }>;
  getPathForFile: (file: File) => string;

  // Metadata & Thumbnails
  extractMetadata: (mediaId: string, force?: boolean, priority?: number) => Promise<MediaItem | null>;
  refreshAllThumbnails: (force?: boolean) => Promise<boolean>;
  cleanupThumbnails: () => Promise<void>;
  clearThumbnailCache: () => Promise<boolean>;
  getThumbnailStatus: () => Promise<ThumbnailStatus>;

  // Settings
  getSettings: () => Promise<Record<string, string>>;
  getSystemAccentColor: () => Promise<string | null>;
  setSetting: (key: string, value: string) => Promise<boolean>;
  setAllSettings: (settings: Record<string, string>) => Promise<boolean>;
  resetSettings: () => Promise<boolean>;
  exportSettingsFile: (settingsJson: string) => Promise<SettingsFileResult>;
  importSettingsFile: () => Promise<SettingsFileResult>;

  // Event Subscriptions
  onPlaybackStatus: (callback: (status: PlaybackStatus) => void) => () => void;
  onFullscreenChange: (callback: (fullscreen: boolean) => void) => () => void;
  onUserActive: (callback: () => void) => () => void;
  onWindowRestored: (callback: () => void) => () => void;
  onVideoDoubleClicked: (callback: () => void) => () => void;
  onThumbnailStatus: (callback: (status: ThumbnailStatus) => void) => () => void;
  onMediaMetadataUpdated: (callback: (media: MediaItem) => void) => () => void;
  onF5Pressed: (callback: () => void) => () => void;
  onOverlayStateUpdate: (callback: (state: OverlaySyncState) => void) => () => void;
  onOverlayAction: (callback: (action: string, data?: unknown) => void) => () => void;
  onOverlayInteractionChanged: (callback: (isInteracting: boolean) => void) => () => void;
  onLibraryMetadataUpdated?: (callback: (event: LibraryMetadataUpdatedEvent) => void) => () => void;
  onLibraryFsChanged?: (callback: (event: LibraryFsChangedEvent) => void) => () => void;
}

