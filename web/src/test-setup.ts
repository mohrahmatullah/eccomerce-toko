// Setup vitest (jsdom). Bersihkan DOM komponen setelah tiap tes (globals tidak aktif, jadi manual).
import { cleanup } from '@testing-library/svelte';
import { afterEach } from 'vitest';

afterEach(() => cleanup());
