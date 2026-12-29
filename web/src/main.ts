// SPDX-License-Identifier: AGPL-3.0-only
import { mount } from 'svelte';
import './app.css';
import { loadLanguage } from './lib/i18n';

const target = document.getElementById('app');
if (!target) throw new Error('Missing #app element');

// Without the file of the language, the panel is still there in English.
await loadLanguage().catch(() => undefined);
const { default: App } = await import('./App.svelte');
mount(App, { target });
