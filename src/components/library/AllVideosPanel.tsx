import React, { useMemo, useState } from 'react';
import { Film } from 'lucide-react';
import type { LiveVideoEntry, MediaItem } from '../../services/desktop-types';
import { liveVideoToMediaItem } from '../../hooks/useMediaLibrary';
import { handleMediaGridKeyDown } from '../../utils/mediaNavigation';
import { LiveVideoCard } from './LiveVideoCard';

interface AllVideosPanelProps {
  videos: LiveVideoEntry[];
  layoutMode: 'grid' | 'list';
  showThumbnails: boolean;
  selectedMediaId: string | null;
  currentPlayingFile: string | null;
  refreshVersion?: number;
  onSelectMedia: (item: MediaItem | null) => void;
  onOpenVideo: (video: LiveVideoEntry, queue: LiveVideoEntry[]) => void;
  onAddToPlaylist: (item: MediaItem) => void;
  onVideoContextMenu: (e: React.MouseEvent, video: LiveVideoEntry) => void;
  onRequestHydrate: (paths: string[]) => void;
}

export const AllVideosPanel: React.FC<AllVideosPanelProps> = React.memo(({
  videos,
  layoutMode,
  showThumbnails,
  selectedMediaId,
  currentPlayingFile,
  refreshVersion,
  onSelectMedia,
  onOpenVideo,
  onAddToPlaylist,
  onVideoContextMenu,
  onRequestHydrate,
}) => {
  const [visibleCount, setVisibleCount] = useState(48);

  const mediaItems = useMemo(() => videos.map(liveVideoToMediaItem), [videos]);
  const displayedVideos = useMemo(
    () => videos.slice(0, visibleCount),
    [videos, visibleCount]
  );

  if (videos.length === 0) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center gap-3 py-16 text-center text-muted-foreground">
        <Film size={40} className="opacity-45" />
        <p className="text-sm font-semibold text-foreground">No matching videos found</p>
        <p className="text-xs max-w-sm">
          Try clearing your search filter or adding another video folder.
        </p>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      <div
        data-media-nav-container="true"
        className={
          layoutMode === 'grid'
            ? 'fluid-media-grid'
            : 'flex flex-col gap-2'
        }
      >
        {displayedVideos.map((video, idx) => {
          const item = mediaItems[idx];
          if (!item) return null;
          const isSelected = selectedMediaId === item.id;
          const isPlaying =
            Boolean(currentPlayingFile) &&
            currentPlayingFile!.toLowerCase() === video.path.toLowerCase();

          return (
            <LiveVideoCard
              key={video.path}
              video={video}
              layoutMode={layoutMode}
              showThumbnails={showThumbnails}
              isSelected={isSelected}
              isCurrentlyPlaying={isPlaying}
              refreshVersion={refreshVersion}
              onSelect={() => onSelectMedia(item)}
              onOpen={() => onOpenVideo(video, videos)}
              onAddToPlaylist={(e) => {
                e.stopPropagation();
                onAddToPlaylist(item);
              }}
              onContextMenu={(e) => onVideoContextMenu(e, video)}
              onRequestHydrate={(path) => onRequestHydrate([path])}
              onKeyDown={(e) =>
                handleMediaGridKeyDown(
                  e,
                  mediaItems.slice(0, visibleCount),
                  idx,
                  (next) => onSelectMedia(next),
                  () => onOpenVideo(video, videos)
                )
              }
            />
          );
        })}
      </div>

      {visibleCount < videos.length && (
        <div className="flex justify-center pt-2 pb-4">
          <button
            type="button"
            onClick={() => setVisibleCount((prev) => Math.min(prev + 48, videos.length))}
            className="px-4 py-2 rounded-xl bg-surface border border-border hover:bg-surface-elevated text-xs font-semibold text-foreground cursor-pointer transition"
          >
            Show More ({videos.length - visibleCount} remaining)
          </button>
        </div>
      )}
    </div>
  );
});
