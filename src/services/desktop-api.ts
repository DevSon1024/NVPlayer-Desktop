// Unified desktop API access layer for Nosved Player Desktop
import type { DesktopAPI } from './desktop-types';
import { tauriDesktopAPI } from './tauri-api';
import { isTauriEnvironment } from './desktop-events';

function createElectronAdapter(): DesktopAPI {
  const electronApi = typeof window !== 'undefined' ? window.nosvedAPI : undefined;

  if (!electronApi) {
    return tauriDesktopAPI;
  }

  return {
    // Application
    getAppInfo: () => electronApi.getAppInfo(),
    getSecurityState: () => electronApi.getSecurityState(),
    getDiagnostics: () => electronApi.getAppInfo(),
    ping: () => electronApi.ping(),

    // Player
    testNativeMpv: electronApi.testNativeMpv,
    initializePlayer: () => electronApi.initializePlayer(),
    getPlayerStatus: () => electronApi.getPlayerStatus(),
    shutdownPlayer: () => electronApi.shutdownPlayer(),
    openFileDialog: () => electronApi.openFileDialog(),
    loadFile: (filePath: string) => electronApi.loadFile(filePath),
    play: () => electronApi.play(),
    pause: () => electronApi.pause(),
    togglePause: () => electronApi.togglePause(),
    seek: (positionSeconds: number) => electronApi.seek(positionSeconds),
    setVolume: (volumePercent: number) => electronApi.setVolume(volumePercent),
    setMuted: (muted: boolean) => electronApi.setMuted(muted),
    toggleMute: () => electronApi.toggleMute(),
    setVideoBounds: (bounds) => electronApi.setVideoBounds(bounds),
    getPlaybackStatus: () => electronApi.getPlaybackStatus(),
    frameStep: () => electronApi.frameStep(),
    frameBackStep: () => electronApi.frameBackStep(),
    captureFrame: (customDir?: string) => electronApi.captureFrame(customDir),
    setSpeed: (speed: number) => electronApi.setSpeed(speed),
    showItemInFolder: (filePath: string) => electronApi.showItemInFolder(filePath),

    // Tracks
    getTracks: () => electronApi.getTracks(),
    setAudioTrack: (trackId) => electronApi.setAudioTrack(trackId),
    setSubtitleTrack: (trackId) => electronApi.setSubtitleTrack(trackId),
    setSubtitlesVisible: (visible) => electronApi.setSubtitlesVisible(visible),
    selectSubtitleFile: () => electronApi.selectSubtitleFile(),
    setSubtitleDelay: (seconds) => electronApi.setSubtitleDelay(seconds),
    setSubtitleFontSize: (size) => electronApi.setSubtitleFontSize(size),
    setSubtitleColor: (color) => electronApi.setSubtitleColor(color),
    setAudioDelay: (seconds) => electronApi.setAudioDelay(seconds),

    // Windows & Title Bar
    toggleFullscreen: () => electronApi.toggleFullscreen(),
    setFullscreen: (fullscreen) => electronApi.setFullscreen(fullscreen),
    isFullscreen: () => electronApi.isFullscreen(),
    setTitleBarTheme: (themeMode, isAmoled) => electronApi.setTitleBarTheme(themeMode, isAmoled),

    // Native Fullscreen Overlay
    setOverlayIgnoreMouse: (ignore, forward) => electronApi.setOverlayIgnoreMouse(ignore, forward),
    notifyOverlayInteraction: (isInteracting) => electronApi.notifyOverlayInteraction(isInteracting),
    syncOverlayState: (state) => electronApi.syncOverlayState(state),
    sendOverlayAction: (action, data) => electronApi.sendOverlayAction(action, data),
    sendOverlayActivity: () => electronApi.sendOverlayActivity(),

    // Media Library
    getLibrary: () => electronApi.getLibrary(),
    getRecent: (limit) => electronApi.getRecent(limit),
    importMediaFiles: () => electronApi.importMediaFiles(),
    removeMedia: (id) => electronApi.removeMedia(id),
    updatePlaybackPosition: (filePath, position, duration) =>
      electronApi.updatePlaybackPosition(filePath, position, duration),

    // Playlists
    createPlaylist: (name) => electronApi.createPlaylist(name),
    renamePlaylist: (id, name) => electronApi.renamePlaylist(id, name),
    deletePlaylist: (id) => electronApi.deletePlaylist(id),
    getPlaylists: () => electronApi.getPlaylists(),
    getPlaylistDetails: (id) => electronApi.getPlaylistDetails(id),
    addItemsToPlaylist: (playlistId, mediaIds) =>
      electronApi.addItemsToPlaylist(playlistId, mediaIds),
    removeItemFromPlaylist: (playlistId, mediaId) =>
      electronApi.removeItemFromPlaylist(playlistId, mediaId),
    reorderPlaylistItems: (playlistId, mediaIds) =>
      electronApi.reorderPlaylistItems(playlistId, mediaIds),
    pickFilesForPlaylist: (playlistId) => electronApi.pickFilesForPlaylist(playlistId),
    addFilesToPlaylist: (playlistId, filePaths) =>
      electronApi.addFilesToPlaylist(playlistId, filePaths),
    getPathForFile: (file) => electronApi.getPathForFile(file),

    // Metadata & Thumbnails
    extractMetadata: (mediaId, force, priority) =>
      electronApi.extractMetadata(mediaId, force, priority),
    refreshAllThumbnails: (force) => electronApi.refreshAllThumbnails(force),
    cleanupThumbnails: () => electronApi.cleanupThumbnails(),
    clearThumbnailCache: () => electronApi.clearThumbnailCache(),
    getThumbnailStatus: () => electronApi.getThumbnailStatus(),

    // Settings
    getSettings: () => electronApi.getSettings(),
    getSystemAccentColor: () => electronApi.getSystemAccentColor(),
    setSetting: (key, value) => electronApi.setSetting(key, value),
    setAllSettings: (settings) => electronApi.setAllSettings(settings),
    resetSettings: () => electronApi.resetSettings(),
    exportSettingsFile: (settingsJson) => electronApi.exportSettingsFile(settingsJson),
    importSettingsFile: () => electronApi.importSettingsFile(),

    // Event Subscriptions
    onPlaybackStatus: (cb) => electronApi.onPlaybackStatus(cb),
    onFullscreenChange: (cb) => electronApi.onFullscreenChange(cb),
    onUserActive: (cb) => electronApi.onUserActive(cb),
    onWindowRestored: (cb) => electronApi.onWindowRestored(cb),
    onVideoDoubleClicked: (cb) => electronApi.onVideoDoubleClicked(cb),
    onThumbnailStatus: (cb) => electronApi.onThumbnailStatus(cb),
    onMediaMetadataUpdated: (cb) => electronApi.onMediaMetadataUpdated(cb),
    onF5Pressed: (cb) => electronApi.onF5Pressed(cb),
    onOverlayStateUpdate: (cb) => electronApi.onOverlayStateUpdate(cb),
    onOverlayAction: (cb) => electronApi.onOverlayAction(cb),
    onOverlayInteractionChanged: (cb) => electronApi.onOverlayInteractionChanged(cb),
  };
}

let activeApiInstance: DesktopAPI | null = null;

export function getDesktopAPI(): DesktopAPI {
  if (activeApiInstance) {
    return activeApiInstance;
  }

  if (isTauriEnvironment()) {
    activeApiInstance = tauriDesktopAPI;
    // Expose on window.nosvedAPI for seamless backward compatibility
    if (typeof window !== 'undefined' && !window.nosvedAPI) {
      window.nosvedAPI = activeApiInstance as unknown as typeof window.nosvedAPI;
    }
  } else {
    activeApiInstance = createElectronAdapter();
  }

  return activeApiInstance;
}

export const desktopAPI: DesktopAPI = getDesktopAPI();

