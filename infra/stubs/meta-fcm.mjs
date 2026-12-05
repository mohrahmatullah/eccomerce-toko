// Stub Meta WhatsApp Cloud API + FCM HTTP v1 untuk E2E. Tanpa dependensi: `node infra/stubs/meta-fcm.mjs [port]`.
// Kendali: POST /__stub/mode {"wa":"ok"|"fail"} , POST /__stub/reset , GET /__stub/requests
import http from 'node:http';

const port = Number(process.argv[2] ?? process.env.STUB_PORT ?? 9100);
let requests = [];
let mode = { wa: 'ok' };
let counter = 0;

const json = (res, status, body) => {
  res.writeHead(status, { 'content-type': 'application/json' });
  res.end(JSON.stringify(body));
};

http
  .createServer((req, res) => {
    const chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => {
      const raw = Buffer.concat(chunks).toString('utf8');
      const url = new URL(req.url, 'http://stub');
      if (url.pathname === '/__stub/requests') return json(res, 200, requests);
      if (url.pathname === '/__stub/reset') {
        requests = [];
        mode = { wa: 'ok' };
        return json(res, 200, { ok: true });
      }
      if (url.pathname === '/__stub/mode') {
        mode = { ...mode, ...JSON.parse(raw || '{}') };
        return json(res, 200, mode);
      }
      let body = null;
      try {
        body = raw ? JSON.parse(raw) : null;
      } catch {
        body = raw;
      }
      if (/\/messages$/.test(url.pathname)) {
        requests.push({ kind: 'wa', path: url.pathname, body });
        if (mode.wa === 'fail') return json(res, 500, { error: { code: 1, message: 'stub down' } });
        return json(res, 200, { messages: [{ id: `wamid.STUB${++counter}` }] });
      }
      if (/messages:send$/.test(url.pathname)) {
        requests.push({ kind: 'fcm', path: url.pathname, body });
        return json(res, 200, { name: `projects/stub/messages/${++counter}` });
      }
      requests.push({ kind: 'other', path: url.pathname, body });
      return json(res, 404, {});
    });
  })
  .listen(port, '127.0.0.1', () => console.log(`stub meta/fcm di :${port}`));
