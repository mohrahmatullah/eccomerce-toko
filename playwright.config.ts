import { defineConfig, devices } from '@playwright/test';

const API_URL = process.env.E2E_API_URL ?? 'http://127.0.0.1:8080';

// Tes yang mengubah setting global (maintenance, versi minimum) atau mematikan Redis berjalan SERIAL
// setelah project `api`, agar tidak mengganggu tes paralel lain.
const GLOBAL_STATE_SPECS =
  /^(?!.*media-upload-pipeline).*(C08|C09|E05|E07|E08)\.spec\.ts$|(hardening-release|store-onboarding-kyc|discovery-radius|cart-checkout-cod|buyer-profile-reviews-privacy|admin-console)\/global\.spec\.ts$/;
// Tes halaman web (SvelteKit) memakai peramban; sisanya tes API murni.
const WEB_SPECS = /(auth-rbac-isolation\/(C04|C05|M07|N11)|store-onboarding-kyc\/web|catalog-products\/web|order-lifecycle-handover\/web|disputes-refunds\/web|fraud-reputation\/web|seller-landing-dashboard\/web|web-ui-polish\/web|buyer-profile-reviews-privacy\/web|admin-console\/web|hardening-release\/(web|browsers))\.spec\.ts$/;
const BROWSER_SPECS = /hardening-release\/browsers\.spec\.ts$/;
const WEB_PORT = process.env.E2E_WEB_PORT ?? '4173';
const WEB_URL = `http://localhost:${WEB_PORT}`;

export default defineConfig({
  testDir: './e2e/tests',
  retries: process.env.CI ? 1 : 0,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    baseURL: API_URL,
    trace: 'on-first-retry',
  },
  // Menaikkan API terhadap database baru (migrasi + seed) dan Redis bersih.
  webServer: [
    {
      command: 'node infra/stubs/meta-fcm.mjs',
      url: `http://127.0.0.1:${process.env.STUB_PORT ?? 9100}/__stub/requests`,
      timeout: 30_000,
      reuseExistingServer: false,
    },
    {
      command: 'bash e2e/support/start-api.sh',
      url: `${API_URL}/healthz`,
      timeout: 240_000,
      reuseExistingServer: false,
      stdout: 'pipe',
      stderr: 'pipe',
    },
    {
      command: 'bash e2e/support/start-web.sh',
      url: WEB_URL,
      timeout: 240_000,
      reuseExistingServer: false,
      stdout: 'pipe',
      stderr: 'pipe',
    },
  ],
  projects: [
    {
      name: 'api',
      testIgnore: [GLOBAL_STATE_SPECS, WEB_SPECS],
      fullyParallel: true,
    },
    {
      name: 'api-global',
      testMatch: GLOBAL_STATE_SPECS,
      dependencies: ['api'],
      fullyParallel: false,
      workers: 1,
    },
    {
      name: 'chromium',
      testMatch: WEB_SPECS,
      dependencies: ['api-global'], // global.spec.ts mengubah service_areas dan jam proses
      fullyParallel: true,
      use: { ...devices['Desktop Chrome'], baseURL: WEB_URL },
    },
    // NFR-06: landing dan login pada 320 px di Firefox dan WebKit. Peramban harus terpasang
    // (`npx playwright install firefox webkit`; WebKit/Firefox di Linux butuh pustaka sistem: `--with-deps`).
    {
      name: 'firefox',
      testMatch: BROWSER_SPECS,
      dependencies: ['api-global'],
      use: { ...devices['Desktop Firefox'], baseURL: WEB_URL },
    },
    {
      name: 'webkit',
      testMatch: BROWSER_SPECS,
      dependencies: ['api-global'],
      use: { ...devices['Desktop Safari'], baseURL: WEB_URL },
    },
  ],
});
