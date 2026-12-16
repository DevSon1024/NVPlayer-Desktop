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
} from 'lucide-react';

export type TabType = 'home' | 'player' | 'library' | 'playlists' | 'recent' | 'settings';

interface NavbarProps {
  activeTab: TabType;
  onSelectTab: (tab: TabType) => void;
  onOpenUrlModal?: () => void;
  onOpenGlobalSearch?: () => void;
  isIsolated: boolean;
  isElectron: boolean;
}

export const Navbar: React.FC<NavbarProps> = React.memo(({
  activeTab,
  onSelectTab,
  onOpenUrlModal,
  onOpenGlobalSearch,
  isIsolated,
  isElectron,
}) => {
  const getNavBtnClass = (isActive: boolean) =>
    `w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-[13px] transition-colors text-left outline-none focus-visible:ring-2 focus-visible:ring-primary cursor-pointer ${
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
    <aside className="w-[260px] min-w-[260px] max-md:w-[200px] max-md:min-w-[200px] bg-surface border-r border-border flex flex-col p-5 gap-6 select-none shrink-0 h-full">
      <div className="flex items-center gap-3 px-2 py-1">
        <div className="w-10 h-10 rounded-xl bg-primary-container text-primary flex items-center justify-center shadow-md border border-primary/20 shrink-0">
          <Film size={22} />
        </div>
        <div className="flex flex-col min-w-0">
          <span className="brand-title text-base font-semibold tracking-tight text-foreground truncate">Nosved Player</span>
          <span className="text-[11px] font-medium text-primary uppercase tracking-wider truncate">Desktop Core</span>
        </div>
      </div>

      <nav className="flex flex-col gap-1 flex-1">
        {onOpenGlobalSearch && (
          <button
            type="button"
            onClick={onOpenGlobalSearch}
            className="w-full flex items-center justify-between px-3 py-2 mb-2 rounded-xl text-xs bg-surface-muted/70 hover:bg-surface-elevated text-muted-foreground hover:text-foreground border border-border transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-primary"
            title="Global Search (Ctrl+F)"
          >
            <span className="flex items-center gap-2.5 truncate">
              <Search size={15} className="shrink-0 text-primary" />
              <span>Search...</span>
            </span>
            <kbd className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-surface border border-border text-muted-foreground shrink-0">
              Ctrl+F
            </kbd>
          </button>
        )}

        <span className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground px-3 pt-2 pb-1">
          Media Workspaces
        </span>

        <button
          type="button"
          className={getNavBtnClass(activeTab === 'home')}
          onClick={() => onSelectTab('home')}
        >
          <div className="flex items-center gap-3">
            {renderNavIcon(Home, activeTab === 'home')}
            <span>Home</span>
          </div>
          {activeTab === 'home' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
        </button>

        <button
          type="button"
          className={getNavBtnClass(activeTab === 'library')}
          onClick={() => onSelectTab('library')}
        >
          <div className="flex items-center gap-3">
            {renderNavIcon(Library, activeTab === 'library')}
            <span>Library</span>
          </div>
          {activeTab === 'library' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
        </button>

        <button
          type="button"
          className={getNavBtnClass(activeTab === 'playlists')}
          onClick={() => onSelectTab('playlists')}
        >
          <div className="flex items-center gap-3">
            {renderNavIcon(ListMusic, activeTab === 'playlists')}
            <span>Playlists</span>
          </div>
          {activeTab === 'playlists' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
        </button>

        <button
          type="button"
          className={getNavBtnClass(activeTab === 'recent')}
          onClick={() => onSelectTab('recent')}
        >
          <div className="flex items-center gap-3">
            {renderNavIcon(History, activeTab === 'recent')}
            <span>Recent</span>
          </div>
          {activeTab === 'recent' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
        </button>

        <span className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground px-3 pt-4 pb-1">
          System
        </span>

        {onOpenUrlModal && (
          <button
            type="button"
            className={getNavBtnClass(false)}
            onClick={onOpenUrlModal}
            title="Open Network Stream / URL (Ctrl+U)"
          >
            <div className="flex items-center gap-3">
              {renderNavIcon(Globe, false)}
              <span>Open URL</span>
            </div>
            <span className="text-[10px] font-mono text-muted-foreground/70">Ctrl+U</span>
          </button>
        )}

        <button
          type="button"
          className={getNavBtnClass(activeTab === 'settings')}
          onClick={() => onSelectTab('settings')}
        >
          <div className="flex items-center gap-3">
            {renderNavIcon(Settings, activeTab === 'settings')}
            <span>Settings</span>
          </div>
          {activeTab === 'settings' && <span className="w-1.5 h-1.5 rounded-full bg-primary shrink-0" />}
        </button>
      </nav>

      {/* Security Audit Badge in Sidebar */}
      <div className="mt-auto rounded-xl p-3 bg-surface-muted border border-border flex items-center gap-2.5">
        <div className={isIsolated ? 'text-success shrink-0' : 'text-amber-400 shrink-0'}>
          {isIsolated ? <ShieldCheck size={18} /> : <AlertCircle size={18} />}
        </div>
        <div className="flex flex-col min-w-0">
          <span className="text-[11px] font-semibold text-foreground truncate">
            {isIsolated ? 'Protected Sandbox' : 'Sandbox Degraded'}
          </span>
          <span className="text-[10px] text-muted-foreground font-mono truncate">
            {isElectron ? 'Isolated Runtime' : 'Browser Preview'}
          </span>
        </div>
      </div>
    </aside>
  );
});
