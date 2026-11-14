import { invoke } from '@tauri-apps/api/core';

export interface TauriPingResponse {
  status: string;
  timestamp: number;
  runtime: string;
}

export interface TauriAppInfoResponse {
  name: string;
  version: string;
  isPackaged: boolean;
  platform: string;
  arch: string;
  runtime: string;
}

export interface TauriRuntimeDiagnostics {
  runtime: string;
  tauriVersion: string;
  appName: string;
  appVersion: string;
  identifier: string;
  platform: string;
  arch: string;
  debugBuild: boolean;
  nativeDllLoaded: boolean;
}

export function isTauriRuntime(): boolean {
  return (
    typeof window !== 'undefined' &&
    Boolean((window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__)
  );
}

export async function pingRustBackend(): Promise<TauriPingResponse | null> {
  if (!isTauriRuntime()) return null;
  return invoke<TauriPingResponse>('app_ping');
}

export async function getTauriAppInfo(): Promise<TauriAppInfoResponse | null> {
  if (!isTauriRuntime()) return null;
  return invoke<TauriAppInfoResponse>('app_get_info');
}

export async function getTauriRuntimeDiagnostics(): Promise<TauriRuntimeDiagnostics | null> {
  if (!isTauriRuntime()) return null;
  return invoke<TauriRuntimeDiagnostics>('app_runtime_diagnostics');
}

export interface TauriSecurityStateResponse {
  contextIsolated: boolean;
  nodeIntegrationDisabled: boolean;
  sandboxEnabled: boolean;
}

export async function getTauriSecurityState(): Promise<TauriSecurityStateResponse | null> {
  if (!isTauriRuntime()) return null;
  return invoke<TauriSecurityStateResponse>('app_get_security_state');
}

