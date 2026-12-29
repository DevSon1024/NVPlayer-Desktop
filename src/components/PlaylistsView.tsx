import React, { useState, useRef } from 'react';
import {
  ListMusic,
  Plus,
  FolderPlus,
  UploadCloud,
  Edit2,
  Trash2,
  Play,
  Video,
  ArrowUp,
  ArrowDown,
  LayoutGrid,
  List,
  ArrowLeft,
} from 'lucide-react';
import { useContainerWidth } from '../hooks/useResponsiveLayout';
import type { Playlist, PlaylistItem } from '../types/electron';
import type { ActivePlaylistState } from './PlayerView';
import { formatTime } from '../utils/formatters';
import { VideoThumbnail } from './VideoThumbnail';
import { handleMediaGridKeyDown } from '../utils/mediaNavigation';

interface PlaylistsViewProps {
  playlists: Playlist[];
  selectedPlaylistId: string | null;
  selectedPlaylistDetails: { playlist: Playlist; items: PlaylistItem[] } | null;
  activePlaylist: ActivePlaylistState | null;
  onSelectPlaylist: (id: string) => void;
  onOpenNewPlaylistModal: () => void;
  onOpenRenamePlaylistModal: (pl: Playlist) => void;
  onOpenDeletePlaylistModal: (pl: Playlist) => void;
  onOpenAddFromLibraryModal: () => void;
  onPickFiles: (playlistId: string) => Promise<void> | void;
  onAddFiles: (playlistId: string, filePaths: string[]) => Promise<void> | void;
  onPlayPlaylistItem: (playlist: Playlist, items: PlaylistItem[], index: number) => void;
  onReorderItem: (playlistId: string, fromIndex: number, toIndex: number) => void;
  onRemovePlaylistItem: (playlistId: string, mediaId: string) => void;
  showThumbnails?: boolean;
  selectedMediaId?: string | null;
  onSelectMedia?: (item: NonNullable<PlaylistItem['media']> | null) => void;
  onPlaylistContextMenu?: (e: React.MouseEvent, pl: Playlist) => void;
  onMediaContextMenu?: (
    e: React.MouseEvent,
    item: NonNullable<PlaylistItem['media']>,
    playlistRemove: () => void
  ) => void;
}

const SUPPORTED_VIDEO_EXTENSIONS = new Set([
  '.mp4',
  '.mkv',
  '.avi',
  '.mov',
  '.webm',
  '.flv',
  '.ts',
  '.m4v',
]);

const extractVideoFilePaths = (fileList: FileList): string[] => {
  const result: string[] = [];
  for (let i = 0; i < fileList.length; i++) {
    const file = fileList[i];
    if (!file) continue;
    let path = '';
    if (window.nosvedAPI?.getPathForFile) {
      try {
        path = window.nosvedAPI.getPathForFile(file);
      } catch {
        // Fallback
      }
    }
    if (!path && (file as unknown as { path?: string }).path) {
      path = (file as unknown as { path: string }).path;
    }
    if (path) {
      const ext = path.slice(path.lastIndexOf('.')).toLowerCase();
      if (SUPPORTED_VIDEO_EXTENSIONS.has(ext)) {
        result.push(path);
      }
    }
  }
  return result;
};

