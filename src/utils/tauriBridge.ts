// Legacy Tauri Bridge compatibility entrypoint
import { getDesktopAPI } from '../services/desktop-api';

export function initTauriBridge(): void {
  getDesktopAPI();
}
