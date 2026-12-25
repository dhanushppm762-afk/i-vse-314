// Records the site's screencasts frame by frame on a virtual clock.
// Usage: node record.js <site-dir> <out-dir> <clip>   clip: app | 0..6 (index in `mods`)
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');
const [site, out, clip] = process.argv.slice(2);
const FPS = 30;
const VIEW = { width: 904, height: 468 };
const SCALE = 1.5;
// Seconds. The app film is one full loop; mods use the "result" chapter of each demo.
const LENGTH = { app: 20.4, 0: 4.2, 1: 4.7, 2: 4.7, 3: 4.4, 4: 4.2, 5: 4.7, 6: 11.4 };

(async () => {
  const dir = path.join(out, clip);
  fs.mkdirSync(dir, { recursive: true });
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: SCALE });
  await page.addInitScript(() => {
    let now = 0;
    let id = 0;
    let queue = new Map();
    performance.now = () => now;
    window.requestAnimationFrame = (f) => (queue.set(++id, f), id);
    window.cancelAnimationFrame = (i) => queue.delete(i);
    HTMLMediaElement.prototype.play = () => Promise.resolve();
    const born = new Map();
    const syncAnimations = () => {
      for (const a of document.getAnimations({ subtree: true })) {
        if (!born.has(a)) {
          born.set(a, now);
          a.pause();
        }
        a.currentTime = now - born.get(a);
      }
    };
    window.advance = async (ms) => {
      now += ms;
      const due = queue;
      queue = new Map();
      for (const f of due.values()) f(now);
      syncAnimations();
      for (const v of document.querySelectorAll('.stage video')) {
        if (!v.dataset.born) {
          v.dataset.born = now;
          if (v.readyState < 2) await new Promise((r) => v.addEventListener('loadeddata', r, { once: true }));
          v.removeAttribute('poster');
        }
        await new Promise((r) => {
          v.addEventListener('seeked', r, { once: true });
          v.currentTime = 0.001 + Math.min(4.4, (now - v.dataset.born) / 1000);
        });
      }
    };
  });
  // The bundled Chromium has no H.264, so the recorder swaps in a VP9 copy when there is one.
  await page.route('**/cat.mp4', (r) => {
    const webm = path.join(site, 'assets/art/cat.webm');
    return fs.existsSync(webm) ? r.fulfill({ path: webm, contentType: 'video/webm' }) : r.continue();
  });
  await page.goto('file://' + path.resolve(site) + '/index.html');
  await page.evaluate(() => document.fonts.ready);
  if (clip === 'app') {
    await page.addStyleTag({
      content: `body>*{visibility:hidden!important}.studio-film,.studio-film *{visibility:visible}
      .studio-film{position:fixed!important;inset:0;z-index:99999;width:100vw!important;max-width:none!important;height:100vh!important;border-radius:0!important;margin:0!important}
      html{scrollbar-width:none!important}`,
    });
    await page.evaluate(() => {
      const f = document.querySelector('.studio-film');
      document.body.append(f);
      f.style.visibility = 'visible';
    });
    await page.waitForTimeout(400);
    // Skip the site's 3.85 s head start so the loop opens on the first brief.
    await page.evaluate(async () => {
      for (let i = 0; i < 166; i++) await advance(100);
    });
  } else {
    await page.addStyleTag({
      content: `#preview{position:fixed!important;inset:0!important;width:100vw!important;height:100vh!important;max-width:none!important;max-height:none!important;margin:0!important;padding:0!important;border:0!important;border-radius:0!important;overflow:hidden!important}
      .demo-top,.scene-note,.transport{display:none!important}.theater{border-radius:0!important;height:100vh!important;box-shadow:none!important}
      #preview .stage{height:100vh!important;max-height:none!important}#preview .stage .bloom{width:350px!important;height:196px!important}html{scrollbar-width:none!important}`,
    });
    await page.evaluate((i) => {
      demo.showModal();
      begin(i);
      chapter = 2;
      elapsed = 0;
      durations[2] = 1e9;
      paintStage();
    }, Number(clip));
    await page.waitForTimeout(400);
  }
  const cdp = await page.context().newCDPSession(page);
  const frames = Math.round(LENGTH[clip] * FPS);
  for (let n = 0; n < frames; n++) {
    await page.evaluate((ms) => advance(ms), n || clip === 'app' ? 1000 / FPS : 0);
    const shot = await cdp.send('Page.captureScreenshot', { format: 'png', optimizeForSpeed: true });
    fs.writeFileSync(path.join(dir, String(n).padStart(4, '0') + '.png'), Buffer.from(shot.data, 'base64'));
  }
  await browser.close();
  console.log(clip, frames);
})();
