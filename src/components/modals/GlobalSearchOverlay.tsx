import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  Search,
  X,
  Film,
  Folder,
  ListMusic,
  History,
  Play,
  Clock,
  ArrowUpDown,
  CornerDownLeft,
} from 'lucide-react';
import type { AllFolderEntry, MediaItem, Playlist } from '../../services/desktop-types';
import { formatTime, formatBytes } from '../../utils/formatters';

export type SearchCategory = 'all' | 'videos' | 'folders' | 'playlists' | 'recent';
export type SearchProgressFilter = 'all' | 'in-progress' | 'unwatched';
export type SearchSortMode = 'relevance' | 'recent' | 'name';

interface FolderEntry {
  path: string;
  name: string;
  videoCount: number;
}

type SearchResultItem =
  | { kind: 'video'; id: string; title: string; subtitle: string; score: number; media: MediaItem }
  | { kind: 'recent'; id: string; title: string; subtitle: string; score: number; media: MediaItem }
  | { kind: 'folder'; id: string; title: string; subtitle: string; score: number; folder: FolderEntry }
  | { kind: 'playlist'; id: string; title: string; subtitle: string; score: number; playlist: Playlist };

export interface GlobalSearchOverlayProps {
  isOpen: boolean;
  onClose: () => void;
  libraryItems: MediaItem[];
  allFolders?: AllFolderEntry[];
  recentItems: MediaItem[];
  playlists: Playlist[];
  onPlayMedia: (item: MediaItem) => void;
  onOpenFolder: (folderPath: string) => void;
  onOpenPlaylist: (playlistId: string) => void;
}

const CATEGORIES: { id: SearchCategory; label: string }[] = [
  { id: 'all', label: 'All' },
  { id: 'videos', label: 'Videos' },
  { id: 'folders', label: 'Folders' },
  { id: 'playlists', label: 'Playlists' },
  { id: 'recent', label: 'Recent' },
];

const INITIAL_CAP = 50;

function extractFolderPath(filePath: string): string | null {
  if (/^(https?|rtsp|rtsps|rtmp|rtmps|mms|udp):\/\//i.test(filePath)) {
    return null;
  }
  const idx = Math.max(filePath.lastIndexOf('\\'), filePath.lastIndexOf('/'));
  if (idx <= 0) return null;
  return filePath.slice(0, idx);
}

function extractFolderName(folderPath: string): string {
  const idx = Math.max(folderPath.lastIndexOf('\\'), folderPath.lastIndexOf('/'));
  return idx >= 0 ? folderPath.slice(idx + 1) || folderPath : folderPath;
}

function scoreMatch(title: string, pathOrDesc: string, queryLower: string): number {
  if (!queryLower) return 1;
  const t = title.toLowerCase();
  const p = pathOrDesc.toLowerCase();

  if (t === queryLower) return 100;
  if (t.startsWith(queryLower)) return 80;
  if (t.includes(` ${queryLower}`) || t.includes(`.${queryLower}`) || t.includes(`_${queryLower}`) || t.includes(`-${queryLower}`)) {
    return 65;
  }
  if (t.includes(queryLower)) return 45;
  if (p.includes(queryLower)) return 20;
  return 0;
}

function matchesProgressFilter(item: MediaItem, filter: SearchProgressFilter): boolean {
  if (filter === 'all') return true;
  const pos = item.lastPosition ?? 0;
  const dur = item.duration ?? 0;
  const isInProgress = pos > 5 && (dur <= 0 || pos < dur * 0.95);
  if (filter === 'in-progress') return isInProgress;
  // unwatched
  return pos <= 5;
}

const HighlightMatch: React.FC<{ text: string; query: string }> = ({ text, query }) => {
  const q = query.trim();
  if (!q) return <>{text}</>;
  const lowerText = text.toLowerCase();
  const lowerQ = q.toLowerCase();
  const idx = lowerText.indexOf(lowerQ);
  if (idx === -1) return <>{text}</>;
  const before = text.slice(0, idx);
  const match = text.slice(idx, idx + q.length);
  const after = text.slice(idx + q.length);
  return (
    <>
      {before}
      <mark className="bg-primary/25 text-primary rounded px-0.5 font-semibold">{match}</mark>
      {after}
    </>
  );
};

