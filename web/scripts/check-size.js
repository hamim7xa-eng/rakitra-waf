// SPDX-License-Identifier: AGPL-3.0-only
// Fails the build when the JavaScript needed for the first page exceeds 200 KB gzipped (UI-05).
import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';

const LIMIT = 200 * 1024;
const dist = new URL('../dist/', import.meta.url);
const manifest = JSON.parse(readFileSync(new URL('.vite/manifest.json', dist), 'utf8'));

const files = new Set(['theme.js']);
const visit = (key) => {
  const chunk = manifest[key];
  if (files.has(chunk.file)) return;
  files.add(chunk.file);
  chunk.imports?.forEach(visit);
};
visit('index.html');
// The start page loads the rest itself, after it knows the language.
visit('src/App.svelte');

const size = [...files].reduce(
  (sum, file) => sum + gzipSync(readFileSync(new URL(file, dist))).length,
  0,
);
console.log(`Initial JavaScript: ${(size / 1024).toFixed(1)} KB gzip (limit 200 KB)`);
if (size > LIMIT) process.exit(1);