export const PlaylistsView: React.FC<PlaylistsViewProps> = React.memo(({
  playlists,
  selectedPlaylistId,
  selectedPlaylistDetails,
  activePlaylist,
  showThumbnails = true,
  selectedMediaId = null,
  onSelectMedia,
  onSelectPlaylist,
  onOpenNewPlaylistModal,
  onOpenRenamePlaylistModal,
  onOpenDeletePlaylistModal,
  onOpenAddFromLibraryModal,
  onPickFiles,
  onAddFiles,
  onPlayPlaylistItem,
  onReorderItem,
  onRemovePlaylistItem,
  onPlaylistContextMenu,
  onMediaContextMenu,
}) => {
  const [isDraggingOverDetails, setIsDraggingOverDetails] = useState(false);
  const [dragOverPlaylistId, setDragOverPlaylistId] = useState<string | null>(null);
  const [mobilePane, setMobilePane] = useState<'list' | 'detail'>('list');
  const containerRef = useRef<HTMLDivElement>(null);
  const containerWidth = useContainerWidth(containerRef);
  const isSinglePane = containerWidth > 0 && containerWidth < 768;
  const dragCounterRef = useRef(0);

  const [itemsViewMode, setItemsViewMode] = useState<'grid' | 'list'>(() => {
    try {
      return (localStorage.getItem('nosved_playlist_view_mode') as 'grid' | 'list') || 'list';
    } catch {
      return 'list';
    }
  });

  const handleSetItemsViewMode = (mode: 'grid' | 'list') => {
    setItemsViewMode(mode);
    try {
      localStorage.setItem('nosved_playlist_view_mode', mode);
    } catch {}
  };

  const handleDetailsDragEnter = (e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    dragCounterRef.current += 1;
    if (e.dataTransfer.items && e.dataTransfer.items.length > 0) {
      setIsDraggingOverDetails(true);
    }
  };

  const handleDetailsDragOver = (e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    e.dataTransfer.dropEffect = 'copy';
  };

  const handleDetailsDragLeave = (e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    dragCounterRef.current -= 1;
    if (dragCounterRef.current <= 0) {
      dragCounterRef.current = 0;
      setIsDraggingOverDetails(false);
    }
  };

  const handleDetailsDrop = async (e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    dragCounterRef.current = 0;
    setIsDraggingOverDetails(false);

    if (!selectedPlaylistDetails) return;
    const paths = extractVideoFilePaths(e.dataTransfer.files);
    if (paths.length > 0) {
      await onAddFiles(selectedPlaylistDetails.playlist.id, paths);
    }
  };

  return (
    <div ref={containerRef} className="flex-1 min-h-0 min-w-0 overflow-hidden flex h-full w-full select-none">
      {/* Playlists Sidebar */}
      {(!isSinglePane || mobilePane === 'list') && (
      <div
        className={`${
          isSinglePane ? 'w-full' : 'w-[280px] min-w-[280px] border-r border-border'
        } bg-surface-muted/50 flex flex-col p-4 gap-4 overflow-y-auto shrink-0 h-full`}
      >
        <div className="flex items-center justify-between">
          <span className="text-xs font-bold uppercase tracking-wider text-muted-foreground">
            Playlists ({playlists.length})
          </span>
          <button
            type="button"
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-primary text-primary-foreground font-semibold text-xs shadow hover:scale-[1.02] active:scale-[0.98] transition-transform cursor-pointer border-none outline-none focus-visible:ring-2 focus-visible:ring-primary"
            onClick={onOpenNewPlaylistModal}
            aria-label="Create new playlist"
          >
            <Plus size={14} />
            <span>New</span>
          </button>
        </div>

        {playlists.length === 0 ? (
          <div className="flex-1 flex flex-col items-center justify-center gap-3 text-center p-6 text-muted-foreground my-auto">
            <ListMusic size={32} className="text-primary/50" />
            <p className="text-xs">No playlists yet. Create your first playlist!</p>
          </div>
        ) : (
          <div className="flex flex-col gap-1.5">
            {playlists.map((pl) => {
              const isDragTarget = dragOverPlaylistId === pl.id;
              const isSelected = selectedPlaylistId === pl.id;

              return (
                <div
                  key={pl.id}
                  className={`rounded-xl p-3 border transition-all cursor-pointer flex items-center justify-between gap-2 group relative ${
                    isDragTarget
                      ? 'ring-2 ring-primary border-primary bg-primary/20 scale-[1.02] shadow-md'
                      : isSelected
                      ? 'bg-primary-container text-on-primary-container border-primary/30 shadow-sm'
                      : 'bg-surface border-border hover:bg-surface-elevated text-foreground'
                  }`}
                  onClick={() => {
                    onSelectPlaylist(pl.id);
                    if (isSinglePane) setMobilePane('detail');
                  }}
                  onContextMenu={(e) => onPlaylistContextMenu?.(e, pl)}
                  onDragOver={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    e.dataTransfer.dropEffect = 'copy';
                    if (dragOverPlaylistId !== pl.id) {
                      setDragOverPlaylistId(pl.id);
                    }
                  }}
                  onDragLeave={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    if (dragOverPlaylistId === pl.id) {
                      setDragOverPlaylistId(null);
                    }
                  }}
                  onDrop={async (e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    setDragOverPlaylistId(null);
                    const paths = extractVideoFilePaths(e.dataTransfer.files);
                    if (paths.length > 0) {
                      await onAddFiles(pl.id, paths);
                    }
                  }}
                >
                  <div className="flex flex-col min-w-0 flex-1">
                    <span className="text-sm font-semibold truncate" title={pl.name}>
                      {pl.name}
                    </span>
                    {isDragTarget ? (
                      <span className="text-[11px] text-primary font-semibold flex items-center gap-1 animate-pulse">
                        <UploadCloud size={12} />
                        Drop to add videos
                      </span>
                    ) : (
                      <span className="text-[11px] opacity-75">
                        {pl.itemCount ?? 0} {pl.itemCount === 1 ? 'video' : 'videos'}
                      </span>
                    )}
                  </div>
                  <div
                    className="flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity"
                    onClick={(e) => e.stopPropagation()}
                  >
                    <button
                      type="button"
                      className="p-1 rounded text-muted-foreground hover:text-primary hover:bg-surface-muted border-none bg-transparent cursor-pointer"
                      onClick={() => onOpenRenamePlaylistModal(pl)}
                      title="Rename Playlist"
                      aria-label="Rename Playlist"
                    >
                      <Edit2 size={12} />
                    </button>
                    <button
                      type="button"
                      className="p-1 rounded text-muted-foreground hover:text-destructive hover:bg-destructive/10 border-none bg-transparent cursor-pointer"
                      onClick={() => onOpenDeletePlaylistModal(pl)}
                      title="Delete Playlist"
                      aria-label="Delete Playlist"
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
      )}

      {/* Playlist Details Pane */}
      {(!isSinglePane || mobilePane === 'detail') && (
      <div
        className="flex-1 min-w-0 min-h-0 flex flex-col overflow-y-auto overflow-x-hidden px-[var(--page-pad-x)] py-[var(--page-pad-y)] gap-6 max-w-[1200px] relative"
        onDragEnter={handleDetailsDragEnter}
        onDragOver={handleDetailsDragOver}
        onDragLeave={handleDetailsDragLeave}
        onDrop={handleDetailsDrop}
      >
        {/* Drag and Drop Backdrop Overlay */}
        {isDraggingOverDetails && selectedPlaylistDetails && (
          <div className="absolute inset-4 rounded-2xl border-2 border-dashed border-primary bg-background/90 backdrop-blur-md z-30 flex flex-col items-center justify-center gap-3 pointer-events-none shadow-2xl">
            <div className="w-16 h-16 rounded-2xl bg-primary text-primary-foreground flex items-center justify-center shadow-lg">
              <UploadCloud size={32} />
            </div>
            <div className="text-center">
              <p className="text-base font-bold text-foreground">
                Drop videos to add to {selectedPlaylistDetails.playlist.name}
              </p>
              <p className="text-xs text-muted-foreground mt-1">
                Release mouse to add video files directly into this playlist
              </p>
            </div>
          </div>
        )}

        {!selectedPlaylistDetails ? (
          <div className="flex-1 flex flex-col items-center justify-center gap-4 text-center p-12 text-muted-foreground my-auto">
            <div className="w-16 h-16 rounded-2xl bg-surface-muted border border-border flex items-center justify-center text-primary/60">
              <ListMusic size={36} />
            </div>
            <h3 className="text-lg font-semibold text-foreground">No Playlist Selected</h3>
            <p className="text-sm max-w-sm">Select a playlist from the sidebar or create a new one to view and manage items.</p>
          </div>
        ) : (
          <>
            <div className="flex items-center justify-between gap-3 flex-wrap pb-4 border-b border-border">
              <div className="flex items-center gap-3 min-w-0">
                {isSinglePane && (
                  <button
                    type="button"
                    onClick={() => setMobilePane('list')}
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-surface-elevated hover:bg-surface-muted text-foreground border border-border text-xs font-semibold cursor-pointer shrink-0"
                  >
                    <ArrowLeft size={14} />
                    <span>Playlists</span>
                  </button>
                )}
                <div className="min-w-0">
                  <h3 className="text-2xl max-sm:text-lg font-bold text-foreground truncate">
                    {selectedPlaylistDetails.playlist.name}
                  </h3>
                  <div className="flex items-center gap-2 text-xs text-muted-foreground mt-1 flex-wrap">
                  <span>{selectedPlaylistDetails.items.length} videos</span>
                  <span>&bull;</span>
                  <span>
                    Total Duration:{' '}
                    {formatTime(
                      selectedPlaylistDetails.items.reduce(
                        (acc, it) => acc + (it.media?.duration ?? 0),
                        0
                      )
                    )}
                  </span>
                </div>
              </div>
              </div>
              <div className="flex items-center gap-2 flex-wrap">
                <div className="flex items-center bg-surface-dim p-0.5 rounded-xl border border-border">
                  <button
                    type="button"
                    onClick={() => handleSetItemsViewMode('grid')}
                    className={`p-1.5 rounded-lg transition-colors cursor-pointer border-none ${
                      itemsViewMode === 'grid'
                        ? 'bg-surface-elevated text-primary shadow-sm'
                        : 'text-muted-foreground hover:text-foreground bg-transparent'
                    }`}
                    title="Grid View"
                    aria-label="Grid View"
                  >
                    <LayoutGrid size={15} />
                  </button>
                  <button
                    type="button"
                    onClick={() => handleSetItemsViewMode('list')}
                    className={`p-1.5 rounded-lg transition-colors cursor-pointer border-none ${
                      itemsViewMode === 'list'
                        ? 'bg-surface-elevated text-primary shadow-sm'
                        : 'text-muted-foreground hover:text-foreground bg-transparent'
                    }`}
                    title="List View"
                    aria-label="List View"
                  >
                    <List size={15} />
                  </button>
                </div>
                <button
                  type="button"
                  className="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-primary text-primary-foreground font-semibold text-sm shadow hover:scale-[1.02] active:scale-[0.98] transition-transform cursor-pointer border-none disabled:opacity-40 disabled:cursor-not-allowed outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  disabled={selectedPlaylistDetails.items.length === 0}
                  onClick={() => {
                    if (selectedPlaylistDetails.items.length > 0) {
                      onPlayPlaylistItem(
                        selectedPlaylistDetails.playlist,
                        selectedPlaylistDetails.items,
                        0
                      );
                    }
                  }}
                  aria-label="Play all playlist items"
                >
                  <Play size={16} />
                  <span>Play All</span>
                </button>
                <button
                  type="button"
                  className="inline-flex items-center gap-2 px-3.5 py-2 rounded-xl bg-surface-elevated hover:bg-surface-muted text-foreground border border-border font-medium text-sm transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary shadow-sm"
                  onClick={() => onPickFiles(selectedPlaylistDetails.playlist.id)}
                  title="Open Explorer to select videos to add"
                  aria-label="Add videos from storage"
                >
                  <FolderPlus size={15} className="text-primary" />
                  <span>Add Videos</span>
                </button>
                <button
                  type="button"
                  className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl bg-surface hover:bg-surface-elevated text-muted-foreground hover:text-foreground border border-border font-medium text-xs transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  onClick={onOpenAddFromLibraryModal}
                  title="Select videos from your library"
                  aria-label="Add videos from library"
                >
                  <Plus size={14} />
                  <span>From Library</span>
                </button>
              </div>
            </div>

            {selectedPlaylistDetails.items.length === 0 ? (
              <div className="flex-1 flex flex-col items-center justify-center gap-4 text-center p-12 text-muted-foreground my-auto">
                <div className="w-16 h-16 rounded-2xl bg-surface-muted border border-border flex items-center justify-center text-primary/60">
                  <Video size={36} />
                </div>
                <h3 className="text-lg font-semibold text-foreground">Playlist is Empty</h3>
                <p className="text-sm max-w-sm">
                  Add video files from storage, drag & drop files directly here, or select from your library.
                </p>
                <div className="flex items-center gap-3 mt-1">
                  <button
                    type="button"
                    className="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl bg-primary text-primary-foreground font-semibold text-sm shadow hover:scale-[1.02] active:scale-[0.98] transition-transform cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary border-none"
                    onClick={() => onPickFiles(selectedPlaylistDetails.playlist.id)}
                  >
                    <FolderPlus size={16} />
                    <span>Add Videos from Storage</span>
                  </button>
                  <button
                    type="button"
                    className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-surface-elevated hover:bg-surface-muted text-foreground border border-border font-medium text-sm transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary"
                    onClick={onOpenAddFromLibraryModal}
                  >
                    <Plus size={15} />
                    <span>From Library</span>
                  </button>
                </div>
              </div>
            ) : itemsViewMode === 'list' ? (
              <div data-media-nav-container className="flex flex-col gap-2">
                {selectedPlaylistDetails.items.map((item, idx) => {
                  const isCurrentlyPlaying =
                    activePlaylist?.playlistId === selectedPlaylistDetails.playlist.id &&
                    activePlaylist?.currentIndex === idx;
                  const isSelected = Boolean(item.media && selectedMediaId === item.media.id);
                  const navMediaList = selectedPlaylistDetails.items
                    .map((p) => p.media)
                    .filter((m): m is NonNullable<PlaylistItem['media']> => Boolean(m));
                  return (
                    <div
                      key={item.id}
                      data-media-nav-item
                      tabIndex={0}
                      className={`rounded-xl p-3 bg-surface border hover:border-primary/50 transition-all flex items-center gap-3.5 group cursor-pointer outline-none ${
                        isSelected
                          ? 'border-primary ring-2 ring-primary bg-primary-container/15'
                          : isCurrentlyPlaying
                          ? 'border-primary ring-1 ring-primary/40 bg-primary-container/20'
                          : 'border-border'
                      } ${item.media?.isMissing ? 'opacity-50' : ''}`}
                      onClick={() => item.media && onSelectMedia?.(item.media)}
                      onDoubleClick={() => {
                        if (!item.media?.isMissing) {
                          onPlayPlaylistItem(
                            selectedPlaylistDetails.playlist,
                            selectedPlaylistDetails.items,
                            idx
                          );
                        }
                      }}
                      onKeyDown={(e) => {
                        if (!item.media) return;
                        const mediaIdx = navMediaList.findIndex((m) => m.id === item.media?.id);
                        if (mediaIdx === -1) return;
                        handleMediaGridKeyDown(
                          e,
                          navMediaList,
                          mediaIdx,
                          (next) => onSelectMedia?.(next),
                          () => {
                            if (!item.media?.isMissing) {
                              onPlayPlaylistItem(
                                selectedPlaylistDetails.playlist,
                                selectedPlaylistDetails.items,
                                idx
                              );
                            }
                          }
                        );
                      }}
                      onContextMenu={(e) => {
                        if (item.media) {
                          onSelectMedia?.(item.media);
                          onMediaContextMenu?.(e, item.media, () =>
                            onRemovePlaylistItem(selectedPlaylistDetails.playlist.id, item.mediaId)
                          );
                        }
                      }}
                    >
                      <span className="text-xs font-mono text-muted-foreground w-6 text-center">{idx + 1}</span>
                      <div className="w-16 h-10 rounded-lg bg-surface-dim overflow-hidden shrink-0 flex items-center justify-center relative">
                        <VideoThumbnail
                          thumbnailKey={item.media?.thumbnailKey}
                          mediaId={item.media?.id}
                          fileName={item.media?.fileName}
                          showThumbnails={showThumbnails}
                          fallbackIconSize={16}
                        />
                      </div>
                      <div className="flex flex-col min-w-0 flex-1">
                        <span className="text-sm font-medium text-foreground truncate" title={item.media?.fileName}>
                          {item.media?.fileName ?? 'Unknown file'}
                        </span>
                        <div className="flex items-center gap-2 text-xs text-muted-foreground">
                          <span>{formatTime(item.media?.duration)}</span>
                          {item.media?.videoHeight && (
                            <>
                              <span>&bull;</span>
                              <span>
                                {item.media.videoHeight >= 1080
                                  ? `${item.media.videoHeight}p`
                                  : `${item.media.videoWidth}x${item.media.videoHeight}`}
                              </span>
                            </>
                          )}
                          {item.media?.isMissing && (
                            <span className="text-destructive font-bold text-[10px]">
                              Missing
                            </span>
                          )}
                        </div>
                      </div>
                      <div className="flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                        <button
                          type="button"
                          className="p-1 rounded text-muted-foreground hover:text-primary hover:bg-surface-elevated disabled:opacity-20 cursor-pointer border-none bg-transparent"
                          disabled={idx === 0}
                          onClick={() =>
                            onReorderItem(
                              selectedPlaylistDetails.playlist.id,
                              idx,
                              idx - 1
                            )
                          }
                          title="Move Up"
                          aria-label="Move Up"
                        >
                          <ArrowUp size={14} />
                        </button>
                        <button
                          type="button"
                          className="p-1 rounded text-muted-foreground hover:text-primary hover:bg-surface-elevated disabled:opacity-20 cursor-pointer border-none bg-transparent"
                          disabled={idx === selectedPlaylistDetails.items.length - 1}
                          onClick={() =>
                            onReorderItem(
                              selectedPlaylistDetails.playlist.id,
                              idx,
                              idx + 1
                            )
                          }
                          title="Move Down"
                          aria-label="Move Down"
                        >
                          <ArrowDown size={14} />
                        </button>
                      </div>
                      <div className="flex items-center gap-1.5 shrink-0">
                        <button
                          type="button"
                          className="w-8 h-8 rounded-full bg-primary text-primary-foreground flex items-center justify-center cursor-pointer hover:scale-105 transition-transform disabled:opacity-40 border-none outline-none focus-visible:ring-2 focus-visible:ring-primary"
                          disabled={item.media?.isMissing}
                          onClick={() =>
                            onPlayPlaylistItem(
                              selectedPlaylistDetails.playlist,
                              selectedPlaylistDetails.items,
                              idx
                            )
                          }
                          title="Play from here"
                          aria-label="Play from here"
                        >
                          <Play size={14} />
                        </button>
                        <button
                          type="button"
                          className="p-1.5 rounded-lg text-muted-foreground hover:text-destructive hover:bg-destructive/10 transition-colors cursor-pointer border-none bg-transparent outline-none focus-visible:ring-2 focus-visible:ring-destructive"
                          onClick={() =>
                            onRemovePlaylistItem(
                              selectedPlaylistDetails.playlist.id,
                              item.mediaId
                            )
                          }
                          title="Remove from Playlist"
                          aria-label="Remove from Playlist"
                        >
                          <Trash2 size={14} />
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            ) : (
              /* Grid Mode View */
              <div
                data-media-nav-container
                className="fluid-media-grid"
              >
                {selectedPlaylistDetails.items.map((item, idx) => {
                  const isCurrentlyPlaying =
                    activePlaylist?.playlistId === selectedPlaylistDetails.playlist.id &&
                    activePlaylist?.currentIndex === idx;
                  const isSelected = Boolean(item.media && selectedMediaId === item.media.id);
                  const navMediaList = selectedPlaylistDetails.items
                    .map((p) => p.media)
                    .filter((m): m is NonNullable<PlaylistItem['media']> => Boolean(m));
                  return (
                    <div
                      key={item.id}
                      data-media-nav-item
                      tabIndex={0}
                      className={`rounded-xl overflow-hidden bg-surface border hover:border-primary/50 hover:shadow-md transition-all duration-200 group flex flex-col relative cursor-pointer outline-none ${
                        isSelected
                          ? 'border-primary ring-2 ring-primary bg-primary-container/15 shadow-md'
                          : isCurrentlyPlaying
                          ? 'border-primary ring-2 ring-primary/60 bg-primary-container/10'
                          : 'border-border'
                      } ${item.media?.isMissing ? 'opacity-50' : ''}`}
                      onClick={() => item.media && onSelectMedia?.(item.media)}
                      onDoubleClick={() => {
                        if (!item.media?.isMissing) {
                          onPlayPlaylistItem(
                            selectedPlaylistDetails.playlist,
                            selectedPlaylistDetails.items,
                            idx
                          );
                        }
                      }}
                      onKeyDown={(e) => {
                        if (!item.media) return;
                        const mediaIdx = navMediaList.findIndex((m) => m.id === item.media?.id);
                        if (mediaIdx === -1) return;
                        handleMediaGridKeyDown(
                          e,
                          navMediaList,
                          mediaIdx,
                          (next) => onSelectMedia?.(next),
                          () => {
                            if (!item.media?.isMissing) {
                              onPlayPlaylistItem(
                                selectedPlaylistDetails.playlist,
                                selectedPlaylistDetails.items,
                                idx
                              );
                            }
                          }
                        );
                      }}
                      onContextMenu={(e) => {
                        if (item.media) {
                          onSelectMedia?.(item.media);
                          onMediaContextMenu?.(e, item.media, () =>
                            onRemovePlaylistItem(selectedPlaylistDetails.playlist.id, item.mediaId)
                          );
                        }
                      }}
                    >
                      <div className="aspect-video w-full relative bg-surface-dim overflow-hidden flex items-center justify-center">
                        <VideoThumbnail
                          thumbnailKey={item.media?.thumbnailKey}
                          mediaId={item.media?.id}
                          fileName={item.media?.fileName}
                          showThumbnails={showThumbnails}
                          fallbackIconSize={28}
                          imgClassName="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                        />
                        <span className="absolute top-2 left-2 px-2 py-0.5 rounded-md bg-black/75 backdrop-blur text-xs font-mono font-bold text-white shadow">
                          #{idx + 1}
                        </span>
                        {item.media?.duration && (
                          <span className="absolute bottom-2 right-2 px-1.5 py-0.5 rounded bg-black/80 backdrop-blur text-[10px] font-mono font-medium text-white">
                            {formatTime(item.media.duration)}
                          </span>
                        )}
                        <div
                          className="absolute inset-0 bg-black/40 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity cursor-pointer"
                          onClick={() => {
                            if (!item.media?.isMissing) {
                              onPlayPlaylistItem(
                                selectedPlaylistDetails.playlist,
                                selectedPlaylistDetails.items,
                                idx
                              );
                            }
                          }}
                        >
                          <div className="w-10 h-10 rounded-full bg-primary text-primary-foreground flex items-center justify-center shadow hover:scale-110 transition-transform">
                            <Play size={20} />
                          </div>
                        </div>
                      </div>

                      <div className="p-3 flex flex-col gap-1.5 flex-1 justify-between">
                        <div className="flex flex-col min-w-0">
                          <span className="text-sm font-semibold text-foreground truncate" title={item.media?.fileName}>
                            {item.media?.fileName ?? 'Unknown file'}
                          </span>
                          <div className="flex items-center gap-1.5 text-xs text-muted-foreground mt-0.5">
                            {item.media?.videoHeight && (
                              <span>
                                {item.media.videoHeight >= 1080
                                  ? `${item.media.videoHeight}p`
                                  : `${item.media.videoWidth}x${item.media.videoHeight}`}
                              </span>
                            )}
                            {item.media?.isMissing && (
                              <span className="text-destructive font-bold text-[10px]">
                                Missing
                              </span>
                            )}
                          </div>
                        </div>

                        <div className="flex items-center justify-between pt-2 border-t border-border/60 mt-1">
                          <div className="flex items-center gap-1">
                            <button
                              type="button"
                              className="p-1 rounded text-muted-foreground hover:text-primary hover:bg-surface-elevated disabled:opacity-20 cursor-pointer border-none bg-transparent"
                              disabled={idx === 0}
                              onClick={() =>
                                onReorderItem(
                                  selectedPlaylistDetails.playlist.id,
                                  idx,
                                  idx - 1
                                )
                              }
                              title="Move Up"
                              aria-label="Move Up"
                            >
                              <ArrowUp size={13} />
                            </button>
                            <button
                              type="button"
                              className="p-1 rounded text-muted-foreground hover:text-primary hover:bg-surface-elevated disabled:opacity-20 cursor-pointer border-none bg-transparent"
                              disabled={idx === selectedPlaylistDetails.items.length - 1}
                              onClick={() =>
                                onReorderItem(
                                  selectedPlaylistDetails.playlist.id,
                                  idx,
                                  idx + 1
                                )
                              }
                              title="Move Down"
                              aria-label="Move Down"
                            >
                              <ArrowDown size={13} />
                            </button>
                          </div>
                          <button
                            type="button"
                            className="p-1 rounded text-muted-foreground hover:text-destructive hover:bg-destructive/10 transition-colors cursor-pointer border-none bg-transparent"
                            onClick={() =>
                              onRemovePlaylistItem(
                                selectedPlaylistDetails.playlist.id,
                                item.mediaId
                              )
                            }
                            title="Remove from Playlist"
                            aria-label="Remove from Playlist"
                          >
                            <Trash2 size={13} />
                          </button>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </>
        )}
      </div>
      )}
    </div>
  );
});
