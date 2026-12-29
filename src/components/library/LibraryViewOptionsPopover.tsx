import React, { useEffect, useRef, useState } from 'react';
import {
  ArrowDownWideNarrow,
  ArrowUpNarrowWide,
  Check,
  ChevronDown,
  Film,
  FolderTree,
  Folders,
  LayoutGrid,
  List,
  SlidersHorizontal,
} from 'lucide-react';
import type {
  LibraryLayoutMode,
  LibrarySortBy,
  LibrarySortOrder,
  LibraryViewMode,
} from '../../types/settings';

interface LibraryViewOptionsPopoverProps {
  viewMode: LibraryViewMode;
  layoutMode: LibraryLayoutMode;
  sortBy: LibrarySortBy;
  sortOrder: LibrarySortOrder;
  onChangeViewMode: (mode: LibraryViewMode) => void;
  onChangeLayoutMode: (mode: LibraryLayoutMode) => void;
  onChangeSortBy: (sort: LibrarySortBy) => void;
  onChangeSortOrder: (order: LibrarySortOrder) => void;
}

const VIEW_MODES: Array<{
  id: LibraryViewMode;
  label: string;
  desc: string;
  icon: React.FC<{ size?: number; className?: string }>;
}> = [
  {
    id: 'all-videos',
    label: 'All Videos',
    desc: 'Every video across selected folders',
    icon: Film,
  },
  {
    id: 'explorer',
    label: 'Explorer',
    desc: 'Real-time folder & subfolder hierarchy',
    icon: FolderTree,
  },
  {
    id: 'all-folders',
    label: 'All Folders',
    desc: 'All folders & subfolders at one level',
    icon: Folders,
  },
];

const SORT_OPTIONS: Array<{ id: LibrarySortBy; label: string }> = [
  { id: 'name', label: 'Name' },
  { id: 'date', label: 'Date Modified' },
  { id: 'duration', label: 'Duration' },
  { id: 'size', label: 'Size' },
];

