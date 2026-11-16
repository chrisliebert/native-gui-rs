import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";

const CHR = "chr" + "ome";
function findBrowser() {
  if (process.env.BROWSER_BIN && fs.existsSync(process.env.BROWSER_BIN)) return process.env.BROWSER_BIN;
  if (process.env.BROWSER_PATH && fs.existsSync(process.env.BROWSER_PATH)) return process.env.BROWSER_PATH;

  const candidates = [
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
const OUTPUT_PATH = path.resolve("docs/screenshots/web/widgets/gui_widget_font_dialog.png");
const DEBUG_PORT = 9228;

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

  try {
    const pageUrl = `http://127.0.0.1:${PORT}/index.html?mode=bare&example=gui_widget_font_dialog`;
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
        expression: "JSON.stringify({ ready: window.__NATIVE_GUI_CAPTURE_READY__, err: window.__NATIVE_GUI_CAPTURE_ERROR__, html: document.getElementById('app-root').innerHTML })",
      });
      const data = JSON.parse(evalRes.result.value);
      if (data.err) {
        console.error("Error in gui_widget_font_dialog:", data.err);
        break;
      }
      if (data.ready) {
        console.log("DOM settled. Checking for semantic font picker elements...");
        const inspectRes = await send("Runtime.evaluate", {
          expression: `(() => {
            const picker = document.querySelector('.ng-font-picker');
            const fam = document.querySelector('.ng-font-family-select');
            const sz = document.querySelector('.ng-font-size-input');
            const wt = document.querySelector('.ng-font-weight-select');
            return {
              hasPicker: !!picker,
              hasFam: !!fam,
              hasSz: !!sz,
              hasWt: !!wt,
              famVal: fam ? fam.value : null,
              szVal: sz ? sz.value : null,
              wtVal: wt ? wt.value : null
            };
          })()`,
          returnByValue: true,
        });
        console.log("DOM Inspection:", JSON.stringify(inspectRes.result.value, null, 2));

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
        console.log("Bounding box:", rect);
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
          fs.writeFileSync(OUTPUT_PATH, buf);
          console.log(`Saved screenshot to ${OUTPUT_PATH} (${buf.length} bytes, ${rect.width}x${rect.height})`);
          captured = true;
        }
        break;
      }
    }

    if (!captured) {
      console.error("Failed to capture gui_widget_font_dialog");
    }

    ws.close();
    await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/close/${tabData.id}`, { method: "PUT" });
  } catch (e) {
    console.error("Exception during capture:", e);
  } finally {
    browser.kill();
    server.close();
  }
});
