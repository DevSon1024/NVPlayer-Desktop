import React from 'react';
import {
  Home,
  Library,
  ListMusic,
  History,
  Settings,
  ShieldCheck,
  AlertCircle,
  Globe,
  Search,
  PanelLeftClose,
  PanelLeftOpen,
  X,
  ArrowLeft,
  ArrowRight,
} from 'lucide-react';
import { useResizablePane } from '../hooks/useResizablePane';
import { ResizeHandle } from './ResizeHandle';
import { NosvedLogo } from './NosvedLogo';
import type { LayoutMode } from '../hooks/useResponsiveLayout';

const MINI_RAIL_WIDTH = 72;
const DEFAULT_SIDEBAR_WIDTH = 220;
const COMPACT_THRESHOLD = 116;
const SNAP_COLLAPSE_THRESHOLD = 96;

export type TabType = 'home' | 'player' | 'library' | 'playlists' | 'recent' | 'settings';

interface NavbarProps {
  activeTab: TabType;
  onSelectTab: (tab: TabType) => void;
  onOpenUrlModal?: () => void;
  onOpenGlobalSearch?: () => void;
  isIsolated: boolean;
  isElectron: boolean;
  layoutMode?: LayoutMode;
  isDrawerOpen?: boolean;
  onDrawerOpenChange?: (open: boolean) => void;
  sidebarWidth?: number;
  sidebarCollapsed?: boolean;
  toggleShortcutDisplay?: string;
  onToggleCollapse?: () => void;
  onCommitSidebarLayout?: (patch: { sidebarCollapsed?: boolean; sidebarWidth?: number }) => void;
  canGoBack?: boolean;
  canGoForward?: boolean;
  backLabel?: string | null;
  forwardLabel?: string | null;
  onGoBack?: () => void;
  onGoForward?: () => void;
}

