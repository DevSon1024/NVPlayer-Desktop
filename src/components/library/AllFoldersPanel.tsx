import React, { useMemo } from 'react';
import { ArrowLeft, Folder, Play } from 'lucide-react';
import type {
  AllFolderEntry,
  LibraryRootFolder,
  LiveVideoEntry,
  MediaItem,
} from '../../services/desktop-types';
import type { LibrarySortBy, LibrarySortOrder } from '../../types/settings';
import { liveVideoToMediaItem } from '../../hooks/useMediaLibrary';
import { handleMediaGridKeyDown } from '../../utils/mediaNavigation';
import { formatBytes, formatTime } from '../../utils/formatters';
import { FolderCard } from './FolderCard';
import { LiveVideoCard } from './LiveVideoCard';
import { sortLiveVideos } from './ExplorerPanel';

interface AllFoldersPanelProps {
  allFolders: AllFolderEntry[];
  allVideos: LiveVideoEntry[];
  roots: LibraryRootFolder[];
  openedFolderPath: string | null;
  searchQuery: string;
  sortBy: LibrarySortBy;
  sortOrder: LibrarySortOrder;
  layoutMode: 'grid' | 'list';
  showThumbnails: boolean;
  selectedMediaId: string | null;
  currentPlayingFile: string | null;
  refreshVersion?: number;
  onOpenFolder: (folderPath: string | null) => void;
  onSelectMedia: (item: MediaItem | null) => void;
  onOpenVideo: (video: LiveVideoEntry, queue: LiveVideoEntry[]) => void;
  onAddToPlaylist: (item: MediaItem) => void;
  onVideoContextMenu: (e: React.MouseEvent, video: LiveVideoEntry) => void;
  onFolderContextMenu: (e: React.MouseEvent, folderPath: string, folderName: string, isRoot: boolean) => void;
  onRequestHydrate: (paths: string[]) => void;
}

