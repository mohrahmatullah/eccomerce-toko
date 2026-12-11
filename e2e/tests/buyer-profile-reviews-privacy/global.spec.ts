import { test, expect } from '../../support/auth';
import { API, setSetting, sql } from '../../support/api';

// Mengubah setting global (versi minimum, versi persetujuan): berjalan serial setelah project api.
const code = async (r: { json(): Promise<any> }) => (await r.json()).error?.code as string;

// buyer-profile-reviews-privacy-N07
test('N07 persetujuan kedaluwarsa menolak data, lalu normal setelah disetujui', async ({ request, buyer }) => {
  try {
    setSetting('privacy_version', '2');
    const r = await request.get(`${API}/buyer/orders`, { headers: buyer.auth });
    expect(r.status()).toBe(403);
    const e = (await r.json()).error;
    expect(e.code).toBe('CONSENT_REQUIRED');
    expect(e.message).toBe('Setujui syarat dan kebijakan privasi terbaru.');
    expect(JSON.stringify(await r.json())).not.toContain('"data"');
    const need = await request.get(`${API}/me/consents`, { headers: buyer.auth });
    expect((await need.json()).data.required).toBe(true);
    const ok = await request.post(`${API}/me/consents`, { headers: buyer.auth, data: { kind: 'PRIVACY', version: '2' } });
    expect(ok.status(), await ok.text()).toBeLessThan(300);
    expect((await request.get(`${API}/buyer/orders`, { headers: buyer.auth })).status()).toBe(200);
    expect(Number(sql(`SELECT count(*) FROM consent_log WHERE user_id='${buyer.user.id}' AND kind='PRIVACY' AND version='2'`))).toBe(1);
  } finally {
    setSetting('privacy_version', '1');
  }
});

// buyer-profile-reviews-privacy-E04, M04
test('E04/M04 versi sama diizinkan; versi lama (header) ditolak 426 di endpoint mana pun', async ({ request, buyer }) => {
  const h = (v: string) => ({ ...buyer.auth, 'X-App-Version': v });
  try {
    setSetting('min_app_version.buyer', '1.2.0');
    expect((await request.get(`${API}/buyer/profile`, { headers: h('1.2.0') })).status()).toBe(200);
    expect((await request.get(`${API}/buyer/profile`, { headers: h('1.10.0') })).status()).toBe(200);
    for (const [m, p] of [['get', '/buyer/profile'], ['get', '/buyer/orders'], ['put', '/buyer/profile']] as const) {
      const r = await request[m](`${API}${p}`, { headers: h('1.1.9'), ...(m === 'put' ? { data: { full_name: 'Palsu Nama' } } : {}) });
      expect(r.status(), p).toBe(426);
      expect(await code(r)).toBe('APP_UPGRADE_REQUIRED');
    }
    const g = await request.get(`${API}/buyer/profile`, { headers: h('1.2.0') });
    expect((await g.json()).data.full_name).toBe('Pembeli Uji');
  } finally {
    setSetting('min_app_version.buyer', '1.0.0');
  }
});
