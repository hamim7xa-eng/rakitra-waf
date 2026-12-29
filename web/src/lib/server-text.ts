// SPDX-License-Identifier: AGPL-3.0-only
import { formatTime } from './format';
import { fromServer } from './i18n';

const TIME = /\b(\d{4}-\d\d-\d\d)[ T](\d\d:\d\d)(:\d\d)?(?: UTC|Z)/g;

/** `2026-12-27 02:14 UTC` becomes the time of this person. */
export const localTimes = (text: string) =>
  text.replace(TIME, (_, day, time, seconds = ':00') =>
    formatTime(Date.parse(`${day}T${time}${seconds}Z`)),
  );

/** What the server says in English, in the language and the time zone of this person. */
export const said = (text: string) => localTimes(fromServer(text));
