export type ShortcutCategory =
  | 'Playback'
  | 'Seeking & Speed'
  | 'Audio & Subtitles'
  | 'Window & View'
  | 'Library & Tools';

export type ShortcutScope = 'global' | 'player';

export type ShortcutActionId =
  | 'playPause'
  | 'playPauseAlt'
  | 'mute'
  | 'nextTrack'
  | 'prevTrack'
  | 'openFile'
  | 'seekForward'
  | 'seekBackward'
  | 'seekForwardLong'
  | 'seekBackwardLong'
  | 'volumeUp'
  | 'volumeDown'
  | 'frameCapture'
  | 'audioTracks'
  | 'subtitleTracks'
  | 'playerFullscreen'
  | 'appFullscreen'
  | 'toggleSidebar'
  | 'navigateBack'
  | 'navigateForward'
  | 'globalSearch'
  | 'openUrl'
  | 'mediaInfo'
  | 'mediaInfoAlt'
  | 'shortcutsCheatsheet';

export interface ShortcutMetadata {
  id: ShortcutActionId;
  label: string;
  description: string;
  category: ShortcutCategory;
  defaultCombo: string;
  scope: ShortcutScope;
  critical?: boolean;
}

export const SHORTCUT_CATEGORIES: ShortcutCategory[] = [
  'Playback',
  'Seeking & Speed',
  'Audio & Subtitles',
  'Window & View',
  'Library & Tools',
];

export const SHORTCUT_METADATA: ShortcutMetadata[] = [
  // Playback
  {
    id: 'playPause',
    label: 'Play / Pause',
    description: 'Toggle playback of the current video',
    category: 'Playback',
    defaultCombo: 'Space',
    scope: 'global',
  },
  {
    id: 'playPauseAlt',
    label: 'Play / Pause (Alternate)',
    description: 'Alternate YouTube-style play/pause toggle',
    category: 'Playback',
    defaultCombo: 'K',
    scope: 'global',
  },
  {
    id: 'mute',
    label: 'Mute / Unmute',
    description: 'Toggle audio mute',
    category: 'Playback',
    defaultCombo: 'M',
    scope: 'global',
  },
  {
    id: 'nextTrack',
    label: 'Next Playlist Video',
    description: 'Play the next video in the active playlist',
    category: 'Playback',
    defaultCombo: 'N',
    scope: 'player',
  },
  {
    id: 'prevTrack',
    label: 'Previous Playlist Video',
    description: 'Play the previous video in the active playlist',
    category: 'Playback',
    defaultCombo: 'P',
    scope: 'player',
  },
  {
    id: 'openFile',
    label: 'Open Video File',
    description: 'Open the native file picker to play a local video',
    category: 'Playback',
    defaultCombo: 'O',
    scope: 'player',
  },

  // Seeking & Speed
  {
    id: 'seekForward',
    label: 'Seek Forward',
    description: 'Jump forward by the configured step',
    category: 'Seeking & Speed',
    defaultCombo: 'ArrowRight',
    scope: 'global',
  },
  {
    id: 'seekBackward',
    label: 'Seek Backward',
    description: 'Jump backward by the configured step',
    category: 'Seeking & Speed',
    defaultCombo: 'ArrowLeft',
    scope: 'global',
  },
  {
    id: 'seekForwardLong',
    label: 'Seek Forward (10s)',
    description: 'Jump forward 10 seconds',
    category: 'Seeking & Speed',
    defaultCombo: 'L',
    scope: 'global',
  },
  {
    id: 'seekBackwardLong',
    label: 'Seek Backward (10s)',
    description: 'Jump backward 10 seconds',
    category: 'Seeking & Speed',
    defaultCombo: 'J',
    scope: 'global',
  },
  {
    id: 'volumeUp',
    label: 'Volume Up',
    description: 'Increase playback volume by 5%',
    category: 'Seeking & Speed',
    defaultCombo: 'ArrowUp',
    scope: 'global',
  },
  {
    id: 'volumeDown',
    label: 'Volume Down',
    description: 'Decrease playback volume by 5%',
    category: 'Seeking & Speed',
    defaultCombo: 'ArrowDown',
    scope: 'global',
  },
  {
    id: 'frameCapture',
    label: 'Frame Capture Mode',
    description: 'Open frame-stepping and screenshot capture panel',
    category: 'Seeking & Speed',
    defaultCombo: 'Ctrl+Shift+F',
    scope: 'player',
  },

  // Audio & Subtitles
  {
    id: 'audioTracks',
    label: 'Audio Tracks',
    description: 'Open the audio track selector modal',
    category: 'Audio & Subtitles',
    defaultCombo: 'A',
    scope: 'player',
  },
  {
    id: 'subtitleTracks',
    label: 'Subtitle Tracks',
    description: 'Open the subtitle track & styling modal',
    category: 'Audio & Subtitles',
    defaultCombo: 'S',
    scope: 'player',
  },

  // Window & View
  {
    id: 'playerFullscreen',
    label: 'Player Fullscreen',
    description: 'Toggle cinema fullscreen playback',
    category: 'Window & View',
    defaultCombo: 'F',
    scope: 'global',
  },
  {
    id: 'appFullscreen',
    label: 'Window Fullscreen',
    description: 'Toggle application window fullscreen',
    category: 'Window & View',
    defaultCombo: 'F11',
    scope: 'global',
  },
  {
    id: 'toggleSidebar',
    label: 'Toggle Sidebar',
    description: 'Collapse or expand the navigation sidebar',
    category: 'Window & View',
    defaultCombo: 'Ctrl+B',
    scope: 'global',
  },
  {
    id: 'navigateBack',
    label: 'Previous Page',
    description: 'Navigate back to the previous page',
    category: 'Window & View',
    defaultCombo: 'Alt+ArrowLeft',
    scope: 'global',
  },
  {
    id: 'navigateForward',
    label: 'Next Page',
    description: 'Navigate forward to the next page',
    category: 'Window & View',
    defaultCombo: 'Alt+ArrowRight',
    scope: 'global',
  },

  // Library & Tools
  {
    id: 'globalSearch',
    label: 'Global Search',
    description: 'Search videos, folders, playlists, and recent history',
    category: 'Library & Tools',
    defaultCombo: 'Ctrl+F',
    scope: 'global',
    critical: true,
  },
  {
    id: 'openUrl',
    label: 'Open Network Stream',
    description: 'Open the URL / stream modal (HLS, DASH, RTSP, yt-dlp)',
    category: 'Library & Tools',
    defaultCombo: 'Ctrl+U',
    scope: 'global',
  },
  {
    id: 'mediaInfo',
    label: 'Media Properties',
    description: 'Inspect codec, bitrate, HDR/color space, and streams',
    category: 'Library & Tools',
    defaultCombo: 'Ctrl+I',
    scope: 'global',
  },
  {
    id: 'mediaInfoAlt',
    label: 'Selected Item Properties',
    description: 'Open properties for the currently selected video card',
    category: 'Library & Tools',
    defaultCombo: 'Alt+Enter',
    scope: 'global',
  },
  {
    id: 'shortcutsCheatsheet',
    label: 'Shortcuts Cheatsheet',
    description: 'Show all active keyboard shortcuts',
    category: 'Library & Tools',
    defaultCombo: 'Shift+/',
    scope: 'global',
  },
];

