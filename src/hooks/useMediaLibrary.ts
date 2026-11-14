import { useState, useCallback, useEffect } from 'react';
import type { MediaItem } from '../services/desktop-types';
import { desktopAPI } from '../services/desktop-api';

export function useMediaLibrary(activeTab: string) {
  const [libraryItems, setLibraryItems] = useState<MediaItem[]>([]);
  const [recentItems, setRecentItems] = useState<MediaItem[]>([]);
  const [refreshVersion, setRefreshVersion] = useState<number>(0);

  const refreshLibrary = useCallback(async (force = false) => {
    try {
      if (force) {
        setRefreshVersion((v) => v + 1);
      }
      const items = await desktopAPI.getLibrary();
      setLibraryItems(items);

      if (force) {
        desktopAPI.refreshAllThumbnails(true).catch(() => {});
      } else {
        // Enqueue background extraction only for missing thumbnails without blocking
        for (const item of items) {
          if (!item.thumbnailKey && !item.isMissing) {
            desktopAPI.extractMetadata(item.id, false, 2).catch(() => {});
          }
        }
      }
    } catch (err) {
      console.error('Failed to fetch library:', err);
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

  const handleImportFiles = async () => {
    try {
      const res = await desktopAPI.importMediaFiles();
      if (!res.canceled && res.importedCount > 0) {
        await refreshLibrary();
      }
    } catch (err) {
      console.error('Failed to import files:', err);
    }
  };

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

  useEffect(() => {
    const unsub = desktopAPI.onMediaMetadataUpdated((updated) => {
      setLibraryItems((prev) =>
        prev.map((item) => (item.id === updated.id ? { ...item, ...updated } : item))
      );
      setRecentItems((prev) =>
        prev.map((item) => (item.id === updated.id ? { ...item, ...updated } : item))
      );
    });
    return unsub;
  }, []);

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

  return {
    libraryItems,
    recentItems,
    refreshVersion,
    setLibraryItems,
    setRecentItems,
    refreshLibrary,
    refreshRecent,
    handleRefreshAll,
    handleImportFiles,
    handleRemoveMedia,
  };
}
