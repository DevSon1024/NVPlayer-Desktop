import { useEffect, useState } from 'react';
import type React from 'react';

export type LayoutMode = 'compact' | 'medium' | 'expanded';

export interface ResponsiveLayoutState {
  width: number;
  height: number;
  layoutMode: LayoutMode;
  isCompact: boolean;
  isMedium: boolean;
  isExpanded: boolean;
  isShortViewport: boolean;
}

function computeLayout(width: number, height: number): ResponsiveLayoutState {
  const layoutMode: LayoutMode =
    width < 640 ? 'compact' : width < 1024 ? 'medium' : 'expanded';
  return {
    width,
    height,
    layoutMode,
    isCompact: layoutMode === 'compact',
    isMedium: layoutMode === 'medium',
    isExpanded: layoutMode === 'expanded',
    isShortViewport: height < 560,
  };
}

export function useResponsiveLayout(): ResponsiveLayoutState {
  const [state, setState] = useState<ResponsiveLayoutState>(() => {
    const w = typeof window !== 'undefined' ? window.innerWidth : 1200;
    const h = typeof window !== 'undefined' ? window.innerHeight : 800;
    return computeLayout(w, h);
  });

  useEffect(() => {
    let rafId: number | null = null;

    const handleResize = () => {
      if (rafId !== null) return;
      rafId = requestAnimationFrame(() => {
        rafId = null;
        const w = window.innerWidth;
        const h = window.innerHeight;
        setState((prev) => {
          if (prev.width === w && prev.height === h) return prev;
          return computeLayout(w, h);
        });
      });
    };

    window.addEventListener('resize', handleResize, { passive: true });
    return () => {
      window.removeEventListener('resize', handleResize);
      if (rafId !== null) {
        cancelAnimationFrame(rafId);
      }
    };
  }, []);

  return state;
}

export function useContainerWidth(ref: React.RefObject<HTMLElement | null>): number {
  const [width, setWidth] = useState<number>(() => ref.current?.clientWidth ?? 0);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;

    setWidth(el.clientWidth);
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        setWidth(Math.round(entry.contentRect.width));
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [ref]);

  return width;
}
