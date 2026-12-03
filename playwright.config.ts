import { defineConfig, devices } from '@playwright/test';

const API_URL = process.env.E2E_API_URL ?? 'http://127.0.0.1:8080';

// Tes yang mengubah setting global (maintenance, versi minimum) atau mematikan Redis berjalan SERIAL
// setelah project `api`, agar tidak mengganggu tes paralel lain.
const GLOBAL_STATE_SPECS = /(C09|E05|E07)\.spec\.ts$/;

export default defineConfig({
  testDir: './e2e/tests',
  retries: process.env.CI ? 1 : 0,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    baseURL: API_URL,
    trace: 'on-first-retry',
  },
  // Menaikkan API terhadap database baru (migrasi + seed) dan Redis bersih.
  webServer: {
    command: 'bash e2e/support/start-api.sh',
    url: `${API_URL}/healthz`,
    timeout: 240_000,
    reuseExistingServer: false,
    stdout: 'pipe',
    stderr: 'pipe',
  },
  projects: [
    {
      name: 'api',
      testIgnore: GLOBAL_STATE_SPECS,
      fullyParallel: true,
    },
    {
      name: 'api-global',
      testMatch: GLOBAL_STATE_SPECS,
      dependencies: ['api'],
      fullyParallel: false,
      workers: 1,
    },
    // Project web (SvelteKit) ditambahkan oleh change web; butuh `web/` dan peramban.
    ...(process.env.E2E_WEB ? [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }] : []),
  ],
});
