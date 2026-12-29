import React, { useEffect, useRef } from 'react';
import { Folder, Film, ChevronRight } from 'lucide-react';
import { VideoThumbnail } from '../VideoThumbnail';
import { formatBytes, formatTime } from '../../utils/formatters';
import type { FolderPreviewVideo } from '../../services/desktop-types';

export interface FolderCardProps {
  name: string;
  path: string;
  subtitle?: string;
  videoCount: number;
  subfolderCount?: number;
  totalSize: number;
  totalDuration?: number;
  previewVideos?: FolderPreviewVideo[];
  layoutMode: 'grid' | 'list';
  showThumbnails: boolean;
  isRoot?: boolean;
  onOpen: () => void;
  onContextMenu: (e: React.MouseEvent) => void;
  onRequestHydrate?: (paths: string[]) => void;
}

export const FolderCard: React.FC<FolderCardProps> = React.memo(({
  name,
  path,
  subtitle,
  videoCount,
  subfolderCount = 0,
  totalSize,
  totalDuration,
  previewVideos = [],
  layoutMode,
  showThumbnails,
  isRoot = false,
  onOpen,
  onContextMenu,
  onRequestHydrate,
}) => {
  const cardRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!onRequestHydrate || previewVideos.length === 0) return;
    const unhydrated = previewVideos
      .filter((pv) => !pv.thumbnailKey)
      .map((pv) => pv.path);
    if (unhydrated.length === 0) return;

    const el = cardRef.current;
    if (!el || typeof IntersectionObserver === 'undefined') {
      onRequestHydrate(unhydrated.slice(0, 2));
      return;
    }

    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          onRequestHydrate(unhydrated.slice(0, 2));
          observer.disconnect();
        }
      },
      { rootMargin: '200px' }
    );

    observer.observe(el);
    return () => observer.disconnect();
  }, [onRequestHydrate, previewVideos]);

  const firstPreview = previewVideos[0];

  if (layoutMode === 'list') {
    return (
      <div
        ref={cardRef}
        tabIndex={0}
        onClick={onOpen}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onOpen();
          }
        }}
        onContextMenu={onContextMenu}
        className="flex items-center justify-between gap-3.5 px-3.5 py-2.5 rounded-xl bg-surface border border-border hover:border-primary/60 hover:bg-surface-elevated/60 cursor-pointer transition group outline-none focus-visible:ring-2 focus-visible:ring-primary"
      >
        <div className="flex items-center gap-3.5 min-w-0 flex-1">
          <div className="w-12 h-12 rounded-xl bg-primary/10 border border-primary/20 flex items-center justify-center shrink-0 overflow-hidden relative">
            {showThumbnails && firstPreview?.thumbnailKey ? (
              <VideoThumbnail
                thumbnailKey={firstPreview.thumbnailKey}
                fileName={name}
                showThumbnails={showThumbnails}
                fallbackIconSize={20}
              />
            ) : (
              <Folder size={22} className="text-primary" />
            )}
          </div>
          <div className="flex flex-col min-w-0 flex-1 gap-0.5">
            <div className="flex items-center gap-2 min-w-0">
              <span className="text-xs font-semibold text-foreground truncate">{name}</span>
              {isRoot && (
                <span className="px-1.5 py-0.5 rounded bg-primary/15 text-primary text-[9px] font-bold uppercase shrink-0">
                  Root
                </span>
              )}
            </div>
            <span className="text-[11px] text-muted-foreground truncate" title={subtitle || path}>
              {subtitle || path}
            </span>
          </div>
        </div>

        <div className="flex items-center gap-3 shrink-0 text-[11px] font-mono text-muted-foreground">
          {subfolderCount > 0 && (
            <span className="max-sm:hidden">{subfolderCount} folders</span>
          )}
          <span className="px-2 py-0.5 rounded-full bg-surface-muted border border-border text-foreground font-semibold">
            {videoCount} {videoCount === 1 ? 'video' : 'videos'}
          </span>
          <span className="max-md:hidden">{formatBytes(totalSize)}</span>
          <ChevronRight size={15} className="text-muted-foreground group-hover:text-primary transition-colors" />
        </div>
      </div>
    );
  }

  return (
    <div
      ref={cardRef}
      tabIndex={0}
      onClick={onOpen}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          onOpen();
        }
      }}
      onContextMenu={onContextMenu}
      className="group relative flex flex-col cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary rounded-2xl"
    >
      {/* Material 3 Folder Tab Silhouette */}
      <div className="flex items-end pl-2 pr-8">
        <div className="h-3 w-20 rounded-t-xl bg-surface-elevated border-t border-l border-r border-border group-hover:border-primary/60 transition-colors" />
      </div>

      <div className="bg-surface border border-border group-hover:border-primary/70 rounded-2xl rounded-tl-none overflow-hidden flex flex-col transition-all group-hover:shadow-lg">
        <div className="w-full aspect-video bg-surface-dim relative overflow-hidden flex items-center justify-center">
          {showThumbnails && previewVideos.length > 1 ? (
            <div className="grid grid-cols-2 grid-rows-2 w-full h-full gap-0.5 bg-border/40">
              {[0, 1, 2, 3].map((idx) => {
                const pv = previewVideos[idx];
                return (
                  <div key={idx} className="w-full h-full bg-surface-muted overflow-hidden flex items-center justify-center">
                    {pv?.thumbnailKey ? (
                      <VideoThumbnail
                        thumbnailKey={pv.thumbnailKey}
                        fileName={name}
                        showThumbnails={showThumbnails}
                        fallbackIconSize={14}
                        imgClassName="w-full h-full object-cover"
                      />
                    ) : (
                      <Film size={14} className="text-muted-foreground/40" />
                    )}
                  </div>
                );
              })}
            </div>
          ) : showThumbnails && firstPreview?.thumbnailKey ? (
            <VideoThumbnail
              thumbnailKey={firstPreview.thumbnailKey}
              fileName={name}
              showThumbnails={showThumbnails}
              fallbackIconSize={28}
              imgClassName="w-full h-full object-cover transition-transform duration-300 group-hover:scale-105"
            />
          ) : (
            <div className="flex flex-col items-center justify-center gap-1.5 text-primary/75">
              <Folder size={36} strokeWidth={1.6} />
            </div>
          )}

          {/* Video Count Pill */}
          <span className="absolute bottom-2 right-2 bg-black/80 text-white px-2 py-0.5 rounded-full text-[10px] font-mono font-semibold backdrop-blur-sm">
            {videoCount} {videoCount === 1 ? 'video' : 'videos'}
          </span>

          {isRoot && (
            <span className="absolute top-2 left-2 px-2 py-0.5 rounded-full bg-primary text-primary-foreground text-[9px] font-bold uppercase shadow">
              Root
            </span>
          )}
        </div>

        <div className="p-3 flex flex-col gap-1 min-w-0">
          <div className="flex items-center gap-1.5 min-w-0">
            <Folder size={14} className="text-primary shrink-0" />
            <span className="text-xs font-semibold text-foreground truncate" title={name}>
              {name}
            </span>
          </div>
          {subtitle && (
            <span className="text-[11px] text-muted-foreground truncate" title={subtitle}>
              {subtitle}
            </span>
          )}
          <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground font-mono pt-0.5">
            <span>
              {subfolderCount > 0
                ? `${subfolderCount} ${subfolderCount === 1 ? 'folder' : 'folders'}`
                : totalDuration && totalDuration > 0
                ? formatTime(totalDuration)
                : 'Folder'}
            </span>
            <span>{formatBytes(totalSize)}</span>
          </div>
        </div>
      </div>
    </div>
  );
});
