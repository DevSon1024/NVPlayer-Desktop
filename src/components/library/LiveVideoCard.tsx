import React, { useEffect, useRef } from 'react';
import { CheckCircle2, ListMusic, Play, Volume2 } from 'lucide-react';
import type { LiveVideoEntry } from '../../services/desktop-types';
import { VideoThumbnail } from '../VideoThumbnail';
import { formatBytes, formatDate, formatTime } from '../../utils/formatters';

interface LiveVideoCardProps {
  video: LiveVideoEntry;
  layoutMode: 'grid' | 'list';
  showThumbnails: boolean;
  isSelected: boolean;
  isCurrentlyPlaying: boolean;
  refreshVersion?: number;
  onSelect: () => void;
  onOpen: () => void;
  onAddToPlaylist: (e: React.MouseEvent) => void;
  onContextMenu: (e: React.MouseEvent) => void;
  onKeyDown: (e: React.KeyboardEvent<HTMLElement>) => void;
  onRequestHydrate?: (path: string) => void;
}

function formatResolutionBadge(width: number | null, height: number | null, codec: string | null): string | null {
  const res =
    height && height >= 2100
      ? '4K'
      : height && height >= 1400
      ? '1440p'
      : height && height >= 1000
      ? '1080p'
      : height && height >= 700
      ? '720p'
      : width && height
      ? `${width}x${height}`
      : null;

  const shortCodec = codec
    ? codec.toUpperCase().replace('HEVC', 'HEVC').replace('H264', 'H.264').replace('AV1', 'AV1')
    : null;

  if (res && shortCodec) return `${res} · ${shortCodec}`;
  return res || shortCodec;
}

