import React, { useEffect, useMemo, useState } from 'react';
import {
  Keyboard,
  Search,
  RotateCcw,
  X,
  AlertTriangle,
  ArrowLeftRight,
} from 'lucide-react';
import {
  DEFAULT_SHORTCUTS,
  SHORTCUT_CATEGORIES,
  SHORTCUT_METADATA,
  ShortcutActionId,
  ShortcutMetadata,
  eventToShortcutCombo,
  formatShortcutForDisplay,
  resolveShortcuts,
} from '../../utils/shortcuts';

interface ShortcutsSettingsPanelProps {
  shortcuts: Partial<Record<ShortcutActionId, string>> | undefined;
  onUpdateShortcuts: (next: Partial<Record<ShortcutActionId, string>>) => void;
  onRecordingChange?: (recording: boolean) => void;
}

interface PendingConflict {
  targetId: ShortcutActionId;
  combo: string;
  conflictMeta: ShortcutMetadata;
}

export const ShortcutsSettingsPanel: React.FC<ShortcutsSettingsPanelProps> = ({
  shortcuts,
  onUpdateShortcuts,
  onRecordingChange,
}) => {
  const [searchQuery, setSearchQuery] = useState('');
  const [recordingId, setRecordingId] = useState<ShortcutActionId | null>(null);
  const [pendingConflict, setPendingConflict] = useState<PendingConflict | null>(null);
  const [confirmResetAll, setConfirmResetAll] = useState(false);

  const resolved = useMemo(() => resolveShortcuts(shortcuts), [shortcuts]);

  const customCount = useMemo(() => {
    if (!shortcuts) return 0;
    return SHORTCUT_METADATA.filter(
      (m) => shortcuts[m.id] !== undefined && shortcuts[m.id] !== m.defaultCombo
    ).length;
  }, [shortcuts]);

  useEffect(() => {
    onRecordingChange?.(recordingId !== null);
  }, [recordingId, onRecordingChange]);

  useEffect(() => {
    return () => {
      onRecordingChange?.(false);
    };
  }, [onRecordingChange]);

  useEffect(() => {
    if (!recordingId) return;

    const handleCaptureKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();

      if (e.key === 'Escape' && !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey) {
        setRecordingId(null);
        return;
      }

      const combo = eventToShortcutCombo(e);
      if (!combo) {
        // Lone modifier pressed; keep waiting
        return;
      }

      const targetMeta = SHORTCUT_METADATA.find((m) => m.id === recordingId);
      if (!targetMeta) {
        setRecordingId(null);
        return;
      }

      // Check for conflicts within overlapping scopes
      const conflictMeta = SHORTCUT_METADATA.find((m) => {
        if (m.id === recordingId) return false;
        const bound = resolved[m.id];
        if (!bound || bound.toLowerCase() !== combo.toLowerCase()) return false;
        return m.scope === 'global' || targetMeta.scope === 'global' || m.scope === targetMeta.scope;
      });

      if (conflictMeta) {
        setPendingConflict({
          targetId: recordingId,
          combo,
          conflictMeta,
        });
        setRecordingId(null);
        return;
      }

      const next: Partial<Record<ShortcutActionId, string>> = { ...(shortcuts || {}) };
      if (combo === targetMeta.defaultCombo) {
        delete next[recordingId];
      } else {
        next[recordingId] = combo;
      }
      onUpdateShortcuts(next);
      setRecordingId(null);
    };

    window.addEventListener('keydown', handleCaptureKeyDown, true);
    return () => window.removeEventListener('keydown', handleCaptureKeyDown, true);
  }, [recordingId, resolved, shortcuts, onUpdateShortcuts]);

  const filteredByCategory = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return SHORTCUT_CATEGORIES.map((category) => {
      const items = SHORTCUT_METADATA.filter((meta) => {
        if (meta.category !== category) return false;
        if (!q) return true;
        const bound = resolved[meta.id] || '';
        const display = formatShortcutForDisplay(bound).toLowerCase();
        return (
          meta.label.toLowerCase().includes(q) ||
          meta.description.toLowerCase().includes(q) ||
          bound.toLowerCase().includes(q) ||
          display.includes(q)
        );
      });
      return { category, items };
    }).filter((group) => group.items.length > 0);
  }, [searchQuery, resolved]);

  const handleResetSingle = (id: ShortcutActionId) => {
    const next: Partial<Record<ShortcutActionId, string>> = { ...(shortcuts || {}) };
    delete next[id];
    onUpdateShortcuts(next);
    if (pendingConflict?.targetId === id) setPendingConflict(null);
  };

  const handleClearSingle = (id: ShortcutActionId) => {
    const next: Partial<Record<ShortcutActionId, string>> = { ...(shortcuts || {}), [id]: '' };
    onUpdateShortcuts(next);
    if (pendingConflict?.targetId === id) setPendingConflict(null);
  };

  const handleResolveConflict = (mode: 'replace' | 'swap' | 'cancel') => {
    if (!pendingConflict) return;
    if (mode === 'cancel') {
      setPendingConflict(null);
      return;
    }

    const { targetId, combo, conflictMeta } = pendingConflict;
    const next: Partial<Record<ShortcutActionId, string>> = { ...(shortcuts || {}) };

    if (mode === 'replace') {
      next[conflictMeta.id] = '';
      if (combo === DEFAULT_SHORTCUTS[targetId]) {
        delete next[targetId];
      } else {
        next[targetId] = combo;
      }
    } else if (mode === 'swap') {
      const previousTargetCombo = resolved[targetId];
      if (previousTargetCombo === conflictMeta.defaultCombo) {
        delete next[conflictMeta.id];
      } else {
        next[conflictMeta.id] = previousTargetCombo;
      }
      if (combo === DEFAULT_SHORTCUTS[targetId]) {
        delete next[targetId];
      } else {
        next[targetId] = combo;
      }
    }

    onUpdateShortcuts(next);
    setPendingConflict(null);
  };

  return (
    <div className="flex flex-col gap-5">
      {/* Header & Controls */}
      <div className="rounded-2xl bg-surface border border-border p-4 flex flex-col gap-3">
        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-2.5">
            <Keyboard size={18} className="text-primary" />
            <div>
              <h3 className="text-sm font-bold text-foreground">Keyboard Shortcuts</h3>
              <p className="text-[11px] text-muted-foreground">
                Click any shortcut badge to record a new key combination. Press Esc to cancel.
              </p>
            </div>
          </div>

          {!confirmResetAll ? (
            <button
              type="button"
              disabled={customCount === 0}
              onClick={() => setConfirmResetAll(true)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold bg-surface-elevated hover:bg-surface-muted text-foreground border border-border transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
            >
              <RotateCcw size={13} />
              <span>Reset All ({customCount})</span>
            </button>
          ) : (
            <div className="flex items-center gap-1.5">
              <span className="text-xs font-medium text-amber-400">Reset all?</span>
              <button
                type="button"
                onClick={() => {
                  onUpdateShortcuts({});
                  setConfirmResetAll(false);
                  setPendingConflict(null);
                }}
                className="px-2.5 py-1 rounded-lg text-xs font-semibold bg-destructive text-white border-none cursor-pointer"
              >
                Confirm
              </button>
              <button
                type="button"
                onClick={() => setConfirmResetAll(false)}
                className="px-2.5 py-1 rounded-lg text-xs font-semibold bg-surface-muted text-foreground border border-border cursor-pointer"
              >
                Cancel
              </button>
            </div>
          )}
        </div>

        {/* Search Filter */}
        <div className="flex items-center gap-2 px-3 py-2 rounded-xl bg-surface-muted/70 border border-border">
          <Search size={15} className="text-muted-foreground shrink-0" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Filter shortcuts by action name or key..."
            className="flex-1 bg-transparent border-none outline-none text-xs text-foreground placeholder:text-muted-foreground"
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => setSearchQuery('')}
              className="p-0.5 rounded text-muted-foreground hover:text-foreground border-none bg-transparent cursor-pointer"
              aria-label="Clear filter"
            >
              <X size={13} />
            </button>
          )}
        </div>
      </div>

      {/* Inline Conflict Banner */}
      {pendingConflict && (
        <div className="rounded-2xl bg-amber-500/10 border border-amber-500/40 p-4 flex items-center justify-between gap-4 flex-wrap">
          <div className="flex items-center gap-2.5 text-xs text-foreground">
            <AlertTriangle size={16} className="text-amber-400 shrink-0" />
            <span>
              <kbd className="px-1.5 py-0.5 rounded bg-surface border border-border font-mono text-[11px] mx-0.5">
                {formatShortcutForDisplay(pendingConflict.combo)}
              </kbd>{' '}
              is already assigned to <strong>{pendingConflict.conflictMeta.label}</strong>.
            </span>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={() => handleResolveConflict('replace')}
              className="px-3 py-1.5 rounded-lg text-xs font-semibold bg-primary text-primary-foreground border-none cursor-pointer"
            >
              Replace
            </button>
            <button
              type="button"
              onClick={() => handleResolveConflict('swap')}
              className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg text-xs font-semibold bg-surface-elevated hover:bg-surface-muted text-foreground border border-border cursor-pointer"
            >
              <ArrowLeftRight size={12} />
              <span>Swap</span>
            </button>
            <button
              type="button"
              onClick={() => handleResolveConflict('cancel')}
              className="px-3 py-1.5 rounded-lg text-xs font-semibold bg-transparent text-muted-foreground hover:text-foreground border border-border cursor-pointer"
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {/* Categorized Shortcut List */}
      {filteredByCategory.length === 0 ? (
        <div className="rounded-2xl bg-surface border border-border p-8 text-center text-xs text-muted-foreground">
          No shortcuts match &ldquo;{searchQuery}&rdquo;.
        </div>
      ) : (
        filteredByCategory.map(({ category, items }) => (
          <div key={category} className="rounded-2xl bg-surface border border-border overflow-hidden">
            <div className="px-4 py-2.5 bg-surface-muted/50 border-b border-border flex items-center justify-between">
              <span className="text-xs font-bold uppercase tracking-wider text-foreground">
                {category}
              </span>
              <span className="text-[11px] text-muted-foreground">{items.length} actions</span>
            </div>
            <div className="divide-y divide-border/50">
              {items.map((meta) => {
                const isRecording = recordingId === meta.id;
                const boundCombo = resolved[meta.id];
                const isCustomized =
                  shortcuts?.[meta.id] !== undefined && shortcuts[meta.id] !== meta.defaultCombo;

                return (
                  <div
                    key={meta.id}
                    className="px-4 py-3 flex items-center justify-between gap-3 flex-wrap hover:bg-surface-elevated/40 transition-colors"
                  >
                    <div className="flex flex-col gap-0.5 min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="text-xs font-semibold text-foreground">{meta.label}</span>
                        <span className="text-[10px] px-1.5 py-0.2 rounded bg-surface-muted text-muted-foreground border border-border/60">
                          {meta.scope === 'global' ? 'Global' : 'Player'}
                        </span>
                      </div>
                      <span className="text-[11px] text-muted-foreground truncate">
                        {meta.description}
                      </span>
                    </div>

                    <div className="flex items-center gap-1.5 shrink-0">
                      <button
                        type="button"
                        onClick={() => {
                          setPendingConflict(null);
                          setRecordingId(isRecording ? null : meta.id);
                        }}
                        className={`min-w-[112px] px-3 py-1.5 rounded-xl text-xs font-mono font-semibold border transition-all cursor-pointer ${
                          isRecording
                            ? 'bg-primary text-primary-foreground border-primary ring-2 ring-primary/40 animate-pulse'
                            : boundCombo
                            ? 'bg-surface-elevated hover:bg-surface-muted text-foreground border-border'
                            : 'bg-surface-muted/50 text-muted-foreground border-dashed border-border hover:text-foreground'
                        }`}
                        title="Click to remap shortcut"
                      >
                        {isRecording ? 'Press keys...' : formatShortcutForDisplay(boundCombo)}
                      </button>

                      {isCustomized && (
                        <button
                          type="button"
                          onClick={() => handleResetSingle(meta.id)}
                          className="p-1.5 rounded-lg text-muted-foreground hover:text-primary hover:bg-surface-elevated border-none bg-transparent cursor-pointer"
                          title={`Reset to default (${formatShortcutForDisplay(meta.defaultCombo)})`}
                          aria-label={`Reset ${meta.label} to default`}
                        >
                          <RotateCcw size={14} />
                        </button>
                      )}

                      {!meta.critical && boundCombo && (
                        <button
                          type="button"
                          onClick={() => handleClearSingle(meta.id)}
                          className="p-1.5 rounded-lg text-muted-foreground hover:text-destructive hover:bg-destructive/10 border-none bg-transparent cursor-pointer"
                          title="Unbind shortcut"
                          aria-label={`Unbind ${meta.label}`}
                        >
                          <X size={14} />
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        ))
      )}
    </div>
  );
};
