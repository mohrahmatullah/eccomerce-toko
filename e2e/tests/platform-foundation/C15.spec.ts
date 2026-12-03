import { test, expect } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { ROOT } from '../../support/api';

// platform-foundation-C15: stack lokal dari nol -> /readyz 200 (API sudah naik lewat webServer: DB baru,
// migrasi, seed) dan bucket S3 privat tersedia (ada, dapat ditulis dengan kredensial, tertutup untuk anonim).
const COMPOSE = ['compose', '-f', 'infra/docker-compose.yml'];
const AWS = ['run', '--rm', '--no-deps', '--entrypoint', 'sh', 's3-init', '-c'];
const S3 = 'aws --endpoint-url http://s3:9000';

function sh(cmd: string): string {
  return execFileSync('docker', [...COMPOSE, ...AWS, cmd], { cwd: ROOT, encoding: 'utf8' });
}

test('C15 /readyz 200 setelah migrasi + seed', async ({ request }) => {
  const res = await request.get('/readyz');
  expect(res.status()).toBe(200);
  const cfg = await (await request.get('/api/v1/public/config')).json();
  expect(cfg.data.buyer_radius_options_m).toEqual([1000, 3000, 5000, 10000]); // seed ada
});

test('C15 layanan compose sehat', () => {
  const out = execFileSync('docker', [...COMPOSE, 'ps', '--format', '{{.Service}} {{.State}} {{.Health}}'], {
    cwd: ROOT,
    encoding: 'utf8',
  });
  for (const svc of ['postgres', 'redis', 's3']) expect(out).toMatch(new RegExp(`^${svc} running`, 'm'));
  expect(out).toMatch(/^postgres running healthy/m);
  expect(out).toMatch(/^redis running healthy/m);
});

test('C15 bucket S3 ada dan privat', async ({ request }) => {
  sh(`${S3} s3api head-bucket --bucket daridanke-media`); // gagal bila bucket tidak ada
  sh(`echo probe | ${S3} s3 cp - s3://daridanke-media/c15-probe.txt`);
  try {
    const anon = await request.get('http://localhost:9000/daridanke-media/c15-probe.txt');
    expect(anon.status(), 'objek tidak boleh terbaca anonim').toBe(403);
  } finally {
    sh(`${S3} s3 rm s3://daridanke-media/c15-probe.txt`);
  }
});
