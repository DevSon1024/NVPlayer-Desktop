import React from 'react';
import {
  Play,
  RotateCcw,
  FolderOpen,
  Library,
  ListMusic,
  History,
  Sparkles,
  ChevronRight,
  Clock,
  MonitorPlay,
  Globe,
  FolderPlus,
  Folder,
} from 'lucide-react';
import type { AllFolderEntry, MediaItem, Playlist } from '../services/desktop-types';
import { formatTime, formatBytes, formatDate } from '../utils/formatters';
import type { TabType } from './Navbar';
import type { OpenMediaOptions } from '../hooks/usePlayerState';
import { VideoThumbnail } from './VideoThumbnail';
import { handleMediaGridKeyDown } from '../utils/mediaNavigation';

interface HomeViewProps {
  recentItems: MediaItem[];
  libraryItems: MediaItem[];
  allFolders?: AllFolderEntry[];
  playlists: Playlist[];
  showThumbnails?: boolean;
  selectedMediaId?: string | null;
  onSelectMedia?: (item: MediaItem | null) => void;
  onOpenMedia: (filePath: string, options?: OpenMediaOptions) => void;
  onOpenFile: () => void;
  onSelectFolder?: () => void;
  onOpenFolder?: (folderPath: string) => void;
  onOpenUrl?: () => void;
  onNavigateTab: (tab: TabType) => void;
  onMediaContextMenu?: (e: React.MouseEvent, item: MediaItem) => void;
}

