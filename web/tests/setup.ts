// SPDX-License-Identifier: AGPL-3.0-only
import { configure } from '@testing-library/svelte';

// A page is loaded when it is opened. On a busy machine that takes longer than the usual second.
configure({ asyncUtilTimeout: 10_000 });
