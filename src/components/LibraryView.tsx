import React, { useMemo, useState } from 'react';
import {
  Library,
  FolderPlus,
  LayoutGrid,
  List,
  RefreshCw,
  Search,
  X,
  FolderCog,
  Trash2,
  HardDrive,
  FileVideo,
  Globe,
  AlertTriangle,
} from 'lucide-react';
import type {
  AllFolderEntry,
  ExplorerDirectoryListing,
  LibraryRootFolder,
  LiveVideoEntry,
  MediaItem,
} from '../services/desktop-types';
import type {
  LibraryLayoutMode,
  LibrarySortBy,
  LibrarySortOrder,
  LibraryViewMode,
} from '../types/settings';
import { AllVideosPanel } from './library/AllVideosPanel';
import { ExplorerPanel, sortLiveVideos } from './library/ExplorerPanel';
import { AllFoldersPanel } from './library/AllFoldersPanel';
import { LibraryViewOptionsPopover } from './library/LibraryViewOptionsPopover';
import { formatBytes } from '../utils/formatters';

interface LibraryViewProps {
  roots: LibraryRootFolder[];
  liveVideos: LiveVideoEntry[];
  allFolders: AllFolderEntry[];
  isScanning: boolean;
  lastScannedAt: number | null;
  libraryViewMode: LibraryViewMode;
  layoutMode: LibraryLayoutMode;
  sortBy: LibrarySortBy;
  sortOrder: LibrarySortOrder;
  currentFolder: string | null;
  showThumbnails?: boolean;
  selectedMediaId?: string | null;
  currentPlayingFile?: string | null;
  refreshVersion?: number;
  onChangeLibraryViewMode: (mode: LibraryViewMode) => void;
  onChangeLayoutMode: (mode: LibraryLayoutMode) => void;
  onChangeSortBy: (sort: LibrarySortBy) => void;
  onChangeSortOrder: (order: LibrarySortOrder) => void;
  onNavigateFolder: (folderPath: string | null) => void;
  onSelectFolder: () => Promise<unknown>;
  onRemoveRootFolder: (path: string) => Promise<unknown>;
  onRefreshLibrary: () => Promise<unknown>;
  getExplorerDirectory: (dirPath?: string | null) => Promise<ExplorerDirectoryListing>;
  onRequestHydrate: (paths: string[]) => void;
  onSelectMedia: (item: MediaItem | null) => void;
  onOpenVideo: (video: LiveVideoEntry, queue: LiveVideoEntry[]) => void;
  onOpenFile: () => void;
  onOpenUrl: () => void;
  onOpenAddToPlaylist: (item: MediaItem) => void;
  onVideoContextMenu: (e: React.MouseEvent, video: LiveVideoEntry) => void;
  onFolderContextMenu: (
    e: React.MouseEvent,
    folderPath: string,
    folderName: string,
    isRoot: boolean
  ) => void;
}

