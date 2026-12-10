import { usePage } from '@inertiajs/react';
import { type ReactNode } from 'react';
import { vi } from 'vite-plus/test';

import { type AuditShownEntry } from '../vendor/audit/types';
import { type AuditTableProps, AuditUi } from '../vendor/audit/ui';

// A plain table in place of the application's: the tests check the audit log's pages, not how an application draws
// its lists.
function DataTable<T extends object>({ label, columns, rows, rowKey, empty, filters, query }: AuditTableProps<T>) {
    return (
        <>
            {filters?.map((filter) => (
                <label key={filter.name}>
                    {filter.label}
                    {filter.kind === 'select' ? (
                        <select name={filter.name}>
                            {filter.options.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </select>
                    ) : (
                        <input type="date" name={filter.name} />
                    )}
                </label>
            ))}
            <table aria-label={label} data-query={JSON.stringify(query ?? null)}>
                <thead>
                    <tr>
                        {columns.map((column) => (
                            <th key={column.id}>{column.header}</th>
                        ))}
                    </tr>
                </thead>
                <tbody>
                    {rows.length === 0 ? (
                        <tr>
                            <td>{empty}</td>
                        </tr>
                    ) : (
                        rows.map((row) => (
                            <tr key={rowKey(row)}>
                                {columns.map((column) => (
                                    <td key={column.id}>{column.cell(row)}</td>
                                ))}
                            </tr>
                        ))
                    )}
                </tbody>
            </table>
        </>
    );
}

export function Ui({ children }: { children: ReactNode }) {
    return <AuditUi DataTable={DataTable}>{children}</AuditUi>;
}

/** The page is read in `locale`, without translations of the application's own. */
export function inLocale(locale: string) {
    vi.mocked(usePage).mockReturnValue({ url: '/admin/audit', props: { locale } } as unknown as ReturnType<
        typeof usePage
    >);
}

export const index = '/admin/audit';

export const entry: AuditShownEntry = {
    id: 12,
    occurred_at: '2026-12-06T10:00:00Z',
    action: 'updated',
    action_label: 'Updated',
    subject: { kind: 'user', kind_label: 'User', key: '5', label: 'Ada Lovelace', reference: 'user:5' },
    actor: { type: 'account', kind: 'user', id: 1, name: 'Root' },
    actor_reference: 'user:1',
    changes: [
        { field: 'name', label: 'Name', old: 'Ada', new: 'Ada Lovelace', masked: false },
        { field: 'password', label: 'Password', masked: true },
    ],
    request_id: 'req-1',
    ip: '127.0.0.1',
    batch: null,
    href: '/admin/audit/12',
};
