// disputes-refunds: tipe bersama sengketa/refund untuk web penjual dan admin.
export interface RefundInfo {
	id: string;
	status: 'PENDING' | 'SELLER_CLAIMS_PAID' | 'CONFIRMED_BY_BUYER' | 'FORCED_BY_ADMIN' | 'DEFAULTED';
	amount: number;
	due_at: string;
	settled_at: string | null;
	claimed_paid_at: string | null;
	buyer_reported_not_received: boolean;
	buyer_report_note: string | null;
	seller_proof_media_id: string | null;
	note: string | null;
}

export interface DisputeRow {
	id: string;
	order_id: string;
	order_code: string;
	reason: string;
	description: string;
	requested_amount: number;
	total_amount: number;
	status: string;
	seller_deadline_at: string;
	seller_awaiting: boolean;
	admin_sla_at: string | null;
	sla_overdue: boolean;
	decision: string | null;
	decision_amount: number | null;
	decision_note: string | null;
	decided_at: string | null;
	return_required: boolean;
	return_status: 'NONE' | 'PICKED_UP' | 'CONFIRMED';
	seller_action: string | null;
	store: { id: string; name: string };
	created_at: string;
	refund: RefundInfo | null;
}

export interface DisputeEvidence {
	id: string;
	media_id: string;
	side: 'BUYER' | 'SELLER' | 'ADMIN' | 'SYSTEM';
	at: string;
}

export interface DisputeMessage {
	id: number;
	role: string;
	to_role: string | null;
	body: string;
	mine: boolean;
	at: string;
}

export interface DisputeDetail extends DisputeRow {
	evidence: DisputeEvidence[];
	messages: DisputeMessage[];
	timeline: Array<{
		from: string | null;
		to: string;
		actor: string;
		reason: string | null;
		at: string;
	}>;
}

export interface AdminDisputeDetail extends DisputeDetail {
	handover: {
		verified_at: string | null;
		seller_distance_m: number | null;
		seller_gps: { lat: number; lng: number } | null;
		attempts: number;
		lockout_flagged_at: string | null;
		override_reason: string | null;
	} | null;
	delivery_failure: {
		distance_m: number;
		waited_minutes: number;
		note: string | null;
		contact_attempts: number;
		failed_at: string;
		photo_media_id: string | null;
	} | null;
}
