import type React from 'react';
import type { MediaItem } from '../services/desktop-types';

/**
 * Handles Windows Explorer-style arrow key navigation and Enter-to-open
 * across responsive grid and list containers marked with `data-media-nav-container`
 * and `data-media-nav-item`.
 */
export function handleMediaGridKeyDown(
  e: React.KeyboardEvent<HTMLElement>,
  items: MediaItem[],
  currentIndex: number,
  onSelect: (item: MediaItem) => void,
  onOpen: (item: MediaItem) => void
): void {
  const currentItem = items[currentIndex];
  if (!currentItem) return;

  if (e.key === 'Enter' && !e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
    e.preventDefault();
    e.stopPropagation();
    if (!currentItem.isMissing) {
      onOpen(currentItem);
    }
    return;
  }

  if (
    e.key !== 'ArrowLeft' &&
    e.key !== 'ArrowRight' &&
    e.key !== 'ArrowUp' &&
    e.key !== 'ArrowDown'
  ) {
    return;
  }

  if (e.altKey || e.ctrlKey || e.metaKey) {
    return;
  }

  e.preventDefault();
  e.stopPropagation();

  const currentEl = e.currentTarget;
  const container = currentEl.closest('[data-media-nav-container]');
  const navEls = container
    ? Array.from(container.querySelectorAll<HTMLElement>('[data-media-nav-item]'))
    : [];

  let nextIndex = currentIndex;

  if (e.key === 'ArrowRight') {
    nextIndex = Math.min(items.length - 1, currentIndex + 1);
  } else if (e.key === 'ArrowLeft') {
    nextIndex = Math.max(0, currentIndex - 1);
  } else if (navEls.length === items.length) {
    const currentRect = currentEl.getBoundingClientRect();
    if (e.key === 'ArrowDown') {
      let bestIndex = -1;
      let bestTop = Infinity;
      let bestLeftDist = Infinity;
      for (let i = currentIndex + 1; i < navEls.length; i++) {
        const el = navEls[i];
        if (!el) continue;
        const r = el.getBoundingClientRect();
        if (r.top > currentRect.top + 4) {
          if (r.top < bestTop - 4) {
            bestTop = r.top;
            bestLeftDist = Math.abs(r.left - currentRect.left);
            bestIndex = i;
          } else if (Math.abs(r.top - bestTop) <= 4) {
            const dist = Math.abs(r.left - currentRect.left);
            if (dist < bestLeftDist) {
              bestLeftDist = dist;
              bestIndex = i;
            }
          }
        }
      }
      if (bestIndex !== -1) {
        nextIndex = bestIndex;
      }
    } else if (e.key === 'ArrowUp') {
      let bestIndex = -1;
      let bestTop = -Infinity;
      let bestLeftDist = Infinity;
      for (let i = currentIndex - 1; i >= 0; i--) {
        const el = navEls[i];
        if (!el) continue;
        const r = el.getBoundingClientRect();
        if (r.top < currentRect.top - 4) {
          if (r.top > bestTop + 4) {
            bestTop = r.top;
            bestLeftDist = Math.abs(r.left - currentRect.left);
            bestIndex = i;
          } else if (Math.abs(r.top - bestTop) <= 4) {
            const dist = Math.abs(r.left - currentRect.left);
            if (dist < bestLeftDist) {
              bestLeftDist = dist;
              bestIndex = i;
            }
          }
        }
      }
      if (bestIndex !== -1) {
        nextIndex = bestIndex;
      }
    }
  } else if (e.key === 'ArrowDown') {
    nextIndex = Math.min(items.length - 1, currentIndex + 1);
  } else if (e.key === 'ArrowUp') {
    nextIndex = Math.max(0, currentIndex - 1);
  }

  const nextItem = items[nextIndex];
  if (nextIndex !== currentIndex && nextItem) {
    onSelect(nextItem);
    const targetEl = navEls[nextIndex];
    if (targetEl) {
      targetEl.focus({ preventScroll: true });
      targetEl.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }
  }
}