export const DEFAULT_SHORTCUTS: Record<ShortcutActionId, string> = SHORTCUT_METADATA.reduce(
  (acc, item) => {
    acc[item.id] = item.defaultCombo;
    return acc;
  },
  {} as Record<ShortcutActionId, string>
);

export function resolveShortcuts(
  overrides?: Partial<Record<ShortcutActionId, string>>
): Record<ShortcutActionId, string> {
  const merged = { ...DEFAULT_SHORTCUTS };
  if (!overrides) return merged;
  for (const meta of SHORTCUT_METADATA) {
    const val = overrides[meta.id];
    if (typeof val === 'string') {
      merged[meta.id] = val;
    }
  }
  return merged;
}

const MODIFIER_KEYS = new Set(['Control', 'Shift', 'Alt', 'Meta']);

function normalizeCodeToKeyName(code: string, key: string): string {
  if (code === 'Space' || key === ' ') return 'Space';
  if (code.startsWith('Key') && code.length === 4) {
    return code.slice(3).toUpperCase();
  }
  if (code.startsWith('Digit') && code.length === 6) {
    return code.slice(5);
  }
  if (code === 'Slash') return '/';
  if (code === 'Backslash') return '\\';
  if (code === 'Comma') return ',';
  if (code === 'Period') return '.';
  if (code === 'Minus') return '-';
  if (code === 'Equal') return '=';
  if (code === 'BracketLeft') return '[';
  if (code === 'BracketRight') return ']';
  if (code === 'Semicolon') return ';';
  if (code === 'Quote') return "'";
  if (code === 'Backquote') return '`';
  if (
    code === 'ArrowUp' ||
    code === 'ArrowDown' ||
    code === 'ArrowLeft' ||
    code === 'ArrowRight' ||
    code === 'Enter' ||
    code === 'Backspace' ||
    code === 'Escape' ||
    code === 'Tab' ||
    code === 'Delete' ||
    code === 'Home' ||
    code === 'End' ||
    code === 'PageUp' ||
    code === 'PageDown' ||
    code === 'BrowserBack' ||
    code === 'BrowserForward' ||
    /^F([1-9]|1[0-2])$/.test(code)
  ) {
    return code;
  }
  if (key.length === 1) return key.toUpperCase();
  return key;
}

export function eventToShortcutCombo(e: Pick<KeyboardEvent, 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey' | 'code' | 'key'>): string | null {
  if (MODIFIER_KEYS.has(e.key)) {
    return null;
  }
  const parts: string[] = [];
  if (e.ctrlKey || e.metaKey) parts.push('Ctrl');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey) parts.push('Shift');

  const keyName = normalizeCodeToKeyName(e.code || '', e.key || '');
  if (!keyName) return null;
  parts.push(keyName);
  return parts.join('+');
}

export function matchesShortcut(
  e: Pick<KeyboardEvent, 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey' | 'code' | 'key'>,
  combo: string | undefined
): boolean {
  if (!combo) return false;
  const actual = eventToShortcutCombo(e);
  if (!actual) return false;
  return actual.toLowerCase() === combo.toLowerCase();
}

const isMacPlatform =
  typeof navigator !== 'undefined' && /Mac|iPhone|iPad|iPod/i.test(navigator.platform || '');

export function formatShortcutForDisplay(combo: string | undefined): string {
  if (!combo) return 'Unbound';
  return combo
    .split('+')
    .map((part) => {
      if (part === 'Ctrl') return isMacPlatform ? '⌘' : 'Ctrl';
      if (part === 'Alt') return isMacPlatform ? '⌥' : 'Alt';
      if (part === 'Shift') return isMacPlatform ? '⇧' : 'Shift';
      if (part === 'ArrowUp') return '↑';
      if (part === 'ArrowDown') return '↓';
      if (part === 'ArrowLeft') return '←';
      if (part === 'ArrowRight') return '→';
      if (part === 'Space') return 'Space';
      if (part === '/') return '/';
      return part;
    })
    .join(isMacPlatform ? '' : '+');
}

export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true;
  if (target.isContentEditable) return true;
  return Boolean(target.closest('[contenteditable="true"]'));
}
