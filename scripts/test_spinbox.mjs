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
const DEBUG_PORT = 9235;

const html = `<!DOCTYPE html>
<html>
<head>
<style>
  body { background: white; padding: 20px; font-family: sans-serif; }
  .box1 {
    width: 200px;
    height: 32px;
  }
  .box2 {
    width: 200px;
    height: 32px;
    background-color: #f6f8fa;
    border: 1px solid #d0d7de;
    border-radius: 6px;
    padding: 4px 8px;
    font-size: 14px;
  }
  .box2::-webkit-inner-spin-button,
  .box2::-webkit-outer-spin-button {
    opacity: 1 !important;
    -webkit-appearance: inner-spin-button !important;
    display: block !important;
  }
</style>
</head>
<body>
  <div>Box 1 (default):</div>
  <input type="number" class="box1" value="4">
  <div style="margin-top: 20px;">Box 2 (opacity 1):</div>
  <input type="number" class="box2" value="4">
</body>
</html>`;

const server = http.createServer((req, res) => {
  res.writeHead(200, { "Content-Type": "text/html" });
  res.end(html);
});

server.listen(0, "127.0.0.1", async () => {
  const PORT = server.address().port;
  const browser = spawn(BROWSER_PATH, [
    "--headless=new",
    `--remote-debugging-port=${DEBUG_PORT}`,
    "--user-data-dir=" + path.resolve("target/browser-test-spin"),
    "--disable-gpu",
    "--no-first-run",
    "--no-default-browser-check",
    "about:blank",
  ]);

  await new Promise((r) => setTimeout(r, 1500));

  try {
    const pageUrl = `http://127.0.0.1:${PORT}/`;
    const newTabRes = await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/new?${encodeURIComponent(pageUrl)}`, { method: "PUT" });
    const tabData = await newTabRes.json();
    const ws = new WebSocket(tabData.webSocketDebuggerUrl);
    await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });

    let msgId = 1;
    function send(method, params = {}) {
      return new Promise((res, rej) => {
        const id = msgId++;
        const handler = (evt) => {
          const d = JSON.parse(evt.data);
          if (d.id === id) {
            ws.removeEventListener("message", handler);
            if (d.error) rej(d.error); else res(d.result);
          }
        };
        ws.addEventListener("message", handler);
        ws.send(JSON.stringify({ id, method, params }));
      });
    }

    await new Promise((r) => setTimeout(r, 500));

    const shot = await send("Page.captureScreenshot", { format: "png" });
    fs.writeFileSync("target/test_spin.png", Buffer.from(shot.data, "base64"));
    console.log("Captured target/test_spin.png");
    ws.close();
  } catch (e) {
    console.error(e);
  } finally {
    browser.kill();
    server.close();
  }
});