export const HomeView: React.FC<HomeViewProps> = React.memo(({
  recentItems,
  libraryItems,
  allFolders = [],
  playlists,
  showThumbnails = true,
  selectedMediaId = null,
  onSelectMedia,
  onOpenMedia,
  onOpenFile,
  onSelectFolder,
  onOpenFolder,
  onOpenUrl,
  onNavigateTab,
  onMediaContextMenu,
}) => {
  const validRecentItems = recentItems.filter((it) => !it.isMissing);
  const lastPlayed = validRecentItems.length > 0 ? validRecentItems[0] : null;

  const lastPlayedProgressPercent =
    lastPlayed && lastPlayed.duration && lastPlayed.lastPosition
      ? Math.min(100, Math.max(0, Math.round((lastPlayed.lastPosition / lastPlayed.duration) * 100)))
      : 0;

  // Filter out the primary hero item from the recent items list for the highlights section
  const remainingRecentItems = validRecentItems.slice(1, 7);
  const displayFolders = allFolders.slice(0, 6);
  const displayLibraryItems = libraryItems.slice(0, 6);

  return (
    <div className="flex-1 min-h-0 min-w-0 h-full overflow-y-auto overflow-x-hidden px-[var(--page-pad-x)] py-[var(--page-pad-y)] flex flex-col gap-6 max-w-[1400px] mx-auto w-full select-none">
      {/* Top Welcome & Hero Section */}
      <div>
        {lastPlayed ? (
          <div className="rounded-2xl p-5 max-sm:p-4 bg-surface-container border border-border flex max-lg:flex-col-reverse items-center justify-between gap-5 relative overflow-hidden shadow-lg">
            <div className="flex flex-col gap-3.5 z-10 flex-1 min-w-0">
              <div className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-semibold bg-primary-container text-on-primary-container tracking-wider uppercase w-fit">
                <Clock size={13} />
                <span>CONTINUE WATCHING</span>
              </div>
              <h2 className="text-2xl font-bold text-foreground truncate" title={lastPlayed.fileName}>
                {lastPlayed.fileName}
              </h2>

              <div className="flex items-center gap-2 text-xs text-muted-foreground flex-wrap">
                <span>
                  Last played {formatDate(lastPlayed.lastOpened)}
                </span>
                {lastPlayed.duration && (
                  <>
                    <span className="opacity-50">&bull;</span>
                    <span>
                      {formatTime(lastPlayed.lastPosition)} / {formatTime(lastPlayed.duration)}
                    </span>
                  </>
                )}
                {lastPlayed.videoWidth && lastPlayed.videoHeight && (
                  <>
                    <span className="opacity-50">&bull;</span>
                    <span className="font-mono text-[10px] font-semibold px-1.5 py-0.5 bg-primary-container text-on-primary-container rounded border border-primary/20">
                      {lastPlayed.videoHeight >= 2160
                        ? '4K UHD'
                        : lastPlayed.videoHeight >= 1080
                        ? '1080p FHD'
                        : `${lastPlayed.videoWidth}x${lastPlayed.videoHeight}`}
                    </span>
                  </>
                )}
              </div>

              {lastPlayedProgressPercent > 0 && (
                <div className="flex items-center gap-3 w-full max-w-[420px]">
                  <div className="flex-1 h-1.5 rounded-full bg-surface-muted overflow-hidden">
                    <div
                      className="h-full bg-primary rounded-full transition-all duration-300"
                      style={{ width: `${lastPlayedProgressPercent}%` }}
                    />
                  </div>
                  <span className="text-xs font-mono text-primary font-medium">{lastPlayedProgressPercent}% watched</span>
                </div>
              )}

              <div className="flex items-center gap-3 mt-1">
                <button
                  type="button"
                  className="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl bg-primary text-primary-foreground font-semibold text-sm shadow hover:scale-[1.02] active:scale-[0.98] transition-transform cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary border-none"
                  onClick={() =>
                    onOpenMedia(lastPlayed.filePath, {
                      startPosition: lastPlayed.lastPosition && lastPlayed.lastPosition > 5 ? lastPlayed.lastPosition : 0,
                      skipPrompt: true,
                    })
                  }
                >
                  <Play size={16} />
                  <span>
                    {lastPlayed.lastPosition && lastPlayed.lastPosition > 5
                      ? `Resume at ${formatTime(lastPlayed.lastPosition)}`
                      : 'Play Video'}
                  </span>
                </button>

                {lastPlayed.lastPosition && lastPlayed.lastPosition > 10 && (
                  <button
                    type="button"
                    className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-surface-elevated hover:bg-surface-muted text-foreground border border-border font-medium text-sm transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary"
                    onClick={() =>
                      onOpenMedia(lastPlayed.filePath, {
                        startPosition: 0,
                        skipPrompt: true,
                      })
                    }
                    title="Play from start"
                  >
                    <RotateCcw size={15} />
                    <span>Play From Start</span>
                  </button>
                )}
              </div>
            </div>

            {/* Hero Thumbnail Preview */}
            <div
              tabIndex={0}
              className={`w-[340px] max-lg:w-full h-[190px] rounded-xl overflow-hidden relative cursor-pointer group bg-surface-dim border shrink-0 shadow-md flex items-center justify-center outline-none transition-all ${
                selectedMediaId === lastPlayed.id
                  ? 'border-primary ring-2 ring-primary'
                  : 'border-border'
              }`}
              onClick={() => onSelectMedia?.(lastPlayed)}
              onDoubleClick={() =>
                onOpenMedia(lastPlayed.filePath, {
                  startPosition: lastPlayed.lastPosition && lastPlayed.lastPosition > 5 ? lastPlayed.lastPosition : 0,
                  skipPrompt: true,
                })
              }
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
                  e.preventDefault();
                  onOpenMedia(lastPlayed.filePath, {
                    startPosition: lastPlayed.lastPosition && lastPlayed.lastPosition > 5 ? lastPlayed.lastPosition : 0,
                    skipPrompt: true,
                  });
                }
              }}
              onContextMenu={(e) => {
                onSelectMedia?.(lastPlayed);
                onMediaContextMenu?.(e, lastPlayed);
              }}
              title={`Double-click to play ${lastPlayed.fileName}`}
            >
              <VideoThumbnail
                thumbnailKey={lastPlayed.thumbnailKey}
                mediaId={lastPlayed.id}
                fileName={lastPlayed.fileName}
                showThumbnails={showThumbnails}
                fallbackIconSize={48}
                imgClassName="w-full h-full object-cover transition-transform duration-300 group-hover:scale-105"
              />
              <div className="absolute inset-0 bg-black/40 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity">
                <div className="w-12 h-12 rounded-full bg-primary text-primary-foreground flex items-center justify-center shadow-lg">
                  <Play size={24} />
                </div>
              </div>
              {lastPlayed.duration && (
                <span className="absolute bottom-2 right-2 px-2 py-0.5 rounded bg-black/75 backdrop-blur text-[11px] font-mono font-medium text-white">
                  {formatTime(lastPlayed.duration)}
                </span>
              )}
            </div>
          </div>
        ) : (
          <div className="rounded-2xl p-8 bg-surface-container border border-border flex items-center justify-between gap-6 shadow-lg">
            <div className="flex flex-col gap-3 max-w-[600px]">
              <div className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-semibold bg-primary-container text-on-primary-container tracking-wider uppercase w-fit">
                <Sparkles size={14} />
                <span>NATIVE LIBMPV ENGINE</span>
              </div>
              <h1 className="text-2xl font-bold text-foreground">Nosved Desktop Player</h1>
              <p className="text-sm text-muted-foreground leading-relaxed">
                High-performance hardware-accelerated video playback with zero UI lag.
                Browse your media library, resume previous sessions, or open any local video file directly.
              </p>
              <div className="flex flex-wrap items-center gap-3 pt-2">
                {onSelectFolder && (
                  <button
                    type="button"
                    className="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl bg-primary text-primary-foreground font-semibold text-sm shadow hover:scale-[1.02] active:scale-[0.98] transition-transform cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary border-none"
                    onClick={onSelectFolder}
                  >
                    <FolderPlus size={16} />
                    <span>Select Folder</span>
                  </button>
                )}
                <button
                  type="button"
                  className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-surface-elevated hover:bg-surface-muted text-foreground border border-border font-medium text-sm transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  onClick={onOpenFile}
                >
                  <FolderOpen size={16} />
                  <span>Open Video File</span>
                </button>
                <button
                  type="button"
                  className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-surface-elevated hover:bg-surface-muted text-foreground border border-border font-medium text-sm transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  onClick={() => onNavigateTab('library')}
                >
                  <Library size={16} />
                  <span>Explore Library</span>
                </button>
              </div>
            </div>
            <div className="text-primary/30 max-md:hidden">
              <MonitorPlay size={64} />
            </div>
          </div>
        )}
      </div>

      {/* Quick Navigation Shortcuts Grid */}
      <div className="flex flex-col gap-3">
        <h3 className="text-base font-semibold text-foreground tracking-tight">Quick Actions &amp; Shortcuts</h3>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,215px),1fr))] gap-3">
          {onSelectFolder && (
            <div
              className="rounded-xl p-4 bg-surface border border-border hover:border-primary/50 hover:bg-surface-elevated transition-all duration-200 cursor-pointer flex items-center gap-3.5 group shadow-sm outline-none focus-visible:ring-2 focus-visible:ring-primary"
              onClick={onSelectFolder}
              role="button"
              tabIndex={0}
              onKeyDown={(e) => e.key === 'Enter' && onSelectFolder()}
            >
              <div className="w-11 h-11 rounded-xl bg-primary-container text-primary flex items-center justify-center shrink-0 group-hover:scale-105 transition-transform">
                <FolderPlus size={22} />
              </div>
              <div className="flex flex-col min-w-0 flex-1">
                <span className="text-sm font-semibold text-foreground truncate">Select Folder</span>
                <span className="text-xs text-muted-foreground truncate">Add live video folder</span>
              </div>
              <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-surface-muted border border-border text-muted-foreground">Live Scan</span>
            </div>
          )}

          <div
            className="rounded-xl p-4 bg-surface border border-border hover:border-primary/50 hover:bg-surface-elevated transition-all duration-200 cursor-pointer flex items-center gap-3.5 group shadow-sm outline-none focus-visible:ring-2 focus-visible:ring-primary"
            onClick={onOpenFile}
            role="button"
            tabIndex={0}
            onKeyDown={(e) => e.key === 'Enter' && onOpenFile()}
          >
            <div className="w-11 h-11 rounded-xl bg-primary-container text-primary flex items-center justify-center shrink-0 group-hover:scale-105 transition-transform">
              <FolderOpen size={22} />
            </div>
            <div className="flex flex-col min-w-0 flex-1">
              <span className="text-sm font-semibold text-foreground truncate">Open Video File</span>
              <span className="text-xs text-muted-foreground truncate">Browse local disk for videos</span>
            </div>
            <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-surface-muted border border-border text-muted-foreground">Instant Play</span>
          </div>

          {onOpenUrl && (
            <div
              className="rounded-xl p-4 bg-surface border border-border hover:border-primary/50 hover:bg-surface-elevated transition-all duration-200 cursor-pointer flex items-center gap-3.5 group shadow-sm outline-none focus-visible:ring-2 focus-visible:ring-primary"
              onClick={onOpenUrl}
              role="button"
              tabIndex={0}
              onKeyDown={(e) => e.key === 'Enter' && onOpenUrl()}
            >
              <div className="w-11 h-11 rounded-xl bg-primary-container text-primary flex items-center justify-center shrink-0 group-hover:scale-105 transition-transform">
                <Globe size={22} />
              </div>
              <div className="flex flex-col min-w-0 flex-1">
                <span className="text-sm font-semibold text-foreground truncate">Open Network URL</span>
                <span className="text-xs text-muted-foreground truncate">HLS, DASH, RTSP &amp; yt-dlp</span>
              </div>
              <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-surface-muted border border-border text-muted-foreground">Ctrl+U</span>
            </div>
          )}

          <div
            className="rounded-xl p-4 bg-surface border border-border hover:border-primary/50 hover:bg-surface-elevated transition-all duration-200 cursor-pointer flex items-center gap-3.5 group shadow-sm outline-none focus-visible:ring-2 focus-visible:ring-primary"
            onClick={() => onNavigateTab('library')}
            role="button"
            tabIndex={0}
            onKeyDown={(e) => e.key === 'Enter' && onNavigateTab('library')}
          >
            <div className="w-11 h-11 rounded-xl bg-primary-container text-primary flex items-center justify-center shrink-0 group-hover:scale-105 transition-transform">
              <Library size={22} />
            </div>
            <div className="flex flex-col min-w-0 flex-1">
              <span className="text-sm font-semibold text-foreground truncate">Media Library</span>
              <span className="text-xs text-muted-foreground truncate">Scanned files and metadata</span>
            </div>
            <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-surface-muted border border-border text-muted-foreground">{libraryItems.length} videos</span>
          </div>

          <div
            className="rounded-xl p-4 bg-surface border border-border hover:border-primary/50 hover:bg-surface-elevated transition-all duration-200 cursor-pointer flex items-center gap-3.5 group shadow-sm outline-none focus-visible:ring-2 focus-visible:ring-primary"
            onClick={() => onNavigateTab('playlists')}
            role="button"
            tabIndex={0}
            onKeyDown={(e) => e.key === 'Enter' && onNavigateTab('playlists')}
          >
            <div className="w-11 h-11 rounded-xl bg-primary-container text-primary flex items-center justify-center shrink-0 group-hover:scale-105 transition-transform">
              <ListMusic size={22} />
            </div>
            <div className="flex flex-col min-w-0 flex-1">
              <span className="text-sm font-semibold text-foreground truncate">Playlists</span>
              <span className="text-xs text-muted-foreground truncate">Custom video playlists</span>
            </div>
            <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-surface-muted border border-border text-muted-foreground">{playlists.length} playlists</span>
          </div>

          <div
            className="rounded-xl p-4 bg-surface border border-border hover:border-primary/50 hover:bg-surface-elevated transition-all duration-200 cursor-pointer flex items-center gap-3.5 group shadow-sm outline-none focus-visible:ring-2 focus-visible:ring-primary"
            onClick={() => onNavigateTab('recent')}
            role="button"
            tabIndex={0}
            onKeyDown={(e) => e.key === 'Enter' && onNavigateTab('recent')}
          >
            <div className="w-11 h-11 rounded-xl bg-primary-container text-primary flex items-center justify-center shrink-0 group-hover:scale-105 transition-transform">
              <History size={22} />
            </div>
            <div className="flex flex-col min-w-0 flex-1">
              <span className="text-sm font-semibold text-foreground truncate">Watch History</span>
              <span className="text-xs text-muted-foreground truncate">Past playback and progress</span>
            </div>
            <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-surface-muted border border-border text-muted-foreground">{recentItems.length} recent</span>
          </div>
        </div>
      </div>

      {/* Quick Access Folders */}
      {displayFolders.length > 0 && onOpenFolder && (
        <div className="flex flex-col gap-3.5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-foreground font-semibold text-base">
              <Folder size={18} className="text-primary" />
              <h3>Quick Access Folders</h3>
            </div>
            <button
              type="button"
              className="flex items-center gap-1 text-xs font-medium text-primary hover:underline cursor-pointer bg-transparent border-none"
              onClick={() => onNavigateTab('library')}
            >
              <span>All Folders</span>
              <ChevronRight size={15} />
            </button>
          </div>
          <div className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,210px),1fr))] gap-3">
            {displayFolders.map((folder) => (
              <div
                key={folder.path}
                role="button"
                tabIndex={0}
                onClick={() => onOpenFolder(folder.path)}
                onKeyDown={(e) => e.key === 'Enter' && onOpenFolder(folder.path)}
                className="rounded-xl p-3.5 bg-surface border border-border hover:border-primary/50 hover:bg-surface-elevated transition-all cursor-pointer flex items-center gap-3 group shadow-sm outline-none focus-visible:ring-2 focus-visible:ring-primary"
              >
                <div className="w-10 h-10 rounded-xl bg-primary-container/70 text-primary flex items-center justify-center shrink-0">
                  <Folder size={18} />
                </div>
                <div className="flex flex-col min-w-0 flex-1">
                  <span className="text-xs font-semibold text-foreground truncate" title={folder.name}>
                    {folder.name}
                  </span>
                  <span className="text-[11px] text-muted-foreground truncate">
                    {folder.videoCount} {folder.videoCount === 1 ? 'video' : 'videos'} &bull; {formatBytes(folder.totalSize)}
                  </span>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Recent History Highlights */}
      {remainingRecentItems.length > 0 && (
        <div className="flex flex-col gap-3.5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-foreground font-semibold text-base">
              <History size={18} className="text-primary" />
              <h3>Recently Played</h3>
            </div>
            <button
              type="button"
              className="flex items-center gap-1 text-xs font-medium text-primary hover:underline cursor-pointer bg-transparent border-none"
              onClick={() => onNavigateTab('recent')}
            >
              <span>View All History</span>
              <ChevronRight size={15} />
            </button>
          </div>

          <div
            data-media-nav-container
            className="fluid-media-grid"
          >
            {remainingRecentItems.map((item, idx) => {
              const progress =
                item.duration && item.lastPosition
                  ? Math.min(100, Math.round((item.lastPosition / item.duration) * 100))
                  : 0;
              const isSelected = selectedMediaId === item.id;

              return (
                <div
                  key={item.id}
                  data-media-nav-item
                  tabIndex={0}
                  className={`rounded-xl overflow-hidden bg-surface border hover:border-primary/50 hover:shadow-md transition-all duration-200 cursor-pointer group flex flex-col outline-none ${
                    isSelected
                      ? 'border-primary ring-2 ring-primary bg-primary-container/15 shadow-md'
                      : 'border-border'
                  } ${item.isMissing ? 'opacity-50' : ''}`}
                  onClick={() => onSelectMedia?.(item)}
                  onDoubleClick={() => !item.isMissing && onOpenMedia(item.filePath)}
                  onKeyDown={(e) =>
                    handleMediaGridKeyDown(
                      e,
                      remainingRecentItems,
                      idx,
                      (next) => onSelectMedia?.(next),
                      (target) => onOpenMedia(target.filePath)
                    )
                  }
                  onContextMenu={(e) => {
                    onSelectMedia?.(item);
                    onMediaContextMenu?.(e, item);
                  }}
                  title={`${item.filePath} (Double-click to play)`}
                >
                  <div className="aspect-video w-full relative bg-surface-dim overflow-hidden flex items-center justify-center">
                    <VideoThumbnail
                      thumbnailKey={item.thumbnailKey}
                      mediaId={item.id}
                      fileName={item.fileName}
                      showThumbnails={showThumbnails}
                      fallbackIconSize={24}
                      imgClassName="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                    />
                    {item.duration && (
                      <span className="absolute bottom-1.5 right-1.5 px-1.5 py-0.5 rounded bg-black/80 backdrop-blur text-[10px] font-mono font-medium text-white">
                        {formatTime(item.duration)}
                      </span>
                    )}
                    {progress > 0 && (
                      <div className="absolute bottom-0 left-0 right-0 h-1 bg-black/40">
                        <div
                          className="h-full bg-primary transition-all"
                          style={{ width: `${progress}%` }}
                        />
                      </div>
                    )}
                    <div className="absolute inset-0 bg-black/40 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity">
                      <div className="w-9 h-9 rounded-full bg-primary text-primary-foreground flex items-center justify-center shadow">
                        <Play size={18} />
                      </div>
                    </div>
                  </div>
                  <div className="p-3 flex flex-col gap-1">
                    <span className="text-xs font-semibold text-foreground truncate" title={item.fileName}>
                      {item.fileName}
                    </span>
                    <div className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
                      <span>{formatDate(item.lastOpened)}</span>
                      {progress > 0 && (
                        <>
                          <span className="opacity-50">&bull;</span>
                          <span>{progress}%</span>
                        </>
                      )}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* Library Highlights */}
      {displayLibraryItems.length > 0 && (
        <div className="flex flex-col gap-3.5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-foreground font-semibold text-base">
              <Library size={18} className="text-primary" />
              <h3>Media Library</h3>
            </div>
            <button
              type="button"
              className="flex items-center gap-1 text-xs font-medium text-primary hover:underline cursor-pointer bg-transparent border-none"
              onClick={() => onNavigateTab('library')}
            >
              <span>Explore Library</span>
              <ChevronRight size={15} />
            </button>
          </div>

          <div
            data-media-nav-container
            className="fluid-media-grid"
          >
            {displayLibraryItems.map((item, idx) => {
              const isSelected = selectedMediaId === item.id;
              return (
              <div
                key={item.id}
                data-media-nav-item
                tabIndex={0}
                className={`rounded-xl overflow-hidden bg-surface border hover:border-primary/50 hover:shadow-md transition-all duration-200 cursor-pointer group flex flex-col outline-none ${
                  isSelected
                    ? 'border-primary ring-2 ring-primary bg-primary-container/15 shadow-md'
                    : 'border-border'
                } ${item.isMissing ? 'opacity-50' : ''}`}
                onClick={() => onSelectMedia?.(item)}
                onDoubleClick={() => !item.isMissing && onOpenMedia(item.filePath)}
                onKeyDown={(e) =>
                  handleMediaGridKeyDown(
                    e,
                    displayLibraryItems,
                    idx,
                    (next) => onSelectMedia?.(next),
                    (target) => onOpenMedia(target.filePath)
                  )
                }
                onContextMenu={(e) => {
                  onSelectMedia?.(item);
                  onMediaContextMenu?.(e, item);
                }}
                title={`${item.filePath} (Double-click to play)`}
              >
                <div className="aspect-video w-full relative bg-surface-dim overflow-hidden flex items-center justify-center">
                  <VideoThumbnail
                    thumbnailKey={item.thumbnailKey}
                    mediaId={item.id}
                    fileName={item.fileName}
                    showThumbnails={showThumbnails}
                    fallbackIconSize={24}
                    imgClassName="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                  />
                  {item.duration && (
                    <span className="absolute bottom-1.5 right-1.5 px-1.5 py-0.5 rounded bg-black/80 backdrop-blur text-[10px] font-mono font-medium text-white">
                      {formatTime(item.duration)}
                    </span>
                  )}
                  <div className="absolute inset-0 bg-black/40 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity">
                    <div className="w-9 h-9 rounded-full bg-primary text-primary-foreground flex items-center justify-center shadow">
                      <Play size={18} />
                    </div>
                  </div>
                </div>
                <div className="p-3 flex flex-col gap-1">
                  <span className="text-xs font-semibold text-foreground truncate" title={item.fileName}>
                    {item.fileName}
                  </span>
                  <div className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
                    {item.fileSize && <span>{formatBytes(item.fileSize)}</span>}
                    {item.videoHeight && (
                      <>
                        <span className="opacity-50">&bull;</span>
                        <span>{item.videoHeight}p</span>
                      </>
                    )}
                  </div>
                </div>
              </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
});
