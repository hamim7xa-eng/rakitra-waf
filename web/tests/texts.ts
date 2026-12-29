// SPDX-License-Identifier: AGPL-3.0-only
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'svelte/compiler';

type Node = Record<string, unknown> & { type?: string };

const files = (folder: string): string[] =>
  readdirSync(folder, { withFileTypes: true }).flatMap((item) => {
    const path = join(folder, item.name);
    if (item.isDirectory()) return files(path);
    return /\.svelte$|(?<!\.d)\.ts$/.test(path) ? [path] : [];
  });

/** Every text that the panel can show, as it is given to `t` and `n`. */
export function textsOf(folder: string) {
  const texts = new Set<string>();
  /** Those about a number, which have several forms in some languages. */
  const counted = new Set<string>();
  const unknown: string[] = [];

  for (const file of files(folder)) {
    const source = readFileSync(file, 'utf8');
    const code = file.endsWith('.ts') ? `<script lang="ts">${source}</script>` : source;
    const visit = (value: unknown): void => {
      if (Array.isArray(value)) return value.forEach(visit);
      if (!value || typeof value !== 'object') return;
      const node = value as Node;
      const name = (node.callee as Node | undefined)?.name;
      if (node.type === 'CallExpression' && (name === 't' || name === 'n')) {
        const list = node.arguments as Node[];
        const text = (name === 't' ? list[0] : list[2])?.value;
        if (typeof text !== 'string') unknown.push(file);
        else (name === 't' ? texts : counted).add(text);
      }
      for (const [key, child] of Object.entries(node)) if (key !== 'loc') visit(child);
    };
    if (!file.endsWith('i18n.ts')) visit(parse(code, { modern: true }));
  }
  return { texts, counted, unknown };
}
