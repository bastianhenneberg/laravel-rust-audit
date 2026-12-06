// What the audit log's pages are given, as the server sends it.

/** Who made a change. */
export type AuditActor =
    | { type: 'account'; kind: string; id: number; name: string }
    | { type: 'token'; kind: string; id: number; name: string; token_id: number; token_name: string }
    | { type: 'guest' }
    | { type: 'system' };

/** A column of an entry: its value before and after, or only that it changed. */
export interface AuditChange {
    field: string;
    label: string;
    old?: unknown;
    new?: unknown;
    masked: boolean;
}

/** An entry in the reader's words. */
export interface AuditEntry {
    id: number;
    occurred_at: string;
    action: string;
    action_label: string;
    subject: { kind: string; kind_label: string; key: string; label: string; reference: string };
    actor: AuditActor;
    /** The actor as `kind:id`, for the actor filter; none for a guest or the system. */
    actor_reference: string | null;
    changes: AuditChange[];
    context?: Record<string, unknown>;
    request_id: string | null;
    ip: string | null;
    href: string | null;
}

/** The filters as the server understood them: what didn't parse is `null`. */
export interface AuditQuery {
    actor: string | null;
    subject: string | null;
    action: string | null;
    from: string | null;
    to: string | null;
}

export interface AuditChoice {
    value: string;
    label: string;
}
