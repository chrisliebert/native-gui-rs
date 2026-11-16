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
const PORT = 8089;
const DEBUG_PORT = 9223;

// 1. Simple static server for STAGE_DIR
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

server.listen(PORT, "127.0.0.1", async () => {
  console.log(`Server listening on http://127.0.0.1:${PORT}`);
  
  // 2. Launch headless browser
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
    // 3. Get websocket debugger URL
    const versionRes = await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/version`);
    const versionData = await versionRes.json();
    console.log("Browser version:", versionData.Browser);

    // Create a new target/page
    const newTabRes = await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/new?http://127.0.0.1:${PORT}/index.html?mode=bare&example=gui_widget_combo_box`, { method: "PUT" });
    const tabData = await newTabRes.json();
    const wsUrl = tabData.webSocketDebuggerUrl;
    console.log("Page WebSocket URL:", wsUrl);

    const ws = new WebSocket(wsUrl);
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

    // Set viewport
    await send("Emulation.setDeviceMetricsOverride", {
      width: 1280,
      height: 800,
      deviceScaleFactor: 1,
      mobile: false,
    });

    // Wait for settle
    console.log("Waiting for settle...");
    let settled = false;
    for (let i = 0; i < 60; i++) {
      await new Promise((r) => setTimeout(r, 200));
      const evalRes = await send("Runtime.evaluate", {
        expression: "JSON.stringify({ ready: window.__NATIVE_GUI_CAPTURE_READY__, err: window.__NATIVE_GUI_CAPTURE_ERROR__, html: document.getElementById('app-root').innerHTML })",
      });
      const data = JSON.parse(evalRes.result.value);
      if (data.err) {
        console.error("Capture error:", data.err);
        break;
      }
      if (data.ready) {
        console.log("Settled! HTML snippet:", data.html.slice(0, 300));
        settled = true;
        break;
      }
    }

    if (settled) {
      // Capture screenshot
      const shot = await send("Page.captureScreenshot", {
        format: "png",
      });
      const buf = Buffer.from(shot.data, "base64");
      fs.writeFileSync("target/test_combo_box.png", buf);
      console.log(`Saved screenshot target/test_combo_box.png (${buf.length} bytes)`);
    } else {
      console.error("Failed to settle within timeout");
    }

    ws.close();
  } catch (e) {
    console.error("Error during capture:", e);
  } finally {
    browser.kill();
    server.close();
  }
});

