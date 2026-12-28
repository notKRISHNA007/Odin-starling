// Renders the SVGs made by make.py. Usage: node art/render.js [sheet.png]
// PLAYWRIGHT may name the folder of the playwright package.
const fs = require("fs");
const path = require("path");
const { chromium } = require(process.env.PLAYWRIGHT || "playwright");

const art = __dirname;
const root = path.dirname(art);
const read = (name) => fs.readFileSync(path.join(art, name), "utf8");

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage();
  const shot = async (html, width, height, file) => {
    await page.setViewportSize({ width, height });
    await page.setContent(`<style>html,body{margin:0}svg,img{display:block}</style>${html}`);
    await page.screenshot({ path: file });
  };
  const sized = (name, w, h) => read(name).replace(/width="\d+" height="\d+"/, `width="${w}" height="${h}"`);
  await shot(sized("icon-a.svg", 512, 512), 512, 512, path.join(root, "icon.png"));
  await shot(sized("icon-b.svg", 512, 512), 512, 512, path.join(art, "icon-b.png"));
  await shot(read("banner.svg"), 1600, 640, path.join(root, "page", "banner.png"));
  if (process.argv[2]) {
    const img = (file, size, x, y) =>
      `<img src="data:image/png;base64,${fs.readFileSync(file).toString("base64")}" width="${size}" style="position:absolute;left:${x}px;top:${y}px">`;
    const label = (text, x, y) => `<div style="position:absolute;left:${x}px;top:${y}px;font:16px sans-serif;color:#222">${text}</div>`;
    let html = "";
    [["A", path.join(root, "icon.png")], ["B", path.join(art, "icon-b.png")]].forEach(([tag, file], i) => {
      const y = 40 + i * 290;
      html += label(`Icon ${tag}: 256, 64, 32 px`, 20, y - 26) + img(file, 256, 20, y) + img(file, 64, 310, y) + img(file, 32, 400, y);
    });
    const banner = path.join(root, "page", "banner.png");
    html += label("Banner, 800 px wide", 480, 14) + img(banner, 800, 480, 40);
    html += label("Banner, 360 px wide", 480, 384) + img(banner, 360, 480, 410);
    await shot(`<div style="position:relative;width:1300px;height:600px;background:#d8d8dc">${html}</div>`, 1300, 600, process.argv[2]);
  }
  await browser.close();
})();
