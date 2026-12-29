import React, { useEffect, useMemo, useRef, useState } from 'react';
import { Folder, Loader2 } from 'lucide-react';
import type {
  ExplorerDirectoryListing,
  LibraryRootFolder,
  LiveVideoEntry,
  MediaItem,
} from '../../services/desktop-types';
import type { LibrarySortOption } from '../../types/settings';
import { liveVideoToMediaItem } from '../../hooks/useMediaLibrary';
import { handleMediaGridKeyDown } from '../../utils/mediaNavigation';
import { ExplorerPathStrip } from './ExplorerPathStrip';
import { FolderCard } from './FolderCard';
import { LiveVideoCard } from './LiveVideoCard';

interface ExplorerPanelProps {
  roots: LibraryRootFolder[];
  currentPath: string | null;
  searchQuery: string;
  sortBy: LibrarySortOption;
  layoutMode: 'grid' | 'list';
  showThumbnails: boolean;
  selectedMediaId: string | null;
  currentPlayingFile: string | null;
  lastScannedAt: number | null;
  refreshVersion?: number;
  getExplorerDirectory: (dirPath?: string | null) => Promise<ExplorerDirectoryListing>;
  onNavigateFolder: (dirPath: string | null) => void;
  onSelectMedia: (item: MediaItem | null) => void;
  onOpenVideo: (video: LiveVideoEntry, queue: LiveVideoEntry[]) => void;
  onAddToPlaylist: (item: MediaItem) => void;
  onVideoContextMenu: (e: React.MouseEvent, video: LiveVideoEntry) => void;
  onFolderContextMenu: (e: React.MouseEvent, folderPath: string, folderName: string, isRoot: boolean) => void;
  onRequestHydrate: (paths: string[]) => void;
}

export function sortLiveVideos(videos: LiveVideoEntry[], sortBy: LibrarySortOption): LiveVideoEntry[] {
  const copy = videos.slice();
  copy.sort((a, b) => {
    switch (sortBy) {
      case 'name-asc':
        return a.name.toLowerCase().localeCompare(b.name.toLowerCase());
      case 'name-desc':
        return b.name.toLowerCase().localeCompare(a.name.toLowerCase());
      case 'duration-desc':
        return (b.duration ?? 0) - (a.duration ?? 0);
      case 'size-desc':
        return b.fileSize - a.fileSize;
      case 'unwatched-first': {
        const aScore = a.isWatched ? 2 : a.position && a.position > 5 ? 1 : 0;
        const bScore = b.isWatched ? 2 : b.position && b.position > 5 ? 1 : 0;
        if (aScore !== bScore) return aScore - bScore;
        return b.modifiedAt - a.modifiedAt;
      }
      case 'date-desc':
      default:
        return b.modifiedAt - a.modifiedAt || a.name.toLowerCase().localeCompare(b.name.toLowerCase());
    }
  });
  return copy;
}