export const AllFoldersPanel: React.FC<AllFoldersPanelProps> = React.memo(({
  allFolders,
  allVideos,
  roots,
  openedFolderPath,
  searchQuery,
  sortBy,
  sortOrder,
  layoutMode,
  showThumbnails,
  selectedMediaId,
  currentPlayingFile,
  refreshVersion,
  onOpenFolder,
  onSelectMedia,
  onOpenVideo,
  onAddToPlaylist,
  onVideoContextMenu,
  onFolderContextMenu,
  onRequestHydrate,
}) => {
  const queryLower = searchQuery.trim().toLowerCase();

  const rootPathSet = useMemo(
    () => new Set(roots.map((r) => r.path.toLowerCase())),
    [roots]
  );

  const openedFolderMeta = useMemo(() => {
    if (!openedFolderPath) return null;
    const target = openedFolderPath.toLowerCase();
    return allFolders.find((f) => f.path.toLowerCase() === target) || null;
  }, [allFolders, openedFolderPath]);

  const openedFolderVideos = useMemo(() => {
    if (!openedFolderPath) return [];
    const target = openedFolderPath.toLowerCase();
    const direct = allVideos.filter((v) => v.parentDir.toLowerCase() === target);
    const filtered = queryLower
      ? direct.filter((v) => v.name.toLowerCase().includes(queryLower))
      : direct;
    return sortLiveVideos(filtered, sortBy, sortOrder);
  }, [allVideos, openedFolderPath, queryLower, sortBy, sortOrder]);

  const openedMediaItems = useMemo(
    () => openedFolderVideos.map(liveVideoToMediaItem),
    [openedFolderVideos]
  );

  const sortedFolders = useMemo(() => {
    const filtered = queryLower
      ? allFolders.filter(
          (f) =>
            f.name.toLowerCase().includes(queryLower) ||
            f.relativePath.toLowerCase().includes(queryLower)
        )
      : allFolders;

    const dir = sortOrder === 'asc' ? 1 : -1;
    const copy = filtered.slice();
    copy.sort((a, b) => {
      let cmp = 0;
      switch (sortBy) {
        case 'name':
          cmp = a.name.toLowerCase().localeCompare(b.name.toLowerCase());
          break;
        case 'duration':
          cmp = a.totalDuration - b.totalDuration;
          break;
        case 'size':
          cmp = a.totalSize - b.totalSize;
          break;
        case 'date':
        default:
          cmp = a.latestModifiedAt - b.latestModifiedAt;
          break;
      }
      if (cmp !== 0) return cmp * dir;
      return a.name.toLowerCase().localeCompare(b.name.toLowerCase());
    });
    return copy;
  }, [allFolders, queryLower, sortBy, sortOrder]);

  // Drill-down view for a clicked folder
  if (openedFolderPath) {
    const title =
      openedFolderMeta?.name ||
      openedFolderPath.split(/[\\/]/).filter(Boolean).pop() ||
      openedFolderPath;

    return (
      <div className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3 bg-surface border border-border rounded-xl px-3.5 py-2.5 shadow-sm">
          <div className="flex items-center gap-2.5 min-w-0">
            <button
              type="button"
              onClick={() => onOpenFolder(null)}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-surface-muted hover:bg-surface-elevated text-foreground border border-border text-xs font-semibold cursor-pointer transition shrink-0"
            >
              <ArrowLeft size={14} />
              <span>All Folders</span>
            </button>
            <div className="flex flex-col min-w-0">
              <span className="text-sm font-bold text-foreground truncate">{title}</span>
              <span className="text-[11px] text-muted-foreground truncate" title={openedFolderPath}>
                {openedFolderVideos.length} {openedFolderVideos.length === 1 ? 'video' : 'videos'}
                {openedFolderMeta ? ` • ${formatBytes(openedFolderMeta.totalSize)}` : ''}
                {openedFolderMeta && openedFolderMeta.totalDuration > 0
                  ? ` • ${formatTime(openedFolderMeta.totalDuration)}`
                  : ''}
              </span>
            </div>
          </div>

          {openedFolderVideos.length > 0 && openedFolderVideos[0] && (
            <button
              type="button"
              onClick={() => onOpenVideo(openedFolderVideos[0]!, openedFolderVideos)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-primary text-primary-foreground text-xs font-semibold cursor-pointer border-none hover:opacity-90 transition shrink-0"
            >
              <Play size={13} fill="currentColor" />
              <span>Play All</span>
            </button>
          )}
        </div>

        <div
          data-media-nav-container="true"
          className={
            layoutMode === 'grid'
              ? 'fluid-media-grid'
              : 'flex flex-col gap-2'
          }
        >
          {openedFolderVideos.map((video, idx) => {
            const item = openedMediaItems[idx];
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
                onOpen={() => onOpenVideo(video, openedFolderVideos)}
                onAddToPlaylist={(e) => {
                  e.stopPropagation();
                  onAddToPlaylist(item);
                }}
                onContextMenu={(e) => onVideoContextMenu(e, video)}
                onRequestHydrate={(p) => onRequestHydrate([p])}
                onKeyDown={(e) =>
                  handleMediaGridKeyDown(
                    e,
                    openedMediaItems,
                    idx,
                    (next) => onSelectMedia(next),
                    () => onOpenVideo(video, openedFolderVideos)
                  )
                }
              />
            );
          })}
        </div>
      </div>
    );
  }

  if (sortedFolders.length === 0) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center gap-3 py-16 text-center text-muted-foreground">
        <Folder size={40} className="opacity-45" />
        <p className="text-sm font-semibold text-foreground">No folders with videos found</p>
        <p className="text-xs max-w-sm">
          Try clearing your search filter or adding another video folder.
        </p>
      </div>
    );
  }

  return (
    <div
      className={
        layoutMode === 'grid'
          ? 'fluid-media-grid'
          : 'flex flex-col gap-2'
      }
    >
      {sortedFolders.map((folder) => {
        const isRoot = rootPathSet.has(folder.path.toLowerCase());
        const subtitle =
          folder.relativePath === '.'
            ? folder.rootPath
            : folder.relativePath.replace(/\\/g, ' / ');
        return (
          <FolderCard
            key={folder.path}
            name={folder.name}
            path={folder.path}
            subtitle={subtitle}
            videoCount={folder.videoCount}
            totalSize={folder.totalSize}
            totalDuration={folder.totalDuration}
            previewVideos={folder.previewVideos}
            layoutMode={layoutMode}
            showThumbnails={showThumbnails}
            isRoot={isRoot}
            onOpen={() => onOpenFolder(folder.path)}
            onContextMenu={(e) => onFolderContextMenu(e, folder.path, folder.name, isRoot)}
            onRequestHydrate={onRequestHydrate}
          />
        );
      })}
    </div>
  );
});
