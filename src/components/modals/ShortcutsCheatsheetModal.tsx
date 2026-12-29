import React, { useEffect, useMemo } from 'react';
import { Keyboard, X, SlidersHorizontal } from 'lucide-react';
import {
  SHORTCUT_CATEGORIES,
  SHORTCUT_METADATA,
  ShortcutActionId,
  formatShortcutForDisplay,
  resolveShortcuts,
} from '../../utils/shortcuts';

export interface ShortcutsCheatsheetModalProps {
  isOpen: boolean;
  onClose: () => void;
  shortcuts: Partial<Record<ShortcutActionId, string>> | undefined;
  onOpenSettingsShortcuts: () => void;
}

export const ShortcutsCheatsheetModal: React.FC<ShortcutsCheatsheetModalProps> = ({
  isOpen,
  onClose,
  shortcuts,
  onOpenSettingsShortcuts,
}) => {
  const resolved = useMemo(() => resolveShortcuts(shortcuts), [shortcuts]);

  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [isOpen, onClose]);

  if (!isOpen) return null;

  return (
    <div
      className="fixed inset-0 z-[130] bg-black/65 backdrop-blur-sm flex items-center justify-center p-3"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Keyboard Shortcuts Cheatsheet"
        className="w-[min(calc(100vw-24px),820px)] max-h-[calc(100vh-24px)] rounded-2xl bg-surface-elevated border border-border shadow-2xl flex flex-col overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between gap-4 px-5 py-4 border-b border-border bg-surface">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-xl bg-primary-container text-primary flex items-center justify-center border border-primary/20">
              <Keyboard size={18} />
            </div>
            <div>
              <h2 className="text-base font-bold text-foreground">Keyboard Shortcuts</h2>
              <p className="text-[11px] text-muted-foreground">
                Active bindings across playback, navigation, and tools
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => {
                onClose();
                onOpenSettingsShortcuts();
              }}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold bg-primary text-primary-foreground border-none cursor-pointer shadow-sm hover:opacity-95 transition-opacity"
            >
              <SlidersHorizontal size={13} />
              <span>Customize in Settings</span>
            </button>
            <button
              type="button"
              onClick={onClose}
              className="p-1.5 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-muted border-none bg-transparent cursor-pointer"
              aria-label="Close cheatsheet"
            >
              <X size={16} />
            </button>
          </div>
        </div>

        {/* Multi-column Category Grid */}
        <div className="flex-1 overflow-y-auto p-5 grid grid-cols-2 max-md:grid-cols-1 gap-4">
          {SHORTCUT_CATEGORIES.map((category) => {
            const items = SHORTCUT_METADATA.filter((m) => m.category === category);
            return (
              <div
                key={category}
                className="rounded-xl bg-surface border border-border overflow-hidden flex flex-col"
              >
                <div className="px-3.5 py-2 bg-surface-muted/50 border-b border-border text-[11px] font-bold uppercase tracking-wider text-foreground">
                  {category}
                </div>
                <div className="divide-y divide-border/40 px-3.5">
                  {items.map((meta) => {
                    const combo = resolved[meta.id];
                    return (
                      <div
                        key={meta.id}
                        className="py-2 flex items-center justify-between gap-3"
                      >
                        <span className="text-xs text-foreground truncate" title={meta.description}>
                          {meta.label}
                        </span>
                        <kbd
                          className={`px-2 py-0.5 rounded-lg text-[11px] font-mono font-semibold border shrink-0 ${
                            combo
                              ? 'bg-surface-elevated text-foreground border-border'
                              : 'bg-surface-muted/40 text-muted-foreground border-dashed border-border'
                          }`}
                        >
                          {formatShortcutForDisplay(combo)}
                        </kbd>
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>

        {/* Footer */}
        <div className="px-5 py-2.5 border-t border-border bg-surface flex items-center justify-between text-[11px] text-muted-foreground">
          <span>Press ? or Ctrl+/ anytime to open this cheatsheet</span>
          <span>Press Esc to close</span>
        </div>
      </div>
    </div>
  );
};
