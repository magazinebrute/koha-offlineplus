// Draws the app icons in public/icons from the brand mark. Run from webapp/ui with Playwright available:
//   node scripts/make-icons.cjs ../../brand/offlineplus-mark.svg public/icons
const { chromium } = require('playwright');
const fs = require('fs');
const svg = fs.readFileSync(process.argv[2], 'utf8').replace(/<svg [^>]*>/, (m) => m.replace(/viewBox="[^"]*"/, `viewBox="9 28 102 88"`).replace("<svg ", "<svg width=\"100%\" height=\"100%\" "));
const out = process.argv[3];
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ deviceScaleFactor: 1 });
  const jobs = [
    // name, size, tile radius %, mark size %, offset-y %
    ['icon-192.png', 192, 22, 76, 0],
    ['icon-512.png', 512, 22, 76, 0],
    ['maskable-512.png', 512, 0, 58, 0],
    ['apple-touch-icon.png', 180, 0, 72, 0],
  ];
  for (const [name, s, r, m, dy] of jobs) {
    await p.setViewportSize({ width: s, height: s });
    await p.setContent(`<html><body style="margin:0;background:transparent">
      <div style="width:${s}px;height:${s}px;background:#fff;border-radius:${r}%;display:flex;align-items:center;justify-content:center;box-sizing:border-box">
      <div style="width:${m}%;height:${m}%;margin-top:${dy}%">${svg}</div></div></body></html>`);
    await p.screenshot({ path: `${out}/${name}`, omitBackground: true });
  }
  await b.close();
})();
