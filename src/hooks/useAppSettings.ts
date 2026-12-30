import { useState, useEffect, useCallback } from 'react';
import {
  AppSettings,
  DEFAULT_SETTINGS,
  parseSettingsFromRaw,
  serializeSettingsToRaw,
  applyThemeToDom,
} from '../types/settings';
import {
  isTauriRuntime,
  getTauriRuntimeDiagnostics,
  pingRustBackend,
  TauriPingResponse,
  TauriRuntimeDiagnostics,
} from '../utils/tauriDiagnostics';
import type { AppInfo, SecurityState } from '../services/desktop-types';
import { desktopAPI } from '../services/desktop-api';

export type { AppInfo, SecurityState };

export function useAppSettings() {
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [securityState, setSecurityState] = useState<SecurityState | null>(null);
  const [nativePoc, setNativePoc] = useState<{
    success: boolean;
    stage: string;
    apiVersion?: { formatted: string };
  } | null>(null);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [settingsLoaded, setSettingsLoaded] = useState(false);
  const [systemAccentColor, setSystemAccentColor] = useState<string | null>(null);
  const [tauriDiagnostics, setTauriDiagnostics] = useState<TauriRuntimeDiagnostics | null>(null);
  const [tauriPing, setTauriPing] = useState<TauriPingResponse | null>(null);

  const handleTauriPingTest = useCallback(async (): Promise<TauriPingResponse | null> => {
    if (!isTauriRuntime()) return null;
    try {
      const res = await pingRustBackend();
      setTauriPing(res);
      return res;
    } catch (err) {
      console.error('[useAppSettings] Tauri ping failed:', err);
      return null;
    }
  }, []);

  const syncNativeTitleBar = useCallback((nextThemeMode: AppSettings['themeMode'], nextAmoled: boolean) => {
    let captionColor: string | undefined;
    let textColor: string | undefined;
    if (typeof window !== 'undefined' && typeof document !== 'undefined') {
      const styles = getComputedStyle(document.documentElement);
      const surface = styles.getPropertyValue('--md-sys-color-surface').trim();
      const onSurface = styles.getPropertyValue('--md-sys-color-on-surface').trim();
      if (surface.startsWith('#')) captionColor = surface;
      if (onSurface.startsWith('#')) textColor = onSurface;
    }
    desktopAPI.setTitleBarTheme(nextThemeMode, nextAmoled, captionColor, textColor).catch(console.error);
  }, []);

  useEffect(() => {
    if (isTauriRuntime()) {
      getTauriRuntimeDiagnostics()
        .then((diag) => {
          if (diag) setTauriDiagnostics(diag);
        })
        .catch(console.error);
      pingRustBackend()
        .then((ping) => {
          if (ping) setTauriPing(ping);
        })
        .catch(console.error);
    }

    desktopAPI.getAppInfo().then(setAppInfo).catch(console.error);
    desktopAPI.getSecurityState().then(setSecurityState).catch(console.error);

    const loadSettingsAndAccent = async () => {
      let accent: string | null = null;
      try {
        accent = await desktopAPI.getSystemAccentColor();
        setSystemAccentColor(accent);
      } catch (err) {
        console.warn('[useAppSettings] Failed to fetch system accent color:', err);
      }

      try {
        const raw = await desktopAPI.getSettings();
        const parsed = parseSettingsFromRaw(raw);
        setSettings(parsed);
        applyThemeToDom(
          parsed.themeMode,
          parsed.accentPalette,
          parsed.highContrast,
          parsed.compactUi,
          parsed.dynamicColor,
          accent,
          parsed.isAmoledTheme
        );
        syncNativeTitleBar(parsed.themeMode, parsed.isAmoledTheme);
      } catch (err) {
        console.error('[useAppSettings] Failed to fetch settings:', err);
      } finally {
        setSettingsLoaded(true);
      }
    };

    loadSettingsAndAccent();
  }, [syncNativeTitleBar]);

  // Dynamic OS color-scheme listener for System mode
  useEffect(() => {
    if (settings.themeMode !== 'system') return;
    if (typeof window === 'undefined' || !window.matchMedia) return;

    const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
    const handleSystemThemeChange = () => {
      applyThemeToDom(
        'system',
        settings.accentPalette,
        settings.highContrast,
        settings.compactUi,
        settings.dynamicColor,
        systemAccentColor,
        settings.isAmoledTheme
      );
      syncNativeTitleBar('system', settings.isAmoledTheme);
    };

    if (mediaQuery.addEventListener) {
      mediaQuery.addEventListener('change', handleSystemThemeChange);
      return () => mediaQuery.removeEventListener('change', handleSystemThemeChange);
    } else if (mediaQuery.addListener) {
      mediaQuery.addListener(handleSystemThemeChange);
      return () => mediaQuery.removeListener(handleSystemThemeChange);
    }
  }, [
    settings.themeMode,
    settings.accentPalette,
    settings.highContrast,
    settings.compactUi,
    settings.dynamicColor,
    settings.isAmoledTheme,
    systemAccentColor,
    syncNativeTitleBar,
  ]);

  const handleUpdateSetting = useCallback(
    async <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => {
      setSettings((prev) => {
        const next = { ...prev, [key]: value };
        applyThemeToDom(
          next.themeMode,
          next.accentPalette,
          next.highContrast,
          next.compactUi,
          next.dynamicColor,
          systemAccentColor,
          next.isAmoledTheme
        );
        if (
          key === 'themeMode' ||
          key === 'isAmoledTheme' ||
          key === 'accentPalette' ||
          key === 'highContrast' ||
          key === 'dynamicColor'
        ) {
          syncNativeTitleBar(next.themeMode, next.isAmoledTheme);
        }
        return next;
      });
      const serialized =
        typeof value === 'object' && value !== null ? JSON.stringify(value) : String(value);
      await desktopAPI.setSetting(String(key), serialized).catch(console.error);
    },
    [systemAccentColor, syncNativeTitleBar]
  );

  const handleUpdateSettingsBatch = useCallback(
    async (patch: Partial<AppSettings>) => {
      setSettings((prev) => ({ ...prev, ...patch }));
      for (const [k, v] of Object.entries(patch)) {
        const serialized = typeof v === 'object' && v !== null ? JSON.stringify(v) : String(v);
        await desktopAPI.setSetting(k, serialized).catch(console.error);
      }
    },
    []
  );

  const handleResetSettings = useCallback(async () => {
    setSettings(DEFAULT_SETTINGS);
    applyThemeToDom(
      DEFAULT_SETTINGS.themeMode,
      DEFAULT_SETTINGS.accentPalette,
      DEFAULT_SETTINGS.highContrast,
      DEFAULT_SETTINGS.compactUi,
      DEFAULT_SETTINGS.dynamicColor,
      systemAccentColor,
      DEFAULT_SETTINGS.isAmoledTheme
    );
    syncNativeTitleBar(DEFAULT_SETTINGS.themeMode, DEFAULT_SETTINGS.isAmoledTheme);
    await desktopAPI.resetSettings().catch(console.error);
  }, [systemAccentColor, syncNativeTitleBar]);

  const handleClearThumbnailCache = useCallback(async () => {
    const res = await desktopAPI.clearThumbnailCache();
    desktopAPI.refreshAllThumbnails(true).catch(console.error);
    return res;
  }, []);

  const handleExportSettings = useCallback(async () => {
    const payload = JSON.stringify(
      {
        app: 'Nosved Player Desktop',
        version: appInfo?.version || '0.1.1',
        exportedAt: new Date().toISOString(),
        settings,
      },
      null,
      2
    );
    const res = await desktopAPI.exportSettingsFile(payload);
    if (res.error) throw new Error(res.error);
  }, [appInfo?.version, settings]);

  const handleImportSettings = useCallback(async () => {
    const res = await desktopAPI.importSettingsFile();
    if (res.canceled) return;
    if (res.error || !res.data) throw new Error(res.error || 'Failed to read settings file');
    const parsedJson = JSON.parse(res.data);
    const raw = (parsedJson.settings as Record<string, string>) || (parsedJson as Record<string, string>);
    const newSettings = parseSettingsFromRaw(raw);
    setSettings(newSettings);
    applyThemeToDom(
      newSettings.themeMode,
      newSettings.accentPalette,
      newSettings.highContrast,
      newSettings.compactUi,
      newSettings.dynamicColor,
      systemAccentColor,
      newSettings.isAmoledTheme
    );
    syncNativeTitleBar(newSettings.themeMode, newSettings.isAmoledTheme);
    await desktopAPI.setAllSettings(serializeSettingsToRaw(newSettings));
  }, [systemAccentColor, syncNativeTitleBar]);

  const isIsolated =
    securityState?.contextIsolated === true &&
    securityState?.nodeIntegrationDisabled === true &&
    typeof (window as unknown as { process?: unknown }).process === 'undefined' &&
    typeof (window as unknown as { require?: unknown }).require === 'undefined' &&
    typeof (window as unknown as { Buffer?: unknown }).Buffer === 'undefined';

  return {
    appInfo,
    securityState,
    nativePoc,
    setNativePoc,
    settings,
    setSettings,
    settingsLoaded,
    systemAccentColor,
    isIsolated,
    tauriDiagnostics,
    tauriPing,
    handleTauriPingTest,
    handleUpdateSetting,
    handleUpdateSettingsBatch,
    handleResetSettings,
    handleClearThumbnailCache,
    handleExportSettings,
    handleImportSettings,
  };
}
