// Build the web UI into dist/. The Rust binary embeds the files in dist/, so
// commit dist/ after each change (a Rust build needs no Node).
import { build, context } from 'esbuild';
import { copyFile, mkdir } from 'node:fs/promises';

const options = {
  entryPoints: ['src/app.ts', 'src/app.css'],
  outdir: 'dist',
  bundle: true,
  minify: true,
  target: ['es2022', 'safari16'],
  legalComments: 'none',
  external: ['/fonts/*'],
  logLevel: 'info',
};

await mkdir('dist/fonts', { recursive: true });
await Promise.all([
  ...['index.html', 'icon.svg'].map(f => copyFile(`src/${f}`, `dist/${f}`)),
  copyFile('src/fonts/archivo-latin.woff2', 'dist/fonts/archivo-latin.woff2'),
]);
if (process.argv.includes('--watch')) {
  await (await context(options)).watch();
} else {
  await build(options);
}