export const ExplorerPanel: React.FC<ExplorerPanelProps> = React.memo(({
  roots,
  currentPath,
  searchQuery,
  sortBy,
  layoutMode,
  showThumbnails,
  selectedMediaId,
  currentPlayingFile,
  lastScannedAt,
  refreshVersion,
  getExplorerDirectory,
  onNavigateFolder,
  onSelectMedia,
  onOpenVideo,
  onAddToPlaylist,
  onVideoContextMenu,
  onFolderContextMenu,
  onRequestHydrate,
}) => {
  const [listing, setListing] = useState<ExplorerDirectoryListing | null>(null);
  const [isLoading, setIsLoading] = useState(false);
  const explicitRootRef = useRef(false);

  const effectivePath = useMemo(() => {
    if (currentPath) return currentPath;
    if (!explicitRootRef.current && roots.length === 1 && roots[0]?.existsOnDisk) {
      return roots[0].path;
    }
    return null;
  }, [currentPath, roots]);

  useEffect(() => {
    let cancelled = false;
    setIsLoading(true);
    getExplorerDirectory(effectivePath)
      .then((res) => {
        if (!cancelled) {
          setListing(res);
        }
      })
      .catch((err) => {
        console.error('Failed to list explorer directory:', err);
      })
      .finally(() => {
        if (!cancelled) setIsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [effectivePath, lastScannedAt, getExplorerDirectory]);

  const queryLower = searchQuery.trim().toLowerCase();

  const filteredSubfolders = useMemo(() => {
    const subs = listing?.subfolders ?? [];
    if (!queryLower) return subs;
    return subs.filter((sf) => sf.name.toLowerCase().includes(queryLower));
  }, [listing, queryLower]);

  const sortedVideos = useMemo(() => {
    const vids = listing?.directVideos ?? [];
    const filtered = queryLower
      ? vids.filter((v) => v.name.toLowerCase().includes(queryLower))
      : vids;
    return sortLiveVideos(filtered, sortBy);
  }, [listing, queryLower, sortBy]);

  const mediaItems = useMemo(() => sortedVideos.map(liveVideoToMediaItem), [sortedVideos]);

  const rootPathSet = useMemo(
    () => new Set(roots.map((r) => r.path.toLowerCase())),
    [roots]
  );

  const handleBreadcrumbNavigate = (targetPath: string | null) => {
    explicitRootRef.current = targetPath === null;
    onNavigateFolder(targetPath);
  };

  return (
    <div className="flex flex-col gap-5">
      <ExplorerPathStrip
        breadcrumbs={listing?.breadcrumbs ?? [{ label: 'Library', path: null }]}
        currentPath={listing?.currentPath ?? effectivePath}
        onNavigate={handleBreadcrumbNavigate}
      />

      {isLoading && !listing ? (
        <div className="flex items-center justify-center gap-2 py-12 text-xs text-muted-foreground">
          <Loader2 size={16} className="animate-spin text-primary" />
          <span>Reading directory...</span>
        </div>
      ) : filteredSubfolders.length === 0 && sortedVideos.length === 0 ? (
        <div className="flex flex-col items-center justify-center gap-3 py-14 text-center text-muted-foreground">
          <Folder size={38} className="opacity-45" />
          <p className="text-sm font-semibold text-foreground">This folder is empty</p>
          <p className="text-xs max-w-sm">
            No matching subfolders or video files were found in this directory.
          </p>
        </div>
      ) : (
        <>
          {/* Subfolders Section */}
          {filteredSubfolders.length > 0 && (
            <div className="flex flex-col gap-2.5">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  Folders ({filteredSubfolders.length})
                </span>
              </div>
              <div
                className={
                  layoutMode === 'grid'
                    ? 'fluid-media-grid'
                    : 'flex flex-col gap-2'
                }
              >
                {filteredSubfolders.map((sf) => {
                  const isRoot = rootPathSet.has(sf.path.toLowerCase());
                  return (
                    <FolderCard
                      key={sf.path}
                      name={sf.name}
                      path={sf.path}
                      videoCount={sf.videoCount}
                      subfolderCount={sf.subfolderCount}
                      totalSize={sf.totalSize}
                      previewVideos={
                        sf.previewThumbnailKey
                          ? [
                              {
                                path: sf.path,
                                thumbnailKey: sf.previewThumbnailKey,
                                thumbnailPath: sf.previewThumbnailPath,
                              },
                            ]
                          : []
                      }
                      layoutMode={layoutMode}
                      showThumbnails={showThumbnails}
                      isRoot={isRoot}
                      onOpen={() => {
                        explicitRootRef.current = false;
                        onNavigateFolder(sf.path);
                      }}
                      onContextMenu={(e) => onFolderContextMenu(e, sf.path, sf.name, isRoot)}
                    />
                  );
                })}
              </div>
            </div>
          )}

          {/* Direct Videos Section */}
          {sortedVideos.length > 0 && (
            <div className="flex flex-col gap-2.5">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  Videos ({sortedVideos.length})
                </span>
              </div>
              <div
                data-media-nav-container="true"
                className={
                  layoutMode === 'grid'
                    ? 'fluid-media-grid'
                    : 'flex flex-col gap-2'
                }
              >
                {sortedVideos.map((video, idx) => {
                  const item = mediaItems[idx];
                  if (!item) return null;
                  const isPlaying =
                    Boolean(currentPlayingFile) &&
                    currentPlayingFile!.toLowerCase() === video.path.toLowerCase();
                  return (
                    <LiveVideoCard
                      key={video.path}
                      video={video}
                      layoutMode={layoutMode}
                      showThumbnails={showThumbnails}
                      isSelected={selectedMediaId === item.id}
                      isCurrentlyPlaying={isPlaying}
                      refreshVersion={refreshVersion}
                      onSelect={() => onSelectMedia(item)}
                      onOpen={() => onOpenVideo(video, sortedVideos)}
                      onAddToPlaylist={(e) => {
                        e.stopPropagation();
                        onAddToPlaylist(item);
                      }}
                      onContextMenu={(e) => onVideoContextMenu(e, video)}
                      onRequestHydrate={(p) => onRequestHydrate([p])}
                      onKeyDown={(e) =>
                        handleMediaGridKeyDown(
                          e,
                          mediaItems,
                          idx,
                          (next) => onSelectMedia(next),
                          () => onOpenVideo(video, sortedVideos)
                        )
                      }
                    />
                  );
                })}
              </div>
            </div>
          )}
        </>
      )}
    </div>
  );
});
