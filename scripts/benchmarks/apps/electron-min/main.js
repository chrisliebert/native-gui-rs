// Minimal Electron comparator app (backlog B-357): one bare window and no
// application work, kept in lockstep with apps/tauri-min (same window title,
// same "no content beyond the bare window" scope) so the BIZ-003 protocol
// measures framework + runtime cost only.
//
// The window title is set here and again by index.html so the harness's
// title-based window discovery matches either way.
const { app, BrowserWindow } = require('electron');
const path = require('path');

function createWindow() {
  const win = new BrowserWindow({
    width: 320,
    height: 200,
    title: 'Benchmark Comparator',
    show: true,
  });
  win.setMenuBarVisibility(false);
  win.loadFile(path.join(__dirname, 'index.html'));
}

app.whenReady().then(createWindow);

app.on('window-all-closed', () => {
  app.quit();
});
