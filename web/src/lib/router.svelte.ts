// SPDX-License-Identifier: AGPL-3.0-only
class Router {
  path = $state(location.pathname);

  constructor() {
    addEventListener('popstate', () => (this.path = location.pathname));
  }

  go = (path: string) => {
    history.pushState(null, '', path);
    this.path = location.pathname;
  };

  /** Click handler for internal links. Modified clicks keep their browser behaviour. */
  follow = (event: MouseEvent & { currentTarget: HTMLAnchorElement }) => {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
      return;
    }
    event.preventDefault();
    this.go(event.currentTarget.href);
  };
}

export const router = new Router();