export const LibraryView: React.FC<LibraryViewProps> = React.memo(({
  roots,
  liveVideos,
  allFolders,
  isScanning,
  lastScannedAt,
  libraryViewMode,
  layoutMode,
  sortBy,
  sortOrder,
  currentFolder,
  showThumbnails = true,
  selectedMediaId = null,
  currentPlayingFile = null,
  refreshVersion,
  onChangeLibraryViewMode,
  onChangeLayoutMode,
  onChangeSortBy,
  onChangeSortOrder,
  onNavigateFolder,
  onSelectFolder,
  onRemoveRootFolder,
  onRefreshLibrary,
  getExplorerDirectory,
  onRequestHydrate,
  onSelectMedia,
  onOpenVideo,
  onOpenFile,
  onOpenUrl,
  onOpenAddToPlaylist,
  onVideoContextMenu,
  onFolderContextMenu,
}) => {
  const [searchQuery, setSearchQuery] = useState('');
  const [isManageFoldersOpen, setIsManageFoldersOpen] = useState(false);

  const filteredSortedAllVideos = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const filtered = q
      ? liveVideos.filter(
          (v) =>
            v.name.toLowerCase().includes(q) ||
            v.parentDir.toLowerCase().includes(q)
        )
      : liveVideos;
    return sortLiveVideos(filtered, sortBy, sortOrder);
  }, [liveVideos, searchQuery, sortBy, sortOrder]);

  return (
    <div className="flex-1 min-h-0 min-w-0 h-full overflow-y-auto overflow-x-hidden px-[var(--page-pad-x)] py-[var(--page-pad-y)] flex flex-col gap-5 max-w-[1440px] mx-auto w-full select-none">
      {/* Header & Clean Toolbar */}
      <div className="flex flex-col gap-3 pb-4 border-b border-border">
        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-3 flex-wrap min-w-0">
            <Library size={22} className="text-primary shrink-0" />
            <h2 className="text-xl font-bold text-foreground tracking-tight">Media Library</h2>
            <span className="text-xs px-2.5 py-0.5 rounded-full bg-primary-container text-on-primary-container font-semibold">
              {liveVideos.length} videos
            </span>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            {roots.length > 0 && (
              <button
                type="button"
                onClick={() => setIsManageFoldersOpen((prev) => !prev)}
                className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-xl border text-xs font-semibold cursor-pointer transition ${
                  isManageFoldersOpen
                    ? 'bg-primary-container text-on-primary-container border-primary/40'
                    : 'bg-surface border-border hover:bg-surface-elevated text-foreground'
                }`}
                title="Manage library folders"
              >
                <FolderCog size={15} />
                <span className="max-sm:hidden">Folders ({roots.length})</span>
              </button>
            )}

            <button
              type="button"
              onClick={() => {
                onSelectFolder().catch(console.error);
              }}
              className="inline-flex items-center gap-2 px-3.5 py-2 rounded-xl bg-primary text-primary-foreground text-xs font-semibold shadow-sm hover:opacity-95 active:scale-[0.98] transition cursor-pointer border-none"
            >
              <FolderPlus size={15} />
              <span>Select Folder</span>
            </button>
          </div>
        </div>

        {/* Manage Root Folders Drawer/Panel */}
        {isManageFoldersOpen && roots.length > 0 && (
          <div className="bg-surface border border-border rounded-2xl p-4 flex flex-col gap-3 shadow-sm">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-xs font-semibold text-foreground">
                <HardDrive size={14} className="text-primary" />
                <span>Watched Library Folders</span>
              </div>
              <button
                type="button"
                onClick={() => setIsManageFoldersOpen(false)}
                className="p-1 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-elevated border-none bg-transparent cursor-pointer"
                aria-label="Close folder manager"
              >
                <X size={14} />
              </button>
            </div>
            <div className="flex flex-col gap-2">
              {roots.map((root) => (
                <div
                  key={root.id}
                  className="flex items-center justify-between gap-3 px-3 py-2 rounded-xl bg-surface-muted/60 border border-border/70 text-xs"
                >
                  <div className="flex flex-col min-w-0">
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="font-semibold text-foreground truncate">{root.label}</span>
                      {!root.existsOnDisk && (
                        <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-rose-500/15 text-rose-400 text-[10px] font-semibold shrink-0">
                          <AlertTriangle size={10} />
                          Offline
                        </span>
                      )}
                    </div>
                    <span className="font-mono text-[11px] text-muted-foreground truncate" title={root.path}>
                      {root.path} &bull; {root.videoCount} videos ({formatBytes(root.totalSize)})
                    </span>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      onRemoveRootFolder(root.path).catch(console.error);
                    }}
                    className="p-1.5 rounded-lg text-muted-foreground hover:text-destructive hover:bg-destructive/10 border-none bg-transparent cursor-pointer transition shrink-0"
                    title="Remove folder from library"
                    aria-label={`Remove ${root.label}`}
                  >
                    <Trash2 size={14} />
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Filter + View Options Popover + Grid/List + Refresh */}
        {roots.length > 0 && (
          <div className="flex items-center justify-between gap-2.5 flex-wrap">
            <div className="relative flex-1 max-w-[320px] min-w-[160px]">
              <Search
                size={14}
                className="absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none"
              />
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Filter current view..."
                className="w-full pl-8 pr-7 py-1.5 rounded-xl bg-surface border border-border text-xs text-foreground placeholder:text-muted-foreground outline-none focus:border-primary transition"
              />
              {searchQuery && (
                <button
                  type="button"
                  onClick={() => setSearchQuery('')}
                  aria-label="Clear filter"
                  className="absolute right-2 top-1/2 -translate-y-1/2 p-0.5 rounded text-muted-foreground hover:text-foreground border-none bg-transparent cursor-pointer"
                >
                  <X size={12} />
                </button>
              )}
            </div>

            <div className="flex items-center gap-2 flex-wrap">
              <LibraryViewOptionsPopover
                viewMode={libraryViewMode}
                layoutMode={layoutMode}
                sortBy={sortBy}
                sortOrder={sortOrder}
                onChangeViewMode={onChangeLibraryViewMode}
                onChangeLayoutMode={onChangeLayoutMode}
                onChangeSortBy={onChangeSortBy}
                onChangeSortOrder={onChangeSortOrder}
              />

              <div className="flex items-center bg-surface border border-border rounded-xl p-0.5 shadow-sm">
                <button
                  type="button"
                  onClick={() => onChangeLayoutMode('grid')}
                  className={`p-1.5 rounded-lg transition cursor-pointer border-none ${
                    layoutMode === 'grid'
                      ? 'bg-primary text-primary-foreground shadow-sm'
                      : 'text-muted-foreground hover:text-foreground bg-transparent'
                  }`}
                  title="Grid View"
                  aria-label="Grid View"
                >
                  <LayoutGrid size={14} />
                </button>
                <button
                  type="button"
                  onClick={() => onChangeLayoutMode('list')}
                  className={`p-1.5 rounded-lg transition cursor-pointer border-none ${
                    layoutMode === 'list'
                      ? 'bg-primary text-primary-foreground shadow-sm'
                      : 'text-muted-foreground hover:text-foreground bg-transparent'
                  }`}
                  title="List View"
                  aria-label="List View"
                >
                  <List size={14} />
                </button>
              </div>

              <button
                type="button"
                disabled={isScanning}
                onClick={() => {
                  onRefreshLibrary().catch(console.error);
                }}
                title="Rescan Library Folders"
                aria-label="Rescan Library Folders"
                className="p-2 rounded-xl bg-surface border border-border hover:bg-surface-elevated text-muted-foreground hover:text-foreground cursor-pointer transition disabled:opacity-50"
              >
                <RefreshCw size={14} className={isScanning ? 'animate-spin text-primary' : ''} />
              </button>
            </div>
          </div>
        )}
      </div>

      {/* Empty State when no folders are configured */}
      {roots.length === 0 ? (
        <div className="flex-1 flex flex-col items-center justify-center gap-5 text-center p-8 my-auto">
          <div className="w-20 h-20 rounded-3xl bg-primary-container/60 border border-primary/25 flex items-center justify-center text-primary shadow-sm">
            <FolderPlus size={36} />
          </div>
          <div className="flex flex-col gap-1.5 max-w-md">
            <h3 className="text-lg font-bold text-foreground">
              Select a video folder to build your live library
            </h3>
            <p className="text-xs text-muted-foreground leading-relaxed">
              Nosved scans your folders in real time, keeps thumbnails and metadata synced automatically, and cleans up deleted files without clutter.
            </p>
          </div>
          <div className="flex flex-wrap items-center justify-center gap-2.5">
            <button
              type="button"
              onClick={() => {
                onSelectFolder().catch(console.error);
              }}
              className="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl bg-primary text-primary-foreground text-xs font-semibold shadow hover:opacity-95 transition cursor-pointer border-none"
            >
              <FolderPlus size={16} />
              <span>Select Folder</span>
            </button>
            <button
              type="button"
              onClick={onOpenFile}
              className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-surface border border-border hover:bg-surface-elevated text-foreground text-xs font-semibold transition cursor-pointer"
            >
              <FileVideo size={15} />
              <span>Open Single Video</span>
            </button>
            <button
              type="button"
              onClick={onOpenUrl}
              className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-surface border border-border hover:bg-surface-elevated text-foreground text-xs font-semibold transition cursor-pointer"
            >
              <Globe size={15} />
              <span>Open Network URL</span>
            </button>
          </div>
        </div>
      ) : libraryViewMode === 'all-videos' && !currentFolder ? (
        <AllVideosPanel
          videos={filteredSortedAllVideos}
          layoutMode={layoutMode}
          showThumbnails={showThumbnails}
          selectedMediaId={selectedMediaId}
          currentPlayingFile={currentPlayingFile}
          refreshVersion={refreshVersion}
          onSelectMedia={onSelectMedia}
          onOpenVideo={onOpenVideo}
          onAddToPlaylist={onOpenAddToPlaylist}
          onVideoContextMenu={onVideoContextMenu}
          onRequestHydrate={onRequestHydrate}
        />
      ) : libraryViewMode === 'explorer' ? (
        <ExplorerPanel
          roots={roots}
          currentPath={currentFolder}
          searchQuery={searchQuery}
          sortBy={sortBy}
          sortOrder={sortOrder}
          layoutMode={layoutMode}
          showThumbnails={showThumbnails}
          selectedMediaId={selectedMediaId}
          currentPlayingFile={currentPlayingFile}
          lastScannedAt={lastScannedAt}
          refreshVersion={refreshVersion}
          getExplorerDirectory={getExplorerDirectory}
          onNavigateFolder={onNavigateFolder}
          onSelectMedia={onSelectMedia}
          onOpenVideo={onOpenVideo}
          onAddToPlaylist={onOpenAddToPlaylist}
          onVideoContextMenu={onVideoContextMenu}
          onFolderContextMenu={onFolderContextMenu}
          onRequestHydrate={onRequestHydrate}
        />
      ) : (
        <AllFoldersPanel
          allFolders={allFolders}
          allVideos={liveVideos}
          roots={roots}
          openedFolderPath={currentFolder}
          searchQuery={searchQuery}
          sortBy={sortBy}
          sortOrder={sortOrder}
          layoutMode={layoutMode}
          showThumbnails={showThumbnails}
          selectedMediaId={selectedMediaId}
          currentPlayingFile={currentPlayingFile}
          refreshVersion={refreshVersion}
          onOpenFolder={onNavigateFolder}
          onSelectMedia={onSelectMedia}
          onOpenVideo={onOpenVideo}
          onAddToPlaylist={onOpenAddToPlaylist}
          onVideoContextMenu={onVideoContextMenu}
          onFolderContextMenu={onFolderContextMenu}
          onRequestHydrate={onRequestHydrate}
        />
      )}
    </div>
  );
});
