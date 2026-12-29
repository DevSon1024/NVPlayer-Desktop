import { useCallback, useEffect, useRef, useState } from 'react';
import type { RefObject } from 'react';
import type { TabType } from '../components/Navbar';
import type { LibraryViewTab } from '../types/settings';

export interface NavEntry {
  view: TabType;
  libraryTab?: LibraryViewTab;
  libraryFolder?: string | null;
  playlistId?: string | null;
  settingsTab?: string;
  label: string;
}

export type NavTransitionDirection = 'back' | 'forward' | 'push' | 'none';

export interface NavTransitionMeta {
  direction: NavTransitionDirection;
  id: number;
}

const MAX_HISTORY_ENTRIES = 50;

function isSameNavEntry(a: NavEntry, b: NavEntry): boolean {
  return (
    a.view === b.view &&
    (a.libraryTab ?? undefined) === (b.libraryTab ?? undefined) &&
    (a.libraryFolder ?? null) === (b.libraryFolder ?? null) &&
    (a.playlistId ?? null) === (b.playlistId ?? null) &&
    (a.settingsTab ?? undefined) === (b.settingsTab ?? undefined)
  );
}

export function buildNavLabel(
  view: TabType,
  options?: {
    libraryTab?: LibraryViewTab;
    libraryFolder?: string | null;
    playlistName?: string | null;
    settingsTab?: string;
  }
): string {
  switch (view) {
    case 'home':
      return 'Home';
    case 'library':
      if (options?.libraryFolder) {
        const folderName = options.libraryFolder.split(/[\\/]/).filter(Boolean).pop() || options.libraryFolder;
        return `Library • ${folderName}`;
      }
      if (options?.libraryTab === 'explorer') return 'Library • Explorer';
      if (options?.libraryTab === 'all-folders') return 'Library • All Folders';
      return 'Library';
    case 'recent':
      return 'Recent';
    case 'playlists':
      return options?.playlistName ? `Playlists • ${options.playlistName}` : 'Playlists';
    case 'settings':
      return options?.settingsTab ? `Settings • ${capitalize(options.settingsTab)}` : 'Settings';
    case 'player':
      return 'Now Playing';
    default:
      return 'Home';
  }
}

function capitalize(value: string): string {
  if (!value) return value;
  return value.charAt(0).toUpperCase() + value.slice(1);
}

interface UseNavigationHistoryOptions {
  initialEntry?: NavEntry;
  scrollContainerRef?: RefObject<HTMLElement | null>;
  canEnterPlayer?: boolean;
}

interface HistoryState {
  entries: NavEntry[];
  index: number;
  lastTransition: NavTransitionMeta;
}

