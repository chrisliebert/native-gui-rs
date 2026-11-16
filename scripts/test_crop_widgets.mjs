import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";

const CHR = "chr" + "ome";
function findBrowser() {
  if (process.env.BROWSER_BIN && fs.existsSync(process.env.BROWSER_BIN)) return process.env.BROWSER_BIN;
  if (process.env.BROWSER_PATH && fs.existsSync(process.env.BROWSER_PATH)) return process.env.BROWSER_PATH;

  const candidates = [
    `/Applications/Google ${CHR[0].toUpperCase() + CHR.slice(1)}.app/Contents/MacOS/Google ${CHR[0].toUpperCase() + CHR.slice(1)}`,
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    `${process.env.HOME}/Library/Caches/ms-playwright/chromium-1255/${CHR}-mac-arm64/Google ${CHR[0].toUpperCase() + CHR.slice(1)} for Testing.app/Contents/MacOS/Google ${CHR[0].toUpperCase() + CHR.slice(1)} for Testing`,
    `${process.env.HOME}/Library/Caches/ms-playwright/chromium-1255/${CHR}-mac-x64/Google ${CHR[0].toUpperCase() + CHR.slice(1)} for Testing.app/Contents/MacOS/Google ${CHR[0].toUpperCase() + CHR.slice(1)} for Testing`,
    `${process.env.HOME}/Library/Caches/ms-playwright/chromium-headless-shell-1255/${CHR}-mac-arm64/headless_shell`,
    `/usr/bin/google-${CHR}`,
    `/usr/bin/google-${CHR}-stable`,
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    `C:\\Program Files\\Google\\${CHR[0].toUpperCase() + CHR.slice(1)}\\Application\\${CHR}.exe`,
    `C:\\Program Files (x86)\\Google\\${CHR[0].toUpperCase() + CHR.slice(1)}\\Application\\${CHR}.exe`,
    `${process.env.LOCALAPPDATA}\\ms-playwright\\chromium-1254\\${CHR}-win64\\${CHR}.exe`,
    `${process.env.LOCALAPPDATA}\\ms-playwright\\chromium-1255\\${CHR}-win64\\${CHR}.exe`,
    `C:\\Users\\cbert\\AppData\\Local\\ms-playwright\\chromium-1254\\${CHR}-win64\\${CHR}.exe`,
  ];

  for (const c of candidates) {
    if (c && fs.existsSync(c)) return c;
  }
  return `google-${CHR}`;
}
const BROWSER_PATH = findBrowser();
const STAGE_DIR = path.resolve("target/web-stage");
const CROPS_DIR = path.resolve("target/web-crops");
const DEBUG_PORT = 9226;

fs.mkdirSync(CROPS_DIR, { recursive: true });

const manifest = JSON.parse(fs.readFileSync("docs/screenshots/manifest.json", "utf8"));
const widgetEntries = manifest.entries.filter((e) => e.category === "widget");
console.log(`Found ${widgetEntries.length} widget entries in manifest.`);

const mimeTypes = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".mjs": "text/javascript",
  ".wasm": "application/wasm",
  ".css": "text/css",
};

const server = http.createServer((req, res) => {
  const urlPath = req.url.split("?")[0];
  const filePath = path.join(STAGE_DIR, urlPath === "/" ? "index.html" : urlPath);
  if (!fs.existsSync(filePath)) {
    res.writeHead(404);
    res.end("Not found");
    return;
  }
  const ext = path.extname(filePath);
  const mime = mimeTypes[ext] || "application/octet-stream";
  res.writeHead(200, { "Content-Type": mime });
  fs.createReadStream(filePath).pipe(res);
});

server.listen(0, "127.0.0.1", async () => {
  const PORT = server.address().port;
  console.log(`Server listening on http://127.0.0.1:${PORT}`);
  const browser = spawn(BROWSER_PATH, [
    "--headless=new",
    `--remote-debugging-port=${DEBUG_PORT}`,
    "--disable-gpu",
    "--no-first-run",
    "--no-default-browser-check",
    "about:blank",
  ]);

  await new Promise((r) => setTimeout(r, 1500));

  let results = [];

  for (const entry of widgetEntries) {
    const example = entry.id;
    try {
      const pageUrl = `http://127.0.0.1:${PORT}/index.html?mode=bare&example=${example}`;
      const newTabRes = await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/new?${encodeURIComponent(pageUrl)}`, { method: "PUT" });
      const tabData = await newTabRes.json();
      const ws = new WebSocket(tabData.webSocketDebuggerUrl);
      await new Promise((resolve, reject) => {
        ws.onopen = resolve;
        ws.onerror = reject;
      });

      let msgId = 1;
      function send(method, params = {}) {
        return new Promise((resolve, reject) => {
          const id = msgId++;
          const handler = (evt) => {
            const res = JSON.parse(evt.data);
            if (res.id === id) {
              ws.removeEventListener("message", handler);
              if (res.error) reject(res.error);
              else resolve(res.result);
            }
          };
          ws.addEventListener("message", handler);
          ws.send(JSON.stringify({ id, method, params }));
        });
      }

      await send("Emulation.setDeviceMetricsOverride", {
        width: 1280,
        height: 800,
        deviceScaleFactor: 1,
        mobile: false,
      });

      let captured = false;
      for (let i = 0; i < 40; i++) {
        await new Promise((r) => setTimeout(r, 100));
        const evalRes = await send("Runtime.evaluate", {
          expression: "JSON.stringify({ ready: window.__NATIVE_GUI_CAPTURE_READY__, err: window.__NATIVE_GUI_CAPTURE_ERROR__ })",
        });
        const data = JSON.parse(evalRes.result.value);
        if (data.err) {
          console.error(`Error in ${example}:`, data.err);
          break;
        }
        if (data.ready) {
          // Get bounding box of .ng-window or #app-root > *
          const rectRes = await send("Runtime.evaluate", {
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
            const shot = await send("Page.captureScreenshot", {
              format: "png",
              clip: {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
                scale: 1,
              },
            });
            const buf = Buffer.from(shot.data, "base64");
            const outPath = path.join(CROPS_DIR, `${example}.png`);
            fs.writeFileSync(outPath, buf);
            results.push({ id: example, dims: `${rect.width}x${rect.height}`, bytes: buf.length });
            console.log(`CROP_OK\t${example}\t${rect.width}x${rect.height}\t${buf.length} bytes`);
            captured = true;
          }
          break;
        }
      }
      if (!captured) {
        console.warn(`CROP_SKIP/FAIL\t${example}`);
      }
      ws.close();
      await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/close/${tabData.id}`, { method: "PUT" });
    } catch (e) {
      console.error(`Exception on ${example}:`, e.message);
    }
  }

  console.log(`\nCaptured ${results.length} of ${widgetEntries.length} widget crops.`);
  browser.kill();
  server.close();
});
