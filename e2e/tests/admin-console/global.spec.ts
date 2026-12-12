import { expect } from '@playwright/test';
import { API, expectError, makeAdmin } from '../../support/api';
import { sql, test } from '../../fixtures/admin';

// Mengubah setting global (retention_kyc_months): berjalan serial setelah project api.
const KEY = 'retention_kyc_months';
const value = () => sql(`SELECT value FROM system_settings WHERE key='${KEY}'`);

// admin-console-E05
test('E05 dua PUT dengan expected_updated_at yang sama: yang kedua 409 VERSION_CONFLICT', async ({ api }) => {
  const a = await makeAdmin(api, 'SUPER_ADMIN');
  await api.post(`${API}/auth/admin/reauth`, { headers: a.session, data: { password: a.password } });
  const original = Number(value());
  try {
    const list = await api.get(`${API}/admin/settings`, { headers: a.session });
    const item = (await list.json()).data.items.find((i: { key: string }) => i.key === KEY);
    const stamp = item.updated_at as string;
    const histBefore = Number(sql(`SELECT count(*) FROM system_settings_history WHERE key='${KEY}'`));
    const first = await api.put(`${API}/admin/settings/${KEY}`, { headers: a.session, data: { value: original + 1, expected_updated_at: stamp } });
    expect(first.status(), await first.text()).toBe(200);
    await expectError(
      await api.put(`${API}/admin/settings/${KEY}`, { headers: a.session, data: { value: original + 2, expected_updated_at: stamp } }),
      409,
      'VERSION_CONFLICT',
    );
    expect(Number(value())).toBe(original + 1);
    expect(Number(sql(`SELECT count(*) FROM system_settings_history WHERE key='${KEY}'`))).toBe(histBefore + 1);
  } finally {
    await api.put(`${API}/admin/settings/${KEY}`, { headers: a.session, data: { value: original } });
  }
});
