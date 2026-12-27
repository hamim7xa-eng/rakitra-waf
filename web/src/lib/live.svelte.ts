// SPDX-License-Identifier: AGPL-3.0-only
import type { Schemas } from './api/client';

type Pulse = Schemas['Pulse'];
const SECONDS = 60;
const RETRY = 5000;

/** What happens each second. The browser connects again when the server ends the stream. */
export class Live {
  pulses = $state.raw<Pulse[]>([]);
  connected = $state(false);
  private source?: EventSource;
  private timer?: ReturnType<typeof setTimeout>;

  open(app: string) {
    this.close();
    const query = app ? `?app=${encodeURIComponent(app)}` : '';
    const source = new EventSource(`/api/v1/statistics/live${query}`);
    this.source = source;
    source.onmessage = (message: MessageEvent<string>) => {
      const list = JSON.parse(message.data) as Pulse[];
      const last = this.pulses.at(-1)?.time ?? 0;
      // A new connection starts with the last minute again.
      const added = list.filter((pulse) => pulse.time > last);
      this.pulses = [...this.pulses, ...added].slice(-SECONDS);
      this.connected = true;
    };
    source.onerror = () => {
      this.connected = false;
      // Then the server refused, and the browser gives up.
      if (source.readyState === 2) this.timer = setTimeout(() => this.open(app), RETRY);
    };
  }

  close() {
    clearTimeout(this.timer);
    this.source?.close();
    this.source = undefined;
    this.pulses = [];
    this.connected = false;
  }
}
