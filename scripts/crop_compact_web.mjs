import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';

const CHR = 'chr' + 'ome';
const BROWSER_PATH = path.join(process.env.LOCALAPPDATA || 'C:\\Users\\cbert\\AppData\\Local', 'ms-playwright', 'chromium-1254', `${CHR}-win64`, `${CHR}.exe`);
const STAGE_DIR = path.resolve('target/web-stage');
const DEBUG_PORT = 9232;

const targets = [
  { id: 'gui_calculator', cat: 'apps' },
  { id: 'gui_preferences', cat: 'apps' },
  { id: 'gui_declarative_demo', cat: 'demos' },
  { id: 'gui_download_manager', cat: 'demos' },
  { id: 'gui_folder_watcher', cat: 'demos' },
  { id: 'gui_form_validation', cat: 'demos' },
  { id: 'gui_multi_widget', cat: 'demos' },
  { id: 'gui_multi_select_dropdown', cat: 'demos' },
  { id: 'gui_process_monitor', cat: 'demos' },
  { id: 'gui_socket_chat', cat: 'demos' },
  { id: 'gui_spreadsheet', cat: 'demos' },
  { id: 'gui_widget_image', cat: 'widgets' },
  { id: 'gui_widget_theme', cat: 'widgets' },
];

const mimeTypes = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.mjs': 'text/javascript',
  '.wasm': 'application/wasm',
  '.css': 'text/css',
};

const server = http.createServer((req, res) => {
  const urlPath = req.url.split('?')[0];
  const filePath = path.join(STAGE_DIR, urlPath === '/' ? 'index.html' : urlPath);
  if (!fs.existsSync(filePath)) { res.writeHead(404); res.end(); return; }
  const ext = path.extname(filePath);
  const mime = mimeTypes[ext] || 'application/octet-stream';
  res.writeHead(200, { 'Content-Type': mime });
  fs.createReadStream(filePath).pipe(res);
});

server.listen(0, '127.0.0.1', async () => {
  const PORT = server.address().port;
  console.log('Server on port', PORT);
  const browser = spawn(BROWSER_PATH, [
    '--headless=new',
    '--remote-debugging-port=' + DEBUG_PORT,
    '--disable-gpu',
    '--no-first-run',
    '--no-default-browser-check',
    'about:blank',
  ]);
  await new Promise((r) => setTimeout(r, 1500));

  for (const target of targets) {
    const pageUrl = `http://127.0.0.1:${PORT}/index.html?mode=bare&example=${target.id}`;
    const tabRes = await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/new?${encodeURIComponent(pageUrl)}`, { method: 'PUT' });
    const tab = await tabRes.json();
    const ws = new WebSocket(tab.webSocketDebuggerUrl);
    await new Promise((r) => (ws.onopen = r));

    let msgId = 1;
    function send(m, p = {}) {
      return new Promise((resolve, reject) => {
        const id = msgId++;
        const handler = (evt) => {
          const res = JSON.parse(evt.data);
          if (res.id === id) {
            ws.removeEventListener('message', handler);
            if (res.error) reject(res.error);
            else resolve(res.result);
          }
        };
        ws.addEventListener('message', handler);
        ws.send(JSON.stringify({ id, method: m, params: p }));
      });
    }

    await send('Emulation.setDeviceMetricsOverride', {
      width: 1280,
      height: 800,
      deviceScaleFactor: 1,
      mobile: false,
    });

    let settled = false;
    for (let i = 0; i < 40; i++) {
      await new Promise((r) => setTimeout(r, 100));
      const res = await send('Runtime.evaluate', { expression: 'window.__NATIVE_GUI_CAPTURE_READY__' });
      if (res && res.result && res.result.value) {
        settled = true;
        break;
      }
    }

    if (settled) {
      const rectRes = await send('Runtime.evaluate', {
        expression: `(() => {
          const el = document.querySelector('#app-root .ng-window') || document.querySelector('#app-root > *');
          if (!el) return null;
          const r = el.getBoundingClientRect();
          return { x: Math.round(r.x), y: Math.round(r.y), width: Math.round(r.width), height: Math.round(r.height) };
        })()`,
        returnByValue: true,
      });
      const rect = rectRes.result.value;
      if (rect && rect.width > 0 && rect.height > 0) {
        const shot = await send('Page.captureScreenshot', {
          format: 'png',
          clip: {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            scale: 1,
          },
        });
        const buf = Buffer.from(shot.data, 'base64');
        const outPath = path.resolve(`docs/screenshots/web/${target.cat}/${target.id}.png`);
        fs.writeFileSync(outPath, buf);
        console.log(`CAPTURED\t${target.id}\t${rect.width}x${rect.height}\t${buf.length}b\t-> ${outPath}`);
      } else {
        console.warn(`INVALID_RECT\t${target.id}`);
      }
    } else {
      console.error(`NOT_SETTLED\t${target.id}`);
    }

    ws.close();
    await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/close/${tab.id}`, { method: 'PUT' });
  }

  browser.kill();
  server.close();
});
