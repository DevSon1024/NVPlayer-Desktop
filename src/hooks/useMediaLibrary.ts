import { useState, useCallback, useEffect, useMemo, useRef } from 'react';
import type {
  AllFolderEntry,
  ExplorerDirectoryListing,
  LibraryRootFolder,
  LiveVideoEntry,
  MediaItem,
} from '../services/desktop-types';
import { desktopAPI } from '../services/desktop-api';

export function liveVideoToMediaItem(v: LiveVideoEntry): MediaItem {
  return {
    id: v.path,
    filePath: v.path,
    fileName: v.name,
    duration: v.duration,
    fileSize: v.fileSize,
    lastModified: v.modifiedAt,
    firstAdded: v.modifiedAt,
    lastOpened: v.lastPlayedAt ?? 0,
    lastPosition: v.position,
    videoWidth: v.width,
    videoHeight: v.height,
    isMissing: false,
    videoCodec: v.videoCodec,
    audioCodec: v.audioCodec,
    fps: v.fps,
    thumbnailKey: v.thumbnailKey,
  };
}

export function useMediaLibrary(activeTab: string) {
  const [roots, setRoots] = useState<LibraryRootFolder[]>([]);
  const [liveVideos, setLiveVideos] = useState<LiveVideoEntry[]>([]);
  const [allFolders, setAllFolders] = useState<AllFolderEntry[]>([]);
  const [legacyLibraryItems, setLegacyLibraryItems] = useState<MediaItem[]>([]);
  const [recentItems, setRecentItems] = useState<MediaItem[]>([]);
  const [refreshVersion, setRefreshVersion] = useState<number>(0);
  const [isScanning, setIsScanning] = useState<boolean>(false);
  const [lastScannedAt, setLastScannedAt] = useState<number | null>(null);

  const pendingHydratePathsRef = useRef<Set<string>>(new Set());
  const hydrateTimerRef = useRef<number | null>(null);
  const lastFocusScanRef = useRef<number>(0);
  const fsDebounceTimerRef = useRef<number | null>(null);

  const refreshLibrary = useCallback(async (force = false) => {
    try {
      if (force) {
        setRefreshVersion((v) => v + 1);
      }
      if (desktopAPI.scanLibrary) {
        setIsScanning(true);
        const snap = await desktopAPI.scanLibrary();
        setRoots(snap.roots);
        setLiveVideos(snap.videos);
        setAllFolders(snap.allFolders);
        setLastScannedAt(snap.scannedAt);
        return;
      }
      const items = await desktopAPI.getLibrary();
      setLegacyLibraryItems(items);
    } catch (err) {
      console.error('Failed to scan live library:', err);
    } finally {
      setIsScanning(false);
    }
  }, []);

  const refreshRecent = useCallback(async () => {
    try {
      const items = await desktopAPI.getRecent(50);
      setRecentItems(items);
    } catch (err) {
      console.error('Failed to fetch recent history:', err);
    }
  }, []);

  const handleRefreshAll = useCallback(async () => {
    setRefreshVersion((v) => v + 1);
    await refreshLibrary(true);
    await refreshRecent();
  }, [refreshLibrary, refreshRecent]);

  const selectFolder = useCallback(async (): Promise<LibraryRootFolder[] | null> => {
    if (!desktopAPI.selectLibraryFolder) return null;
    const updatedRoots = await desktopAPI.selectLibraryFolder('Select Video Library Folder');
    if (updatedRoots) {
      await refreshLibrary();
    }
    return updatedRoots;
  }, [refreshLibrary]);

  const addRootFolder = useCallback(
    async (path: string, label?: string): Promise<LibraryRootFolder[]> => {
      if (!desktopAPI.addLibraryRoot) return roots;
      const updated = await desktopAPI.addLibraryRoot(path, label);
      await refreshLibrary();
      return updated;
    },
    [refreshLibrary, roots]
  );

  const removeRootFolder = useCallback(
    async (path: string): Promise<LibraryRootFolder[]> => {
      if (!desktopAPI.removeLibraryRoot) return roots;
      const updated = await desktopAPI.removeLibraryRoot(path);
      await refreshLibrary();
      await refreshRecent();
      return updated;
    },
    [refreshLibrary, refreshRecent, roots]
  );

  const getExplorerDirectory = useCallback(
    async (dirPath?: string | null): Promise<ExplorerDirectoryListing> => {
      if (desktopAPI.listExplorerDirectory) {
        return desktopAPI.listExplorerDirectory(dirPath ?? null);
      }
      return {
        currentPath: null,
        breadcrumbs: [{ label: 'Library', path: null }],
        subfolders: [],
        directVideos: [],
      };
    },
    []
  );

  const requestMetadataHydration = useCallback((paths: string[]) => {
    if (!desktopAPI.hydrateVideoMetadata || paths.length === 0) return;
    for (const p of paths) {
      if (p) pendingHydratePathsRef.current.add(p);
    }
    if (hydrateTimerRef.current !== null) return;
    hydrateTimerRef.current = window.setTimeout(() => {
      hydrateTimerRef.current = null;
      const batch = Array.from(pendingHydratePathsRef.current).slice(0, 24);
      for (const p of batch) {
        pendingHydratePathsRef.current.delete(p);
      }
      if (batch.length > 0) {
        desktopAPI.hydrateVideoMetadata?.(batch).catch(() => {});
      }
      if (pendingHydratePathsRef.current.size > 0) {
        requestMetadataHydration([]);
      }
    }, 80);
  }, []);

  const resetWatchProgress = useCallback(
    async (filePath: string) => {
      try {
        await desktopAPI.updatePlaybackPosition(filePath, 0, null);
        setLiveVideos((prev) =>
          prev.map((v) =>
            v.path.toLowerCase() === filePath.toLowerCase()
              ? { ...v, position: 0, isWatched: false }
              : v
          )
        );
        await refreshRecent();
      } catch (err) {
        console.error('Failed to reset watch progress:', err);
      }
    },
    [refreshRecent]
  );

  const handleRemoveMedia = async (id: string, e: React.MouseEvent) => {
    e.stopPropagation();
    try {
      await desktopAPI.removeMedia(id);
      if (activeTab === 'library' || activeTab === 'home') {
        await refreshLibrary();
      }
      if (activeTab === 'recent' || activeTab === 'home') {
        await refreshRecent();
      }
    } catch (err) {
      console.error('Failed to remove media from library:', err);
    }
  };

  useEffect(() => {
    refreshLibrary();
    refreshRecent();
  }, [refreshLibrary, refreshRecent]);

  // Patch individual live videos & folder previews in place on lazy metadata updates
  useEffect(() => {
    const unsubLive = desktopAPI.onLibraryMetadataUpdated?.((ev) => {
      const targetLower = ev.path.toLowerCase();
      setLiveVideos((prev) =>
        prev.map((v) =>
          v.path.toLowerCase() === targetLower
            ? {
                ...v,
                metadataReady: true,
                duration: ev.duration ?? v.duration,
                width: ev.width ?? v.width,
                height: ev.height ?? v.height,
                videoCodec: ev.videoCodec ?? v.videoCodec,
                audioCodec: ev.audioCodec ?? v.audioCodec,
                fps: ev.fps ?? v.fps,
                thumbnailKey: ev.thumbnailKey ?? v.thumbnailKey,
                thumbnailPath: ev.thumbnailPath ?? v.thumbnailPath,
              }
            : v
        )
      );
      setAllFolders((prev) =>
        prev.map((folder) => {
          const hasMatch = folder.previewVideos.some(
            (pv) => pv.path.toLowerCase() === targetLower
          );
          if (!hasMatch) return folder;
          return {
            ...folder,
            previewVideos: folder.previewVideos.map((pv) =>
              pv.path.toLowerCase() === targetLower
                ? {
                    ...pv,
                    thumbnailKey: ev.thumbnailKey ?? pv.thumbnailKey,
                    thumbnailPath: ev.thumbnailPath ?? pv.thumbnailPath,
                  }
                : pv
            ),
          };
        })
      );
    });

    const unsubLegacy = desktopAPI.onMediaMetadataUpdated((updated) => {
      setLegacyLibraryItems((prev) =>
        prev.map((item) => (item.id === updated.id ? { ...item, ...updated } : item))
      );
      setRecentItems((prev) =>
        prev.map((item) => (item.id === updated.id ? { ...item, ...updated } : item))
      );
    });

    return () => {
      unsubLive?.();
      unsubLegacy();
    };
  }, []);

  // Auto-rescan on filesystem watcher changes (debounced)
  useEffect(() => {
    const unsubFs = desktopAPI.onLibraryFsChanged?.(() => {
      if (fsDebounceTimerRef.current !== null) {
        window.clearTimeout(fsDebounceTimerRef.current);
      }
      fsDebounceTimerRef.current = window.setTimeout(() => {
        fsDebounceTimerRef.current = null;
        refreshLibrary();
        refreshRecent();
      }, 280);
    });

    return () => {
      unsubFs?.();
      if (fsDebounceTimerRef.current !== null) {
        window.clearTimeout(fsDebounceTimerRef.current);
      }
    };
  }, [refreshLibrary, refreshRecent]);

  // Auto-rescan on window focus (at most once every 5s when returning from Windows Explorer)
  useEffect(() => {
    const handleFocus = () => {
      const now = Date.now();
      if (now - lastFocusScanRef.current < 5000) return;
      lastFocusScanRef.current = now;
      refreshLibrary();
    };
    window.addEventListener('focus', handleFocus);
    return () => window.removeEventListener('focus', handleFocus);
  }, [refreshLibrary]);

  useEffect(() => {
    if (activeTab === 'home') {
      refreshRecent();
      refreshLibrary();
    } else if (activeTab === 'library') {
      refreshLibrary();
    } else if (activeTab === 'recent') {
      refreshRecent();
    }
  }, [activeTab, refreshLibrary, refreshRecent]);

  useEffect(() => {
    return () => {
      if (hydrateTimerRef.current !== null) {
        window.clearTimeout(hydrateTimerRef.current);
      }
    };
  }, []);

  const libraryItems = useMemo(() => {
    if (desktopAPI.scanLibrary) {
      return liveVideos.map(liveVideoToMediaItem);
    }
    return legacyLibraryItems;
  }, [liveVideos, legacyLibraryItems]);

  const mergedRecentItems = useMemo(() => {
    const byPath = new Map<string, MediaItem>();
    for (const item of recentItems) {
      if (!item.isMissing) {
        byPath.set(item.filePath.toLowerCase(), item);
      }
    }
    for (const v of liveVideos) {
      if (v.lastPlayedAt && v.lastPlayedAt > 0) {
        const key = v.path.toLowerCase();
        const existing = byPath.get(key);
        const liveItem = liveVideoToMediaItem(v);
        if (!existing) {
          byPath.set(key, liveItem);
        } else if (v.lastPlayedAt >= existing.lastOpened) {
          byPath.set(key, {
            ...existing,
            ...liveItem,
            id: existing.id,
          });
        }
      }
    }
    return Array.from(byPath.values()).sort((a, b) => b.lastOpened - a.lastOpened);
  }, [recentItems, liveVideos]);

  return {
    roots,
    liveVideos,
    allFolders,
    isScanning,
    lastScannedAt,
    libraryItems,
    recentItems: mergedRecentItems,
    refreshVersion,
    setRecentItems,
    refreshLibrary,
    refreshRecent,
    handleRefreshAll,
    handleRemoveMedia,
    selectFolder,
    addRootFolder,
    removeRootFolder,
    getExplorerDirectory,
    requestMetadataHydration,
    resetWatchProgress,
  };
}
