// Strictly-typed desktop application domain definitions
// Re-exported from the unified desktop types layer
import type { DesktopAPI } from '../services/desktop-types';

export * from '../services/desktop-types';

export type NosvedAPI = DesktopAPI;

declare global {
  interface Window {
    nosvedAPI?: DesktopAPI;
  }
}