export const Navbar: React.FC<NavbarProps> = React.memo(({
  activeTab,
  onSelectTab,
  onOpenUrlModal,
  onOpenGlobalSearch,
  isIsolated,
  isElectron,
  layoutMode = 'expanded',
  isDrawerOpen = false,
  onDrawerOpenChange,
  sidebarWidth = DEFAULT_SIDEBAR_WIDTH,
  sidebarCollapsed = false,
  toggleShortcutDisplay = 'Ctrl+B',
  onToggleCollapse,
  onCommitSidebarLayout,
  canGoBack = false,
  canGoForward = false,
  backLabel,
  forwardLabel,
  onGoBack,
  onGoForward,
}) => {
  const isMediumMode = layoutMode === 'medium';
  const effectiveCollapsed = isMediumMode ? true : sidebarCollapsed;
  const effectivePersistedWidth = effectiveCollapsed
    ? MINI_RAIL_WIDTH
    : Math.max(COMPACT_THRESHOLD, sidebarWidth);

  const {
    width,
    minWidth,
    maxWidth,
    isDragging,
    handlePointerDown,
    stepWidth,
  } = useResizablePane({
    persistedWidth: effectivePersistedWidth,
    defaultWidth: DEFAULT_SIDEBAR_WIDTH,
    minWidth: MINI_RAIL_WIDTH,
    maxWidth: 300,
    minRemainingWidth: 420,
    onCommitWidth: (finalWidth) => {
      if (isMediumMode) return;
      if (
        finalWidth <= SNAP_COLLAPSE_THRESHOLD ||
        (sidebarCollapsed && finalWidth < COMPACT_THRESHOLD)
      ) {
        onCommitSidebarLayout?.({ sidebarCollapsed: true });
      } else {
        onCommitSidebarLayout?.({
          sidebarCollapsed: false,
          sidebarWidth: Math.max(COMPACT_THRESHOLD, finalWidth),
        });
      }
    },
  });

  const isCompact = isMediumMode || width < COMPACT_THRESHOLD;

  const handleResetToDefault = () => {
    onCommitSidebarLayout?.({
      sidebarCollapsed: false,
      sidebarWidth: DEFAULT_SIDEBAR_WIDTH,
    });
  };

  const renderSidebarContent = (compact: boolean, inDrawer = false) => {
    const btnClass = (isActive: boolean) =>
      `relative w-full flex items-center ${compact ? 'justify-center px-2' : 'justify-between px-3'} py-2 rounded-[var(--fluent-radius-md)] text-[13px] transition-colors text-left outline-none focus-visible:ring-2 focus-visible:ring-primary cursor-pointer overflow-hidden ${
        isActive
          ? 'bg-[var(--fluent-accent-subtle)] text-foreground font-semibold before:content-[""] before:absolute before:left-0 before:top-2 before:bottom-2 before:w-[3px] before:rounded-full before:bg-[var(--fluent-accent)]'
          : 'bg-transparent font-medium text-muted-foreground hover:bg-[var(--fluent-bg-subtle-hover)] hover:text-foreground'
      }`;

    const handleNav = (tab: TabType) => {
      onSelectTab(tab);
      if (inDrawer) onDrawerOpenChange?.(false);
    };

    return (
      <>
        <div
          className={`flex items-center ${
            compact ? 'flex-col gap-2.5 justify-center px-0' : 'justify-between gap-2 px-1'
          } py-1 w-full min-w-0`}
        >
          <div className={`flex items-center gap-3 min-w-0 ${compact ? 'justify-center' : ''}`}>
            <NosvedLogo size={40} title={compact ? 'Nosved Player' : undefined} />
            {!compact && (
              <div className="flex flex-col min-w-0">
                <span className="brand-title text-base font-semibold tracking-tight text-foreground truncate whitespace-nowrap">
                  Nosved Player
                </span>
                <span className="text-[11px] font-medium text-primary uppercase tracking-wider truncate whitespace-nowrap">
                  Desktop Core
                </span>
              </div>
            )}
          </div>

          {inDrawer ? (
            <button
              type="button"
              onClick={() => onDrawerOpenChange?.(false)}
              aria-label="Close navigation drawer"
              className="p-1.5 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-elevated border border-transparent hover:border-border transition-colors cursor-pointer bg-transparent shrink-0"
            >
              <X size={17} />
            </button>
          ) : (
            (onToggleCollapse || isMediumMode) && (
              <button
                type="button"
                onClick={() => {
                  if (isMediumMode) {
                    onDrawerOpenChange?.(!isDrawerOpen);
                  } else {
                    onToggleCollapse?.();
                  }
                }}
                aria-expanded={isMediumMode ? isDrawerOpen : !sidebarCollapsed}
                aria-controls="main-sidebar-nav"
                aria-label={
                  isMediumMode
                    ? 'Open navigation drawer'
                    : sidebarCollapsed
                    ? 'Expand sidebar'
                    : 'Collapse sidebar'
                }
                title={
                  isMediumMode
                    ? 'Open navigation drawer'
                    : `${sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'} (${toggleShortcutDisplay})`
                }
                style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
                className="p-1.5 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-elevated border border-transparent hover:border-border transition-colors cursor-pointer bg-transparent shrink-0 outline-none focus-visible:ring-2 focus-visible:ring-primary"
              >
                {effectiveCollapsed || compact ? (
                  <PanelLeftOpen size={17} />
                ) : (
                  <PanelLeftClose size={17} />
                )}
              </button>
            )
          )}
        </div>

        <nav id="main-sidebar-nav" className="flex flex-col gap-1 flex-1 w-full min-w-0">
          {onOpenGlobalSearch && (
            <button
              type="button"
              onClick={() => {
                if (inDrawer) onDrawerOpenChange?.(false);
                onOpenGlobalSearch();
              }}
              className={`w-full flex items-center ${
                compact ? 'justify-center px-2' : 'justify-between px-3'
              } py-2 mb-2 rounded-xl text-xs bg-surface-muted/70 hover:bg-surface-elevated text-muted-foreground hover:text-foreground border border-border transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary overflow-hidden`}
              title="Global Search (Ctrl+F)"
              aria-label="Global Search"
            >
              <span className="flex items-center gap-2.5 min-w-0">
                <Search size={15} className="shrink-0 text-primary" />
                {!compact && <span className="truncate whitespace-nowrap">Search...</span>}
              </span>
              {!compact && (
                <kbd className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-surface border border-border text-muted-foreground shrink-0">
                  Ctrl+F
                </kbd>
              )}
            </button>
          )}

          {!compact && (
            <span className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground px-3 pt-2 pb-1 truncate whitespace-nowrap">
              Media Workspaces
            </span>
          )}

          <button
            type="button"
            className={btnClass(activeTab === 'home')}
            onClick={() => handleNav('home')}
            title="Home"
            aria-label="Home"
          >
            <div className="flex items-center gap-3 min-w-0">
              {renderNavIcon(Home, activeTab === 'home')}
              {!compact && <span className="truncate whitespace-nowrap">Home</span>}
            </div>
            {!compact && activeTab === 'home' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
          </button>

          <button
            type="button"
            className={btnClass(activeTab === 'library')}
            onClick={() => handleNav('library')}
            title="Library"
            aria-label="Library"
          >
            <div className="flex items-center gap-3 min-w-0">
              {renderNavIcon(Library, activeTab === 'library')}
              {!compact && <span className="truncate whitespace-nowrap">Library</span>}
            </div>
            {!compact && activeTab === 'library' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
          </button>

          <button
            type="button"
            className={btnClass(activeTab === 'playlists')}
            onClick={() => handleNav('playlists')}
            title="Playlists"
            aria-label="Playlists"
          >
            <div className="flex items-center gap-3 min-w-0">
              {renderNavIcon(ListMusic, activeTab === 'playlists')}
              {!compact && <span className="truncate whitespace-nowrap">Playlists</span>}
            </div>
            {!compact && activeTab === 'playlists' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
          </button>

          <button
            type="button"
            className={btnClass(activeTab === 'recent')}
            onClick={() => handleNav('recent')}
            title="Recent"
            aria-label="Recent"
          >
            <div className="flex items-center gap-3 min-w-0">
              {renderNavIcon(History, activeTab === 'recent')}
              {!compact && <span className="truncate whitespace-nowrap">Recent</span>}
            </div>
            {!compact && activeTab === 'recent' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
          </button>

          {!compact && (
            <span className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground px-3 pt-4 pb-1 truncate whitespace-nowrap">
              System
            </span>
          )}

          {onOpenUrlModal && (
            <button
              type="button"
              className={btnClass(false)}
              onClick={() => {
                if (inDrawer) onDrawerOpenChange?.(false);
                onOpenUrlModal();
              }}
              title="Open Network Stream / URL (Ctrl+U)"
              aria-label="Open URL"
            >
              <div className="flex items-center gap-3 min-w-0">
                {renderNavIcon(Globe, false)}
                {!compact && <span className="truncate whitespace-nowrap">Open URL</span>}
              </div>
              {!compact && <span className="text-[10px] font-mono text-muted-foreground/70 shrink-0">Ctrl+U</span>}
            </button>
          )}

          <button
            type="button"
            className={btnClass(activeTab === 'settings')}
            onClick={() => handleNav('settings')}
            title="Settings"
            aria-label="Settings"
          >
            <div className="flex items-center gap-3 min-w-0">
              {renderNavIcon(Settings, activeTab === 'settings')}
              {!compact && <span className="truncate whitespace-nowrap">Settings</span>}
            </div>
            {!compact && activeTab === 'settings' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
          </button>
        </nav>

        {onGoBack && onGoForward && (
          <div
            className={`mt-auto flex items-center ${
              compact ? 'flex-col gap-1.5 w-full' : 'gap-1.5 w-full'
            }`}
            style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
          >
            <button
              type="button"
              disabled={!canGoBack}
              onClick={() => {
                onGoBack();
                if (inDrawer) onDrawerOpenChange?.(false);
              }}
              aria-label={backLabel ? `Back to ${backLabel}` : 'Previous Page'}
              title={canGoBack ? `Back to ${backLabel || 'Previous Page'} (Alt+Left)` : 'No previous page'}
              className={`flex items-center justify-center gap-1.5 rounded-xl border border-border bg-surface-muted/70 hover:bg-surface-elevated text-foreground transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary disabled:opacity-35 disabled:pointer-events-none ${
                compact ? 'w-full py-2' : 'flex-1 py-2 px-2.5 text-xs font-medium'
              }`}
            >
              <ArrowLeft size={15} className="shrink-0" />
              {!compact && <span className="truncate">Back</span>}
            </button>
            <button
              type="button"
              disabled={!canGoForward}
              onClick={() => {
                onGoForward();
                if (inDrawer) onDrawerOpenChange?.(false);
              }}
              aria-label={forwardLabel ? `Forward to ${forwardLabel}` : 'Next Page'}
              title={canGoForward ? `Forward to ${forwardLabel || 'Next Page'} (Alt+Right)` : 'No next page'}
              className={`flex items-center justify-center gap-1.5 rounded-xl border border-border bg-surface-muted/70 hover:bg-surface-elevated text-foreground transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary disabled:opacity-35 disabled:pointer-events-none ${
                compact ? 'w-full py-2' : 'flex-1 py-2 px-2.5 text-xs font-medium'
              }`}
            >
              {!compact && <span className="truncate">Forward</span>}
              <ArrowRight size={15} className="shrink-0" />
            </button>
          </div>
        )}

        <div
          className={`${onGoBack && onGoForward ? '' : 'mt-auto '}rounded-xl ${compact ? 'p-2.5 justify-center' : 'p-3'} bg-surface-muted border border-border flex items-center gap-2.5 w-full min-w-0`}
          title={isIsolated ? 'Protected Sandbox (Isolated Runtime)' : 'Sandbox Degraded'}
        >
          <div className={isIsolated ? 'text-success shrink-0' : 'text-amber-400 shrink-0'}>
            {isIsolated ? <ShieldCheck size={18} /> : <AlertCircle size={18} />}
          </div>
          {!compact && (
            <div className="flex flex-col min-w-0">
              <span className="text-[11px] font-semibold text-foreground truncate whitespace-nowrap">
                {isIsolated ? 'Protected Sandbox' : 'Sandbox Degraded'}
              </span>
              <span className="text-[10px] text-muted-foreground font-mono truncate whitespace-nowrap">
                {isElectron ? 'Isolated Runtime' : 'Browser Preview'}
              </span>
            </div>
          )}
        </div>
      </>
    );
  };

  if (layoutMode === 'compact') {
    return null;
  }

  const renderNavIcon = (IconComponent: typeof Home, isActive: boolean) => (
    <IconComponent
      size={18}
      strokeWidth={isActive ? 2.5 : 1.75}
      className={isActive ? 'text-primary shrink-0' : 'shrink-0'}
    />
  );

  return (
    <>
      <aside
        style={{ width: `${width}px`, minWidth: `${width}px` }}
        data-resizing={isDragging ? 'true' : undefined}
        className={`relative bg-[var(--fluent-bg-sidebar)] border-r border-[var(--fluent-border-divider)] flex flex-col ${
          isCompact ? 'px-2.5 py-4 items-center' : 'p-4'
        } gap-4 select-none shrink-0 h-full sidebar-width-transition`}
      >
        {renderSidebarContent(isCompact, false)}

        {!isMediumMode && (
          <ResizeHandle
            width={width}
            minWidth={minWidth}
            maxWidth={maxWidth}
            isDragging={isDragging}
            ariaLabel="Resize navigation sidebar"
            onPointerDown={handlePointerDown}
            onReset={handleResetToDefault}
            onStep={stepWidth}
          />
        )}
      </aside>

      {/* Medium-mode temporary slide-over drawer */}
      {isMediumMode && isDrawerOpen && (
        <div
          className="fixed inset-0 z-[95] bg-black/50 backdrop-blur-[2px] flex"
          onClick={() => onDrawerOpenChange?.(false)}
        >
          <aside
            className="w-[260px] max-w-[80vw] h-full bg-[var(--fluent-bg-sidebar)] border-r border-[var(--fluent-border-divider)] p-4 flex flex-col gap-4 shadow-2xl select-none"
            onClick={(e) => e.stopPropagation()}
          >
            {renderSidebarContent(false, true)}
          </aside>
        </div>
      )}
    </>
  );
});
