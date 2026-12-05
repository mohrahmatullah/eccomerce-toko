/** Klien API sisi peramban. Semua panggilan lewat proxy same-origin `/api/v1`. */
export type AppId = 'web-seller' | 'web-admin';

export interface ApiErrorBody {
	code: string;
	message: string;
	details?: Array<{ field: string; issue: string }>;
}

export class ApiError extends Error {
	constructor(
		readonly status: number,
		readonly code: string,
		message: string,
		readonly details: Array<{ field: string; issue: string }> = []
	) {
		super(message);
	}
}

export interface Result<T> {
	status: number;
	data: T;
	/** Metadata envelope (mis. `next_cursor` pada daftar berhalaman). */
	meta?: Record<string, unknown>;
}

const DEVICE_KEY = 'ddk_device';

/** UUID perangkat peramban, stabil antar kunjungan (X-Device-Id). */
export function deviceId(): string {
	let id = localStorage.getItem(DEVICE_KEY);
	if (!id) {
		id = crypto.randomUUID();
		localStorage.setItem(DEVICE_KEY, id);
	}
	return id;
}

export function readCookie(name: string): string | undefined {
	return document.cookie
		.split('; ')
		.find((c) => c.startsWith(`${name}=`))
		?.slice(name.length + 1);
}

export interface RequestOptions {
	app: AppId;
	method?: string;
	body?: unknown;
	token?: string;
	csrf?: boolean;
}

export async function request<T>(path: string, o: RequestOptions): Promise<Result<T>> {
	const headers: Record<string, string> = {
		'X-App-Id': o.app,
		'X-App-Version': '1.0.0',
		'X-Device-Id': deviceId()
	};
	if (o.body !== undefined) headers['Content-Type'] = 'application/json';
	if (o.token) headers['Authorization'] = `Bearer ${o.token}`;
	if (o.csrf) {
		const t = readCookie('ddk_csrf');
		if (t) headers['X-CSRF-Token'] = t;
	}
	const res = await fetch(`/api/v1${path}`, {
		method: o.method ?? (o.body === undefined ? 'GET' : 'POST'),
		headers,
		body: o.body === undefined ? undefined : JSON.stringify(o.body)
	});
	const text = await res.text();
	const json = text ? JSON.parse(text) : {};
	if (!res.ok) {
		const e = (json.error ?? {}) as Partial<ApiErrorBody>;
		throw new ApiError(
			res.status,
			e.code ?? 'UNKNOWN',
			e.message ?? 'Terjadi kesalahan. Coba lagi.',
			e.details
		);
	}
	return { status: res.status, data: json.data as T, meta: json.meta };
}
