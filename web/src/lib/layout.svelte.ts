// SPDX-License-Identifier: AGPL-3.0-only
import { api, ask } from './api/client';
import { stored } from './stored';

/** What this person opened or closed to have more room. The browser remembers it. */
class Layout {
  /** The menu only shows its icons. */
  narrow = $state(stored.get('menu') === 'narrow');
  /** The conversations beside the AI chat are open. */
  conversations = $state(stored.get('conversations') === 'open');
  /** Of the server. Nothing while it is not known. */
  version = $state<string>();

  toggleMenu = () => {
    this.narrow = !this.narrow;
    stored.set('menu', this.narrow ? 'narrow' : undefined);
  };

  toggleConversations = () => {
    this.conversations = !this.conversations;
    stored.set('conversations', this.conversations ? 'open' : undefined);
  };

  loadVersion = async () => {
    try {
      this.version = (await ask(api.GET('/api/v1/version'))).version;
    } catch {
      // The panel works without it.
    }
  };
}

export const layout = new Layout();
