// SPDX-License-Identifier: AGPL-3.0-only
/** Lines around a change that help to find it. */
const NEAR = 2;
/** Comparing takes memory for every pair of lines. */
const LIMIT = 4_000_000;

/** What differs between two texts, for `diff.svelte`. Empty when nothing does. */
export function lineDiff(before: string, after: string): string {
  if (before === after) return '';
  const [a, b] = [before.trimEnd().split('\n'), after.trimEnd().split('\n')];
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  let end = 0;
  while (
    end < Math.min(a.length, b.length) - start &&
    a[a.length - 1 - end] === b[b.length - 1 - end]
  ) {
    end++;
  }
  const lines: string[] = [
    ...a.slice(0, start).map((line) => ` ${line}`),
    ...middle(a.slice(start, a.length - end), b.slice(start, b.length - end)),
    ...a.slice(a.length - end).map((line) => ` ${line}`),
  ];
  const near = (index: number) =>
    lines
      .slice(Math.max(0, index - NEAR), index + NEAR + 1)
      .some((line) => !line.startsWith(' '));
  let skipped = false;
  return lines
    .flatMap((line, index) => {
      if (near(index)) {
        skipped = false;
        return [line];
      }
      if (skipped) return [];
      skipped = true;
      return [' …'];
    })
    .join('\n');
}

/** The longest list of lines that both have stays, the others were removed or added. */
function middle(a: string[], b: string[]): string[] {
  if (a.length * b.length > LIMIT) return [...a.map((x) => `-${x}`), ...b.map((x) => `+${x}`)];
  const width = b.length + 1;
  const common = new Uint32Array((a.length + 1) * width);
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      common[i * width + j] =
        a[i] === b[j]
          ? common[(i + 1) * width + j + 1]! + 1
          : Math.max(common[(i + 1) * width + j]!, common[i * width + j + 1]!);
    }
  }
  const lines: string[] = [];
  let [i, j] = [0, 0];
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) {
      lines.push(` ${a[i++]}`);
      j++;
    } else if (
      i < a.length &&
      (j === b.length || common[(i + 1) * width + j]! >= common[i * width + j + 1]!)
    ) {
      lines.push(`-${a[i++]}`);
    } else {
      lines.push(`+${b[j++]}`);
    }
  }
  return lines;
}
