import React from 'react';
import {
  Film,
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
} from 'lucide-react';
import { useResizablePane } from '../hooks/useResizablePane';
import { ResizeHandle } from './ResizeHandle';

const MINI_RAIL_WIDTH = 72;
const DEFAULT_SIDEBAR_WIDTH = 260;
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
  sidebarWidth?: number;
  sidebarCollapsed?: boolean;
  toggleShortcutDisplay?: string;
  onToggleCollapse?: () => void;
  onCommitSidebarLayout?: (patch: { sidebarCollapsed?: boolean; sidebarWidth?: number }) => void;
}

export const Navbar: React.FC<NavbarProps> = React.memo(({
  activeTab,
  onSelectTab,
  onOpenUrlModal,
  onOpenGlobalSearch,
  isIsolated,
  isElectron,
  sidebarWidth = DEFAULT_SIDEBAR_WIDTH,
  sidebarCollapsed = false,
  toggleShortcutDisplay = 'Ctrl+B',
  onToggleCollapse,
  onCommitSidebarLayout,
}) => {
  const effectivePersistedWidth = sidebarCollapsed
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
    maxWidth: 360,
    minRemainingWidth: 480,
    onCommitWidth: (finalWidth) => {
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

  const isCompact = width < COMPACT_THRESHOLD;

  const handleResetToDefault = () => {
    onCommitSidebarLayout?.({
      sidebarCollapsed: false,
      sidebarWidth: DEFAULT_SIDEBAR_WIDTH,
    });
  };

  const getNavBtnClass = (isActive: boolean) =>
    `w-full flex items-center ${isCompact ? 'justify-center px-2' : 'justify-between px-3'} py-2.5 rounded-xl text-[13px] transition-colors text-left outline-none focus-visible:ring-2 focus-visible:ring-primary cursor-pointer overflow-hidden ${
      isActive
        ? 'bg-primary-container text-on-primary-container font-bold shadow-sm border border-primary/30'
        : 'bg-transparent border border-transparent font-medium text-muted-foreground hover:bg-surface-elevated hover:text-foreground'
    }`;

  const renderNavIcon = (IconComponent: typeof Home, isActive: boolean) => (
    <IconComponent
      size={18}
      strokeWidth={isActive ? 2.5 : 1.75}
      className={isActive ? 'text-primary shrink-0' : 'shrink-0'}
    />
  );

  return (
    <aside
      style={{ width: `${width}px`, minWidth: `${width}px` }}
      data-resizing={isDragging ? 'true' : undefined}
      className={`relative bg-surface border-r border-border flex flex-col ${
        isCompact ? 'px-2.5 py-5 items-center' : 'p-5'
      } gap-5 select-none shrink-0 h-full sidebar-width-transition`}
    >
      <div
        className={`flex items-center ${
          isCompact ? 'flex-col gap-2.5 justify-center px-0' : 'justify-between gap-2 px-1'
        } py-1 w-full min-w-0`}
      >
        <div className={`flex items-center gap-3 min-w-0 ${isCompact ? 'justify-center' : ''}`}>
          <div
            className="w-10 h-10 rounded-xl bg-primary-container text-primary flex items-center justify-center shadow-md border border-primary/20 shrink-0"
            title={isCompact ? 'Nosved Player' : undefined}
          >
            <Film size={22} />
          </div>
          {!isCompact && (
            <div className="flex flex-col min-w-0">
              <span className="brand-title text-base font-semibold tracking-tight text-foreground truncate whitespace-nowrap">Nosved Player</span>
              <span className="text-[11px] font-medium text-primary uppercase tracking-wider truncate whitespace-nowrap">Desktop Core</span>
            </div>
          )}
        </div>

        {onToggleCollapse && (
          <button
            type="button"
            onClick={onToggleCollapse}
            aria-expanded={!sidebarCollapsed}
            aria-controls="main-sidebar-nav"
            aria-label={sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            title={`${sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'} (${toggleShortcutDisplay})`}
            style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
            className="p-1.5 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-elevated border border-transparent hover:border-border transition-colors cursor-pointer bg-transparent shrink-0 outline-none focus-visible:ring-2 focus-visible:ring-primary"
          >
            {sidebarCollapsed || isCompact ? <PanelLeftOpen size={17} /> : <PanelLeftClose size={17} />}
          </button>
        )}
      </div>

      <nav id="main-sidebar-nav" className="flex flex-col gap-1 flex-1 w-full min-w-0">
        {onOpenGlobalSearch && (
          <button
            type="button"
            onClick={onOpenGlobalSearch}
            className={`w-full flex items-center ${
              isCompact ? 'justify-center px-2' : 'justify-between px-3'
            } py-2 mb-2 rounded-xl text-xs bg-surface-muted/70 hover:bg-surface-elevated text-muted-foreground hover:text-foreground border border-border transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary overflow-hidden`}
            title="Global Search (Ctrl+F)"
            aria-label="Global Search"
          >
            <span className="flex items-center gap-2.5 min-w-0">
              <Search size={15} className="shrink-0 text-primary" />
              {!isCompact && <span className="truncate whitespace-nowrap">Search...</span>}
            </span>
            {!isCompact && (
              <kbd className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-surface border border-border text-muted-foreground shrink-0">
                Ctrl+F
              </kbd>
            )}
          </button>
        )}

        {!isCompact && (
          <span className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground px-3 pt-2 pb-1 truncate whitespace-nowrap">
            Media Workspaces
          </span>
        )}

        <button
          type="button"
          className={getNavBtnClass(activeTab === 'home')}
          onClick={() => onSelectTab('home')}
          title="Home"
          aria-label="Home"
        >
          <div className="flex items-center gap-3 min-w-0">
            {renderNavIcon(Home, activeTab === 'home')}
            {!isCompact && <span className="truncate whitespace-nowrap">Home</span>}
          </div>
          {!isCompact && activeTab === 'home' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
        </button>

        <button
          type="button"
          className={getNavBtnClass(activeTab === 'library')}
          onClick={() => onSelectTab('library')}
          title="Library"
          aria-label="Library"
        >
          <div className="flex items-center gap-3 min-w-0">
            {renderNavIcon(Library, activeTab === 'library')}
            {!isCompact && <span className="truncate whitespace-nowrap">Library</span>}
          </div>
          {!isCompact && activeTab === 'library' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
        </button>

        <button
          type="button"
          className={getNavBtnClass(activeTab === 'playlists')}
          onClick={() => onSelectTab('playlists')}
          title="Playlists"
          aria-label="Playlists"
        >
          <div className="flex items-center gap-3 min-w-0">
            {renderNavIcon(ListMusic, activeTab === 'playlists')}
            {!isCompact && <span className="truncate whitespace-nowrap">Playlists</span>}
          </div>
          {!isCompact && activeTab === 'playlists' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
        </button>

        <button
          type="button"
          className={getNavBtnClass(activeTab === 'recent')}
          onClick={() => onSelectTab('recent')}
          title="Recent"
          aria-label="Recent"
        >
          <div className="flex items-center gap-3 min-w-0">
            {renderNavIcon(History, activeTab === 'recent')}
            {!isCompact && <span className="truncate whitespace-nowrap">Recent</span>}
          </div>
          {!isCompact && activeTab === 'recent' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
        </button>

        {!isCompact && (
          <span className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground px-3 pt-4 pb-1 truncate whitespace-nowrap">
            System
          </span>
        )}

        {onOpenUrlModal && (
          <button
            type="button"
            className={getNavBtnClass(false)}
            onClick={onOpenUrlModal}
            title="Open Network Stream / URL (Ctrl+U)"
            aria-label="Open URL"
          >
            <div className="flex items-center gap-3 min-w-0">
              {renderNavIcon(Globe, false)}
              {!isCompact && <span className="truncate whitespace-nowrap">Open URL</span>}
            </div>
            {!isCompact && <span className="text-[10px] font-mono text-muted-foreground/70 shrink-0">Ctrl+U</span>}
          </button>
        )}

        <button
          type="button"
          className={getNavBtnClass(activeTab === 'settings')}
          onClick={() => onSelectTab('settings')}
          title="Settings"
          aria-label="Settings"
        >
          <div className="flex items-center gap-3 min-w-0">
            {renderNavIcon(Settings, activeTab === 'settings')}
            {!isCompact && <span className="truncate whitespace-nowrap">Settings</span>}
          </div>
          {!isCompact && activeTab === 'settings' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
        </button>
      </nav>

      {/* Security Audit Badge in Sidebar */}
      <div
        className={`mt-auto rounded-xl ${isCompact ? 'p-2.5 justify-center' : 'p-3'} bg-surface-muted border border-border flex items-center gap-2.5 w-full min-w-0`}
        title={isIsolated ? 'Protected Sandbox (Isolated Runtime)' : 'Sandbox Degraded'}
      >
        <div className={isIsolated ? 'text-success shrink-0' : 'text-amber-400 shrink-0'}>
          {isIsolated ? <ShieldCheck size={18} /> : <AlertCircle size={18} />}
        </div>
        {!isCompact && (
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
    </aside>
  );
});
