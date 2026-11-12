import { defineConfig } from 'vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import electron from 'vite-plugin-electron/simple';

const host = process.env.TAURI_DEV_HOST;

// https://vitejs.dev/config/
export default defineConfig(({ mode }) => {
  const isTauri =
    mode === 'tauri' ||
    Boolean(process.env.TAURI_ENV_PLATFORM) ||
    process.env.NOSVED_RUNTIME === 'tauri';

  return {
    plugins: [
      tailwindcss(),
      react(),
      ...(!isTauri
        ? [
            electron({
              main: {
                entry: 'electron/main.ts',
              },
              preload: {
                input: 'electron/preload.ts',
              },
            }),
          ]
        : []),
    ],
    clearScreen: false,
    envPrefix: ['VITE_', 'TAURI_ENV_'],
    server: isTauri
      ? {
          port: 1420,
          strictPort: true,
          host: host || false,
          hmr: host
            ? {
                protocol: 'ws',
                host,
                port: 1421,
              }
            : undefined,
          watch: {
            ignored: ['**/src-tauri/**'],
          },
        }
      : undefined,
    build: {
      emptyOutDir: true,
    },
  };
});
