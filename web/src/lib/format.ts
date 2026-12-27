// SPDX-License-Identifier: AGPL-3.0-only
const dateTime = new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium', timeStyle: 'short' });
const date = new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium' });
const exact = new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium', timeStyle: 'medium' });
const count = new Intl.NumberFormat('en-GB');

export const formatTime = (time: number) => dateTime.format(time);
export const formatDate = (time: number) => date.format(time);
export const formatExact = (time: number) => exact.format(time);
export const formatNumber = (value: number) => count.format(value);

const spanStart = new Intl.DateTimeFormat('en-GB', {
  day: 'numeric',
  month: 'short',
  hour: '2-digit',
  minute: '2-digit',
});
const spanEnd = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' });
const spanSecond = new Intl.DateTimeFormat('en-GB', { timeStyle: 'medium' });

/** `27 Des, 14.00–14.15`, or one time when it is only a second. */
export function formatSpan(time: number, length: number): string {
  if (length < 60_000) return spanSecond.format(time);
  const end = (length < 24 * 3600 * 1000 ? spanEnd : spanStart).format(time + length);
  return `${spanStart.format(time)}–${end}`;
}

export function download(name: string, text: string, type = 'application/json') {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
