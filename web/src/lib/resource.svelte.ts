// SPDX-License-Identifier: AGPL-3.0-only
import { message } from './api/client';

/** Something that a page shows and can load again. Earlier data stays when that fails. */
export class Resource<T> {
  data = $state.raw<T>();
  error = $state('');
  updated = $state.raw<Date>();
  private latest = 0;

  constructor(private load: () => Promise<T>) {
    void this.refresh();
  }

  refresh = async () => {
    const number = ++this.latest;
    try {
      const data = await this.load();
      if (number !== this.latest) return;
      this.data = data;
      this.updated = new Date();
      this.error = '';
    } catch (error) {
      if (number === this.latest) this.error = message(error);
    }
  };
}
