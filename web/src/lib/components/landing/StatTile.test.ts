import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import StatTile from './StatTile.svelte';

describe('StatTile', () => {
	it('memformat angka id-ID', () => {
		render(StatTile, { label: 'Toko aktif', value: 1234567, testid: 't' });
		expect(screen.getByTestId('t').textContent).toContain('1.234.567');
		expect(screen.getByText('Toko aktif')).toBeTruthy();
	});
});