export const LiveVideoCard: React.FC<LiveVideoCardProps> = React.memo(({
  video,
  layoutMode,
  showThumbnails,
  isSelected,
  isCurrentlyPlaying,
  refreshVersion,
  onSelect,
  onOpen,
  onAddToPlaylist,
  onContextMenu,
  onKeyDown,
  onRequestHydrate,
}) => {
  const cardRef = useRef<HTMLDivElement>(null);
  const needsHydration = !video.metadataReady || !video.thumbnailKey;

  useEffect(() => {
    if (!needsHydration || !onRequestHydrate) return;
    const el = cardRef.current;
    if (!el || typeof IntersectionObserver === 'undefined') {
      onRequestHydrate(video.path);
      return;
    }

    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          onRequestHydrate(video.path);
          observer.disconnect();
        }
      },
      { rootMargin: '220px' }
    );

    observer.observe(el);
    return () => observer.disconnect();
  }, [needsHydration, onRequestHydrate, video.path]);

  const cleanTitle = video.name.replace(/\.[^/.]+$/, '');
  const progressPct =
    video.position && video.duration && video.duration > 0
      ? Math.min(100, Math.max(0, (video.position / video.duration) * 100))
      : 0;
  const isNew = !video.isWatched && (!video.lastPlayedAt || video.lastPlayedAt === 0) && progressPct < 2;
  const techChip = formatResolutionBadge(video.width, video.height, video.videoCodec);
  const parentFolderName =
    video.parentDir.split(/[\\/]/).filter(Boolean).pop() || video.relativeDir;

  if (layoutMode === 'list') {
    return (
      <div
        ref={cardRef}
        data-media-nav-item="true"
        tabIndex={0}
        onClick={onSelect}
        onDoubleClick={onOpen}
        onKeyDown={onKeyDown}
        onContextMenu={onContextMenu}
        className={`flex items-center justify-between gap-3.5 px-3.5 py-2.5 rounded-xl bg-surface border cursor-pointer transition group outline-none focus-visible:ring-2 focus-visible:ring-primary ${
          isSelected
            ? 'border-primary ring-2 ring-primary/30 bg-surface-elevated/80'
            : isCurrentlyPlaying
            ? 'border-primary/60 bg-primary/5'
            : 'border-border hover:border-primary/50 hover:bg-surface-elevated/60'
        }`}
      >
        <div className="flex items-center gap-3.5 min-w-0 flex-1">
          <div className="w-24 max-sm:w-20 aspect-video rounded-lg bg-surface-dim border border-border/50 overflow-hidden shrink-0 relative flex items-center justify-center">
            <VideoThumbnail
              thumbnailKey={video.thumbnailKey}
              fileName={video.name}
              showThumbnails={showThumbnails}
              fallbackIconSize={18}
              refreshVersion={refreshVersion}
            />
            {video.duration !== null && video.duration > 0 && (
              <span className="absolute bottom-1 right-1 bg-black/80 text-white px-1 py-0.5 rounded text-[9px] font-mono leading-none">
                {formatTime(video.duration)}
              </span>
            )}
            {progressPct > 0 && (
              <div className="absolute bottom-0 left-0 right-0 h-0.5 bg-white/25">
                <div className="h-full bg-primary" style={{ width: `${progressPct}%` }} />
              </div>
            )}
          </div>

          <div className="flex flex-col min-w-0 flex-1 gap-0.5">
            <div className="flex items-center gap-2 min-w-0">
              <span className="text-xs font-semibold text-foreground truncate">{cleanTitle}</span>
              {isCurrentlyPlaying ? (
                <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-md bg-primary text-primary-foreground text-[9px] font-bold uppercase shrink-0">
                  <Volume2 size={10} className="animate-pulse" />
                  Playing
                </span>
              ) : video.isWatched ? (
                <CheckCircle2 size={13} className="text-emerald-400 shrink-0" aria-label="Watched" />
              ) : isNew ? (
                <span className="px-1.5 py-0.5 rounded bg-primary/15 text-primary text-[9px] font-bold uppercase shrink-0">
                  NEW
                </span>
              ) : null}
            </div>
            <div className="flex items-center gap-2 text-[11px] text-muted-foreground font-mono truncate">
              <span className="truncate">{parentFolderName}</span>
              <span className="max-sm:hidden">• {formatBytes(video.fileSize)}</span>
              {techChip && <span className="max-md:hidden text-primary/90">• {techChip}</span>}
              <span className="max-lg:hidden">• {formatDate(video.modifiedAt)}</span>
            </div>
          </div>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          <button
            type="button"
            className="p-1.5 rounded-lg text-muted-foreground hover:text-primary hover:bg-surface-muted transition cursor-pointer bg-transparent border-none opacity-75 group-hover:opacity-100"
            title="Play Video"
            aria-label="Play video"
            onClick={(e) => {
              e.stopPropagation();
              onOpen();
            }}
          >
            <Play size={14} />
          </button>
          <button
            type="button"
            className="p-1.5 rounded-lg text-muted-foreground hover:text-primary hover:bg-surface-muted transition cursor-pointer bg-transparent border-none opacity-75 group-hover:opacity-100"
            title="Add to Playlist"
            aria-label="Add to playlist"
            onClick={onAddToPlaylist}
          >
            <ListMusic size={14} />
          </button>
        </div>
      </div>
    );
  }

  return (
    <div
      ref={cardRef}
      data-media-nav-item="true"
      tabIndex={0}
      onClick={onSelect}
      onDoubleClick={onOpen}
      onKeyDown={onKeyDown}
      onContextMenu={onContextMenu}
      className={`group bg-surface border rounded-2xl overflow-hidden flex flex-col cursor-pointer transition-all hover:shadow-lg relative outline-none focus-visible:ring-2 focus-visible:ring-primary ${
        isSelected
          ? 'border-primary ring-2 ring-primary/40 shadow-md'
          : isCurrentlyPlaying
          ? 'border-primary/70 shadow-sm'
          : 'border-border hover:border-primary/70'
      }`}
    >
      <div className="w-full aspect-video bg-surface-dim relative flex items-center justify-center overflow-hidden">
        <VideoThumbnail
          thumbnailKey={video.thumbnailKey}
          fileName={video.name}
          showThumbnails={showThumbnails}
          fallbackIconSize={26}
          imgClassName="w-full h-full object-cover transition-transform duration-300 group-hover:scale-105"
          refreshVersion={refreshVersion}
        />

        {/* Top-left Watch State Badge */}
        <div className="absolute top-2 left-2 flex items-center gap-1.5">
          {isCurrentlyPlaying ? (
            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-primary text-primary-foreground text-[10px] font-bold uppercase shadow-md">
              <Volume2 size={11} className="animate-pulse" />
              Playing
            </span>
          ) : video.isWatched ? (
            <span
              className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-full bg-black/70 text-emerald-400 text-[10px] font-semibold backdrop-blur-sm"
              title="Watched"
            >
              <CheckCircle2 size={11} />
            </span>
          ) : isNew ? (
            <span className="px-1.5 py-0.5 rounded-md bg-primary/90 text-primary-foreground text-[9px] font-bold uppercase tracking-wider shadow-sm">
              NEW
            </span>
          ) : null}
        </div>

        {/* Top-right Resolution / Codec Badge */}
        {techChip && (
          <span className="absolute top-2 right-2 bg-black/70 text-white/95 px-1.5 py-0.5 rounded-md text-[10px] font-mono font-medium backdrop-blur-sm">
            {techChip}
          </span>
        )}

        {/* Bottom-right Duration Pill */}
        {video.duration !== null && video.duration > 0 && (
          <span className="absolute bottom-2 right-2 bg-black/80 text-white px-1.5 py-0.5 rounded text-[10px] font-mono font-medium">
            {formatTime(video.duration)}
          </span>
        )}

        {/* Hover Quick Actions */}
        <div className="absolute inset-0 bg-black/25 opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center gap-2 pointer-events-none">
          <button
            type="button"
            className="pointer-events-auto p-2.5 rounded-full bg-primary text-primary-foreground shadow-lg hover:scale-105 transition-transform cursor-pointer border-none"
            title="Play Video"
            aria-label="Play video"
            onClick={(e) => {
              e.stopPropagation();
              onOpen();
            }}
          >
            <Play size={16} fill="currentColor" />
          </button>
        </div>

        <button
          type="button"
          className="absolute bottom-2 left-2 p-1.5 rounded-lg bg-black/70 text-white hover:bg-primary hover:text-primary-foreground opacity-0 group-hover:opacity-100 transition-all cursor-pointer border-none"
          title="Add to Playlist"
          aria-label="Add to playlist"
          onClick={onAddToPlaylist}
        >
          <ListMusic size={13} />
        </button>

        {/* Resume Progress Bar */}
        {progressPct > 0 && (
          <div className="absolute bottom-0 left-0 right-0 h-1 bg-white/20">
            <div className="h-full bg-primary transition-all" style={{ width: `${progressPct}%` }} />
          </div>
        )}
      </div>

      <div className="p-3 flex flex-col gap-1 min-w-0">
        <span
          className="text-xs font-semibold text-foreground line-clamp-2 leading-snug"
          title={video.name}
        >
          {cleanTitle}
        </span>
        <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground min-w-0">
          <span className="truncate" title={video.parentDir}>
            {parentFolderName}
          </span>
          <span className="font-mono shrink-0">{formatBytes(video.fileSize)}</span>
        </div>
      </div>
    </div>
  );
});