export const GlobalSearchOverlay: React.FC<GlobalSearchOverlayProps> = ({
  isOpen,
  onClose,
  libraryItems,
  allFolders,
  recentItems,
  playlists,
  onPlayMedia,
  onOpenFolder,
  onOpenPlaylist,
}) => {
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState<SearchCategory>('all');
  const [progressFilter, setProgressFilter] = useState<SearchProgressFilter>('all');
  const [sortMode, setSortMode] = useState<SearchSortMode>('relevance');
  const [activeIndex, setActiveIndex] = useState(0);
  const [limit, setLimit] = useState(INITIAL_CAP);

  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (isOpen) {
      previousFocusRef.current = document.activeElement as HTMLElement | null;
      setLimit(INITIAL_CAP);
      setActiveIndex(0);
      requestAnimationFrame(() => {
        inputRef.current?.focus();
        inputRef.current?.select();
      });
    } else if (previousFocusRef.current) {
      const prev = previousFocusRef.current;
      previousFocusRef.current = null;
      requestAnimationFrame(() => {
        if (prev && typeof prev.focus === 'function' && document.contains(prev)) {
          prev.focus();
        }
      });
    }
  }, [isOpen]);

  const folders = useMemo<FolderEntry[]>(() => {
    if (allFolders && allFolders.length > 0) {
      return allFolders.map((f) => ({
        path: f.path,
        name: f.name,
        videoCount: f.videoCount,
      }));
    }
    const map = new Map<string, FolderEntry>();
    for (const item of libraryItems) {
      const dir = extractFolderPath(item.filePath);
      if (!dir) continue;
      const key = dir.toLowerCase();
      const existing = map.get(key);
      if (existing) {
        existing.videoCount += 1;
      } else {
        map.set(key, {
          path: dir,
          name: extractFolderName(dir),
          videoCount: 1,
        });
      }
    }
    if (allFolders && allFolders.length > 0) {
      return allFolders.map((f) => ({
        path: f.path,
        name: f.name,
        videoCount: f.videoCount,
      }));
    }
    return Array.from(map.values());
  }, [libraryItems, allFolders]);

  const { matchedByCategory, counts } = useMemo(() => {
    const q = query.trim().toLowerCase();

    const recentMatches: SearchResultItem[] = [];
    for (const item of recentItems) {
      if (item.isMissing) continue;
      if (!matchesProgressFilter(item, progressFilter)) continue;
      const score = q ? scoreMatch(item.fileName, item.filePath, q) : 10;
      if (score > 0) {
        recentMatches.push({
          kind: 'recent',
          id: `recent:${item.id}`,
          title: item.fileName,
          subtitle: item.filePath,
          score,
          media: item,
        });
      }
    }

    const videoMatches: SearchResultItem[] = [];
    for (const item of libraryItems) {
      if (!matchesProgressFilter(item, progressFilter)) continue;
      const score = q ? scoreMatch(item.fileName, item.filePath, q) : 5;
      if (score > 0) {
        videoMatches.push({
          kind: 'video',
          id: `video:${item.id}`,
          title: item.fileName,
          subtitle: item.filePath,
          score,
          media: item,
        });
      }
    }

    const folderMatches: SearchResultItem[] = [];
    if (progressFilter === 'all') {
      for (const f of folders) {
        const score = q ? scoreMatch(f.name, f.path, q) : 3;
        if (score > 0) {
          folderMatches.push({
            kind: 'folder',
            id: `folder:${f.path}`,
            title: f.name,
            subtitle: `${f.videoCount} video${f.videoCount === 1 ? '' : 's'} · ${f.path}`,
            score,
            folder: f,
          });
        }
      }
    }

    const playlistMatches: SearchResultItem[] = [];
    if (progressFilter === 'all') {
      for (const pl of playlists) {
        const desc = `${pl.itemCount ?? 0} videos`;
        const score = q ? scoreMatch(pl.name, desc, q) : 4;
        if (score > 0) {
          playlistMatches.push({
            kind: 'playlist',
            id: `playlist:${pl.id}`,
            title: pl.name,
            subtitle: `${pl.itemCount ?? 0} video${pl.itemCount === 1 ? '' : 's'}`,
            score,
            playlist: pl,
          });
        }
      }
    }

    const sortItems = (list: SearchResultItem[]) => {
      return [...list].sort((a, b) => {
        if (sortMode === 'name') {
          return a.title.localeCompare(b.title);
        }
        if (sortMode === 'recent') {
          const timeA =
            a.kind === 'video' || a.kind === 'recent'
              ? a.media.lastOpened
              : a.kind === 'playlist'
              ? a.playlist.createdAt
              : 0;
          const timeB =
            b.kind === 'video' || b.kind === 'recent'
              ? b.media.lastOpened
              : b.kind === 'playlist'
              ? b.playlist.createdAt
              : 0;
          if (timeB !== timeA) return timeB - timeA;
        }
        if (b.score !== a.score) return b.score - a.score;
        return a.title.localeCompare(b.title);
      });
    };

    const sortedVideos = sortItems(videoMatches);
    const sortedFolders = sortItems(folderMatches);
    const sortedPlaylists = sortItems(playlistMatches);
    const sortedRecent = sortItems(recentMatches);

    const recentIds = new Set(recentItems.map((r) => r.id));

    // When query is empty in 'all', show concise quick-jump suggestions
    const allCombined = q
      ? sortItems([
          ...sortedRecent,
          ...sortedVideos.filter((v) => v.kind === 'video' && !recentIds.has(v.media.id)),
          ...sortedFolders,
          ...sortedPlaylists,
        ])
      : [
          ...sortedRecent.slice(0, 6),
          ...sortedPlaylists.slice(0, 4),
          ...sortedFolders.slice(0, 4),
          ...sortedVideos.slice(0, 6),
        ];

    return {
      matchedByCategory: {
        all: allCombined,
        videos: sortedVideos,
        folders: sortedFolders,
        playlists: sortedPlaylists,
        recent: sortedRecent,
      },
      counts: {
        all: allCombined.length,
        videos: sortedVideos.length,
        folders: sortedFolders.length,
        playlists: sortedPlaylists.length,
        recent: sortedRecent.length,
      },
    };
  }, [query, libraryItems, recentItems, playlists, folders, progressFilter, sortMode]);

  const activeList = matchedByCategory[category];
  const visibleResults = activeList.slice(0, limit);
  const remainingCount = Math.max(0, activeList.length - visibleResults.length);

  useEffect(() => {
    setActiveIndex(0);
    setLimit(INITIAL_CAP);
  }, [query, category, progressFilter, sortMode]);

  useEffect(() => {
    if (!isOpen) return;
    const container = listRef.current;
    if (!container) return;
    const activeEl = container.querySelector<HTMLElement>(`[data-search-idx="${activeIndex}"]`);
    activeEl?.scrollIntoView({ block: 'nearest' });
  }, [activeIndex, isOpen]);

  const activateResult = (entry: SearchResultItem | undefined) => {
    if (!entry) return;
    if (entry.kind === 'video' || entry.kind === 'recent') {
      if (entry.media.isMissing) return;
      onPlayMedia(entry.media);
      onClose();
    } else if (entry.kind === 'folder') {
      onOpenFolder(entry.folder.path);
      onClose();
    } else if (entry.kind === 'playlist') {
      onOpenPlaylist(entry.playlist.id);
      onClose();
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    e.stopPropagation();

    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
      return;
    }

    if (e.key === 'Tab') {
      e.preventDefault();
      const idx = CATEGORIES.findIndex((c) => c.id === category);
      const nextIdx = e.shiftKey
        ? (idx - 1 + CATEGORIES.length) % CATEGORIES.length
        : (idx + 1) % CATEGORIES.length;
      const nextCat = CATEGORIES[nextIdx];
      if (nextCat) setCategory(nextCat.id);
      return;
    }

    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (visibleResults.length > 0) {
        setActiveIndex((prev) => (prev + 1) % visibleResults.length);
      }
      return;
    }

    if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (visibleResults.length > 0) {
        setActiveIndex((prev) => (prev - 1 + visibleResults.length) % visibleResults.length);
      }
      return;
    }

    if (e.key === 'Enter') {
      e.preventDefault();
      activateResult(visibleResults[activeIndex]);
    }
  };

  if (!isOpen) return null;

  return (
    <div
      className="fixed inset-0 z-[130] bg-black/65 backdrop-blur-sm flex items-start justify-center pt-[8vh] max-sm:pt-[3vh] px-3"
      onClick={onClose}
      onKeyDown={handleKeyDown}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Global Search"
        className="w-[min(calc(100vw-24px),680px)] rounded-2xl bg-surface-elevated border border-border shadow-2xl overflow-hidden flex flex-col max-h-[calc(100vh-32px)]"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Search Input Bar */}
        <div className="flex items-center gap-3 px-4 py-3.5 border-b border-border bg-surface">
          <Search size={18} className="text-primary shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search videos, folders, playlists, or recent history..."
            className="flex-1 bg-transparent border-none outline-none text-sm text-foreground placeholder:text-muted-foreground"
          />
          {query && (
            <button
              type="button"
              onClick={() => {
                setQuery('');
                inputRef.current?.focus();
              }}
              className="p-1 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-muted border-none bg-transparent cursor-pointer"
              title="Clear search"
              aria-label="Clear search"
            >
              <X size={15} />
            </button>
          )}
          <kbd className="px-2 py-0.5 rounded bg-surface-muted border border-border text-[10px] font-mono text-muted-foreground">
            Esc
          </kbd>
        </div>

        {/* Category Tabs & Quick Filters */}
        <div className="flex items-center justify-between gap-2 px-4 max-sm:px-3 py-2 border-b border-border bg-surface-muted/40 flex-wrap">
          <div className="flex items-center gap-1 overflow-x-auto max-w-full pb-0.5">
            {CATEGORIES.map((cat) => {
              const active = category === cat.id;
              return (
                <button
                  key={cat.id}
                  type="button"
                  onClick={() => {
                    setCategory(cat.id);
                    inputRef.current?.focus();
                  }}
                  className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-semibold transition-colors cursor-pointer border ${
                    active
                      ? 'bg-primary text-primary-foreground border-primary shadow-sm'
                      : 'bg-surface text-muted-foreground border-border hover:text-foreground'
                  }`}
                >
                  <span>{cat.label}</span>
                  <span
                    className={`text-[10px] font-mono px-1 rounded ${
                      active ? 'bg-black/20 text-primary-foreground' : 'bg-surface-muted text-muted-foreground'
                    }`}
                  >
                    {counts[cat.id]}
                  </span>
                </button>
              );
            })}
          </div>

          <div className="flex items-center gap-1.5">
            <select
              aria-label="Progress filter"
              value={progressFilter}
              onChange={(e) => {
                setProgressFilter(e.target.value as SearchProgressFilter);
                inputRef.current?.focus();
              }}
              className="px-2 py-1 rounded-lg text-[11px] font-medium bg-surface border border-border text-foreground outline-none cursor-pointer"
            >
              <option value="all">All Status</option>
              <option value="in-progress">In Progress</option>
              <option value="unwatched">Unwatched</option>
            </select>

            <button
              type="button"
              onClick={() => {
                setSortMode((prev) =>
                  prev === 'relevance' ? 'recent' : prev === 'recent' ? 'name' : 'relevance'
                );
                inputRef.current?.focus();
              }}
              className="inline-flex items-center gap-1 px-2 py-1 rounded-lg text-[11px] font-medium bg-surface border border-border text-muted-foreground hover:text-foreground cursor-pointer"
              title="Cycle sort order"
            >
              <ArrowUpDown size={11} />
              <span className="capitalize">{sortMode}</span>
            </button>
          </div>
        </div>

        {/* Results List */}
        <div ref={listRef} className="flex-1 overflow-y-auto p-2 flex flex-col gap-1">
          {!query.trim() && visibleResults.length > 0 && (
            <div className="px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
              Quick Jump Suggestions
            </div>
          )}

          {visibleResults.length === 0 ? (
            <div className="py-12 px-4 text-center flex flex-col items-center gap-2 text-muted-foreground">
              <Search size={28} className="opacity-40" />
              <span className="text-sm font-medium text-foreground">No matching results</span>
              <span className="text-xs">
                Try another keyword, switch category tabs with Tab, or clear filters.
              </span>
            </div>
          ) : (
            visibleResults.map((entry, idx) => {
              const isSelected = idx === activeIndex;
              const isMissing =
                (entry.kind === 'video' || entry.kind === 'recent') && Boolean(entry.media.isMissing);

              return (
                <button
                  key={entry.id}
                  type="button"
                  data-search-idx={idx}
                  onMouseEnter={() => setActiveIndex(idx)}
                  onClick={() => activateResult(entry)}
                  disabled={isMissing}
                  className={`w-full text-left px-3 py-2.5 rounded-xl flex items-center gap-3 transition-colors cursor-pointer border ${
                    isSelected
                      ? 'bg-primary-container/70 text-on-primary-container border-primary/40 shadow-sm'
                      : 'bg-transparent text-foreground border-transparent hover:bg-surface-muted/70'
                  } ${isMissing ? 'opacity-45 cursor-not-allowed' : ''}`}
                >
                  <div
                    className={`w-8 h-8 rounded-lg flex items-center justify-center shrink-0 border ${
                      isSelected
                        ? 'bg-primary text-primary-foreground border-primary'
                        : 'bg-surface-muted text-muted-foreground border-border'
                    }`}
                  >
                    {entry.kind === 'video' && <Film size={15} />}
                    {entry.kind === 'recent' && <History size={15} />}
                    {entry.kind === 'folder' && <Folder size={15} />}
                    {entry.kind === 'playlist' && <ListMusic size={15} />}
                  </div>

                  <div className="flex flex-col min-w-0 flex-1">
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="text-xs font-semibold truncate">
                        <HighlightMatch text={entry.title} query={query} />
                      </span>
                      <span className="text-[10px] px-1.5 py-0.2 rounded bg-surface-muted text-muted-foreground border border-border/70 capitalize shrink-0">
                        {entry.kind}
                      </span>
                    </div>
                    <span className="text-[11px] text-muted-foreground truncate">
                      <HighlightMatch text={entry.subtitle} query={query} />
                    </span>
                  </div>

                  <div className="flex items-center gap-2 shrink-0 text-[11px] text-muted-foreground">
                    {(entry.kind === 'video' || entry.kind === 'recent') && (
                      <>
                        {entry.media.duration ? (
                          <span className="font-mono flex items-center gap-1">
                            <Clock size={11} />
                            {formatTime(entry.media.duration)}
                          </span>
                        ) : null}
                        {entry.media.fileSize ? (
                          <span className="font-mono max-sm:hidden">
                            {formatBytes(entry.media.fileSize)}
                          </span>
                        ) : null}
                      </>
                    )}
                    {isSelected && (
                      <span className="inline-flex items-center gap-1 text-[10px] font-semibold text-primary">
                        {entry.kind === 'video' || entry.kind === 'recent' ? (
                          <Play size={12} />
                        ) : (
                          <CornerDownLeft size={12} />
                        )}
                      </span>
                    )}
                  </div>
                </button>
              );
            })
          )}

          {remainingCount > 0 && (
            <button
              type="button"
              onClick={() => setLimit((prev) => prev + 50)}
              className="mt-1 py-2 px-3 rounded-xl text-xs font-semibold text-primary bg-surface hover:bg-surface-muted border border-border cursor-pointer"
            >
              Show more ({remainingCount} remaining)
            </button>
          )}
        </div>

        {/* Footer Hints */}
        <div className="px-4 py-2 border-t border-border bg-surface flex items-center justify-between text-[11px] text-muted-foreground flex-wrap gap-2">
          <div className="flex items-center gap-3">
            <span>
              <kbd className="px-1.5 py-0.5 rounded bg-surface-muted border border-border font-mono text-[10px]">
                ↑↓
              </kbd>{' '}
              Navigate
            </span>
            <span>
              <kbd className="px-1.5 py-0.5 rounded bg-surface-muted border border-border font-mono text-[10px]">
                Enter
              </kbd>{' '}
              Open
            </span>
            <span>
              <kbd className="px-1.5 py-0.5 rounded bg-surface-muted border border-border font-mono text-[10px]">
                Tab
              </kbd>{' '}
              Category
            </span>
          </div>
          <span>{activeList.length} results</span>
        </div>
      </div>
    </div>
  );
};
