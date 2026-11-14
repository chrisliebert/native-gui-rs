import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";

function findChrome() {
  if (process.env.CHROME_BIN && fs.existsSync(process.env.CHROME_BIN)) return process.env.CHROME_BIN;
  if (process.env.CHROME_PATH && fs.existsSync(process.env.CHROME_PATH)) return process.env.CHROME_PATH;

  const candidates = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    `${process.env.HOME}/Library/Caches/ms-playwright/chromium-1255/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
    `${process.env.HOME}/Library/Caches/ms-playwright/chromium-1255/chrome-mac-x64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
    `${process.env.HOME}/Library/Caches/ms-playwright/chromium-headless-shell-1255/chrome-mac-arm64/headless_shell`,
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
    `${process.env.LOCALAPPDATA}\\ms-playwright\\chromium-1254\\chrome-win64\\chrome.exe`,
    `${process.env.LOCALAPPDATA}\\ms-playwright\\chromium-1255\\chrome-win64\\chrome.exe`,
    "C:\\Users\\cbert\\AppData\\Local\\ms-playwright\\chromium-1254\\chrome-win64\\chrome.exe",
  ];

  for (const c of candidates) {
    if (c && fs.existsSync(c)) return c;
  }
  return "google-chrome";
}
const CHROME_PATH = findChrome();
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
  
  // 2. Launch headless Chrome
  const chrome = spawn(CHROME_PATH, [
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
    chrome.kill();
    server.close();
  }
});