export const LibraryViewOptionsPopover: React.FC<LibraryViewOptionsPopoverProps> = ({
  viewMode,
  layoutMode,
  sortBy,
  sortOrder,
  onChangeViewMode,
  onChangeLayoutMode,
  onChangeSortBy,
  onChangeSortOrder,
}) => {
  const [isOpen, setIsOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!isOpen) return;

    const handleMouseDown = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setIsOpen(false);
      }
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        setIsOpen(false);
      }
    };

    window.addEventListener('mousedown', handleMouseDown);
    window.addEventListener('keydown', handleKeyDown, true);
    return () => {
      window.removeEventListener('mousedown', handleMouseDown);
      window.removeEventListener('keydown', handleKeyDown, true);
    };
  }, [isOpen]);

  const activeMeta = VIEW_MODES.find((m) => m.id === viewMode) ?? VIEW_MODES[1]!;
  const ActiveIcon = activeMeta.icon;

  return (
    <div ref={containerRef} className="relative">
      <button
        type="button"
        onClick={() => setIsOpen((prev) => !prev)}
        aria-expanded={isOpen}
        aria-haspopup="dialog"
        className={`inline-flex items-center gap-2 px-3 py-1.5 rounded-xl border text-xs font-semibold cursor-pointer transition shadow-sm ${
          isOpen
            ? 'bg-primary-container text-on-primary-container border-primary/40'
            : 'bg-surface border-border hover:bg-surface-elevated text-foreground'
        }`}
        title="View Options (Default Mode, Layout & Sort)"
      >
        <ActiveIcon size={14} className="text-primary shrink-0" />
        <span>{activeMeta.label}</span>
        <ChevronDown
          size={13}
          className={`text-muted-foreground transition-transform duration-150 ${
            isOpen ? 'rotate-180' : ''
          }`}
        />
      </button>

      {isOpen && (
        <div
          role="dialog"
          aria-label="Library View Options"
          className="absolute right-0 mt-2 w-[min(calc(100vw-24px),320px)] rounded-2xl bg-surface border border-border shadow-2xl p-4 flex flex-col gap-4 z-50"
        >
          {/* Default View Mode */}
          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-bold uppercase tracking-wider text-muted-foreground flex items-center gap-1.5">
                <SlidersHorizontal size={12} className="text-primary" />
                View Mode (Default)
              </span>
            </div>
            <div className="flex flex-col gap-1.5">
              {VIEW_MODES.map(({ id, label, desc, icon: Icon }) => {
                const selected = viewMode === id;
                return (
                  <button
                    key={id}
                    type="button"
                    onClick={() => {
                      onChangeViewMode(id);
                      setIsOpen(false);
                    }}
                    className={`w-full flex items-center justify-between gap-2.5 px-3 py-2 rounded-xl border text-left cursor-pointer transition ${
                      selected
                        ? 'bg-primary-container/90 text-on-primary-container border-primary/40 shadow-sm'
                        : 'bg-surface-muted/50 hover:bg-surface-elevated text-foreground border-border/60'
                    }`}
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <Icon
                        size={16}
                        className={selected ? 'text-primary shrink-0' : 'text-muted-foreground shrink-0'}
                      />
                      <div className="flex flex-col min-w-0">
                        <span className="text-xs font-semibold truncate">{label}</span>
                        <span
                          className={`text-[10px] truncate ${
                            selected ? 'text-on-primary-container/80' : 'text-muted-foreground'
                          }`}
                        >
                          {desc}
                        </span>
                      </div>
                    </div>
                    {selected && <Check size={14} className="text-primary shrink-0" />}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Layout */}
          <div className="flex flex-col gap-2 pt-2 border-t border-border/60">
            <span className="text-[11px] font-bold uppercase tracking-wider text-muted-foreground">
              Layout
            </span>
            <div className="grid grid-cols-2 gap-1.5 bg-surface-muted/60 p-1 rounded-xl border border-border/60">
              <button
                type="button"
                onClick={() => onChangeLayoutMode('grid')}
                className={`inline-flex items-center justify-center gap-1.5 py-1.5 rounded-lg text-xs font-semibold cursor-pointer border-none transition ${
                  layoutMode === 'grid'
                    ? 'bg-primary text-primary-foreground shadow-sm'
                    : 'bg-transparent text-muted-foreground hover:text-foreground'
                }`}
              >
                <LayoutGrid size={13} />
                <span>Grid</span>
              </button>
              <button
                type="button"
                onClick={() => onChangeLayoutMode('list')}
                className={`inline-flex items-center justify-center gap-1.5 py-1.5 rounded-lg text-xs font-semibold cursor-pointer border-none transition ${
                  layoutMode === 'list'
                    ? 'bg-primary text-primary-foreground shadow-sm'
                    : 'bg-transparent text-muted-foreground hover:text-foreground'
                }`}
              >
                <List size={13} />
                <span>List</span>
              </button>
            </div>
          </div>

          {/* Sort By + Order */}
          <div className="flex flex-col gap-2 pt-2 border-t border-border/60">
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-bold uppercase tracking-wider text-muted-foreground">
                Sort By
              </span>
              <button
                type="button"
                onClick={() => onChangeSortOrder(sortOrder === 'asc' ? 'desc' : 'asc')}
                className="inline-flex items-center gap-1 px-2 py-0.5 rounded-lg bg-surface-muted hover:bg-surface-elevated border border-border text-[11px] font-medium text-foreground cursor-pointer transition"
                title={sortOrder === 'asc' ? 'Ascending' : 'Descending'}
              >
                {sortOrder === 'asc' ? (
                  <>
                    <ArrowUpNarrowWide size={12} className="text-primary" />
                    <span>Asc</span>
                  </>
                ) : (
                  <>
                    <ArrowDownWideNarrow size={12} className="text-primary" />
                    <span>Desc</span>
                  </>
                )}
              </button>
            </div>
            <div className="grid grid-cols-2 gap-1.5">
              {SORT_OPTIONS.map(({ id, label }) => {
                const selected = sortBy === id;
                return (
                  <button
                    key={id}
                    type="button"
                    onClick={() => onChangeSortBy(id)}
                    className={`px-2.5 py-1.5 rounded-xl border text-xs font-medium cursor-pointer transition ${
                      selected
                        ? 'bg-primary-container text-on-primary-container border-primary/40 font-semibold'
                        : 'bg-surface-muted/50 hover:bg-surface-elevated text-muted-foreground hover:text-foreground border-border/60'
                    }`}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
