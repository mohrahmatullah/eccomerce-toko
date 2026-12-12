// PROPOSED. Hanya memetakan token ke utilitas; nilai berasal dari tokens.css
// (dibangkitkan dari design-system/daridanke/tokens.json). Jangan menulis hex di sini.
import type { Config } from 'tailwindcss';

const v = (name: string) => `var(--${name})`;

export default {
	content: ['./src/**/*.{html,svelte,ts}'],
	theme: {
		extend: {
			colors: {
				primary: {
					DEFAULT: v('color-primary'),
					fg: v('color-on-primary'),
					soft: v('color-primary-soft'),
					tint: v('color-primary-tint')
				},
				brand: v('color-brand'),
				accent: {
					DEFAULT: v('color-accent'),
					fg: v('color-on-accent'),
					soft: v('color-accent-soft')
				},
				background: v('color-background'),
				surface: { DEFAULT: v('color-surface'), admin: v('color-surface-admin') },
				foreground: v('color-foreground'),
				muted: v('color-muted-foreground'),
				border: { DEFAULT: v('color-border'), admin: v('color-border-admin') },
				success: { DEFAULT: v('color-success'), soft: v('color-success-soft') },
				warning: { DEFAULT: v('color-warning'), soft: v('color-warning-soft') },
				danger: { DEFAULT: v('color-danger'), soft: v('color-danger-soft') },
				info: { DEFAULT: v('color-info'), soft: v('color-info-soft') },
				ring: v('color-ring'),
				sidebar: {
					DEFAULT: v('sidebar-bg'),
					fg: v('sidebar-fg'),
					muted: v('sidebar-fg-muted'),
					active: v('sidebar-item-active-bg')
				}
			},
			fontFamily: { sans: [v('font-family-sans')] },
			borderRadius: { button: v('button-radius'), card: v('card-radius'), chip: v('chip-radius') },
			boxShadow: { card: v('card-shadow') },
			minHeight: { touch: v('touch-min'), button: v('button-height') },
			height: {
				row: v('table-row-height'),
				'row-compact': v('table-row-height-compact'),
				'table-head': v('table-header-height')
			},
			minWidth: { touch: v('touch-min') },
			width: { sidebar: v('sidebar-width'), rail: '4.5rem' }
		}
	}
} satisfies Config;
