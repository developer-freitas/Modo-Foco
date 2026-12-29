// Gera dist-single/index.html: um único HTML embutível no executável Rust,
// com o JS e o CSS do build do Vite inline e nenhuma referência externa.
//
// Uso: npm run build && node scripts/inline.mjs   (ou: npm run bundle)

import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const distDir = join(root, 'dist');
const outDir = join(root, 'dist-single');

let html = readFileSync(join(distDir, 'index.html'), 'utf8');

function inlineAsset(kind, ref) {
  const file = join(distDir, ref.replace(/^\.\//, '').replace(/^\//, ''));
  const content = readFileSync(file, 'utf8');
  if (kind === 'script') {
    // "</script>" dentro de string quebraria o HTML inline.
    return `<script type="module">\n${content.replace(/<\/script/gi, '<\\/script')}\n</script>`;
  }
  return `<style>\n${content}\n</style>`;
}

let inlined = 0;
html = html.replace(
  /<script\b[^>]*\bsrc="([^"]+)"[^>]*><\/script>/g,
  (_match, ref) => {
    inlined += 1;
    return inlineAsset('script', ref);
  },
);
html = html.replace(/<link\b[^>]*\bhref="([^"]+)"[^>]*>/g, (match, ref) => {
  if (!/rel="stylesheet"/.test(match)) return match;
  inlined += 1;
  return inlineAsset('style', ref);
});

if (inlined === 0) {
  console.error('inline.mjs: nenhum JS/CSS encontrado em dist/index.html');
  process.exit(1);
}

// Nenhuma referência externa pode sobrar (o WebView carrega só este HTML).
const external = html.match(/(?:src|href)="(?:https?:)?\/\/[^"]*"|(?:src|href)="\/(?!\/)[^"]*"/g);
if (external) {
  console.error('inline.mjs: referências externas restantes:', external);
  process.exit(1);
}
if (/url\(\s*['"]?https?:/i.test(html)) {
  console.error('inline.mjs: CSS com url() externa restante');
  process.exit(1);
}

mkdirSync(outDir, {recursive: true});
const outFile = join(outDir, 'index.html');
writeFileSync(outFile, html);
console.log(
  `dist-single/index.html gerado: ${(Buffer.byteLength(html) / 1024).toFixed(1)} KiB (${inlined} arquivo(s) inline)`,
);
