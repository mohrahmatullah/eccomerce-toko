export interface Column<R> {
	key: string;
	label: string;
	kind?: 'text' | 'number' | 'status' | 'remaining';
	sortable?: boolean;
	value: (row: R) => string | number;
	/** Untuk kind `status`: nada titik. */
	tone?: (row: R) => 'success' | 'warning' | 'danger' | 'neutral';
}
