// 用法：node qa.mjs 页面.html   需先 npm i -D playwright@1.56.1 && npx playwright install chromium
import { chromium } from 'playwright';
import path from 'node:path';
import fs from 'node:fs';
import { pathToFileURL } from 'node:url';
const file = path.resolve(process.argv[2]);
const fails = [];
const src = fs.readFileSync(file, 'utf8');
if (/#[0-9a-f]{3,8}\b(?=\s*[;}"'])|rgba?\(/i.test(src)) fails.push('页面里写死了颜色，应改用 token');
const browser = await chromium.launch();
fs.mkdirSync('qa-shots', { recursive: true });
for (const [w, h] of [[320, 700], [390, 844], [1440, 900]]) for (const mode of ['light', 'dark']) {
  const page = await browser.newPage({ viewport: { width: w, height: h } });
  page.on('pageerror', e => fails.push('脚本错误: ' + e.message));
  page.on('requestfailed', r => fails.push('资源加载失败: ' + r.url()));
  await page.goto(pathToFileURL(file).href);
  await page.evaluate(m => document.documentElement.dataset.mode = m, mode);
  const found = await page.evaluate(() => {
    const out = [];
    if (document.documentElement.scrollWidth > innerWidth) out.push('横向溢出');
    for (const el of document.querySelectorAll('button,a,input,select')) {
      const r = el.getBoundingClientRect();
      if (r.width && (r.height < 44 || r.width < 44)) out.push('点击区过小: ' + el.outerHTML.slice(0, 60));
    }
    if (!getComputedStyle(document.documentElement).getPropertyValue('--color-bg').trim()) out.push('主题未生效');
    return out;
  });
  fails.push(...found.map(f => `${w}px ${mode} ${f}`));
  await page.screenshot({ path: `qa-shots/${path.basename(file, '.html')}-${w}-${mode}.png`, fullPage: true });
  await page.close();
}
await browser.close();
console.log(fails.length ? fails.join('\n') : '自动检查通过（仍需看截图评审美观与文字对比度）');
process.exit(fails.length ? 1 : 0);
