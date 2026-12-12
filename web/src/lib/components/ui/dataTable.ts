export interface Column<R> {
	key: string;
	label: string;
	kind?: 'text' | 'number' | 'status' | 'remaining';
	sortable?: boolean;
	value: (row: R) => string | number;
	/** Bila true dan `cell` snippet diberikan, sel dirender oleh snippet (tautan, lencana, dsb.). */
	custom?: boolean;
	/** Untuk kind `status`: nada titik. */
	tone?: (row: R) => 'success' | 'warning' | 'danger' | 'info' | 'neutral';
}