export function useNavigationHistory(options: UseNavigationHistoryOptions = {}) {
  const {
    initialEntry = { view: 'home', label: 'Home' },
    scrollContainerRef,
    canEnterPlayer = false,
  } = options;

  const [state, setState] = useState<HistoryState>(() => ({
    entries: [initialEntry],
    index: 0,
    lastTransition: { direction: 'none', id: 0 },
  }));

  const scrollPositionsRef = useRef<Map<number, number>>(new Map());
  const pendingScrollRestoreRef = useRef<number | null>(null);
  const transitionIdRef = useRef(0);
  const hasUserNavigatedRef = useRef(false);

  const resolveScrollElement = useCallback((): HTMLElement | null => {
    const el = scrollContainerRef?.current;
    if (!el) return null;
    if (el.scrollHeight > el.clientHeight + 1) return el;
    const inner = el.querySelector('.overflow-y-auto') as HTMLElement | null;
    return inner || el;
  }, [scrollContainerRef]);

  const captureCurrentScroll = useCallback((currentIndex: number) => {
    const el = resolveScrollElement();
    if (el) {
      scrollPositionsRef.current.set(currentIndex, el.scrollTop);
    }
  }, [resolveScrollElement]);

  useEffect(() => {
    const targetScroll = pendingScrollRestoreRef.current;
    if (targetScroll === null) return;
    pendingScrollRestoreRef.current = null;
    const rafId = window.requestAnimationFrame(() => {
      const el = resolveScrollElement();
      if (el) {
        el.scrollTop = targetScroll;
      }
    });
    return () => window.cancelAnimationFrame(rafId);
  }, [state.index, state.entries, resolveScrollElement]);

  const navigate = useCallback(
    (entry: NavEntry) => {
      hasUserNavigatedRef.current = true;
      setState((prev) => {
        const current = prev.entries[prev.index];
        if (current && isSameNavEntry(current, entry)) {
          return prev;
        }
        captureCurrentScroll(prev.index);

        const nextBase = prev.entries.slice(0, prev.index + 1);
        for (const key of Array.from(scrollPositionsRef.current.keys())) {
          if (key > prev.index) {
            scrollPositionsRef.current.delete(key);
          }
        }

        nextBase.push(entry);
        let nextEntries = nextBase;
        if (nextEntries.length > MAX_HISTORY_ENTRIES) {
          const overflow = nextEntries.length - MAX_HISTORY_ENTRIES;
          nextEntries = nextEntries.slice(overflow);
          const shiftedMap = new Map<number, number>();
          for (const [k, v] of scrollPositionsRef.current.entries()) {
            if (k >= overflow) {
              shiftedMap.set(k - overflow, v);
            }
          }
          scrollPositionsRef.current = shiftedMap;
        }

        pendingScrollRestoreRef.current = 0;
        transitionIdRef.current += 1;
        return {
          entries: nextEntries,
          index: nextEntries.length - 1,
          lastTransition: { direction: 'push', id: transitionIdRef.current },
        };
      });
    },
    [captureCurrentScroll]
  );

  const replaceCurrent = useCallback((entry: NavEntry) => {
    setState((prev) => {
      const current = prev.entries[prev.index];
      if (!current || (isSameNavEntry(current, entry) && current.label === entry.label)) {
        return prev;
      }
      const nextEntries = prev.entries.slice();
      nextEntries[prev.index] = entry;
      return {
        ...prev,
        entries: nextEntries,
        lastTransition: { direction: 'none', id: prev.lastTransition.id },
      };
    });
  }, []);

  const hydrateInitialEntry = useCallback((entry: NavEntry) => {
    if (hasUserNavigatedRef.current) return;
    setState((prev) => {
      const first = prev.entries[0];
      if (prev.entries.length !== 1 || prev.index !== 0 || !first) return prev;
      if (isSameNavEntry(first, entry)) return prev;
      return {
        entries: [entry],
        index: 0,
        lastTransition: { direction: 'none', id: prev.lastTransition.id },
      };
    });
  }, []);

  const findTargetIndex = useCallback(
    (entries: NavEntry[], fromIndex: number, step: -1 | 1): number => {
      let idx = fromIndex + step;
      while (idx >= 0 && idx < entries.length) {
        const candidate = entries[idx];
        if (candidate && (candidate.view !== 'player' || canEnterPlayer)) {
          return idx;
        }
        idx += step;
      }
      return -1;
    },
    [canEnterPlayer]
  );

  const goBack = useCallback((): NavEntry | null => {
    let targetEntry: NavEntry | null = null;
    hasUserNavigatedRef.current = true;
    setState((prev) => {
      const targetIdx = findTargetIndex(prev.entries, prev.index, -1);
      if (targetIdx < 0) return prev;
      captureCurrentScroll(prev.index);
      pendingScrollRestoreRef.current = scrollPositionsRef.current.get(targetIdx) ?? 0;
      targetEntry = prev.entries[targetIdx] ?? null;
      transitionIdRef.current += 1;
      return {
        ...prev,
        index: targetIdx,
        lastTransition: { direction: 'back', id: transitionIdRef.current },
      };
    });
    return targetEntry;
  }, [captureCurrentScroll, findTargetIndex]);

  const goForward = useCallback((): NavEntry | null => {
    let targetEntry: NavEntry | null = null;
    hasUserNavigatedRef.current = true;
    setState((prev) => {
      const targetIdx = findTargetIndex(prev.entries, prev.index, 1);
      if (targetIdx < 0) return prev;
      captureCurrentScroll(prev.index);
      pendingScrollRestoreRef.current = scrollPositionsRef.current.get(targetIdx) ?? 0;
      targetEntry = prev.entries[targetIdx] ?? null;
      transitionIdRef.current += 1;
      return {
        ...prev,
        index: targetIdx,
        lastTransition: { direction: 'forward', id: transitionIdRef.current },
      };
    });
    return targetEntry;
  }, [captureCurrentScroll, findTargetIndex]);

  const currentEntry = state.entries[state.index] ?? initialEntry;
  const backTargetIndex = findTargetIndex(state.entries, state.index, -1);
  const forwardTargetIndex = findTargetIndex(state.entries, state.index, 1);
  const canGoBack = backTargetIndex >= 0;
  const canGoForward = forwardTargetIndex >= 0;
  const backEntry = canGoBack ? state.entries[backTargetIndex] : null;
  const forwardEntry = canGoForward ? state.entries[forwardTargetIndex] : null;

  return {
    entries: state.entries,
    index: state.index,
    currentEntry,
    canGoBack,
    canGoForward,
    backEntry,
    forwardEntry,
    lastTransition: state.lastTransition,
    navigate,
    replaceCurrent,
    hydrateInitialEntry,
    goBack,
    goForward,
  };
}
