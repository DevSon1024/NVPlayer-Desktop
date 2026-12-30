import React, { useState, useEffect, useRef } from 'react';
import {
  Palette,
  PlaySquare,
  Cpu,
  Subtitles,
  Download,
  Upload,
  RotateCcw,
  ShieldCheck,
  Layers,
  Check,
  Sun,
  Moon,
  Laptop,
  Sparkles,
  CheckCircle2,
  AlertCircle,
  Film,
  SlidersHorizontal,
  Trash2,
  AlertTriangle,
  RefreshCw,
  Loader2,
  Keyboard,
  PanelLeftClose,
  PanelLeftOpen,
  Info,
  Monitor,
  HardDrive,
  Globe,
  Copy,
  FolderOpen,
  FolderPlus,
} from 'lucide-react';
import { ShortcutsSettingsPanel } from './settings/ShortcutsSettingsPanel';
import { useResizablePane } from '../hooks/useResizablePane';
import { useContainerWidth } from '../hooks/useResponsiveLayout';
import { ResizeHandle } from './ResizeHandle';
import { NosvedLogo } from './NosvedLogo';
import type { PlaybackStatus } from '../types/electron';
import type {
  DefaultPlayerStatus,
  LibraryRootFolder,
  SystemHardwareInfo,
  YtdlpAvailability,
} from '../services/desktop-types';
import { desktopAPI } from '../services/desktop-api';
import type { TauriPingResponse, TauriRuntimeDiagnostics } from '../utils/tauriDiagnostics';
import {
  AppSettings,
  AVAILABLE_PALETTES,
  AccentPalette,
  LibraryViewMode,
  THUMBNAIL_STRATEGIES,
} from '../types/settings';
import { formatBytes } from '../utils/formatters';

interface SettingsViewProps {
  settings: AppSettings;
  onUpdateSetting: <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => void;
  onUpdateSettingsBatch?: (patch: Partial<AppSettings>) => void;
  onResetSettings: () => void;
  onExportSettings: () => Promise<void>;
  onImportSettings: () => Promise<void>;
  playbackStatus: PlaybackStatus;
  nativePoc: { success: boolean; stage: string; apiVersion?: { formatted: string } } | null;
  playerStatus: { state: string; apiVersion?: { formatted: string }; error?: string } | null;
  isFullscreen: boolean;
  systemAccentColor?: string | null;
  onClearThumbnailCache?: () => Promise<boolean>;
  tauriDiagnostics?: TauriRuntimeDiagnostics | null;
  tauriPing?: TauriPingResponse | null;
  onTestTauriPing?: () => Promise<TauriPingResponse | null>;
  initialSection?: SettingsSection;
  onActiveSectionChange?: (section: SettingsSection) => void;
  onShortcutRecordingChange?: (recording: boolean) => void;
  libraryRoots?: LibraryRootFolder[];
  onSelectLibraryFolder?: () => Promise<unknown>;
  onRemoveLibraryRoot?: (path: string) => Promise<unknown>;
  onRefreshLibrary?: () => Promise<unknown>;
}

export type SettingsSection =
  | 'appearance'
  | 'player'
  | 'folders'
  | 'shortcuts'
  | 'engine'
  | 'subtitles'
  | 'backup'
  | 'diagnostics'
  | 'about';

