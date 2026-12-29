import React from 'react';
import { ArrowUp, ChevronRight, FolderOpen, HardDrive } from 'lucide-react';
import type { ExplorerBreadcrumb } from '../../services/desktop-types';
import { desktopAPI } from '../../services/desktop-api';

interface ExplorerPathStripProps {
  breadcrumbs: ExplorerBreadcrumb[];
  currentPath: string | null;
  onNavigate: (path: string | null) => void;
}

export const ExplorerPathStrip: React.FC<ExplorerPathStripProps> = ({
  breadcrumbs,
  currentPath,
  onNavigate,
}) => {
  const canGoUp = breadcrumbs.length > 1;
  const parentCrumb = canGoUp ? breadcrumbs[breadcrumbs.length - 2] : undefined;

  return (
    <div className="flex items-center gap-2 min-w-0 w-full bg-surface border border-border rounded-xl px-2.5 py-1.5 shadow-sm">
      <button
        type="button"
        disabled={!canGoUp}
        onClick={() => onNavigate(parentCrumb?.path ?? null)}
        title={canGoUp ? `Up to ${parentCrumb?.label || 'Library'}` : 'At Library root'}
        aria-label="Go up one folder"
        className="p-1.5 rounded-lg bg-surface-muted/70 hover:bg-surface-elevated text-foreground border border-border/60 transition cursor-pointer disabled:opacity-35 disabled:pointer-events-none shrink-0"
      >
        <ArrowUp size={14} />
      </button>

      {/* Scrollable breadcrumb trail; overflow-x-auto lets useSwipeNavigation yield naturally */}
      <div className="flex items-center gap-1 overflow-x-auto min-w-0 flex-1 py-0.5 no-scrollbar">
        {breadcrumbs.map((crumb, idx) => {
          const isLast = idx === breadcrumbs.length - 1;
          return (
            <React.Fragment key={`${crumb.path ?? 'root'}-${idx}`}>
              {idx > 0 && (
                <ChevronRight size={13} className="text-muted-foreground/60 shrink-0" />
              )}
              <button
                type="button"
                disabled={isLast}
                onClick={() => onNavigate(crumb.path)}
                title={crumb.path || 'Library Roots'}
                className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs whitespace-nowrap shrink-0 transition border-none ${
                  isLast
                    ? 'bg-primary-container text-on-primary-container font-semibold cursor-default'
                    : 'bg-transparent hover:bg-surface-elevated text-muted-foreground hover:text-foreground font-medium cursor-pointer'
                }`}
              >
                {idx === 0 && <HardDrive size={12} className="shrink-0" />}
                <span>{crumb.label}</span>
              </button>
            </React.Fragment>
          );
        })}
      </div>

      {currentPath && (
        <button
          type="button"
          onClick={() => {
            desktopAPI.showItemInFolder(currentPath).catch(console.error);
          }}
          title="Reveal in Windows Explorer"
          aria-label="Reveal folder in Windows Explorer"
          className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-surface-muted/70 hover:bg-surface-elevated text-muted-foreground hover:text-foreground border border-border/60 text-xs font-medium transition cursor-pointer shrink-0"
        >
          <FolderOpen size={13} />
          <span className="max-sm:hidden">Reveal</span>
        </button>
      )}
    </div>
  );
};