interface ToggleRowProps {
  label: string;
  desc: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

const SettingToggleRow: React.FC<ToggleRowProps> = ({ label, desc, checked, onChange }) => (
  <div className="flex items-center justify-between gap-4 py-3 border-b border-border/40 last:border-none">
    <div className="flex flex-col gap-0.5 max-w-[80%]">
      <span className="text-xs font-semibold text-foreground tracking-tight">{label}</span>
      <span className="text-[11px] text-muted-foreground leading-relaxed">{desc}</span>
    </div>
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      onClick={() => onChange(!checked)}
      className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer rounded-full border-2 border-transparent transition-all duration-200 ease-in-out focus:outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-offset-2 ${
        checked
          ? 'bg-primary shadow-[0_0_10px_rgba(59,130,246,0.3)]'
          : 'bg-surface-elevated border border-border/80 hover:border-outline'
      }`}
    >
      <span className="sr-only">{label}</span>
      <span
        className={`pointer-events-none inline-block h-5 w-5 transform rounded-full shadow-md transition-all duration-200 ease-in-out ${
          checked
            ? 'translate-x-5 bg-primary-foreground scale-105'
            : 'translate-x-0 bg-muted-foreground/80'
        }`}
      />
    </button>
  </div>
);

export const SettingsView: React.FC<SettingsViewProps> = ({
  settings,
  onUpdateSetting,
  onUpdateSettingsBatch,
  onResetSettings,
  onExportSettings,
  onImportSettings,
  playbackStatus,
  nativePoc,
  playerStatus,
  isFullscreen,
  systemAccentColor,
  onClearThumbnailCache,
  tauriDiagnostics,
  tauriPing,
  onTestTauriPing,
  initialSection,
  onActiveSectionChange,
  onShortcutRecordingChange,
  libraryRoots = [],
  onSelectLibraryFolder,
  onRemoveLibraryRoot,
  onRefreshLibrary,
}) => {
  const [activeSection, setActiveSection] = useState<SettingsSection>(initialSection || 'appearance');

  useEffect(() => {
    if (initialSection) {
      setActiveSection(initialSection);
    }
  }, [initialSection]);

  const selectSection = (section: SettingsSection) => {
    setActiveSection(section);
    onActiveSectionChange?.(section);
  };
  const [feedbackMessage, setFeedbackMessage] = useState<{ type: 'success' | 'error'; text: string } | null>(null);
  const [isResetConfirmOpen, setIsResetConfirmOpen] = useState(false);
  const [isClearingCache, setIsClearingCache] = useState(false);
  const [isGeneratingThumbnails, setIsGeneratingThumbnails] = useState(false);
  const [thumbnailPendingCount, setThumbnailPendingCount] = useState(0);
  const [defaultPlayerStatus, setDefaultPlayerStatus] = useState<DefaultPlayerStatus | null>(null);
  const [isUpdatingDefaultPlayer, setIsUpdatingDefaultPlayer] = useState(false);
  const [ytdlpInfo, setYtdlpInfo] = useState<YtdlpAvailability | null>(null);
  const [isCheckingYtdlp, setIsCheckingYtdlp] = useState(false);
  const [isUpdatingYtdlp, setIsUpdatingYtdlp] = useState(false);
  const [ytdlpFeedback, setYtdlpFeedback] = useState<{ ok: boolean; text: string } | null>(null);
  const [systemHwInfo, setSystemHwInfo] = useState<SystemHardwareInfo | null>(null);
  const [isLoadingHwInfo, setIsLoadingHwInfo] = useState(false);
  const [copiedAboutInfo, setCopiedAboutInfo] = useState(false);
  const [isPruningLibrary, setIsPruningLibrary] = useState(false);

  const refreshYtdlpStatus = async () => {
    setIsCheckingYtdlp(true);
    try {
      const res = await desktopAPI.checkYtdlpAvailable();
      setYtdlpInfo(res);
    } catch {
      setYtdlpInfo({ available: false, binary: null, version: null });
    } finally {
      setIsCheckingYtdlp(false);
    }
  };

  const handleUpdateYtdlp = async () => {
    setIsUpdatingYtdlp(true);
    setYtdlpFeedback(null);
    try {
      const res = await desktopAPI.updateYtdlp();
      setYtdlpInfo({
        available: Boolean(res.binary),
        binary: res.binary,
        version: res.currentVersion ?? res.previousVersion,
      });
      setYtdlpFeedback({
        ok: res.success,
        text:
          res.updated && res.previousVersion && res.currentVersion && res.previousVersion !== res.currentVersion
            ? `Updated ${res.binary ?? 'yt-dlp'} from ${res.previousVersion} to ${res.currentVersion}.`
            : res.message,
      });
    } catch (err) {
      setYtdlpFeedback({
        ok: false,
        text: err instanceof Error ? err.message : 'Failed to update yt-dlp.',
      });
    } finally {
      setIsUpdatingYtdlp(false);
    }
  };

  useEffect(() => {
    desktopAPI.getDefaultPlayerStatus?.().then(setDefaultPlayerStatus).catch(() => {});
    refreshYtdlpStatus().catch(() => {});
    setIsLoadingHwInfo(true);
    desktopAPI
      .getSystemHardwareInfo()
      .then(setSystemHwInfo)
      .catch(() => {})
      .finally(() => setIsLoadingHwInfo(false));
  }, []);
  const containerRef = useRef<HTMLDivElement>(null);
  const containerWidth = useContainerWidth(containerRef);
  const isNarrowSettings = containerWidth > 0 && containerWidth < 720;

  const SETTINGS_MINI_RAIL_WIDTH = 68;
  const SETTINGS_DEFAULT_WIDTH = 220;
  const SETTINGS_COMPACT_THRESHOLD = 124;
  const SETTINGS_SNAP_COLLAPSE = 96;

  const isSubCollapsed = Boolean(settings.settingsSidebarCollapsed);
  const effectiveSubPersisted = isSubCollapsed
    ? SETTINGS_MINI_RAIL_WIDTH
    : Math.max(SETTINGS_COMPACT_THRESHOLD, settings.settingsSidebarWidth || SETTINGS_DEFAULT_WIDTH);

  const commitSubSidebarLayout = (patch: Partial<AppSettings>) => {
    if (onUpdateSettingsBatch) {
      onUpdateSettingsBatch(patch);
    } else {
      for (const [k, v] of Object.entries(patch)) {
        onUpdateSetting(k as keyof AppSettings, v as AppSettings[keyof AppSettings]);
      }
    }
  };

  const {
    width: subSidebarWidth,
    minWidth: subSidebarMinWidth,
    maxWidth: subSidebarMaxWidth,
    isDragging: isSubSidebarDragging,
    handlePointerDown: handleSubSidebarPointerDown,
    stepWidth: stepSubSidebarWidth,
  } = useResizablePane({
    persistedWidth: effectiveSubPersisted,
    defaultWidth: SETTINGS_DEFAULT_WIDTH,
    minWidth: SETTINGS_MINI_RAIL_WIDTH,
    maxWidth: 300,
    minRemainingWidth: 360,
    getContainerWidth: () => containerRef.current?.clientWidth ?? window.innerWidth - 220,
    onCommitWidth: (finalWidth) => {
      if (
        finalWidth <= SETTINGS_SNAP_COLLAPSE ||
        (isSubCollapsed && finalWidth < SETTINGS_COMPACT_THRESHOLD)
      ) {
        commitSubSidebarLayout({ settingsSidebarCollapsed: true });
      } else {
        commitSubSidebarLayout({
          settingsSidebarCollapsed: false,
          settingsSidebarWidth: Math.max(SETTINGS_COMPACT_THRESHOLD, finalWidth),
        });
      }
    },
  });

  const isSubCompact = subSidebarWidth < SETTINGS_COMPACT_THRESHOLD;

  const handleResetSubSidebar = () => {
    commitSubSidebarLayout({
      settingsSidebarCollapsed: false,
      settingsSidebarWidth: SETTINGS_DEFAULT_WIDTH,
    });
  };

  const getSubNavBtnClass = (isActive: boolean) =>
    `flex items-center ${
      isSubCompact ? 'justify-center px-2' : 'gap-3 px-3.5'
    } py-2.5 rounded-xl text-sm font-medium transition cursor-pointer border-none text-left w-full overflow-hidden ${
      isActive
        ? 'bg-primary-container text-on-primary-container font-semibold shadow-sm'
        : 'bg-transparent text-muted-foreground hover:bg-surface-elevated hover:text-foreground'
    }`;

  useEffect(() => {
    if (!window.nosvedAPI?.onThumbnailStatus) return;
    if (window.nosvedAPI.getThumbnailStatus) {
      window.nosvedAPI.getThumbnailStatus().then((status) => {
        if (status) {
          setIsGeneratingThumbnails(status.isGenerating);
          setThumbnailPendingCount(status.pendingCount);
        }
      }).catch(() => {});
    }

    const unsub = window.nosvedAPI.onThumbnailStatus((status) => {
      setIsGeneratingThumbnails(status.isGenerating);
      setThumbnailPendingCount(status.pendingCount);
      if (!status.isGenerating && isGeneratingThumbnails) {
        showFeedback('success', 'All video thumbnails generated successfully.');
      }
    });
    return unsub;
  }, [isGeneratingThumbnails]);

  const handleRefreshThumbnails = async () => {
    if (!window.nosvedAPI?.refreshAllThumbnails) return;
    setIsGeneratingThumbnails(true);
    try {
      await window.nosvedAPI.refreshAllThumbnails(true);
      showFeedback('success', 'Background thumbnail generation started.');
    } catch {
      showFeedback('error', 'Failed to start thumbnail generation.');
      setIsGeneratingThumbnails(false);
    }
  };

  const showFeedback = (type: 'success' | 'error', text: string) => {
    setFeedbackMessage({ type, text });
    setTimeout(() => {
      setFeedbackMessage(null);
    }, 3500);
  };

  const handleExport = async () => {
    try {
      await onExportSettings();
      showFeedback('success', 'Settings exported successfully.');
    } catch (e) {
      showFeedback('error', e instanceof Error ? e.message : 'Failed to export settings');
    }
  };

  const handleImport = async () => {
    try {
      await onImportSettings();
      showFeedback('success', 'Settings imported and applied successfully.');
    } catch (e) {
      showFeedback('error', e instanceof Error ? e.message : 'Failed to import settings');
    }
  };

  return (
    <div
      ref={containerRef}
      className={`flex-1 min-h-0 min-w-0 flex ${
        isNarrowSettings ? 'flex-col' : 'flex-row'
      } h-full w-full overflow-hidden bg-background select-none`}
    >
      {/* Settings Navigation: Horizontal scrollable pill bar on narrow panes (< 720px), resizable sub-sidebar on wide panes */}
      {isNarrowSettings ? (
        <div className="bg-surface border-b border-border px-3 py-2.5 flex items-center gap-1.5 overflow-x-auto shrink-0">
          {(
            [
              { id: 'appearance', label: 'Appearance', icon: Palette },
              { id: 'player', label: 'Player', icon: PlaySquare },
              { id: 'folders', label: 'Folders', icon: FolderOpen },
              { id: 'shortcuts', label: 'Shortcuts', icon: Keyboard },
              { id: 'engine', label: 'Engine', icon: Cpu },
              { id: 'subtitles', label: 'Subtitles', icon: Subtitles },
              { id: 'backup', label: 'Backup', icon: Download },
              { id: 'diagnostics', label: 'Diagnostics', icon: ShieldCheck },
              { id: 'about', label: 'About', icon: Info },
            ] as const
          ).map(({ id, label, icon: Icon }) => {
            const active = activeSection === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => selectSection(id)}
                className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-semibold shrink-0 cursor-pointer border transition-colors ${
                  active
                    ? 'bg-primary-container text-on-primary-container border-primary/30 shadow-sm'
                    : 'bg-surface-muted/60 text-muted-foreground border-border hover:text-foreground'
                }`}
              >
                <Icon size={14} />
                <span>{label}</span>
              </button>
            );
          })}
        </div>
      ) : (
      <aside
        style={{ width: `${subSidebarWidth}px`, minWidth: `${subSidebarWidth}px` }}
        data-resizing={isSubSidebarDragging ? 'true' : undefined}
        className={`relative bg-surface border-r border-border flex flex-col ${
          isSubCompact ? 'px-2.5 py-6 items-center' : 'p-6'
        } gap-5 overflow-y-auto overflow-x-hidden shrink-0 sidebar-width-transition`}
      >
        <div
          className={`flex items-center ${
            isSubCompact ? 'justify-center px-0' : 'justify-between gap-2 px-1'
          } w-full min-w-0`}
        >
          {!isSubCompact && (
            <div className="flex flex-col gap-1 min-w-0">
              <h2 className="text-xl font-bold text-foreground tracking-tight truncate whitespace-nowrap">Preferences</h2>
              <span className="text-[11px] font-semibold text-primary tracking-wider uppercase truncate whitespace-nowrap">
                Persistent Configuration
              </span>
            </div>
          )}
          <button
            type="button"
            onClick={() =>
              commitSubSidebarLayout({ settingsSidebarCollapsed: !isSubCollapsed })
            }
            aria-expanded={!isSubCollapsed}
            aria-controls="settings-sub-nav"
            aria-label={isSubCollapsed ? 'Expand preferences sidebar' : 'Collapse preferences sidebar'}
            title={isSubCollapsed ? 'Expand preferences sidebar' : 'Collapse preferences sidebar'}
            className="p-1.5 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-elevated border border-transparent hover:border-border transition-colors cursor-pointer bg-transparent shrink-0 outline-none focus-visible:ring-2 focus-visible:ring-primary"
          >
            {isSubCollapsed || isSubCompact ? <PanelLeftOpen size={16} /> : <PanelLeftClose size={16} />}
          </button>
        </div>

        <nav id="settings-sub-nav" className="flex flex-col gap-1.5 w-full min-w-0">
          <button
            type="button"
            className={getSubNavBtnClass(activeSection === 'appearance')}
            onClick={() => selectSection('appearance')}
            title="Appearance & Themes"
            aria-label="Appearance & Themes"
          >
            <Palette size={18} className="shrink-0" />
            {!isSubCompact && <span className="truncate whitespace-nowrap">Appearance &amp; Themes</span>}
          </button>

          <button
            type="button"
            className={getSubNavBtnClass(activeSection === 'player')}
            onClick={() => selectSection('player')}
            title="Player & Controls"
            aria-label="Player & Controls"
          >
            <PlaySquare size={18} className="shrink-0" />
            {!isSubCompact && <span className="truncate whitespace-nowrap">Player &amp; Controls</span>}
          </button>

          <button
            type="button"
            className={getSubNavBtnClass(activeSection === 'folders')}
            onClick={() => selectSection('folders')}
            title="Folders & Storage"
            aria-label="Folders & Storage"
          >
            <FolderOpen size={18} className="shrink-0" />
            {!isSubCompact && <span className="truncate whitespace-nowrap">Folders &amp; Storage</span>}
          </button>

          <button
            type="button"
            className={getSubNavBtnClass(activeSection === 'shortcuts')}
            onClick={() => selectSection('shortcuts')}
            title="Keyboard Shortcuts"
            aria-label="Keyboard Shortcuts"
          >
            <Keyboard size={18} className="shrink-0" />
            {!isSubCompact && <span className="truncate whitespace-nowrap">Keyboard Shortcuts</span>}
          </button>

          <button
            type="button"
            className={getSubNavBtnClass(activeSection === 'engine')}
            onClick={() => selectSection('engine')}
            title="libmpv Engine & HWDEC"
            aria-label="libmpv Engine & HWDEC"
          >
            <Cpu size={18} className="shrink-0" />
            {!isSubCompact && <span className="truncate whitespace-nowrap">libmpv Engine &amp; HWDEC</span>}
          </button>

          <button
            type="button"
            className={getSubNavBtnClass(activeSection === 'subtitles')}
            onClick={() => selectSection('subtitles')}
            title="Subtitles & Audio"
            aria-label="Subtitles & Audio"
          >
            <Subtitles size={18} className="shrink-0" />
            {!isSubCompact && <span className="truncate whitespace-nowrap">Subtitles &amp; Audio</span>}
          </button>

          <button
            type="button"
            className={getSubNavBtnClass(activeSection === 'backup')}
            onClick={() => selectSection('backup')}
            title="Backup & Sync"
            aria-label="Backup & Sync"
          >
            <Download size={18} className="shrink-0" />
            {!isSubCompact && <span className="truncate whitespace-nowrap">Backup &amp; Sync</span>}
          </button>

          <button
            type="button"
            className={getSubNavBtnClass(activeSection === 'diagnostics')}
            onClick={() => selectSection('diagnostics')}
            title="System Diagnostics"
            aria-label="System Diagnostics"
          >
            <ShieldCheck size={18} className="shrink-0" />
            {!isSubCompact && <span className="truncate whitespace-nowrap">System Diagnostics</span>}
          </button>

          <button
            type="button"
            className={getSubNavBtnClass(activeSection === 'about')}
            onClick={() => selectSection('about')}
            title="About"
            aria-label="About"
          >
            <Info size={18} className="shrink-0" />
            {!isSubCompact && <span className="truncate whitespace-nowrap">About</span>}
          </button>
        </nav>

        <ResizeHandle
          width={subSidebarWidth}
          minWidth={subSidebarMinWidth}
          maxWidth={subSidebarMaxWidth}
          isDragging={isSubSidebarDragging}
          ariaLabel="Resize settings sidebar"
          onPointerDown={handleSubSidebarPointerDown}
          onReset={handleResetSubSidebar}
          onStep={stepSubSidebarWidth}
        />
      </aside>
      )}

      {/* Settings Content Area */}
      <main className="flex-1 min-w-0 min-h-0 overflow-y-auto overflow-x-hidden px-8 max-md:px-5 max-sm:px-3.5 py-7 max-sm:py-5 pb-24 flex flex-col gap-6 relative">
        {feedbackMessage && (
          <div
            className={`flex items-center gap-2.5 px-4 py-3 rounded-xl text-sm font-medium max-w-[860px] animate-fadeIn ${
              feedbackMessage.type === 'success'
                ? 'bg-emerald-500/15 border border-emerald-500/35 text-emerald-400'
                : 'bg-rose-500/15 border border-rose-500/35 text-rose-400'
            }`}
            role="alert"
          >
            {feedbackMessage.type === 'success' ? (
              <CheckCircle2 size={16} />
            ) : (
              <AlertCircle size={16} />
            )}
            <span>{feedbackMessage.text}</span>
          </div>
        )}

        {/* 1. Appearance & Themes */}
        {activeSection === 'appearance' && (
          <div className="flex flex-col gap-5 max-w-[860px]">
            <div className="flex flex-col gap-1.5 pb-3 border-b border-border">
              <h3 className="text-xl font-bold text-foreground">Appearance & Themes</h3>
              <p className="text-xs text-muted-foreground leading-relaxed">
                Customize app styling, dark mode, AMOLED display, dynamic system accent colors, and video thumbnail frame extraction strategies.
              </p>
            </div>

            {/* Theme Mode & AMOLED Display */}
            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <h4 className="text-sm font-semibold text-foreground">Theme Mode</h4>
              <p className="text-xs text-muted-foreground -mt-2 leading-relaxed">
                Select color scheme mode or follow Windows system default.
              </p>

              <div className="grid grid-cols-3 gap-3">
                <button
                  type="button"
                  className={`flex items-center justify-center gap-2.5 p-3.5 rounded-xl border text-xs font-semibold cursor-pointer transition ${
                    settings.themeMode === 'dark'
                      ? 'bg-primary-container border-primary text-on-primary-container shadow-sm'
                      : 'bg-surface-elevated border-border text-muted-foreground hover:border-primary hover:text-foreground'
                  }`}
                  onClick={() => onUpdateSetting('themeMode', 'dark')}
                >
                  <Moon size={18} />
                  <span>Dark Mode</span>
                </button>

                <button
                  type="button"
                  className={`flex items-center justify-center gap-2.5 p-3.5 rounded-xl border text-xs font-semibold cursor-pointer transition ${
                    settings.themeMode === 'light'
                      ? 'bg-primary-container border-primary text-on-primary-container shadow-sm'
                      : 'bg-surface-elevated border-border text-muted-foreground hover:border-primary hover:text-foreground'
                  }`}
                  onClick={() => onUpdateSetting('themeMode', 'light')}
                >
                  <Sun size={18} />
                  <span>Light Mode</span>
                </button>

                <button
                  type="button"
                  className={`flex items-center justify-center gap-2.5 p-3.5 rounded-xl border text-xs font-semibold cursor-pointer transition ${
                    settings.themeMode === 'system'
                      ? 'bg-primary-container border-primary text-on-primary-container shadow-sm'
                      : 'bg-surface-elevated border-border text-muted-foreground hover:border-primary hover:text-foreground'
                  }`}
                  onClick={() => onUpdateSetting('themeMode', 'system')}
                >
                  <Laptop size={18} />
                  <span>System Default</span>
                </button>
              </div>

              <div className="pt-2 border-t border-border/40">
                <SettingToggleRow
                  label="Pure AMOLED Theme"
                  desc="Enable pitch black (#000000) background and surfaces for OLED displays in Dark Mode"
                  checked={settings.isAmoledTheme}
                  onChange={(checked) => onUpdateSetting('isAmoledTheme', checked)}
                />
              </div>
            </div>

            {/* Dynamic System Color (Windows Accent) */}
            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <div className="flex items-center justify-between">
                <div>
                  <h4 className="text-sm font-semibold text-foreground">Dynamic System Color</h4>
                  <p className="text-xs text-muted-foreground mt-0.5 leading-relaxed">
                    Derive application primary accents dynamically from Windows wallpaper and system accent.
                  </p>
                </div>
                {systemAccentColor && (
                  <div className="flex items-center gap-2 px-3 py-1 rounded-full border border-border bg-surface-elevated text-xs">
                    <div
                      className="w-3.5 h-3.5 rounded-full border border-black/20"
                      style={{ backgroundColor: systemAccentColor }}
                    />
                    <span className="font-mono text-[11px] text-muted-foreground">{systemAccentColor}</span>
                  </div>
                )}
              </div>

              <SettingToggleRow
                label="Use Windows System Accent Color"
                desc={
                  systemAccentColor
                    ? `Derive accent colors directly from Windows theme palette (${systemAccentColor})`
                    : 'Derive accent colors directly from Windows theme palette (available on Windows)'
                }
                checked={settings.dynamicColor}
                onChange={(checked) => onUpdateSetting('dynamicColor', checked)}
              />
            </div>

            {/* Custom Palettes Grid */}
            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <div className="flex items-center justify-between">
                <div>
                  <h4 className="text-sm font-semibold text-foreground">Accent Palettes</h4>
                  <p className="text-xs text-muted-foreground mt-0.5 leading-relaxed">
                    Choose custom design colors and tints for buttons, highlights, and surfaces.
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  {settings.dynamicColor && (
                    <span className="px-2.5 py-0.5 rounded-full text-[10px] font-semibold bg-primary-container text-on-primary-container border border-primary/30">
                      Dynamic Active
                    </span>
                  )}
                  <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-medium bg-primary/10 text-primary border border-primary/20">
                    <Sparkles size={13} />
                    <span>{AVAILABLE_PALETTES.length} Palettes</span>
                  </span>
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-3.5">
                {AVAILABLE_PALETTES.map((pal) => {
                  const isSelected = !settings.dynamicColor && settings.accentPalette === pal.id;
                  return (
                    <div
                      key={pal.id}
                      className={`flex items-start gap-3 p-3.5 rounded-xl border cursor-pointer transition select-none ${
                        isSelected
                          ? 'border-primary ring-1 ring-primary bg-surface-elevated shadow-md'
                          : 'border-border bg-surface-elevated/50 hover:border-primary/50 hover:bg-surface-elevated'
                      }`}
                      onClick={() => {
                        if (settings.dynamicColor) {
                          onUpdateSetting('dynamicColor', false);
                        }
                        onUpdateSetting('accentPalette', pal.id as AccentPalette);
                      }}
                      role="button"
                      tabIndex={0}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') {
                          if (settings.dynamicColor) onUpdateSetting('dynamicColor', false);
                          onUpdateSetting('accentPalette', pal.id as AccentPalette);
                        }
                      }}
                    >
                      <div
                        className="w-10 h-10 rounded-xl relative shrink-0 flex items-center justify-center border border-white/10 shadow-sm"
                        style={{ backgroundColor: pal.surfaceColor }}
                      >
                        <div
                          className="w-3.5 h-3.5 rounded-full absolute top-1.5 left-1.5 border border-black/20"
                          style={{ backgroundColor: pal.accentColor }}
                        />
                        <div
                          className="w-3.5 h-3.5 rounded-full absolute bottom-1.5 right-1.5 border border-black/20"
                          style={{ backgroundColor: pal.secondaryColor }}
                        />
                        {isSelected && (
                          <div className="absolute inset-0 flex items-center justify-center text-primary-foreground drop-shadow">
                            <Check size={16} />
                          </div>
                        )}
                      </div>

                      <div className="flex flex-col min-w-0 flex-1">
                        <div className="flex items-center justify-between gap-1">
                          <span className="text-xs font-semibold text-foreground truncate">{pal.name}</span>
                          <span className="text-[10px] text-primary/80 font-mono shrink-0">{pal.sourceInspiration}</span>
                        </div>
                        <p className="text-[11px] text-muted-foreground line-clamp-2 mt-0.5 leading-snug">{pal.description}</p>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>

            {/* Video Thumbnails & Strategic Frame Extraction */}
            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-5 shadow-sm">
              <div className="flex items-center justify-between">
                <div>
                  <h4 className="text-sm font-semibold text-foreground">Thumbnails & Frame Extraction</h4>
                  <p className="text-xs text-muted-foreground mt-0.5 leading-relaxed">
                    Configure preview thumbnail generation and native mpv strategic frame extraction.
                  </p>
                </div>
                <Film size={20} className="text-primary/70" />
              </div>

              <SettingToggleRow
                label="Show Video Thumbnails"
                desc="Display generated preview thumbnail frames across library, playlists, and home screens. When turned off, standard video placeholder icons are displayed."
                checked={settings.showThumbnails}
                onChange={(checked) => onUpdateSetting('showThumbnails', checked)}
              />

              {settings.showThumbnails && (
                <div className="flex flex-col gap-4 pt-2 border-t border-border/40">
                  <div className="flex flex-col gap-1">
                    <span className="text-xs font-semibold text-foreground tracking-tight">Thumbnail Strategy</span>
                    <span className="text-[11px] text-muted-foreground leading-relaxed">
                      Choose how native libmpv extracts preview thumbnails from video files.
                    </span>
                  </div>

                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                    {THUMBNAIL_STRATEGIES.map((strat) => {
                      const isSelected = settings.thumbnailMode === strat.id;
                      return (
                        <div
                          key={strat.id}
                          className={`flex items-start gap-3 p-3.5 rounded-xl border cursor-pointer transition select-none ${
                            isSelected
                              ? 'border-primary ring-1 ring-primary bg-surface-elevated shadow-sm'
                              : 'border-border bg-surface-elevated/40 hover:border-primary/50 hover:bg-surface-elevated'
                          }`}
                          onClick={() => onUpdateSetting('thumbnailMode', strat.id)}
                          role="button"
                          tabIndex={0}
                          onKeyDown={(e) => e.key === 'Enter' && onUpdateSetting('thumbnailMode', strat.id)}
                        >
                          <div
                            className={`w-8 h-8 rounded-lg flex items-center justify-center shrink-0 border transition ${
                              isSelected
                                ? 'bg-primary text-primary-foreground border-primary'
                                : 'bg-surface border-border text-muted-foreground'
                            }`}
                          >
                            {isSelected ? <Check size={16} /> : <Film size={16} />}
                          </div>
                          <div className="flex flex-col min-w-0 flex-1">
                            <div className="flex items-center gap-2">
                              <span className="text-xs font-semibold text-foreground">{strat.name}</span>
                              {strat.isBeta && (
                                <span className="px-1.5 py-0.2 rounded text-[9px] font-bold uppercase tracking-wider bg-amber-500/15 text-amber-500 border border-amber-500/30">
                                  Beta
                                </span>
                              )}
                            </div>
                            <p className="text-[11px] text-muted-foreground mt-0.5 leading-relaxed">{strat.description}</p>
                          </div>
                        </div>
                      );
                    })}
                  </div>

                  {/* Frame Position Beta Warning & Slider */}
                  {settings.thumbnailMode === 'frame_position' && (
                    <div className="flex flex-col gap-3">
                      <div className="flex items-start gap-2.5 p-3.5 rounded-xl bg-amber-500/10 border border-amber-500/30 text-amber-500">
                        <AlertTriangle size={17} className="shrink-0 mt-0.5" />
                        <div className="flex flex-col gap-0.5 text-left">
                          <span className="text-xs font-bold uppercase tracking-wide">Beta Feature Warning</span>
                          <p className="text-[11px] text-amber-500/90 leading-relaxed font-normal">
                            Frame Position requires seeking to arbitrary points across media files. This can significantly increase CPU and disk utilization, and may cause the application to temporarily freeze while thumbnail generation takes time.
                          </p>
                        </div>
                      </div>

                      <div className="flex flex-col gap-2.5 p-4 rounded-xl bg-surface-elevated/60 border border-border">
                        <div className="flex items-center justify-between">
                          <div className="flex items-center gap-2">
                            <SlidersHorizontal size={15} className="text-primary" />
                            <span className="text-xs font-semibold text-foreground">Frame Position Ratio</span>
                          </div>
                          <span className="px-2.5 py-0.5 rounded-full text-xs font-mono font-bold bg-primary text-primary-foreground shadow-sm">
                            {Math.round(settings.thumbnailFramePosition)}%
                          </span>
                        </div>
                        <input
                          type="range"
                          min="0"
                          max="100"
                          step="1"
                          value={settings.thumbnailFramePosition}
                          onChange={(e) => onUpdateSetting('thumbnailFramePosition', Number(e.target.value))}
                          className="w-full h-2 bg-surface-dim rounded-lg appearance-none cursor-pointer accent-primary"
                        />
                        <div className="flex justify-between text-[10px] text-muted-foreground font-mono">
                          <span>0% (First Frame)</span>
                          <span>50% (Midpoint)</span>
                          <span>100% (End of Video)</span>
                        </div>
                      </div>
                    </div>
                  )}

                  {/* Generating Status Animation */}
                  {isGeneratingThumbnails && (
                    <div className="flex items-center gap-3 p-3.5 rounded-xl bg-primary/10 border border-primary/25 text-primary text-xs">
                      <Loader2 size={16} className="animate-spin shrink-0" />
                      <div className="flex flex-col min-w-0 flex-1">
                        <span className="font-semibold text-foreground">Generating Thumbnails in Background</span>
                        <span className="text-[11px] text-muted-foreground mt-0.5">
                          {thumbnailPendingCount > 0
                            ? `${thumbnailPendingCount} video${thumbnailPendingCount === 1 ? '' : 's'} remaining. App remains responsive.`
                            : 'Finalizing frame extraction...'}
                        </span>
                      </div>
                    </div>
                  )}

                  {/* Thumbnail Management Row */}
                  <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pt-3 border-t border-border/40">
                    <div className="flex flex-col gap-0.5">
                      <span className="text-xs font-semibold text-foreground">Thumbnail Management</span>
                      <span className="text-[11px] text-muted-foreground">
                        Refresh all thumbnails without reloading the page, or clear the local cache.
                      </span>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <button
                        type="button"
                        disabled={isGeneratingThumbnails}
                        onClick={handleRefreshThumbnails}
                        className="inline-flex items-center gap-2 px-3.5 py-2 rounded-xl bg-primary/10 text-primary border border-primary/20 hover:bg-primary hover:text-primary-foreground text-xs font-semibold transition cursor-pointer disabled:opacity-50 shrink-0"
                      >
                        <RefreshCw size={14} className={isGeneratingThumbnails ? 'animate-spin' : ''} />
                        <span>{isGeneratingThumbnails ? `Generating (${thumbnailPendingCount})` : 'Refresh Thumbnails'}</span>
                      </button>
                      <button
                        type="button"
                        disabled={isClearingCache || isGeneratingThumbnails}
                        onClick={async () => {
                          if (!onClearThumbnailCache) return;
                          setIsClearingCache(true);
                          try {
                            await onClearThumbnailCache();
                            showFeedback('success', 'Thumbnail cache cleared successfully.');
                          } catch {
                            showFeedback('error', 'Failed to clear thumbnail cache.');
                          } finally {
                            setIsClearingCache(false);
                          }
                        }}
                        className="inline-flex items-center gap-2 px-3.5 py-2 rounded-xl bg-destructive/10 text-destructive border border-destructive/20 hover:bg-destructive hover:text-destructive-foreground text-xs font-semibold transition cursor-pointer disabled:opacity-50 shrink-0"
                      >
                        <Trash2 size={14} />
                        <span>{isClearingCache ? 'Clearing...' : 'Clear Cache'}</span>
                      </button>
                    </div>
                  </div>
                </div>
              )}
            </div>

            {/* UI Contrast & Density */}
            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <h4 className="text-sm font-semibold text-foreground">Visual Accessibility</h4>

              <SettingToggleRow
                label="High Contrast Borders"
                desc="Strengthen surface outlines and element boundaries"
                checked={settings.highContrast}
                onChange={(checked) => onUpdateSetting('highContrast', checked)}
              />

              <SettingToggleRow
                label="Compact Density"
                desc="Reduce layout paddings for maximum information density"
                checked={settings.compactUi}
                onChange={(checked) => onUpdateSetting('compactUi', checked)}
              />
            </div>
          </div>
        )}

        {/* 2. Player & Controls */}
        {activeSection === 'player' && (
          <div className="flex flex-col gap-5 max-w-[860px]">
            <div className="flex flex-col gap-1.5 pb-3 border-b border-border">
              <h3 className="text-xl font-bold text-foreground">Player & Controls</h3>
              <p className="text-xs text-muted-foreground leading-relaxed">
                Configure auto-advance behaviors, seeking increments, overlay timeout, and bottom mini-island.
              </p>
            </div>

            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <SettingToggleRow
                label="Auto-Play Next in Playlist"
                desc="Seamlessly load and play the next video item upon file EOF"
                checked={settings.autoPlayNext}
                onChange={(checked) => onUpdateSetting('autoPlayNext', checked)}
              />

              <SettingToggleRow
                label="Resume Playback Prompt"
                desc="Show prompt banner to resume from previous timestamp"
                checked={settings.resumePlaybackPrompt}
                onChange={(checked) => onUpdateSetting('resumePlaybackPrompt', checked)}
              />

              <SettingToggleRow
                label="Remember last visited page on startup"
                desc="Reopen the last workspace page and sub-view when launching Nosved Player"
                checked={settings.rememberLastPage}
                onChange={(checked) => onUpdateSetting('rememberLastPage', checked)}
              />

              <SettingToggleRow
                label="Hovering Mini-Player Island"
                desc="Display floating bottom progress island when navigating away from player"
                checked={settings.showHoverIsland}
                onChange={(checked) => onUpdateSetting('showHoverIsland', checked)}
              />

              <SettingToggleRow
                label="Remember Volume"
                desc="Preserve last adjusted volume level across sessions"
                checked={settings.rememberVolume}
                onChange={(checked) => onUpdateSetting('rememberVolume', checked)}
              />
            </div>

            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <h4 className="text-sm font-semibold text-foreground">Seeking & Timing</h4>

              <div className="flex items-center justify-between gap-4 py-2 border-b border-border/40">
                <div className="flex flex-col gap-0.5">
                  <span className="text-xs font-medium text-foreground">Seek Interval (Left / Right Arrow)</span>
                  <span className="text-[11px] text-muted-foreground">Time jumped on keyboard arrow shortcut</span>
                </div>
                <div className="inline-flex p-1 rounded-xl bg-surface-muted border border-border gap-1">
                  {[5, 10, 15, 30].map((secs) => (
                    <button
                      key={secs}
                      type="button"
                      className={`px-3 py-1 rounded-lg text-xs font-semibold transition border-none cursor-pointer ${
                        settings.seekStepSeconds === secs
                          ? 'bg-primary text-primary-foreground shadow-sm'
                          : 'bg-transparent text-muted-foreground hover:text-foreground'
                      }`}
                      onClick={() => onUpdateSetting('seekStepSeconds', secs)}
                    >
                      {secs}s
                    </button>
                  ))}
                </div>
              </div>

              <div className="flex items-center justify-between gap-4 py-2">
                <div className="flex flex-col gap-0.5">
                  <span className="text-xs font-medium text-foreground">Fullscreen Controls Auto-Hide</span>
                  <span className="text-[11px] text-muted-foreground">Inactivity delay before fading out controls bar</span>
                </div>
                <div className="inline-flex p-1 rounded-xl bg-surface-muted border border-border gap-1">
                  {[2000, 3000, 5000, 8000].map((ms) => (
                    <button
                      key={ms}
                      type="button"
                      className={`px-3 py-1 rounded-lg text-xs font-semibold transition border-none cursor-pointer ${
                        settings.hideControlsTimeoutMs === ms
                          ? 'bg-primary text-primary-foreground shadow-sm'
                          : 'bg-transparent text-muted-foreground hover:text-foreground'
                      }`}
                      onClick={() => onUpdateSetting('hideControlsTimeoutMs', ms)}
                    >
                      {ms / 1000}s
                    </button>
                  ))}
                </div>
              </div>
            </div>

            {/* Windows Default Video Player & Thumbnail Badge */}
            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <div className="flex items-start justify-between gap-4 flex-wrap">
                <div className="flex items-center gap-3">
                  <NosvedLogo size={40} title="Nosved Player" />
                  <div className="flex flex-col gap-0.5">
                    <div className="flex items-center gap-2">
                      <h4 className="text-sm font-semibold text-foreground">Default Video Player</h4>
                      {defaultPlayerStatus && (
                        <span
                          className={`px-2 py-0.5 rounded-full text-[10px] font-bold uppercase border ${
                            defaultPlayerStatus.isDefault
                              ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30'
                              : defaultPlayerStatus.registered
                              ? 'bg-primary/15 text-primary border-primary/30'
                              : 'bg-surface-muted text-muted-foreground border-border'
                          }`}
                        >
                          {defaultPlayerStatus.isDefault
                            ? `Default (${defaultPlayerStatus.defaultExtensions.length}/${defaultPlayerStatus.totalExtensions})`
                            : defaultPlayerStatus.registered
                            ? 'Registered'
                            : 'Not Registered'}
                        </span>
                      )}
                    </div>
                    <p className="text-xs text-muted-foreground leading-relaxed">
                      Associate Nosved Player with MP4, MKV, AVI, MOV, and WebM files so Windows Explorer shows the app icon badge on video thumbnails and opens videos directly.
                    </p>
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-2.5 flex-wrap pt-1">
                <button
                  type="button"
                  disabled={isUpdatingDefaultPlayer}
                  onClick={async () => {
                    setIsUpdatingDefaultPlayer(true);
                    try {
                      const status = await desktopAPI.openDefaultAppsSettings?.();
                      if (status) setDefaultPlayerStatus(status);
                      showFeedback(
                        'success',
                        'File associations registered. Select Nosved Player Desktop in Windows Default Apps.'
                      );
                    } catch (err) {
                      showFeedback(
                        'error',
                        err instanceof Error ? err.message : 'Failed to open Windows Default Apps settings.'
                      );
                    } finally {
                      setIsUpdatingDefaultPlayer(false);
                    }
                  }}
                  className="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-primary text-primary-foreground text-xs font-semibold shadow-sm hover:opacity-95 transition cursor-pointer border-none disabled:opacity-50"
                >
                  <span>Set as Default Video Player</span>
                </button>

                <button
                  type="button"
                  disabled={isUpdatingDefaultPlayer}
                  onClick={async () => {
                    setIsUpdatingDefaultPlayer(true);
                    try {
                      const status = await desktopAPI.registerDefaultPlayer?.();
                      if (status) setDefaultPlayerStatus(status);
                      showFeedback(
                        'success',
                        'Video file associations and Explorer thumbnail icon badges refreshed.'
                      );
                    } catch (err) {
                      showFeedback(
                        'error',
                        err instanceof Error ? err.message : 'Failed to register file associations.'
                      );
                    } finally {
                      setIsUpdatingDefaultPlayer(false);
                    }
                  }}
                  className="inline-flex items-center gap-2 px-3.5 py-2 rounded-xl bg-surface-elevated hover:bg-surface-muted text-foreground border border-border text-xs font-semibold transition cursor-pointer disabled:opacity-50"
                >
                  <RefreshCw size={13} className={isUpdatingDefaultPlayer ? 'animate-spin' : ''} />
                  <span>Refresh File Associations</span>
                </button>
              </div>
            </div>
          </div>
        )}

        {/* 3. libmpv Engine & HWDEC */}
        {activeSection === 'engine' && (
          <div className="flex flex-col gap-5 max-w-[860px]">
            <div className="flex flex-col gap-1.5 pb-3 border-b border-border">
              <h3 className="text-xl font-bold text-foreground">libmpv Engine & HWDEC</h3>
              <p className="text-xs text-muted-foreground leading-relaxed">
                Direct hardware decoding options and native Windows x64 libmpv player core configuration.
              </p>
            </div>

            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <h4 className="text-sm font-semibold text-foreground">Hardware Video Acceleration</h4>

              <div className="flex flex-col gap-2 py-2 border-b border-border/40">
                <div className="flex flex-col gap-0.5">
                  <span className="text-xs font-medium text-foreground">Hardware Decoding API (hwdec)</span>
                  <span className="text-[11px] text-muted-foreground">Select GPU video acceleration method for video decoding</span>
                </div>
                <select
                  className="w-full px-3.5 py-2.5 rounded-xl bg-surface-elevated border border-border text-foreground text-xs font-medium cursor-pointer outline-none focus:border-primary transition"
                  value={settings.hardwareDecoding}
                  onChange={(e) =>
                    onUpdateSetting(
                      'hardwareDecoding',
                      e.target.value as AppSettings['hardwareDecoding']
                    )
                  }
                >
                  <option value="auto-safe">auto-safe (Recommended: Safe GPU auto-fallback)</option>
                  <option value="d3d11va">d3d11va (Direct3D 11 Video Acceleration)</option>
                  <option value="nvdec">nvdec (NVIDIA NVDEC Core)</option>
                  <option value="auto">auto (Force GPU acceleration)</option>
                  <option value="no">no (Software CPU decoding only)</option>
                </select>
              </div>

              <div className="flex flex-col gap-2 py-2 border-b border-border/40">
                <div className="flex flex-col gap-0.5">
                  <span className="text-xs font-medium text-foreground">Video Output Surface (vo)</span>
                  <span className="text-[11px] text-muted-foreground">Direct3D HWND child surface profile</span>
                </div>
                <select
                  className="w-full px-3.5 py-2.5 rounded-xl bg-surface-elevated border border-border text-foreground text-xs font-medium cursor-pointer outline-none focus:border-primary transition"
                  value={settings.videoOutput}
                  onChange={(e) =>
                    onUpdateSetting(
                      'videoOutput',
                      e.target.value as AppSettings['videoOutput']
                    )
                  }
                >
                  <option value="gpu">gpu (Direct3D 11 / OpenGL Hardware Renderer)</option>
                  <option value="gpu-next">gpu-next (Experimental libplacebo next-gen pipeline)</option>
                  <option value="direct3d">direct3d (Direct3D legacy fallback)</option>
                </select>
              </div>

              <SettingToggleRow
                label="Dynamic Audio Normalization"
                desc="Equalize volume between loud actions and quiet dialogue"
                checked={settings.audioNormalization}
                onChange={(checked) => onUpdateSetting('audioNormalization', checked)}
              />

              <SettingToggleRow
                label="Hardware Deinterlacing"
                desc="Deinterlace interlaced broadcast media streams automatically"
                checked={settings.deinterlace}
                onChange={(checked) => onUpdateSetting('deinterlace', checked)}
              />
            </div>

            {/* Extensible Custom MPV flags for future development */}
            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-3 shadow-sm">
              <h4 className="text-sm font-semibold text-foreground">Advanced MPV Flags & CLI Parameters</h4>
              <p className="text-xs text-muted-foreground leading-relaxed">
                Enter additional libmpv properties and parameters (e.g., --demuxer-max-bytes=150M).
              </p>
              <textarea
                className="w-full p-3 rounded-xl bg-surface-elevated border border-border text-foreground font-mono text-xs outline-none focus:border-primary transition resize-y"
                rows={3}
                placeholder="--keep-open=yes&#10;--interpolation=no"
                value={settings.customMpvOptions}
                onChange={(e) => onUpdateSetting('customMpvOptions', e.target.value)}
              />
              <span className="text-[11px] text-muted-foreground">
                Applied during libmpv initialization and next stream creation.
              </span>
            </div>

            {/* Network Stream Engine (yt-dlp) Updater */}
            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-2.5 min-w-0">
                  <div className="w-9 h-9 rounded-xl bg-primary/10 text-primary flex items-center justify-center shrink-0">
                    <Globe size={18} />
                  </div>
                  <div className="flex flex-col min-w-0">
                    <h4 className="text-sm font-semibold text-foreground">Network Stream Extractor (yt-dlp)</h4>
                    <span className="text-xs text-muted-foreground">
                      {ytdlpInfo?.available
                        ? `Installed: ${ytdlpInfo.binary ?? 'yt-dlp'} ${ytdlpInfo.version ? `v${ytdlpInfo.version}` : ''}`
                        : isCheckingYtdlp
                        ? 'Checking system PATH for yt-dlp...'
                        : 'yt-dlp not detected on system PATH'}
                    </span>
                  </div>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    disabled={isCheckingYtdlp || isUpdatingYtdlp}
                    onClick={() => {
                      refreshYtdlpStatus().catch(() => {});
                    }}
                    className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl border border-border bg-surface-elevated hover:bg-surface-muted text-foreground text-xs font-medium cursor-pointer transition disabled:opacity-50"
                  >
                    <RefreshCw size={13} className={isCheckingYtdlp ? 'animate-spin' : ''} />
                    <span>Check</span>
                  </button>
                  <button
                    type="button"
                    disabled={isUpdatingYtdlp || isCheckingYtdlp}
                    onClick={() => {
                      handleUpdateYtdlp().catch(() => {});
                    }}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-primary text-primary-foreground hover:opacity-90 text-xs font-semibold cursor-pointer border-none transition disabled:opacity-50 shadow-sm"
                  >
                    {isUpdatingYtdlp ? (
                      <Loader2 size={13} className="animate-spin" />
                    ) : (
                      <Download size={13} />
                    )}
                    <span>{isUpdatingYtdlp ? 'Updating...' : 'Update yt-dlp'}</span>
                  </button>
                </div>
              </div>

              {ytdlpFeedback && (
                <div
                  className={`flex items-center gap-2 px-3.5 py-2.5 rounded-xl text-xs font-medium border ${
                    ytdlpFeedback.ok
                      ? 'bg-emerald-500/10 border-emerald-500/30 text-emerald-400'
                      : 'bg-rose-500/10 border-rose-500/30 text-rose-400'
                  }`}
                >
                  {ytdlpFeedback.ok ? <CheckCircle2 size={14} className="shrink-0" /> : <AlertCircle size={14} className="shrink-0" />}
                  <span>{ytdlpFeedback.text}</span>
                </div>
              )}
            </div>
          </div>
        )}

        {/* 4. Subtitles & Audio */}
        {activeSection === 'subtitles' && (
          <div className="flex flex-col gap-5 max-w-[860px]">
            <div className="flex flex-col gap-1.5 pb-3 border-b border-border">
              <h3 className="text-xl font-bold text-foreground">Subtitles & Audio</h3>
              <p className="text-xs text-muted-foreground leading-relaxed">
                Customize subtitle rendering, text size, color styling, and preferred track languages.
              </p>
            </div>

            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <SettingToggleRow
                label="Auto-Load Embedded & External Subtitles"
                desc="Automatically display subtitles matching the media track"
                checked={settings.subtitlesEnabled}
                onChange={(checked) => onUpdateSetting('subtitlesEnabled', checked)}
              />

              <div className="flex flex-col gap-2 py-2 border-b border-border/40">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-medium text-foreground">Subtitle Font Size</span>
                  <span className="font-mono text-xs text-primary font-semibold">{settings.subtitleFontSize}px</span>
                </div>
                <input
                  type="range"
                  min={24}
                  max={64}
                  step={2}
                  className="w-full h-1.5 rounded-lg appearance-none bg-surface-muted hover:bg-border transition cursor-pointer accent-primary"
                  value={settings.subtitleFontSize}
                  onChange={(e) => onUpdateSetting('subtitleFontSize', Number(e.target.value))}
                />
              </div>

              <div className="flex flex-col gap-2 py-2 border-b border-border/40">
                <div className="flex flex-col gap-0.5">
                  <span className="text-xs font-medium text-foreground">Subtitle Text Color</span>
                  <span className="text-[11px] text-muted-foreground">Choose on-screen subtitle typography color</span>
                </div>
                <div className="flex items-center gap-2 mt-1">
                  {[
                    { label: 'White', color: '#FFFFFF' },
                    { label: 'Yellow', color: '#FFF275' },
                    { label: 'Cyan', color: '#70EEFF' },
                    { label: 'Green', color: '#98FB98' },
                  ].map((preset) => (
                    <button
                      key={preset.color}
                      type="button"
                      className={`inline-flex items-center gap-2 px-3 py-1.5 rounded-xl border text-xs font-medium transition cursor-pointer ${
                        settings.subtitleColor === preset.color
                          ? 'bg-primary/10 border-primary text-foreground'
                          : 'bg-surface-elevated border-border text-muted-foreground hover:text-foreground'
                      }`}
                      onClick={() => onUpdateSetting('subtitleColor', preset.color)}
                    >
                      <span className="w-3 h-3 rounded-full border border-black/20" style={{ backgroundColor: preset.color }} />
                      <span>{preset.label}</span>
                    </button>
                  ))}
                </div>
              </div>

              <div className="flex flex-col gap-2 py-2">
                <div className="flex flex-col gap-0.5">
                  <span className="text-xs font-medium text-foreground">Preferred Audio Track Language</span>
                  <span className="text-[11px] text-muted-foreground">ISO 639-2 language code (e.g., eng, jpn, spa, hin)</span>
                </div>
                <input
                  type="text"
                  className="w-44 px-3 py-2 rounded-xl bg-surface-elevated border border-border text-foreground font-mono text-xs outline-none focus:border-primary transition"
                  value={settings.preferAudioLanguage}
                  onChange={(e) => onUpdateSetting('preferAudioLanguage', e.target.value)}
                  placeholder="eng"
                />
              </div>
            </div>
          </div>
        )}

        {/* 5. Backup & Sync (Import/Export) */}
        {activeSection === 'backup' && (
          <div className="flex flex-col gap-5 max-w-[860px]">
            <div className="flex flex-col gap-1.5 pb-3 border-b border-border">
              <h3 className="text-xl font-bold text-foreground">Backup & Settings Sync</h3>
              <p className="text-xs text-muted-foreground leading-relaxed">
                Export and import complete preferences to JSON for easy backup or transferring between devices.
              </p>
            </div>

            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <h4 className="text-sm font-semibold text-foreground">Export & Import Configuration</h4>
              <p className="text-xs text-muted-foreground -mt-2 leading-relaxed">
                All themes, palettes, hardware settings, and controls are saved into a clean JSON file.
              </p>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <button
                  type="button"
                  className="flex items-center gap-3.5 p-4 rounded-xl bg-surface-elevated border border-border hover:border-primary hover:bg-surface-elevated/80 transition cursor-pointer text-left group"
                  onClick={handleExport}
                >
                  <div className="w-10 h-10 rounded-xl flex items-center justify-center bg-primary/10 text-primary group-hover:scale-105 transition-transform">
                    <Download size={22} />
                  </div>
                  <div className="flex flex-col">
                    <span className="text-xs font-semibold text-foreground">Export Settings</span>
                    <span className="text-[11px] text-muted-foreground">Save configuration to a .json backup file</span>
                  </div>
                </button>

                <button
                  type="button"
                  className="flex items-center gap-3.5 p-4 rounded-xl bg-surface-elevated border border-border hover:border-secondary hover:bg-surface-elevated/80 transition cursor-pointer text-left group"
                  onClick={handleImport}
                >
                  <div className="w-10 h-10 rounded-xl flex items-center justify-center bg-secondary/10 text-secondary group-hover:scale-105 transition-transform">
                    <Upload size={22} />
                  </div>
                  <div className="flex flex-col">
                    <span className="text-xs font-semibold text-foreground">Import Settings</span>
                    <span className="text-[11px] text-muted-foreground">Load and apply settings from a .json file</span>
                  </div>
                </button>
              </div>
            </div>

            <div className="bg-destructive/10 border border-destructive/30 rounded-2xl p-6 flex flex-col gap-4">
              <div className="flex items-center gap-3">
                <AlertCircle size={20} className="text-destructive shrink-0" />
                <div>
                  <h4 className="text-sm font-semibold text-destructive">Reset Preferences</h4>
                  <p className="text-xs text-muted-foreground leading-relaxed">
                    Restore all settings, themes, and configurations back to factory defaults.
                  </p>
                </div>
              </div>

              {!isResetConfirmOpen ? (
                <div>
                  <button
                    type="button"
                    className="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-destructive text-destructive-foreground font-semibold text-xs transition hover:bg-destructive/90 cursor-pointer border-none shadow-sm"
                    onClick={() => setIsResetConfirmOpen(true)}
                  >
                    <RotateCcw size={15} />
                    <span>Restore Factory Defaults</span>
                  </button>
                </div>
              ) : (
                <div className="p-4 rounded-xl bg-surface border border-destructive/40 flex flex-col gap-3">
                  <span className="text-xs font-medium text-foreground">
                    Are you sure you want to restore all settings to default?
                  </span>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      className="px-3.5 py-1.5 rounded-lg border border-border text-xs font-medium text-foreground hover:bg-surface-elevated transition cursor-pointer"
                      onClick={() => setIsResetConfirmOpen(false)}
                    >
                      Cancel
                    </button>
                    <button
                      type="button"
                      className="px-3.5 py-1.5 rounded-lg bg-destructive text-destructive-foreground text-xs font-semibold hover:bg-destructive/90 transition cursor-pointer border-none"
                      onClick={() => {
                        onResetSettings();
                        setIsResetConfirmOpen(false);
                        showFeedback('success', 'All settings restored to factory defaults.');
                      }}
                    >
                      Yes, Reset Settings
                    </button>
                  </div>
                </div>
              )}
            </div>
          </div>
        )}

        {/* 6. System Diagnostics */}
        {activeSection === 'diagnostics' && (
          <div className="flex flex-col gap-5 max-w-[860px]">
            <div className="flex flex-col gap-1.5 pb-3 border-b border-border">
              <h3 className="text-xl font-bold text-foreground">System Diagnostics & Security</h3>
              <p className="text-xs text-muted-foreground leading-relaxed">
                Real-time native libmpv engine verification, Win32 HWND status, and Chromium security boundaries.
              </p>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
              <div className="bg-surface border border-border rounded-xl p-4 flex flex-col gap-3 shadow-sm">
                <div className="flex items-center gap-2 text-primary font-semibold text-xs border-b border-border/50 pb-2">
                  <Cpu size={16} />
                  <span>Staged Native Assets</span>
                </div>
                <div className="flex flex-col gap-2">
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">libmpv Binary</span>
                    <span className="font-mono text-foreground font-medium text-[11px]">windows/x64/libmpv-2.dll</span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">Playback State</span>
                    <span className="px-2 py-0.5 rounded text-[10px] font-bold uppercase bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                      {playbackStatus.mediaState}
                    </span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">Video Surface</span>
                    <span className="font-mono text-foreground font-medium text-[11px]">
                      {playbackStatus.videoWidth && playbackStatus.videoHeight
                        ? `${playbackStatus.videoWidth}x${playbackStatus.videoHeight} (Win32 HWND)`
                        : 'Win32 Child HWND (vo=gpu)'}
                    </span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">libmpv API</span>
                    <span className="font-mono text-foreground font-medium text-[11px]">
                      {nativePoc?.apiVersion?.formatted ? `v${nativePoc.apiVersion.formatted} Connected` : 'Probing...'}
                    </span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">Player Service</span>
                    <span className="px-2 py-0.5 rounded text-[10px] font-bold uppercase bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                      {playerStatus?.state ? `State: ${playerStatus.state}` : 'Connecting...'}
                    </span>
                  </div>
                </div>
              </div>

              <div className="bg-surface border border-border rounded-xl p-4 flex flex-col gap-3 shadow-sm">
                <div className="flex items-center gap-2 text-primary font-semibold text-xs border-b border-border/50 pb-2">
                  <ShieldCheck size={16} />
                  <span>WebView2 Security Enforcements</span>
                </div>
                <div className="flex flex-col gap-2">
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">contextIsolation</span>
                    <span className="px-2 py-0.5 rounded text-[10px] font-bold uppercase bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                      true
                    </span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">nodeIntegration</span>
                    <span className="px-2 py-0.5 rounded text-[10px] font-bold uppercase bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                      false
                    </span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">Chromium Sandbox</span>
                    <span className="px-2 py-0.5 rounded text-[10px] font-bold uppercase bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                      true
                    </span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">Navigation Lock</span>
                    <span className="px-2 py-0.5 rounded text-[10px] font-bold uppercase bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                      Enforced
                    </span>
                  </div>
                </div>
              </div>

              <div className="bg-surface border border-border rounded-xl p-4 flex flex-col gap-3 shadow-sm">
                <div className="flex items-center gap-2 text-primary font-semibold text-xs border-b border-border/50 pb-2">
                  <Layers size={16} />
                  <span>Application Architecture</span>
                </div>
                <div className="flex flex-col gap-2">
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">Rendering Mode</span>
                    <span className="font-mono text-foreground font-medium text-[11px]">Direct3D HW-Accel (vo=gpu)</span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">Persistence</span>
                    <span className="font-mono text-foreground font-medium text-[11px]">winsqlite3 (Schema v3)</span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">Fullscreen Mode</span>
                    <span className="font-mono text-foreground font-medium text-[11px]">{isFullscreen ? 'Active' : 'Windowed'}</span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">Current Palette</span>
                    <span className="font-mono text-foreground font-medium text-[11px]">{settings.accentPalette} ({settings.themeMode})</span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">yt-dlp Extractor</span>
                    <span className="font-mono text-foreground font-medium text-[11px]">
                      {ytdlpInfo?.available
                        ? `${ytdlpInfo.binary ?? 'yt-dlp'} ${ytdlpInfo.version ? `v${ytdlpInfo.version}` : 'Installed'}`
                        : isCheckingYtdlp
                        ? 'Checking...'
                        : 'Not installed'}
                    </span>
                  </div>
                </div>
              </div>

              {tauriDiagnostics && (
                <div className="bg-surface border border-border rounded-xl p-4 flex flex-col gap-3 shadow-sm md:col-span-2 lg:col-span-3">
                  <div className="flex items-center justify-between border-b border-border/50 pb-2">
                    <div className="flex items-center gap-2 text-primary font-semibold text-xs">
                      <Cpu size={16} />
                      <span>Tauri 2 Rust Runtime</span>
                    </div>
                    {onTestTauriPing && (
                      <button
                        type="button"
                        onClick={() => {
                          onTestTauriPing().catch(console.error);
                        }}
                        className="px-2.5 py-1 rounded-lg bg-primary-container text-on-primary-container text-[11px] font-semibold cursor-pointer border-none hover:opacity-90 transition-opacity"
                      >
                        Test Rust Ping
                      </button>
                    )}
                  </div>
                  <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3 text-xs">
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-muted-foreground">Tauri Version</span>
                      <span className="font-mono text-foreground font-medium text-[11px]">v{tauriDiagnostics.tauriVersion}</span>
                    </div>
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-muted-foreground">Identifier</span>
                      <span className="font-mono text-foreground font-medium text-[11px]">{tauriDiagnostics.identifier}</span>
                    </div>
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-muted-foreground">Platform / Arch</span>
                      <span className="font-mono text-foreground font-medium text-[11px]">{tauriDiagnostics.platform} / {tauriDiagnostics.arch}</span>
                    </div>
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-muted-foreground">Rust IPC Ping</span>
                      <span className="px-2 py-0.5 rounded text-[10px] font-bold uppercase bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                        {tauriPing ? `${tauriPing.status} (${tauriPing.timestamp})` : 'Pending'}
                      </span>
                    </div>
                  </div>
                </div>
              )}
            </div>
          </div>
        )}
        {activeSection === 'shortcuts' && (
          <ShortcutsSettingsPanel
            shortcuts={settings.shortcuts}
            onUpdateShortcuts={(next) => onUpdateSetting('shortcuts', next)}
            onRecordingChange={onShortcutRecordingChange}
          />
        )}

        {/* Folders & Storage */}
        {activeSection === 'folders' && (
          <div className="flex flex-col gap-5 max-w-[860px]">
            <div className="flex flex-wrap items-center justify-between gap-3 pb-3 border-b border-border">
              <div className="flex flex-col gap-1">
                <h3 className="text-xl font-bold text-foreground">Folders &amp; Storage</h3>
                <p className="text-xs text-muted-foreground leading-relaxed">
                  Manage live watched video folders, default library start view, and self-healing thumbnail cache.
                </p>
              </div>
              {onSelectLibraryFolder && (
                <button
                  type="button"
                  onClick={() => {
                    onSelectLibraryFolder().catch(console.error);
                  }}
                  className="inline-flex items-center gap-2 px-3.5 py-2 rounded-xl bg-primary text-primary-foreground text-xs font-semibold shadow-sm hover:opacity-90 cursor-pointer border-none"
                >
                  <FolderPlus size={15} />
                  <span>Select Folder</span>
                </button>
              )}
            </div>

            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-3 shadow-sm">
              <div className="flex items-center justify-between gap-2">
                <h4 className="text-sm font-semibold text-foreground">Watched Library Folders</h4>
                <span className="text-xs font-mono text-muted-foreground">
                  {libraryRoots.length} {libraryRoots.length === 1 ? 'folder' : 'folders'}
                </span>
              </div>

              {libraryRoots.length === 0 ? (
                <div className="p-4 rounded-xl bg-surface-muted/50 border border-border/60 text-xs text-muted-foreground">
                  No folders selected yet. Click <strong>Select Folder</strong> to build your live video library.
                </div>
              ) : (
                <div className="flex flex-col gap-2">
                  {libraryRoots.map((root) => (
                    <div
                      key={root.id}
                      className="flex flex-wrap items-center justify-between gap-3 p-3.5 rounded-xl bg-surface-muted/60 border border-border/70"
                    >
                      <div className="flex flex-col min-w-0 flex-1 gap-0.5">
                        <div className="flex items-center gap-2 min-w-0">
                          <span className="text-xs font-semibold text-foreground truncate">{root.label}</span>
                          <span
                            className={`px-1.5 py-0.5 rounded text-[10px] font-semibold shrink-0 ${
                              root.existsOnDisk
                                ? 'bg-emerald-500/10 text-emerald-400 border border-emerald-500/20'
                                : 'bg-rose-500/10 text-rose-400 border border-rose-500/20'
                            }`}
                          >
                            {root.existsOnDisk ? 'Online' : 'Offline'}
                          </span>
                        </div>
                        <span className="font-mono text-[11px] text-muted-foreground truncate" title={root.path}>
                          {root.path} &bull; {root.videoCount} videos ({formatBytes(root.totalSize)})
                        </span>
                      </div>

                      <div className="flex items-center gap-1.5 shrink-0">
                        <button
                          type="button"
                          onClick={() => {
                            desktopAPI.showItemInFolder(root.path).catch(console.error);
                          }}
                          className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-surface border border-border hover:bg-surface-elevated text-xs font-medium text-foreground cursor-pointer transition"
                          title="Reveal in Windows Explorer"
                        >
                          <FolderOpen size={13} />
                          <span>Reveal</span>
                        </button>
                        {onRemoveLibraryRoot && (
                          <button
                            type="button"
                            onClick={() => {
                              onRemoveLibraryRoot(root.path)
                                .then(() => showFeedback('success', `Removed "${root.label}" from library.`))
                                .catch(() => showFeedback('error', 'Failed to remove folder.'));
                            }}
                            className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-destructive/10 border border-destructive/20 hover:bg-destructive hover:text-destructive-foreground text-xs font-medium text-destructive cursor-pointer transition"
                            title="Remove folder from library (does not delete files on disk)"
                          >
                            <Trash2 size={13} />
                            <span>Remove</span>
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-col gap-4 shadow-sm">
              <div className="flex flex-col gap-2">
                <span className="text-xs font-semibold text-foreground">Default Library Start View</span>
                <span className="text-[11px] text-muted-foreground">
                  Choose which panel opens by default when visiting the Media Library.
                </span>
                <select
                  value={settings.libraryViewMode}
                  onChange={(e) => onUpdateSetting('libraryViewMode', e.target.value as LibraryViewMode)}
                  className="w-full max-w-xs px-3 py-2 rounded-xl bg-surface-elevated border border-border text-xs font-medium text-foreground cursor-pointer outline-none focus:border-primary"
                >
                  <option value="all-videos">All Videos</option>
                  <option value="explorer">Explorer (Folder Hierarchy)</option>
                  <option value="all-folders">All Folders (Flattened)</option>
                </select>
              </div>

              <div className="pt-3 border-t border-border/50 flex flex-wrap items-center justify-between gap-3">
                <div className="flex flex-col gap-0.5">
                  <span className="text-xs font-semibold text-foreground">Library Cache &amp; Cleanup</span>
                  <span className="text-[11px] text-muted-foreground">
                    Rescan folders and purge orphaned thumbnails/cache for deleted files without touching resume timestamps or playlists.
                  </span>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    disabled={isPruningLibrary}
                    onClick={async () => {
                      setIsPruningLibrary(true);
                      try {
                        const report = await desktopAPI.pruneDeletedLibraryData?.();
                        await onRefreshLibrary?.();
                        const total = report
                          ? report.prunedCache + report.prunedThumbnails + report.prunedHistory
                          : 0;
                        showFeedback(
                          'success',
                          total > 0
                            ? `Refreshed library and cleaned ${report?.prunedCache ?? 0} cache entries & ${report?.prunedThumbnails ?? 0} thumbnails.`
                            : 'Library refreshed; cache is already clean.'
                        );
                      } catch {
                        showFeedback('error', 'Failed to refresh library and clean cache.');
                      } finally {
                        setIsPruningLibrary(false);
                      }
                    }}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-primary/10 text-primary border border-primary/20 hover:bg-primary hover:text-primary-foreground text-xs font-semibold cursor-pointer transition disabled:opacity-50"
                  >
                    <RefreshCw size={13} className={isPruningLibrary ? 'animate-spin' : ''} />
                    <span>{isPruningLibrary ? 'Cleaning...' : 'Refresh Library & Clean Cache'}</span>
                  </button>

                  {onClearThumbnailCache && (
                    <button
                      type="button"
                      disabled={isClearingCache}
                      onClick={async () => {
                        setIsClearingCache(true);
                        try {
                          await onClearThumbnailCache();
                          showFeedback('success', 'Thumbnail cache cleared. Thumbnails will regenerate on demand.');
                        } catch {
                          showFeedback('error', 'Failed to clear thumbnail cache.');
                        } finally {
                          setIsClearingCache(false);
                        }
                      }}
                      className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-destructive/10 text-destructive border border-destructive/20 hover:bg-destructive hover:text-destructive-foreground text-xs font-semibold cursor-pointer transition disabled:opacity-50"
                    >
                      <Trash2 size={13} />
                      <span>{isClearingCache ? 'Clearing...' : 'Clear Thumbnail Cache'}</span>
                    </button>
                  )}
                </div>
              </div>
            </div>
          </div>
        )}

        {/* 8. About */}
        {activeSection === 'about' && (
          <div className="flex flex-col gap-5 max-w-[860px]">
            <div className="flex flex-wrap items-center justify-between gap-3 pb-3 border-b border-border">
              <div className="flex flex-col gap-1">
                <h3 className="text-xl font-bold text-foreground">About Nosved Player</h3>
                <p className="text-xs text-muted-foreground leading-relaxed">
                  Application build details, operating system environment, and machine hardware specifications.
                </p>
              </div>
              <button
                type="button"
                onClick={() => {
                  const osLine = systemHwInfo
                    ? `${systemHwInfo.osName}${systemHwInfo.osVersion ? ` ${systemHwInfo.osVersion}` : ''}${systemHwInfo.osBuild ? ` (Build ${systemHwInfo.osBuild})` : ''} [${systemHwInfo.osArch}]`
                    : 'Unknown';
                  const ramLine =
                    systemHwInfo && systemHwInfo.totalMemoryMb > 0
                      ? `${(systemHwInfo.totalMemoryMb / 1024).toFixed(1)} GB (${systemHwInfo.totalMemoryMb} MB)`
                      : 'Unknown';
                  const gpuLine =
                    systemHwInfo && systemHwInfo.gpuAdapters.length > 0
                      ? systemHwInfo.gpuAdapters.join(' | ')
                      : 'Unknown';
                  const summary = [
                    `App: ${systemHwInfo?.appName ?? 'Nosved Player Desktop'} v${systemHwInfo?.appVersion ?? '0.1.1'} (${systemHwInfo?.buildMode ?? 'Release'})`,
                    `Tauri: v${systemHwInfo?.tauriVersion ?? tauriDiagnostics?.tauriVersion ?? '2.x'}`,
                    `WebView2: ${systemHwInfo?.webviewVersion ?? 'Embedded'}`,
                    `OS: ${osLine}`,
                    `CPU: ${systemHwInfo?.cpuName ?? 'Unknown'} (${systemHwInfo?.cpuCores ?? '?'} cores)`,
                    `RAM: ${ramLine}`,
                    `GPU: ${gpuLine}`,
                    `libmpv: ${nativePoc?.apiVersion?.formatted ? `v${nativePoc.apiVersion.formatted}` : 'Active'} (vo=${settings.videoOutput}, hwdec=${settings.hardwareDecoding})`,
                    `yt-dlp: ${ytdlpInfo?.available ? `${ytdlpInfo.binary ?? 'yt-dlp'} ${ytdlpInfo.version ?? ''}` : 'Not installed'}`,
                  ].join('\n');
                  navigator.clipboard?.writeText(summary).then(() => {
                    setCopiedAboutInfo(true);
                    setTimeout(() => setCopiedAboutInfo(false), 2000);
                  }).catch(() => {});
                }}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-surface border border-border hover:bg-surface-elevated text-foreground text-xs font-semibold cursor-pointer transition"
              >
                {copiedAboutInfo ? <Check size={14} className="text-emerald-400" /> : <Copy size={14} />}
                <span>{copiedAboutInfo ? 'Copied System Info' : 'Copy System Info'}</span>
              </button>
            </div>

            {/* Hero Application Card */}
            <div className="bg-surface border border-border rounded-2xl p-6 flex flex-wrap items-center justify-between gap-4 shadow-sm">
              <div className="flex items-center gap-4 min-w-0">
                <NosvedLogo size={56} />
                <div className="flex flex-col gap-1 min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <h4 className="text-lg font-bold text-foreground tracking-tight">
                      {systemHwInfo?.appName || 'Nosved Player Desktop'}
                    </h4>
                    <span className="px-2.5 py-0.5 rounded-full text-[11px] font-bold bg-primary-container text-on-primary-container">
                      v{systemHwInfo?.appVersion || tauriDiagnostics?.appVersion || '0.1.1'}
                    </span>
                    <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold uppercase tracking-wider bg-surface-muted border border-border text-muted-foreground">
                      {systemHwInfo?.buildMode || (tauriDiagnostics?.debugBuild ? 'Debug' : 'Release')}
                    </span>
                  </div>
                  <p className="text-xs text-muted-foreground">
                    Native Windows x64 Desktop Media Player powered by Tauri 2, Rust, React, and libmpv.
                  </p>
                  <span className="font-mono text-[11px] text-muted-foreground/80 truncate">
                    {systemHwInfo?.identifier || tauriDiagnostics?.identifier || 'com.nosved.player'}
                  </span>
                </div>
              </div>
            </div>

            {/* OS & Machine Hardware Grid */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              {/* Operating System & Runtime */}
              <div className="bg-surface border border-border rounded-2xl p-5 flex flex-col gap-3 shadow-sm">
                <div className="flex items-center gap-2 text-primary font-semibold text-xs border-b border-border/50 pb-2.5">
                  <Monitor size={16} />
                  <span>Operating System &amp; Runtime</span>
                </div>
                {isLoadingHwInfo && !systemHwInfo ? (
                  <div className="flex items-center gap-2 text-xs text-muted-foreground py-3">
                    <Loader2 size={14} className="animate-spin" />
                    <span>Reading system specifications...</span>
                  </div>
                ) : (
                  <div className="flex flex-col gap-2.5 text-xs">
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-muted-foreground shrink-0">OS Name</span>
                      <span className="font-medium text-foreground text-right truncate">
                        {systemHwInfo?.osName || 'Windows'}
                      </span>
                    </div>
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-muted-foreground shrink-0">Version / Build</span>
                      <span className="font-mono text-[11px] text-foreground text-right">
                        {systemHwInfo?.osVersion ? `${systemHwInfo.osVersion} ` : ''}
                        {systemHwInfo?.osBuild ? `(Build ${systemHwInfo.osBuild})` : '—'}
                      </span>
                    </div>
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-muted-foreground shrink-0">Architecture</span>
                      <span className="font-mono text-[11px] text-foreground">
                        {systemHwInfo?.osArch || tauriDiagnostics?.arch || 'x86_64'}
                      </span>
                    </div>
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-muted-foreground shrink-0">WebView2 Runtime</span>
                      <span className="font-mono text-[11px] text-foreground">
                        {systemHwInfo?.webviewVersion || 'System WebView2'}
                      </span>
                    </div>
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-muted-foreground shrink-0">Tauri Framework</span>
                      <span className="font-mono text-[11px] text-foreground">
                        v{systemHwInfo?.tauriVersion || tauriDiagnostics?.tauriVersion || '2.x'}
                      </span>
                    </div>
                  </div>
                )}
              </div>

              {/* Processor, Memory & Graphics */}
              <div className="bg-surface border border-border rounded-2xl p-5 flex flex-col gap-3 shadow-sm">
                <div className="flex items-center gap-2 text-primary font-semibold text-xs border-b border-border/50 pb-2.5">
                  <HardDrive size={16} />
                  <span>Hardware &amp; Graphics</span>
                </div>
                {isLoadingHwInfo && !systemHwInfo ? (
                  <div className="flex items-center gap-2 text-xs text-muted-foreground py-3">
                    <Loader2 size={14} className="animate-spin" />
                    <span>Detecting hardware &amp; GPUs...</span>
                  </div>
                ) : (
                  <div className="flex flex-col gap-2.5 text-xs">
                    <div className="flex items-start justify-between gap-3">
                      <span className="text-muted-foreground shrink-0">Processor</span>
                      <span className="font-medium text-foreground text-right">
                        {systemHwInfo?.cpuName || 'Unknown'}
                      </span>
                    </div>
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-muted-foreground shrink-0">Logical Cores</span>
                      <span className="font-mono text-[11px] text-foreground">
                        {systemHwInfo?.cpuCores ?? '—'} Threads
                      </span>
                    </div>
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-muted-foreground shrink-0">System Memory</span>
                      <span className="font-mono text-[11px] text-foreground">
                        {systemHwInfo && systemHwInfo.totalMemoryMb > 0
                          ? `${(systemHwInfo.totalMemoryMb / 1024).toFixed(1)} GB (${systemHwInfo.totalMemoryMb.toLocaleString()} MB)`
                          : '—'}
                      </span>
                    </div>
                    <div className="flex flex-col gap-1.5 pt-1 border-t border-border/40">
                      <span className="text-muted-foreground">Graphics Adapter(s)</span>
                      {systemHwInfo && systemHwInfo.gpuAdapters.length > 0 ? (
                        <div className="flex flex-col gap-1">
                          {systemHwInfo.gpuAdapters.map((gpu) => (
                            <span
                              key={gpu}
                              className="font-mono text-[11px] text-foreground bg-surface-muted/70 border border-border/60 rounded-lg px-2.5 py-1.5"
                            >
                              {gpu}
                            </span>
                          ))}
                        </div>
                      ) : (
                        <span className="font-mono text-[11px] text-foreground">Direct3D Default Adapter</span>
                      )}
                    </div>
                  </div>
                )}
              </div>
            </div>

            {/* Media Engine & Components */}
            <div className="bg-surface border border-border rounded-2xl p-5 flex flex-col gap-3 shadow-sm">
              <div className="flex items-center gap-2 text-primary font-semibold text-xs border-b border-border/50 pb-2.5">
                <Cpu size={16} />
                <span>Media Engine &amp; Integrated Components</span>
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3 text-xs">
                <div className="flex flex-col gap-1 p-3 rounded-xl bg-surface-muted/50 border border-border/60">
                  <span className="text-[11px] text-muted-foreground">libmpv Core</span>
                  <span className="font-mono font-semibold text-foreground">
                    {nativePoc?.apiVersion?.formatted ? `v${nativePoc.apiVersion.formatted}` : 'libmpv-2.dll'}
                  </span>
                </div>
                <div className="flex flex-col gap-1 p-3 rounded-xl bg-surface-muted/50 border border-border/60">
                  <span className="text-[11px] text-muted-foreground">Video Renderer</span>
                  <span className="font-mono font-semibold text-foreground">
                    {settings.videoOutput} ({settings.hardwareDecoding})
                  </span>
                </div>
                <div className="flex flex-col gap-1 p-3 rounded-xl bg-surface-muted/50 border border-border/60">
                  <span className="text-[11px] text-muted-foreground">yt-dlp Extractor</span>
                  <span className="font-mono font-semibold text-foreground">
                    {ytdlpInfo?.available
                      ? `${ytdlpInfo.binary ?? 'yt-dlp'} ${ytdlpInfo.version ? `v${ytdlpInfo.version}` : ''}`
                      : 'Not installed'}
                  </span>
                </div>
                <div className="flex flex-col gap-1 p-3 rounded-xl bg-surface-muted/50 border border-border/60">
                  <span className="text-[11px] text-muted-foreground">Local Storage</span>
                  <span className="font-mono font-semibold text-foreground">SQLite (winsqlite3)</span>
                </div>
              </div>
            </div>
          </div>
        )}

      </main>
    </div>
  );
};
